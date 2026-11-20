use deckcraft_engine::{render, DocState, Session};
use serde::Serialize;
use serde_json::Value;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

static DECK_SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Debug, Clone, Serialize)]
pub struct DeckSnapshot {
    pub ok: bool,
    pub engine: &'static str,
    pub parse_ms: f64,
    pub slide_count: usize,
    pub active_slide: usize,
    pub error: Option<String>,
}

#[derive(Serialize)]
struct CmdItem {
    id: &'static str,
    label: &'static str,
    params: &'static str,
}

pub fn dc_list_commands_json() -> String {
    let list: Vec<CmdItem> = deckcraft_engine::command_specs()
        .iter()
        .map(|s| CmdItem {
            id: s.id,
            label: s.label,
            params: s.params,
        })
        .collect();
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
}

fn error_snapshot(err: String, elapsed_ms: f64) -> DeckSnapshot {
    DeckSnapshot {
        ok: false,
        engine: "deckcraft-0.18.1",
        parse_ms: elapsed_ms,
        slide_count: 1,
        active_slide: 0,
        error: Some(err),
    }
}

fn build_snapshot(session: &Session, elapsed_ms: f64) -> DeckSnapshot {
    let st = match session.doc() {
        Ok(d) => d,
        Err(e) => return error_snapshot(e.to_string(), elapsed_ms),
    };
    let slide_count = st.doc.slides.len().max(1);
    let active_slide = st.selection.slide.min(slide_count.saturating_sub(1));
    DeckSnapshot {
        ok: true,
        engine: "deckcraft-0.18.1",
        parse_ms: elapsed_ms,
        slide_count,
        active_slide,
        error: None,
    }
}

pub fn dc_open(name: &str, bytes: &[u8]) -> DeckSnapshot {
    let start = Instant::now();
    let session = if bytes.is_empty() {
        Session::with_new()
    } else {
        match deckcraft_pptx::import(bytes) {
            Ok(pres) => {
                let mut s = Session::new();
                s.add_document(DocState::new(pres, Some(name.to_string()), name.to_string()));
                s
            }
            Err(e) => {
                return error_snapshot(
                    format!("DeckCraft open failed: {}", e),
                    start.elapsed().as_secs_f64() * 1000.0,
                );
            }
        }
    };

    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let snap = build_snapshot(&session, elapsed_ms);
    if let Ok(mut guard) = DECK_SESSION.lock() {
        *guard = Some(session);
    }
    snap
}

pub fn dc_execute(cmd: &str, params_json: &str) -> DeckSnapshot {
    let start = Instant::now();
    let params: Value = serde_json::from_str(params_json).unwrap_or_else(|_| serde_json::json!({}));

    let mut guard = match DECK_SESSION.lock() {
        Ok(g) => g,
        Err(_) => {
            return error_snapshot(
                "DeckCraft session lock poisoned".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return error_snapshot(
                "No DeckCraft presentation open".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };

    if let Err(e) = session.execute(cmd, &params) {
        let mut snap = build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0);
        snap.ok = false;
        snap.error = Some(e.to_string());
        return snap;
    }

    build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0)
}

pub fn dc_render_slide_png(slide_index: usize, target_width: f64) -> Result<Vec<u8>, String> {
    let guard = DECK_SESSION
        .lock()
        .map_err(|_| "DeckCraft session lock poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "No DeckCraft presentation open".to_string())?;
    let st = session.doc().map_err(|e| e.to_string())?;
    let doc = &st.doc;
    if doc.slides.is_empty() {
        return Err("Presentation has 0 slides".to_string());
    }
    let idx = slide_index.min(doc.slides.len() - 1);
    let sw = doc.slide_size.width.max(1.0);
    let clamped_w = if target_width.is_finite() {
        target_width.clamp(320.0, 2400.0)
    } else {
        1280.0
    };
    let opts = render::RenderOpts {
        scale: (clamped_w / sw).clamp(0.4, 3.0),
        ..Default::default()
    };
    let img = render::render_slide(doc, idx, &opts);
    Ok(img.to_png_at(render::dpi_for_scale(opts.scale)))
}

pub fn dc_save(name: &str) -> Result<Vec<u8>, String> {
    let guard = DECK_SESSION
        .lock()
        .map_err(|_| "DeckCraft session lock poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "No DeckCraft presentation open".to_string())?;
    let st = session.doc().map_err(|e| e.to_string())?;
    if name.to_lowercase().ends_with(".pdf") {
        deckcraft_pdf::export(&st.doc, &deckcraft_pdf::PdfOptions::default()).map_err(|e| e.to_string())
    } else {
        deckcraft_pptx::export(&st.doc).map_err(|e| e.to_string())
    }
}
