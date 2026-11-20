use serde::Serialize;
use serde_json::Value;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;
use wordcraft_doc::Document;
use wordcraft_engine::Session;
use wordcraft_render::{render_page, RenderOptions};

static WORD_SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Debug, Clone, Serialize)]
pub struct WordSnapshot {
    pub ok: bool,
    pub engine: &'static str,
    pub parse_ms: f64,
    pub page_count: usize,
    pub word_count: usize,
    pub char_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub plain_text: String,
    pub error: Option<String>,
}

fn error_snapshot(err: String, elapsed_ms: f64) -> WordSnapshot {
    WordSnapshot {
        ok: false,
        engine: "wordcraft-0.18.1",
        parse_ms: elapsed_ms,
        page_count: 1,
        word_count: 0,
        char_count: 0,
        can_undo: false,
        can_redo: false,
        plain_text: String::new(),
        error: Some(err),
    }
}

fn build_snapshot(session: &mut Session, elapsed_ms: f64) -> WordSnapshot {
    let layout = session.layout();
    let page_count = layout.pages.len().max(1);
    let word_count = session.word_count();
    let plain_text = session.counted_text();
    let char_count = plain_text.chars().count();
    WordSnapshot {
        ok: true,
        engine: "wordcraft-0.18.1",
        parse_ms: elapsed_ms,
        page_count,
        word_count,
        char_count,
        can_undo: session.can_undo(),
        can_redo: session.can_redo(),
        plain_text,
        error: None,
    }
}

pub fn wc_list_commands_json() -> String {
    let val = wordcraft_engine::cmd::registry().describe();
    serde_json::to_string(&val).unwrap_or_else(|_| "[]".to_string())
}

pub fn wc_open(name: &str, bytes: &[u8]) -> WordSnapshot {
    let start = Instant::now();
    let doc = if bytes.is_empty() {
        Document::new()
    } else {
        match wordcraft_engine::io::open_bytes(name, bytes) {
            Ok(d) => d,
            Err(e) => {
                return error_snapshot(
                    format!("WordCraft open failed: {}", e),
                    start.elapsed().as_secs_f64() * 1000.0,
                );
            }
        }
    };

    let mut session = Session::new(doc);
    let _ = session.run("caret.docEnd", &serde_json::json!({}));
    let snap = build_snapshot(&mut session, start.elapsed().as_secs_f64() * 1000.0);
    if let Ok(mut guard) = WORD_SESSION.lock() {
        *guard = Some(session);
    }
    snap
}

pub fn wc_execute(cmd: &str, params_json: &str) -> WordSnapshot {
    let start = Instant::now();
    let params: Value = serde_json::from_str(params_json).unwrap_or_else(|_| serde_json::json!({}));

    let mut guard = match WORD_SESSION.lock() {
        Ok(g) => g,
        Err(_) => {
            return error_snapshot(
                "WordCraft session lock poisoned".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return error_snapshot(
                "No WordCraft document open".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };

    if let Err(e) = session.run(cmd, &params) {
        let mut snap = build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0);
        snap.ok = false;
        snap.error = Some(format!("{:?}", e));
        return snap;
    }

    build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0)
}

pub fn wc_render_page_png(page_index: usize, scale: f32, dark_mode: bool) -> Result<Vec<u8>, String> {
    let mut guard = WORD_SESSION
        .lock()
        .map_err(|_| "WordCraft session lock poisoned".to_string())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "No WordCraft document open".to_string())?;
    let layout = session.layout();
    if layout.pages.is_empty() {
        return Err("Document has 0 pages".to_string());
    }
    let idx = page_index.min(layout.pages.len() - 1);
    let page = &layout.pages[idx];
    let mut opts = RenderOptions::default();
    opts.dark = dark_mode;
    let clamped_scale = if scale.is_finite() {
        scale.clamp(0.5, 3.0)
    } else {
        1.5
    };
    let rendered = render_page(&session.doc, page, clamped_scale, &opts);
    Ok(rendered.to_png())
}

pub fn wc_save(name: &str) -> Result<Vec<u8>, String> {
    let guard = WORD_SESSION
        .lock()
        .map_err(|_| "WordCraft session lock poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "No WordCraft document open".to_string())?;
    let save_name = if name.trim().is_empty() {
        "Document.docx"
    } else {
        name
    };
    wordcraft_engine::io::save_bytes(save_name, &session.doc)
}
