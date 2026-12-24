use std::env;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::process::{find_in_path, run_command};

pub const MIN_RECOMMENDED_JAVA_MAJOR: u32 = 17;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnvironmentStatus {
    pub sdk_path: Option<String>,
    pub java_home: Option<String>,
    pub java_executable: Option<String>,
    pub java_version: Option<String>,
    pub java_major: Option<u32>,
    pub avdmanager_path: Option<String>,
    pub sdkmanager_path: Option<String>,
    pub emulator_path: Option<String>,
    pub adb_path: Option<String>,
    pub is_sdk_valid: bool,
    pub is_java_valid: bool,
    pub is_java_compatible: bool,
    pub missing_tools: Vec<String>,
    pub warnings: Vec<String>,
}

impl EnvironmentStatus {
    pub fn sdk_path_str(&self) -> Option<&str> {
        self.sdk_path.as_deref()
    }

    pub fn java_home_str(&self) -> Option<&str> {
        self.java_home.as_deref()
    }
}

pub fn home_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        env::var_os("USERPROFILE").map(PathBuf::from)
    } else {
        env::var_os("HOME").map(PathBuf::from)
    }
}

pub fn candidate_sdk_paths(custom_override: Option<&str>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(custom) = custom_override
        && !custom.trim().is_empty()
    {
        candidates.push(PathBuf::from(custom.trim()));
    }

    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(val) = env::var(var)
            && !val.trim().is_empty()
        {
            candidates.push(PathBuf::from(val.trim()));
        }
    }

    if let Some(home) = home_dir() {
        if cfg!(target_os = "windows") {
            candidates.push(
                home.join("AppData")
                    .join("Local")
                    .join("Android")
                    .join("Sdk"),
            );
            candidates.push(home.join("Android").join("Sdk"));
            candidates.push(PathBuf::from(r"C:\Android\Sdk"));
            candidates.push(PathBuf::from(r"C:\Android\sdk"));
            candidates.push(PathBuf::from(r"C:\android\sdk"));
        } else if cfg!(target_os = "macos") {
            candidates.push(home.join("Library").join("Android").join("sdk"));
            candidates.push(home.join("Android").join("Sdk"));
            candidates.push(PathBuf::from(
                "/opt/homebrew/share/android-commandlinetools",
            ));
            candidates.push(PathBuf::from("/usr/local/share/android-commandlinetools"));
        } else {
            candidates.push(home.join("Android").join("Sdk"));
            candidates.push(home.join("android").join("sdk"));
            candidates.push(PathBuf::from("/opt/android-sdk"));
            candidates.push(PathBuf::from("/usr/lib/android-sdk"));
        }
    }

    candidates
}

pub fn find_sdk_path(custom_override: Option<&str>) -> Option<String> {
    // Prefer the first existing candidate that actually contains at least one SDK tool;
    // otherwise fall back to the first existing directory.
    let candidates = candidate_sdk_paths(custom_override);
    let mut first_existing: Option<PathBuf> = None;

    for path in candidates {
        if path.is_dir() {
            if first_existing.is_none() {
                first_existing = Some(path.clone());
            }
            let s = path.to_string_lossy().to_string();
            if find_tool_in_sdk(&s, "sdkmanager").is_some()
                || find_tool_in_sdk(&s, "avdmanager").is_some()
                || find_tool_in_sdk(&s, "emulator").is_some()
                || find_tool_in_sdk(&s, "adb").is_some()
            {
                return Some(s);
            }
        }
    }

    first_existing.map(|p| p.to_string_lossy().to_string())
}

