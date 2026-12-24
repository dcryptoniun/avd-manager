use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::label::Label;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    ClipboardItem, Context, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::app::AvdManagerApp;
use crate::core::process::{LogLine, LogStream};
use crate::ui::icons;

pub const MAX_LOG_LINES: usize = 2000;

#[derive(Debug, Clone)]
pub struct ConsoleTab {
    pub id: String,
    pub title: String,
    pub lines: VecDeque<LogLine>,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub is_sdk_task: bool,
    pub cancel_flag: Option<Arc<AtomicBool>>,
}

impl ConsoleTab {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        is_sdk_task: bool,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            lines: VecDeque::new(),
            running: true,
            exit_code: None,
            is_sdk_task,
            cancel_flag,
        }
    }

    pub fn push_line(&mut self, line: LogLine) {
        if self.lines.len() >= MAX_LOG_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    pub fn cancel(&self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn joined_text(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            out.push('[');
            out.push_str(&line.format_time());
            out.push_str("] ");
            out.push_str(&line.text);
            out.push('\n');
        }
        out
    }
}

pub fn render_console_dock(
    app: &AvdManagerApp,
    _window: &mut Window,
    cx: &mut Context<AvdManagerApp>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let active_tab = app
        .active_console_tab
        .as_deref()
        .and_then(|id| app.console_tabs.iter().find(|t| t.id == id))
        .or_else(|| app.console_tabs.first());

    let height = if app.console_open {
        px(app.settings.console_height.clamp(120., 520.))
    } else {
        px(36.)
    };

    div()
        .w_full()
        .h(height)
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.background)
        .border_t_1()
        .border_color(theme.border)
        .child(
            // Tab bar header
            div()
                .h(px(36.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .bg(theme.sidebar)
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .id("console-tab-strip")
                        .flex()
                        .items_center()
                        .gap_1()
                        .overflow_x_scroll()
                        .flex_1()
                        .children(app.console_tabs.iter().map(|tab| {
                            let tab_id = tab.id.clone();
                            let close_id = tab.id.clone();
                            let is_active = active_tab.is_some_and(|a| a.id == tab.id);
                            let status_color = if tab.running {
                                theme.success
                            } else if tab.exit_code == Some(0) || tab.exit_code.is_none() {
                                theme.muted_foreground
                            } else {
                                theme.danger
                            };

                            div()
                                .id(ElementId::Name(format!("console-tab-{}", tab.id).into()))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_2p5()
                                .py_1()
                                .rounded(px(5.))
                                .cursor_pointer()
                                .bg(if is_active {
                                    theme.background
                                } else {
                                    theme.sidebar
                                })
                                .border_1()
                                .border_color(if is_active {
                                    theme.border
                                } else {
                                    theme.sidebar
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_console_tab = Some(tab_id.clone());
                                    this.console_open = true;
                                    cx.notify();
                                }))
                                .child(div().w(px(7.)).h(px(7.)).rounded_full().bg(status_color))
                                .child(
                                    icons::icon(icons::TERMINAL)
                                        .w(px(12.))
                                        .h(px(12.))
                                        .text_color(theme.muted_foreground),
                                )
                                .child(Label::new(tab.title.clone()).text_xs().text_color(
                                    if is_active {
                                        theme.foreground
                                    } else {
                                        theme.muted_foreground
                                    },
                                ))
                                .child(
                                    Button::new(ElementId::Name(
                                        format!("console-tab-close-{close_id}").into(),
                                    ))
                                    .ghost()
                                    .xsmall()
                                    .icon(icons::icon(icons::CLOSE))
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.close_console_tab(&close_id, cx);
                                        },
                                    )),
                                )
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when_some(active_tab, |this, tab| {
                            let cancel_id = tab.id.clone();
                            let clear_id = tab.id.clone();
                            let text_to_copy = tab.joined_text();
                            this.when(tab.running && tab.cancel_flag.is_some(), |row| {
                                row.child(
                                    Button::new("console-cancel")
                                        .danger()
                                        .xsmall()
                                        .icon(icons::icon(icons::BAN))
                                        .label("Cancel")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.cancel_console_task(&cancel_id, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("console-copy")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Copy logs")
                                    .icon(icons::icon(icons::COPY))
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            text_to_copy.clone(),
                                        ));
                                    }),
                            )
                            .child(
                                Button::new("console-clear")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Clear logs")
                                    .icon(icons::icon(icons::ERASER))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.clear_console_tab(&clear_id, cx);
                                    })),
                            )
                        })
                        .when(app.console_open, |this| {
                            this.child(
                                Button::new("console-shorter")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Decrease height")
                                    .label("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_console_height(-48., cx);
                                    })),
                            )
                            .child(
                                Button::new("console-taller")
                                    .ghost()
                                    .xsmall()
                                    .tooltip("Increase height")
                                    .label("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_console_height(48., cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("console-collapse")
                                .ghost()
                                .xsmall()
                                .tooltip(if app.console_open {
                                    "Collapse console"
                                } else {
                                    "Expand console"
                                })
                                .icon(icons::icon(if app.console_open {
                                    icons::CHEVRON_DOWN
                                } else {
                                    icons::CHEVRON_UP
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_console(cx);
                                })),
                        ),
                ),
        )
        .when(app.console_open, |this| {
            let body = if let Some(tab) = active_tab {
                if tab.lines.is_empty() {
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Waiting for output…")
                        .into_any_element()
                } else {
                    div()
                        .id("console-log-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .px_3()
                        .py_2()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .children(tab.lines.iter().map(|line| {
                            let color = match line.stream {
                                LogStream::Stdout => theme.foreground,
                                LogStream::Stderr => theme.warning,
                                LogStream::System => theme.info,
                            };
                            div()
                                .flex()
                                .gap_2()
                                .text_xs()
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(theme.muted_foreground)
                                        .child(line.format_time()),
                                )
                                .child(div().flex_1().text_color(color).child(line.text.clone()))
                        }))
                        .into_any_element()
                }
            } else {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("No active emulator or SDK output sessions.")
                    .into_any_element()
            };
            this.child(body)
        })
}
