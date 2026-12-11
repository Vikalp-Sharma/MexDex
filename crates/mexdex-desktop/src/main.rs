// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Desktop binary for Linux (`x86_64`) and Windows (`x86_64-pc-windows-gnu`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use mexdex_core::config::{GestureAction, MexDexConfig};
use mexdex_core::create_desktop_backend;
use mexdex_core::executor::{execute_action, ActionBackend};
use mexdex_core::protocol::{Gesture, SerialEvent};
use mexdex_core::serial::{list_serial_ports, read_serial_session};
use mexdex_ui::{MexDexApp, PlatformHost, PortOption, UiEvent};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

struct DesktopHost {
    backend: Arc<dyn ActionBackend>,
    ui_tx: Sender<UiEvent>,
    ui_rx: Receiver<UiEvent>,
    serial_stop: Option<Arc<AtomicBool>>,
    serial_thread: Option<JoinHandle<()>>,
}

impl DesktopHost {
    fn new() -> Self {
        let (ui_tx, ui_rx) = mpsc::channel();
        let backend: Arc<dyn ActionBackend> = Arc::from(create_desktop_backend());
        Self {
            backend,
            ui_tx,
            ui_rx,
            serial_stop: None,
            serial_thread: None,
        }
    }
}

impl Drop for DesktopHost {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl PlatformHost for DesktopHost {
    fn refresh_ports(&mut self) {
        let ports = list_serial_ports()
            .into_iter()
            .map(|p| PortOption {
                id: p.name,
                label: p.label,
                likely: p.is_likely_mexdex,
            })
            .collect();
        let _ = self.ui_tx.send(UiEvent::PortsUpdated(ports));
    }

    fn connect(&mut self, port_id: &str, baud: u32) {
        self.disconnect();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop);
        let tx = self.ui_tx.clone();
        let port = port_id.to_string();

        let handle = thread::spawn(move || {
            read_serial_session(
                &port,
                baud,
                |connected, status| {
                    let _ = tx.send(UiEvent::ConnectionChanged {
                        connected,
                        status: status.to_string(),
                    });
                },
                |ev| match ev {
                    SerialEvent::Gesture(gesture) => {
                        let _ = tx.send(UiEvent::GestureFired {
                            gesture,
                            source: "HW".to_string(),
                        });
                    }
                    SerialEvent::Pong(msg) => {
                        let _ = tx.send(UiEvent::Log(format!("Device reply: {msg}")));
                    }
                    SerialEvent::Unknown(line) => {
                        let _ = tx.send(UiEvent::Log(format!("Serial: {line}")));
                    }
                },
                || !stop_clone.load(Ordering::Relaxed),
            );
        });

        self.serial_stop = Some(stop);
        self.serial_thread = Some(handle);
    }

    fn disconnect(&mut self) {
        if let Some(stop) = self.serial_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.serial_thread.take() {
            let _ = handle.join();
        }
        let _ = self.ui_tx.send(UiEvent::ConnectionChanged {
            connected: false,
            status: "Disconnected".to_string(),
        });
    }

    fn dispatch_gesture(&mut self, gesture: Gesture, action: GestureAction) {
        let backend = Arc::clone(&self.backend);
        let tx = self.ui_tx.clone();
        thread::spawn(move || {
            let result = execute_action(backend.as_ref(), &action);
            let _ = tx.send(UiEvent::ActionResult { gesture, result });
        });
    }

    fn poll_events(&mut self) -> Vec<UiEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.ui_rx.try_recv() {
            events.push(ev);
        }
        events
    }
}

struct WrappedDesktopApp {
    inner: MexDexApp<DesktopHost>,
}

impl eframe::App for WrappedDesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.inner.ui(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("mexdex")
            .with_inner_size([1060.0, 740.0])
            .with_min_inner_size([620.0, 480.0])
            .with_title("MexDex — Gesture Deck Controller"),
        ..Default::default()
    };

    let cfg_path = MexDexConfig::default_config_path();
    eframe::run_native(
        "MexDex",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(WrappedDesktopApp {
                inner: MexDexApp::new(cfg_path, DesktopHost::new()),
            }))
        }),
    )
}
