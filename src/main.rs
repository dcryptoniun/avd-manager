// Prevents an extra console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::{
    AppContext as _, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, application,
    init, open_window, px, size,
};

use avd_manager::app::AvdManagerApp;
use avd_manager::ui::assets::AppAssets;

fn main() {
    application().with_assets(AppAssets).run(|cx| {
        init(cx);
        avd_manager::app::register_actions(cx);

        let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(860.), px(560.))),
            titlebar: Some(TitlebarOptions {
                title: Some("AVD Manager".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        open_window(options, cx, |window, cx| {
            cx.new(|cx| AvdManagerApp::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
