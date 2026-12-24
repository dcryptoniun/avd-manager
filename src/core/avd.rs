use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::env::{home_dir, resolve_tool};
use crate::core::error::{AppError, AppResult};
use crate::core::process::{format_failure_details, run_command, write_file_atomic};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AvdInfo {
    pub name: String,
    pub device: String,
    pub path: String,
    pub target: String,
    pub api_level: String,
    pub abi: String,
    pub skin: String,
    pub sdcard: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceDefinition {
    pub id: String,
    pub name: String,
    pub oem: String,
    pub tag: String,
}

/// Returns the root `.android` directory (respecting `ANDROID_USER_HOME` if set).
pub fn android_user_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("ANDROID_USER_HOME")
        && !custom.trim().is_empty()
    {
        return Some(PathBuf::from(custom.trim()));
    }
    home_dir().map(|h| h.join(".android"))
}

/// Returns the AVD home directory, honoring `ANDROID_AVD_HOME` first.
pub fn avd_home_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("ANDROID_AVD_HOME")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom.trim());
    }
    android_user_dir()
        .map(|d| d.join("avd"))
        .unwrap_or_else(|| PathBuf::from(".android").join("avd"))
}

/// Resolves the directory containing an AVD's `config.ini` and disk images.
/// Handles both `path=` and `path.rel=` entries inside `<name>.ini`.
pub fn resolve_avd_dir(avd_root: &Path, name: &str) -> PathBuf {
    let ini_path = avd_root.join(format!("{name}.ini"));
    if let Ok(content) = std::fs::read_to_string(&ini_path) {
        let mut path_rel: Option<String> = None;
        for line in content.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            if key == "path" && !value.is_empty() {
                return PathBuf::from(value);
            } else if key == "path.rel" && !value.is_empty() {
                path_rel = Some(value.to_string());
            }
        }
        if let Some(rel) = path_rel {
            let base = avd_root.parent().unwrap_or(avd_root);
            return base.join(rel);
        }
    }
    avd_root.join(format!("{name}.avd"))
}

pub fn get_avd_path(name: &str) -> PathBuf {
    resolve_avd_dir(&avd_home_dir(), name)
}

