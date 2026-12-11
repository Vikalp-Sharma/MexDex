// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Configurable gesture-to-action mapping, profiles, and JSON persistence.

use crate::keys::{KeyCode, Modifier};
use crate::protocol::Gesture;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    None,
    OpenUrl,
    OpenApp,
    TakeSelfie,
    KeyShortcut,
    PressKey,
    PressKeyMultiple,
    TypeText,
    RunCommand,
    MacroSequence,
}

impl ActionKind {
    pub const ALL: &'static [ActionKind] = &[
        ActionKind::None,
        ActionKind::OpenUrl,
        ActionKind::OpenApp,
        ActionKind::TakeSelfie,
        ActionKind::KeyShortcut,
        ActionKind::PressKey,
        ActionKind::PressKeyMultiple,
        ActionKind::TypeText,
        ActionKind::RunCommand,
        ActionKind::MacroSequence,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            ActionKind::None => "Do Nothing",
            ActionKind::OpenUrl => "Open Website / URL",
            ActionKind::OpenApp => "Open Application",
            ActionKind::TakeSelfie => "Take Selfie / Camera",
            ActionKind::KeyShortcut => "Keyboard Shortcut",
            ActionKind::PressKey => "Press Single Key",
            ActionKind::PressKeyMultiple => "Press Key Multiple Times",
            ActionKind::TypeText => "Type Text",
            ActionKind::RunCommand => "Run Shell Command",
            ActionKind::MacroSequence => "Multi-Step Macro",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step_type")]
pub enum MacroStep {
    PressKey { key: KeyCode },
    KeyShortcut {
        ctrl: bool,
        shift: bool,
        alt: bool,
        super_key: bool,
        key: KeyCode,
    },
    PressKeyMultiple {
        key: KeyCode,
        count: u32,
        delay_ms: u64,
    },
    TypeText { text: String },
    OpenUrl { url: String },
    OpenApp { target: String, args: String },
    TakeSelfie,
    WaitMs { ms: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GestureAction {
    pub kind: ActionKind,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub app_target: String,
    #[serde(default)]
    pub app_args: String,
    #[serde(default)]
    pub selfie_dir: String,
    #[serde(default = "default_true")]
    pub selfie_open_after: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub super_key: bool,
    #[serde(default = "default_key")]
    pub key: KeyCode,
    #[serde(default = "default_repeat")]
    pub repeat_count: u32,
    #[serde(default = "default_delay")]
    pub repeat_delay_ms: u64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub macro_steps: Vec<MacroStep>,
}

fn default_true() -> bool {
    true
}
fn default_key() -> KeyCode {
    KeyCode::Space
}
fn default_repeat() -> u32 {
    3
}
fn default_delay() -> u64 {
    60
}

impl Default for GestureAction {
    fn default() -> Self {
        Self {
            kind: ActionKind::None,
            url: "https://github.com/Vikalp-Sharma/MexDex".to_string(),
            app_target: String::new(),
            app_args: String::new(),
            selfie_dir: String::new(),
            selfie_open_after: true,
            ctrl: false,
            shift: false,
            alt: false,
            super_key: false,
            key: KeyCode::Space,
            repeat_count: 3,
            repeat_delay_ms: 60,
            text: String::new(),
            command: String::new(),
            macro_steps: vec![
                MacroStep::PressKey { key: KeyCode::Space },
                MacroStep::WaitMs { ms: 120 },
                MacroStep::PressKey { key: KeyCode::Enter },
            ],
        }
    }
}

impl GestureAction {
    pub fn modifiers(&self) -> Vec<Modifier> {
        let mut out = Vec::new();
        if self.ctrl {
            out.push(Modifier::Ctrl);
        }
        if self.shift {
            out.push(Modifier::Shift);
        }
        if self.alt {
            out.push(Modifier::Alt);
        }
        if self.super_key {
            out.push(Modifier::Super);
        }
        out
    }

    pub fn summary(&self) -> String {
        match self.kind {
            ActionKind::None => "Disabled".to_string(),
            ActionKind::OpenUrl => format!("URL -> {}", self.url),
            ActionKind::OpenApp => {
                if self.app_args.trim().is_empty() {
                    format!("App -> {}", self.app_target)
                } else {
                    format!("App -> {} {}", self.app_target, self.app_args)
                }
            }
            ActionKind::TakeSelfie => "Take Selfie (Camera)".to_string(),
            ActionKind::KeyShortcut => {
                let mut parts: Vec<&str> = self.modifiers().iter().map(|m| m.label()).collect();
                parts.push(self.key.label());
                parts.join(" + ")
            }
            ActionKind::PressKey => format!("Key: {}", self.key.label()),
            ActionKind::PressKeyMultiple => {
                format!("{} × {} ({} ms)", self.key.label(), self.repeat_count, self.repeat_delay_ms)
            }
            ActionKind::TypeText => format!("Type \"{}\"", self.text),
            ActionKind::RunCommand => format!("Cmd: {}", self.command),
            ActionKind::MacroSequence => format!("Macro ({} steps)", self.macro_steps.len()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub bindings: BTreeMap<String, GestureAction>,
}

impl Profile {
    pub fn default_deck() -> Self {
        let mut bindings = BTreeMap::new();

        // Sensible default showcase covering media, URL, shortcut, multi-press & selfie
        let mut a1 = GestureAction::default();
        a1.kind = ActionKind::PressKey;
        a1.key = KeyCode::MediaPlayPause;
        bindings.insert(Gesture::Click1.wire_token().to_string(), a1);

        let mut a2 = GestureAction::default();
        a2.kind = ActionKind::PressKey;
        a2.key = KeyCode::MediaNext;
        bindings.insert(Gesture::Click2.wire_token().to_string(), a2);

        let mut a3 = GestureAction::default();
        a3.kind = ActionKind::TakeSelfie;
        bindings.insert(Gesture::Click3.wire_token().to_string(), a3);

        let mut a4 = GestureAction::default();
        a4.kind = ActionKind::OpenUrl;
        a4.url = "https://github.com/Vikalp-Sharma/MexDex".to_string();
        bindings.insert(Gesture::Click4.wire_token().to_string(), a4);

        let mut a5 = GestureAction::default();
        a5.kind = ActionKind::PressKeyMultiple;
        a5.key = KeyCode::VolumeUp;
        a5.repeat_count = 3;
        a5.repeat_delay_ms = 50;
        bindings.insert(Gesture::Click5.wire_token().to_string(), a5);

        let mut ah = GestureAction::default();
        ah.kind = ActionKind::KeyShortcut;
        ah.ctrl = true;
        ah.shift = true;
        ah.key = KeyCode::T;
        bindings.insert(Gesture::Hold.wire_token().to_string(), ah);

        let mut ach = GestureAction::default();
        ach.kind = ActionKind::OpenApp;
        ach.app_target = if cfg!(windows) {
            "notepad.exe".to_string()
        } else if cfg!(target_os = "android") {
            "com.android.camera2".to_string()
        } else {
            "firefox".to_string()
        };
        bindings.insert(Gesture::ClickHold.wire_token().to_string(), ach);

        let mut a2ch = GestureAction::default();
        a2ch.kind = ActionKind::PressKey;
        a2ch.key = KeyCode::VolumeMute;
        bindings.insert(Gesture::TwoClickHold.wire_token().to_string(), a2ch);

        Self {
            name: "Default Deck".to_string(),
            bindings,
        }
    }

    pub fn get(&self, g: Gesture) -> GestureAction {
        self.bindings
            .get(g.wire_token())
            .cloned()
            .unwrap_or_default()
    }

    pub fn set(&mut self, g: Gesture, action: GestureAction) {
        self.bindings.insert(g.wire_token().to_string(), action);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MexDexConfig {
    pub active_profile: usize,
    pub serial_port: String,
    pub baud_rate: u32,
    pub auto_connect: bool,
    pub profiles: Vec<Profile>,
}

impl Default for MexDexConfig {
    fn default() -> Self {
        Self {
            active_profile: 0,
            serial_port: String::new(),
            baud_rate: 115_200,
            auto_connect: true,
            profiles: vec![Profile::default_deck()],
        }
    }
}

impl MexDexConfig {
    pub fn current_profile(&self) -> &Profile {
        self.profiles
            .get(self.active_profile)
            .unwrap_or(&self.profiles[0])
    }

    pub fn current_profile_mut(&mut self) -> &mut Profile {
        if self.profiles.is_empty() {
            self.profiles.push(Profile::default_deck());
        }
        if self.active_profile >= self.profiles.len() {
            self.active_profile = 0;
        }
        &mut self.profiles[self.active_profile]
    }

    pub fn default_config_path() -> PathBuf {
        #[cfg(target_os = "windows")]
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("MexDex").join("config.json");
        }
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("mexdex").join("config.json");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("mexdex").join("config.json");
        }
        PathBuf::from("mexdex_config.json")
    }

    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str::<MexDexConfig>(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
            }
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
    }
}

/// Ensures user-entered URLs have an explicit scheme (`https://` by default).
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".to_string());
    }
    if trimmed.contains("://") || trimmed.starts_with("mailto:") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("https://{trimmed}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_preserves_all_bindings() {
        let mut cfg = MexDexConfig::default();
        let mut macro_action = GestureAction::default();
        macro_action.kind = ActionKind::MacroSequence;
        macro_action.macro_steps = vec![
            MacroStep::KeyShortcut {
                ctrl: true,
                shift: false,
                alt: false,
                super_key: false,
                key: KeyCode::C,
            },
            MacroStep::WaitMs { ms: 50 },
            MacroStep::PressKeyMultiple {
                key: KeyCode::V,
                count: 4,
                delay_ms: 25,
            },
        ];
        cfg.current_profile_mut().set(Gesture::Hold, macro_action.clone());

        let tmp = std::env::temp_dir().join("mexdex_test_cfg.json");
        cfg.save(&tmp).expect("save");
        let loaded = MexDexConfig::load_or_default(&tmp);
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.current_profile().get(Gesture::Hold), macro_action);
        assert_eq!(loaded.baud_rate, 115_200);
    }

    #[test]
    fn url_normalization_adds_https_when_missing() {
        assert_eq!(normalize_url("github.com").unwrap(), "https://github.com");
        assert_eq!(
            normalize_url("http://127.0.0.1:8760").unwrap(),
            "http://127.0.0.1:8760"
        );
        assert!(normalize_url("   ").is_err());
    }
}
