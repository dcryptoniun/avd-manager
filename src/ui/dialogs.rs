use std::collections::BTreeMap;

use gpui_kit::base::{Disableable, StyledExt};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable;
use gpui_kit::component::WindowExt;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, AppContext as _, Entity, IntoElement, ParentElement, SharedString, Styled, Window, div, px,
};

use crate::app::AvdManagerApp;
use crate::core::avd::{AvdInfo, DeviceDefinition};
use crate::core::sdk::SystemImage;
use crate::ui::icons;

#[derive(Debug, Clone)]
pub struct OptionItem {
    pub value: String,
    pub label: String,
}

impl SearchableListItem for OptionItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.label.clone().into()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

pub fn open_create_avd_dialog(
    app: Entity<AvdManagerApp>,
    devices: Vec<DeviceDefinition>,
    images: Vec<SystemImage>,
    window: &mut Window,
    cx: &mut App,
) {
    let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. Pixel_8_API_35"));

    let mut device_items = vec![OptionItem {
        value: String::new(),
        label: "Default device".to_string(),
    }];
    for d in devices {
        let label = if d.oem.is_empty() {
            d.name.clone()
        } else {
            format!("{} ({})", d.name, d.oem)
        };
        device_items.push(OptionItem { value: d.id, label });
    }
    let device_select =
        cx.new(|cx| SelectState::new(SearchableVec::new(device_items), None, window, cx));

    let installed_images: Vec<OptionItem> = images
        .into_iter()
        .filter(|i| i.installed)
        .map(|i| OptionItem {
            value: i.path,
            label: format!("API {} — {} — {}", i.api_level, i.variant, i.abi),
        })
        .collect();
    let has_images = !installed_images.is_empty();
    let image_select =
        cx.new(|cx| SelectState::new(SearchableVec::new(installed_images), None, window, cx));

    let name_for_ok = name_input.clone();
    let dev_for_ok = device_select.clone();
    let img_for_ok = image_select.clone();
    let app_for_ok = app.clone();

    window.open_dialog(cx, move |dialog, _, cx| {
        let theme = cx.theme().clone();
        dialog
            .title("Create Virtual Device")
            .width(px(480.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field_block(
                        "AVD Name",
                        Input::new(&name_input).into_any_element(),
                        &theme,
                    ))
                    .child(field_block(
                        "Device Definition",
                        Select::new(&device_select)
                            .placeholder("Default device")
                            .into_any_element(),
                        &theme,
                    ))
                    .child(field_block(
                        "System Image",
                        Select::new(&image_select)
                            .placeholder("Select an installed system image")
                            .into_any_element(),
                        &theme,
                    ))
                    .when(!has_images, |col| {
                        col.child(
                            Alert::warning(
                                "no-sysimg-warning",
                                "No system images are installed yet. Open the System Images tab to download one first.",
                            )
                            .title("Missing System Image"),
                        )
                    }),
            )
            .footer(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("create-cancel")
                            .outline()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("create-submit")
                            .primary()
                            .disabled(!has_images)
                            .icon(icons::icon(icons::PLUS))
                            .label("Create AVD")
                            .on_click({
                                let name_input = name_for_ok.clone();
                                let device_select = dev_for_ok.clone();
                                let image_select = img_for_ok.clone();
                                let app = app_for_ok.clone();
                                move |_, window, cx| {
                                    let name = name_input.read(cx).value().to_string();
                                    let device = device_select
                                        .read(cx)
                                        .selected_value()
                                        .cloned()
                                        .unwrap_or_default();
                                    let image = image_select
                                        .read(cx)
                                        .selected_value()
                                        .cloned()
                                        .unwrap_or_default();
                                    app.update(cx, |this, cx| {
                                        this.submit_create_avd(name, image, device, window, cx);
                                    });
                                }
                            }),
                    ),
            )
    });
}

pub struct NamePromptSpec {
    pub title: &'static str,
    pub confirm_label: &'static str,
    pub initial_value: String,
    pub source_name: String,
    pub is_duplicate: bool,
}

pub fn open_name_prompt_dialog(
    app: Entity<AvdManagerApp>,
    spec: NamePromptSpec,
    window: &mut Window,
    cx: &mut App,
) {
    let NamePromptSpec {
        title,
        confirm_label,
        initial_value,
        source_name,
        is_duplicate,
    } = spec;
    let input = cx.new(|cx| {
        let mut state = InputState::new(window, cx).placeholder("e.g. Pixel_8_Copy");
        state.set_value(initial_value, window, cx);
        state
    });

    window.open_dialog(cx, move |dialog, _, cx| {
        let theme = cx.theme().clone();
        let input_for_submit = input.clone();
        let src = source_name.clone();
        let app = app.clone();
        dialog
            .title(title)
            .width(px(420.))
            .child(field_block(
                "AVD Name",
                Input::new(&input).into_any_element(),
                &theme,
            ))
            .footer(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("prompt-cancel")
                            .outline()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("prompt-ok")
                            .primary()
                            .label(confirm_label)
                            .on_click(move |_, window, cx| {
                                let new_name = input_for_submit.read(cx).value().to_string();
                                app.update(cx, |this, cx| {
                                    if is_duplicate {
                                        this.submit_duplicate_avd(
                                            src.clone(),
                                            new_name,
                                            window,
                                            cx,
                                        );
                                    } else {
                                        this.submit_rename_avd(src.clone(), new_name, window, cx);
                                    }
                                });
                            }),
                    ),
            )
    });
}