/// Resolves an Android SDK tool binary inside `sdk_path`, supporting:
/// - `cmdline-tools/latest/bin/<tool>`
/// - versioned `cmdline-tools/<version>/bin/<tool>` (newest version first)
/// - `cmdline-tools/bin/<tool>`
/// - legacy `tools/bin/<tool>`
/// - `emulator/emulator(.exe)`
/// - `platform-tools/adb(.exe)`
pub fn find_tool_in_sdk(sdk_path: &str, tool_name: &str) -> Option<String> {
    let sdk = Path::new(sdk_path);
    if !sdk.is_dir() {
        return None;
    }

    let script_ext = if cfg!(target_os = "windows") {
        ".bat"
    } else {
        ""
    };
    let bin_ext = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };

    if tool_name == "emulator" {
        let p = sdk.join("emulator").join(format!("emulator{bin_ext}"));
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }

    if tool_name == "adb" {
        let p = sdk.join("platform-tools").join(format!("adb{bin_ext}"));
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }

    let tool_file = format!("{tool_name}{script_ext}");
    let cmdline_root = sdk.join("cmdline-tools");

    // 1. cmdline-tools/latest/bin/<tool>
    let latest = cmdline_root.join("latest").join("bin").join(&tool_file);
    if latest.is_file() {
        return Some(latest.to_string_lossy().to_string());
    }

    // 2. Versioned cmdline-tools/<version>/bin/<tool>, highest version first.
    if let Ok(entries) = std::fs::read_dir(&cmdline_root) {
        let mut versioned: Vec<(Vec<u64>, String, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_dir() {
                    return None;
                }
                let dir_name = entry.file_name().to_string_lossy().to_string();
                if dir_name == "latest" || dir_name == "bin" {
                    return None;
                }
                let candidate = path.join("bin").join(&tool_file);
                if candidate.is_file() {
                    let key = parse_numeric_segments(&dir_name);
                    Some((key, dir_name, candidate))
                } else {
                    None
                }
            })
            .collect();

        versioned.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        if let Some((_, _, best)) = versioned.into_iter().next() {
            return Some(best.to_string_lossy().to_string());
        }
    }

    // 3. cmdline-tools/bin/<tool>
    let direct = cmdline_root.join("bin").join(&tool_file);
    if direct.is_file() {
        return Some(direct.to_string_lossy().to_string());
    }

    // 4. Legacy tools/bin/<tool>
    let legacy = sdk.join("tools").join("bin").join(&tool_file);
    if legacy.is_file() {
        return Some(legacy.to_string_lossy().to_string());
    }

    None
}

/// Resolves an SDK tool inside `sdk_path`, falling back to `PATH` only if not found in SDK.
pub fn resolve_tool(sdk_path: &str, tool_name: &str) -> Option<String> {
    find_tool_in_sdk(sdk_path, tool_name)
        .or_else(|| find_in_path(tool_name).map(|p| p.to_string_lossy().to_string()))
}

fn parse_numeric_segments(s: &str) -> Vec<u64> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|seg| !seg.is_empty())
        .filter_map(|seg| seg.parse::<u64>().ok())
        .collect()
}

pub fn validate_sdk_tools(sdk_path: &str) -> Vec<String> {
    let mut missing = Vec::new();
    for tool in ["avdmanager", "sdkmanager", "emulator", "adb"] {
        if find_tool_in_sdk(sdk_path, tool).is_none() {
            missing.push(tool.to_string());
        }
    }
    missing
}

/// Parses a Java major version from `java -version` output.
/// Handles legacy (`1.8.0_402` → `8`) and modern (`17.0.10`, `21.0.3`, `23`) formats.
pub fn parse_java_major(version_line: &str) -> Option<u32> {
    let quoted = version_line
        .split('"')
        .nth(1)
        .unwrap_or(version_line)
        .trim();

    let parts: Vec<&str> = quoted
        .split(|c: char| c == '.' || c == '-' || c == '_' || c == '+' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();

    let first = parts.first()?.parse::<u32>().ok()?;
    if first == 1 {
        parts.get(1)?.parse::<u32>().ok()
    } else {
        Some(first)
    }
}

fn detect_java() -> (Option<String>, Option<String>, Option<String>, Option<u32>) {
    let java_bin = if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    };

    let mut java_home = env::var("JAVA_HOME").ok().filter(|s| !s.trim().is_empty());
    let mut candidates: Vec<(Option<String>, String)> = Vec::new();

    if let Some(ref home) = java_home {
        let exe = Path::new(home).join("bin").join(java_bin);
        if exe.is_file() {
            candidates.push((Some(home.clone()), exe.to_string_lossy().to_string()));
        }
    }

    if let Some(found) = find_in_path("java") {
        let inferred_home = found
            .parent()
            .and_then(|bin| bin.parent())
            .map(|p| p.to_string_lossy().to_string());
        candidates.push((inferred_home, found.to_string_lossy().to_string()));
    }

    // Platform-specific common JDK roots when neither JAVA_HOME nor PATH yields a JDK.
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = run_command("/usr/libexec/java_home", &[], None, None, None)
            && output.status.success()
        {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let exe = Path::new(&path).join("bin").join("java");
            if exe.is_file() {
                candidates.push((Some(path), exe.to_string_lossy().to_string()));
            }
        }
    }

    for (cand_home, cand_exe) in candidates {
        if let Ok(output) = run_command(&cand_exe, &["-version"], None, cand_home.as_deref(), None)
        {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let combined = if stderr.to_lowercase().contains("version") {
                stderr
            } else {
                stdout
            };
            if let Some(line) = combined.lines().next().map(|l| l.trim().to_string())
                && !line.is_empty()
            {
                let major = parse_java_major(&line);
                if java_home.is_none() {
                    java_home = cand_home;
                }
                return (java_home, Some(cand_exe), Some(line), major);
            }
        }
    }

    (java_home, None, None, None)
}

