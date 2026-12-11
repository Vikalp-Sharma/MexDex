// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Cross-platform action execution trait + unified macro/repeat dispatcher.

use crate::config::{normalize_url, ActionKind, GestureAction, MacroStep};
use crate::keys::{KeyCode, Modifier};
use std::thread;
use std::time::Duration;

/// Platform backend implemented for Linux, Windows, Android, and tests.
pub trait ActionBackend: Send + Sync {
    fn open_url(&self, url: &str) -> Result<String, String>;
    fn open_app(&self, target: &str, args: &str) -> Result<String, String>;
    fn take_selfie(&self, save_dir: &str, open_after: bool) -> Result<String, String>;
    fn press_key(&self, key: KeyCode) -> Result<String, String>;
    fn key_shortcut(&self, modifiers: &[Modifier], key: KeyCode) -> Result<String, String>;
    fn type_text(&self, text: &str) -> Result<String, String>;
    fn run_command(&self, command: &str) -> Result<String, String>;
}

/// Executes any [`GestureAction`] (including repeats and multi-step macros) using `backend`.
pub fn execute_action(backend: &dyn ActionBackend, action: &GestureAction) -> Result<String, String> {
    match action.kind {
        ActionKind::None => Ok("No action configured".to_string()),
        ActionKind::OpenUrl => {
            let normalized = normalize_url(&action.url)?;
            backend.open_url(&normalized)
        }
        ActionKind::OpenApp => {
            let target = action.app_target.trim();
            if target.is_empty() {
                return Err("Application name/path is empty".to_string());
            }
            backend.open_app(target, action.app_args.trim())
        }
        ActionKind::TakeSelfie => backend.take_selfie(action.selfie_dir.trim(), action.selfie_open_after),
        ActionKind::KeyShortcut => {
            let mods = action.modifiers();
            backend.key_shortcut(&mods, action.key)
        }
        ActionKind::PressKey => backend.press_key(action.key),
        ActionKind::PressKeyMultiple => execute_repeat_key(
            backend,
            action.key,
            action.repeat_count,
            action.repeat_delay_ms,
        ),
        ActionKind::TypeText => {
            if action.text.is_empty() {
                return Err("Text to type is empty".to_string());
            }
            backend.type_text(&action.text)
        }
        ActionKind::RunCommand => {
            let cmd = action.command.trim();
            if cmd.is_empty() {
                return Err("Shell command is empty".to_string());
            }
            backend.run_command(cmd)
        }
        ActionKind::MacroSequence => execute_macro(backend, &action.macro_steps),
    }
}

fn execute_repeat_key(
    backend: &dyn ActionBackend,
    key: KeyCode,
    count: u32,
    delay_ms: u64,
) -> Result<String, String> {
    let clamped_count = count.clamp(1, 200);
    let clamped_delay = delay_ms.min(5000);
    for i in 0..clamped_count {
        backend.press_key(key)?;
        if i + 1 < clamped_count && clamped_delay > 0 {
            thread::sleep(Duration::from_millis(clamped_delay));
        }
    }
    Ok(format!("Pressed {} × {}", key.label(), clamped_count))
}

fn execute_macro(backend: &dyn ActionBackend, steps: &[MacroStep]) -> Result<String, String> {
    if steps.is_empty() {
        return Err("Macro has no steps".to_string());
    }
    let mut executed = 0usize;
    for step in steps {
        match step {
            MacroStep::PressKey { key } => {
                backend.press_key(*key)?;
            }
            MacroStep::KeyShortcut {
                ctrl,
                shift,
                alt,
                super_key,
                key,
            } => {
                let mut mods = Vec::new();
                if *ctrl {
                    mods.push(Modifier::Ctrl);
                }
                if *shift {
                    mods.push(Modifier::Shift);
                }
                if *alt {
                    mods.push(Modifier::Alt);
                }
                if *super_key {
                    mods.push(Modifier::Super);
                }
                backend.key_shortcut(&mods, *key)?;
            }
            MacroStep::PressKeyMultiple {
                key,
                count,
                delay_ms,
            } => {
                execute_repeat_key(backend, *key, *count, *delay_ms)?;
            }
            MacroStep::TypeText { text } => {
                if !text.is_empty() {
                    backend.type_text(text)?;
                }
            }
            MacroStep::OpenUrl { url } => {
                let u = normalize_url(url)?;
                backend.open_url(&u)?;
            }
            MacroStep::OpenApp { target, args } => {
                backend.open_app(target.trim(), args.trim())?;
            }
            MacroStep::TakeSelfie => {
                backend.take_selfie("", true)?;
            }
            MacroStep::WaitMs { ms } => {
                thread::sleep(Duration::from_millis((*ms).min(15_000)));
            }
        }
        executed += 1;
    }
    Ok(format!("Executed macro ({executed} steps)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockBackend {
        calls: Mutex<Vec<String>>,
    }

    impl MockBackend {
        fn record(&self, s: String) -> Result<String, String> {
            self.calls.lock().unwrap().push(s.clone());
            Ok(s)
        }
    }

    impl ActionBackend for MockBackend {
        fn open_url(&self, url: &str) -> Result<String, String> {
            self.record(format!("url:{url}"))
        }
        fn open_app(&self, target: &str, args: &str) -> Result<String, String> {
            self.record(format!("app:{target}:{args}"))
        }
        fn take_selfie(&self, _dir: &str, open_after: bool) -> Result<String, String> {
            self.record(format!("selfie:{open_after}"))
        }
        fn press_key(&self, key: KeyCode) -> Result<String, String> {
            self.record(format!("key:{}", key.label()))
        }
        fn key_shortcut(&self, mods: &[Modifier], key: KeyCode) -> Result<String, String> {
            let m: Vec<_> = mods.iter().map(|x| x.label()).collect();
            self.record(format!("combo:{}+{}", m.join("+"), key.label()))
        }
        fn type_text(&self, text: &str) -> Result<String, String> {
            self.record(format!("text:{text}"))
        }
        fn run_command(&self, command: &str) -> Result<String, String> {
            self.record(format!("cmd:{command}"))
        }
    }

    #[test]
    fn executes_all_action_kinds_and_macros() {
        let mock = MockBackend::default();

        let mut url_act = GestureAction::default();
        url_act.kind = ActionKind::OpenUrl;
        url_act.url = "example.com".to_string();
        assert!(execute_action(&mock, &url_act).is_ok());

        let mut rep_act = GestureAction::default();
        rep_act.kind = ActionKind::PressKeyMultiple;
        rep_act.key = KeyCode::Space;
        rep_act.repeat_count = 4;
        rep_act.repeat_delay_ms = 0;
        assert!(execute_action(&mock, &rep_act).is_ok());

        let mut macro_act = GestureAction::default();
        macro_act.kind = ActionKind::MacroSequence;
        macro_act.macro_steps = vec![
            MacroStep::KeyShortcut {
                ctrl: true,
                shift: true,
                alt: false,
                super_key: false,
                key: KeyCode::T,
            },
            MacroStep::TypeText {
                text: "hi".to_string(),
            },
            MacroStep::TakeSelfie,
        ];
        assert!(execute_action(&mock, &macro_act).is_ok());

        let calls = mock.calls.lock().unwrap();
        assert_eq!(
            *calls,
            vec![
                "url:https://example.com",
                "key:Space",
                "key:Space",
                "key:Space",
                "key:Space",
                "combo:Ctrl+Shift+T",
                "text:hi",
                "selfie:true",
            ]
        );
    }
}
