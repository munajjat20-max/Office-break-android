use gridcraft_engine::{DocState, Session, Trust};
use serde::Serialize;
use serde_json::Value;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

static GRID_SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Debug, Clone, Serialize)]
pub struct GridCellDto {
    pub r: u32,
    pub c: u32,
    pub display: String,
    pub edit: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GridSnapshot {
    pub ok: bool,
    pub engine: &'static str,
    pub parse_ms: f64,
    pub sheet_names: Vec<String>,
    pub active_sheet: usize,
    pub row_count: u32,
    pub col_count: u32,
    pub can_undo: bool,
    pub can_redo: bool,
    pub cells: Vec<GridCellDto>,
    pub error: Option<String>,
}

#[derive(Serialize)]
struct CmdItem {
    id: &'static str,
    label: &'static str,
    params: &'static str,
}

pub fn gc_list_commands_json() -> String {
    let list: Vec<CmdItem> = gridcraft_engine::command_specs()
        .iter()
        .map(|s| CmdItem {
            id: s.id,
            label: s.label,
            params: s.params,
        })
        .collect();
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
}

fn error_snapshot(err: String, elapsed_ms: f64) -> GridSnapshot {
    GridSnapshot {
        ok: false,
        engine: "gridcraft-0.19.1",
        parse_ms: elapsed_ms,
        sheet_names: vec!["Sheet1".to_string()],
        active_sheet: 0,
        row_count: 24,
        col_count: 10,
        can_undo: false,
        can_redo: false,
        cells: Vec::new(),
        error: Some(err),
    }
}

fn build_snapshot(session: &Session, elapsed_ms: f64) -> GridSnapshot {
    let doc = match session.doc() {
        Ok(d) => d,
        Err(e) => return error_snapshot(e.to_string(), elapsed_ms),
    };
    let wb = &doc.wb;
    let sheet_names: Vec<String> = wb.sheets.iter().map(|s| s.name.clone()).collect();
    let active_sheet = wb.active_sheet();
    let sh = match wb.sheet(active_sheet) {
        Some(s) => s,
        None => return error_snapshot("Active sheet missing".to_string(), elapsed_ms),
    };

    let mut max_r = 24u32;
    let mut max_c = 10u32;
    if let Some(used) = sh.used_range() {
        max_r = max_r.max(used.end.row.saturating_add(6)).min(500);
        max_c = max_c.max(used.end.col.saturating_add(4)).min(52);
    }

    let mut cells = Vec::new();
    for (coord, _cell) in sh.cells.iter() {
        if coord.row >= 500 || coord.col >= 52 {
            continue;
        }
        let display = gridcraft_engine::display::cell_text(wb, sh, coord);
        let edit = gridcraft_engine::display::edit_text(wb, sh, coord);
        let style = wb.styles.get(sh.style_id(coord));
        let bold = style.font.bold;
        let italic = style.font.italic;
        if !display.is_empty() || !edit.is_empty() || bold || italic {
            cells.push(GridCellDto {
                r: coord.row,
                c: coord.col,
                display,
                edit,
                bold,
                italic,
            });
        }
        if cells.len() >= 10_000 {
            break;
        }
    }

    GridSnapshot {
        ok: true,
        engine: "gridcraft-0.19.1",
        parse_ms: elapsed_ms,
        sheet_names,
        active_sheet,
        row_count: max_r,
        col_count: max_c,
        can_undo: !doc.undo.is_empty(),
        can_redo: !doc.redo.is_empty(),
        cells,
        error: None,
    }
}

pub fn gc_open(name: &str, bytes: &[u8]) -> GridSnapshot {
    let start = Instant::now();
    let mut session = Session::new();

    if bytes.is_empty() {
        session.new_workbook();
    } else {
        match gridcraft_engine::io::open_bytes(name, bytes) {
            Ok((wb, _warnings)) => {
                let doc = DocState::new(wb, Some(name.to_string()), name.to_string(), Trust::FromFile);
                session.add_document(doc);
            }
            Err(e) => {
                return error_snapshot(
                    format!("GridCraft open failed: {}", e),
                    start.elapsed().as_secs_f64() * 1000.0,
                );
            }
        }
    }

    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let snap = build_snapshot(&session, elapsed_ms);
    if let Ok(mut guard) = GRID_SESSION.lock() {
        *guard = Some(session);
    }
    snap
}

pub fn gc_execute(cmd: &str, params_json: &str) -> GridSnapshot {
    let start = Instant::now();
    let params: Value = serde_json::from_str(params_json).unwrap_or_else(|_| serde_json::json!({}));

    let mut guard = match GRID_SESSION.lock() {
        Ok(g) => g,
        Err(_) => {
            return error_snapshot(
                "Session lock poisoned".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };
    let session = match guard.as_mut() {
        Some(s) => s,
        None => {
            return error_snapshot(
                "No GridCraft workbook open".to_string(),
                start.elapsed().as_secs_f64() * 1000.0,
            )
        }
    };

    if let Err(e) = session.execute(cmd, params) {
        let mut snap = build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0);
        snap.ok = false;
        snap.error = Some(e.to_string());
        return snap;
    }

    build_snapshot(session, start.elapsed().as_secs_f64() * 1000.0)
}

pub fn gc_save(name: &str) -> Result<Vec<u8>, String> {
    let guard = GRID_SESSION
        .lock()
        .map_err(|_| "Session lock poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "No GridCraft workbook open".to_string())?;
    let doc = session.doc().map_err(|e| e.to_string())?;
    let save_name = if name.trim().is_empty() {
        "Spreadsheet.xlsx"
    } else {
        name
    };
    gridcraft_engine::io::save_bytes(&doc.wb, save_name).map_err(|e| e.to_string())
}
