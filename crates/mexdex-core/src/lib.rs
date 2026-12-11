// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Shared MexDex engine: firmware protocol, cross-platform keycodes, config & actions.

pub mod config;
pub mod executor;
pub mod keys;
pub mod protocol;

#[cfg(target_os = "linux")]
pub mod linux;
pub mod windows;

#[cfg(not(target_os = "android"))]
pub mod serial;

#[cfg(target_os = "linux")]
pub fn create_desktop_backend() -> Box<dyn executor::ActionBackend> {
    Box::new(linux::LinuxBackend::new())
}

#[cfg(target_os = "windows")]
pub fn create_desktop_backend() -> Box<dyn executor::ActionBackend> {
    Box::new(windows::WindowsBackend::new())
}
