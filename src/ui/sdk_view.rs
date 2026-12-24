use gpui_kit::base::{Disableable, StyledExt};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use crate::app::AvdManagerApp;
use crate::core::sdk::{PackageStatus, SdkPackage};
use crate::ui::icons;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdkCategory {
    Platforms,
    SystemImages,
    Tools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SdkStatusFilter {
    #[default]
    All,
    Installed,
    Updates,
    Available,
}

impl SdkStatusFilter {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Installed,
            2 => Self::Updates,
            3 => Self::Available,
            _ => Self::All,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Installed => 1,
            Self::Updates => 2,
            Self::Available => 3,
        }
    }
}

pub fn render_sdk_view(
    app: &AvdManagerApp,
    category: SdkCategory,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (title, desc, search_input, status_filter) = match category {
        SdkCategory::Platforms => (
            "SDK Platforms",
            "Install and manage Android SDK platforms and sources",
            &app.platforms_search_input,
            app.platforms_filter,
        ),
        SdkCategory::SystemImages => (
            "System Images",
            "Download emulator system images required to create AVDs",
            &app.images_search_input,
            app.images_filter,
        ),
        SdkCategory::Tools => (
            "SDK Tools",
            "Manage build tools, platform tools, emulator, and NDK packages",
            &app.tools_search_input,
            app.tools_filter,
        ),
    };

    let query = search_input.read(cx).value().to_string().to_lowercase();
    let any_sdk_busy = app.sdk_task_running;

    let category_packages: Vec<&SdkPackage> = app
        .packages
        .iter()
        .filter(|p| match category {
            SdkCategory::Platforms => p.is_platform(),
            SdkCategory::SystemImages => p.is_system_image(),
            SdkCategory::Tools => p.is_tool(),
        })
        .collect();

    let installed_count = category_packages
        .iter()
        .filter(|p| p.is_installed())
        .count();
    let update_count = category_packages.iter().filter(|p| p.has_update()).count();

    let filtered: Vec<&SdkPackage> = category_packages
        .into_iter()
        .filter(|p| match status_filter {
            SdkStatusFilter::All => true,
            SdkStatusFilter::Installed => p.is_installed(),
            SdkStatusFilter::Updates => p.has_update(),
            SdkStatusFilter::Available => p.status == PackageStatus::Available,
        })
        .filter(|p| {
            query.is_empty()
                || p.path.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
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
                .flex_col()
                .gap_3()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    Label::new(title)
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(theme.foreground),
                                )
                                .child(
                                    Label::new(format!(
                                        "{desc} · {installed_count} installed · {update_count} updates"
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
                                    Button::new("sdk-refresh")
                                        .ghost()
                                        .icon(icons::icon(icons::REFRESH))
                                        .tooltip("Refresh package list")
                                        .loading(app.packages_loading)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.refresh_packages(cx);
                                        })),
                                )
                                .child(
                                    Button::new("sdk-licenses")
                                        .outline()
                                        .small()
                                        .disabled(any_sdk_busy)
                                        .icon(icons::icon(icons::SHIELD_CHECK))
                                        .label("Accept Licenses")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.run_accept_licenses(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("sdk-update-all")
                                        .primary()
                                        .small()
                                        .disabled(any_sdk_busy)
                                        .icon(icons::icon(icons::ARROW_UP))
                                        .label("Update All")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.run_update_all_packages(window, cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    // Filter bar
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            TabBar::new(ElementId::Name(
                                format!("sdk-status-filter-{title}").into(),
                            ))
                                .segmented()
                                .small()
                                .selected_index(status_filter.index())
                                .child(Tab::new().label("All"))
                                .child(Tab::new().label("Installed"))
                                .child(Tab::new().label(if update_count > 0 {
                                    format!("Updates ({update_count})")
                                } else {
                                    "Updates".to_string()
                                }))
                                .child(Tab::new().label("Available"))
                                .on_click(cx.listener(move |this, idx: &usize, _, cx| {
                                    let next = SdkStatusFilter::from_index(*idx);
                                    match category {
                                        SdkCategory::Platforms => this.platforms_filter = next,
                                        SdkCategory::SystemImages => this.images_filter = next,
                                        SdkCategory::Tools => this.tools_filter = next,
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .w(px(260.))
                                .child(Input::new(search_input).cleanable(true)),
                        ),
                ),
        )
        .child(
            // Column header
            div()
                .flex()
                .items_center()
                .px_6()
                .py_2()
                .bg(theme.sidebar)
                .border_b_1()
                .border_color(theme.border)
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child(div().flex_1().child("PACKAGE"))
                .child(div().w(px(140.)).child("VERSION"))
                .child(div().w(px(120.)).child("STATUS"))
                .child(div().w(px(110.)).flex().justify_end().child("ACTION")),
        )
        .child(
            if app.packages_loading && app.packages.is_empty() {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(Spinner::new().large())
                    .child(
                        Label::new("Loading SDK packages from sdkmanager…")
                            .text_sm()
                            .text_color(theme.muted_foreground),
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
                        Label::new("No packages match your current filter.")
                            .text_sm()
                            .text_color(theme.muted_foreground),
                    )
                    .into_any_element()
            } else {
                let mut rows = Vec::with_capacity(filtered.len());
                for (i, pkg) in filtered.into_iter().enumerate() {
                    rows.push(render_package_row(app, pkg, i % 2 == 1, any_sdk_busy, cx));
                }
                div()
                    .id(ElementId::Name(format!("sdk-scroll-{title}").into()))
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            },
        )
}

fn render_package_row(
    app: &AvdManagerApp,
    pkg: &SdkPackage,
    striped: bool,
    any_busy: bool,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme().clone();
    let hover_bg = theme.table_hover;
    let is_this_busy = app.active_package_op.as_deref() == Some(pkg.path.as_str());
    let pkg_install = pkg.path.clone();
    let pkg_remove = pkg.path.clone();

    let version_text = match &pkg.update_version {
        Some(next) => format!("{} → {}", pkg.version, next),
        None => pkg.version.clone(),
    };

    let status_badge = match pkg.status {
        PackageStatus::Installed => Tag::success().rounded_full().child("Installed"),
        PackageStatus::UpdateAvailable => Tag::warning().rounded_full().child("Update"),
        PackageStatus::Available => Tag::secondary().rounded_full().child("Available"),
    };

    div()
        .id(ElementId::Name(format!("pkg-row-{}", pkg.path).into()))
        .flex()
        .items_center()
        .gap_3()
        .px_6()
        .py_2p5()
        .bg(if striped {
            theme.table_even
        } else {
            theme.background
        })
        .border_b_1()
        .border_color(theme.table_row_border)
        .hover(move |s| s.bg(hover_bg))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_sm()
                        .font_medium()
                        .text_color(theme.foreground)
                        .child(pkg.path.clone()),
                )
                .when(
                    !pkg.description.is_empty() && pkg.description != pkg.path,
                    |col| {
                        col.child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(pkg.description.clone()),
                        )
                    },
                ),
        )
        .child(
            div()
                .w(px(140.))
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(version_text),
        )
        .child(div().w(px(120.)).child(status_badge))
        .child(
            div()
                .w(px(110.))
                .flex()
                .justify_end()
                .child(match pkg.status {
                    PackageStatus::Installed => {
                        Button::new(ElementId::Name(format!("pkg-rm-{}", pkg.path).into()))
                            .danger()
                            .xsmall()
                            .loading(is_this_busy)
                            .disabled(any_busy)
                            .icon(icons::icon(icons::TRASH))
                            .label("Remove")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_uninstall_package(pkg_remove.clone(), window, cx);
                            }))
                            .into_any_element()
                    }
                    PackageStatus::UpdateAvailable => {
                        Button::new(ElementId::Name(format!("pkg-upd-{}", pkg.path).into()))
                            .primary()
                            .xsmall()
                            .loading(is_this_busy)
                            .disabled(any_busy)
                            .icon(icons::icon(icons::ARROW_UP))
                            .label("Update")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_install_package(pkg_install.clone(), window, cx);
                            }))
                            .into_any_element()
                    }
                    PackageStatus::Available => {
                        Button::new(ElementId::Name(format!("pkg-inst-{}", pkg.path).into()))
                            .outline()
                            .xsmall()
                            .loading(is_this_busy)
                            .disabled(any_busy)
                            .icon(icons::icon(icons::DOWNLOAD))
                            .label("Install")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_install_package(pkg_install.clone(), window, cx);
                            }))
                            .into_any_element()
                    }
                }),
        )
}
