use semver::Version;
use serde::Deserialize;

use crate::core::error::{AppError, AppResult};

pub const REPO_SLUG: &str = "dcryptoniun/avd-manager";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO_URL: &str = "https://github.com/dcryptoniun/avd-manager";
pub const ANDROID_CMDLINE_TOOLS_URL: &str =
    "https://developer.android.com/studio#command-line-tools-only";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub body: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate,
    UpdateAvailable(ReleaseInfo),
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

pub fn check_for_updates() -> AppResult<UpdateCheckResult> {
    let url = format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest");
    let response = ureq::get(&url)
        .header("User-Agent", &format!("avd-manager/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| AppError::Network(e.to_string()))?;

    let release: GithubRelease = response
        .into_body()
        .read_json()
        .map_err(|e| AppError::Network(e.to_string()))?;

    Ok(compare_release(CURRENT_VERSION, release))
}

fn compare_release(current_str: &str, release: GithubRelease) -> UpdateCheckResult {
    let current = parse_version(current_str);
    let latest = parse_version(&release.tag_name);

    let (Some(curr_v), Some(latest_v)) = (current, latest) else {
        return UpdateCheckResult::UpToDate;
    };

    if latest_v > curr_v {
        let matched = select_platform_asset(
            &release.assets,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        let (asset_name, asset_url) = match matched {
            Some(a) => (Some(a.name.clone()), Some(a.browser_download_url.clone())),
            None => (None, None),
        };
        UpdateCheckResult::UpdateAvailable(ReleaseInfo {
            version: latest_v.to_string(),
            tag_name: release.tag_name,
            html_url: release.html_url,
            body: release.body,
            asset_url,
            asset_name,
        })
    } else {
        UpdateCheckResult::UpToDate
    }
}

pub fn parse_version(raw: &str) -> Option<Version> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(trimmed).ok()
}

fn select_platform_asset<'a>(
    assets: &'a [GithubAsset],
    os: &str,
    arch: &str,
) -> Option<&'a GithubAsset> {
    let matches_arch = |name: &str| {
        let lower = name.to_ascii_lowercase();
        match arch {
            "aarch64" => lower.contains("aarch64") || lower.contains("arm64"),
            "x86_64" => {
                lower.contains("x86_64") || lower.contains("x64") || lower.contains("amd64")
            }
            _ => true,
        }
    };

    let preferred_exts: &[&str] = match os {
        "macos" => &[".dmg", ".tar.gz"],
        "windows" => &[".msi", "-setup.exe", ".exe", ".zip"],
        "linux" => &[".appimage", ".deb", ".tar.gz"],
        _ => &[".tar.gz", ".zip"],
    };

    for ext in preferred_exts {
        if let Some(asset) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(ext) && matches_arch(&a.name))
        {
            return Some(asset);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> GithubAsset {
        GithubAsset {
            name: name.to_string(),
            browser_download_url: format!("https://example.com/{name}"),
        }
    }

    #[test]
    fn compares_versions_correctly() {
        let rel = GithubRelease {
            tag_name: "v2.1.0".to_string(),
            html_url: "https://example.com/rel".to_string(),
            body: "New features".to_string(),
            assets: vec![asset("avd-manager-2.1.0-aarch64-apple-darwin.dmg")],
        };
        assert!(matches!(
            compare_release("2.0.0", rel),
            UpdateCheckResult::UpdateAvailable(info) if info.version == "2.1.0"
        ));

        let same = GithubRelease {
            tag_name: "v2.0.0".to_string(),
            html_url: "https://example.com/rel".to_string(),
            body: String::new(),
            assets: vec![],
        };
        assert_eq!(compare_release("2.0.0", same), UpdateCheckResult::UpToDate);
    }

    #[test]
    fn picks_matching_platform_asset() {
        let assets = vec![
            asset("avd-manager-x86_64.AppImage"),
            asset("avd-manager-x86_64.deb"),
            asset("avd-manager-aarch64.dmg"),
            asset("avd-manager-x86_64.msi"),
        ];
        assert_eq!(
            select_platform_asset(&assets, "linux", "x86_64")
                .unwrap()
                .name,
            "avd-manager-x86_64.AppImage"
        );
        assert_eq!(
            select_platform_asset(&assets, "macos", "aarch64")
                .unwrap()
                .name,
            "avd-manager-aarch64.dmg"
        );
        assert_eq!(
            select_platform_asset(&assets, "windows", "x86_64")
                .unwrap()
                .name,
            "avd-manager-x86_64.msi"
        );
    }
}
