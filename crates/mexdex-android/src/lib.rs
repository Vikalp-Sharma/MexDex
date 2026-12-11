// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Android NativeActivity entry point running `mexdex-ui` inside `eframe`.

mod jni_bridge;

use eframe::egui;
use jni_bridge::{get_files_dir, open_accessibility_settings, register_ui_sender, request_usb_permission, AndroidBackend};
use mexdex_core::config::GestureAction;
use mexdex_core::executor::execute_action;
use mexdex_core::protocol::Gesture;
use mexdex_ui::{MexDexApp, PlatformHost, UiEvent};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::EventLoopBuilderExtAndroid;

struct AndroidHost {
    backend: Arc<AndroidBackend>,
    ui_tx: Sender<UiEvent>,
    ui_rx: Receiver<UiEvent>,
}

impl AndroidHost {
    fn new() -> Self {
        let (ui_tx, ui_rx) = mpsc::channel();
        register_ui_sender(ui_tx.clone());
        Self {
            backend: Arc::new(AndroidBackend),
            ui_tx,
            ui_rx,
        }
    }
}

impl PlatformHost for AndroidHost {
    fn is_android(&self) -> bool {
        true
    }

    fn refresh_ports(&mut self) {
        request_usb_permission();
    }

    fn connect(&mut self, _port_id: &str, _baud: u32) {
        request_usb_permission();
    }

    fn disconnect(&mut self) {}

    fn dispatch_gesture(&mut self, gesture: Gesture, action: GestureAction) {
        let backend = Arc::clone(&self.backend);
        let tx = self.ui_tx.clone();
        thread::spawn(move || {
            let result = execute_action(backend.as_ref(), &action);
            let _ = tx.send(UiEvent::ActionResult { gesture, result });
        });
    }

    fn poll_events(&mut self) -> Vec<UiEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.ui_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    fn open_accessibility_settings(&mut self) {
        open_accessibility_settings();
    }

    fn request_usb_permission(&mut self) {
        request_usb_permission();
    }
}

struct WrappedAndroidApp {
    inner: MexDexApp<AndroidHost>,
}

impl eframe::App for WrappedAndroidApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.inner.ui(ctx);
    }
}

#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );

    let cfg_path = PathBuf::from(get_files_dir()).join("mexdex_config.json");
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |builder| {
            builder.with_android_app(app);
        })),
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "MexDex",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(WrappedAndroidApp {
                inner: MexDexApp::new(cfg_path, AndroidHost::new()),
            }))
        }),
    ) {
        log::error!("MexDex eframe exit error: {err:?}");
    }
}
