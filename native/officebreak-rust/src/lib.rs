mod docx;
mod gridcraft_bridge;
mod pptx;
mod wordcraft_bridge;
mod xlsx;

use docx::{compute_stats, parse_docx_bytes, write_docx_bytes, DocStats, NativeDocModel};
use gridcraft_bridge::{gc_execute, gc_open, gc_save};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jstring};
use jni::JNIEnv;
use pptx::{parse_pptx_bytes, write_pptx_bytes, NativeDeckModel};
use serde::Serialize;
use std::time::Instant;
use wordcraft_bridge::{wc_execute, wc_open, wc_render_page_png, wc_save};
use xlsx::{compute_sheet_stats, parse_xlsx_bytes, write_xlsx_bytes, NativeSheetModel, SheetStats};

#[derive(Serialize)]
struct EngineInfo {
    engine: &'static str,
    version: &'static str,
    backend: &'static str,
    arch: &'static str,
}

#[derive(Serialize)]
struct ParseResponse {
    ok: bool,
    parse_ms: f64,
    doc: Option<NativeDocModel>,
    stats: Option<DocStats>,
    error: Option<String>,
}

#[derive(Serialize)]
struct XlsxParseResponse {
    ok: bool,
    parse_ms: f64,
    sheet: Option<NativeSheetModel>,
    stats: Option<SheetStats>,
    error: Option<String>,
}

#[derive(Serialize)]
struct PptxParseResponse {
    ok: bool,
    parse_ms: f64,
    deck: Option<NativeDeckModel>,
    slide_count: usize,
    error: Option<String>,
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
        backend: "wordcraft-0.18.1+gridcraft-0.19.1",
        arch: std::env::consts::ARCH,
    };
    let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
    to_jstring(&mut env, &json)
}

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
    let cmd_str: String = env
        .get_string(&cmd)
        .map(|s| s.into())
        .unwrap_or_default();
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

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeParseDocx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let start = Instant::now();
    let bytes = match env.convert_byte_array(&input) {
        Ok(b) => b,
        Err(e) => {
            let resp = ParseResponse {
                ok: false,
                parse_ms: 0.0,
                doc: None,
                stats: None,
                error: Some(format!("JNI byte array read failed: {}", e)),
            };
            let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
            return to_jstring(&mut env, &json);
        }
    };

    let resp = match parse_docx_bytes(&bytes) {
        Ok(doc) => {
            let stats = compute_stats(&doc);
            ParseResponse {
                ok: true,
                parse_ms: start.elapsed().as_secs_f64() * 1000.0,
                doc: Some(doc),
                stats: Some(stats),
                error: None,
            }
        }
        Err(err) => ParseResponse {
            ok: false,
            parse_ms: start.elapsed().as_secs_f64() * 1000.0,
            doc: None,
            stats: None,
            error: Some(err),
        },
    };

    let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeBuildDocx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jbyteArray {
    let json_str: String = match env.get_string(&doc_json) {
        Ok(s) => s.into(),
        Err(_) => {
            return env
                .byte_array_from_slice(&[])
                .map(|a| a.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let bytes = match serde_json::from_str::<NativeDocModel>(&json_str)
        .map_err(|e| e.to_string())
        .and_then(|doc| write_docx_bytes(&doc))
    {
        Ok(out) => out,
        Err(_) => Vec::new(),
    };

    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeComputeStats<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jstring {
    let json_str: String = match env.get_string(&doc_json) {
        Ok(s) => s.into(),
        Err(_) => return to_jstring(&mut env, "{\"paragraphs\":0,\"words\":0,\"chars\":0}"),
    };

    let stats = match serde_json::from_str::<NativeDocModel>(&json_str) {
        Ok(doc) => compute_stats(&doc),
        Err(_) => DocStats {
            paragraphs: 0,
            words: 0,
            chars: 0,
        },
    };

    let json = serde_json::to_string(&stats)
        .unwrap_or_else(|_| "{\"paragraphs\":0,\"words\":0,\"chars\":0}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeParseXlsx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let start = Instant::now();
    let bytes = match env.convert_byte_array(&input) {
        Ok(b) => b,
        Err(e) => {
            let resp = XlsxParseResponse {
                ok: false,
                parse_ms: 0.0,
                sheet: None,
                stats: None,
                error: Some(format!("JNI read failed: {}", e)),
            };
            let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
            return to_jstring(&mut env, &json);
        }
    };

    let resp = match parse_xlsx_bytes(&bytes) {
        Ok(sheet) => {
            let stats = compute_sheet_stats(&sheet);
            XlsxParseResponse {
                ok: true,
                parse_ms: start.elapsed().as_secs_f64() * 1000.0,
                sheet: Some(sheet),
                stats: Some(stats),
                error: None,
            }
        }
        Err(err) => XlsxParseResponse {
            ok: false,
            parse_ms: start.elapsed().as_secs_f64() * 1000.0,
            sheet: None,
            stats: None,
            error: Some(err),
        },
    };
    let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeBuildXlsx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    sheet_json: JString<'local>,
) -> jbyteArray {
    let json_str: String = match env.get_string(&sheet_json) {
        Ok(s) => s.into(),
        Err(_) => {
            return env
                .byte_array_from_slice(&[])
                .map(|a| a.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let bytes = match serde_json::from_str::<NativeSheetModel>(&json_str)
        .map_err(|e| e.to_string())
        .and_then(|s| write_xlsx_bytes(&s))
    {
        Ok(out) => out,
        Err(_) => Vec::new(),
    };

    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeParsePptx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    input: JByteArray<'local>,
) -> jstring {
    let start = Instant::now();
    let bytes = match env.convert_byte_array(&input) {
        Ok(b) => b,
        Err(e) => {
            let resp = PptxParseResponse {
                ok: false,
                parse_ms: 0.0,
                deck: None,
                slide_count: 0,
                error: Some(format!("JNI read failed: {}", e)),
            };
            let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
            return to_jstring(&mut env, &json);
        }
    };

    let resp = match parse_pptx_bytes(&bytes) {
        Ok(deck) => {
            let count = deck.slides.len();
            PptxParseResponse {
                ok: true,
                parse_ms: start.elapsed().as_secs_f64() * 1000.0,
                deck: Some(deck),
                slide_count: count,
                error: None,
            }
        }
        Err(err) => PptxParseResponse {
            ok: false,
            parse_ms: start.elapsed().as_secs_f64() * 1000.0,
            deck: None,
            slide_count: 0,
            error: Some(err),
        },
    };
    let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    to_jstring(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_com_storytold_officebreak_nativeui_rust_NativeRustBridge_nativeBuildPptx<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    deck_json: JString<'local>,
) -> jbyteArray {
    let json_str: String = match env.get_string(&deck_json) {
        Ok(s) => s.into(),
        Err(_) => {
            return env
                .byte_array_from_slice(&[])
                .map(|a| a.into_raw())
                .unwrap_or(std::ptr::null_mut());
        }
    };

    let bytes = match serde_json::from_str::<NativeDeckModel>(&json_str)
        .map_err(|e| e.to_string())
        .and_then(|d| write_pptx_bytes(&d))
    {
        Ok(out) => out,
        Err(_) => Vec::new(),
    };

    env.byte_array_from_slice(&bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
