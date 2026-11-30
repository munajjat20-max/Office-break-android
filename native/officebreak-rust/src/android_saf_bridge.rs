#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};

use android_activity::AndroidApp;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jlong, JNI_FALSE, JNI_TRUE};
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
    BackPressed,
    SystemThemeChanged(bool),
    UserFontsChanged,
    AppPaused,
    /// The answer to [`write_to_save_folder`].
    FolderSave {
        req_id: u64,
        status: i32,
        detail: String,
    },
}

struct AndroidHost {
    vm: JavaVM,
    activity: GlobalRef,
    data_dir: PathBuf,
}

static HOST: OnceLock<AndroidHost> = OnceLock::new();
static EVENT_QUEUE: OnceLock<Mutex<Vec<NativeBridgeEvent>>> = OnceLock::new();
static HAS_BACK_TARGET: AtomicBool = AtomicBool::new(false);
static INSET_TOP_DP: AtomicI32 = AtomicI32::new(32);
static INSET_BOTTOM_DP: AtomicI32 = AtomicI32::new(0);
static INSET_IME_DP: AtomicI32 = AtomicI32::new(0);
static SYSTEM_DARK_MODE: AtomicBool = AtomicBool::new(true);
static SCREEN_W_DP: AtomicI32 = AtomicI32::new(0);
static SCREEN_H_DP: AtomicI32 = AtomicI32::new(0);
static WAKE: OnceLock<egui::Context> = OnceLock::new();
/// Name of the folder the user picked for copies; empty when there is none.
static SAVE_FOLDER: Mutex<String> = Mutex::new(String::new());

fn queue() -> &'static Mutex<Vec<NativeBridgeEvent>> {
    EVENT_QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

/// Lets events arriving from Java redraw an otherwise idle interface.
pub fn set_wake_context(ctx: egui::Context) {
    let _ = WAKE.set(ctx);
}

pub fn wake_ui() {
    if let Some(ctx) = WAKE.get() {
        ctx.request_repaint();
    }
}

fn push_event(event: NativeBridgeEvent) {
    if let Ok(mut q) = queue().lock() {
        q.push(event);
    }
    wake_ui();
}

pub fn set_has_back_target(has_target: bool) {
    HAS_BACK_TARGET.store(has_target, Ordering::Relaxed);
}

pub fn inset_top_dp() -> i32 {
    INSET_TOP_DP.load(Ordering::Relaxed).clamp(16, 96)
}

pub fn inset_bottom_dp() -> i32 {
    INSET_BOTTOM_DP.load(Ordering::Relaxed).clamp(0, 96)
}

pub fn system_is_dark() -> bool {
    SYSTEM_DARK_MODE.load(Ordering::Relaxed)
}

pub fn inset_ime_dp() -> i32 {
    INSET_IME_DP.load(Ordering::Relaxed).clamp(0, 600)
}

pub fn screen_size_dp() -> (f32, f32) {
    (
        SCREEN_W_DP.load(Ordering::Relaxed).max(0) as f32,
        SCREEN_H_DP.load(Ordering::Relaxed).max(0) as f32,
    )
}

pub fn is_phone_device() -> bool {
    let (w, h) = screen_size_dp();
    w > 100.0 && h > 100.0 && w.min(h) < 600.0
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
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else { return };
    let Ok(j_purpose) = env.new_string(purpose) else { return };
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
        log::error!("launchOpenPicker JNI error: {err}");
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

pub fn clipboard_get() -> String {
    let Some(host) = HOST.get() else {
        return String::new();
    };
    let Ok(mut env) = host.vm.attach_current_thread() else {
        return String::new();
    };
    match env.call_method(host.activity.as_obj(), "getClipboardText", "()Ljava/lang/String;", &[]) {
        Ok(val) => {
            if let Ok(obj) = val.l() {
                if !obj.is_null() {
                    let jstr = JString::from(obj);
                    let out = env.get_string(&jstr).ok().map(String::from);
                    if let Some(s) = out {
                        return s;
                    }
                }
            }
            String::new()
        }
        Err(_) => {
            let _ = env.exception_clear();
            String::new()
        }
    }
}

pub fn clipboard_set(text: &str) {
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else { return };
    let Ok(j_text) = env.new_string(text) else { return };
    let obj = JObject::from(j_text);
    let _ = env.call_method(
        host.activity.as_obj(),
        "setClipboardText",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&obj)],
    );
    let _ = env.exception_clear();
}

