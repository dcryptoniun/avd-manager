use gpui_kit::base::StyledExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    Window, div, img, px,
};

use crate::app::{AvdManagerApp, NavPage};
use crate::ui::assets::APP_LOGO_PATH;
use crate::ui::icons;
use crate::updater::CURRENT_VERSION;

pub fn render_sidebar(
    app: &AvdManagerApp,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let running_count = app.running_emulators.len() + app.starting_avds.len();
    let updates_count = app.packages.iter().filter(|p| p.has_update()).count();
    let sdk_ok = app.env.as_ref().is_some_and(|e| e.is_sdk_valid);

    div()
        .w(px(236.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .child(
            // Brand header
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .px_4()
                .py_4()
                .border_b_1()
                .border_color(theme.sidebar_border)
                .child(img(APP_LOGO_PATH).w(px(30.)).h(px(30.)).rounded(px(8.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            Label::new("AVD Manager")
                                .text_sm()
                                .font_semibold()
                                .text_color(theme.sidebar_foreground),
                        )
                        .child(
                            Label::new(format!("v{CURRENT_VERSION}"))
                                .text_xs()
                                .text_color(theme.muted_foreground),
                        ),
                ),
        )
        .child(
            // Navigation list
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .px_2p5()
                .py_3()
                .child(section_label("MANAGEMENT", cx))
                .child(nav_item(
                    "nav-devices",
                    "Virtual Devices",
                    icons::SMARTPHONE,
                    NavPage::Devices,
                    app.current_page == NavPage::Devices,
                    if running_count > 0 {
                        Some((running_count.to_string(), true))
                    } else {
                        None
                    },
                    cx,
                ))
                .child(div().h(px(8.)))
                .child(section_label("ANDROID SDK", cx))
                .child(nav_item(
                    "nav-platforms",
                    "SDK Platforms",
                    icons::PACKAGE,
                    NavPage::Platforms,
                    app.current_page == NavPage::Platforms,
                    None,
                    cx,
                ))
                .child(nav_item(
                    "nav-images",
                    "System Images",
                    icons::LAYERS,
                    NavPage::SystemImages,
                    app.current_page == NavPage::SystemImages,
                    None,
                    cx,
                ))
                .child(nav_item(
                    "nav-tools",
                    "SDK Tools",
                    icons::WRENCH,
                    NavPage::Tools,
                    app.current_page == NavPage::Tools,
                    if updates_count > 0 {
                        Some((updates_count.to_string(), false))
                    } else {
                        None
                    },
                    cx,
                ))
                .child(div().h(px(8.)))
                .child(section_label("APPLICATION", cx))
                .child(nav_item(
                    "nav-settings",
                    "Settings",
                    icons::SETTINGS,
                    NavPage::Settings,
                    app.current_page == NavPage::Settings,
                    app.available_update
                        .as_ref()
                        .map(|_| ("New".to_string(), false)),
                    cx,
                )),
        )
        .child(
            // Footer with Console toggle + SDK status
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(theme.sidebar_border)
                .child(
                    Button::new("sidebar-console-toggle")
                        .ghost()
                        .small()
                        .w_full()
                        .justify_start()
                        .icon(icons::icon(icons::TERMINAL))
                        .label(if app.console_open {
                            "Hide Console"
                        } else {
                            "Show Console"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_console(cx);
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(px(6.))
                        .bg(theme.background)
                        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(if sdk_ok {
                            theme.success
                        } else {
                            theme.danger
                        }))
                        .child(
                            Label::new(if sdk_ok {
                                "SDK Connected"
                            } else {
                                "SDK Not Found"
                            })
                            .text_xs()
                            .text_color(theme.muted_foreground),
                        ),
                ),
        )
}

fn section_label(text: &'static str, cx: &Context<AvdManagerApp>) -> impl IntoElement {
    div()
        .px_2p5()
        .pb_1()
        .text_xs()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

fn nav_item(
    id: &'static str,
    label: &'static str,
    icon_path: &'static str,
    page: NavPage,
    active: bool,
    badge: Option<(String, bool)>,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let bg = if active { theme.accent } else { theme.sidebar };
    let fg = if active {
        theme.primary
    } else {
        theme.sidebar_foreground
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .px_2p5()
        .py_2()
        .rounded(px(7.))
        .cursor_pointer()
        .bg(bg)
        .text_color(fg)
        .hover(move |s| if active { s } else { s.bg(theme.list_hover) })
        .on_click(cx.listener(move |this, _, window, cx| {
            this.navigate(page, window, cx);
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .child(icons::icon(icon_path).text_color(fg).w(px(16.)).h(px(16.)))
                .child(Label::new(label).text_sm().font_medium().text_color(fg)),
        )
        .when_some(badge, |this, (text, is_success)| {
            let tag = if is_success {
                Tag::success().rounded_full().child(text)
            } else {
                Tag::warning().rounded_full().child(text)
            };
            this.child(tag)
        })
}
