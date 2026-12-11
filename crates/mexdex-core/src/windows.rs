// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Windows backend (`x86_64-pc-windows-gnu` compatible): native Win32 `SendInput` FFI,
//! `cmd /C start` URL/app launcher, and webcam selfie capture (ffmpeg / Camera app).

use crate::executor::ActionBackend;
use crate::keys::{KeyCode, Modifier};
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[repr(C)]
#[derive(Copy, Clone)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MouseInputPad {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
union InputUnion {
    ki: KeybdInput,
    _mi_pad: MouseInputPad,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct WinInput {
    type_: u32,
    u: InputUnion,
}

#[cfg(target_os = "windows")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const WinInput, cb_size: i32) -> u32;
}

#[derive(Default)]
pub struct WindowsBackend;

impl WindowsBackend {
    pub fn new() -> Self {
        Self
    }

    fn vk_input(vk: u16, flags: u32) -> WinInput {
        WinInput {
            type_: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: vk,
                    w_scan: 0,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    fn unicode_input(unit: u16, flags: u32) -> WinInput {
        WinInput {
            type_: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: 0,
                    w_scan: unit,
                    dw_flags: KEYEVENTF_UNICODE | flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        }
    }

    #[cfg(target_os = "windows")]
    fn dispatch_inputs(inputs: &[WinInput]) -> Result<(), String> {
        if inputs.is_empty() {
            return Ok(());
        }
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<WinInput>() as i32,
            )
        };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(format!("Win32 SendInput sent {sent}/{} events", inputs.len()))
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn dispatch_inputs(_inputs: &[WinInput]) -> Result<(), String> {
        Err("Windows backend unavailable on non-Windows host".to_string())
    }
}

fn default_selfie_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Pictures").join("MexDex");
    }
    PathBuf::from("MexDex_Selfies")
}

impl ActionBackend for WindowsBackend {
    fn open_url(&self, url: &str) -> Result<String, String> {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| format!("open url {url}: {e}"))?;
        Ok(format!("Opened URL: {url}"))
    }

    fn open_app(&self, target: &str, args: &str) -> Result<String, String> {
        let mut cmd = Command::new("cmd");
        let mut cmd_args = vec!["/C", "start", "", target];
        let extra: Vec<&str> = if args.is_empty() {
            Vec::new()
        } else {
            args.split_whitespace().collect()
        };
        cmd_args.extend(extra);
        cmd.args(&cmd_args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| format!("launch {target}: {e}"))?;
        Ok(format!("Launched app: {target}"))
    }

    fn take_selfie(&self, save_dir: &str, open_after: bool) -> Result<String, String> {
        let dir = if save_dir.is_empty() {
            default_selfie_dir()
        } else {
            PathBuf::from(save_dir)
        };
        fs::create_dir_all(&dir).map_err(|e| format!("mkdir selfie dir: {e}"))?;
        let filename = format!("selfie_{}.jpg", Local::now().format("%Y%m%d_%H%M%S"));
        let out_path = dir.join(&filename);
        let out_str = out_path.to_string_lossy().to_string();

        // Try WinRT Windows.Media.Capture via PowerShell for built-in zero-dependency selfie capture
        let ps_script = format!(
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Runtime.WindowsRuntime; $null=[Windows.Media.Capture.MediaCapture,Windows.Media.Capture,ContentType=WindowsRuntime]; $null=[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]; $null=[Windows.Media.MediaProperties.ImageEncodingProperties,Windows.Media.MediaProperties,ContentType=WindowsRuntime]; function Await($op,$t){{$m=([System.WindowsRuntimeSystemExtensions].GetMethods()|Where-Object{{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.IsGenericMethod}})[0].MakeGenericMethod($t);$task=$m.Invoke($null,@($op));$task.GetAwaiter().GetResult()}}; function AwaitAction($op){{[System.WindowsRuntimeSystemExtensions]::AsTask($op).GetAwaiter().GetResult()}}; $mc=New-Object Windows.Media.Capture.MediaCapture; AwaitAction($mc.InitializeAsync()); $folder=Await ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync('{}')) ([Windows.Storage.StorageFolder]); $file=Await ($folder.CreateFileAsync('{}',[Windows.Storage.CreationCollisionOption]::ReplaceExisting)) ([Windows.Storage.StorageFile]); $props=[Windows.Media.MediaProperties.ImageEncodingProperties]::CreateJpeg(); AwaitAction($mc.CapturePhotoToStorageFileAsync($props,$file)); $mc.Dispose()"#,
            dir.to_string_lossy().replace('\'', "''"),
            filename
        );

        let mut ps = Command::new("powershell");
        ps.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script]);
        #[cfg(target_os = "windows")]
        ps.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = ps.output() {
            if out.status.success() && out_path.exists() {
                if open_after {
                    let _ = self.open_url(&out_str);
                }
                return Ok(format!("Selfie saved: {out_str}"));
            }
        }

        // Fallback: open Windows Camera app
        let _ = self.open_url("microsoft.windows.camera:");
        Ok("Opened Windows Camera app".to_string())
    }

    fn press_key(&self, key: KeyCode) -> Result<String, String> {
        self.key_shortcut(&[], key)
    }

    fn key_shortcut(&self, modifiers: &[Modifier], key: KeyCode) -> Result<String, String> {
        let mut seq = Vec::new();
        for m in modifiers {
            seq.push(Self::vk_input(m.windows_vk(), 0));
        }
        seq.push(Self::vk_input(key.windows_vk(), 0));
        seq.push(Self::vk_input(key.windows_vk(), KEYEVENTF_KEYUP));
        for m in modifiers.iter().rev() {
            seq.push(Self::vk_input(m.windows_vk(), KEYEVENTF_KEYUP));
        }
        Self::dispatch_inputs(&seq)?;
        Ok(format!("Sent Windows input: {}", key.label()))
    }

    fn type_text(&self, text: &str) -> Result<String, String> {
        let mut seq = Vec::new();
        for unit in text.encode_utf16() {
            seq.push(Self::unicode_input(unit, 0));
            seq.push(Self::unicode_input(unit, KEYEVENTF_KEYUP));
        }
        Self::dispatch_inputs(&seq)?;
        thread::sleep(Duration::from_millis(5));
        Ok(format!("Typed {} chars via SendInput", text.len()))
    }

    fn run_command(&self, command: &str) -> Result<String, String> {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", command])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| format!("run cmd: {e}"))?;
        Ok(format!("Started command: {command}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_input_struct_matches_x64_abi_size() {
        assert_eq!(std::mem::size_of::<WinInput>(), 40);
    }
}
