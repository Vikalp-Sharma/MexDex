// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Linux backend: `/dev/uinput` virtual keyboard (Wayland + X11), `ydotool` fallback,
//! `xdg-open` URL/file opener, app launcher, and `ffmpeg`/V4L2 webcam selfie capture.

use crate::executor::ActionBackend;
use crate::keys::{KeyCode, Modifier};
use chrono::Local;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const SYN_REPORT: u16 = 0;
const BUS_USB: u16 = 0x03;

const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
const UI_DEV_CREATE: libc::c_ulong = 0x5501;
const UI_DEV_DESTROY: libc::c_ulong = 0x5502;

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputEvent {
    tv_sec: libc::c_long,
    tv_usec: libc::c_long,
    type_: u16,
    code: u16,
    value: i32,
}

struct UInputKeyboard {
    file: File,
}

impl UInputKeyboard {
    fn open() -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .open("/dev/uinput")
            .map_err(|e| format!("open /dev/uinput: {e}"))?;
        let fd = file.as_raw_fd();

        unsafe {
            if libc::ioctl(fd, UI_SET_EVBIT, EV_KEY as libc::c_int) < 0 {
                return Err("UI_SET_EVBIT failed".to_string());
            }
            for &m in Modifier::ALL {
                let _ = libc::ioctl(fd, UI_SET_KEYBIT, m.linux_evdev() as libc::c_int);
            }
            for &k in KeyCode::ALL {
                let _ = libc::ioctl(fd, UI_SET_KEYBIT, k.linux_evdev() as libc::c_int);
            }
            // Extra punctuation keys for TypeText
            for code in 2u16..=58u16 {
                let _ = libc::ioctl(fd, UI_SET_KEYBIT, code as libc::c_int);
            }

            let mut setup = UinputSetup {
                id: InputId {
                    bustype: BUS_USB,
                    vendor: 0x2886,
                    product: 0x802f,
                    version: 1,
                },
                name: [0u8; 80],
                ff_effects_max: 0,
            };
            let label = b"MexDex Virtual Keyboard";
            setup.name[..label.len()].copy_from_slice(label);

            if libc::ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
                return Err("UI_DEV_SETUP failed".to_string());
            }
            if libc::ioctl(fd, UI_DEV_CREATE) < 0 {
                return Err("UI_DEV_CREATE failed".to_string());
            }
        }

        // Allow compositor (Mutter / Wayland / libinput) time to register the virtual device
        thread::sleep(Duration::from_millis(120));
        Ok(Self { file })
    }

    fn emit(&mut self, type_: u16, code: u16, value: i32) -> Result<(), String> {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&ev as *const InputEvent) as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        self.file
            .write_all(bytes)
            .map_err(|e| format!("uinput write: {e}"))
    }

    fn sync(&mut self) -> Result<(), String> {
        self.emit(EV_SYN, SYN_REPORT, 0)
    }

    fn send_combo(&mut self, modifiers: &[Modifier], evdev_key: u16) -> Result<(), String> {
        for m in modifiers {
            self.emit(EV_KEY, m.linux_evdev(), 1)?;
        }
        self.sync()?;
        self.emit(EV_KEY, evdev_key, 1)?;
        self.sync()?;
        thread::sleep(Duration::from_millis(12));
        self.emit(EV_KEY, evdev_key, 0)?;
        self.sync()?;
        for m in modifiers.iter().rev() {
            self.emit(EV_KEY, m.linux_evdev(), 0)?;
        }
        self.sync()
    }
}

