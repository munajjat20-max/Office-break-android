#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use android_activity::AndroidApp;
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jint, jlong};
use jni::{JNIEnv, JavaVM};

pub const APP_DOC_BREAK: i32 = 0;
pub const APP_ECLIPSE_BREAK: i32 = 1;
pub const APP_SLIDE_BREAK: i32 = 2;

#[derive(Debug)]
pub enum NativeBridgeEvent {
    FileOpened {
        app_hint: i32,
        req_id: u64,
        name: String,
        bytes: Vec<u8>,
    },
    FileCancelled {
        app_hint: i32,
        req_id: u64,
    },
    SwitchApp(i32),
}

struct AndroidHost {
    vm: JavaVM,
    activity: GlobalRef,
    data_dir: PathBuf,
}

static HOST: OnceLock<AndroidHost> = OnceLock::new();
static EVENT_QUEUE: OnceLock<Mutex<Vec<NativeBridgeEvent>>> = OnceLock::new();

fn queue() -> &'static Mutex<Vec<NativeBridgeEvent>> {
    EVENT_QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn init_android_bridge(app: &AndroidApp) {
    if HOST.get().is_some() {
        return;
    }
    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
    let vm_ptr = app.vm_as_ptr() as *mut jni::sys::JavaVM;
    let activity_ptr = app.activity_as_ptr() as jni::sys::jobject;
    if vm_ptr.is_null() || activity_ptr.is_null() {
        log::error!("OfficeBreak SAF bridge: null JavaVM or Activity pointer");
        return;
    }
    unsafe {
        let vm = match JavaVM::from_raw(vm_ptr) {
            Ok(v) => v,
            Err(err) => {
                log::error!("OfficeBreak SAF bridge: JavaVM::from_raw failed: {err}");
                return;
            }
        };
        let global_activity = {
            let env = match vm.attach_current_thread() {
                Ok(e) => e,
                Err(err) => {
                    log::error!("OfficeBreak SAF bridge: attach_current_thread failed: {err}");
                    return;
                }
            };
            let borrowed = JObject::from_raw(activity_ptr);
            let res = env.new_global_ref(&borrowed);
            std::mem::forget(borrowed);
            match res {
                Ok(g) => g,
                Err(err) => {
                    log::error!("OfficeBreak SAF bridge: new_global_ref failed: {err}");
                    return;
                }
            }
        };
        let _ = HOST.set(AndroidHost {
            vm,
            activity: global_activity,
            data_dir,
        });
    }
}

pub fn internal_data_dir() -> PathBuf {
    HOST.get()
        .map(|h| h.data_dir.clone())
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"))
}

pub fn launch_open_picker(app_hint: i32, purpose: &str, req_id: u64) {
    let Some(host) = HOST.get() else {
        log::warn!("OfficeBreak SAF bridge not initialized for open picker");
        return;
    };
    let Ok(mut env) = host.vm.attach_current_thread() else {
        return;
    };
    let Ok(j_purpose) = env.new_string(purpose) else {
        return;
    };
    let purpose_obj = JObject::from(j_purpose);
    if let Err(err) = env.call_method(
        host.activity.as_obj(),
        "launchOpenPicker",
        "(ILjava/lang/String;J)V",
        &[
            JValue::Int(app_hint),
            JValue::Object(&purpose_obj),
            JValue::Long(req_id as i64),
        ],
    ) {
        log::error!("OfficeBreak SAF bridge: launchOpenPicker JNI error: {err}");
        let _ = env.exception_clear();
    }
}

pub fn launch_save_picker(suggested_name: &str, bytes: &[u8]) -> Result<(), String> {
    let host = HOST
        .get()
        .ok_or_else(|| "Android SAF bridge not initialized".to_string())?;
    let mut env = host
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach failed: {e}"))?;
    let j_name = env
        .new_string(suggested_name)
        .map_err(|e| format!("JNI string failed: {e}"))?;
    let j_bytes = env
        .byte_array_from_slice(bytes)
        .map_err(|e| format!("JNI byte array failed: {e}"))?;
    let name_obj = JObject::from(j_name);
    let bytes_obj = JObject::from(j_bytes);

    env.call_method(
        host.activity.as_obj(),
        "launchSavePicker",
        "(Ljava/lang/String;[B)V",
        &[JValue::Object(&name_obj), JValue::Object(&bytes_obj)],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("launchSavePicker JNI error: {e}")
    })?;
    Ok(())
}

pub fn launch_print_pdf(job_name: &str, pdf_bytes: &[u8]) -> Result<(), String> {
    let host = HOST
        .get()
        .ok_or_else(|| "Android Print bridge not initialized".to_string())?;
    let mut env = host
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach failed: {e}"))?;
    let j_name = env
        .new_string(job_name)
        .map_err(|e| format!("JNI string failed: {e}"))?;
    let j_bytes = env
        .byte_array_from_slice(pdf_bytes)
        .map_err(|e| format!("JNI byte array failed: {e}"))?;
    let name_obj = JObject::from(j_name);
    let bytes_obj = JObject::from(j_bytes);

    env.call_method(
        host.activity.as_obj(),
        "printPdfBytes",
        "(Ljava/lang/String;[B)V",
        &[JValue::Object(&name_obj), JValue::Object(&bytes_obj)],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("printPdfBytes JNI error: {e}")
    })?;
    Ok(())
}

pub fn open_external_url(url: &str) {
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else {
        return;
    };
    let Ok(j_url) = env.new_string(url) else {
        return;
    };
    let url_obj = JObject::from(j_url);
    let _ = env.call_method(
        host.activity.as_obj(),
        "openExternalUrl",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&url_obj)],
    );
    let _ = env.exception_clear();
}

pub fn drain_events() -> Vec<NativeBridgeEvent> {
    match queue().lock() {
        Ok(mut guard) => std::mem::take(&mut *guard),
        Err(_) => Vec::new(),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnFileOpened<
    'local,
>(
    mut env: JNIEnv<'local>,
    _this: JClass<'local>,
    app_hint: jint,
    req_id: jlong,
    name: JString<'local>,
    bytes: JByteArray<'local>,
) {
    let file_name: String = match env.get_string(&name) {
        Ok(s) => s.into(),
        Err(_) => "Document".to_string(),
    };
    let file_bytes: Vec<u8> = match env.convert_byte_array(&bytes) {
        Ok(b) => b,
        Err(err) => {
            log::error!("nativeOnFileOpened: convert_byte_array failed: {err}");
            return;
        }
    };
    if let Ok(mut q) = queue().lock() {
        q.push(NativeBridgeEvent::FileOpened {
            app_hint,
            req_id: req_id.max(0) as u64,
            name: file_name,
            bytes: file_bytes,
        });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnFileCancelled<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    app_hint: jint,
    req_id: jlong,
) {
    if let Ok(mut q) = queue().lock() {
        q.push(NativeBridgeEvent::FileCancelled {
            app_hint,
            req_id: req_id.max(0) as u64,
        });
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeSwitchApp<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    app_hint: jint,
) {
    if let Ok(mut q) = queue().lock() {
        q.push(NativeBridgeEvent::SwitchApp(app_hint));
    }
}
