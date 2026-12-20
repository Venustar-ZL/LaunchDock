use std::path::Path;
use std::process::Command;

use tauri::{AppHandle, State};

use crate::core::doctor;
use crate::core::launchctl::{self, current_uid};
use crate::core::logs;
use crate::core::models::{
    ActionResult, AppPrefs, BackupEntry, CommandPreview, CreateJobRequest, DoctorFixKind,
    DoctorIssue, EditableJobConfig, JobAction, JobDetail, JobListResponse, LogChunk, LogStream,
    PlistDiffPreview, SaveResult,
};
use crate::core::plist_store::{
    default_backup_dir, list_backups_for_label, preview_plist_patch, restore_backup_file,
    save_plist_with_backup, user_launch_agents_dir,
};
use crate::core::prefs;
use crate::core::templates;
use crate::service::{
    build_job_detail, build_job_list, find_plist_path_by_label, run_doctor_for_all,
};
use crate::tray;
use crate::AppState;

#[tauri::command]
pub async fn list_jobs(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<JobListResponse, String> {
    let cache = state.plist_cache.clone();
    let resp = tauri::async_runtime::spawn_blocking(move || build_job_list(&cache))
        .await
        .map_err(|e| format!("Task join error: {e}"))??;
    tray::sync_tray_from_jobs(&app, &resp.jobs);
    Ok(resp)
}

#[tauri::command]
pub async fn get_job_detail(
    state: State<'_, AppState>,
    label: String,
) -> Result<JobDetail, String> {
    let cache = state.plist_cache.clone();
    tauri::async_runtime::spawn_blocking(move || build_job_detail(&cache, &label))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub fn preview_action(
    state: State<'_, AppState>,
    label: String,
    action: JobAction,
) -> Result<CommandPreview, String> {
    let uid = current_uid();
    let path = find_plist_path_by_label(&state.plist_cache, &label)?;
    Ok(launchctl::build_action_preview(
        uid,
        &label,
        &path.to_string_lossy(),
        action,
    ))
}

#[tauri::command]
pub async fn execute_action(
    app: AppHandle,
    state: State<'_, AppState>,
    label: String,
    action: JobAction,
) -> Result<ActionResult, String> {
    let cache = state.plist_cache.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let uid = current_uid();
        let path = find_plist_path_by_label(&cache, &label)?;
        Ok::<_, String>(launchctl::execute_action(
            uid,
            &label,
            &path.to_string_lossy(),
            action,
        ))
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;
    tray::refresh_tray_now(&app);
    Ok(res)
}

#[tauri::command]
pub fn read_job_logs(
    state: State<'_, AppState>,
    label: String,
    stream: LogStream,
    offset: Option<u64>,
) -> Result<LogChunk, String> {
    let detail = build_job_detail(&state.plist_cache, &label)?;
    let log_path = match stream {
        LogStream::Stdout => detail
            .config
            .as_ref()
            .and_then(|c| c.standard_out_path.as_deref())
            .or_else(|| detail.runtime.as_ref().and_then(|r| r.stdout_path.as_deref())),
        LogStream::Stderr => detail
            .config
            .as_ref()
            .and_then(|c| c.standard_error_path.as_deref())
            .or_else(|| detail.runtime.as_ref().and_then(|r| r.stderr_path.as_deref())),
    };
    logs::read_log_chunk(log_path, offset)
}

#[tauri::command]
pub fn preview_job_save(
    state: State<'_, AppState>,
    label: String,
    config: EditableJobConfig,
) -> Result<PlistDiffPreview, String> {
    let path = find_plist_path_by_label(&state.plist_cache, &label)?;
    let backup_dir = default_backup_dir()?;
    preview_plist_patch(&path, &config, &backup_dir)
}

#[tauri::command]
pub fn save_job_config(
    app: AppHandle,
    state: State<'_, AppState>,
    label: String,
    config: EditableJobConfig,
    reload: bool,
) -> Result<SaveResult, String> {
    let path = find_plist_path_by_label(&state.plist_cache, &label)?;
    let backup_dir = default_backup_dir()?;
    let backup_path = save_plist_with_backup(&path, &config, &backup_dir)?;
    state.plist_cache.invalidate(&path);

    let reload_result = if reload {
        let uid = current_uid();
        Some(launchctl::execute_action(
            uid,
            &config.label,
            &path.to_string_lossy(),
            JobAction::Reload,
        ))
    } else {
        None
    };

    tray::refresh_tray_now(&app);

    Ok(SaveResult {
        ok: true,
        plist_path: path.to_string_lossy().into_owned(),
        backup_path: Some(backup_path.to_string_lossy().into_owned()),
        reload_result,
        error: None,
    })
}

#[tauri::command]
pub fn list_job_backups(label: String) -> Result<Vec<BackupEntry>, String> {
    let backup_dir = default_backup_dir()?;
    Ok(list_backups_for_label(&label, &backup_dir))
}

#[tauri::command]
pub fn restore_job_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    label: String,
    backup_file_name: String,
    reload: bool,
) -> Result<SaveResult, String> {
    let path = find_plist_path_by_label(&state.plist_cache, &label)?;
    let backup_dir = default_backup_dir()?;
    let pre_backup = restore_backup_file(&label, &path, &backup_file_name, &backup_dir)?;
    state.plist_cache.invalidate(&path);

    let reload_result = if reload {
        let uid = current_uid();
        Some(launchctl::execute_action(
            uid,
            &label,
            &path.to_string_lossy(),
            JobAction::Reload,
        ))
    } else {
        None
    };

    tray::refresh_tray_now(&app);

    Ok(SaveResult {
        ok: true,
        plist_path: path.to_string_lossy().into_owned(),
        backup_path: Some(pre_backup.to_string_lossy().into_owned()),
        reload_result,
        error: None,
    })
}

#[tauri::command]
pub fn preview_template_xml(request: CreateJobRequest) -> Result<String, String> {
    let home = dirs::home_dir().ok_or_else(|| "Unable to resolve home directory".to_string())?;
    templates::render_template_xml(&request, &home)
}

#[tauri::command]
pub fn create_job_from_template(
    app: AppHandle,
    state: State<'_, AppState>,
    request: CreateJobRequest,
) -> Result<SaveResult, String> {
    let home = dirs::home_dir().ok_or_else(|| "Unable to resolve home directory".to_string())?;
    let agents_dir = user_launch_agents_dir()?;
    let created = templates::create_job_plist(&request, &agents_dir, &home)?;
    state.plist_cache.invalidate(&created);

    let reload_result = if request.load_after_create {
        let uid = current_uid();
        Some(launchctl::execute_action(
            uid,
            request.label.trim(),
            &created.to_string_lossy(),
            JobAction::Load,
        ))
    } else {
        None
    };

    tray::refresh_tray_now(&app);

    Ok(SaveResult {
        ok: true,
        plist_path: created.to_string_lossy().into_owned(),
        backup_path: None,
        reload_result,
        error: None,
    })
}

#[tauri::command]
pub async fn run_doctor_all(state: State<'_, AppState>) -> Result<Vec<DoctorIssue>, String> {
    let cache = state.plist_cache.clone();
    tauri::async_runtime::spawn_blocking(move || run_doctor_for_all(&cache))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub fn apply_doctor_fix(
    app: AppHandle,
    state: State<'_, AppState>,
    fix: DoctorFixKind,
) -> Result<ActionResult, String> {
    let uid = current_uid();
    let res = doctor::apply_fix(&fix, uid);

    match &fix {
        DoctorFixKind::ExpandTilde { plist_path }
        | DoctorFixKind::ChmodPlist { plist_path }
        | DoctorFixKind::BootstrapJob { plist_path, .. }
        | DoctorFixKind::ReloadJob { plist_path, .. } => {
            state.plist_cache.invalidate(Path::new(plist_path));
        }
        _ => {}
    }

    tray::refresh_tray_now(&app);
    Ok(res)
}

#[tauri::command]
pub fn get_prefs() -> AppPrefs {
    prefs::load_prefs()
}

#[tauri::command]
pub fn set_pinned_jobs(app: AppHandle, pinned_labels: Vec<String>) -> Result<AppPrefs, String> {
    let mut current = prefs::load_prefs();
    current.pinned_labels = pinned_labels;
    prefs::save_prefs(&current)?;
    tray::refresh_tray_now(&app);
    Ok(current)
}

#[tauri::command]
pub fn set_locale(locale: String) -> Result<AppPrefs, String> {
    let mut current = prefs::load_prefs();
    current.locale = match locale.as_str() {
        "zh" | "en" | "auto" => locale,
        _ => "auto".to_string(),
    };
    prefs::save_prefs(&current)?;
    Ok(current)
}

#[tauri::command]
pub fn reveal_in_finder(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.is_absolute() || !target.exists() {
        return Err(format!("Path does not exist or is not absolute: {path}"));
    }
    Command::new("/usr/bin/open")
        .args(["-R", &path])
        .status()
        .map_err(|e| format!("Failed to reveal in Finder: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn open_in_default_editor(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.is_absolute() || !target.exists() {
        return Err(format!("Path does not exist or is not absolute: {path}"));
    }
    Command::new("/usr/bin/open")
        .arg(&path)
        .status()
        .map_err(|e| format!("Failed to open file: {e}"))?;
    Ok(())
}
