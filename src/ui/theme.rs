use gpui_kit::component::theme::{Theme, ThemeMode as KitThemeMode};
use gpui_kit::{App, Window, hsla};

use crate::settings::ThemeMode;

/// Applies the selected Light/Dark/System mode to GPUI Kit's global theme
/// and layers in AVD Manager's indigo primary accent palette.
pub fn apply_theme(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
    match mode {
        ThemeMode::Light => Theme::change(KitThemeMode::Light, window, cx),
        ThemeMode::Dark => Theme::change(KitThemeMode::Dark, window, cx),
        ThemeMode::System => Theme::sync_system_appearance(window, cx),
    }

    let is_dark = Theme::global(cx).is_dark();
    let theme = Theme::global_mut(cx);

    if is_dark {
        // Refined indigo accent on dark slate surfaces.
        theme.primary = hsla(238. / 360., 0.89, 0.74, 1.0);
        theme.primary_hover = hsla(239. / 360., 0.84, 0.67, 1.0);
        theme.primary_active = hsla(242. / 360., 0.80, 0.60, 1.0);
        theme.primary_foreground = hsla(0., 0., 1., 1.0);
        theme.accent = hsla(238. / 360., 0.89, 0.74, 0.16);
        theme.accent_foreground = hsla(238. / 360., 0.90, 0.82, 1.0);
    } else {
        // Crisp indigo accent on clean light surfaces.
        theme.primary = hsla(239. / 360., 0.84, 0.67, 1.0);
        theme.primary_hover = hsla(243. / 360., 0.75, 0.59, 1.0);
        theme.primary_active = hsla(245. / 360., 0.70, 0.52, 1.0);
        theme.primary_foreground = hsla(0., 0., 1., 1.0);
        theme.accent = hsla(239. / 360., 0.84, 0.67, 0.10);
        theme.accent_foreground = hsla(243. / 360., 0.75, 0.45, 1.0);
    }
}
