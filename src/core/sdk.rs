use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use async_channel::Sender;
use serde::{Deserialize, Serialize};

use crate::core::env::resolve_tool;
use crate::core::error::{AppError, AppResult};
use crate::core::process::{ProcessEvent, format_failure_details, run_command, spawn_streaming};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PackageStatus {
    Installed,
    UpdateAvailable,
    Available,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SdkPackage {
    pub path: String,
    pub version: String,
    pub update_version: Option<String>,
    pub description: String,
    pub status: PackageStatus,
    pub location: String,
}

impl SdkPackage {
    pub fn is_installed(&self) -> bool {
        matches!(
            self.status,
            PackageStatus::Installed | PackageStatus::UpdateAvailable
        )
    }

    pub fn has_update(&self) -> bool {
        matches!(self.status, PackageStatus::UpdateAvailable)
    }

    pub fn is_system_image(&self) -> bool {
        self.path.starts_with("system-images;")
    }

    pub fn is_platform(&self) -> bool {
        self.path.starts_with("platforms;") || self.path.starts_with("sources;")
    }

    pub fn is_tool(&self) -> bool {
        !self.is_system_image() && !self.is_platform()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemImage {
    pub path: String,
    pub api_level: String,
    pub variant: String,
    pub abi: String,
    pub installed: bool,
    pub has_update: bool,
}

impl SystemImage {
    pub fn from_package(pkg: &SdkPackage) -> Self {
        let parts: Vec<&str> = pkg.path.split(';').collect();
        let api_level = parts
            .get(1)
            .map(|s| s.replace("android-", ""))
            .unwrap_or_else(|| "Unknown".to_string());
        let variant = parts
            .get(2)
            .map(|s| (*s).to_string())
            .unwrap_or_else(|| "default".to_string());
        let abi = parts
            .get(3)
            .map(|s| (*s).to_string())
            .unwrap_or_else(|| "unknown".to_string());

        Self {
            path: pkg.path.clone(),
            api_level,
            variant,
            abi,
            installed: pkg.is_installed(),
            has_update: pkg.has_update(),
        }
    }
}

/// Parses `sdkmanager --list` output across `Installed packages:`,
/// `Available Packages:`, and `Available Updates:`.
/// Updates are merged onto their matching installed rows so there are no duplicates.
pub fn parse_sdk_packages(output: &str) -> Vec<SdkPackage> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        Installed,
        Available,
        Updates,
    }

    let mut section = Section::None;
    let mut packages: Vec<SdkPackage> = Vec::new();
    let mut index_by_path: HashMap<String, usize> = HashMap::new();

    for line in output.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();

        if lower.starts_with("installed packages:") {
            section = Section::Installed;
            continue;
        } else if lower.starts_with("available packages:") {
            section = Section::Available;
            continue;
        } else if lower.starts_with("available updates:") {
            section = Section::Updates;
            continue;
        }

        if section == Section::None
            || trimmed.is_empty()
            || trimmed.starts_with("---")
            || trimmed.starts_with('[')
            || lower.starts_with("path ")
            || lower == "path"
            || lower.starts_with("id ")
            || lower == "id"
            || lower.starts_with("done")
            || lower.starts_with("loading ")
        {
            continue;
        }

        let parts: Vec<&str> = trimmed.split('|').map(|p| p.trim()).collect();
        if parts.len() < 2 {
            continue;
        }

        let path = parts[0];
        if path.is_empty() || path.contains(' ') {
            continue;
        }

        match section {
            Section::Installed => {
                let pkg = SdkPackage {
                    path: path.to_string(),
                    version: parts[1].to_string(),
                    update_version: None,
                    description: parts.get(2).copied().unwrap_or(path).to_string(),
                    status: PackageStatus::Installed,
                    location: parts.get(3).copied().unwrap_or("").to_string(),
                };
                if let Some(&idx) = index_by_path.get(path) {
                    packages[idx] = pkg;
                } else {
                    index_by_path.insert(path.to_string(), packages.len());
                    packages.push(pkg);
                }
            }
            Section::Available => {
                // Skip available rows for packages already listed as installed.
                if index_by_path.contains_key(path) {
                    continue;
                }
                let pkg = SdkPackage {
                    path: path.to_string(),
                    version: parts[1].to_string(),
                    update_version: None,
                    description: parts.get(2).copied().unwrap_or(path).to_string(),
                    status: PackageStatus::Available,
                    location: parts.get(3).copied().unwrap_or("").to_string(),
                };
                index_by_path.insert(path.to_string(), packages.len());
                packages.push(pkg);
            }
            Section::Updates => {
                // Format: ID | Installed | Available
                let installed_ver = parts[1].to_string();
                let available_ver = parts.get(2).copied().unwrap_or("").to_string();
                if let Some(&idx) = index_by_path.get(path) {
                    packages[idx].status = PackageStatus::UpdateAvailable;
                    if !available_ver.is_empty() {
                        packages[idx].update_version = Some(available_ver);
                    }
                } else {
                    let pkg = SdkPackage {
                        path: path.to_string(),
                        version: installed_ver,
                        update_version: if available_ver.is_empty() {
                            None
                        } else {
                            Some(available_ver)
                        },
                        description: path.to_string(),
                        status: PackageStatus::UpdateAvailable,
                        location: String::new(),
                    };
                    index_by_path.insert(path.to_string(), packages.len());
                    packages.push(pkg);
                }
            }
            Section::None => {}
        }
    }

    packages
}

