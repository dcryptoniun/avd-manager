use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString, assets::Assets as KitAssets};

pub const APP_LOGO_PATH: &str = "app/logo.png";
const APP_LOGO_BYTES: &[u8] = include_bytes!("../../assets/icons/64x64.png");

/// Wraps GPUI Kit's bundled Lucide icon assets and adds the embedded AVD Manager logo.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_LOGO_PATH {
            return Ok(Some(Cow::Borrowed(APP_LOGO_BYTES)));
        }
        KitAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = KitAssets.list(path)?;
        if path.is_empty() || path == "app" {
            items.push(APP_LOGO_PATH.into());
        }
        Ok(items)
    }
}
