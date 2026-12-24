use async_channel::Sender;
use serde::{Deserialize, Serialize};

use crate::core::avd::get_avd_path;
use crate::core::env::resolve_tool;
use crate::core::error::{AppError, AppResult};
use crate::core::process::{ProcessEvent, format_failure_details, run_command, spawn_streaming};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmulatorInstance {
    pub serial: String,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LaunchOptions {
    pub cold_boot: bool,
    pub wipe_data: bool,
    pub no_snapshot: bool,
    pub gpu: String,
    pub no_audio: bool,
    pub no_boot_anim: bool,
    #[serde(default)]
    pub reset_window_position: bool,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            cold_boot: false,
            wipe_data: false,
            no_snapshot: false,
            gpu: "auto".to_string(),
            no_audio: false,
            no_boot_anim: false,
            reset_window_position: false,
        }
    }
}

pub fn build_emulator_args(avd_name: &str, options: &LaunchOptions) -> Vec<String> {
    let mut args = vec!["-avd".to_string(), avd_name.to_string()];

    if options.cold_boot {
        args.push("-no-snapshot-load".to_string());
    }
    if options.wipe_data {
        args.push("-wipe-data".to_string());
    }
    if options.no_snapshot {
        args.push("-no-snapshot".to_string());
    }
    if !options.gpu.trim().is_empty() {
        args.push("-gpu".to_string());
        args.push(options.gpu.trim().to_string());
    }
    if options.no_audio {
        args.push("-no-audio".to_string());
    }
    if options.no_boot_anim {
        args.push("-no-boot-anim".to_string());
    }

    args
}

pub fn launch_emulator(
    sdk_path: &str,
    java_home: Option<&str>,
    avd_name: &str,
    options: &LaunchOptions,
    tx: Sender<ProcessEvent>,
) -> AppResult<u32> {
    let cmd = resolve_tool(sdk_path, "emulator")
        .ok_or_else(|| AppError::ToolNotFound("emulator".to_string()))?;

    // Only reset saved window position when explicitly requested by the user.
    if options.reset_window_position {
        let ini_path = get_avd_path(avd_name).join("emulator-user.ini");
        if ini_path.exists() {
            let _ = std::fs::remove_file(&ini_path);
        }
    }

    let args = build_emulator_args(avd_name, options);

    spawn_streaming(
        cmd,
        args,
        Some(sdk_path.to_string()),
        java_home.map(|s| s.to_string()),
        None,
        tx,
        None,
    )
}

/// Parses `adb devices` lines into `(serial, status)` pairs for emulator instances.
pub fn parse_adb_devices(output: &str) -> Vec<(String, String)> {
    let mut devices = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("emulator-") {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if let (Some(serial), Some(status)) = (parts.next(), parts.next()) {
            devices.push((serial.to_string(), status.to_string()));
        }
    }
    devices
}

/// Parses `adb -s <serial> emu avd name` output, ignoring status/error lines (`OK`, `KO:`, `error:`).
pub fn parse_avd_name_output(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed == "OK"
            || trimmed.starts_with("KO:")
            || trimmed.starts_with("error:")
            || trimmed.starts_with('*')
        {
            continue;
        }
        return Some(trimmed.to_string());
    }
    None
}

pub fn list_running_emulators(
    sdk_path: &str,
    java_home: Option<&str>,
) -> AppResult<Vec<EmulatorInstance>> {
    let adb =
        resolve_tool(sdk_path, "adb").ok_or_else(|| AppError::ToolNotFound("adb".to_string()))?;

    let output = run_command(&adb, &["devices"], Some(sdk_path), java_home, None)?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::CommandFailed {
            command: "adb devices".to_string(),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut instances = Vec::new();

    for (serial, status) in parse_adb_devices(&stdout) {
        let name = if status == "device" {
            get_emulator_name(&adb, &serial, sdk_path, java_home).unwrap_or_else(|| serial.clone())
        } else {
            // While offline/booting, emu avd name may still succeed; try best-effort.
            get_emulator_name(&adb, &serial, sdk_path, java_home).unwrap_or_else(|| serial.clone())
        };
        instances.push(EmulatorInstance {
            serial,
            name,
            status,
        });
    }

    Ok(instances)
}

fn get_emulator_name(
    adb: &str,
    serial: &str,
    sdk_path: &str,
    java_home: Option<&str>,
) -> Option<String> {
    let output = run_command(
        adb,
        &["-s", serial, "emu", "avd", "name"],
        Some(sdk_path),
        java_home,
        None,
    )
    .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_avd_name_output(&stdout)
}

pub fn stop_emulator(sdk_path: &str, java_home: Option<&str>, serial: &str) -> AppResult<String> {
    let adb =
        resolve_tool(sdk_path, "adb").ok_or_else(|| AppError::ToolNotFound("adb".to_string()))?;

    let output = run_command(
        &adb,
        &["-s", serial, "emu", "kill"],
        Some(sdk_path),
        java_home,
        None,
    )?;

    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::CommandFailed {
            command: format!("adb -s {serial} emu kill"),
            code: output.status.code(),
            details: format_failure_details(&stdout, &stderr),
        });
    }

    Ok(format!("Stop signal sent to '{serial}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_adb_devices_output() {
        let sample = r#"
* daemon not running; starting now at tcp:5037
* daemon started successfully
List of devices attached
emulator-5554	device
emulator-5556	offline
R5CN30ABCDE	device
"#;
        let devs = parse_adb_devices(sample);
        assert_eq!(
            devs,
            vec![
                ("emulator-5554".to_string(), "device".to_string()),
                ("emulator-5556".to_string(), "offline".to_string()),
            ]
        );
    }

    #[test]
    fn parses_avd_name_ignoring_errors_and_ok() {
        assert_eq!(
            parse_avd_name_output("Pixel_8_API_35\r\nOK\r\n").as_deref(),
            Some("Pixel_8_API_35")
        );
        assert_eq!(parse_avd_name_output("KO: unknown command\n"), None);
        assert_eq!(parse_avd_name_output("error: device offline\n"), None);
        assert_eq!(parse_avd_name_output("OK\n"), None);
    }
}