pub fn list_sdk_packages(sdk_path: &str, java_home: Option<&str>) -> AppResult<Vec<SdkPackage>> {
    let cmd = resolve_tool(sdk_path, "sdkmanager")
        .ok_or_else(|| AppError::ToolNotFound("sdkmanager".to_string()))?;

    let output = run_command(&cmd, &["--list"], Some(sdk_path), java_home, None)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() && stdout.trim().is_empty() {
        return Err(AppError::CommandFailed {
            command: "sdkmanager --list".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(parse_sdk_packages(&stdout))
}

pub fn extract_system_images(packages: &[SdkPackage]) -> Vec<SystemImage> {
    packages
        .iter()
        .filter(|p| p.is_system_image())
        .map(SystemImage::from_package)
        .collect()
}

fn yes_payload() -> Vec<u8> {
    "y\n".repeat(100).into_bytes()
}

pub fn spawn_install_package(
    sdk_path: &str,
    java_home: Option<&str>,
    package: &str,
    tx: Sender<ProcessEvent>,
    cancel: Arc<AtomicBool>,
) -> AppResult<u32> {
    let cmd = resolve_tool(sdk_path, "sdkmanager")
        .ok_or_else(|| AppError::ToolNotFound("sdkmanager".to_string()))?;

    spawn_streaming(
        cmd,
        vec![package.to_string()],
        Some(sdk_path.to_string()),
        java_home.map(|s| s.to_string()),
        Some(yes_payload()),
        tx,
        Some(cancel),
    )
}

pub fn spawn_uninstall_package(
    sdk_path: &str,
    java_home: Option<&str>,
    package: &str,
    tx: Sender<ProcessEvent>,
    cancel: Arc<AtomicBool>,
) -> AppResult<u32> {
    let cmd = resolve_tool(sdk_path, "sdkmanager")
        .ok_or_else(|| AppError::ToolNotFound("sdkmanager".to_string()))?;

    spawn_streaming(
        cmd,
        vec!["--uninstall".to_string(), package.to_string()],
        Some(sdk_path.to_string()),
        java_home.map(|s| s.to_string()),
        None,
        tx,
        Some(cancel),
    )
}

pub fn spawn_update_all(
    sdk_path: &str,
    java_home: Option<&str>,
    tx: Sender<ProcessEvent>,
    cancel: Arc<AtomicBool>,
) -> AppResult<u32> {
    let cmd = resolve_tool(sdk_path, "sdkmanager")
        .ok_or_else(|| AppError::ToolNotFound("sdkmanager".to_string()))?;

    spawn_streaming(
        cmd,
        vec!["--update".to_string()],
        Some(sdk_path.to_string()),
        java_home.map(|s| s.to_string()),
        Some(yes_payload()),
        tx,
        Some(cancel),
    )
}

pub fn spawn_accept_licenses(
    sdk_path: &str,
    java_home: Option<&str>,
    tx: Sender<ProcessEvent>,
    cancel: Arc<AtomicBool>,
) -> AppResult<u32> {
    let cmd = resolve_tool(sdk_path, "sdkmanager")
        .ok_or_else(|| AppError::ToolNotFound("sdkmanager".to_string()))?;

    spawn_streaming(
        cmd,
        vec!["--licenses".to_string()],
        Some(sdk_path.to_string()),
        java_home.map(|s| s.to_string()),
        Some(yes_payload()),
        tx,
        Some(cancel),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_available_updates_onto_installed_packages() {
        let sample = r#"
[=======================================] 100% Computing updates...
Installed packages:
  Path                 | Version | Description                    | Location
  -------              | ------- | -------                        | -------
  platform-tools       | 35.0.1  | Android SDK Platform-Tools     | platform-tools
  platforms;android-34 | 2       | Android SDK Platform 34        | platforms/android-34

Available Packages:
  Path                                                      | Version | Description
  -------                                                   | ------- | -------
  platform-tools                                            | 35.0.2  | Android SDK Platform-Tools
  system-images;android-35;google_apis_playstore;x86_64     | 9       | Google Play Intel x86_64

Available Updates:
  ID             | Installed | Available
  -------        | -------   | -------
  platform-tools | 35.0.1    | 35.0.2
"#;
        let pkgs = parse_sdk_packages(sample);
        assert_eq!(pkgs.len(), 3, "should not duplicate platform-tools");

        let pt = pkgs.iter().find(|p| p.path == "platform-tools").unwrap();
        assert_eq!(pt.status, PackageStatus::UpdateAvailable);
        assert_eq!(pt.version, "35.0.1");
        assert_eq!(pt.update_version.as_deref(), Some("35.0.2"));

        let p34 = pkgs
            .iter()
            .find(|p| p.path == "platforms;android-34")
            .unwrap();
        assert_eq!(p34.status, PackageStatus::Installed);

        let imgs = extract_system_images(&pkgs);
        assert_eq!(imgs.len(), 1);
        assert_eq!(imgs[0].api_level, "35");
        assert_eq!(imgs[0].variant, "google_apis_playstore");
        assert_eq!(imgs[0].abi, "x86_64");
        assert!(!imgs[0].installed);
    }
}
