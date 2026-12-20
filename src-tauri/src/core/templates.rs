use std::path::{Path, PathBuf};

use plist::Dictionary;

use crate::core::models::{
    CreateJobRequest, EditableJobConfig, KeepAliveSetting, TemplateKind,
};
use crate::core::plist_store::{apply_config_patch, atomic_write_plist, serialize_dict_to_xml};

pub fn validate_label(label: &str) -> Result<(), String> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err("Label cannot be empty".to_string());
    }
    if trimmed.starts_with('.') || trimmed.contains("..") || trimmed.contains('/') {
        return Err("Label must not contain '/', '..', or start with '.'".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("Label may only contain ASCII letters, digits, '.', '_', and '-'".to_string());
    }
    Ok(())
}

pub fn build_config_from_request(
    req: &CreateJobRequest,
    home_dir: &Path,
) -> Result<EditableJobConfig, String> {
    validate_label(&req.label)?;
    let label = req.label.trim().to_string();
    let program = req.program.trim();
    if program.is_empty() {
        return Err("Program path cannot be empty".to_string());
    }

    let mut program_arguments = vec![program.to_string()];
    for arg in &req.args {
        if !arg.is_empty() {
            program_arguments.push(arg.clone());
        }
    }

    let default_logs_dir = home_dir.join("Library").join("Logs");
    let default_out = default_logs_dir
        .join(format!("{label}.out.log"))
        .to_string_lossy()
        .into_owned();
    let default_err = default_logs_dir
        .join(format!("{label}.err.log"))
        .to_string_lossy()
        .into_owned();

    let standard_out_path = req
        .standard_out_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(Some(default_out));
    let standard_error_path = req
        .standard_error_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(Some(default_err));

    let (run_at_load, keep_alive, start_interval, start_calendar_intervals, watch_paths) =
        match req.template {
            TemplateKind::ScheduledScript => {
                let interval = if req.start_calendar_intervals.is_empty() {
                    Some(req.start_interval.unwrap_or(3600))
                } else {
                    req.start_interval
                };
                (
                    req.run_at_load,
                    KeepAliveSetting::Unset,
                    interval,
                    req.start_calendar_intervals.clone(),
                    Vec::new(),
                )
            }
            TemplateKind::LoginItem => (
                true,
                KeepAliveSetting::Unset,
                None,
                Vec::new(),
                Vec::new(),
            ),
            TemplateKind::KeepAliveService => (
                true,
                KeepAliveSetting::Always,
                None,
                Vec::new(),
                Vec::new(),
            ),
            TemplateKind::FolderWatcher => {
                let paths: Vec<String> = req
                    .watch_paths
                    .iter()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if paths.is_empty() {
                    return Err("Folder Watcher template requires at least one watch path".to_string());
                }
                (
                    req.run_at_load,
                    KeepAliveSetting::Unset,
                    None,
                    Vec::new(),
                    paths,
                )
            }
        };

    Ok(EditableJobConfig {
        label,
        program: None,
        program_arguments,
        run_at_load,
        keep_alive,
        start_interval,
        start_calendar_intervals,
        working_directory: req
            .working_directory
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        standard_out_path,
        standard_error_path,
        watch_paths,
        environment_variables: Vec::new(),
        disabled: None,
        unknown_keys: Vec::new(),
        is_binary_plist: false,
    })
}

pub fn render_template_xml(req: &CreateJobRequest, home_dir: &Path) -> Result<String, String> {
    let cfg = build_config_from_request(req, home_dir)?;
    let dict = apply_config_patch(&Dictionary::new(), &cfg)?;
    serialize_dict_to_xml(&dict)
}

pub fn create_job_plist(
    req: &CreateJobRequest,
    agents_dir: &Path,
    home_dir: &Path,
) -> Result<PathBuf, String> {
    let cfg = build_config_from_request(req, home_dir)?;
    let target = agents_dir.join(format!("{}.plist", cfg.label));
    if target.exists() {
        return Err(format!("A plist already exists at {}", target.display()));
    }

    let dict = apply_config_patch(&Dictionary::new(), &cfg)?;
    let xml = serialize_dict_to_xml(&dict)?;
    atomic_write_plist(&target, xml.as_bytes())?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::plist_store::load_plist_file;
    use tempfile::tempdir;

    #[test]
    fn creates_scheduled_template_plist() {
        let dir = tempdir().unwrap();
        let home = dir.path().join("home");
        let agents = home.join("Library/LaunchAgents");
        let req = CreateJobRequest {
            template: TemplateKind::ScheduledScript,
            label: "com.example.hourly-backup".into(),
            program: "/bin/zsh".into(),
            args: vec!["/Users/me/backup.sh".into()],
            working_directory: None,
            start_interval: Some(3600),
            start_calendar_intervals: vec![],
            watch_paths: vec![],
            standard_out_path: None,
            standard_error_path: None,
            run_at_load: false,
            keep_alive: false,
            load_after_create: false,
        };

        let created = create_job_plist(&req, &agents, &home).unwrap();
        assert!(created.exists());

        let loaded = load_plist_file(&created);
        assert!(loaded.parse_error.is_none());
        let cfg = loaded.config.unwrap();
        assert_eq!(cfg.start_interval, Some(3600));
        assert_eq!(cfg.program_arguments, vec!["/bin/zsh", "/Users/me/backup.sh"]);
        assert!(cfg
            .standard_out_path
            .unwrap()
            .ends_with("com.example.hourly-backup.out.log"));
    }

    #[test]
    fn rejects_invalid_labels() {
        assert!(validate_label("../evil").is_err());
        assert!(validate_label("bad/name").is_err());
        assert!(validate_label("has space").is_err());
        assert!(validate_label("com.example.good-job_1").is_ok());
    }
}
