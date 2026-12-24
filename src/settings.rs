use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::core::emulator::LaunchOptions;
use crate::core::error::AppResult;
use crate::core::process::write_file_atomic;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub custom_sdk_path: Option<String>,
    pub launch_options: LaunchOptions,
    pub console_height: f32,
    pub console_auto_scroll: bool,
    pub check_updates_on_startup: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            custom_sdk_path: None,
            launch_options: LaunchOptions::default(),
            console_height: 240.0,
            console_auto_scroll: true,
            check_updates_on_startup: true,
        }
    }
}

impl AppSettings {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("com", "avdmanager", "AVD Manager")
            .map(|dirs| dirs.config_dir().join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> AppResult<()> {
        let Some(path) = Self::config_path() else {
            return Ok(());
        };
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> AppResult<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        write_file_atomic(path, &format!("{json}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn settings_round_trip_and_fallback() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");

        assert_eq!(AppSettings::load_from(&path), AppSettings::default());

        let settings = AppSettings {
            theme: ThemeMode::Dark,
            custom_sdk_path: Some("/opt/android-sdk".to_string()),
            console_height: 320.0,
            launch_options: LaunchOptions {
                gpu: "host".to_string(),
                cold_boot: true,
                ..Default::default()
            },
            ..Default::default()
        };
        settings.save_to(&path).unwrap();

        let loaded = AppSettings::load_from(&path);
        assert_eq!(loaded, settings);
    }

    #[test]
    fn corrupted_settings_fall_back_to_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{not valid json").unwrap();
        assert_eq!(AppSettings::load_from(&path), AppSettings::default());
    }
}
