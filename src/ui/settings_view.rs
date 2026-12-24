use gpui_kit::base::StyledExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    Window, div, px,
};

use crate::app::AvdManagerApp;
use crate::settings::ThemeMode;
use crate::ui::icons;
use crate::updater::{CURRENT_VERSION, GITHUB_REPO_URL};

const GPU_MODES: &[(&str, &str)] = &[
    ("auto", "Auto"),
    ("host", "Host (GPU)"),
    ("guest", "Guest"),
    ("swiftshader_indirect", "SwiftShader"),
];

pub fn render_settings_view(
    app: &AvdManagerApp,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let env = app.env.as_ref();

    let selected_theme_idx = match app.settings.theme {
        ThemeMode::Light => 0,
        ThemeMode::Dark => 1,
        ThemeMode::System => 2,
    };

    let selected_gpu_idx = GPU_MODES
        .iter()
        .position(|(k, _)| *k == app.settings.launch_options.gpu)
        .unwrap_or(0);

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            // Header
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            Label::new("Settings")
                                .text_xl()
                                .font_semibold()
                                .text_color(theme.foreground),
                        )
                        .child(
                            Label::new("Configure appearance, SDK environment, launch defaults, and updates")
                                .text_xs()
                                .text_color(theme.muted_foreground),
                        ),
                ),
        )
        .child(
            div()
                .id("settings-scroll")
                .flex_1()
                .overflow_y_scroll()
                .px_6()
                .py_5()
                .flex()
                .flex_col()
                .gap_5()
                // Appearance
                .child(section_card(
                    "Appearance",
                    icons::SUN,
                    cx,
                    vec![row_item(
                        "Theme",
                        "Choose light, dark, or follow your OS appearance",
                        TabBar::new("theme-tabs")
                            .segmented()
                            .small()
                            .selected_index(selected_theme_idx)
                            .child(Tab::new().label("Light").icon(icons::icon(icons::SUN)))
                            .child(Tab::new().label("Dark").icon(icons::icon(icons::MOON)))
                            .child(Tab::new().label("System").icon(icons::icon(icons::MONITOR)))
                            .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                let mode = match idx {
                                    0 => ThemeMode::Light,
                                    1 => ThemeMode::Dark,
                                    _ => ThemeMode::System,
                                };
                                this.set_theme_mode(mode, window, cx);
                            }))
                            .into_any_element(),
                        cx,
                    )
                    .into_any_element()],
                ))
                // Environment
                .child(section_card(
                    "Environment",
                    icons::HARD_DRIVE,
                    cx,
                    vec![
                        env_row(
                            "Android SDK",
                            env.and_then(|e| e.sdk_path.as_deref()),
                            env.is_some_and(|e| e.is_sdk_valid),
                            false,
                            cx,
                        )
                        .into_any_element(),
                        env_row(
                            "Java / JDK",
                            env.and_then(|e| e.java_version.as_deref()),
                            env.is_some_and(|e| e.is_java_valid),
                            env.is_some_and(|e| e.is_java_valid && !e.is_java_compatible),
                            cx,
                        )
                        .into_any_element(),
                        simple_path_row(
                            "avdmanager",
                            env.and_then(|e| e.avdmanager_path.as_deref()),
                            cx,
                        )
                        .into_any_element(),
                        simple_path_row(
                            "sdkmanager",
                            env.and_then(|e| e.sdkmanager_path.as_deref()),
                            cx,
                        )
                        .into_any_element(),
                        simple_path_row(
                            "emulator",
                            env.and_then(|e| e.emulator_path.as_deref()),
                            cx,
                        )
                        .into_any_element(),
                        simple_path_row("adb", env.and_then(|e| e.adb_path.as_deref()), cx)
                            .into_any_element(),
                    ],
                ))
                // SDK Path config
                .child(section_card(
                    "SDK Path Configuration",
                    icons::FOLDER_OPEN,
                    cx,
                    vec![
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&app.sdk_path_input)))
                            .child(
                                Button::new("settings-browse-sdk")
                                    .outline()
                                    .icon(icons::icon(icons::FOLDER_OPEN))
                                    .label("Browse…")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.browse_sdk_path(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("settings-apply-sdk")
                                    .primary()
                                    .label("Apply")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.apply_sdk_path(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("settings-redetect")
                                    .outline()
                                    .loading(app.env_loading)
                                    .icon(icons::icon(icons::REFRESH))
                                    .label("Re-detect")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.detect_environment(cx);
                                    })),
                            )
                            .into_any_element(),
                    ],
                ))
                // Launch defaults
                .child(section_card(
                    "Default Launch Options",
                    icons::CPU,
                    cx,
                    vec![
                        row_item(
                            "GPU Acceleration",
                            "Graphics rendering mode passed to -gpu",
                            TabBar::new("gpu-tabs")
                                .segmented()
                                .small()
                                .selected_index(selected_gpu_idx)
                                .children(GPU_MODES.iter().map(|(_, label)| Tab::new().label(*label)))
                                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                    if let Some((key, _)) = GPU_MODES.get(*idx) {
                                        this.settings.launch_options.gpu = (*key).to_string();
                                        this.save_settings();
                                        cx.notify();
                                    }
                                }))
                                .into_any_element(),
                            cx,
                        )
                        .into_any_element(),
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .pt_1()
                            .child(
                                Checkbox::new("opt-cold-boot")
                                    .label("Cold boot (skip snapshot)")
                                    .checked(app.settings.launch_options.cold_boot)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.launch_options.cold_boot = *val;
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Checkbox::new("opt-no-snapshot")
                                    .label("Disable snapshots (-no-snapshot)")
                                    .checked(app.settings.launch_options.no_snapshot)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.launch_options.no_snapshot = *val;
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Checkbox::new("opt-no-audio")
                                    .label("Disable audio")
                                    .checked(app.settings.launch_options.no_audio)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.launch_options.no_audio = *val;
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Checkbox::new("opt-no-boot-anim")
                                    .label("Skip boot animation")
                                    .checked(app.settings.launch_options.no_boot_anim)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.launch_options.no_boot_anim = *val;
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Checkbox::new("opt-reset-win")
                                    .label("Reset emulator window position on launch")
                                    .checked(app.settings.launch_options.reset_window_position)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.launch_options.reset_window_position = *val;
                                        this.save_settings();
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                    ],
                ))
                // Updates & About
                .child(section_card(
                    "About & Updates",
                    icons::INFO,
                    cx,
                    {
                        let mut rows = vec![
                            row_item(
                                "AVD Manager",
                                "Open-source native Rust + GPUI Android Virtual Device Manager",
                                Tag::primary().child(format!("v{CURRENT_VERSION}")).into_any_element(),
                                cx,
                            )
                            .into_any_element(),
                            row_item(
                                "Check for updates on startup",
                                "Query GitHub Releases in the background when opening the app",
                                Switch::new("switch-auto-update-check")
                                    .checked(app.settings.check_updates_on_startup)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        this.settings.check_updates_on_startup = *val;
                                        this.save_settings();
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                                cx,
                            )
                            .into_any_element(),
                            row_item(
                                "Updates",
                                "Compare against latest GitHub Release",
                                Button::new("btn-check-updates")
                                    .outline()
                                    .small()
                                    .loading(app.checking_updates)
                                    .icon(icons::icon(icons::REFRESH))
                                    .label(if app.checking_updates {
                                        "Checking…"
                                    } else {
                                        "Check for Updates"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.check_updates(true, window, cx);
                                    }))
                                    .into_any_element(),
                                cx,
                            )
                            .into_any_element(),
                            row_item(
                                "Source & License",
                                "MIT License — source code on GitHub",
                                Button::new("btn-open-github")
                                    .outline()
                                    .small()
                                    .icon(icons::icon(icons::EXTERNAL_LINK))
                                    .label("GitHub")
                                    .on_click(|_, _, _| {
                                        let _ = open::that(GITHUB_REPO_URL);
                                    })
                                    .into_any_element(),
                                cx,
                            )
                            .into_any_element(),
                        ];

                        if let Some(rel) = &app.available_update {
                            let release_url = rel.html_url.clone();
                            let dl_url = rel.asset_url.clone();
                            rows.push(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        Alert::info(
                                            "update-available-banner",
                                            format!(
                                                "Version {} is available (you are on v{}).",
                                                rel.tag_name, CURRENT_VERSION
                                            ),
                                        )
                                        .title("Update Available"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .when_some(dl_url, |r, url| {
                                                r.child(
                                                    Button::new("btn-download-update")
                                                        .primary()
                                                        .small()
                                                        .icon(icons::icon(icons::DOWNLOAD))
                                                        .label("Download Installer")
                                                        .on_click(move |_, _, _| {
                                                            let _ = open::that(&url);
                                                        }),
                                                )
                                            })
                                            .child(
                                                Button::new("btn-open-release")
                                                    .outline()
                                                    .small()
                                                    .icon(icons::icon(icons::EXTERNAL_LINK))
                                                    .label("Release Notes")
                                                    .on_click(move |_, _, _| {
                                                        let _ = open::that(&release_url);
                                                    }),
                                            ),
                                    )
                                    .into_any_element(),
                            );
                        }

                        rows
                    },
                )),
        )
}

