use std::ffi::CString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::core::launchctl::{
    domain_target, execute_action, service_target, shell_quote_display, DomainSnapshot,
};
use crate::core::models::{
    ActionResult, DoctorFixAction, DoctorFixKind, DoctorIssue, DoctorSeverity, EditableJobConfig,
    JobAction, KeepAliveSetting, ServiceRuntimeDetail,
};
use crate::core::plist_store::{
    default_backup_dir, effective_program, expand_tilde_in_plist, LoadedPlistFile,
};

const LAUNCHD_DEFAULT_PATH: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin"];
const EXTRA_HINTS_PATH: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin"];

pub fn diagnose_job(
    file: &LoadedPlistFile,
    snapshot: Option<&DomainSnapshot>,
    runtime: Option<&ServiceRuntimeDetail>,
    uid: u32,
) -> Vec<DoctorIssue> {
    let mut issues = Vec::new();
    let plist_path_str = file.plist_path.to_string_lossy().into_owned();
    let label = file.label.clone();

    // 1. Invalid plist syntax or missing required keys
    if let Some(err) = &file.parse_error {
        issues.push(DoctorIssue {
            id: format!("{label}:INVALID_PLIST"),
            label: label.clone(),
            plist_path: plist_path_str.clone(),
            code: "INVALID_PLIST".to_string(),
            severity: DoctorSeverity::Error,
            title_zh: "Plist 配置无效或缺少必需字段".to_string(),
            title_en: "Invalid plist or missing required keys".to_string(),
            detail_zh: format!("无法按有效 LaunchAgent 解析该文件：{err}"),
            detail_en: format!("Cannot parse as a valid LaunchAgent: {err}"),
            fix: None,
        });
    }

    // 2. Plist file permissions check (group/world writable)
    if let Ok(meta) = fs::metadata(&file.plist_path) {
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o022 != 0 {
            issues.push(DoctorIssue {
                id: format!("{label}:PLIST_PERMISSIONS"),
                label: label.clone(),
                plist_path: plist_path_str.clone(),
                code: "PLIST_PERMISSIONS".to_string(),
                severity: DoctorSeverity::Error,
                title_zh: format!("Plist 权限过宽（当前 {:04o}）", mode),
                title_en: format!("Plist permissions too permissive (currently {:04o})", mode),
                detail_zh: "launchd 拒绝加载对组或其他用户可写的 plist，建议修改为 0644。".to_string(),
                detail_en: "launchd rejects group/world-writable plists. Set permissions to 0644.".to_string(),
                fix: Some(DoctorFixAction {
                    fix: DoctorFixKind::ChmodPlist {
                        plist_path: plist_path_str.clone(),
                    },
                    label_zh: "修复权限为 0644".to_string(),
                    label_en: "Fix permissions to 0644".to_string(),
                    preview_command: format!(
                        "chmod 0644 {}",
                        shell_quote_display(&plist_path_str)
                    ),
                }),
            });
        }
    }

    let Some(cfg) = &file.config else {
        return issues;
    };

    // 3. Unexpanded tilde (~) check
    let tilde_fields = find_tilde_fields(cfg);
    if !tilde_fields.is_empty() {
        let joined = tilde_fields.join(", ");
        issues.push(DoctorIssue {
            id: format!("{label}:TILDE_PATH"),
            label: label.clone(),
            plist_path: plist_path_str.clone(),
            code: "TILDE_PATH".to_string(),
            severity: DoctorSeverity::Error,
            title_zh: "路径包含未展开的 ~ 符号".to_string(),
            title_en: "Path contains unexpanded tilde (~)".to_string(),
            detail_zh: format!(
                "launchd 不会自动展开 ~，受影响字段：{joined}。请替换为绝对路径。"
            ),
            detail_en: format!(
                "launchd does not expand '~'. Affected keys: {joined}. Use absolute paths instead."
            ),
            fix: Some(DoctorFixAction {
                fix: DoctorFixKind::ExpandTilde {
                    plist_path: plist_path_str.clone(),
                },
                label_zh: "自动展开 ~ 并备份保存".to_string(),
                label_en: "Expand ~ to home path (with backup)".to_string(),
                preview_command: format!(
                    "Rewrite ~ -> $HOME in {} (auto-backup first)",
                    shell_quote_display(&plist_path_str)
                ),
            }),
        });
    }

    // 4, 5, 6. Executable existence, +x bit, and macOS quarantine check
    if let Some(raw_prog) = effective_program(cfg) {
        if !raw_prog.starts_with('~') {
            match resolve_executable(&raw_prog) {
                ExecutableResolution::Found(prog_path) => {
                    let prog_str = prog_path.to_string_lossy().into_owned();
                    if let Ok(meta) = fs::metadata(&prog_path) {
                        if meta.is_file() && (meta.permissions().mode() & 0o111 == 0) {
                            issues.push(DoctorIssue {
                                id: format!("{label}:NOT_EXECUTABLE"),
                                label: label.clone(),
                                plist_path: plist_path_str.clone(),
                                code: "NOT_EXECUTABLE".to_string(),
                                severity: DoctorSeverity::Error,
                                title_zh: "目标程序缺少可执行权限 (+x)".to_string(),
                                title_en: "Target program is not executable (+x missing)".to_string(),
                                detail_zh: format!("文件 {prog_str} 存在但没有执行权限，launchd 将以退出码 78/126 失败。"),
                                detail_en: format!("File {prog_str} exists without execute bit; launchd will fail with exit 78/126."),
                                fix: Some(DoctorFixAction {
                                    fix: DoctorFixKind::ChmodExecutable {
                                        path: prog_str.clone(),
                                    },
                                    label_zh: "添加可执行权限 (+x)".to_string(),
                                    label_en: "Add execute permission (+x)".to_string(),
                                    preview_command: format!(
                                        "chmod +x {}",
                                        shell_quote_display(&prog_str)
                                    ),
                                }),
                            });
                        }
                    }

                    if has_quarantine_xattr(&prog_path) {
                        issues.push(DoctorIssue {
                            id: format!("{label}:QUARANTINED_BINARY"),
                            label: label.clone(),
                            plist_path: plist_path_str.clone(),
                            code: "QUARANTINED_BINARY".to_string(),
                            severity: DoctorSeverity::Error,
                            title_zh: "目标程序带有 macOS 隔离属性 (quarantine)".to_string(),
                            title_en: "Target binary is quarantined by Gatekeeper".to_string(),
                            detail_zh: format!("文件 {prog_str} 带有 com.apple.quarantine 标记，后台执行可能被系统静默拦截。"),
                            detail_en: format!("File {prog_str} has com.apple.quarantine set and may be silently blocked in background execution."),
                            fix: Some(DoctorFixAction {
                                fix: DoctorFixKind::RemoveQuarantine {
                                    path: prog_str.clone(),
                                },
                                label_zh: "移除隔离属性".to_string(),
                                label_en: "Remove quarantine attribute".to_string(),
                                preview_command: format!(
                                    "xattr -d com.apple.quarantine {}",
                                    shell_quote_display(&prog_str)
                                ),
                            }),
                        });
                    }
                }
                ExecutableResolution::FoundOutsideLaunchdPath(found_path) => {
                    issues.push(DoctorIssue {
                        id: format!("{label}:MISSING_PROGRAM"),
                        label: label.clone(),
                        plist_path: plist_path_str.clone(),
                        code: "MISSING_PROGRAM".to_string(),
                        severity: DoctorSeverity::Error,
                        title_zh: format!("程序名未写绝对路径：{raw_prog}"),
                        title_en: format!("Relative command not in launchd PATH: {raw_prog}"),
                        detail_zh: format!(
                            "launchd 默认 PATH 仅含 /usr/bin:/bin:/usr/sbin:/sbin，找不到 {raw_prog}；探测到位于 {}，请改为绝对路径。",
                            found_path.display()
                        ),
                        detail_en: format!(
                            "launchd's default PATH excludes Homebrew/local paths. Found at {}; use the absolute path.",
                            found_path.display()
                        ),
                        fix: None,
                    });
                }
                ExecutableResolution::Missing => {
                    issues.push(DoctorIssue {
                        id: format!("{label}:MISSING_PROGRAM"),
                        label: label.clone(),
                        plist_path: plist_path_str.clone(),
                        code: "MISSING_PROGRAM".to_string(),
                        severity: DoctorSeverity::Error,
                        title_zh: "目标程序不存在".to_string(),
                        title_en: "Program executable not found".to_string(),
                        detail_zh: format!("找不到可执行文件：{raw_prog}"),
                        detail_en: format!("Executable does not exist on disk: {raw_prog}"),
                        fix: None,
                    });
                }
            }
        }
    }

    // 7. Missing log parent directory check
    let mut checked_dirs = Vec::new();
    for (key, maybe_path) in [
        ("StandardOutPath", cfg.standard_out_path.as_deref()),
        ("StandardErrorPath", cfg.standard_error_path.as_deref()),
    ] {
        if let Some(p) = maybe_path.filter(|s| !s.trim().is_empty() && !s.starts_with('~')) {
            if let Some(parent) = Path::new(p).parent() {
                if !parent.as_os_str().is_empty()
                    && !parent.exists()
                    && !checked_dirs.contains(&parent.to_path_buf())
                {
                    checked_dirs.push(parent.to_path_buf());
                    let dir_str = parent.to_string_lossy().into_owned();
                    issues.push(DoctorIssue {
                        id: format!("{label}:MISSING_LOG_DIR:{key}"),
                        label: label.clone(),
                        plist_path: plist_path_str.clone(),
                        code: "MISSING_LOG_DIR".to_string(),
                        severity: DoctorSeverity::Warning,
                        title_zh: "日志目录不存在".to_string(),
                        title_en: "Log parent directory does not exist".to_string(),
                        detail_zh: format!("{key} 指向的父目录 {dir_str} 不存在，launchd 无法写入日志。"),
                        detail_en: format!("Parent folder {dir_str} for {key} does not exist; launchd will not create it."),
                        fix: Some(DoctorFixAction {
                            fix: DoctorFixKind::CreateLogDir {
                                dir_path: dir_str.clone(),
                            },
                            label_zh: "创建日志目录".to_string(),
                            label_en: "Create log directory".to_string(),
                            preview_command: format!("mkdir -p {}", shell_quote_display(&dir_str)),
                        }),
                    });
                }
            }
        }
    }

    // 8. Restart / crash loop check
    if let Some(rt) = runtime {
        let spawn_failed_loop = rt.in_penalty_box
            || (rt.state.as_deref() == Some("spawn scheduled")
                && rt.job_state.as_deref() == Some("spawn failed"))
            || (matches!(
                cfg.keep_alive,
                KeepAliveSetting::Always | KeepAliveSetting::Conditional { .. }
            ) && rt.runs.unwrap_or(0) >= 5
                && rt.last_exit.as_ref().map(|e| e.is_error).unwrap_or(false));

        if spawn_failed_loop {
            let svc = service_target(uid, &label);
            issues.push(DoctorIssue {
                id: format!("{label}:RESTART_LOOP"),
                label: label.clone(),
                plist_path: plist_path_str.clone(),
                code: "RESTART_LOOP".to_string(),
                severity: DoctorSeverity::Error,
                title_zh: "检测到重启循环 / 已被 launchd 限流 (penalty box)".to_string(),
                title_en: "Crash / restart loop detected (throttled in penalty box)".to_string(),
                detail_zh: format!(
                    "任务反复启动失败（状态：{}，已运行 {} 次），建议先卸载并检查日志与配置。",
                    rt.state.as_deref().unwrap_or("unknown"),
                    rt.runs.unwrap_or(0)
                ),
                detail_en: format!(
                    "Job is repeatedly failing to stay running (state: {}, runs: {}). Unload it and inspect logs/config.",
                    rt.state.as_deref().unwrap_or("unknown"),
                    rt.runs.unwrap_or(0)
                ),
                fix: Some(DoctorFixAction {
                    fix: DoctorFixKind::BootoutJob {
                        label: label.clone(),
                    },
                    label_zh: "卸载以停止重试".to_string(),
                    label_en: "Unload to stop retry loop".to_string(),
                    preview_command: format!("launchctl bootout {svc}"),
                }),
            });
        }

        // 9. Loaded path mismatch check
        if let Some(loaded_path) = rt.loaded_path.as_deref() {
            if Path::new(loaded_path) != file.plist_path.as_path() {
                let svc = service_target(uid, &label);
                let dom = domain_target(uid);
                issues.push(DoctorIssue {
                    id: format!("{label}:LOADED_PATH_MISMATCH"),
                    label: label.clone(),
                    plist_path: plist_path_str.clone(),
                    code: "LOADED_PATH_MISMATCH".to_string(),
                    severity: DoctorSeverity::Warning,
                    title_zh: "已加载路径与当前文件不一致".to_string(),
                    title_en: "Loaded plist path differs from file on disk".to_string(),
                    detail_zh: format!("launchd 当前加载的是 {loaded_path}，而非 {plist_path_str}。"),
                    detail_en: format!("launchd loaded {loaded_path} instead of {plist_path_str}."),
                    fix: Some(DoctorFixAction {
                        fix: DoctorFixKind::ReloadJob {
                            label: label.clone(),
                            plist_path: plist_path_str.clone(),
                        },
                        label_zh: "重新加载当前 plist".to_string(),
                        label_en: "Reload from this plist".to_string(),
                        preview_command: format!(
                            "launchctl bootout {svc} && launchctl bootstrap {dom} {}",
                            shell_quote_display(&plist_path_str)
                        ),
                    }),
                });
            }
        }
    }

    // 10. Enabled but not loaded check
    if let Some(snap) = snapshot {
        let is_loaded = snap.services.contains_key(&label);
        let override_disabled = snap.disabled.get(&label).copied();
        let effective_disabled = match override_disabled {
            Some(d) => d,
            None => cfg.disabled.unwrap_or(false),
        };
        if file.parse_error.is_none() && !is_loaded && !effective_disabled {
            let dom = domain_target(uid);
            issues.push(DoctorIssue {
                id: format!("{label}:ENABLED_NOT_LOADED"),
                label: label.clone(),
                plist_path: plist_path_str.clone(),
                code: "ENABLED_NOT_LOADED".to_string(),
                severity: DoctorSeverity::Warning,
                title_zh: "任务已启用但尚未加载到 launchd".to_string(),
                title_en: "Job is enabled but not loaded into launchd".to_string(),
                detail_zh: "磁盘上的 plist 未被禁用，但当前登录会话中没有注册该任务。".to_string(),
                detail_en: "This plist is not disabled, yet it is not currently bootstrapped into your GUI session.".to_string(),
                fix: Some(DoctorFixAction {
                    fix: DoctorFixKind::BootstrapJob {
                        label: label.clone(),
                        plist_path: plist_path_str.clone(),
                    },
                    label_zh: "立即加载 (Bootstrap)".to_string(),
                    label_en: "Load now (Bootstrap)".to_string(),
                    preview_command: format!(
                        "launchctl bootstrap {dom} {}",
                        shell_quote_display(&plist_path_str)
                    ),
                }),
            });
        }
    }

    // Label vs filename mismatch warning (helpful best practice)
    if let Some(stem) = file.plist_path.file_stem().and_then(|s| s.to_str()) {
        if stem != label && file.parse_error.is_none() {
            issues.push(DoctorIssue {
                id: format!("{label}:FILENAME_MISMATCH"),
                label: label.clone(),
                plist_path: plist_path_str,
                code: "FILENAME_MISMATCH".to_string(),
                severity: DoctorSeverity::Warning,
                title_zh: "文件名与 Label 不一致".to_string(),
                title_en: "Filename does not match Label".to_string(),
                detail_zh: format!("文件名为 {}，但内部 Label 为 {}，建议保持一致便于排查。", file.file_name, label),
                detail_en: format!("File is named {} while Label is {}. Matching them avoids confusion.", file.file_name, label),
                fix: None,
            });
        }
    }

    issues
}

