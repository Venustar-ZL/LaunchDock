use std::fs;
use std::path::{Path, PathBuf};

use crate::core::models::AppPrefs;

pub fn app_support_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Library").join("Application Support")))
        .ok_or_else(|| "Unable to resolve ~/Library/Application Support".to_string())?;
    Ok(base.join("LaunchDock"))
}

pub fn backups_dir() -> Result<PathBuf, String> {
    Ok(app_support_dir()?.join("backups"))
}

pub fn prefs_path() -> Result<PathBuf, String> {
    Ok(app_support_dir()?.join("prefs.json"))
}

pub fn load_prefs_from(path: &Path) -> AppPrefs {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppPrefs::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_prefs_to(path: &Path, prefs: &AppPrefs) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create prefs dir: {e}"))?;
    }
    let body = serde_json::to_string_pretty(prefs)
        .map_err(|e| format!("Failed to serialize prefs: {e}"))?;
    fs::write(path, body).map_err(|e| format!("Failed to write prefs: {e}"))
}

pub fn load_prefs() -> AppPrefs {
    prefs_path()
        .map(|p| load_prefs_from(&p))
        .unwrap_or_default()
}

pub fn save_prefs(prefs: &AppPrefs) -> Result<(), String> {
    let path = prefs_path()?;
    save_prefs_to(&path, prefs)
}
