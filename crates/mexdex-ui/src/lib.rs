// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Shared cross-platform `egui` UI for MexDex (Linux, Windows, and Android).

use chrono::Local;
use egui::{Color32, RichText, Rounding, Stroke};
use mexdex_core::config::{ActionKind, GestureAction, MacroStep, MexDexConfig, Profile};
use mexdex_core::keys::KeyCode;
use mexdex_core::protocol::Gesture;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct PortOption {
    pub id: String,
    pub label: String,
    pub likely: bool,
}

#[derive(Debug, Clone)]
pub enum UiEvent {
    ConnectionChanged { connected: bool, status: String },
    GestureFired { gesture: Gesture, source: String },
    ActionResult { gesture: Gesture, result: Result<String, String> },
    PortsUpdated(Vec<PortOption>),
    Log(String),
}

/// Platform host callbacks invoked from the UI.
pub trait PlatformHost {
    fn is_android(&self) -> bool {
        false
    }
    fn refresh_ports(&mut self);
    fn connect(&mut self, port_id: &str, baud: u32);
    fn disconnect(&mut self);
    fn dispatch_gesture(&mut self, gesture: Gesture, action: GestureAction);
    fn poll_events(&mut self) -> Vec<UiEvent>;
    fn open_accessibility_settings(&mut self) {}
    fn request_usb_permission(&mut self) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Gestures,
    LogsAndTest,
    FirmwareHelp,
}

pub struct MexDexApp<H: PlatformHost> {
    pub config: MexDexConfig,
    pub config_path: PathBuf,
    pub host: H,
    ports: Vec<PortOption>,
    connected: bool,
    status_text: String,
    logs: VecDeque<String>,
    active_tab: ActiveTab,
    new_profile_name: String,
    flash_until: HashMap<Gesture, Instant>,
    dirty: bool,
    status_banner: Option<(String, bool)>,
    new_macro_step_kind: usize,
}

