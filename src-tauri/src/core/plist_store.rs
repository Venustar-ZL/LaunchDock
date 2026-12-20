use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local};
use plist::{Dictionary, Value};
use similar::TextDiff;

use crate::core::models::{
    BackupEntry, CalendarIntervalEntry, EditableJobConfig, EnvVarEntry, KeepAliveSetting,
    PlistDiffPreview,
};
use crate::core::prefs;

pub const MANAGED_KEYS: &[&str] = &[
    "Label",
    "Program",
    "ProgramArguments",
    "RunAtLoad",
    "KeepAlive",
    "StartInterval",
    "StartCalendarInterval",
    "WorkingDirectory",
    "StandardOutPath",
    "StandardErrorPath",
    "WatchPaths",
    "EnvironmentVariables",
    "Disabled",
];

const MAX_BACKUPS_PER_LABEL: usize = 20;

#[derive(Debug, Clone)]
pub struct LoadedPlistFile {
    pub plist_path: PathBuf,
    pub file_name: String,
    pub label: String,
    pub config: Option<EditableJobConfig>,
    pub raw_xml_preview: Option<String>,
    pub parse_error: Option<String>,
}

pub fn user_launch_agents_dir() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Unable to resolve user home directory".to_string())?;
    Ok(home.join("Library").join("LaunchAgents"))
}

pub fn scan_launch_agents(dir: &Path) -> Result<Vec<LoadedPlistFile>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read LaunchAgents directory {}: {e}", dir.display()))?;

    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("plist") {
            continue;
        }
        files.push(load_plist_file(&path));
    }

    files.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    Ok(files)
}

pub fn load_plist_file(path: &Path) -> LoadedPlistFile {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown.plist")
        .to_string();
    let fallback_label = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&file_name)
        .to_string();

    let raw_bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return LoadedPlistFile {
                plist_path: path.to_path_buf(),
                file_name,
                label: fallback_label,
                config: None,
                raw_xml_preview: None,
                parse_error: Some(format!("Failed to read file: {e}")),
            };
        }
    };

    let is_binary = raw_bytes.starts_with(b"bplist");

    let value = match Value::from_reader(std::io::Cursor::new(&raw_bytes)) {
        Ok(v) => v,
        Err(e) => {
            let preview = if is_binary {
                None
            } else {
                Some(String::from_utf8_lossy(&raw_bytes).into_owned())
            };
            return LoadedPlistFile {
                plist_path: path.to_path_buf(),
                file_name,
                label: fallback_label,
                config: None,
                raw_xml_preview: preview,
                parse_error: Some(format!("Invalid plist syntax: {e}")),
            };
        }
    };

    let Some(dict) = value.as_dictionary() else {
        return LoadedPlistFile {
            plist_path: path.to_path_buf(),
            file_name,
            label: fallback_label,
            config: None,
            raw_xml_preview: None,
            parse_error: Some("Root plist value must be a dictionary".to_string()),
        };
    };

    let config = dict_to_editable_config(dict, &fallback_label, is_binary);
    let label = if config.label.trim().is_empty() {
        fallback_label.clone()
    } else {
        config.label.clone()
    };

    let has_bundle_program = dict
        .get("BundleProgram")
        .and_then(|v| v.as_string())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let is_explicitly_disabled = dict
        .get("Disabled")
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);

    let mut parse_error = None;
    if dict
        .get("Label")
        .and_then(|v| v.as_string())
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        parse_error = Some("Missing required 'Label' key".to_string());
    } else if effective_program(&config).is_none() && !has_bundle_program && !is_explicitly_disabled {
        parse_error = Some("Missing required 'Program' or 'ProgramArguments' key".to_string());
    }

    let raw_xml_preview = if is_binary {
        serialize_dict_to_xml(dict).ok()
    } else {
        Some(String::from_utf8_lossy(&raw_bytes).into_owned())
    };

    LoadedPlistFile {
        plist_path: path.to_path_buf(),
        file_name,
        label,
        config: Some(config),
        raw_xml_preview,
        parse_error,
    }
}

