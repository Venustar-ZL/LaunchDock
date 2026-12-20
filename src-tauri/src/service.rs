use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use chrono::Local;

use crate::core::doctor;
use crate::core::launchctl::{
    self, current_uid, fetch_domain_snapshot, fetch_service_detail, DomainSnapshot,
};
use crate::core::models::{
    DoctorIssue, DoctorSeverity, JobDetail, JobListResponse, JobStatus, JobSummary,
    ScheduleSummary, ServiceRuntimeDetail,
};
use crate::core::plist_store::{
    effective_program, load_plist_file, user_launch_agents_dir, LoadedPlistFile,
};
use crate::core::prefs;
use crate::core::schedule;

#[derive(Default)]
pub struct PlistCache {
    entries: Mutex<HashMap<PathBuf, (Option<SystemTime>, u64, LoadedPlistFile)>>,
}

impl PlistCache {
    pub fn scan(&self, dir: &Path) -> Result<Vec<LoadedPlistFile>, String> {
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let read_dir = fs::read_dir(dir)
            .map_err(|e| format!("Failed to read LaunchAgents directory {}: {e}", dir.display()))?;

        let mut seen = HashSet::new();
        let mut results = Vec::new();
        let mut cache = self.entries.lock().unwrap_or_else(|e| e.into_inner());

        for entry in read_dir.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !ext.eq_ignore_ascii_case("plist") {
                continue;
            }

            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let mtime = meta.modified().ok();
            let size = meta.len();
            seen.insert(path.clone());

            if let Some((cached_mtime, cached_size, cached_file)) = cache.get(&path) {
                if *cached_mtime == mtime && *cached_size == size {
                    results.push(cached_file.clone());
                    continue;
                }
            }

            let loaded = load_plist_file(&path);
            cache.insert(path, (mtime, size, loaded.clone()));
            results.push(loaded);
        }

        cache.retain(|k, _| seen.contains(k));
        results.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
        Ok(results)
    }

    pub fn invalidate(&self, path: &Path) {
        if let Ok(mut cache) = self.entries.lock() {
            cache.remove(path);
        }
    }
}

pub fn build_job_list(cache: &PlistCache) -> Result<JobListResponse, String> {
    let uid = current_uid();
    let agents_dir = user_launch_agents_dir()?;
    let files = cache.scan(&agents_dir)?;
    let prefs = prefs::load_prefs();
    let pinned_set: HashSet<&str> = prefs.pinned_labels.iter().map(String::as_str).collect();

    let (snapshot, launchctl_error) = match fetch_domain_snapshot(uid) {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(e)),
    };

    let now = Local::now();
    let jobs: Vec<JobSummary> = files
        .iter()
        .map(|f| build_job_summary(f, snapshot.as_ref(), None, &pinned_set, uid, now))
        .collect();

    Ok(JobListResponse {
        uid,
        agents_dir: agents_dir.to_string_lossy().into_owned(),
        refreshed_at: now.format("%H:%M:%S").to_string(),
        jobs,
        launchctl_error,
    })
}

pub fn build_job_detail(cache: &PlistCache, label: &str) -> Result<JobDetail, String> {
    let uid = current_uid();
    let agents_dir = user_launch_agents_dir()?;
    let files = cache.scan(&agents_dir)?;
    let file = files
        .into_iter()
        .find(|f| f.label == label)
        .ok_or_else(|| format!("Job '{label}' not found in {}", agents_dir.display()))?;

    let snapshot = fetch_domain_snapshot(uid).ok();
    let runtime = fetch_service_detail(uid, label).ok().flatten();
    let prefs = prefs::load_prefs();
    let pinned_set: HashSet<&str> = prefs.pinned_labels.iter().map(String::as_str).collect();
    let now = Local::now();

    let doctor_issues = doctor::diagnose_job(&file, snapshot.as_ref(), runtime.as_ref(), uid);
    let mut summary = build_job_summary(
        &file,
        snapshot.as_ref(),
        runtime.as_ref(),
        &pinned_set,
        uid,
        now,
    );
    summary.issue_count = doctor_issues.len();
    summary.error_issue_count = doctor_issues
        .iter()
        .filter(|i| i.severity == DoctorSeverity::Error)
        .count();

    let same_log_stream = match (
        file.config.as_ref().and_then(|c| c.standard_out_path.as_deref()),
        file.config.as_ref().and_then(|c| c.standard_error_path.as_deref()),
    ) {
        (Some(o), Some(e)) => !o.is_empty() && o == e,
        _ => false,
    };

    Ok(JobDetail {
        summary,
        config: file.config,
        runtime,
        raw_plist_preview: file.raw_xml_preview,
        doctor_issues,
        same_log_stream,
    })
}

