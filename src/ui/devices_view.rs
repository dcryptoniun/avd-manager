use gpui_kit::base::{Disableable, StyledExt};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use crate::app::AvdManagerApp;
use crate::core::avd::AvdInfo;
use crate::ui::icons;

pub fn render_devices_view(
    app: &AvdManagerApp,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let query = app
        .avd_search_input
        .read(cx)
        .value()
        .to_string()
        .to_lowercase();

    let filtered: Vec<&AvdInfo> = app
        .avds
        .iter()
        .filter(|a| {
            query.is_empty()
                || a.name.to_lowercase().contains(&query)
                || a.device.to_lowercase().contains(&query)
                || a.api_level.to_lowercase().contains(&query)
                || a.abi.to_lowercase().contains(&query)
        })
        .collect();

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
                .gap_4()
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
                            Label::new("Virtual Devices")
                                .text_xl()
                                .font_semibold()
                                .text_color(theme.foreground),
                        )
                        .child(
                            Label::new(format!(
                                "{} configured · {} running",
                                app.avds.len(),
                                app.running_emulators.len()
                            ))
                            .text_xs()
                            .text_color(theme.muted_foreground),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(220.))
                                .child(Input::new(&app.avd_search_input).cleanable(true)),
                        )
                        .child(
                            Button::new("devices-refresh")
                                .ghost()
                                .icon(icons::icon(icons::REFRESH))
                                .tooltip("Refresh AVDs (Cmd/Ctrl+R)")
                                .loading(app.avds_loading)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_avds(cx);
                                    this.refresh_running_emulators(cx);
                                })),
                        )
                        .child(
                            Button::new("devices-new-avd")
                                .primary()
                                .icon(icons::icon(icons::PLUS))
                                .label("New AVD")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_create_avd_dialog(window, cx);
                                })),
                        ),
                ),
        )
        .child(if app.avds_loading && app.avds.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(Spinner::new().large())
                .child(
                    Label::new("Loading virtual devices…")
                        .text_sm()
                        .text_color(theme.muted_foreground),
                )
                .into_any_element()
        } else if app.avds.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_6()
                .child(
                    div()
                        .w(px(56.))
                        .h(px(56.))
                        .rounded_full()
                        .bg(theme.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::icon(icons::SMARTPHONE)
                                .w(px(26.))
                                .h(px(26.))
                                .text_color(theme.primary),
                        ),
                )
                .child(
                    Label::new("No Virtual Devices")
                        .text_lg()
                        .font_semibold()
                        .text_color(theme.foreground),
                )
                .child(
                    Label::new("Create your first Android Virtual Device to start testing.")
                        .text_sm()
                        .text_color(theme.muted_foreground),
                )
                .child(
                    Button::new("empty-create-avd")
                        .primary()
                        .icon(icons::icon(icons::PLUS))
                        .label("Create AVD")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_create_avd_dialog(window, cx);
                        })),
                )
                .into_any_element()
        } else if filtered.is_empty() {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    Label::new("No matching virtual devices")
                        .text_sm()
                        .text_color(theme.muted_foreground),
                )
                .into_any_element()
        } else {
            let mut cards = Vec::with_capacity(filtered.len());
            for avd in filtered {
                cards.push(render_avd_card(app, avd, cx));
            }
            div()
                .id("devices-scroll")
                .flex_1()
                .overflow_y_scroll()
                .p_6()
                .child(div().flex().flex_wrap().gap_4().children(cards))
                .into_any_element()
        })
}

