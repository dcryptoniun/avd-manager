use gpui_kit::base::StyledExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, img, px};

use crate::app::AvdManagerApp;
use crate::ui::assets::APP_LOGO_PATH;
use crate::ui::icons;
use crate::updater::ANDROID_CMDLINE_TOOLS_URL;

pub fn render_setup_wizard(
    app: &AvdManagerApp,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();

    if app.env_loading && app.env.is_none() {
        return div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(theme.background)
            .child(Spinner::new().large())
            .child(
                Label::new("Detecting Android SDK and Java environment…")
                    .text_sm()
                    .text_color(theme.muted_foreground),
            );
    }

    let env = app.env.as_ref();
    let sdk_found = env.is_some_and(|e| e.sdk_path.is_some());
    let sdk_detail = env
        .and_then(|e| e.sdk_path.clone())
        .unwrap_or_else(|| "Not found".to_string());

    let java_ok = env.is_some_and(|e| e.is_java_valid);
    let java_compat = env.is_some_and(|e| e.is_java_compatible);
    let java_detail = env
        .and_then(|e| e.java_version.clone())
        .unwrap_or_else(|| "Not found (JDK 17+ required)".to_string());

    let avd_ok = env.is_some_and(|e| e.avdmanager_path.is_some());
    let sdkmgr_ok = env.is_some_and(|e| e.sdkmanager_path.is_some());
    let emu_ok = env.is_some_and(|e| e.emulator_path.is_some());
    let adb_ok = env.is_some_and(|e| e.adb_path.is_some());

    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .bg(theme.background)
        .child(
            div()
                .w_full()
                .max_w(px(560.))
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .rounded(px(14.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            img(APP_LOGO_PATH)
                                .w(px(44.))
                                .h(px(44.))
                                .rounded(px(10.)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    Label::new("Welcome to AVD Manager")
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(theme.foreground),
                                )
                                .child(
                                    Label::new(
                                        "Configure your Android SDK path and verify required tools.",
                                    )
                                    .text_sm()
                                    .text_color(theme.muted_foreground),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .child(status_row("Android SDK", &sdk_detail, sdk_found, false, cx))
                        .child(status_row(
                            "Java / JDK",
                            &java_detail,
                            java_ok,
                            java_ok && !java_compat,
                            cx,
                        ))
                        .child(status_row(
                            "avdmanager CLI",
                            if avd_ok { "Found" } else { "Missing" },
                            avd_ok,
                            false,
                            cx,
                        ))
                        .child(status_row(
                            "sdkmanager CLI",
                            if sdkmgr_ok { "Found" } else { "Missing" },
                            sdkmgr_ok,
                            false,
                            cx,
                        ))
                        .child(status_row(
                            "Android Emulator",
                            if emu_ok { "Found" } else { "Missing" },
                            emu_ok,
                            false,
                            cx,
                        ))
                        .child(status_row(
                            "ADB (platform-tools)",
                            if adb_ok {
                                "Found"
                            } else {
                                "Missing (recommended)"
                            },
                            adb_ok,
                            !adb_ok && sdk_found,
                            cx,
                        )),
                )
                .when(java_ok && !java_compat, |this| {
                    this.child(
                        Alert::warning(
                            "java-version-warn",
                            "Modern Android command-line tools require JDK 17 or newer.",
                        )
                        .title("Java Version Warning"),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            Label::new("Android SDK Path")
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.muted_foreground),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .child(Input::new(&app.sdk_path_input)),
                                )
                                .child(
                                    Button::new("wizard-browse-sdk")
                                        .outline()
                                        .icon(icons::icon(icons::FOLDER_OPEN))
                                        .label("Browse…")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.browse_sdk_path(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("wizard-apply-sdk")
                                        .primary()
                                        .label("Apply")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.apply_sdk_path(window, cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .pt_1()
                        .child(
                            Button::new("wizard-download-tools")
                                .ghost()
                                .small()
                                .icon(icons::icon(icons::EXTERNAL_LINK))
                                .label("Get Command-line Tools")
                                .on_click(|_, _, _| {
                                    let _ = open::that(ANDROID_CMDLINE_TOOLS_URL);
                                }),
                        )
                        .child(
                            Button::new("wizard-redetect")
                                .outline()
                                .small()
                                .loading(app.env_loading)
                                .icon(icons::icon(icons::REFRESH))
                                .label("Re-detect")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.detect_environment(cx);
                                })),
                        ),
                ),
        )
}

fn status_row(
    title: &'static str,
    detail: &str,
    ok: bool,
    warn: bool,
    cx: &Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (icon_path, color) = if warn {
        (icons::ALERT, theme.warning)
    } else if ok {
        (icons::CIRCLE_CHECK, theme.success)
    } else {
        (icons::CIRCLE_X, theme.danger)
    };

    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .py_0p5()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    icons::icon(icon_path)
                        .text_color(color)
                        .w(px(15.))
                        .h(px(15.)),
                )
                .child(Label::new(title).text_sm().text_color(theme.foreground)),
        )
        .child(
            div()
                .max_w(px(280.))
                .overflow_hidden()
                .text_ellipsis()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(detail.to_string()),
        )
}