pub fn run_doctor_for_all(cache: &PlistCache) -> Result<Vec<DoctorIssue>, String> {
    let uid = current_uid();
    let agents_dir = user_launch_agents_dir()?;
    let files = cache.scan(&agents_dir)?;
    let snapshot = fetch_domain_snapshot(uid).ok();

    let mut all_issues = Vec::new();
    for file in &files {
        // Fetch per-service runtime only for loaded services so Doctor detects penalty box & path mismatch
        let is_loaded = snapshot
            .as_ref()
            .map(|s| s.services.contains_key(&file.label))
            .unwrap_or(false);
        let runtime = if is_loaded {
            fetch_service_detail(uid, &file.label).ok().flatten()
        } else {
            None
        };
        let mut job_issues = doctor::diagnose_job(file, snapshot.as_ref(), runtime.as_ref(), uid);
        all_issues.append(&mut job_issues);
    }

    // Errors first, then warnings, then by label
    all_issues.sort_by(|a, b| {
        let sev_rank = |s: DoctorSeverity| match s {
            DoctorSeverity::Error => 0,
            DoctorSeverity::Warning => 1,
        };
        sev_rank(a.severity)
            .cmp(&sev_rank(b.severity))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    Ok(all_issues)
}

pub fn find_plist_path_by_label(cache: &PlistCache, label: &str) -> Result<PathBuf, String> {
    let agents_dir = user_launch_agents_dir()?;
    let files = cache.scan(&agents_dir)?;
    files
        .into_iter()
        .find(|f| f.label == label)
        .map(|f| f.plist_path)
        .ok_or_else(|| format!("Job '{label}' not found in {}", agents_dir.display()))
}

fn build_job_summary(
    file: &LoadedPlistFile,
    snapshot: Option<&DomainSnapshot>,
    runtime: Option<&ServiceRuntimeDetail>,
    pinned_set: &HashSet<&str>,
    uid: u32,
    now: chrono::DateTime<Local>,
) -> JobSummary {
    let svc_entry = snapshot.and_then(|s| s.services.get(&file.label));
    let loaded = svc_entry.is_some() || runtime.map(|r| r.loaded).unwrap_or(false);
    let override_disabled = snapshot.and_then(|s| s.disabled.get(&file.label).copied());
    let plist_disabled = file
        .config
        .as_ref()
        .and_then(|c| c.disabled)
        .unwrap_or(false);
    let disabled = match override_disabled {
        Some(d) => d,
        None => !loaded && plist_disabled,
    };

    let pid = runtime
        .and_then(|r| r.pid)
        .or_else(|| svc_entry.and_then(|e| e.pid));

    let last_exit_code = runtime
        .and_then(|r| r.last_exit.as_ref().and_then(|e| e.code))
        .or_else(|| svc_entry.and_then(|e| e.last_exit_code));

    let last_exit_raw = runtime
        .and_then(|r| r.last_exit.as_ref().map(|e| e.raw.clone()))
        .or_else(|| svc_entry.map(|e| e.last_exit_raw.clone()));

    let status = compute_status(
        file.parse_error.is_some(),
        loaded,
        disabled,
        pid,
        last_exit_code,
        runtime,
    );

    let program = file.config.as_ref().and_then(effective_program);
    let schedule = match &file.config {
        Some(cfg) => schedule::describe_schedule(cfg, now),
        None => ScheduleSummary {
            zh: "配置无效".to_string(),
            en: "Invalid configuration".to_string(),
            next_run_iso: None,
            next_run_display_zh: None,
            next_run_display_en: None,
            triggers: Vec::new(),
        },
    };

    // Fast static + domain doctor count for list badges (zero extra launchctl forks)
    let quick_issues = doctor::diagnose_job(file, snapshot, runtime, uid);
    let issue_count = quick_issues.len();
    let error_issue_count = quick_issues
        .iter()
        .filter(|i| i.severity == DoctorSeverity::Error)
        .count();

    JobSummary {
        label: file.label.clone(),
        plist_path: file.plist_path.to_string_lossy().into_owned(),
        file_name: file.file_name.clone(),
        status,
        pid,
        last_exit_code,
        last_exit_raw,
        loaded,
        disabled,
        pinned: pinned_set.contains(file.label.as_str()),
        program,
        schedule,
        parse_error: file.parse_error.clone(),
        issue_count,
        error_issue_count,
    }
}

pub fn compute_status(
    has_parse_error: bool,
    loaded: bool,
    disabled: bool,
    pid: Option<u32>,
    last_exit_code: Option<i32>,
    runtime: Option<&ServiceRuntimeDetail>,
) -> JobStatus {
    if has_parse_error {
        return JobStatus::InvalidConfig;
    }
    if pid.is_some() {
        return JobStatus::Running;
    }
    if disabled {
        return JobStatus::Disabled;
    }
    if !loaded {
        return JobStatus::NotLoaded;
    }

    let runtime_failed = runtime
        .map(|r| {
            r.in_penalty_box
                || r.job_state.as_deref() == Some("spawn failed")
                || r.last_exit.as_ref().map(|e| e.is_error).unwrap_or(false)
        })
        .unwrap_or(false);

    let exit_failed = last_exit_code
        .map(|c| c != 0 && c != -15)
        .unwrap_or(false);

    if runtime_failed || exit_failed {
        JobStatus::Failed
    } else {
        JobStatus::Waiting
    }
}

pub fn quick_refresh_summary(cache: &PlistCache) -> (Vec<JobSummary>, Option<String>) {
    match build_job_list(cache) {
        Ok(resp) => (resp.jobs, resp.launchctl_error),
        Err(e) => (Vec::new(), Some(e)),
    }
}

pub fn execute_job_action(
    cache: &PlistCache,
    label: &str,
    action: crate::core::models::JobAction,
) -> Result<crate::core::models::ActionResult, String> {
    let uid = current_uid();
    let path = find_plist_path_by_label(cache, label)?;
    let path_str = path.to_string_lossy().into_owned();
    Ok(launchctl::execute_action(uid, label, &path_str, action))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_precedence_matches_spec() {
        assert_eq!(
            compute_status(true, true, false, Some(10), Some(0), None),
            JobStatus::InvalidConfig
        );
        assert_eq!(
            compute_status(false, true, false, Some(1234), Some(78), None),
            JobStatus::Running
        );
        assert_eq!(
            compute_status(false, true, true, None, Some(78), None),
            JobStatus::Disabled
        );
        assert_eq!(
            compute_status(false, false, false, None, None, None),
            JobStatus::NotLoaded
        );
        assert_eq!(
            compute_status(false, true, false, None, Some(78), None),
            JobStatus::Failed
        );
        assert_eq!(
            compute_status(false, true, false, None, Some(-15), None),
            JobStatus::Waiting
        );
        assert_eq!(
            compute_status(false, true, false, None, Some(0), None),
            JobStatus::Waiting
        );
    }

    #[test]
    #[ignore = "reads live user ~/Library/LaunchAgents and launchctl gui/<uid>"]
    fn live_macos_smoke_scan() {
        let cache = PlistCache::default();
        let list = build_job_list(&cache).expect("build_job_list failed");
        assert!(
            list.launchctl_error.is_none(),
            "launchctl error: {:?}",
            list.launchctl_error
        );
        println!(
            "Live scan: uid={} dir={} jobs={}",
            list.uid,
            list.agents_dir,
            list.jobs.len()
        );
        for j in &list.jobs {
            println!(
                "  - {} [{:?}] pid={:?} loaded={} disabled={} issues={} parse_err={:?} schedule={}",
                j.label, j.status, j.pid, j.loaded, j.disabled, j.issue_count, j.parse_error, j.schedule.en
            );
        }
        let issues = run_doctor_for_all(&cache).expect("run_doctor_for_all failed");
        println!("Doctor total issues: {}", issues.len());
    }
}
