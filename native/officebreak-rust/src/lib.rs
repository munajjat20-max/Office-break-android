mod docx;

use docx::{compute_stats, parse_docx_bytes, write_docx_bytes, DocStats, NativeDocModel};
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jstring};
use jni::JNIEnv;
use serde::Serialize;
use std::time::Instant;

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
        backend: "rust-ooxml-poc",
        arch: std::env::consts::ARCH,
    };
    let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
    to_jstring(&mut env, &json)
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
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            ParseResponse {
                ok: true,
                parse_ms: elapsed_ms,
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
