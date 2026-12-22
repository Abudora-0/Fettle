//! config.toml in %APPDATA%\fettle. Missing keys fall back to defaults.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub start_with_windows: bool,
    pub keep_in_tray: bool,
    pub update_checks: bool,
    pub alerts: Alerts,
    pub cleaner: Cleaner,
    pub drive_warnings: bool,
    pub low_space_alerts: bool,
    pub weekly_cleanup_reminder: bool,
    pub backup: Backup,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Backup {
    /// Where backups go, best on another drive or a USB stick.
    pub destination: Option<PathBuf>,
    /// Folders copied on every backup. New and changed files only, nothing is ever deleted.
    pub folders: Vec<PathBuf>,
    pub apps: bool,
    pub browsers: bool,
    pub wifi: bool,
    pub weekly: bool,
}

impl Default for Backup {
    fn default() -> Self {
        Self { destination: None, folders: Vec::new(), apps: true, browsers: true, wifi: true, weekly: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Alerts {
    pub enabled: bool,
    pub upper: u8,
    pub lower: u8,
    pub notify_upper: bool,
    pub notify_lower: bool,
    pub notify_full: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Cleaner {
    pub recycle_bin: bool,
    pub old_after_days: u32,
    pub active_project_days: u32,
    pub ask_per_project: bool,
    pub project_roots: Vec<PathBuf>,
    pub custom_rules: Vec<CustomRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomRule {
    pub path: PathBuf,
    pub older_than_days: u32,
    #[serde(default)]
    pub globs: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            keep_in_tray: true,
            update_checks: false,
            alerts: Alerts::default(),
            cleaner: Cleaner::default(),
            drive_warnings: true,
            low_space_alerts: true,
            weekly_cleanup_reminder: false,
            backup: Backup::default(),
        }
    }
}

impl Default for Alerts {
    fn default() -> Self {
        Self { enabled: true, upper: 80, lower: 20, notify_upper: true, notify_lower: true, notify_full: false }
    }
}

impl Default for Cleaner {
    fn default() -> Self {
        Self {
            recycle_bin: true,
            old_after_days: 30,
            active_project_days: 30,
            ask_per_project: false,
            project_roots: Vec::new(),
            custom_rules: Vec::new(),
        }
    }
}

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("fettle")
}

fn path() -> PathBuf {
    dir().join("config.toml")
}

pub fn load() -> Config {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let text = toml::to_string_pretty(cfg).map_err(std::io::Error::other)?;
    // Write then rename so a crash never leaves a half written file.
    let tmp = path().with_extension("toml.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_keeps_defaults() {
        let cfg: Config = toml::from_str("keep_in_tray = false\n[alerts]\nupper = 85\n").unwrap();
        assert!(!cfg.keep_in_tray);
        assert_eq!(cfg.alerts.upper, 85);
        assert_eq!(cfg.alerts.lower, 20);
        assert!(cfg.cleaner.recycle_bin);
    }

    #[test]
    fn round_trips() {
        let cfg = Config::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
    }
}