pub fn open_confirm_dialog(
    app: Entity<AvdManagerApp>,
    title: &'static str,
    message: String,
    confirm_label: &'static str,
    on_confirm: impl Fn(&mut AvdManagerApp, &mut Window, &mut gpui_kit::Context<AvdManagerApp>)
    + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let cb = std::rc::Rc::new(on_confirm);
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let cb = cb.clone();
        let app = app.clone();
        dialog
            .confirm()
            .title(title)
            .child(message.clone())
            .ok_text(confirm_label)
            .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
            .cancel_text("Cancel")
            .on_ok(move |_, window, cx| {
                let cb = cb.clone();
                app.update(cx, |this, cx| {
                    cb(this, window, cx);
                });
                true
            })
    });
}

const FRONT_CAMERAS: &[&str] = &["none", "emulated", "webcam0"];
const BACK_CAMERAS: &[&str] = &["none", "virtualscene", "emulated", "webcam0"];
const CONFIG_GPU_MODES: &[&str] = &["auto", "host", "guest", "swiftshader_indirect"];

pub fn open_avd_config_dialog(
    app: Entity<AvdManagerApp>,
    avd: AvdInfo,
    config: BTreeMap<String, String>,
    is_running: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let make_input = |key: &str, default: &str, window: &mut Window, cx: &mut App| {
        let val = config
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string());
        cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(val, window, cx);
            state
        })
    };

    let ram_input = make_input("hw.ramSize", "2048", window, cx);
    let cores_input = make_input("hw.cpu.ncore", "4", window, cx);
    let storage_input = make_input("disk.dataPartition.size", "6442450944", window, cx);
    let sdcard_input = make_input("sdcard.size", "512M", window, cx);

    let front_cam = cx.new(|_| {
        let initial = config
            .get("hw.camera.front")
            .map(|s| s.as_str())
            .unwrap_or("emulated");
        FRONT_CAMERAS
            .iter()
            .position(|c| *c == initial)
            .unwrap_or(1)
    });
    let back_cam = cx.new(|_| {
        let initial = config
            .get("hw.camera.back")
            .map(|s| s.as_str())
            .unwrap_or("virtualscene");
        BACK_CAMERAS.iter().position(|c| *c == initial).unwrap_or(1)
    });
    let gpu_mode = cx.new(|_| {
        let initial = config
            .get("hw.gpu.mode")
            .map(|s| s.as_str())
            .unwrap_or("auto");
        CONFIG_GPU_MODES
            .iter()
            .position(|c| *c == initial)
            .unwrap_or(0)
    });
    let keyboard = cx.new(|_| {
        config
            .get("hw.keyboard")
            .map(|s| s.eq_ignore_ascii_case("yes"))
            .unwrap_or(true)
    });
    let device_frame = cx.new(|_| {
        config
            .get("showDeviceFrame")
            .map(|s| s.eq_ignore_ascii_case("yes"))
            .unwrap_or(true)
    });

    let avd_name = avd.name.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let theme = cx.theme().clone();
        let collect_updates = {
            let ram_input = ram_input.clone();
            let cores_input = cores_input.clone();
            let storage_input = storage_input.clone();
            let sdcard_input = sdcard_input.clone();
            let front_cam = front_cam.clone();
            let back_cam = back_cam.clone();
            let gpu_mode = gpu_mode.clone();
            let keyboard = keyboard.clone();
            let device_frame = device_frame.clone();
            move |cx: &App| {
                let mut map = BTreeMap::new();
                map.insert("hw.ramSize".to_string(), ram_input.read(cx).value().trim().to_string());
                map.insert("hw.cpu.ncore".to_string(), cores_input.read(cx).value().trim().to_string());
                map.insert(
                    "disk.dataPartition.size".to_string(),
                    storage_input.read(cx).value().trim().to_string(),
                );
                map.insert(
                    "sdcard.size".to_string(),
                    sdcard_input.read(cx).value().trim().to_string(),
                );
                map.insert(
                    "hw.camera.front".to_string(),
                    FRONT_CAMERAS[*front_cam.read(cx)].to_string(),
                );
                map.insert(
                    "hw.camera.back".to_string(),
                    BACK_CAMERAS[*back_cam.read(cx)].to_string(),
                );
                let gpu = CONFIG_GPU_MODES[*gpu_mode.read(cx)];
                map.insert("hw.gpu.enabled".to_string(), "yes".to_string());
                map.insert("hw.gpu.mode".to_string(), gpu.to_string());
                map.insert(
                    "hw.keyboard".to_string(),
                    if *keyboard.read(cx) { "yes" } else { "no" }.to_string(),
                );
                map.insert(
                    "showDeviceFrame".to_string(),
                    if *device_frame.read(cx) { "yes" } else { "no" }.to_string(),
                );
                map
            }
        };

        let collect_cold = collect_updates.clone();
        let name_save = avd_name.clone();
        let name_cold = avd_name.clone();
        let app_save = app.clone();
        let app_cold = app.clone();

        let fc_idx = *front_cam.read(cx);
        let bc_idx = *back_cam.read(cx);
        let gm_idx = *gpu_mode.read(cx);
        let kb_val = *keyboard.read(cx);
        let df_val = *device_frame.read(cx);

        dialog
            .title(format!("Hardware Settings: {avd_name}"))
            .width(px(520.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        Alert::warning(
                            "hw-cfg-warning",
                            "Hardware changes take effect after stopping the emulator and performing a Cold Boot.",
                        )
                        .title("Restart Required"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(field_block(
                                "RAM Size (MB)",
                                Input::new(&ram_input).into_any_element(),
                                &theme,
                            )))
                            .child(div().flex_1().child(field_block(
                                "CPU Cores",
                                Input::new(&cores_input).into_any_element(),
                                &theme,
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(field_block(
                                "Internal Storage",
                                Input::new(&storage_input).into_any_element(),
                                &theme,
                            )))
                            .child(div().flex_1().child(field_block(
                                "SD Card Size",
                                Input::new(&sdcard_input).into_any_element(),
                                &theme,
                            ))),
                    )
                    .child(field_block(
                        "Front Camera",
                        TabBar::new("cfg-front-cam")
                            .segmented()
                            .small()
                            .selected_index(fc_idx)
                            .child(Tab::new().label("None"))
                            .child(Tab::new().label("Emulated"))
                            .child(Tab::new().label("Webcam0"))
                            .on_click({
                                let front_cam = front_cam.clone();
                                move |idx: &usize, _, cx| {
                                    front_cam.update(cx, |v, cx| {
                                        *v = *idx;
                                        cx.notify();
                                    });
                                }
                            })
                            .into_any_element(),
                        &theme,
                    ))
                    .child(field_block(
                        "Back Camera",
                        TabBar::new("cfg-back-cam")
                            .segmented()
                            .small()
                            .selected_index(bc_idx)
                            .child(Tab::new().label("None"))
                            .child(Tab::new().label("Virtual Scene"))
                            .child(Tab::new().label("Emulated"))
                            .child(Tab::new().label("Webcam0"))
                            .on_click({
                                let back_cam = back_cam.clone();
                                move |idx: &usize, _, cx| {
                                    back_cam.update(cx, |v, cx| {
                                        *v = *idx;
                                        cx.notify();
                                    });
                                }
                            })
                            .into_any_element(),
                        &theme,
                    ))
                    .child(field_block(
                        "GPU Mode",
                        TabBar::new("cfg-gpu-mode")
                            .segmented()
                            .small()
                            .selected_index(gm_idx)
                            .child(Tab::new().label("Auto"))
                            .child(Tab::new().label("Host"))
                            .child(Tab::new().label("Guest"))
                            .child(Tab::new().label("SwiftShader"))
                            .on_click({
                                let gpu_mode = gpu_mode.clone();
                                move |idx: &usize, _, cx| {
                                    gpu_mode.update(cx, |v, cx| {
                                        *v = *idx;
                                        cx.notify();
                                    });
                                }
                            })
                            .into_any_element(),
                        &theme,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .pt_1()
                            .child(
                                Checkbox::new("cfg-keyboard")
                                    .label("Enable hardware keyboard")
                                    .checked(kb_val)
                                    .on_change({
                                        let keyboard = keyboard.clone();
                                        move |val: &bool, _, cx| {
                                            keyboard.update(cx, |v, cx| {
                                                *v = *val;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Checkbox::new("cfg-frame")
                                    .label("Show device frame")
                                    .checked(df_val)
                                    .on_change({
                                        let device_frame = device_frame.clone();
                                        move |val: &bool, _, cx| {
                                            device_frame.update(cx, |v, cx| {
                                                *v = *val;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    ),
            )
            .footer(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cfg-cancel")
                            .outline()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .when(!is_running, |row| {
                        row.child(
                            Button::new("cfg-save-cold")
                                .outline()
                                .icon(icons::icon(icons::SNOWFLAKE))
                                .label("Save & Cold Boot")
                                .on_click(move |_, window, cx| {
                                    let updates = collect_cold(cx);
                                    app_cold.update(cx, |this, cx| {
                                        this.submit_save_avd_config(
                                            name_cold.clone(),
                                            updates,
                                            true,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                    })
                    .child(
                        Button::new("cfg-save")
                            .primary()
                            .icon(icons::icon(icons::CHECK))
                            .label("Save")
                            .on_click(move |_, window, cx| {
                                let updates = collect_updates(cx);
                                app_save.update(cx, |this, cx| {
                                    this.submit_save_avd_config(
                                        name_save.clone(),
                                        updates,
                                        false,
                                        window,
                                        cx,
                                    );
                                });
                            }),
                    ),
            )
    });
}

fn field_block(
    label: &'static str,
    control: gpui_kit::AnyElement,
    theme: &gpui_kit::component::theme::Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            Label::new(label)
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground),
        )
        .child(control)
}
