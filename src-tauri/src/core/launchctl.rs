use std::collections::HashMap;
use std::process::Command;

use crate::core::models::{
    ActionResult, CommandPreview, CommandStep, ExitCodeInfo, JobAction, ServiceRuntimeDetail,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainServiceEntry {
    pub pid: Option<u32>,
    pub last_exit_code: Option<i32>,
    pub last_exit_raw: String,
}

#[derive(Debug, Clone, Default)]
pub struct DomainSnapshot {
    pub services: HashMap<String, DomainServiceEntry>,
    pub disabled: HashMap<String, bool>,
}

pub fn current_uid() -> u32 {
    unsafe { libc::geteuid() }
}

pub fn domain_target(uid: u32) -> String {
    format!("gui/{uid}")
}

pub fn service_target(uid: u32, label: &str) -> String {
    format!("gui/{uid}/{label}")
}

pub fn fetch_domain_snapshot(uid: u32) -> Result<DomainSnapshot, String> {
    let target = domain_target(uid);
    let output = Command::new("/bin/launchctl")
        .args(["print", &target])
        .output()
        .map_err(|e| format!("Failed to run launchctl: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("launchctl print {target} exited with {}", output.status)
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (mut snapshot, saw_disabled_section) = parse_domain_print(&stdout);

    if !saw_disabled_section {
        if let Ok(disabled_map) = fetch_print_disabled(uid) {
            snapshot.disabled = disabled_map;
        }
    }

    Ok(snapshot)
}

fn fetch_print_disabled(uid: u32) -> Result<HashMap<String, bool>, String> {
    let target = domain_target(uid);
    let output = Command::new("/bin/launchctl")
        .args(["print-disabled", &target])
        .output()
        .map_err(|e| format!("Failed to run launchctl print-disabled: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_disabled_section(&stdout))
}

pub fn fetch_service_detail(uid: u32, label: &str) -> Result<Option<ServiceRuntimeDetail>, String> {
    let target = service_target(uid, label);
    let output = Command::new("/bin/launchctl")
        .args(["print", &target])
        .output()
        .map_err(|e| format!("Failed to run launchctl print {target}: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        if stderr.contains("Could not find service") || output.status.code() == Some(113) {
            return Ok(None);
        }
        return Err(stderr.trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(Some(parse_service_print(&stdout)))
}

/// Parses `launchctl print gui/<uid>` output into loaded services + disabled overrides.
/// Returns `(snapshot, saw_disabled_section)`.
pub fn parse_domain_print(text: &str) -> (DomainSnapshot, bool) {
    let mut snapshot = DomainSnapshot::default();
    let mut in_services = false;
    let mut in_disabled = false;
    let mut saw_disabled = false;

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed == "services = {" {
            in_services = true;
            in_disabled = false;
            continue;
        }
        if trimmed == "disabled services = {" {
            in_disabled = true;
            in_services = false;
            saw_disabled = true;
            continue;
        }
        if trimmed == "}" {
            in_services = false;
            in_disabled = false;
            continue;
        }

        if in_services {
            if let Some((label, entry)) = parse_domain_service_line(trimmed) {
                snapshot.services.insert(label, entry);
            }
        } else if in_disabled {
            if let Some((label, is_disabled)) = parse_disabled_line(trimmed) {
                snapshot.disabled.insert(label, is_disabled);
            }
        }
    }

    (snapshot, saw_disabled)
}

pub fn parse_disabled_section(text: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for line in text.lines() {
        if let Some((label, is_disabled)) = parse_disabled_line(line.trim()) {
            map.insert(label, is_disabled);
        }
    }
    map
}

fn parse_domain_service_line(trimmed: &str) -> Option<(String, DomainServiceEntry)> {
    // Format on macOS 13..27:
    //   12345   (pe) 	com.apple.syncdefaultsd
    //       0     78 	com.example.broken-agent
    //       0      - 	com.example.updater
    let mut parts = trimmed.split_whitespace();
    let pid_str = parts.next()?;
    let exit_str = parts.next()?;
    let label = parts.next()?;

    let pid_num: u32 = pid_str.parse().ok()?;
    let pid = if pid_num > 0 { Some(pid_num) } else { None };
    let last_exit_code = exit_str.parse::<i32>().ok();

    Some((
        label.to_string(),
        DomainServiceEntry {
            pid,
            last_exit_code,
            last_exit_raw: exit_str.to_string(),
        },
    ))
}

fn parse_disabled_line(trimmed: &str) -> Option<(String, bool)> {
    let (lhs, rhs) = trimmed.split_once("=>")?;
    let label = lhs.trim().trim_matches('"');
    if label.is_empty() {
        return None;
    }
    let val = rhs.trim();
    let is_disabled = match val {
        "disabled" | "true" => true,
        "enabled" | "false" => false,
        _ => return None,
    };
    Some((label.to_string(), is_disabled))
}

/// Parses `launchctl print gui/<uid>/<label>` output into structured runtime fields.
pub fn parse_service_print(text: &str) -> ServiceRuntimeDetail {
    let mut detail = ServiceRuntimeDetail {
        loaded: true,
        state: None,
        job_state: None,
        pid: None,
        runs: None,
        last_exit: None,
        loaded_path: None,
        run_interval_secs: None,
        minimum_runtime_secs: None,
        exit_timeout_secs: None,
        stdout_path: None,
        stderr_path: None,
        properties: Vec::new(),
        in_penalty_box: false,
        raw_output: text.to_string(),
    };

    // Only parse top-level service block fields (indent depth == 1 tab).
    // Nested blocks like `resource coalition = {` have `state = active` at 2 tabs —
    // ignoring deeper indentation prevents overwriting the service's own `state`!
    let mut brace_depth: i32 = 0;

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        let opens = trimmed.ends_with('{');
        let closes = trimmed == "}";

        if closes {
            brace_depth = (brace_depth - 1).max(0);
            continue;
        }

        if brace_depth == 1 && !opens {
            if let Some((k, v)) = trimmed.split_once(" = ") {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "path" => detail.loaded_path = Some(val.to_string()),
                    "state" => detail.state = Some(val.to_string()),
                    "job state" => detail.job_state = Some(val.to_string()),
                    "pid" => detail.pid = val.parse::<u32>().ok(),
                    "runs" => detail.runs = val.parse::<u64>().ok(),
                    "last exit code" => detail.last_exit = Some(parse_last_exit_code(val)),
                    "run interval" => detail.run_interval_secs = parse_leading_u64(val),
                    "minimum runtime" => detail.minimum_runtime_secs = parse_leading_u64(val),
                    "exit timeout" => detail.exit_timeout_secs = parse_leading_u64(val),
                    "stdout path" => detail.stdout_path = Some(val.to_string()),
                    "stderr path" => detail.stderr_path = Some(val.to_string()),
                    "properties" => {
                        let props: Vec<String> = val
                            .split('|')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        detail.in_penalty_box =
                            props.iter().any(|p| p.eq_ignore_ascii_case("penalty box"));
                        detail.properties = props;
                    }
                    _ => {}
                }
            }
        }

        if opens {
            brace_depth += 1;
        }
    }

    detail
}

fn parse_leading_u64(val: &str) -> Option<u64> {
    val.split_whitespace().next()?.parse::<u64>().ok()
}

pub fn parse_last_exit_code(raw: &str) -> ExitCodeInfo {
    let trimmed = raw.trim();
    if trimmed == "(never exited)" || trimmed == "-" {
        return ExitCodeInfo {
            raw: trimmed.to_string(),
            code: None,
            signal: None,
            is_error: false,
            zh: "尚未退出（或从未运行完成）".to_string(),
            en: "Never exited yet".to_string(),
        };
    }

    // Formats:
    //   "0"
    //   "78: EX_CONFIG"
    //   "1: Operation not permitted"
    //   "-9" / "-15: SIGTERM"
    let head = trimmed.split(':').next().unwrap_or(trimmed).trim();
    if let Ok(num) = head.parse::<i32>() {
        return explain_exit_code(num, trimmed);
    }

    ExitCodeInfo {
        raw: trimmed.to_string(),
        code: None,
        signal: None,
        is_error: false,
        zh: format!("状态：{trimmed}"),
        en: format!("Status: {trimmed}"),
    }
}

pub fn explain_exit_code(code: i32, raw: &str) -> ExitCodeInfo {
    if code == 0 {
        return ExitCodeInfo {
            raw: raw.to_string(),
            code: Some(0),
            signal: None,
            is_error: false,
            zh: "正常退出（退出码 0）".to_string(),
            en: "Exited cleanly (code 0)".to_string(),
        };
    }

    if code < 0 {
        let sig = -code;
        let (zh, en) = match sig {
            2 => ("收到 SIGINT 中断信号（-2）", "Terminated by SIGINT (-2)"),
            9 => (
                "被 SIGKILL 强制终止（-9，可能超内存或被强杀）",
                "Force-killed by SIGKILL (-9, manual kill or jetsam/OOM)",
            ),
            11 => (
                "段错误 SIGSEGV 崩溃（-11）",
                "Crashed with segmentation fault SIGSEGV (-11)",
            ),
            15 => (
                "收到 SIGTERM 停止信号（-15，常见于手动停止或卸载）",
                "Stopped by SIGTERM (-15, typically manual stop or unload)",
            ),
            _ => (
                "被系统信号终止",
                "Terminated by signal",
            ),
        };
        return ExitCodeInfo {
            raw: raw.to_string(),
            code: Some(code),
            signal: Some(sig),
            is_error: sig != 15,
            zh: zh.to_string(),
            en: en.to_string(),
        };
    }

    let (zh, en) = match code {
        1 => (
            "一般性错误（退出码 1），请检查 stderr 日志或脚本输出",
            "General error (exit 1) — inspect stderr logs",
        ),
        2 => (
            "命令用法或参数错误（退出码 2）",
            "Invalid command usage or arguments (exit 2)",
        ),
        78 => (
            "配置或启动失败（78: EX_CONFIG）— 常见于可执行文件缺失、无执行权限、未展开 ~ 路径、或被 macOS 隔离/签名拦截",
            "Configuration or spawn error (78: EX_CONFIG) — often missing binary, non-executable file, unexpanded ~, or quarantine/code-sign block",
        ),
        126 => (
            "命令找到但无法执行（退出码 126）— 检查可执行权限 (+x) 或脚本 shebang",
            "Command invoked cannot execute (exit 126) — check +x permission or script shebang",
        ),
        127 => (
            "找不到命令或可执行文件（退出码 127）— launchd 默认 PATH 仅含 /usr/bin:/bin:/usr/sbin:/sbin，请使用绝对路径",
            "Command not found (exit 127) — launchd default PATH excludes Homebrew; use absolute paths",
        ),
        _ => (
            "非零退出码，程序异常结束，请查看日志定位原因",
            "Non-zero exit code — check logs for details",
        ),
    };

    ExitCodeInfo {
        raw: raw.to_string(),
        code: Some(code),
        signal: None,
        is_error: true,
        zh: format!("{zh} [{raw}]"),
        en: format!("{en} [{raw}]"),
    }
}

pub fn build_action_preview(
    uid: u32,
    label: &str,
    plist_path: &str,
    action: JobAction,
) -> CommandPreview {
    let domain = domain_target(uid);
    let svc = service_target(uid, label);

    let make_step = |args: Vec<String>| -> CommandStep {
        let display = format!(
            "launchctl {}",
            args.iter()
                .map(|a| shell_quote_display(a))
                .collect::<Vec<_>>()
                .join(" ")
        );
        CommandStep {
            program: "/bin/launchctl".to_string(),
            args,
            display,
        }
    };

    let (steps, summary_zh, summary_en) = match action {
        JobAction::Start => (
            vec![make_step(vec!["kickstart".into(), svc])],
            "立即触发一次任务运行（不重新加载 plist）",
            "Trigger the job to run immediately without reloading its plist",
        ),
        JobAction::Stop => (
            vec![make_step(vec!["kill".into(), "SIGTERM".into(), svc])],
            "向正在运行的任务进程发送 SIGTERM 停止信号",
            "Send SIGTERM to stop the currently running job process",
        ),
        JobAction::Restart => (
            vec![make_step(vec!["kickstart".into(), "-k".into(), svc])],
            "终止当前运行实例（如有）并立即重新启动",
            "Stop any running instance and immediately start a fresh one",
        ),
        JobAction::Load => (
            vec![make_step(vec![
                "bootstrap".into(),
                domain,
                plist_path.to_string(),
            ])],
            "将 plist 加载注册到当前用户 launchd 会话",
            "Load and register this plist into your user launchd domain",
        ),
        JobAction::Unload => (
            vec![make_step(vec!["bootout".into(), svc])],
            "停止并从当前用户 launchd 会话中卸载该任务（不会删除 plist 文件）",
            "Stop and unload this job from your user launchd domain (keeps plist file on disk)",
        ),
        JobAction::Enable => (
            vec![make_step(vec!["enable".into(), svc])],
            "取消 launchd 禁用覆盖标记，允许该任务加载与启动",
            "Clear launchd disabled override so this job can load and run",
        ),
        JobAction::Disable => (
            vec![make_step(vec!["disable".into(), svc])],
            "在 launchd 中标记为禁用（下次登录不会自动加载；如当前运行不会自动杀死）",
            "Mark service disabled in launchd (prevents future loading; does not kill a running process)",
        ),
        JobAction::Reload => (
            vec![
                make_step(vec!["bootout".into(), svc]),
                make_step(vec![
                    "bootstrap".into(),
                    domain,
                    plist_path.to_string(),
                ]),
            ],
            "先卸载旧配置再重新加载磁盘上的最新 plist",
            "Unload the current registration and re-bootstrap the latest plist from disk",
        ),
    };

    CommandPreview {
        action,
        steps,
        summary_zh: summary_zh.to_string(),
        summary_en: summary_en.to_string(),
    }
}

pub fn execute_action(
    uid: u32,
    label: &str,
    plist_path: &str,
    action: JobAction,
) -> ActionResult {
    let preview = build_action_preview(uid, label, plist_path, action);
    let mut commands = Vec::new();
    let mut all_stdout = Vec::new();
    let mut all_stderr = Vec::new();
    let mut last_exit = Some(0);

    for (idx, step) in preview.steps.iter().enumerate() {
        commands.push(step.display.clone());
        match Command::new(&step.program).args(&step.args).output() {
            Ok(out) => {
                let so = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let se = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if !so.is_empty() {
                    all_stdout.push(so);
                }
                if !se.is_empty() {
                    all_stderr.push(se.clone());
                }
                last_exit = out.status.code();

                // For Reload, step 0 (bootout) failing because service isn't loaded yet is benign.
                let benign_bootout_miss = action == JobAction::Reload
                    && idx == 0
                    && (se.contains("Could not find service") || last_exit == Some(113) || last_exit == Some(3));

                if !out.status.success() && !benign_bootout_miss {
                    let (exp_zh, exp_en) = translate_launchctl_error(&se, last_exit);
                    return ActionResult {
                        ok: false,
                        commands,
                        stdout: all_stdout.join("\n"),
                        stderr: all_stderr.join("\n"),
                        exit_code: last_exit,
                        explanation_zh: exp_zh,
                        explanation_en: exp_en,
                    };
                }
            }
            Err(e) => {
                return ActionResult {
                    ok: false,
                    commands,
                    stdout: all_stdout.join("\n"),
                    stderr: format!("Failed to spawn {}: {e}", step.program),
                    exit_code: None,
                    explanation_zh: Some(format!("无法执行 launchctl：{e}")),
                    explanation_en: Some(format!("Failed to execute launchctl: {e}")),
                };
            }
        }
    }

    ActionResult {
        ok: true,
        commands,
        stdout: all_stdout.join("\n"),
        stderr: all_stderr.join("\n"),
        exit_code: last_exit,
        explanation_zh: None,
        explanation_en: None,
    }
}

pub fn translate_launchctl_error(
    stderr: &str,
    exit_code: Option<i32>,
) -> (Option<String>, Option<String>) {
    let lower = stderr.to_lowercase();
    if lower.contains("bootstrap failed: 5") || (exit_code == Some(5) && lower.contains("input/output error")) {
        return (
            Some("Bootstrap 失败 (5: Input/output error)：常见原因包括该任务已经加载、任务被标记为禁用、plist 语法/权限异常，或对应路径不可读。可先尝试 Enable 或运行 Doctor 检查。".to_string()),
            Some("Bootstrap failed (5: I/O error): commonly caused by the job already being loaded, currently disabled, invalid plist syntax/permissions, or unreadable path. Try Enable or run Doctor.".to_string()),
        );
    }
    if lower.contains("could not find service") || exit_code == Some(113) {
        return (
            Some("服务当前未加载到 launchd 会话中，请先点击「加载 (Load)」。".to_string()),
            Some("Service is not currently loaded in your launchd domain. Click Load first.".to_string()),
        );
    }
    if lower.contains("service is disabled") || exit_code == Some(125) {
        return (
            Some("服务已被 launchd 禁用，请先点击「启用 (Enable)」后再加载或启动。".to_string()),
            Some("Service is disabled in launchd. Click Enable before loading or starting.".to_string()),
        );
    }
    if lower.contains("operation not permitted") || exit_code == Some(1) {
        return (
            Some("操作被拒绝（Operation not permitted）：请检查文件权限或 macOS 隐私/后台项设置。".to_string()),
            Some("Operation not permitted: check file permissions or macOS Login Items / Privacy settings.".to_string()),
        );
    }
    (None, None)
}

pub fn shell_quote_display(arg: &str) -> String {
    if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '='))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DOMAIN_OUTPUT: &str = r#"gui/501 = {
	type = login
	active count = 120
	services = {
		   12345   (pe) 	com.apple.syncdefaultsd
		     456      - 	com.apple.assistantd
		       0      0 	com.example.sync-job
		       0     78 	com.example.broken-agent
		       0   (jt) 	com.apple.knowledgeconstructiond
		       0      - 	com.example.updater
	}
	disabled services = {
		"com.example.helper" => enabled
		"com.apple.FolderActionsDispatcher" => disabled
		"com.legacy.agent" => true
		"com.legacy.ok" => false
	}
}
"#;

    const SAMPLE_SERVICE_FAILED: &str = r#"gui/501/com.example.broken-agent = {
	active count = 0
	path = /Library/LaunchAgents/com.example.broken-agent.plist
	type = LaunchAgent
	state = spawn scheduled

	program = /usr/local/bin/example-agent
	minimum runtime = 10
	exit timeout = 5
	runs = 1
	last exit code = 78: EX_CONFIG

	resource coalition = {
		ID = 1001
		state = active
	}

	run interval = 60 seconds
	job state = spawn failed
	properties = keepalive | penalty box | untrusted
}
"#;

    #[test]
    fn parses_macos27_domain_print_and_legacy_booleans() {
        let (snap, saw_disabled) = parse_domain_print(SAMPLE_DOMAIN_OUTPUT);
        assert!(saw_disabled);
        assert_eq!(snap.services.len(), 6);

        let sync_job = &snap.services["com.example.sync-job"];
        assert_eq!(sync_job.pid, None);
        assert_eq!(sync_job.last_exit_code, Some(0));

        let broken = &snap.services["com.example.broken-agent"];
        assert_eq!(broken.pid, None);
        assert_eq!(broken.last_exit_code, Some(78));

        let sync = &snap.services["com.apple.syncdefaultsd"];
        assert_eq!(sync.pid, Some(12345));
        assert_eq!(sync.last_exit_raw, "(pe)");
        assert_eq!(sync.last_exit_code, None);

        assert_eq!(snap.disabled.get("com.example.helper"), Some(&false));
        assert_eq!(
            snap.disabled.get("com.apple.FolderActionsDispatcher"),
            Some(&true)
        );
        assert_eq!(snap.disabled.get("com.legacy.agent"), Some(&true));
        assert_eq!(snap.disabled.get("com.legacy.ok"), Some(&false));
    }

    #[test]
    fn parses_service_print_without_nested_state_collision() {
        let detail = parse_service_print(SAMPLE_SERVICE_FAILED);
        assert_eq!(detail.state.as_deref(), Some("spawn scheduled"));
        assert_eq!(detail.job_state.as_deref(), Some("spawn failed"));
        assert_eq!(detail.runs, Some(1));
        assert_eq!(detail.run_interval_secs, Some(60));
        assert!(detail.in_penalty_box);
        let exit = detail.last_exit.expect("last_exit");
        assert_eq!(exit.code, Some(78));
        assert!(exit.is_error);
        assert!(exit.en.contains("EX_CONFIG"));
    }

    #[test]
    fn builds_safe_command_previews() {
        let preview = build_action_preview(
            501,
            "com.example.my job",
            "/Users/me/Library/LaunchAgents/com.example.my job.plist",
            JobAction::Load,
        );
        assert_eq!(preview.steps.len(), 1);
        assert_eq!(
            preview.steps[0].display,
            "launchctl bootstrap gui/501 '/Users/me/Library/LaunchAgents/com.example.my job.plist'"
        );
    }
}