impl Drop for UInputKeyboard {
    fn drop(&mut self) {
        unsafe {
            let _ = libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

pub struct LinuxBackend {
    uinput: Mutex<Option<UInputKeyboard>>,
}

impl Default for LinuxBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl LinuxBackend {
    pub fn new() -> Self {
        Self {
            uinput: Mutex::new(None),
        }
    }

    fn with_uinput<F>(&self, f: F) -> Result<(), String>
    where
        F: FnOnce(&mut UInputKeyboard) -> Result<(), String>,
    {
        let mut guard = self.uinput.lock().map_err(|_| "uinput mutex poisoned")?;
        if guard.is_none() {
            *guard = Some(UInputKeyboard::open()?);
        }
        let kb = guard.as_mut().unwrap();
        if let Err(err) = f(kb) {
            *guard = None;
            return Err(err);
        }
        Ok(())
    }

    fn ydotool_key_combo(modifiers: &[Modifier], key: KeyCode) -> Result<(), String> {
        let mut args = vec!["key".to_string()];
        for m in modifiers {
            args.push(format!("{}:1", m.linux_evdev()));
        }
        args.push(format!("{}:1", key.linux_evdev()));
        args.push(format!("{}:0", key.linux_evdev()));
        for m in modifiers.iter().rev() {
            args.push(format!("{}:0", m.linux_evdev()));
        }
        let status = Command::new("ydotool")
            .args(&args)
            .status()
            .map_err(|e| format!("ydotool: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("ydotool exited with {status}"))
        }
    }
}

fn ascii_to_evdev(ch: char) -> Option<(bool, u16)> {
    match ch {
        'a'..='z' => Some((false, char_to_evdev(ch))),
        'A'..='Z' => Some((true, char_to_evdev(ch.to_ascii_lowercase()))),
        '1' => Some((false, 2)),
        '2' => Some((false, 3)),
        '3' => Some((false, 4)),
        '4' => Some((false, 5)),
        '5' => Some((false, 6)),
        '6' => Some((false, 7)),
        '7' => Some((false, 8)),
        '8' => Some((false, 9)),
        '9' => Some((false, 10)),
        '0' => Some((false, 11)),
        '-' => Some((false, 12)),
        '=' => Some((false, 13)),
        '\t' => Some((false, 15)),
        '\n' => Some((false, 28)),
        ' ' => Some((false, 57)),
        ',' => Some((false, 51)),
        '.' => Some((false, 52)),
        '/' => Some((false, 53)),
        ';' => Some((false, 39)),
        '\'' => Some((false, 40)),
        '!' => Some((true, 2)),
        '@' => Some((true, 3)),
        '#' => Some((true, 4)),
        '$' => Some((true, 5)),
        '%' => Some((true, 6)),
        '^' => Some((true, 7)),
        '&' => Some((true, 8)),
        '*' => Some((true, 9)),
        '(' => Some((true, 10)),
        ')' => Some((true, 11)),
        '_' => Some((true, 12)),
        '+' => Some((true, 13)),
        ':' => Some((true, 39)),
        '?' => Some((true, 53)),
        _ => None,
    }
}

fn char_to_evdev(c: char) -> u16 {
    match c {
        'q' => 16, 'w' => 17, 'e' => 18, 'r' => 19, 't' => 20,
        'y' => 21, 'u' => 22, 'i' => 23, 'o' => 24, 'p' => 25,
        'a' => 30, 's' => 31, 'd' => 32, 'f' => 33, 'g' => 34,
        'h' => 35, 'j' => 36, 'k' => 37, 'l' => 38, 'z' => 44,
        'x' => 45, 'c' => 46, 'v' => 47, 'b' => 48, 'n' => 49,
        'm' => 50,
        _ => 57,
    }
}

fn default_selfie_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let pics = PathBuf::from(&home).join("Pictures").join("MexDex");
        return pics;
    }
    PathBuf::from("mexdex_selfies")
}

fn find_video_devices() -> Vec<String> {
    let mut devs = Vec::new();
    for i in 0..=4 {
        let p = format!("/dev/video{i}");
        if Path::new(&p).exists() {
            devs.push(p);
        }
    }
    devs
}

impl ActionBackend for LinuxBackend {
    fn open_url(&self, url: &str) -> Result<String, String> {
        Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("xdg-open {url}: {e}"))?;
        Ok(format!("Opened URL: {url}"))
    }

    fn open_app(&self, target: &str, args: &str) -> Result<String, String> {
        let mut cmd = Command::new(target);
        if !args.is_empty() {
            cmd.args(split_args_simple(args));
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("launch {target}: {e}"))?;
        Ok(format!("Launched app: {target}"))
    }

    fn take_selfie(&self, save_dir: &str, open_after: bool) -> Result<String, String> {
        let dir = if save_dir.is_empty() {
            default_selfie_dir()
        } else {
            PathBuf::from(save_dir)
        };
        fs::create_dir_all(&dir).map_err(|e| format!("create selfie dir: {e}"))?;
        let filename = format!("selfie_{}.jpg", Local::now().format("%Y%m%d_%H%M%S"));
        let out_path = dir.join(&filename);
        let out_str = out_path.to_string_lossy().to_string();

        let devices = find_video_devices();
        if devices.is_empty() {
            return Err("No /dev/video* webcam found".to_string());
        }

        let mut last_err = String::new();
        for dev in &devices {
            let status = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-loglevel",
                    "error",
                    "-f",
                    "v4l2",
                    "-i",
                    dev,
                    "-vf",
                    "select=gte(n\\,2)",
                    "-frames:v",
                    "1",
                    "-q:v",
                    "2",
                    &out_str,
                ])
                .output();
            match status {
                Ok(o) if o.status.success() && out_path.exists() => {
                    if open_after {
                        let _ = Command::new("xdg-open")
                            .arg(&out_str)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn();
                    }
                    return Ok(format!("Selfie saved: {out_str}"));
                }
                Ok(o) => {
                    last_err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
        }

        Err(format!("Selfie capture failed ({last_err})"))
    }

    fn press_key(&self, key: KeyCode) -> Result<String, String> {
        self.key_shortcut(&[], key)
    }

    fn key_shortcut(&self, modifiers: &[Modifier], key: KeyCode) -> Result<String, String> {
        if self
            .with_uinput(|kb| kb.send_combo(modifiers, key.linux_evdev()))
            .is_ok()
        {
            return Ok(format!("Sent key via /dev/uinput: {}", key.label()));
        }
        Self::ydotool_key_combo(modifiers, key)?;
        Ok(format!("Sent key via ydotool: {}", key.label()))
    }

    fn type_text(&self, text: &str) -> Result<String, String> {
        let all_ascii = text.chars().all(|c| ascii_to_evdev(c).is_some());
        if all_ascii
            && self
                .with_uinput(|kb| {
                    for ch in text.chars() {
                        if let Some((shift, code)) = ascii_to_evdev(ch) {
                            if shift {
                                kb.send_combo(&[Modifier::Shift], code)?;
                            } else {
                                kb.send_combo(&[], code)?;
                            }
                            thread::sleep(Duration::from_millis(8));
                        }
                    }
                    Ok(())
                })
                .is_ok()
        {
            return Ok(format!("Typed {} chars via /dev/uinput", text.len()));
        }

        let status = Command::new("ydotool")
            .args(["type", "--", text])
            .status()
            .map_err(|e| format!("ydotool type: {e}"))?;
        if status.success() {
            Ok(format!("Typed {} chars via ydotool", text.len()))
        } else {
            Err("Failed to type text via uinput or ydotool".to_string())
        }
    }

    fn run_command(&self, command: &str) -> Result<String, String> {
        Command::new("sh")
            .args(["-c", command])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("run shell cmd: {e}"))?;
        Ok(format!("Started command: {command}"))
    }
}

pub fn split_args_simple(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';
    for c in raw.chars() {
        if in_quotes {
            if c == quote_char {
                in_quotes = false;
            } else {
                cur.push(c);
            }
        } else if c == '"' || c == '\'' {
            in_quotes = true;
            quote_char = c;
        } else if c.is_whitespace() {
            if !cur.is_empty() {
                args.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}