enum ExecutableResolution {
    Found(PathBuf),
    FoundOutsideLaunchdPath(PathBuf),
    Missing,
}

fn resolve_executable(raw: &str) -> ExecutableResolution {
    let p = Path::new(raw);
    if p.is_absolute() {
        return if p.exists() {
            ExecutableResolution::Found(p.to_path_buf())
        } else {
            ExecutableResolution::Missing
        };
    }

    for dir in LAUNCHD_DEFAULT_PATH {
        let candidate = Path::new(dir).join(raw);
        if candidate.exists() {
            return ExecutableResolution::Found(candidate);
        }
    }

    for dir in EXTRA_HINTS_PATH {
        let candidate = Path::new(dir).join(raw);
        if candidate.exists() {
            return ExecutableResolution::FoundOutsideLaunchdPath(candidate);
        }
    }

    ExecutableResolution::Missing
}

fn find_tilde_fields(cfg: &EditableJobConfig) -> Vec<&'static str> {
    let mut fields = Vec::new();
    let has_tilde = |s: &str| s == "~" || s.starts_with("~/");

    if cfg.program.as_deref().map(has_tilde).unwrap_or(false) {
        fields.push("Program");
    }
    if cfg.program_arguments.iter().any(|a| has_tilde(a)) {
        fields.push("ProgramArguments");
    }
    if cfg.working_directory.as_deref().map(has_tilde).unwrap_or(false) {
        fields.push("WorkingDirectory");
    }
    if cfg.standard_out_path.as_deref().map(has_tilde).unwrap_or(false) {
        fields.push("StandardOutPath");
    }
    if cfg.standard_error_path.as_deref().map(has_tilde).unwrap_or(false) {
        fields.push("StandardErrorPath");
    }
    if cfg.watch_paths.iter().any(|p| has_tilde(p)) {
        fields.push("WatchPaths");
    }
    fields
}