fn section_card(
    title: &'static str,
    icon_path: &'static str,
    cx: &Context<AvdManagerApp>,
    children: Vec<gpui_kit::AnyElement>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    icons::icon(icon_path)
                        .w(px(15.))
                        .h(px(15.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    Label::new(title)
                        .text_sm()
                        .font_semibold()
                        .text_color(theme.foreground),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .children(children),
        )
}

fn row_item(
    title: &'static str,
    desc: &'static str,
    right: gpui_kit::AnyElement,
    cx: &Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .child(Label::new(title).text_sm().text_color(theme.foreground))
                .child(
                    Label::new(desc)
                        .text_xs()
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(right)
}

fn env_row(
    title: &'static str,
    value: Option<&str>,
    ok: bool,
    warn: bool,
    cx: &Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let tag = if warn {
        Tag::warning().child("Upgrade JDK 17+")
    } else if ok {
        Tag::success().child("Found")
    } else {
        Tag::danger().child("Missing")
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(Label::new(title).text_sm().text_color(theme.foreground))
        .child(
            div().flex().items_center().gap_2().child(tag).child(
                div()
                    .max_w(px(360.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(value.unwrap_or("Not detected").to_string()),
            ),
        )
}

fn simple_path_row(
    title: &'static str,
    value: Option<&str>,
    cx: &Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            Label::new(title)
                .text_xs()
                .text_color(theme.muted_foreground),
        )
        .child(
            div()
                .max_w(px(440.))
                .overflow_hidden()
                .text_ellipsis()
                .text_xs()
                .text_color(if value.is_some() {
                    theme.foreground
                } else {
                    theme.danger
                })
                .child(value.unwrap_or("Not found").to_string()),
        )
}
