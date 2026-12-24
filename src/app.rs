use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::WindowExt;
use gpui_kit::component::input::InputState;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Render, Styled, Task, Window, actions, div,
};

use crate::core::avd::{self, AvdInfo, DeviceDefinition, get_avd_path, validate_avd_name};
use crate::core::emulator::{self, EmulatorInstance};
use crate::core::env::{self, EnvironmentStatus};
use crate::core::process::{LogLine, LogStream, ProcessEvent};
use crate::core::sdk::{self, SdkPackage};
use crate::settings::{AppSettings, ThemeMode};
use crate::ui::console_dock::{ConsoleTab, render_console_dock};
use crate::ui::devices_view::render_devices_view;
use crate::ui::dialogs;
use crate::ui::sdk_view::{SdkCategory, SdkStatusFilter, render_sdk_view};
use crate::ui::settings_view::render_settings_view;
use crate::ui::setup_wizard::render_setup_wizard;
use crate::ui::sidebar::render_sidebar;
use crate::ui::theme::apply_theme;
use crate::updater::{self, ReleaseInfo, UpdateCheckResult};

actions!(
    avd_manager,
    [Refresh, NewAvd, ToggleConsole, OpenSettings, FocusSearch]
);

pub fn register_actions(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("secondary-r", Refresh, None),
        KeyBinding::new("secondary-n", NewAvd, None),
        KeyBinding::new("secondary-j", ToggleConsole, None),
        KeyBinding::new("secondary-,", OpenSettings, None),
        KeyBinding::new("secondary-k", FocusSearch, None),
    ]);
}

struct SdkTaskSpec {
    tab_id: String,
    tab_title: String,
    package_op: Option<String>,
    success_msg: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavPage {
    #[default]
    Devices,
    Platforms,
    SystemImages,
    Tools,
    Settings,
}

pub struct AvdManagerApp {
    pub settings: AppSettings,
    pub current_page: NavPage,

    // Environment
    pub env: Option<EnvironmentStatus>,
    pub env_loading: bool,
    pub sdk_path_input: Entity<InputState>,

    // AVDs & Emulators
    pub avds: Vec<AvdInfo>,
    pub avds_loading: bool,
    pub running_emulators: Vec<EmulatorInstance>,
    pub starting_avds: HashSet<String>,
    pub avd_search_input: Entity<InputState>,

    // SDK Packages
    pub packages: Vec<SdkPackage>,
    pub packages_loading: bool,
    pub platforms_search_input: Entity<InputState>,
    pub images_search_input: Entity<InputState>,
    pub tools_search_input: Entity<InputState>,
    pub platforms_filter: SdkStatusFilter,
    pub images_filter: SdkStatusFilter,
    pub tools_filter: SdkStatusFilter,
    pub sdk_task_running: bool,
    pub active_package_op: Option<String>,

    // Console dock
    pub console_tabs: Vec<ConsoleTab>,
    pub active_console_tab: Option<String>,
    pub console_open: bool,

    // Updates
    pub checking_updates: bool,
    pub available_update: Option<ReleaseInfo>,

    // Retained background polling handle
    _poll_task: Task<()>,
}

impl AvdManagerApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = AppSettings::load();
        apply_theme(settings.theme, Some(window), cx);