#[cfg(target_os = "macos")]
pub fn has_quarantine_xattr(path: &Path) -> bool {
    let Ok(c_path) = CString::new(path.to_string_lossy().as_bytes()) else {
        return false;
    };
    let Ok(c_attr) = CString::new("com.apple.quarantine") else {
        return false;
    };
    let res = unsafe {
        libc::getxattr(
            c_path.as_ptr(),
            c_attr.as_ptr(),
            std::ptr::null_mut(),
            0,
            0,
            0,
        )
    };
    res >= 0
}

#[cfg(not(target_os = "macos"))]
pub fn has_quarantine_xattr(_path: &Path) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn remove_quarantine_xattr(path: &Path) -> Result<(), String> {
    let c_path = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| "Invalid path containing NUL byte".to_string())?;
    let c_attr = CString::new("com.apple.quarantine").unwrap();
    let res = unsafe { libc::removexattr(c_path.as_ptr(), c_attr.as_ptr(), 0) };
    if res == 0 {
        Ok(())
    } else {
        Err(format!(
            "Failed to remove com.apple.quarantine: {}",
            std::io::Error::last_os_error()
        ))
    }
}

#[cfg(not(target_os = "macos"))]
fn remove_quarantine_xattr(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub fn apply_fix(fix: &DoctorFixKind, uid: u32) -> ActionResult {
    match fix {
        DoctorFixKind::ChmodExecutable { path } => {
            let cmd = format!("chmod +x {}", shell_quote_display(path));
            let res = (|| -> Result<(), String> {
                let meta = fs::metadata(path).map_err(|e| e.to_string())?;
                let new_mode = (meta.permissions().mode() & 0o7777) | 0o111;
                fs::set_permissions(path, fs::Permissions::from_mode(new_mode))
                    .map_err(|e| e.to_string())
            })();
            result_from_unit(cmd, res)
        }
        DoctorFixKind::RemoveQuarantine { path } => {
            let cmd = format!("xattr -d com.apple.quarantine {}", shell_quote_display(path));
            result_from_unit(cmd, remove_quarantine_xattr(Path::new(path)))
        }
        DoctorFixKind::ExpandTilde { plist_path } => {
            let cmd = format!("Expand ~ -> $HOME in {}", shell_quote_display(plist_path));
            let res = (|| -> Result<(), String> {
                let home = dirs::home_dir()
                    .ok_or_else(|| "Unable to resolve home directory".to_string())?;
                let backups = default_backup_dir()?;
                expand_tilde_in_plist(Path::new(plist_path), &home, &backups)?;
                Ok(())
            })();
            result_from_unit(cmd, res)
        }
        DoctorFixKind::ChmodPlist { plist_path } => {
            let cmd = format!("chmod 0644 {}", shell_quote_display(plist_path));
            let res = fs::set_permissions(plist_path, fs::Permissions::from_mode(0o644))
                .map_err(|e| e.to_string());
            result_from_unit(cmd, res)
        }
        DoctorFixKind::CreateLogDir { dir_path } => {
            let cmd = format!("mkdir -p {}", shell_quote_display(dir_path));
            let res = fs::create_dir_all(dir_path).map_err(|e| e.to_string());
            result_from_unit(cmd, res)
        }
        DoctorFixKind::BootstrapJob { label, plist_path } => {
            execute_action(uid, label, plist_path, JobAction::Load)
        }
        DoctorFixKind::ReloadJob { label, plist_path } => {
            execute_action(uid, label, plist_path, JobAction::Reload)
        }
        DoctorFixKind::BootoutJob { label } => execute_action(uid, label, "", JobAction::Unload),
    }
}

fn result_from_unit(cmd: String, res: Result<(), String>) -> ActionResult {
    match res {
        Ok(()) => ActionResult {
            ok: true,
            commands: vec![cmd],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            explanation_zh: None,
            explanation_en: None,
        },
        Err(err) => ActionResult {
            ok: false,
            commands: vec![cmd],
            stdout: String::new(),
            stderr: err.clone(),
            exit_code: Some(1),
            explanation_zh: Some(format!("修复失败：{err}")),
            explanation_en: Some(format!("Fix failed: {err}")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::plist_store::{load_plist_file, serialize_dict_to_xml};
    use plist::{Dictionary, Value};
    use tempfile::tempdir;

    #[test]
    fn detects_permissions_tilde_non_exec_missing_log_dir_and_unloaded() {
        let dir = tempdir().unwrap();
        let script = dir.path().join("job.sh");
        fs::write(&script, "#!/bin/sh\necho hi\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).unwrap(); // not +x

        let plist_path = dir.path().join("com.example.sick.plist");
        let missing_log = dir.path().join("no_such_dir/out.log");
        let mut dict = Dictionary::new();
        dict.insert("Label".into(), Value::String("com.example.sick".into()));
        dict.insert(
            "ProgramArguments".into(),
            Value::Array(vec![
                Value::String(script.to_string_lossy().into_owned()),
                Value::String("~/arg.txt".into()),
            ]),
        );
        dict.insert(
            "StandardOutPath".into(),
            Value::String(missing_log.to_string_lossy().into_owned()),
        );
        fs::write(&plist_path, serialize_dict_to_xml(&dict).unwrap()).unwrap();
        fs::set_permissions(&plist_path, fs::Permissions::from_mode(0o666)).unwrap();

        let loaded = load_plist_file(&plist_path);
        let empty_snap = DomainSnapshot::default();
        let issues = diagnose_job(&loaded, Some(&empty_snap), None, 501);
        let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();

        assert!(codes.contains(&"PLIST_PERMISSIONS"));
        assert!(codes.contains(&"TILDE_PATH"));
        assert!(codes.contains(&"NOT_EXECUTABLE"));
        assert!(codes.contains(&"MISSING_LOG_DIR"));
        assert!(codes.contains(&"ENABLED_NOT_LOADED"));

        // Verify chmod fixes actually work
        let res_perm = apply_fix(
            &DoctorFixKind::ChmodPlist {
                plist_path: plist_path.to_string_lossy().into_owned(),
            },
            501,
        );
        assert!(res_perm.ok);
        assert_eq!(
            fs::metadata(&plist_path).unwrap().permissions().mode() & 0o777,
            0o644
        );

        let res_exec = apply_fix(
            &DoctorFixKind::ChmodExecutable {
                path: script.to_string_lossy().into_owned(),
            },
            501,
        );
        assert!(res_exec.ok);
        assert!(fs::metadata(&script).unwrap().permissions().mode() & 0o111 != 0);

        let res_log = apply_fix(
            &DoctorFixKind::CreateLogDir {
                dir_path: missing_log.parent().unwrap().to_string_lossy().into_owned(),
            },
            501,
        );
        assert!(res_log.ok);
        assert!(missing_log.parent().unwrap().is_dir());
    }

    #[test]
    fn detects_penalty_box_restart_loop() {
        let dir = tempdir().unwrap();
        let plist_path = dir.path().join("com.example.loop.plist");
        let mut dict = Dictionary::new();
        dict.insert("Label".into(), Value::String("com.example.loop".into()));
        dict.insert("Program".into(), Value::String("/bin/ls".into()));
        dict.insert("KeepAlive".into(), Value::Boolean(true));
        fs::write(&plist_path, serialize_dict_to_xml(&dict).unwrap()).unwrap();

        let loaded = load_plist_file(&plist_path);
        let rt = ServiceRuntimeDetail {
            loaded: true,
            state: Some("spawn scheduled".into()),
            job_state: Some("spawn failed".into()),
            pid: None,
            runs: Some(12),
            last_exit: None,
            loaded_path: Some(plist_path.to_string_lossy().into_owned()),
            run_interval_secs: None,
            minimum_runtime_secs: Some(10),
            exit_timeout_secs: Some(5),
            stdout_path: None,
            stderr_path: None,
            properties: vec!["keepalive".into(), "penalty box".into()],
            in_penalty_box: true,
            raw_output: String::new(),
        };

        let issues = diagnose_job(&loaded, None, Some(&rt), 501);
        assert!(issues.iter().any(|i| i.code == "RESTART_LOOP"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn detects_and_removes_quarantine_xattr() {
        let dir = tempdir().unwrap();
        let bin = dir.path().join("tool");
        fs::write(&bin, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();

        let c_path = CString::new(bin.to_string_lossy().as_bytes()).unwrap();
        let c_attr = CString::new("com.apple.quarantine").unwrap();
        let val = b"0081;65a00000;Safari;1234";
        let rc = unsafe {
            libc::setxattr(
                c_path.as_ptr(),
                c_attr.as_ptr(),
                val.as_ptr() as *const libc::c_void,
                val.len(),
                0,
                0,
            )
        };
        assert_eq!(rc, 0);
        assert!(has_quarantine_xattr(&bin));

        let fix_res = apply_fix(
            &DoctorFixKind::RemoveQuarantine {
                path: bin.to_string_lossy().into_owned(),
            },
            501,
        );
        assert!(fix_res.ok);
        assert!(!has_quarantine_xattr(&bin));
    }
}