pub fn launch_font_picker() {
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else { return };
    let _ = env.call_method(host.activity.as_obj(), "launchFontPicker", "()V", &[]);
    let _ = env.exception_clear();
}

pub fn user_fonts_dir() -> PathBuf {
    let dir = internal_data_dir().join("user_fonts");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn open_external_url(url: &str) {
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else { return };
    let Ok(j_url) = env.new_string(url) else { return };
    let url_obj = JObject::from(j_url);
    let _ = env.call_method(
        host.activity.as_obj(),
        "openExternalUrl",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&url_obj)],
    );
    let _ = env.exception_clear();
}

pub fn save_folder_name() -> Option<String> {
    SAVE_FOLDER.lock().ok().map(|name| name.clone()).filter(|name| !name.is_empty())
}

fn call_activity(method: &str) {
    let Some(host) = HOST.get() else { return };
    let Ok(mut env) = host.vm.attach_current_thread() else { return };
    if let Err(err) = env.call_method(host.activity.as_obj(), method, "()V", &[]) {
        log::error!("{method} JNI error: {err}");
        let _ = env.exception_clear();
    }
}

pub fn launch_folder_picker() {
    call_activity("launchFolderPicker");
}

pub fn clear_save_folder() {
    call_activity("clearSaveFolder");
}

