// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! JNI bridge connecting `mexdex-android` Rust core/UI with Android `MexDexActivity`.

use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jbyteArray};
use jni::{AttachGuard, JNIEnv, JavaVM};
use mexdex_core::executor::ActionBackend;
use mexdex_core::keys::{KeyCode, Modifier};
use mexdex_core::protocol::{SerialEvent, SerialLineParser};
use mexdex_ui::UiEvent;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

static JAVA_VM: Mutex<Option<JavaVM>> = Mutex::new(None);
static ACTIVITY_REF: Mutex<Option<GlobalRef>> = Mutex::new(None);
static UI_TX: Mutex<Option<Sender<UiEvent>>> = Mutex::new(None);
static PARSER: Mutex<Option<SerialLineParser>> = Mutex::new(None);

pub fn register_ui_sender(tx: Sender<UiEvent>) {
    *UI_TX.lock().unwrap() = Some(tx);
    *PARSER.lock().unwrap() = Some(SerialLineParser::new());
}

fn send_ui_event(ev: UiEvent) {
    if let Some(tx) = UI_TX.lock().unwrap().as_ref() {
        let _ = tx.send(ev);
    }
}

fn with_activity<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce(&mut JNIEnv, &JObject) -> Result<R, String>,
{
    // Prefer ndk_context when running inside NativeActivity
    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm() as *mut jni::sys::JavaVM;
    let obj_ptr = ctx.context() as jni::sys::jobject;
    if !vm_ptr.is_null() && !obj_ptr.is_null() {
        let vm = unsafe { JavaVM::from_raw(vm_ptr) }.map_err(|e| format!("JavaVM: {e}"))?;
        let mut env: AttachGuard = vm
            .attach_current_thread()
            .map_err(|e| format!("attach thread: {e}"))?;
        let act = unsafe { JObject::from_raw(obj_ptr) };
        let res = f(&mut env, &act);
        std::mem::forget(act);
        return res;
    }

    let guard_vm = JAVA_VM.lock().unwrap();
    let vm = guard_vm
        .as_ref()
        .ok_or_else(|| "Android JavaVM not initialized".to_string())?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("attach thread: {e}"))?;
    let guard_act = ACTIVITY_REF.lock().unwrap();
    let act = guard_act
        .as_ref()
        .ok_or_else(|| "Android Activity reference missing".to_string())?;
    f(&mut env, act.as_obj())
}

pub fn get_files_dir() -> String {
    with_activity(|env, act| {
        let val = env
            .call_method(act, "mexdexGetFilesDir", "()Ljava/lang/String;", &[])
            .map_err(|e| format!("mexdexGetFilesDir: {e}"))?;
        let jstr = JString::from(val.l().map_err(|e| e.to_string())?);
        let s: String = env
            .get_string(&jstr)
            .map_err(|e| e.to_string())?
            .into();
        Ok(s)
    })
    .unwrap_or_else(|_| "/data/local/tmp".to_string())
}

pub fn request_usb_permission() {
    if let Err(e) = with_activity(|env, act| {
        env.call_method(act, "mexdexRequestUsb", "()V", &[])
            .map_err(|e| format!("mexdexRequestUsb: {e}"))?;
        Ok(())
    }) {
        send_ui_event(UiEvent::Log(format!("USB scan error: {e}")));
    }
}

pub fn open_accessibility_settings() {
    if let Err(e) = with_activity(|env, act| {
        env.call_method(act, "mexdexOpenAccessibilitySettings", "()V", &[])
            .map_err(|e| format!("mexdexOpenAccessibilitySettings: {e}"))?;
        Ok(())
    }) {
        send_ui_event(UiEvent::Log(format!("Accessibility settings error: {e}")));
    }
}

#[derive(Default)]
pub struct AndroidBackend;