pub fn effective_program(config: &EditableJobConfig) -> Option<String> {
    if let Some(prog) = config.program.as_deref().filter(|s| !s.trim().is_empty()) {
        return Some(prog.to_string());
    }
    config
        .program_arguments
        .first()
        .filter(|s| !s.trim().is_empty())
        .cloned()
}

pub fn dict_to_editable_config(
    dict: &Dictionary,
    fallback_label: &str,
    is_binary_plist: bool,
) -> EditableJobConfig {
    let label = dict
        .get("Label")
        .and_then(|v| v.as_string())
        .map(|s| s.to_string())
        .unwrap_or_else(|| fallback_label.to_string());

    let program = dict
        .get("Program")
        .and_then(|v| v.as_string())
        .map(|s| s.to_string());

    let program_arguments = dict
        .get("ProgramArguments")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_string().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let run_at_load = dict
        .get("RunAtLoad")
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);

    let keep_alive = match dict.get("KeepAlive") {
        None => KeepAliveSetting::Unset,
        Some(Value::Boolean(true)) => KeepAliveSetting::Always,
        Some(Value::Boolean(false)) => KeepAliveSetting::Never,
        Some(Value::Dictionary(ka_dict)) => {
            let mut keys: Vec<String> = ka_dict.keys().cloned().collect();
            keys.sort();
            KeepAliveSetting::Conditional {
                summary: keys.join(", "),
            }
        }
        Some(_) => KeepAliveSetting::Conditional {
            summary: "Custom".to_string(),
        },
    };

    let start_interval = dict
        .get("StartInterval")
        .and_then(|v| v.as_unsigned_integer().or_else(|| v.as_signed_integer().and_then(|n| u64::try_from(n).ok())));

    let start_calendar_intervals = match dict.get("StartCalendarInterval") {
        Some(Value::Dictionary(entry)) => vec![parse_calendar_dict(entry)],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_dictionary().map(parse_calendar_dict))
            .collect(),
        _ => Vec::new(),
    };

    let working_directory = dict
        .get("WorkingDirectory")
        .and_then(|v| v.as_string())
        .map(|s| s.to_string());

    let standard_out_path = dict
        .get("StandardOutPath")
        .and_then(|v| v.as_string())
        .map(|s| s.to_string());

    let standard_error_path = dict
        .get("StandardErrorPath")
        .and_then(|v| v.as_string())
        .map(|s| s.to_string());

    let watch_paths = dict
        .get("WatchPaths")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_string().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut environment_variables: Vec<EnvVarEntry> = dict
        .get("EnvironmentVariables")
        .and_then(|v| v.as_dictionary())
        .map(|env_dict| {
            env_dict
                .iter()
                .filter_map(|(k, v)| {
                    v.as_string().map(|val| EnvVarEntry {
                        key: k.clone(),
                        value: val.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    environment_variables.sort_by(|a, b| a.key.cmp(&b.key));

    let disabled = dict.get("Disabled").and_then(|v| v.as_boolean());

    let mut unknown_keys: Vec<String> = dict
        .keys()
        .filter(|k| !MANAGED_KEYS.contains(&k.as_str()))
        .cloned()
        .collect();
    unknown_keys.sort();

    EditableJobConfig {
        label,
        program,
        program_arguments,
        run_at_load,
        keep_alive,
        start_interval,
        start_calendar_intervals,
        working_directory,
        standard_out_path,
        standard_error_path,
        watch_paths,
        environment_variables,
        disabled,
        unknown_keys,
        is_binary_plist,
    }
}

fn parse_calendar_dict(dict: &Dictionary) -> CalendarIntervalEntry {
    let get_i32 = |key: &str| {
        dict.get(key)
            .and_then(|v| v.as_signed_integer())
            .and_then(|n| i32::try_from(n).ok())
    };
    CalendarIntervalEntry {
        month: get_i32("Month"),
        day: get_i32("Day"),
        weekday: get_i32("Weekday"),
        hour: get_i32("Hour"),
        minute: get_i32("Minute"),
    }
}

fn calendar_entry_to_value(entry: &CalendarIntervalEntry) -> Value {
    let mut dict = Dictionary::new();
    if let Some(m) = entry.month {
        dict.insert("Month".to_string(), Value::Integer((m as i64).into()));
    }
    if let Some(d) = entry.day {
        dict.insert("Day".to_string(), Value::Integer((d as i64).into()));
    }
    if let Some(w) = entry.weekday {
        dict.insert("Weekday".to_string(), Value::Integer((w as i64).into()));
    }
    if let Some(h) = entry.hour {
        dict.insert("Hour".to_string(), Value::Integer((h as i64).into()));
    }
    if let Some(min) = entry.minute {
        dict.insert("Minute".to_string(), Value::Integer((min as i64).into()));
    }
    Value::Dictionary(dict)
}

/// Applies `EditableJobConfig` onto an existing `Dictionary`, preserving all unknown keys
/// and conditional KeepAlive dictionaries untouched.
pub fn apply_config_patch(base: &Dictionary, cfg: &EditableJobConfig) -> Result<Dictionary, String> {
    if cfg.label.trim().is_empty() {
        return Err("Label cannot be empty".to_string());
    }
    if effective_program(cfg).is_none() {
        return Err("Either Program or ProgramArguments must be provided".to_string());
    }

    let mut out = base.clone();
    out.insert("Label".to_string(), Value::String(cfg.label.trim().to_string()));

    match cfg.program.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => {
            out.insert("Program".to_string(), Value::String(p.to_string()));
        }
        None => {
            out.remove("Program");
        }
    }

    let cleaned_args: Vec<Value> = cfg
        .program_arguments
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| Value::String(s.clone()))
        .collect();
    if cleaned_args.is_empty() {
        out.remove("ProgramArguments");
    } else {
        out.insert("ProgramArguments".to_string(), Value::Array(cleaned_args));
    }

    if cfg.run_at_load {
        out.insert("RunAtLoad".to_string(), Value::Boolean(true));
    } else {
        out.remove("RunAtLoad");
    }

    match &cfg.keep_alive {
        KeepAliveSetting::Unset => {
            out.remove("KeepAlive");
        }
        KeepAliveSetting::Always => {
            out.insert("KeepAlive".to_string(), Value::Boolean(true));
        }
        KeepAliveSetting::Never => {
            out.insert("KeepAlive".to_string(), Value::Boolean(false));
        }
        KeepAliveSetting::Conditional { .. } => {
            // Preserve original KeepAlive dictionary untouched
        }
    }

    match cfg.start_interval {
        Some(secs) if secs > 0 => {
            out.insert("StartInterval".to_string(), Value::Integer(secs.into()));
        }
        _ => {
            out.remove("StartInterval");
        }
    }

    if cfg.start_calendar_intervals.is_empty() {
        out.remove("StartCalendarInterval");
    } else if cfg.start_calendar_intervals.len() == 1 {
        out.insert(
            "StartCalendarInterval".to_string(),
            calendar_entry_to_value(&cfg.start_calendar_intervals[0]),
        );
    } else {
        let arr = cfg
            .start_calendar_intervals
            .iter()
            .map(calendar_entry_to_value)
            .collect();
        out.insert("StartCalendarInterval".to_string(), Value::Array(arr));
    }

    set_or_remove_string(&mut out, "WorkingDirectory", cfg.working_directory.as_deref());
    set_or_remove_string(&mut out, "StandardOutPath", cfg.standard_out_path.as_deref());
    set_or_remove_string(
        &mut out,
        "StandardErrorPath",
        cfg.standard_error_path.as_deref(),
    );

    let watch_vals: Vec<Value> = cfg
        .watch_paths
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| Value::String(s.to_string()))
        .collect();
    if watch_vals.is_empty() {
        out.remove("WatchPaths");
    } else {
        out.insert("WatchPaths".to_string(), Value::Array(watch_vals));
    }

    let mut env_dict = Dictionary::new();
    for entry in &cfg.environment_variables {
        let k = entry.key.trim();
        if !k.is_empty() {
            env_dict.insert(k.to_string(), Value::String(entry.value.clone()));
        }
    }
    if env_dict.is_empty() {
        out.remove("EnvironmentVariables");
    } else {
        out.insert(
            "EnvironmentVariables".to_string(),
            Value::Dictionary(env_dict),
        );
    }

    match cfg.disabled {
        Some(b) => {
            out.insert("Disabled".to_string(), Value::Boolean(b));
        }
        None => {
            out.remove("Disabled");
        }
    }

    Ok(out)
}

fn set_or_remove_string(dict: &mut Dictionary, key: &str, value: Option<&str>) {
    match value.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => {
            dict.insert(key.to_string(), Value::String(v.to_string()));
        }
        None => {
            dict.remove(key);
        }
    }
}

pub fn serialize_dict_to_xml(dict: &Dictionary) -> Result<String, String> {
    let mut buf = Vec::new();
    Value::Dictionary(dict.clone())
        .to_writer_xml(&mut buf)
        .map_err(|e| format!("Failed to serialize plist XML: {e}"))?;
    let mut xml =
        String::from_utf8(buf).map_err(|e| format!("Plist XML was not valid UTF-8: {e}"))?;
    if !xml.ends_with('\n') {
        xml.push('\n');
    }
    Ok(xml)
}

pub fn preview_plist_patch(
    plist_path: &Path,
    cfg: &EditableJobConfig,
    backup_dir: &Path,
) -> Result<PlistDiffPreview, String> {
    let raw_bytes = fs::read(plist_path)
        .map_err(|e| format!("Failed to read {}: {e}", plist_path.display()))?;
    let is_binary = raw_bytes.starts_with(b"bplist");

    let existing_value = Value::from_reader(std::io::Cursor::new(&raw_bytes))
        .map_err(|e| format!("Failed to parse existing plist: {e}"))?;
    let existing_dict = existing_value
        .as_dictionary()
        .ok_or_else(|| "Existing plist root is not a dictionary".to_string())?;

    let patched_dict = apply_config_patch(existing_dict, cfg)?;
    let new_xml = serialize_dict_to_xml(&patched_dict)?;
    let old_text = if is_binary {
        serialize_dict_to_xml(existing_dict)?
    } else {
        String::from_utf8_lossy(&raw_bytes).into_owned()
    };

    let diff = TextDiff::from_lines(&old_text, &new_xml)
        .unified_diff()
        .context_radius(3)
        .header("current.plist", "updated.plist")
        .to_string();

    let has_changes = old_text != new_xml || is_binary;
    let mut preserved_unknown_keys: Vec<String> = patched_dict
        .keys()
        .filter(|k| !MANAGED_KEYS.contains(&k.as_str()))
        .cloned()
        .collect();
    preserved_unknown_keys.sort();

    Ok(PlistDiffPreview {
        plist_path: plist_path.to_string_lossy().into_owned(),
        unified_diff: diff,
        has_changes,
        preserved_unknown_keys,
        converts_from_binary: is_binary,
        backup_dir: backup_dir.to_string_lossy().into_owned(),
    })
}

pub fn save_plist_with_backup(
    plist_path: &Path,
    cfg: &EditableJobConfig,
    backup_dir: &Path,
) -> Result<PathBuf, String> {
    let raw_bytes = fs::read(plist_path)
        .map_err(|e| format!("Failed to read {}: {e}", plist_path.display()))?;

    let existing_value = Value::from_reader(std::io::Cursor::new(&raw_bytes))
        .map_err(|e| format!("Failed to parse existing plist: {e}"))?;
    let existing_dict = existing_value
        .as_dictionary()
        .ok_or_else(|| "Existing plist root is not a dictionary".to_string())?;

    let patched_dict = apply_config_patch(existing_dict, cfg)?;
    let new_xml = serialize_dict_to_xml(&patched_dict)?;

    let backup_path = create_backup(&cfg.label, &raw_bytes, backup_dir)?;
    atomic_write_plist(plist_path, new_xml.as_bytes())?;
    Ok(backup_path)
}

pub fn expand_tilde_in_plist(
    plist_path: &Path,
    home_dir: &Path,
    backup_dir: &Path,
) -> Result<PathBuf, String> {
    let raw_bytes = fs::read(plist_path)
        .map_err(|e| format!("Failed to read {}: {e}", plist_path.display()))?;
    let value = Value::from_reader(std::io::Cursor::new(&raw_bytes))
        .map_err(|e| format!("Failed to parse plist: {e}"))?;
    let mut dict = value
        .as_dictionary()
        .cloned()
        .ok_or_else(|| "Plist root is not a dictionary".to_string())?;

    let home_str = home_dir.to_string_lossy();
    let expand = |s: &str| -> String {
        if s == "~" {
            home_str.to_string()
        } else if let Some(rest) = s.strip_prefix("~/") {
            format!("{home_str}/{rest}")
        } else {
            s.to_string()
        }
    };

    for key in [
        "Program",
        "WorkingDirectory",
        "StandardOutPath",
        "StandardErrorPath",
    ] {
        if let Some(s) = dict.get(key).and_then(|v| v.as_string()).map(str::to_string) {
            let expanded = expand(&s);
            if expanded != s {
                dict.insert(key.to_string(), Value::String(expanded));
            }
        }
    }

    for key in ["ProgramArguments", "WatchPaths"] {
        if let Some(arr) = dict.get(key).and_then(|v| v.as_array()).cloned() {
            let mut changed = false;
            let updated: Vec<Value> = arr
                .into_iter()
                .map(|v| {
                    if let Some(s) = v.as_string() {
                        let exp = expand(s);
                        if exp != s {
                            changed = true;
                            return Value::String(exp);
                        }
                    }
                    v
                })
                .collect();
            if changed {
                dict.insert(key.to_string(), Value::Array(updated));
            }
        }
    }

    let label = dict
        .get("Label")
        .and_then(|v| v.as_string())
        .unwrap_or("unknown")
        .to_string();

    let new_xml = serialize_dict_to_xml(&dict)?;
    let backup_path = create_backup(&label, &raw_bytes, backup_dir)?;
    atomic_write_plist(plist_path, new_xml.as_bytes())?;
    Ok(backup_path)
}

pub fn create_backup(label: &str, original_bytes: &[u8], backup_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(backup_dir)
        .map_err(|e| format!("Failed to create backup dir {}: {e}", backup_dir.display()))?;

    let safe = sanitize_label_for_filename(label);
    let ts = Local::now().format("%Y%m%d-%H%M%S-%3f");
    let backup_path = backup_dir.join(format!("{safe}-{ts}.plist"));
    fs::write(&backup_path, original_bytes)
        .map_err(|e| format!("Failed to write backup {}: {e}", backup_path.display()))?;

    prune_old_backups(&safe, backup_dir);
    Ok(backup_path)
}

fn prune_old_backups(safe_label: &str, backup_dir: &Path) {
    let prefix = format!("{safe_label}-");
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return;
    };
    let mut matching: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && name.ends_with(".plist") {
                Some((name, e.path()))
            } else {
                None
            }
        })
        .collect();

    matching.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in matching.into_iter().skip(MAX_BACKUPS_PER_LABEL) {
        let _ = fs::remove_file(path);
    }
}