fn render_avd_card(
    app: &AvdManagerApp,
    avd: &AvdInfo,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme().clone();
    let running_emu = app.find_running_emulator(&avd.name);
    let is_running = running_emu.is_some();
    let is_offline = running_emu.is_some_and(|e| e.status != "device");
    let is_starting = !is_running && app.starting_avds.contains(&avd.name);

    let avd_for_settings = avd.clone();
    let avd_for_rename = avd.clone();
    let avd_for_dup = avd.clone();
    let avd_for_folder = avd.name.clone();
    let avd_for_wipe = avd.name.clone();
    let avd_for_delete = avd.name.clone();
    let avd_for_stop = avd.name.clone();
    let avd_for_launch = avd.name.clone();
    let avd_for_cold = avd.name.clone();
    let id_key = avd.name.clone();

    let status_tag = if is_running && is_offline {
        Tag::warning().rounded_full().child("Booting…")
    } else if is_running {
        Tag::success().rounded_full().child("Running")
    } else if is_starting {
        Tag::info().rounded_full().child("Starting…")
    } else {
        Tag::secondary().rounded_full().child("Stopped")
    };

    div()
        .id(ElementId::Name(format!("avd-card-{id_key}").into()))
        .w(px(336.))
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(12.))
        .border_1()
        .border_color(if is_running {
            theme.success
        } else {
            theme.border
        })
        .bg(theme.secondary)
        // Header row
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .w(px(38.))
                                .h(px(38.))
                                .flex_shrink_0()
                                .rounded(px(9.))
                                .bg(theme.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    icons::icon(icons::SMARTPHONE)
                                        .w(px(18.))
                                        .h(px(18.))
                                        .text_color(theme.primary),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .text_sm()
                                        .font_semibold()
                                        .text_color(theme.foreground)
                                        .child(avd.name.clone()),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(if avd.device.is_empty() {
                                            "Custom Device".to_string()
                                        } else {
                                            avd.device.clone()
                                        }),
                                ),
                        ),
                )
                .child(status_tag),
        )
        // Metadata grid
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2p5()
                .rounded(px(8.))
                .bg(theme.background)
                .border_1()
                .border_color(theme.border)
                .child(meta_row("API Level", &format!("API {}", avd.api_level), cx))
                .child(meta_row(
                    "ABI / Tag",
                    if avd.abi.is_empty() { "N/A" } else { &avd.abi },
                    cx,
                ))
                .child(meta_row(
                    "Target",
                    if avd.target.is_empty() {
                        "N/A"
                    } else {
                        &avd.target
                    },
                    cx,
                )),
        )
        // Secondary actions row
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_0p5()
                .child(
                    Button::new(ElementId::Name(format!("avd-cfg-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Hardware Settings")
                        .icon(icons::icon(icons::SETTINGS))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_avd_config_dialog(avd_for_settings.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new(ElementId::Name(format!("avd-rename-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Rename")
                        .disabled(is_running || is_starting)
                        .icon(icons::icon(icons::PENCIL))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_rename_avd_dialog(avd_for_rename.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new(ElementId::Name(format!("avd-dup-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Duplicate")
                        .disabled(is_running || is_starting)
                        .icon(icons::icon(icons::COPY_PLUS))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_duplicate_avd_dialog(avd_for_dup.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new(ElementId::Name(format!("avd-folder-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Open AVD Folder")
                        .icon(icons::icon(icons::FOLDER_OPEN))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_avd_folder(&avd_for_folder, window, cx);
                        })),
                )
                .child(
                    Button::new(ElementId::Name(format!("avd-wipe-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Wipe Data")
                        .disabled(is_running || is_starting)
                        .icon(icons::icon(icons::ERASER))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.confirm_wipe_avd(avd_for_wipe.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new(ElementId::Name(format!("avd-del-{id_key}").into()))
                        .ghost()
                        .xsmall()
                        .tooltip("Delete AVD")
                        .disabled(is_running || is_starting)
                        .icon(icons::icon(icons::TRASH).text_color(theme.danger))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.confirm_delete_avd(avd_for_delete.clone(), window, cx);
                        })),
                ),
        )
        // Primary launch/stop footer
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(is_running, |row| {
                    row.child(
                        Button::new(ElementId::Name(format!("avd-stop-{id_key}").into()))
                            .danger()
                            .small()
                            .flex_1()
                            .icon(icons::icon(icons::SQUARE))
                            .label("Stop")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.stop_emulator_by_name(&avd_for_stop, window, cx);
                            })),
                    )
                })
                .when(!is_running, |row| {
                    row.child(
                        Button::new(ElementId::Name(format!("avd-launch-{id_key}").into()))
                            .primary()
                            .small()
                            .flex_1()
                            .loading(is_starting)
                            .disabled(is_starting)
                            .icon(icons::icon(icons::PLAY))
                            .label(if is_starting { "Starting…" } else { "Launch" })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.launch_avd(&avd_for_launch, false, window, cx);
                            })),
                    )
                    .child(
                        Button::new(ElementId::Name(format!("avd-cold-{id_key}").into()))
                            .outline()
                            .small()
                            .flex_1()
                            .disabled(is_starting)
                            .icon(icons::icon(icons::SNOWFLAKE))
                            .label("Cold Boot")
                            .tooltip("Skip saved snapshot and perform a fresh boot")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.launch_avd(&avd_for_cold, true, window, cx);
                            })),
                    )
                }),
        )
}

fn meta_row(label: &'static str, value: &str, cx: &Context<AvdManagerApp>) -> impl IntoElement {
    let theme = cx.theme().clone();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            Label::new(label)
                .text_xs()
                .text_color(theme.muted_foreground),
        )
        .child(
            div()
                .max_w(px(210.))
                .overflow_hidden()
                .text_ellipsis()
                .text_xs()
                .font_medium()
                .text_color(theme.foreground)
                .child(value.to_string()),
        )
}