pub fn detect_environment(custom_sdk_override: Option<&str>) -> EnvironmentStatus {
    let sdk_path = find_sdk_path(custom_sdk_override);
    let (java_home, java_executable, java_version, java_major) = detect_java();

    let (avdmanager_path, sdkmanager_path, emulator_path, adb_path) =
        if let Some(ref sdk) = sdk_path {
            (
                find_tool_in_sdk(sdk, "avdmanager"),
                find_tool_in_sdk(sdk, "sdkmanager"),
                find_tool_in_sdk(sdk, "emulator"),
                find_tool_in_sdk(sdk, "adb"),
            )
        } else {
            (None, None, None, None)
        };

    let mut missing_tools = Vec::new();
    if avdmanager_path.is_none() {
        missing_tools.push("avdmanager".to_string());
    }
    if sdkmanager_path.is_none() {
        missing_tools.push("sdkmanager".to_string());
    }
    if emulator_path.is_none() {
        missing_tools.push("emulator".to_string());
    }
    if adb_path.is_none() {
        missing_tools.push("adb".to_string());
    }

    let is_sdk_valid = sdk_path.is_some()
        && avdmanager_path.is_some()
        && sdkmanager_path.is_some()
        && emulator_path.is_some();

    let is_java_valid = java_version.is_some();
    let is_java_compatible = java_major
        .map(|m| m >= MIN_RECOMMENDED_JAVA_MAJOR)
        .unwrap_or(false);

    let mut warnings = Vec::new();
    if is_java_valid && !is_java_compatible {
        let ver = java_major
            .map(|m| format!("Java {m}"))
            .unwrap_or_else(|| "an unknown Java version".to_string());
        warnings.push(format!(
            "Detected {ver}. Android command-line tools recommend JDK {MIN_RECOMMENDED_JAVA_MAJOR}+."
        ));
    }
    if is_sdk_valid && adb_path.is_none() {
        warnings.push(
            "platform-tools (adb) is missing. Running emulator detection and stop commands require adb."
                .to_string(),
        );
    }

    EnvironmentStatus {
        sdk_path,
        java_home,
        java_executable,
        java_version,
        java_major,
        avdmanager_path,
        sdkmanager_path,
        emulator_path,
        adb_path,
        is_sdk_valid,
        is_java_valid,
        is_java_compatible,
        missing_tools,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_java_major_versions() {
        assert_eq!(parse_java_major(r#"java version "1.8.0_402""#), Some(8));
        assert_eq!(
            parse_java_major(r#"openjdk version "11.0.22" 2024-01-16"#),
            Some(11)
        );
        assert_eq!(
            parse_java_major(r#"openjdk version "17.0.10" 2024-01-16"#),
            Some(17)
        );
        assert_eq!(
            parse_java_major(r#"openjdk version "21.0.3" 2024-04-16 LTS"#),
            Some(21)
        );
        assert_eq!(
            parse_java_major(r#"java version "23" 2024-09-17"#),
            Some(23)
        );
        assert_eq!(parse_java_major("no digits here"), None);
    }

    #[test]
    fn finds_versioned_cmdline_tools_highest_first() {
        let dir = tempdir().unwrap();
        let ext = if cfg!(target_os = "windows") {
            ".bat"
        } else {
            ""
        };
        let v10 = dir.path().join("cmdline-tools/10.0/bin");
        let v16 = dir.path().join("cmdline-tools/16.0/bin");
        std::fs::create_dir_all(&v10).unwrap();
        std::fs::create_dir_all(&v16).unwrap();
        std::fs::write(v10.join(format!("sdkmanager{ext}")), "").unwrap();
        std::fs::write(v16.join(format!("sdkmanager{ext}")), "").unwrap();

        let found = find_tool_in_sdk(dir.path().to_str().unwrap(), "sdkmanager").unwrap();
        assert!(found.contains("16.0"), "expected 16.0, got {found}");
    }

    #[test]
    fn prefers_latest_over_versioned_cmdline_tools() {
        let dir = tempdir().unwrap();
        let ext = if cfg!(target_os = "windows") {
            ".bat"
        } else {
            ""
        };
        let latest = dir.path().join("cmdline-tools/latest/bin");
        let v16 = dir.path().join("cmdline-tools/16.0/bin");
        std::fs::create_dir_all(&latest).unwrap();
        std::fs::create_dir_all(&v16).unwrap();
        std::fs::write(latest.join(format!("avdmanager{ext}")), "").unwrap();
        std::fs::write(v16.join(format!("avdmanager{ext}")), "").unwrap();

        let found = find_tool_in_sdk(dir.path().to_str().unwrap(), "avdmanager").unwrap();
        assert!(found.contains("latest"), "expected latest, got {found}");
    }
}