pub fn list_backups_for_label(label: &str, backup_dir: &Path) -> Vec<BackupEntry> {
    let safe = sanitize_label_for_filename(label);
    let prefix = format!("{safe}-");
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&prefix) || !name.ends_with(".plist") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let created_at = meta
            .modified()
            .ok()
            .map(|t| {
                let dt: DateTime<Local> = t.into();
                dt.format("%Y-%m-%d %H:%M:%S").to_string()
            })
            .unwrap_or_default();
        out.push(BackupEntry {
            file_name: name,
            path: entry.path().to_string_lossy().into_owned(),
            created_at,
            size_bytes: meta.len(),
        });
    }

    out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    out
}

pub fn restore_backup_file(
    label: &str,
    plist_path: &Path,
    backup_file_name: &str,
    backup_dir: &Path,
) -> Result<PathBuf, String> {
    if backup_file_name.contains('/')
        || backup_file_name.contains("..")
        || backup_file_name.starts_with('.')
        || !backup_file_name.ends_with(".plist")
    {
        return Err("Invalid backup file name".to_string());
    }
    let backup_src = backup_dir.join(backup_file_name);
    if !backup_src.is_file() {
        return Err(format!("Backup file not found: {}", backup_src.display()));
    }
    let restore_bytes = fs::read(&backup_src)
        .map_err(|e| format!("Failed to read backup file: {e}"))?;

    // Back up current version before restoring
    let pre_restore_backup = if plist_path.is_file() {
        let current = fs::read(plist_path)
            .map_err(|e| format!("Failed to read current plist before restore: {e}"))?;
        create_backup(label, &current, backup_dir)?
    } else {
        backup_src.clone()
    };

    atomic_write_plist(plist_path, &restore_bytes)?;
    Ok(pre_restore_backup)
}