pub fn validate_avd_name(name: &str, existing: &[String]) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidName(
            trimmed.to_string(),
            "Name cannot be empty".to_string(),
        ));
    }
    if trimmed.len() > 80 {
        return Err(AppError::InvalidName(
            trimmed.to_string(),
            "Name must be 80 characters or fewer".to_string(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::InvalidName(
            trimmed.to_string(),
            "Use only letters, numbers, '_', '-', or '.'".to_string(),
        ));
    }
    if existing.iter().any(|e| e.eq_ignore_ascii_case(trimmed)) {
        return Err(AppError::InvalidName(
            trimmed.to_string(),
            "An AVD with this name already exists".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn extract_api_level(target: &str) -> String {
    let lower = target.to_ascii_lowercase();

    for marker in ["api level:", "api level ", "api ", "android-"] {
        if let Some(pos) = lower.find(marker) {
            let rest = &target[pos + marker.len()..];
            let level: String = rest
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !level.is_empty() {
                return level;
            }
        }
    }

    "Unknown".to_string()
}

pub fn parse_avd_list(output: &str) -> Vec<AvdInfo> {
    let mut avds = Vec::new();
    let mut current: Option<AvdInfo> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Name:") {
            if let Some(mut avd) = current.take()
                && !avd.name.is_empty()
            {
                avd.api_level = extract_api_level(&avd.target);
                avds.push(avd);
            }
            current = Some(AvdInfo {
                name: rest.trim().to_string(),
                device: String::new(),
                path: String::new(),
                target: String::new(),
                api_level: "Unknown".to_string(),
                abi: String::new(),
                skin: String::new(),
                sdcard: String::new(),
            });
        } else if let Some(ref mut avd) = current {
            if let Some(rest) = trimmed.strip_prefix("Device:") {
                avd.device = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Path:") {
                avd.path = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Target:") {
                avd.target = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Based on:") {
                if avd.target.is_empty() {
                    avd.target = rest.trim().to_string();
                }
            } else if let Some(rest) = trimmed.strip_prefix("Tag/ABI:") {
                avd.abi = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Skin:") {
                avd.skin = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Sdcard:") {
                avd.sdcard = rest.trim().to_string();
            }
        }
    }

    if let Some(mut avd) = current
        && !avd.name.is_empty()
    {
        avd.api_level = extract_api_level(&avd.target);
        avds.push(avd);
    }

    avds
}

/// Safely parses `avdmanager list device` output without breaking on IDs containing `"or"`.
pub fn parse_device_definitions(output: &str) -> Vec<DeviceDefinition> {
    let mut devices = Vec::new();
    let mut current: Option<DeviceDefinition> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("id:") {
            if let Some(dev) = current.take()
                && !dev.id.is_empty()
            {
                devices.push(dev);
            }
            let id = if let Some((_, quoted)) = rest.split_once(" or ") {
                quoted.trim().trim_matches('"').to_string()
            } else {
                rest.trim().trim_matches('"').to_string()
            };
            current = Some(DeviceDefinition {
                id,
                name: String::new(),
                oem: String::new(),
                tag: String::new(),
            });
        } else if let Some(ref mut dev) = current {
            if let Some(rest) = trimmed.strip_prefix("Name:") {
                dev.name = rest.trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("OEM") {
                dev.oem = rest.trim().trim_start_matches(':').trim().to_string();
            } else if let Some(rest) = trimmed.strip_prefix("Tag") {
                dev.tag = rest.trim().trim_start_matches(':').trim().to_string();
            }
        }
    }

    if let Some(dev) = current
        && !dev.id.is_empty()
    {
        devices.push(dev);
    }

    devices
}

pub fn list_avds(sdk_path: &str, java_home: Option<&str>) -> AppResult<Vec<AvdInfo>> {
    let cmd = resolve_tool(sdk_path, "avdmanager")
        .ok_or_else(|| AppError::ToolNotFound("avdmanager".to_string()))?;

    let output = run_command(&cmd, &["list", "avd"], Some(sdk_path), java_home, None)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() && stdout.trim().is_empty() {
        return Err(AppError::CommandFailed {
            command: "avdmanager list avd".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(parse_avd_list(&stdout))
}

pub fn list_device_definitions(
    sdk_path: &str,
    java_home: Option<&str>,
) -> AppResult<Vec<DeviceDefinition>> {
    let cmd = resolve_tool(sdk_path, "avdmanager")
        .ok_or_else(|| AppError::ToolNotFound("avdmanager".to_string()))?;

    let output = run_command(&cmd, &["list", "device"], Some(sdk_path), java_home, None)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Err(AppError::CommandFailed {
            command: "avdmanager list device".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(parse_device_definitions(&stdout))
}

pub fn create_avd(
    sdk_path: &str,
    java_home: Option<&str>,
    name: &str,
    package: &str,
    device: &str,
) -> AppResult<String> {
    let cmd = resolve_tool(sdk_path, "avdmanager")
        .ok_or_else(|| AppError::ToolNotFound("avdmanager".to_string()))?;

    let mut args = vec!["create", "avd", "-n", name, "-k", package];
    if !device.trim().is_empty() {
        args.push("-d");
        args.push(device.trim());
    }

    let output = run_command(&cmd, &args, Some(sdk_path), java_home, Some(b"no\n"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Err(AppError::CommandFailed {
            command: "avdmanager create avd".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(format!("AVD '{name}' created successfully"))
}

pub fn delete_avd(
    sdk_path: &str,
    java_home: Option<&str>,
    name: &str,
    is_running: bool,
) -> AppResult<String> {
    if is_running {
        return Err(AppError::AvdRunning(name.to_string()));
    }

    let cmd = resolve_tool(sdk_path, "avdmanager")
        .ok_or_else(|| AppError::ToolNotFound("avdmanager".to_string()))?;

    let output = run_command(
        &cmd,
        &["delete", "avd", "-n", name],
        Some(sdk_path),
        java_home,
        None,
    )?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Err(AppError::CommandFailed {
            command: "avdmanager delete avd".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(format!("AVD '{name}' deleted"))
}

pub fn rename_avd(
    sdk_path: &str,
    java_home: Option<&str>,
    old_name: &str,
    new_name: &str,
    is_running: bool,
) -> AppResult<String> {
    if is_running {
        return Err(AppError::AvdRunning(old_name.to_string()));
    }

    let cmd = resolve_tool(sdk_path, "avdmanager")
        .ok_or_else(|| AppError::ToolNotFound("avdmanager".to_string()))?;

    let output = run_command(
        &cmd,
        &["move", "avd", "-n", old_name, "-r", new_name],
        Some(sdk_path),
        java_home,
        None,
    )?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        return Err(AppError::CommandFailed {
            command: "avdmanager move avd".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(format!("AVD renamed from '{old_name}' to '{new_name}'"))
}

pub fn duplicate_avd(source_name: &str, new_name: &str, is_running: bool) -> AppResult<String> {
    if is_running {
        return Err(AppError::AvdRunning(source_name.to_string()));
    }
    let root = avd_home_dir();
    duplicate_avd_in(&root, source_name, new_name)
}

pub fn duplicate_avd_in(avd_root: &Path, source_name: &str, new_name: &str) -> AppResult<String> {
    let src_dir = resolve_avd_dir(avd_root, source_name);
    if !src_dir.is_dir() {
        return Err(AppError::ConfigNotFound(
            source_name.to_string(),
            src_dir.to_string_lossy().to_string(),
        ));
    }
    let dst_dir = avd_root.join(format!("{new_name}.avd"));
    let dst_ini = avd_root.join(format!("{new_name}.ini"));
    if dst_dir.exists() || dst_ini.exists() {
        return Err(AppError::InvalidName(
            new_name.to_string(),
            "An AVD with this name already exists".to_string(),
        ));
    }

    copy_dir_recursive(&src_dir, &dst_dir)?;

    // Copy & update .ini pointer.
    let src_ini = avd_root.join(format!("{source_name}.ini"));
    let ini_content = if src_ini.is_file() {
        let raw = std::fs::read_to_string(&src_ini)?;
        let mut lines = Vec::new();
        let mut wrote_path = false;
        for line in raw.lines() {
            if let Some((k, _)) = line.split_once('=') {
                let key = k.trim();
                if key == "path" {
                    lines.push(format!("path={}", dst_dir.to_string_lossy()));
                    wrote_path = true;
                    continue;
                }
                if key == "path.rel" {
                    continue;
                }
            }
            lines.push(line.to_string());
        }
        if !wrote_path {
            lines.push(format!("path={}", dst_dir.to_string_lossy()));
        }
        format!("{}\n", lines.join("\n"))
    } else {
        format!(
            "avd.ini.encoding=UTF-8\npath={}\n",
            dst_dir.to_string_lossy()
        )
    };
    write_file_atomic(&dst_ini, &ini_content)?;

    // Update display name inside the duplicated config.ini.
    let dst_config = dst_dir.join("config.ini");
    if dst_config.is_file() {
        let mut updates = BTreeMap::new();
        updates.insert("avd.ini.displayname".to_string(), new_name.to_string());
        updates.insert("AvdId".to_string(), new_name.to_string());
        update_config_file(&dst_config, &updates)?;
    }

    // Drop lock files from the clone.
    for lock in ["multiinstance.lock", "hardware-qemu.ini.lock"] {
        let lp = dst_dir.join(lock);
        if lp.exists() {
            let _ = std::fs::remove_file(&lp);
        }
    }

    Ok(format!("Duplicated '{source_name}' as '{new_name}'"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

pub fn wipe_avd_data(name: &str, is_running: bool) -> AppResult<String> {
    if is_running {
        return Err(AppError::AvdRunning(name.to_string()));
    }
    let dir = get_avd_path(name);
    wipe_avd_dir(&dir, name)
}

pub fn wipe_avd_dir(avd_dir: &Path, name: &str) -> AppResult<String> {
    if !avd_dir.is_dir() {
        return Err(AppError::ConfigNotFound(
            name.to_string(),
            avd_dir.to_string_lossy().to_string(),
        ));
    }

    let targets = [
        "userdata-qemu.img",
        "userdata-qemu.img.qcow2",
        "userdata.img",
        "cache.img",
        "cache.img.qcow2",
        "encryptionkey.img",
        "encryptionkey.img.qcow2",
        "multiinstance.lock",
        "hardware-qemu.ini.lock",
        "emulator-user.ini",
    ];

    for file in targets {
        let path = avd_dir.join(file);
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
    }

    let snapshots = avd_dir.join("snapshots");
    if snapshots.exists() {
        std::fs::remove_dir_all(&snapshots)?;
    }

    Ok(format!("Data wiped for AVD '{name}'"))
}

pub fn read_avd_config(name: &str) -> AppResult<BTreeMap<String, String>> {
    let config_path = get_avd_path(name).join("config.ini");
    read_config_file(name, &config_path)
}

pub fn read_config_file(name: &str, config_path: &Path) -> AppResult<BTreeMap<String, String>> {
    if !config_path.is_file() {
        return Err(AppError::ConfigNotFound(
            name.to_string(),
            config_path.to_string_lossy().to_string(),
        ));
    }
    let content = std::fs::read_to_string(config_path)?;
    Ok(parse_ini(&content))
}

pub fn parse_ini(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            map.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    map
}

pub fn update_avd_config(name: &str, updates: &BTreeMap<String, String>) -> AppResult<String> {
    let config_path = get_avd_path(name).join("config.ini");
    if !config_path.is_file() {
        return Err(AppError::ConfigNotFound(
            name.to_string(),
            config_path.to_string_lossy().to_string(),
        ));
    }
    update_config_file(&config_path, updates)?;
    Ok(format!("Settings updated for '{name}'"))
}

pub fn update_config_file(config_path: &Path, updates: &BTreeMap<String, String>) -> AppResult<()> {
    let content = std::fs::read_to_string(config_path)?;
    let updated = merge_ini_content(&content, updates);
    write_file_atomic(config_path, &updated)
}

pub fn merge_ini_content(content: &str, updates: &BTreeMap<String, String>) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut seen = HashSet::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
            && let Some((key_raw, _)) = line.split_once('=')
        {
            let key = key_raw.trim();
            if let Some(new_val) = updates.get(key) {
                out_lines.push(format!("{key}={new_val}"));
                seen.insert(key.to_string());
                continue;
            }
        }
        out_lines.push(line.to_string());
    }

    for (key, value) in updates {
        if !seen.contains(key) {
            out_lines.push(format!("{key}={value}"));
        }
    }

    if out_lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", out_lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn extracts_api_level_safely() {
        assert_eq!(extract_api_level("Android 14.0 (API level 34)"), "34");
        assert_eq!(extract_api_level("Android 15 (API level: 35)"), "35");
        assert_eq!(extract_api_level("Android API 33"), "33");
        assert_eq!(extract_api_level("android-36"), "36");
        assert_eq!(extract_api_level("Custom Target"), "Unknown");
    }

    #[test]
    fn parses_devices_containing_or_substring() {
        let sample = r#"
Available devices definitions:
id: 0 or "motorola_fold"
    Name: Motorola Fold Portrait
    OEM : Motorola
    Tag : google_apis
id: 1 or "pixel_8"
    Name: Pixel 8
    OEM : Google
"#;
        let devs = parse_device_definitions(sample);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].id, "motorola_fold");
        assert_eq!(devs[0].name, "Motorola Fold Portrait");
        assert_eq!(devs[0].oem, "Motorola");
        assert_eq!(devs[0].tag, "google_apis");
        assert_eq!(devs[1].id, "pixel_8");
    }

    #[test]
    fn resolves_path_rel_in_ini() {
        let dir = tempdir().unwrap();
        let avd_root = dir.path().join("avd");
        std::fs::create_dir_all(&avd_root).unwrap();
        std::fs::write(
            avd_root.join("Pixel.ini"),
            "avd.ini.encoding=UTF-8\npath.rel=avd/Pixel.avd\n",
        )
        .unwrap();
        let resolved = resolve_avd_dir(&avd_root, "Pixel");
        assert_eq!(resolved, dir.path().join("avd/Pixel.avd"));
    }

    #[test]
    fn validates_avd_names() {
        let existing = vec!["Pixel_8".to_string()];
        assert!(validate_avd_name("", &existing).is_err());
        assert!(validate_avd_name("bad name!", &existing).is_err());
        assert!(validate_avd_name("pixel_8", &existing).is_err());
        assert_eq!(
            validate_avd_name("Pixel_9.API-35", &existing).unwrap(),
            "Pixel_9.API-35"
        );
    }

    #[test]
    fn merges_ini_preserving_comments_and_trailing_newline() {
        let original = "# Header comment\nhw.ramSize=1536\n# Another\nsdcard.size=512M\n";
        let mut updates = BTreeMap::new();
        updates.insert("hw.ramSize".to_string(), "4096".to_string());
        updates.insert("hw.cpu.ncore".to_string(), "4".to_string());
        let merged = merge_ini_content(original, &updates);
        assert!(merged.starts_with("# Header comment\nhw.ramSize=4096\n"));
        assert!(merged.contains("# Another\nsdcard.size=512M\n"));
        assert!(merged.ends_with("hw.cpu.ncore=4\n"));
    }

    #[test]
    fn wipes_avd_artifacts_and_reports_running() {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join("userdata-qemu.img"), "x").unwrap();
        std::fs::write(dir.path().join("cache.img.qcow2"), "x").unwrap();
        std::fs::write(dir.path().join("multiinstance.lock"), "x").unwrap();
        std::fs::create_dir_all(dir.path().join("snapshots/default_boot")).unwrap();

        assert!(wipe_avd_data("TestAvd", true).is_err());
        wipe_avd_dir(dir.path(), "TestAvd").unwrap();

        assert!(!dir.path().join("userdata-qemu.img").exists());
        assert!(!dir.path().join("cache.img.qcow2").exists());
        assert!(!dir.path().join("multiinstance.lock").exists());
        assert!(!dir.path().join("snapshots").exists());
    }

    #[test]
    fn duplicates_avd_cleanly() {
        let dir = tempdir().unwrap();
        let avd_root = dir.path().join("avd");
        let src_dir = avd_root.join("Orig.avd");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::write(src_dir.join("config.ini"), "AvdId=Orig\nhw.ramSize=2048\n").unwrap();
        std::fs::write(
            avd_root.join("Orig.ini"),
            format!("path={}\n", src_dir.to_string_lossy()),
        )
        .unwrap();

        duplicate_avd_in(&avd_root, "Orig", "Copy").unwrap();
        let copy_cfg = std::fs::read_to_string(avd_root.join("Copy.avd/config.ini")).unwrap();
        assert!(copy_cfg.contains("AvdId=Copy"));
        assert!(copy_cfg.contains("avd.ini.displayname=Copy"));
        assert!(copy_cfg.contains("hw.ramSize=2048"));
        assert!(avd_root.join("Copy.ini").is_file());
    }
}