/// Writes `name` into the save folder. An existing file is replaced only with
/// `overwrite`; the outcome arrives as [`NativeBridgeEvent::FolderSave`].
pub fn write_to_save_folder(req_id: u64, name: &str, bytes: &[u8], overwrite: bool) -> Result<(), String> {
    let host = HOST
        .get()
        .ok_or_else(|| "Android file bridge not initialized".to_string())?;
    let mut env = host
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach failed: {e}"))?;
    let j_name = env
        .new_string(name)
        .map_err(|e| format!("JNI string failed: {e}"))?;
    let j_bytes = env.byte_array_from_slice(bytes).map_err(|e| {
        let _ = env.exception_clear();
        format!("JNI byte array failed: {e}")
    })?;
    let name_obj = JObject::from(j_name);
    let bytes_obj = JObject::from(j_bytes);

    let result = env
        .call_method(
            host.activity.as_obj(),
            "writeToSaveFolder",
            "(JLjava/lang/String;[BZ)V",
            &[
                JValue::Long(req_id as i64),
                JValue::Object(&name_obj),
                JValue::Object(&bytes_obj),
                JValue::Bool(u8::from(overwrite)),
            ],
        )
        .map(|_| ());
    if result.is_err() {
        let _ = env.exception_clear();
    }
    // This thread stays attached to Java, so free the document copy here.
    let _ = env.delete_local_ref(name_obj);
    let _ = env.delete_local_ref(bytes_obj);
    result.map_err(|e| format!("writeToSaveFolder JNI error: {e}"))
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnSaveFolderChanged<
    'local,
>(
    mut env: JNIEnv<'local>,
    _this: JClass<'local>,
    name: JString<'local>,
) {
    let folder: String = env.get_string(&name).map(String::from).unwrap_or_default();
    if let Ok(mut current) = SAVE_FOLDER.lock() {
        *current = folder;
    }
    wake_ui();
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnFolderSave<
    'local,
>(
    mut env: JNIEnv<'local>,
    _this: JClass<'local>,
    req_id: jlong,
    status: jint,
    detail: JString<'local>,
) {
    let detail: String = env.get_string(&detail).map(String::from).unwrap_or_default();
    push_event(NativeBridgeEvent::FolderSave {
        req_id: req_id.max(0) as u64,
        status,
        detail,
    });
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
    path: JString<'local>,
) {
    let file_name: String = match env.get_string(&name) {
        Ok(s) => s.into(),
        Err(_) => "Document".to_string(),
    };
    let staged: String = match env.get_string(&path) {
        Ok(s) => s.into(),
        Err(err) => {
            log::error!("nativeOnFileOpened: unreadable path: {err}");
            return;
        }
    };
    // The Activity streamed the file into the app cache; it is read once here.
    let read = std::fs::read(&staged);
    let _ = std::fs::remove_file(&staged);
    match read {
        Ok(bytes) => push_event(NativeBridgeEvent::FileOpened {
            app_hint,
            req_id: req_id.max(0) as u64,
            name: file_name,
            bytes,
        }),
        Err(err) => {
            log::error!("nativeOnFileOpened: read failed: {err}");
            push_event(NativeBridgeEvent::FileCancelled {
                app_hint,
                req_id: req_id.max(0) as u64,
            });
        }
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
    push_event(NativeBridgeEvent::FileCancelled {
        app_hint,
        req_id: req_id.max(0) as u64,
    });
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeSwitchApp<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    app_hint: jint,
) {
    push_event(NativeBridgeEvent::SwitchApp(app_hint));
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnBackPressed<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
) -> jboolean {
    if HAS_BACK_TARGET.load(Ordering::Relaxed) {
        push_event(NativeBridgeEvent::BackPressed);
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnInsetsChanged<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    top_dp: jint,
    bottom_dp: jint,
    ime_dp: jint,
) {
    INSET_TOP_DP.store(top_dp, Ordering::Relaxed);
    INSET_BOTTOM_DP.store(bottom_dp, Ordering::Relaxed);
    INSET_IME_DP.store(ime_dp, Ordering::Relaxed);
    wake_ui();
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnSystemThemeChanged<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    is_dark: jboolean,
) {
    let dark = is_dark != JNI_FALSE;
    SYSTEM_DARK_MODE.store(dark, Ordering::Relaxed);
    push_event(NativeBridgeEvent::SystemThemeChanged(dark));
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnUserFontsChanged<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
) {
    push_event(NativeBridgeEvent::UserFontsChanged);
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnAppPaused<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
) {
    push_event(NativeBridgeEvent::AppPaused);
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_OfficeBreakActivity_nativeOnScreenMetricsChanged<
    'local,
>(
    _env: JNIEnv<'local>,
    _this: JClass<'local>,
    width_dp: jint,
    height_dp: jint,
) {
    SCREEN_W_DP.store(width_dp.max(0), Ordering::Relaxed);
    SCREEN_H_DP.store(height_dp.max(0), Ordering::Relaxed);
}

pub fn launch_share_file(display_name: &str, mime_type: &str, bytes: &[u8]) -> Result<(), String> {
    let host = HOST
        .get()
        .ok_or_else(|| "Android Share bridge not initialized".to_string())?;
    let mut env = host
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach failed: {e}"))?;
    let j_name = env
        .new_string(display_name)
        .map_err(|e| format!("JNI string failed: {e}"))?;
    let j_mime = env
        .new_string(mime_type)
        .map_err(|e| format!("JNI string failed: {e}"))?;
    let j_bytes = env
        .byte_array_from_slice(bytes)
        .map_err(|e| format!("JNI byte array failed: {e}"))?;
    let name_obj = JObject::from(j_name);
    let mime_obj = JObject::from(j_mime);
    let bytes_obj = JObject::from(j_bytes);

    env.call_method(
        host.activity.as_obj(),
        "shareFileBytes",
        "(Ljava/lang/String;Ljava/lang/String;[B)V",
        &[
            JValue::Object(&name_obj),
            JValue::Object(&mime_obj),
            JValue::Object(&bytes_obj),
        ],
    )
    .map_err(|e| {
        let _ = env.exception_clear();
        format!("shareFileBytes JNI error: {e}")
    })?;
    Ok(())
}