pub fn atomic_write_plist(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("Invalid plist path: {}", target.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(
        ".launchdock-tmp-{}-{nonce}.plist",
        std::process::id()
    ));

    let write_res = (|| -> Result<(), String> {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temp file: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("Failed to write temp plist: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("Failed to sync temp plist: {e}"))?;
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644))
            .map_err(|e| format!("Failed to set 0644 permissions: {e}"))?;
        fs::rename(&tmp_path, target)
            .map_err(|e| format!("Failed to replace plist atomically: {e}"))?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

pub fn sanitize_label_for_filename(label: &str) -> String {
    label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn default_backup_dir() -> Result<PathBuf, String> {
    prefs::backups_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn preserves_unknown_keys_and_conditional_keepalive_on_edit() {
        let dir = tempdir().unwrap();
        let plist_path = dir.path().join("com.example.preserve.plist");
        let backup_dir = dir.path().join("backups");

        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.example.preserve</string>
    <key>ProgramArguments</key>
    <array>
        <string>/bin/echo</string>
        <string>hello</string>
    </array>
    <key>StartInterval</key>
    <integer>60</integer>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>ThrottleInterval</key>
    <integer>30</integer>
    <key>ProcessType</key>
    <string>Background</string>
    <key>MachServices</key>
    <dict>
        <key>com.example.preserve.xpc</key>
        <true/>
    </dict>
</dict>
</plist>
"#;
        fs::write(&plist_path, xml).unwrap();

        let loaded = load_plist_file(&plist_path);
        assert!(loaded.parse_error.is_none());
        let mut cfg = loaded.config.unwrap();
        assert_eq!(
            cfg.unknown_keys,
            vec!["MachServices", "ProcessType", "ThrottleInterval"]
        );
        assert!(matches!(cfg.keep_alive, KeepAliveSetting::Conditional { .. }));

        // Edit StartInterval and save
        cfg.start_interval = Some(300);
        let diff = preview_plist_patch(&plist_path, &cfg, &backup_dir).unwrap();
        assert!(diff.has_changes);
        assert!(diff.unified_diff.contains("300"));
        assert_eq!(diff.preserved_unknown_keys.len(), 3);

        let backup = save_plist_with_backup(&plist_path, &cfg, &backup_dir).unwrap();
        assert!(backup.exists());

        // Re-read raw dict and verify unknown keys + conditional KeepAlive survived intact
        let after = Value::from_file(&plist_path).unwrap();
        let dict = after.as_dictionary().unwrap();
        assert_eq!(
            dict.get("StartInterval").and_then(|v| v.as_unsigned_integer()),
            Some(300)
        );
        assert_eq!(
            dict.get("ThrottleInterval").and_then(|v| v.as_unsigned_integer()),
            Some(30)
        );
        assert_eq!(
            dict.get("ProcessType").and_then(|v| v.as_string()),
            Some("Background")
        );
        assert!(dict.get("MachServices").and_then(|v| v.as_dictionary()).is_some());
        let ka = dict.get("KeepAlive").and_then(|v| v.as_dictionary()).unwrap();
        assert_eq!(ka.get("SuccessfulExit").and_then(|v| v.as_boolean()), Some(false));
    }

    #[test]
    fn expands_tilde_paths_and_backs_up() {
        let dir = tempdir().unwrap();
        let plist_path = dir.path().join("com.example.tilde.plist");
        let backup_dir = dir.path().join("backups");

        let mut dict = Dictionary::new();
        dict.insert("Label".into(), Value::String("com.example.tilde".into()));
        dict.insert(
            "ProgramArguments".into(),
            Value::Array(vec![
                Value::String("/bin/zsh".into()),
                Value::String("~/scripts/run.sh".into()),
            ]),
        );
        dict.insert(
            "StandardOutPath".into(),
            Value::String("~/Library/Logs/test.log".into()),
        );
        let xml = serialize_dict_to_xml(&dict).unwrap();
        fs::write(&plist_path, xml).unwrap();

        let fake_home = Path::new("/Users/tester");
        let backup = expand_tilde_in_plist(&plist_path, fake_home, &backup_dir).unwrap();
        assert!(backup.exists());

        let loaded = load_plist_file(&plist_path).config.unwrap();
        assert_eq!(
            loaded.program_arguments,
            vec!["/bin/zsh", "/Users/tester/scripts/run.sh"]
        );
        assert_eq!(
            loaded.standard_out_path.as_deref(),
            Some("/Users/tester/Library/Logs/test.log")
        );
    }

    #[test]
    fn handles_corrupt_plist_gracefully() {
        let dir = tempdir().unwrap();
        let plist_path = dir.path().join("com.example.broken.plist");
        fs::write(&plist_path, "<plist><dict><unclosed>").unwrap();

        let loaded = load_plist_file(&plist_path);
        assert!(loaded.config.is_none());
        assert!(loaded.parse_error.is_some());
        assert_eq!(loaded.label, "com.example.broken");
    }

    #[test]
    fn handles_binary_plist_backup_conversion_and_restore() {
        let dir = tempdir().unwrap();
        let plist_path = dir.path().join("com.example.bin.plist");
        let backup_dir = dir.path().join("backups");

        let mut dict = Dictionary::new();
        dict.insert("Label".into(), Value::String("com.example.bin".into()));
        dict.insert("Program".into(), Value::String("/bin/true".into()));
        dict.insert("CustomKey".into(), Value::Integer(42.into()));
        Value::Dictionary(dict)
            .to_file_binary(&plist_path)
            .unwrap();

        let loaded = load_plist_file(&plist_path);
        assert!(loaded.parse_error.is_none());
        let mut cfg = loaded.config.unwrap();
        assert!(cfg.is_binary_plist);
        assert_eq!(cfg.unknown_keys, vec!["CustomKey"]);

        cfg.run_at_load = true;
        let preview = preview_plist_patch(&plist_path, &cfg, &backup_dir).unwrap();
        assert!(preview.converts_from_binary);
        assert!(preview.has_changes);

        let backup_path = save_plist_with_backup(&plist_path, &cfg, &backup_dir).unwrap();
        assert!(fs::read(&backup_path).unwrap().starts_with(b"bplist"));
        assert!(!fs::read(&plist_path).unwrap().starts_with(b"bplist"));

        let backups = list_backups_for_label("com.example.bin", &backup_dir);
        assert_eq!(backups.len(), 1);

        // Restore original binary backup
        restore_backup_file(
            "com.example.bin",
            &plist_path,
            &backups[0].file_name,
            &backup_dir,
        )
        .unwrap();
        assert!(fs::read(&plist_path).unwrap().starts_with(b"bplist"));
    }
}