impl<H: PlatformHost> MexDexApp<H> {
    pub fn new(config_path: PathBuf, mut host: H) -> Self {
        let config = MexDexConfig::load_or_default(&config_path);
        host.refresh_ports();
        if config.auto_connect && !config.serial_port.is_empty() && !host.is_android() {
            host.connect(&config.serial_port, config.baud_rate);
        }
        let mut logs = VecDeque::with_capacity(120);
        logs.push_back(format!(
            "[{}] MexDex initialized ({})",
            Local::now().format("%H:%M:%S"),
            config.current_profile().name
        ));

        Self {
            config,
            config_path,
            host,
            ports: Vec::new(),
            connected: false,
            status_text: "Waiting for device…".to_string(),
            logs,
            active_tab: ActiveTab::Gestures,
            new_profile_name: String::new(),
            flash_until: HashMap::new(),
            dirty: false,
            status_banner: None,
            new_macro_step_kind: 0,
        }
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        let line = format!("[{}] {}", Local::now().format("%H:%M:%S"), msg.into());
        if self.logs.len() >= 150 {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }

    fn save_config(&mut self) {
        match self.config.save(&self.config_path) {
            Ok(()) => {
                self.dirty = false;
                self.status_banner = Some(("Saved configuration".to_string(), false));
                self.push_log("Saved config to disk");
            }
            Err(e) => {
                self.status_banner = Some((format!("Save failed: {e}"), true));
                self.push_log(format!("Save error: {e}"));
            }
        }
    }

    fn process_host_events(&mut self, ctx: &egui::Context) {
        let events = self.host.poll_events();
        let has_events = !events.is_empty();
        for ev in events {
            match ev {
                UiEvent::ConnectionChanged { connected, status } => {
                    self.connected = connected;
                    self.status_text = status.clone();
                    self.push_log(status);
                }
                UiEvent::GestureFired { gesture, source } => {
                    self.flash_until
                        .insert(gesture, Instant::now() + std::time::Duration::from_millis(900));
                    let action = self.config.current_profile().get(gesture);
                    self.push_log(format!(
                        "{source} -> {} ({})",
                        gesture.wire_token(),
                        action.summary()
                    ));
                    self.host.dispatch_gesture(gesture, action);
                }
                UiEvent::ActionResult { gesture, result } => match result {
                    Ok(ok_msg) => {
                        self.status_banner = Some((format!("{}: {ok_msg}", gesture.wire_token()), false));
                        self.push_log(format!("OK [{}]: {ok_msg}", gesture.wire_token()));
                    }
                    Err(err_msg) => {
                        self.status_banner = Some((format!("{} error: {err_msg}", gesture.wire_token()), true));
                        self.push_log(format!("ERR [{}]: {err_msg}", gesture.wire_token()));
                    }
                },
                UiEvent::PortsUpdated(ports) => {
                    let was_empty = self.config.serial_port.is_empty();
                    if was_empty {
                        if let Some(best) = ports.iter().find(|p| p.likely).or_else(|| ports.first()) {
                            self.config.serial_port = best.id.clone();
                            if self.config.auto_connect && !self.connected {
                                self.host.connect(&best.id, self.config.baud_rate);
                            }
                        }
                    }
                    self.ports = ports;
                }
                UiEvent::Log(line) => self.push_log(line),
            }
        }
        if has_events || !self.flash_until.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        let now = Instant::now();
        self.flash_until.retain(|_, until| *until > now);
    }

    pub fn ui(&mut self, ctx: &egui::Context) {
        apply_dark_theme(ctx);
        self.process_host_events(ctx);

        egui::TopBottomPanel::top("mexdex_header")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(13, 18, 28))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 48, 70))),
            )
            .show(ctx, |ui| self.render_header(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(10, 14, 22))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| {
                if let Some((msg, is_err)) = &self.status_banner {
                    let color = if *is_err {
                        Color32::from_rgb(239, 68, 68)
                    } else {
                        Color32::from_rgb(34, 197, 94)
                    };
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32))
                        .stroke(Stroke::new(1.0_f32, color))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(color, msg);
                            });
                        });
                    ui.add_space(8.0);
                }

                match self.active_tab {
                    ActiveTab::Gestures => self.render_gestures_tab(ui),
                    ActiveTab::LogsAndTest => self.render_logs_tab(ui),
                    ActiveTab::FirmwareHelp => self.render_firmware_tab(ui),
                }
            });
    }

    fn render_header(&mut self, ui: &mut egui::Ui) {
        let narrow = ui.available_width() < 680.0;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("MEXDEX")
                    .strong()
                    .size(20.0)
                    .color(Color32::from_rgb(56, 189, 248)),
            );
            ui.label(
                RichText::new("Single-Button Gesture Deck · 115200 baud")
                    .size(12.5)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.add_space(8.0);

            let (dot_col, label_col) = if self.connected {
                (Color32::from_rgb(34, 197, 94), Color32::from_rgb(187, 247, 208))
            } else {
                (Color32::from_rgb(245, 158, 11), Color32::from_rgb(253, 230, 138))
            };
            ui.colored_label(dot_col, "●");
            ui.colored_label(label_col, &self.status_text);
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.active_tab, ActiveTab::Gestures, "Gesture Actions");
            ui.selectable_value(&mut self.active_tab, ActiveTab::LogsAndTest, "Live Feed & Test");
            ui.selectable_value(&mut self.active_tab, ActiveTab::FirmwareHelp, "Firmware & Pinout");
            ui.separator();

            if self.host.is_android() {
                if ui.button("Scan USB OTG").clicked() {
                    self.host.request_usb_permission();
                }
                if ui.button("Accessibility Perm").clicked() {
                    self.host.open_accessibility_settings();
                }
            } else {
                let selected_label = self
                    .ports
                    .iter()
                    .find(|p| p.id == self.config.serial_port)
                    .map(|p| p.label.clone())
                    .unwrap_or_else(|| {
                        if self.config.serial_port.is_empty() {
                            "Select Serial Port".to_string()
                        } else {
                            self.config.serial_port.clone()
                        }
                    });
                egui::ComboBox::from_id_salt("serial_port_combo")
                    .selected_text(selected_label)
                    .width(if narrow { 170.0 } else { 220.0 })
                    .show_ui(ui, |ui| {
                        for p in &self.ports {
                            ui.selectable_value(
                                &mut self.config.serial_port,
                                p.id.clone(),
                                &p.label,
                            );
                        }
                    });
                if ui.button("Refresh").clicked() {
                    self.host.refresh_ports();
                }
                if self.connected {
                    if ui.button("Disconnect").clicked() {
                        self.host.disconnect();
                    }
                } else if ui.button("Connect").clicked() && !self.config.serial_port.is_empty() {
                    self.host.connect(&self.config.serial_port, self.config.baud_rate);
                }
                if ui
                    .checkbox(&mut self.config.auto_connect, "Auto-connect")
                    .changed()
                {
                    self.dirty = true;
                }
            }

            ui.separator();

            // Profile selector + Save button
            let cur_name = self.config.current_profile().name.clone();
            egui::ComboBox::from_id_salt("profile_combo")
                .selected_text(format!("Profile: {cur_name}"))
                .show_ui(ui, |ui| {
                    for idx in 0..self.config.profiles.len() {
                        let name = self.config.profiles[idx].name.clone();
                        ui.selectable_value(&mut self.config.active_profile, idx, name);
                    }
                });

            let save_text = if self.dirty { "Save *" } else { "Save" };
            if ui.button(RichText::new(save_text).strong()).clicked() {
                self.save_config();
            }
        });
    }

    fn render_gestures_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Profile creator bar
            ui.horizontal_wrapped(|ui| {
                ui.label("New Profile:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_profile_name)
                        .hint_text("e.g. Coding / Camera / Media")
                        .desired_width(180.0),
                );
                if ui.button("+ Add Profile").clicked() {
                    let trimmed = self.new_profile_name.trim().to_string();
                    if !trimmed.is_empty() {
                        let mut prof = Profile::default_deck();
                        prof.name = trimmed;
                        self.config.profiles.push(prof);
                        self.config.active_profile = self.config.profiles.len() - 1;
                        self.new_profile_name.clear();
                        self.dirty = true;
                        self.save_config();
                    }
                }
            });
            ui.add_space(10.0);

            for g in Gesture::ALL {
                let is_flashed = self.flash_until.contains_key(&g);
                let mut action = self.config.current_profile().get(g);
                let original = action.clone();

                let border_col = if is_flashed {
                    Color32::from_rgb(34, 211, 238)
                } else {
                    Color32::from_rgb(38, 51, 74)
                };
                let bg_col = if is_flashed {
                    Color32::from_rgb(20, 42, 60)
                } else {
                    Color32::from_rgb(19, 26, 38)
                };

                egui::Frame::none()
                    .fill(bg_col)
                    .stroke(Stroke::new(if is_flashed { 2.0_f32 } else { 1.0_f32 }, border_col))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(g.wire_token())
                                    .monospace()
                                    .strong()
                                    .color(Color32::from_rgb(56, 189, 248)),
                            );
                            ui.label(RichText::new(g.label()).strong().size(15.0));
                            ui.label(
                                RichText::new(g.hint())
                                    .size(11.5)
                                    .color(Color32::from_rgb(142, 160, 184)),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("⚡ Test").clicked() {
                                    self.flash_until.insert(
                                        g,
                                        Instant::now() + std::time::Duration::from_millis(650),
                                    );
                                    self.host.dispatch_gesture(g, action.clone());
                                }
                            });
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Action:");
                            egui::ComboBox::from_id_salt(("kind", g.wire_token()))
                                .selected_text(action.kind.label())
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    for &k in ActionKind::ALL {
                                        ui.selectable_value(&mut action.kind, k, k.label());
                                    }
                                });
                        });

                        ui.add_space(6.0);
                        self.render_action_fields(ui, g, &mut action);
                    });

                if action != original {
                    self.config.current_profile_mut().set(g, action);
                    self.dirty = true;
                }
                ui.add_space(8.0);
            }
        });
    }

    fn render_action_fields(
        &mut self,
        ui: &mut egui::Ui,
        gesture: Gesture,
        action: &mut GestureAction,
    ) {
        match action.kind {
            ActionKind::None => {
                ui.label(
                    RichText::new("No action triggered for this gesture.")
                        .color(Color32::from_rgb(142, 160, 184)),
                );
            }
            ActionKind::OpenUrl => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("URL:");
                    ui.add(
                        egui::TextEdit::singleline(&mut action.url)
                            .hint_text("https://youtube.com")
                            .desired_width(300.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Quick fill:");
                    for (name, url) in [
                        ("YouTube", "https://youtube.com"),
                        ("GitHub", "https://github.com"),
                        ("ChatGPT", "https://chatgpt.com"),
                        ("Google", "https://google.com"),
                    ] {
                        if ui.small_button(name).clicked() {
                            action.url = url.to_string();
                        }
                    }
                });
            }
            ActionKind::OpenApp => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("App / Package:");
                    ui.add(
                        egui::TextEdit::singleline(&mut action.app_target)
                            .hint_text("firefox | notepad.exe | com.android.chrome")
                            .desired_width(240.0),
                    );
                    ui.label("Args:");
                    ui.add(
                        egui::TextEdit::singleline(&mut action.app_args)
                            .hint_text("(optional)")
                            .desired_width(140.0),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Presets:");
                    let presets: &[(&str, &str)] = if self.host.is_android() {
                        &[
                            ("Chrome", "com.android.chrome"),
                            ("Camera", "com.android.camera2"),
                            ("YouTube", "com.google.android.youtube"),
                            ("Spotify", "com.spotify.music"),
                        ]
                    } else if cfg!(windows) {
                        &[
                            ("Notepad", "notepad.exe"),
                            ("Calculator", "calc.exe"),
                            ("Explorer", "explorer.exe"),
                            ("Chrome", "chrome"),
                        ]
                    } else {
                        &[
                            ("Firefox", "firefox"),
                            ("Terminal", "ptyxis"),
                            ("Files", "nautilus"),
                            ("Calculator", "gnome-calculator"),
                        ]
                    };
                    for (label, target) in presets {
                        if ui.small_button(*label).clicked() {
                            action.app_target = (*target).to_string();
                        }
                    }
                });
            }
            ActionKind::TakeSelfie => {
                ui.horizontal_wrapped(|ui| {
                    if !self.host.is_android() {
                        ui.label("Folder:");
                        ui.add(
                            egui::TextEdit::singleline(&mut action.selfie_dir)
                                .hint_text("~/Pictures/MexDex (default)")
                                .desired_width(240.0),
                        );
                        ui.checkbox(&mut action.selfie_open_after, "Open photo after capture");
                    } else {
                        ui.label("Launches Android camera / front selfie capture.");
                    }
                });
            }
            ActionKind::KeyShortcut => {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut action.ctrl, "Ctrl");
                    ui.checkbox(&mut action.shift, "Shift");
                    ui.checkbox(&mut action.alt, "Alt");
                    ui.checkbox(&mut action.super_key, "Super/Win");
                    ui.label("+ Key:");
                    render_key_combo(ui, ("sc_key", gesture.wire_token()), &mut action.key);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Presets:");
                    if ui.small_button("Copy (Ctrl+C)").clicked() {
                        action.ctrl = true;
                        action.shift = false;
                        action.alt = false;
                        action.super_key = false;
                        action.key = KeyCode::C;
                    }
                    if ui.small_button("Paste (Ctrl+V)").clicked() {
                        action.ctrl = true;
                        action.shift = false;
                        action.alt = false;
                        action.super_key = false;
                        action.key = KeyCode::V;
                    }
                    if ui.small_button("New Tab (Ctrl+T)").clicked() {
                        action.ctrl = true;
                        action.shift = false;
                        action.alt = false;
                        action.super_key = false;
                        action.key = KeyCode::T;
                    }
                    if ui.small_button("Alt+Tab").clicked() {
                        action.ctrl = false;
                        action.shift = false;
                        action.alt = true;
                        action.super_key = false;
                        action.key = KeyCode::Tab;
                    }
                    if ui.small_button("Super+A").clicked() {
                        action.ctrl = false;
                        action.shift = false;
                        action.alt = false;
                        action.super_key = true;
                        action.key = KeyCode::A;
                    }
                });
            }
            ActionKind::PressKey => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Key:");
                    render_key_combo(ui, ("pk_key", gesture.wire_token()), &mut action.key);
                });
            }
            ActionKind::PressKeyMultiple => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Key:");
                    render_key_combo(ui, ("pkm_key", gesture.wire_token()), &mut action.key);
                    ui.label("Repeat:");
                    ui.add(egui::DragValue::new(&mut action.repeat_count).range(1..=200));
                    ui.label("Delay (ms):");
                    ui.add(egui::DragValue::new(&mut action.repeat_delay_ms).range(0..=5000));
                });
            }
            ActionKind::TypeText => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Text:");
                    ui.add(
                        egui::TextEdit::singleline(&mut action.text)
                            .hint_text("Text to type")
                            .desired_width(320.0),
                    );
                });
            }
            ActionKind::RunCommand => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Command:");
                    ui.add(
                        egui::TextEdit::singleline(&mut action.command)
                            .hint_text("e.g. notify-send MexDex Triggered")
                            .desired_width(340.0),
                    );
                });
            }
            ActionKind::MacroSequence => {
                let mut remove_idx = None;
                for (i, step) in action.macro_steps.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", i + 1));
                        match step {
                            MacroStep::PressKey { key } => {
                                ui.label("Press Key:");
                                render_key_combo(ui, ("mk", gesture.wire_token(), i), key);
                            }
                            MacroStep::KeyShortcut {
                                ctrl,
                                shift,
                                alt,
                                super_key,
                                key,
                            } => {
                                ui.checkbox(ctrl, "C");
                                ui.checkbox(shift, "S");
                                ui.checkbox(alt, "A");
                                ui.checkbox(super_key, "W");
                                render_key_combo(ui, ("msc", gesture.wire_token(), i), key);
                            }
                            MacroStep::PressKeyMultiple {
                                key,
                                count,
                                delay_ms,
                            } => {
                                ui.label("Repeat:");
                                render_key_combo(ui, ("mr", gesture.wire_token(), i), key);
                                ui.add(egui::DragValue::new(count).range(1..=100));
                                ui.label("×");
                                ui.add(egui::DragValue::new(delay_ms).range(0..=2000).suffix("ms"));
                            }
                            MacroStep::TypeText { text } => {
                                ui.label("Type:");
                                ui.add(egui::TextEdit::singleline(text).desired_width(180.0));
                            }
                            MacroStep::OpenUrl { url } => {
                                ui.label("URL:");
                                ui.add(egui::TextEdit::singleline(url).desired_width(200.0));
                            }
                            MacroStep::OpenApp { target, args } => {
                                ui.label("App:");
                                ui.add(egui::TextEdit::singleline(target).desired_width(140.0));
                                ui.add(egui::TextEdit::singleline(args).desired_width(90.0));
                            }
                            MacroStep::TakeSelfie => {
                                ui.label("Take Selfie");
                            }
                            MacroStep::WaitMs { ms } => {
                                ui.label("Wait:");
                                ui.add(egui::DragValue::new(ms).range(10..=15000).suffix("ms"));
                            }
                        }
                        if ui.small_button("✕").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(i) = remove_idx {
                    action.macro_steps.remove(i);
                }

                ui.horizontal_wrapped(|ui| {
                    let step_labels = [
                        "Press Key",
                        "Shortcut",
                        "Repeat Key",
                        "Type Text",
                        "Open URL",
                        "Open App",
                        "Take Selfie",
                        "Wait (ms)",
                    ];
                    egui::ComboBox::from_id_salt(("add_step_kind", gesture.wire_token()))
                        .selected_text(step_labels[self.new_macro_step_kind % step_labels.len()])
                        .show_ui(ui, |ui| {
                            for (idx, lbl) in step_labels.iter().enumerate() {
                                ui.selectable_value(&mut self.new_macro_step_kind, idx, *lbl);
                            }
                        });
                    if ui.small_button("+ Add Step").clicked() {
                        let step = match self.new_macro_step_kind % step_labels.len() {
                            0 => MacroStep::PressKey { key: KeyCode::Space },
                            1 => MacroStep::KeyShortcut {
                                ctrl: true,
                                shift: false,
                                alt: false,
                                super_key: false,
                                key: KeyCode::C,
                            },
                            2 => MacroStep::PressKeyMultiple {
                                key: KeyCode::VolumeUp,
                                count: 3,
                                delay_ms: 50,
                            },
                            3 => MacroStep::TypeText {
                                text: "Hello from MexDex".to_string(),
                            },
                            4 => MacroStep::OpenUrl {
                                url: "https://github.com".to_string(),
                            },
                            5 => MacroStep::OpenApp {
                                target: "firefox".to_string(),
                                args: String::new(),
                            },
                            6 => MacroStep::TakeSelfie,
                            _ => MacroStep::WaitMs { ms: 250 },
                        };
                        action.macro_steps.push(step);
                    }
                });
            }
        }
    }

    fn render_logs_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Hardware Gesture Simulator").strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for g in Gesture::ALL {
                if ui.button(g.wire_token()).clicked() {
                    self.flash_until
                        .insert(g, Instant::now() + std::time::Duration::from_millis(800));
                    let action = self.config.current_profile().get(g);
                    self.push_log(format!("SIM -> {} ({})", g.wire_token(), action.summary()));
                    self.host.dispatch_gesture(g, action);
                }
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Live Serial & Action Log").strong().size(15.0));
            if ui.small_button("Clear").clicked() {
                self.logs.clear();
            }
        });
        ui.add_space(6.0);

        egui::Frame::none()
            .fill(Color32::from_rgb(7, 10, 16))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(35, 48, 70)))
            .rounding(Rounding::same(10.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .max_height(ui.available_height().max(240.0))
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .size(12.0)
                                    .color(Color32::from_rgb(203, 213, 225)),
                            );
                        }
                    });
            });
    }

    fn render_firmware_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new("MexDex Firmware Protocol (115200 baud)").strong().size(16.0));
            ui.add_space(6.0);
            ui.label("Wiring on Seeed Studio XIAO RP2040: Momentary switch between D0 and 3.3V (uses internal INPUT_PULLDOWN).");
            ui.label("Classic AVR boards (Uno/Nano): Wire switch to D2 + external 10k pull-down resistor to GND.");
            ui.add_space(10.0);

            egui::Grid::new("fw_table")
                .striped(true)
                .spacing([18.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Serial Token").strong());
                    ui.label(RichText::new("Gesture").strong());
                    ui.label(RichText::new("Timing").strong());
                    ui.label(RichText::new("Active Binding").strong());
                    ui.end_row();

                    for g in Gesture::ALL {
                        ui.label(RichText::new(g.wire_token()).monospace().color(Color32::from_rgb(56, 189, 248)));
                        ui.label(g.label());
                        ui.label(g.hint());
                        ui.label(self.config.current_profile().get(g).summary());
                        ui.end_row();
                    }
                });
        });
    }
}

fn render_key_combo(ui: &mut egui::Ui, id: impl std::hash::Hash, current: &mut KeyCode) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(current.label())
        .width(150.0)
        .show_ui(ui, |ui| {
            for &k in KeyCode::ALL {
                ui.selectable_value(current, k, k.label());
            }
        });
}

fn apply_dark_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_rounding = Rounding::same(12.0);
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(19, 26, 38);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 35, 52);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 49, 72);
    visuals.widgets.active.bg_fill = Color32::from_rgb(45, 65, 96);
    visuals.selection.bg_fill = Color32::from_rgb(14, 116, 144);
    ctx.set_visuals(visuals);
}