impl ActionBackend for AndroidBackend {
    fn open_url(&self, url: &str) -> Result<String, String> {
        with_activity(|env, act| {
            let jurl = env.new_string(url).map_err(|e| e.to_string())?;
            let ok = env
                .call_method(
                    act,
                    "mexdexOpenUrl",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&jurl)],
                )
                .map_err(|e| format!("mexdexOpenUrl: {e}"))?
                .z()
                .map_err(|e| e.to_string())?;
            if ok {
                Ok(format!("Opened URL: {url}"))
            } else {
                Err(format!("Failed to open URL: {url}"))
            }
        })
    }

    fn open_app(&self, target: &str, _args: &str) -> Result<String, String> {
        with_activity(|env, act| {
            let jpkg = env.new_string(target).map_err(|e| e.to_string())?;
            let ok = env
                .call_method(
                    act,
                    "mexdexOpenApp",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&jpkg)],
                )
                .map_err(|e| format!("mexdexOpenApp: {e}"))?
                .z()
                .map_err(|e| e.to_string())?;
            if ok {
                Ok(format!("Launched package: {target}"))
            } else {
                Err(format!("App not found / cannot launch: {target}"))
            }
        })
    }

    fn take_selfie(&self, _save_dir: &str, _open_after: bool) -> Result<String, String> {
        with_activity(|env, act| {
            let ok = env
                .call_method(act, "mexdexTakeSelfie", "()Z", &[])
                .map_err(|e| format!("mexdexTakeSelfie: {e}"))?
                .z()
                .map_err(|e| e.to_string())?;
            if ok {
                Ok("Launched front camera selfie capture".to_string())
            } else {
                Err("No camera handler available on device".to_string())
            }
        })
    }

    fn press_key(&self, key: KeyCode) -> Result<String, String> {
        self.key_shortcut(&[], key)
    }

    fn key_shortcut(&self, modifiers: &[Modifier], key: KeyCode) -> Result<String, String> {
        let mut meta = 0i32;
        for m in modifiers {
            meta |= m.android_meta_mask();
        }
        let code = key.android_keycode();
        with_activity(|env, act| {
            let ok = env
                .call_method(
                    act,
                    "mexdexSendKey",
                    "(II)Z",
                    &[JValue::Int(code), JValue::Int(meta)],
                )
                .map_err(|e| format!("mexdexSendKey: {e}"))?
                .z()
                .map_err(|e| e.to_string())?;
            if ok {
                Ok(format!("Dispatched Android key: {}", key.label()))
            } else {
                Err("Enable MexDex Accessibility Service to dispatch key/global shortcuts".to_string())
            }
        })
    }

    fn type_text(&self, text: &str) -> Result<String, String> {
        with_activity(|env, act| {
            let jtxt = env.new_string(text).map_err(|e| e.to_string())?;
            let ok = env
                .call_method(
                    act,
                    "mexdexTypeText",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&jtxt)],
                )
                .map_err(|e| format!("mexdexTypeText: {e}"))?
                .z()
                .map_err(|e| e.to_string())?;
            if ok {
                Ok(format!("Typed {} chars", text.len()))
            } else {
                Err("Enable MexDex Accessibility Service to type text into active fields".to_string())
            }
        })
    }

    fn run_command(&self, _command: &str) -> Result<String, String> {
        Err("Arbitrary shell commands are restricted on Android; use Open App, URL, Keys, or Macro".to_string())
    }
}

#[no_mangle]
pub extern "system" fn Java_com_vikalp_mexdex_MexDexActivity_nativeInitBridge(
    env: JNIEnv,
    activity: JObject,
) {
    if let Ok(vm) = env.get_java_vm() {
        *JAVA_VM.lock().unwrap() = Some(vm);
    }
    if let Ok(global) = env.new_global_ref(activity) {
        *ACTIVITY_REF.lock().unwrap() = Some(global);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_vikalp_mexdex_MexDexActivity_nativeOnConnectionChanged(
    mut env: JNIEnv,
    _cls: JClass,
    connected: jboolean,
    status: JString,
) {
    let text: String = env
        .get_string(&status)
        .map(Into::into)
        .unwrap_or_else(|_| "USB state updated".to_string());
    send_ui_event(UiEvent::ConnectionChanged {
        connected: connected != 0,
        status: text,
    });
}

#[no_mangle]
pub extern "system" fn Java_com_vikalp_mexdex_MexDexActivity_nativeOnSerialBytes(
    env: JNIEnv,
    _cls: JClass,
    data: jbyteArray,
) {
    let arr = unsafe { JByteArray::from_raw(data) };
    let Ok(bytes) = env.convert_byte_array(&arr) else {
        std::mem::forget(arr);
        return;
    };
    std::mem::forget(arr);

    let events = {
        let mut guard = PARSER.lock().unwrap();
        let parser = guard.get_or_insert_with(SerialLineParser::new);
        parser.push_bytes(&bytes)
    };
    for ev in events {
        match ev {
            SerialEvent::Gesture(gesture) => send_ui_event(UiEvent::GestureFired {
                gesture,
                source: "USB".to_string(),
            }),
            SerialEvent::Pong(msg) => send_ui_event(UiEvent::Log(format!("Device: {msg}"))),
            SerialEvent::Unknown(line) => send_ui_event(UiEvent::Log(format!("Serial: {line}"))),
        }
    }
}
