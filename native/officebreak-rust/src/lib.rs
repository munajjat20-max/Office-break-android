mod deckcraft_bridge;
mod gridcraft_bridge;
mod wordcraft_bridge;

use deckcraft_bridge::{dc_execute, dc_list_commands_json, dc_open, dc_render_slide_png, dc_save};
use gridcraft_bridge::{gc_execute, gc_list_commands_json, gc_open, gc_save};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jstring};
use jni::JNIEnv;
use serde::Serialize;
use wordcraft_bridge::{wc_execute, wc_list_commands_json, wc_open, wc_render_page_png, wc_save};

#[derive(Serialize)]
struct EngineInfo {
    engine: &'static str,
    version: &'static str,
    backend: &'static str,
    arch: &'static str,
}

fn to_jstring(env: &mut JNIEnv, text: &str) -> jstring {
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeGetEngineInfo<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let info = EngineInfo {
        engine: "officebreak_native",
        version: "2.6.6",
        backend: "wordcraft-0.18.1+gridcraft-0.19.1+deckcraft-0.18.1",
        arch: std::env::consts::ARCH,
    };
    let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeWcListCommands<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let json = wc_list_commands_json();
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeGcListCommands<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let json = gc_list_commands_json();
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeDcListCommands<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    let json = dc_list_commands_json();
    to_jstring(&mut env, &json)
}

// --- WordCraft v0.18.1 ---

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeWcOpen<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Document.docx".to_string());
    let bytes = env.convert_byte_array(&input).unwrap_or_default();
    let snap = wc_open(&file_name, &bytes);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeWcExecute<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    cmd: JString<'local>,
    params_json: JString<'local>,
) -> jstring {
    let cmd_str: String = env.get_string(&cmd).map(|s| s.into()).unwrap_or_default();
    let params_str: String = env
        .get_string(&params_json)
        .map(|s| s.into())
        .unwrap_or_else(|_| "{}".to_string());
    let snap = wc_execute(&cmd_str, &params_str);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeWcRenderPagePng<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    page_index: jint,
    scale: jfloat,
    dark_mode: jboolean,
) -> jbyteArray {
    let idx = if page_index < 0 { 0 } else { page_index as usize };
    let bytes = wc_render_page_png(idx, scale, dark_mode != 0).unwrap_or_default();
    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeWcSave<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jbyteArray {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Document.docx".to_string());
    let bytes = wc_save(&file_name).unwrap_or_default();
    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

// --- GridCraft v0.19.1 ---

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeGcOpen<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Spreadsheet.xlsx".to_string());
    let bytes = env.convert_byte_array(&input).unwrap_or_default();
    let snap = gc_open(&file_name, &bytes);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeGcExecute<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    cmd: JString<'local>,
    params_json: JString<'local>,
) -> jstring {
    let cmd_str: String = env.get_string(&cmd).map(|s| s.into()).unwrap_or_default();
    let params_str: String = env
        .get_string(&params_json)
        .map(|s| s.into())
        .unwrap_or_else(|_| "{}".to_string());
    let snap = gc_execute(&cmd_str, &params_str);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeGcSave<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jbyteArray {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Spreadsheet.xlsx".to_string());
    let bytes = gc_save(&file_name).unwrap_or_default();
    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

// --- DeckCraft v0.18.1 ---

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeDcOpen<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Presentation.pptx".to_string());
    let bytes = env.convert_byte_array(&input).unwrap_or_default();
    let snap = dc_open(&file_name, &bytes);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeDcExecute<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    cmd: JString<'local>,
    params_json: JString<'local>,
) -> jstring {
    let cmd_str: String = env.get_string(&cmd).map(|s| s.into()).unwrap_or_default();
    let params_str: String = env
        .get_string(&params_json)
        .map(|s| s.into())
        .unwrap_or_else(|_| "{}".to_string());
    let snap = dc_execute(&cmd_str, &params_str);
    let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeDcRenderSlidePng<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    slide_index: jint,
    target_width: jfloat,
) -> jbyteArray {
    let idx = if slide_index < 0 { 0 } else { slide_index as usize };
    let bytes = dc_render_slide_png(idx, target_width as f64).unwrap_or_default();
    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeDcSave<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    name: JString<'local>,
) -> jbyteArray {
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "Presentation.pptx".to_string());
    let bytes = dc_save(&file_name).unwrap_or_default();
    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