        let sdk_path_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder("e.g. /Users/you/Library/Android/sdk or C:\\Android\\Sdk");
            if let Some(ref p) = settings.custom_sdk_path {
                state.set_value(p.clone(), window, cx);
            }
            state
        });
        let avd_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter AVDs…"));
        let platforms_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter platforms…"));
        let images_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter system images…"));
        let tools_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter tools…"));

        // Observe system appearance changes when theme is set to System.
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.settings.theme == ThemeMode::System {
                apply_theme(ThemeMode::System, Some(window), cx);
                cx.notify();
            }
        })
        .detach();

        // Poll running emulators every 5 seconds.
        let poll_task = cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let ok = weak
                    .update(cx, |this, cx| {
                        this.refresh_running_emulators(cx);
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        });

        let mut app = Self {
            settings,
            current_page: NavPage::Devices,
            env: None,
            env_loading: false,
            sdk_path_input,
            avds: Vec::new(),
            avds_loading: false,
            running_emulators: Vec::new(),
            starting_avds: HashSet::new(),
            avd_search_input,
            packages: Vec::new(),
            packages_loading: false,
            platforms_search_input,
            images_search_input,
            tools_search_input,
            platforms_filter: SdkStatusFilter::All,
            images_filter: SdkStatusFilter::All,
            tools_filter: SdkStatusFilter::All,
            sdk_task_running: false,
            active_package_op: None,
            console_tabs: Vec::new(),
            active_console_tab: None,
            console_open: false,
            checking_updates: false,
            available_update: None,
            _poll_task: poll_task,
        };

        app.detect_environment(cx);
        if app.settings.check_updates_on_startup {
            app.check_updates(false, window, cx);
        }

        app
    }

    pub fn save_settings(&self) {
        let _ = self.settings.save();
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = mode;
        self.save_settings();
        apply_theme(mode, Some(window), cx);
        cx.notify();
    }

    pub fn navigate(&mut self, page: NavPage, _window: &mut Window, cx: &mut Context<Self>) {
        self.current_page = page;
        cx.notify();
    }

    pub fn toggle_console(&mut self, cx: &mut Context<Self>) {
        self.console_open = !self.console_open;
        cx.notify();
    }

    pub fn adjust_console_height(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.settings.console_height = (self.settings.console_height + delta).clamp(120., 520.);
        self.save_settings();
        cx.notify();
    }

    pub fn close_console_tab(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.console_tabs.iter().find(|t| t.id == id)
            && tab.is_sdk_task
            && tab.running
        {
            tab.cancel();
        }
        self.console_tabs.retain(|t| t.id != id);
        if self.active_console_tab.as_deref() == Some(id) {
            self.active_console_tab = self.console_tabs.first().map(|t| t.id.clone());
        }
        if self.console_tabs.is_empty() {
            self.console_open = false;
        }
        cx.notify();
    }

    pub fn clear_console_tab(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.console_tabs.iter_mut().find(|t| t.id == id) {
            tab.lines.clear();
            cx.notify();
        }
    }

    pub fn cancel_console_task(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.console_tabs.iter().find(|t| t.id == id) {
            tab.cancel();
            cx.notify();
        }
    }

    fn ensure_console_tab(
        &mut self,
        id: String,
        title: String,
        is_sdk_task: bool,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) {
        if let Some(existing) = self.console_tabs.iter_mut().find(|t| t.id == id) {
            existing.lines.clear();
            existing.running = true;
            existing.exit_code = None;
            existing.cancel_flag = cancel_flag;
        } else {
            self.console_tabs
                .push(ConsoleTab::new(id.clone(), title, is_sdk_task, cancel_flag));
        }
        self.active_console_tab = Some(id);
        self.console_open = true;
    }

    pub fn find_running_emulator(&self, avd_name: &str) -> Option<&EmulatorInstance> {
        self.running_emulators.iter().find(|e| e.name == avd_name)
    }

    fn sdk_and_java(&self) -> Option<(String, Option<String>)> {
        let env = self.env.as_ref()?;
        let sdk = env.sdk_path.clone()?;
        Some((sdk, env.java_home.clone()))
    }

    // =========================================================================
    // Environment detection
    // =========================================================================

    pub fn detect_environment(&mut self, cx: &mut Context<Self>) {
        self.env_loading = true;
        let custom = self.settings.custom_sdk_path.clone();
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { env::detect_environment(custom.as_deref()) });

        cx.spawn(async move |weak, cx| {
            let status = task.await;
            let _ = weak.update(cx, |this, cx| {
                let valid = status.is_sdk_valid;
                this.env = Some(status);
                this.env_loading = false;
                if valid {
                    this.refresh_avds(cx);
                    this.refresh_running_emulators(cx);
                    this.refresh_packages(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn browse_sdk_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Select Android SDK Directory")
            .pick_folder();
        if let Some(dir) = picked {
            let s = dir.to_string_lossy().to_string();
            self.sdk_path_input.update(cx, |state, cx| {
                state.set_value(s, window, cx);
            });
            cx.notify();
        }
    }

    pub fn apply_sdk_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.sdk_path_input.read(cx).value().trim().to_string();
        if raw.is_empty() || !std::path::Path::new(&raw).is_dir() {
            window.push_notification(Notification::error("SDK path does not exist."), cx);
            return;
        }
        self.settings.custom_sdk_path = Some(raw);
        self.save_settings();
        window.push_notification(Notification::success("SDK path saved."), cx);
        self.detect_environment(cx);
    }

    // =========================================================================
    // AVDs & Emulators
    // =========================================================================

    pub fn refresh_avds(&mut self, cx: &mut Context<Self>) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        self.avds_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { avd::list_avds(&sdk, java.as_deref()) });

        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.avds_loading = false;
                if let Ok(list) = result {
                    this.avds = list;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn refresh_running_emulators(&mut self, cx: &mut Context<Self>) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        let has_adb = self.env.as_ref().is_some_and(|e| e.adb_path.is_some());
        if !has_adb {
            return;
        }

        let task = cx
            .background_executor()
            .spawn(async move { emulator::list_running_emulators(&sdk, java.as_deref()) });

        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                if let Ok(list) = result {
                    for emu in &list {
                        this.starting_avds.remove(&emu.name);
                    }
                    this.running_emulators = list;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn launch_avd(
        &mut self,
        avd_name: &str,
        force_cold_boot: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        if self.find_running_emulator(avd_name).is_some() || self.starting_avds.contains(avd_name) {
            return;
        }

        let mut opts = self.settings.launch_options.clone();
        if force_cold_boot {
            opts.cold_boot = true;
        }

        let tab_id = format!("emu:{avd_name}");
        let tab_title = avd_name.to_string();
        self.ensure_console_tab(tab_id.clone(), tab_title, false, None);
        self.starting_avds.insert(avd_name.to_string());

        let (tx, rx) = async_channel::bounded::<ProcessEvent>(512);
        match emulator::launch_emulator(&sdk, java.as_deref(), avd_name, &opts, tx) {
            Ok(pid) => {
                if let Some(tab) = self.console_tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.push_line(LogLine::new(
                        LogStream::System,
                        format!(
                            "Launched '{avd_name}' (PID {pid}){}",
                            if opts.cold_boot { " [Cold Boot]" } else { "" }
                        ),
                    ));
                }
                window.push_notification(
                    Notification::success(if opts.cold_boot {
                        format!("Launching '{avd_name}' (Cold Boot)…")
                    } else {
                        format!("Launching '{avd_name}'…")
                    }),
                    cx,
                );
            }
            Err(err) => {
                self.starting_avds.remove(avd_name);
                if let Some(tab) = self.console_tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.running = false;
                    tab.exit_code = Some(-1);
                    tab.push_line(LogLine::new(LogStream::Stderr, err.to_string()));
                }
                window.push_notification(Notification::error(err.to_string()), cx);
                cx.notify();
                return;
            }
        }

        let name_owned = avd_name.to_string();
        cx.spawn(async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                let alive = weak
                    .update(cx, |this, cx| {
                        match event {
                            ProcessEvent::Line(line) => {
                                if let Some(tab) =
                                    this.console_tabs.iter_mut().find(|t| t.id == tab_id)
                                {
                                    tab.push_line(line);
                                }
                            }
                            ProcessEvent::Exited { code, .. } => {
                                this.starting_avds.remove(&name_owned);
                                if let Some(tab) =
                                    this.console_tabs.iter_mut().find(|t| t.id == tab_id)
                                {
                                    tab.running = false;
                                    tab.exit_code = code;
                                    tab.push_line(LogLine::new(
                                        LogStream::System,
                                        format!("Emulator exited (code {code:?})"),
                                    ));
                                }
                                this.refresh_running_emulators(cx);
                            }
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        cx.notify();
    }

    pub fn stop_emulator_by_name(
        &mut self,
        avd_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        let Some(serial) = self
            .find_running_emulator(avd_name)
            .map(|e| e.serial.clone())
        else {
            return;
        };
        let name = avd_name.to_string();
        let task = cx
            .background_executor()
            .spawn(async move { emulator::stop_emulator(&sdk, java.as_deref(), &serial) });

        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                let _ = window_handle.update(cx, |_, window, cx| match &res {
                    Ok(_) => window.push_notification(
                        Notification::success(format!("Stopping '{name}'…")),
                        cx,
                    ),
                    Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                });
                this.refresh_running_emulators(cx);
            });
        })
        .detach();
    }

    pub fn open_create_avd_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        let entity = cx.entity().clone();
        let existing_packages = self.packages.clone();
        let window_handle = window.window_handle();

        let task = cx.background_executor().spawn(async move {
            let devices: Vec<DeviceDefinition> =
                avd::list_device_definitions(&sdk, java.as_deref()).unwrap_or_default();
            let pkgs = if existing_packages.is_empty() {
                sdk::list_sdk_packages(&sdk, java.as_deref()).unwrap_or_default()
            } else {
                existing_packages
            };
            let images = sdk::extract_system_images(&pkgs);
            (devices, images)
        });

        cx.spawn(async move |_, cx| {
            let (devices, images) = task.await;
            let _ = window_handle.update(cx, |_, window, cx| {
                dialogs::open_create_avd_dialog(entity, devices, images, window, cx);
            });
        })
        .detach();
    }

    pub fn submit_create_avd(
        &mut self,
        name: String,
        image: String,
        device: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing: Vec<String> = self.avds.iter().map(|a| a.name.clone()).collect();
        let valid_name = match validate_avd_name(&name, &existing) {
            Ok(n) => n,
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
                return;
            }
        };
        if image.trim().is_empty() {
            window.push_notification(Notification::error("Please select a system image."), cx);
            return;
        }
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        window.close_dialog(cx);

        let name_for_task = valid_name.clone();
        let task = cx.background_executor().spawn(async move {
            avd::create_avd(&sdk, java.as_deref(), &name_for_task, &image, &device)
        });
        let window_handle = window.window_handle();

        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                let _ = window_handle.update(cx, |_, window, cx| match &res {
                    Ok(msg) => window.push_notification(Notification::success(msg.clone()), cx),
                    Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                });
                this.refresh_avds(cx);
            });
        })
        .detach();
    }

    pub fn open_rename_avd_dialog(
        &mut self,
        avd: AvdInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().clone();
        let initial = avd.name.clone();
        dialogs::open_name_prompt_dialog(
            entity,
            dialogs::NamePromptSpec {
                title: "Rename Virtual Device",
                confirm_label: "Rename",
                initial_value: initial,
                source_name: avd.name,
                is_duplicate: false,
            },
            window,
            cx,
        );
    }

    pub fn submit_rename_avd(
        &mut self,
        old_name: String,
        new_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing: Vec<String> = self
            .avds
            .iter()
            .filter(|a| a.name != old_name)
            .map(|a| a.name.clone())
            .collect();
        let valid = match validate_avd_name(&new_name, &existing) {
            Ok(n) => n,
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
                return;
            }
        };
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        let is_running = self.find_running_emulator(&old_name).is_some();
        window.close_dialog(cx);

        let task = cx.background_executor().spawn(async move {
            avd::rename_avd(&sdk, java.as_deref(), &old_name, &valid, is_running)
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                let _ = window_handle.update(cx, |_, window, cx| match &res {
                    Ok(msg) => window.push_notification(Notification::success(msg.clone()), cx),
                    Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                });
                this.refresh_avds(cx);
            });
        })
        .detach();
    }

    pub fn open_duplicate_avd_dialog(
        &mut self,
        avd: AvdInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().clone();
        let suggested = format!("{}_Copy", avd.name);
        dialogs::open_name_prompt_dialog(
            entity,
            dialogs::NamePromptSpec {
                title: "Duplicate Virtual Device",
                confirm_label: "Duplicate",
                initial_value: suggested,
                source_name: avd.name,
                is_duplicate: true,
            },
            window,
            cx,
        );
    }

    pub fn submit_duplicate_avd(
        &mut self,
        source_name: String,
        new_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing: Vec<String> = self.avds.iter().map(|a| a.name.clone()).collect();
        let valid = match validate_avd_name(&new_name, &existing) {
            Ok(n) => n,
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
                return;
            }
        };
        let is_running = self.find_running_emulator(&source_name).is_some();
        window.close_dialog(cx);

        let task = cx
            .background_executor()
            .spawn(async move { avd::duplicate_avd(&source_name, &valid, is_running) });
        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                let _ = window_handle.update(cx, |_, window, cx| match &res {
                    Ok(msg) => window.push_notification(Notification::success(msg.clone()), cx),
                    Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                });
                this.refresh_avds(cx);
            });
        })
        .detach();
    }

    pub fn open_avd_folder(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let path = get_avd_path(name);
        if !path.exists() {
            window.push_notification(
                Notification::error(format!("Folder not found: {}", path.display())),
                cx,
            );
            return;
        }
        if let Err(err) = open::that(&path) {
            window.push_notification(Notification::error(err.to_string()), cx);
        }
    }

    pub fn confirm_wipe_avd(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let entity = cx.entity().clone();
        let msg = format!(
            "This removes all userdata, cache, and snapshots for '{name}'. The device definition will be kept."
        );
        dialogs::open_confirm_dialog(
            entity,
            "Wipe AVD Data?",
            msg,
            "Wipe Data",
            move |this, window, cx| {
                this.execute_wipe_avd(name.clone(), window, cx);
            },
            window,
            cx,
        );
    }

    fn execute_wipe_avd(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let is_running = self.find_running_emulator(&name).is_some();
        let task = cx
            .background_executor()
            .spawn(async move { avd::wipe_avd_data(&name, is_running) });
        let window_handle = window.window_handle();
        cx.spawn(async move |_, cx| {
            let res = task.await;
            let _ = window_handle.update(cx, |_, window, cx| match res {
                Ok(msg) => window.push_notification(Notification::success(msg), cx),
                Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
            });
        })
        .detach();
    }

    pub fn confirm_delete_avd(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().clone();
        let msg = format!("Permanently delete AVD '{name}' and all of its stored data?");
        dialogs::open_confirm_dialog(
            entity,
            "Delete Virtual Device?",
            msg,
            "Delete",
            move |this, window, cx| {
                this.execute_delete_avd(name.clone(), window, cx);
            },
            window,
            cx,
        );
    }

    fn execute_delete_avd(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        let is_running = self.find_running_emulator(&name).is_some();
        let task = cx
            .background_executor()
            .spawn(async move { avd::delete_avd(&sdk, java.as_deref(), &name, is_running) });
        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                let _ = window_handle.update(cx, |_, window, cx| match &res {
                    Ok(msg) => window.push_notification(Notification::success(msg.clone()), cx),
                    Err(e) => window.push_notification(Notification::error(e.to_string()), cx),
                });
                this.refresh_avds(cx);
            });
        })
        .detach();
    }

    pub fn open_avd_config_dialog(
        &mut self,
        avd: AvdInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_running = self.find_running_emulator(&avd.name).is_some();
        match avd::read_avd_config(&avd.name) {
            Ok(config) => {
                let entity = cx.entity().clone();
                dialogs::open_avd_config_dialog(entity, avd, config, is_running, window, cx);
            }
            Err(err) => {
                window.push_notification(Notification::error(err.to_string()), cx);
            }
        }
    }

    pub fn submit_save_avd_config(
        &mut self,
        name: String,
        updates: BTreeMap<String, String>,
        cold_boot_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match avd::update_avd_config(&name, &updates) {
            Ok(msg) => {
                window.close_dialog(cx);
                window.push_notification(Notification::success(msg), cx);
                if cold_boot_after {
                    self.launch_avd(&name, true, window, cx);
                }
            }
            Err(err) => {
                window.push_notification(Notification::error(err.to_string()), cx);
            }
        }
    }

    // =========================================================================
    // SDK Packages
    // =========================================================================

    pub fn refresh_packages(&mut self, cx: &mut Context<Self>) {
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };
        self.packages_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { sdk::list_sdk_packages(&sdk, java.as_deref()) });

        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.packages_loading = false;
                if let Ok(list) = result {
                    this.packages = list;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn run_sdk_streaming_task(
        &mut self,
        spec: SdkTaskSpec,
        spawn_fn: impl FnOnce(
            &str,
            Option<&str>,
            async_channel::Sender<ProcessEvent>,
            Arc<AtomicBool>,
        ) -> crate::core::AppResult<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SdkTaskSpec {
            tab_id,
            tab_title,
            package_op,
            success_msg,
        } = spec;
        if self.sdk_task_running {
            window.push_notification(
                Notification::warning("Another SDK task is already running."),
                cx,
            );
            return;
        }
        let Some((sdk, java)) = self.sdk_and_java() else {
            return;
        };

        let cancel = Arc::new(AtomicBool::new(false));
        self.sdk_task_running = true;
        self.active_package_op = package_op;
        self.ensure_console_tab(
            tab_id.clone(),
            tab_title.clone(),
            true,
            Some(cancel.clone()),
        );

        let (tx, rx) = async_channel::bounded::<ProcessEvent>(512);
        if let Err(err) = spawn_fn(&sdk, java.as_deref(), tx, cancel) {
            self.sdk_task_running = false;
            self.active_package_op = None;
            if let Some(tab) = self.console_tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.running = false;
                tab.exit_code = Some(-1);
                tab.push_line(LogLine::new(LogStream::Stderr, err.to_string()));
            }
            window.push_notification(Notification::error(err.to_string()), cx);
            cx.notify();
            return;
        }

        let window_handle = window.window_handle();
        cx.spawn(async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                let alive = weak
                    .update(cx, |this, cx| {
                        match event {
                            ProcessEvent::Line(line) => {
                                if let Some(tab) =
                                    this.console_tabs.iter_mut().find(|t| t.id == tab_id)
                                {
                                    tab.push_line(line);
                                }
                            }
                            ProcessEvent::Exited { code, cancelled } => {
                                this.sdk_task_running = false;
                                this.active_package_op = None;
                                if let Some(tab) =
                                    this.console_tabs.iter_mut().find(|t| t.id == tab_id)
                                {
                                    tab.running = false;
                                    tab.exit_code = code;
                                    let summary = if cancelled {
                                        "Task cancelled.".to_string()
                                    } else {
                                        format!("Finished (exit code {code:?}).")
                                    };
                                    tab.push_line(LogLine::new(LogStream::System, summary));
                                }
                                let _ = window_handle.update(cx, |_, window, cx| {
                                    if cancelled {
                                        window.push_notification(
                                            Notification::warning(format!("{tab_title} cancelled")),
                                            cx,
                                        );
                                    } else if code == Some(0) {
                                        window.push_notification(
                                            Notification::success(success_msg.clone()),
                                            cx,
                                        );
                                    } else {
                                        window.push_notification(
                                            Notification::error(format!(
                                                "{tab_title} failed (exit {code:?})"
                                            )),
                                            cx,
                                        );
                                    }
                                });
                                this.refresh_packages(cx);
                            }
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();

        cx.notify();
    }

    pub fn run_install_package(
        &mut self,
        package: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pkg_clone = package.clone();
        self.run_sdk_streaming_task(
            SdkTaskSpec {
                tab_id: format!("sdk:install:{package}"),
                tab_title: format!("Install {package}"),
                package_op: Some(package.clone()),
                success_msg: format!("Installed '{package}'"),
            },
            move |sdk, java, tx, cancel| {
                sdk::spawn_install_package(sdk, java, &pkg_clone, tx, cancel)
            },
            window,
            cx,
        );
    }

    pub fn run_uninstall_package(
        &mut self,
        package: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pkg_clone = package.clone();
        self.run_sdk_streaming_task(
            SdkTaskSpec {
                tab_id: format!("sdk:uninstall:{package}"),
                tab_title: format!("Remove {package}"),
                package_op: Some(package.clone()),
                success_msg: format!("Removed '{package}'"),
            },
            move |sdk, java, tx, cancel| {
                sdk::spawn_uninstall_package(sdk, java, &pkg_clone, tx, cancel)
            },
            window,
            cx,
        );
    }

    pub fn run_update_all_packages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_sdk_streaming_task(
            SdkTaskSpec {
                tab_id: "sdk:update-all".to_string(),
                tab_title: "SDK Update All".to_string(),
                package_op: None,
                success_msg: "All SDK packages updated".to_string(),
            },
            sdk::spawn_update_all,
            window,
            cx,
        );
    }

    pub fn run_accept_licenses(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_sdk_streaming_task(
            SdkTaskSpec {
                tab_id: "sdk:licenses".to_string(),
                tab_title: "Accept Licenses".to_string(),
                package_op: None,
                success_msg: "SDK licenses accepted".to_string(),
            },
            sdk::spawn_accept_licenses,
            window,
            cx,
        );
    }

    // =========================================================================
    // Updates
    // =========================================================================

    pub fn check_updates(
        &mut self,
        notify_when_current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { updater::check_for_updates() });
        let window_handle = window.window_handle();

        cx.spawn(async move |weak, cx| {
            let res = task.await;
            let _ = weak.update(cx, |this, cx| {
                this.checking_updates = false;
                match res {
                    Ok(UpdateCheckResult::UpdateAvailable(info)) => {
                        let tag = info.tag_name.clone();
                        this.available_update = Some(info);
                        let _ = window_handle.update(cx, |_, window, cx| {
                            window.push_notification(
                                Notification::info(format!(
                                    "Update {tag} is available in Settings."
                                )),
                                cx,
                            );
                        });
                    }
                    Ok(UpdateCheckResult::UpToDate) => {
                        this.available_update = None;
                        if notify_when_current {
                            let _ = window_handle.update(cx, |_, window, cx| {
                                window.push_notification(
                                    Notification::success("You are on the latest version."),
                                    cx,
                                );
                            });
                        }
                    }
                    Err(e) => {
                        if notify_when_current {
                            let _ = window_handle.update(cx, |_, window, cx| {
                                window.push_notification(
                                    Notification::error(format!("Update check failed: {e}")),
                                    cx,
                                );
                            });
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn focus_active_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.current_page {
            NavPage::Devices => Some(self.avd_search_input.clone()),
            NavPage::Platforms => Some(self.platforms_search_input.clone()),
            NavPage::SystemImages => Some(self.images_search_input.clone()),
            NavPage::Tools => Some(self.tools_search_input.clone()),
            NavPage::Settings => None,
        };
        if let Some(input) = target {
            input.update(cx, |state, cx| {
                state.focus(window, cx);
            });
        }
    }
}

impl Render for AvdManagerApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let sdk_ready = self.env.as_ref().is_some_and(|e| e.is_sdk_valid);

        let body = if !sdk_ready {
            render_setup_wizard(self, window, cx).into_any_element()
        } else {
            let main_page = match self.current_page {
                NavPage::Devices => render_devices_view(self, window, cx).into_any_element(),
                NavPage::Platforms => {
                    render_sdk_view(self, SdkCategory::Platforms, window, cx).into_any_element()
                }
                NavPage::SystemImages => {
                    render_sdk_view(self, SdkCategory::SystemImages, window, cx).into_any_element()
                }
                NavPage::Tools => {
                    render_sdk_view(self, SdkCategory::Tools, window, cx).into_any_element()
                }
                NavPage::Settings => render_settings_view(self, window, cx).into_any_element(),
            };

            let show_console = self.console_open || !self.console_tabs.is_empty();

            div()
                .size_full()
                .flex()
                .bg(theme.background)
                .text_color(theme.foreground)
                .child(render_sidebar(self, window, cx))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().flex_1().min_h_0().overflow_hidden().child(main_page))
                        .when(show_console, |col| {
                            col.child(render_console_dock(self, window, cx))
                        }),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .on_action(cx.listener(|this, _: &Refresh, _, cx| {
                this.refresh_avds(cx);
                this.refresh_running_emulators(cx);
                this.refresh_packages(cx);
            }))
            .on_action(cx.listener(|this, _: &NewAvd, window, cx| {
                if this.env.as_ref().is_some_and(|e| e.is_sdk_valid) {
                    this.open_create_avd_dialog(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleConsole, _, cx| {
                this.toggle_console(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.navigate(NavPage::Settings, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.focus_active_search(window, cx);
            }))
            .child(body)
    }
}
