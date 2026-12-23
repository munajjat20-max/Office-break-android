#![cfg(target_os = "android")]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use android_activity::AndroidApp;
use deckcraft_engine::Session as DeckSession;
use deckcraft_ui_egui::{
    ControlRequest as DeckControlRequest, Inbox as DeckInbox, InboxEvent as DeckInboxEvent,
    InboxFile as DeckInboxFile, Services as DeckServices, SlideApp,
};
use egui::{
    Align, Area, Color32, CornerRadius, Event, FontData, FontDefinitions, FontFamily, Id, Key, Layout,
    Margin, Modifiers, MouseWheelSource, MouseWheelUnit, Order, Pos2, RichText, ScrollArea, Stroke,
    TouchPhase, pos2, vec2,
};
use gridcraft_engine::{DocState as GridDocState, Session as GridSession, Trust as GridTrust};
use gridcraft_ui_egui::{Inbox as GridInbox, Services as GridServices, SheetApp};
use serde_json::json;
use wordcraft_doc::Document as WordDocument;
use wordcraft_engine::Session as WordSession;
use wordcraft_ui_egui::{
    ControlRequest as WordControlRequest, FileDialogAnswer, FileDialogRequest,
    Inbox as WordInbox, Services as WordServices, WordApp,
};

use crate::android_saf_bridge::{
    self, NativeBridgeEvent, APP_DOC_BREAK, APP_ECLIPSE_BREAK, APP_SLIDE_BREAK,
};
use crate::molten_gpu;
use crate::molten_silica::{self, Glass, SilicaPalette};
use crate::save_folder::{self, FolderCopies, IntroChoice};
use crate::storage::{self, SnapshotClock};
use crate::unified_home::{
    kind_for_extension, AppThemeChoice, HomeAction, HomeSection, LibraryDoc, SuiteKind, UnifiedHomeState,
};

const MAX_TABS: usize = 6;
const RIBBON_SAFE_Y: f32 = 210.0;

/// Pause in editing after which a changed document gets a recovery snapshot.
const AUTOSAVE_IDLE: Duration = Duration::from_secs(4);
/// Longest time continuous editing can go without a recovery snapshot.
const AUTOSAVE_MAX_WAIT: Duration = Duration::from_secs(30);
/// A staged file must keep the same size this long before it is read.
const EXPORT_SETTLE: Duration = Duration::from_millis(250);
const EXPORT_TIMEOUT: Duration = Duration::from_secs(60);
/// How long an engine file dialog may take over a path the suite asked for.
const CLAIM_WINDOW: Duration = Duration::from_secs(5);

#[derive(Clone)]
enum ExportDelivery {
    SaveToLibrary { tag: String, close_after: bool },
    Recovery,
    SaveToDevice,
    ShareSheet(String),
    PrintPdf,
    VerifyProtection,
}

/// A file an editor is expected to write, and what to do with it afterwards.
/// Every request belongs to exactly one tab.
struct StagedExport {
    path: PathBuf,
    display_name: String,
    delivery: ExportDelivery,
    tab_id: u64,
    created_at: Instant,
    /// The user or the suite asked for this file, so its absence is an error.
    requested: bool,
    /// An engine file dialog or download may still deliver into this path.
    claimable: bool,
    seen: Option<(u64, Instant)>,
}

enum ExportOutcome {
    Ready(StagedExport, Vec<u8>),
    Failed(StagedExport),
}

static LOADED_DOC_FONTS: OnceLock<Mutex<std::collections::HashSet<PathBuf>>> = OnceLock::new();

/// Registers one font file with the document engines, once per path.
fn add_document_font(path: PathBuf, max_bytes: usize, validate: bool) {
    let loaded = LOADED_DOC_FONTS.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    let already = loaded.lock().ok().map(|s| s.contains(&path)).unwrap_or(false);
    if already {
        return;
    }
    let Ok(bytes) = std::fs::read(&path) else { return };
    if bytes.len() > max_bytes || (validate && !storage::looks_like_font(&bytes)) {
        return;
    }
    let _ = wordcraft_fonts::FontDb::global().add_font(bytes.clone());
    let _ = deckcraft_fonts::FontDb::global().add_font(bytes);
    if let Ok(mut s) = loaded.lock() {
        s.insert(path);
    }
}

/// Loads the bundled and user-imported fonts. The spreadsheet engine scans for
/// fonts only when `scan_sheet_fonts` says the files are in place.
fn sync_unified_document_fonts(data_dir: &Path, scan_sheet_fonts: bool) {
    let dirs = [
        data_dir.join(".local/share/fonts"),
        data_dir.join("user_fonts"),
    ];

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.eq_ignore_ascii_case("ttf") || s.eq_ignore_ascii_case("otf"))
                        .unwrap_or(false)
            })
            .collect();
        paths.sort();

        for path in paths {
            add_document_font(path, 48 * 1024 * 1024, true);
        }
    }

    if scan_sheet_fonts {
        gridcraft_ui_egui::fonts::start_scan();
    }
}

/// The system fallback fonts are large, so they load away from the UI thread.
fn spawn_system_font_loading(ctx: egui::Context) {
    std::thread::spawn(move || {
        load_system_fallback_fonts();
        ctx.request_repaint();
    });
}

fn load_system_fallback_fonts() {
    // Load Android OS international fallback fonts (CJK, Arabic, Indic, Thai, Symbols)
    // directly from /system/fonts and /product/fonts so external non-Latin docs never render as tofu boxes (0 MB APK bloat).
    let sys_prefixes = [
        "notosanscjk",
        "notoserifcjk",
        "droidsansfallback",
        "notosanssc",
        "notosanstc",
        "notosansjp",
        "notosanskr",
        "notonaskharabic",
        "notosansarabic",
        "notosansdevanagari",
        "notosanstamil",
        "notosansthai",
        "notosanshebrew",
        "notosanssymbols",
    ];
    for sys_dir in [Path::new("/system/fonts"), Path::new("/product/fonts")] {
        let Ok(entries) = std::fs::read_dir(sys_dir) else { continue };
        let mut sys_paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                if !p.is_file() {
                    return false;
                }
                let ext_ok = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| {
                        e.eq_ignore_ascii_case("ttf")
                            || e.eq_ignore_ascii_case("otf")
                            || e.eq_ignore_ascii_case("ttc")
                    })
                    .unwrap_or(false);
                if !ext_ok {
                    return false;
                }
                let fname = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.to_ascii_lowercase())
                    .unwrap_or_default();
                sys_prefixes.iter().any(|pref| fname.starts_with(pref))
            })
            .collect();
        sys_paths.sort();

        for path in sys_paths {
            add_document_font(path, 64 * 1024 * 1024, false);
        }
    }
}

static PENDING_EXPORTS: OnceLock<Mutex<Vec<StagedExport>>> = OnceLock::new();
static NEXT_EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);
/// Office-format paths handed to an editor, with the owning tab. The editor may
/// remember any of them and write there again from its own Save command.
static EDITOR_PATHS: Mutex<Vec<(u64, PathBuf)>> = Mutex::new(Vec::new());
/// Tab that opened the Android file picker which is currently showing.
static PICK_REQUESTER: Mutex<Option<u64>> = Mutex::new(None);

fn staged_exports() -> &'static Mutex<Vec<StagedExport>> {
    PENDING_EXPORTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn launch_pick_for(tab_id: Option<u64>, app_hint: i32, purpose: &str, req_id: u64) {
    if let Ok(mut requester) = PICK_REQUESTER.lock() {
        *requester = tab_id;
    }
    android_saf_bridge::launch_open_picker(app_hint, purpose, req_id);
}

fn take_pick_requester() -> Option<u64> {
    PICK_REQUESTER.lock().ok().and_then(|mut r| r.take())
}

fn clean_export_filename(raw: &str) -> String {
    Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw)
        .to_string()
}

fn work_root() -> PathBuf {
    android_saf_bridge::internal_data_dir().join("work")
}

/// GridCraft has no save queue, so the suite encodes the workbook itself.
fn write_workbook(sheet: &mut SheetApp, path: &str) -> Result<(), String> {
    if path.to_ascii_lowercase().ends_with(".pdf") {
        sheet
            .session
            .execute("file.exportPdf", json!({ "path": path }))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    sheet.store_view_state();
    let doc = sheet.session.active().ok_or("no workbook is open")?;
    let bytes = gridcraft_engine::io::save_bytes(&doc.wb, path).map_err(|e| e.to_string())?;
    write_staged(path, &bytes)
}

/// The one path a tab saves to for the library and recovery. An editor that
/// remembers its last save path therefore keeps writing somewhere that is read.
fn working_path(tab_id: u64, name: &str) -> PathBuf {
    work_root()
        .join(format!("tab_{tab_id}"))
        .join(storage::safe_file_name(name))
}

fn is_editable_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(kind_for_extension)
        .is_some()
}

fn stage_export(
    path: PathBuf,
    display_name: &str,
    delivery: ExportDelivery,
    tab_id: u64,
    requested: bool,
) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if is_editable_document(&path) {
        if let Ok(mut paths) = EDITOR_PATHS.lock() {
            if !paths.iter().any(|(_, p)| *p == path) {
                paths.push((tab_id, path.clone()));
            }
        }
    }
    if let Ok(mut q) = staged_exports().lock() {
        // A newer request for the same path replaces the older one.
        q.retain(|item| item.path != path);
        let _ = fs::remove_file(&path);
        q.push(StagedExport {
            path,
            display_name: display_name.to_string(),
            delivery,
            tab_id,
            created_at: Instant::now(),
            requested,
            claimable: requested,
            seen: None,
        });
    }
}

/// Stages a one-off export in its own directory, keeping the real file name.
fn allocate_staged_export(name: &str, delivery: ExportDelivery, tab_id: u64, requested: bool) -> String {
    let seq = NEXT_EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let display = clean_export_filename(name);
    let path = android_saf_bridge::internal_data_dir()
        .join("exports")
        .join(seq.to_string())
        .join(storage::safe_file_name(&display));
    stage_export(path.clone(), &display, delivery, tab_id, requested);
    path.to_string_lossy().into_owned()
}

/// Hands a path the suite is waiting for to an engine that asks where to save.
fn claim_pending(tab_id: u64) -> Option<String> {
    let mut q = staged_exports().lock().ok()?;
    let item = q.iter_mut().find(|item| {
        item.tab_id == tab_id
            && item.claimable
            && item.created_at.elapsed() < CLAIM_WINDOW
            && !item.path.exists()
    })?;
    item.claimable = false;
    Some(item.path.to_string_lossy().into_owned())
}

fn dialog_save_path(tab_id: u64, suggested_name: &str) -> String {
    claim_pending(tab_id).unwrap_or_else(|| {
        allocate_staged_export(suggested_name, ExportDelivery::SaveToDevice, tab_id, false)
    })
}

/// Save failures from editor callbacks, which cannot show a message themselves.
static SAVE_ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn report_save_error(name: &str, err: &str) {
    if let Ok(mut errors) = SAVE_ERRORS.lock() {
        errors.push(format!("\"{name}\" was NOT saved: {err}"));
    }
}

/// Writes a staged file, leaving nothing behind on failure: a partial file
/// would later be read back and saved as the document.
fn write_staged(path: &str, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|err| {
        let _ = fs::remove_file(path);
        err.to_string()
    })
}

fn write_download(tab_id: u64, name: &str, bytes: &[u8]) -> Result<(), String> {
    let result = match claim_pending(tab_id) {
        Some(path) => write_staged(&path, bytes),
        None => android_saf_bridge::launch_save_picker(&clean_export_filename(name), bytes),
    };
    if let Err(err) = &result {
        report_save_error(name, err);
    }
    result
}

fn has_pending_exports() -> bool {
    staged_exports().lock().map(|q| !q.is_empty()).unwrap_or(false)
}

fn has_pending_library_save(tab_id: u64) -> bool {
    staged_exports()
        .lock()
        .map(|q| {
            q.iter().any(|item| {
                item.tab_id == tab_id && matches!(item.delivery, ExportDelivery::SaveToLibrary { .. })
            })
        })
        .unwrap_or(false)
}

fn cancel_exports_for_tab(tab_id: u64) {
    if let Ok(mut q) = staged_exports().lock() {
        q.retain(|item| item.tab_id != tab_id);
    }
    if let Ok(mut paths) = EDITOR_PATHS.lock() {
        paths.retain(|(owner, _)| *owner != tab_id);
    }
    let _ = fs::remove_dir_all(work_root().join(format!("tab_{tab_id}")));
}

/// Takes the staged files that are complete or have timed out. With `force`,
/// files are read without waiting for their size to settle (app is pausing).
fn collect_exports(force: bool) -> Vec<ExportOutcome> {
    let Ok(mut q) = staged_exports().lock() else { return Vec::new() };
    let now = Instant::now();
    let mut done = Vec::new();
    let mut waiting = Vec::with_capacity(q.len());
    for mut item in q.drain(..) {
        let len = fs::metadata(&item.path).map(|m| m.len()).unwrap_or(0);
        if len > 0 {
            let settled = force
                || matches!(item.seen, Some((l, since)) if l == len && now.duration_since(since) >= EXPORT_SETTLE);
            if settled {
                let read = fs::read(&item.path);
                let _ = fs::remove_file(&item.path);
                done.push(match read {
                    Ok(bytes) => ExportOutcome::Ready(item, bytes),
                    Err(_) => ExportOutcome::Failed(item),
                });
                continue;
            }
            if item.seen.map(|(l, _)| l) != Some(len) {
                item.seen = Some((len, now));
            }
            waiting.push(item);
        } else if now.duration_since(item.created_at) < EXPORT_TIMEOUT {
            waiting.push(item);
        } else {
            let _ = fs::remove_file(&item.path);
            if item.requested {
                done.push(ExportOutcome::Failed(item));
            }
        }
    }
    *q = waiting;
    done
}

/// Turns files left behind by a previous run into recovery snapshots, then
/// clears the staging directories.
fn rescue_unfinished_work(home: &UnifiedHomeState) {
    if let Ok(dirs) = fs::read_dir(work_root()) {
        for file in dirs
            .flatten()
            .filter_map(|d| fs::read_dir(d.path()).ok())
            .flat_map(|files| files.flatten())
        {
            let Ok(name) = file.file_name().into_string() else { continue };
            let Some(kind) = storage::split_name(&name).1.and_then(kind_for_extension) else { continue };
            if let Ok(bytes) = fs::read(file.path()) {
                if !bytes.is_empty() {
                    home.write_recovery_snapshot(kind, &storage::unique_doc_id(), &name, &bytes);
                }
            }
        }
    }
    let _ = fs::remove_dir_all(work_root());
    let _ = fs::remove_dir_all(android_saf_bridge::internal_data_dir().join("exports"));
}

fn mime_for_name(name: &str) -> &'static str {
    match storage::split_name(name).1.map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("docx") => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Some("pptx") => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        Some("odt") => "application/vnd.oasis.opendocument.text",
        Some("ods") => "application/vnd.oasis.opendocument.spreadsheet",
        Some("odp") => "application/vnd.oasis.opendocument.presentation",
        Some("pdf") => "application/pdf",
        Some("txt") | Some("md") => "text/plain",
        Some("csv") => "text/csv",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

fn build_unified_font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };

    add(&mut fonts, "ob_inter_regular", include_bytes!("../../../fonts/Inter-Regular.otf"));
    add(&mut fonts, "ob_inter_bold", include_bytes!("../../../fonts/Inter-Bold.otf"));
    add(&mut fonts, "ob_carlito_regular", include_bytes!("../../../fonts/Carlito-Regular.ttf"));
    add(&mut fonts, "ob_carlito_bold", include_bytes!("../../../fonts/Carlito-Bold.ttf"));
    add(&mut fonts, "ob_carlito_italic", include_bytes!("../../../fonts/Carlito-Italic.ttf"));
    add(&mut fonts, "ob_liberation_sans", include_bytes!("../../../fonts/LiberationSans-Regular.ttf"));
    add(&mut fonts, "ob_liberation_sans_bold", include_bytes!("../../../fonts/LiberationSans-Bold.ttf"));
    add(&mut fonts, "ob_liberation_serif", include_bytes!("../../../fonts/LiberationSerif-Regular.ttf"));
    add(&mut fonts, "ob_liberation_mono", include_bytes!("../../../fonts/LiberationMono-Regular.ttf"));
    add(&mut fonts, "ob_roboto_regular", include_bytes!("../../../fonts/Roboto-Regular.ttf"));
    add(&mut fonts, "ob_nunito_bold", include_bytes!("../../../fonts/Nunito-Bold.ttf"));

    let default_prop_tail: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono_tail: Vec<String> = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let with_tail = |head: &[&str], tail: &[String]| -> Vec<String> {
        let mut chain: Vec<String> = head.iter().map(|s| (*s).to_string()).collect();
        for item in tail {
            if !chain.contains(item) {
                chain.push(item.clone());
            }
        }
        chain
    };

    let ui_regular = with_tail(
        &["ob_inter_regular", "ob_carlito_regular", "ob_liberation_sans", "ob_roboto_regular"],
        &default_prop_tail,
    );
    let ui_bold = with_tail(
        &["ob_inter_bold", "ob_carlito_bold", "ob_liberation_sans_bold", "ob_inter_regular"],
        &default_prop_tail,
    );
    let cell_regular = with_tail(
        &["ob_carlito_regular", "ob_liberation_sans", "ob_inter_regular"],
        &default_prop_tail,
    );
    let cell_bold = with_tail(
        &["ob_carlito_bold", "ob_liberation_sans_bold", "ob_inter_bold"],
        &default_prop_tail,
    );
    let cell_italic = with_tail(
        &["ob_carlito_italic", "ob_carlito_regular", "ob_inter_regular"],
        &default_prop_tail,
    );
    let serif_chain = with_tail(
        &["ob_liberation_serif", "ob_carlito_regular", "ob_inter_regular"],
        &default_prop_tail,
    );
    let mono_chain = with_tail(&["ob_liberation_mono"], &default_mono_tail);

    fonts.families.insert(FontFamily::Proportional, ui_regular.clone());
    fonts.families.insert(FontFamily::Monospace, mono_chain.clone());

    fonts.families.insert(FontFamily::Name("medium".into()), ui_regular.clone());
    fonts.families.insert(FontFamily::Name("semibold".into()), ui_bold.clone());
    fonts.families.insert(FontFamily::Name("bold".into()), ui_bold.clone());
    fonts.families.insert(FontFamily::Name("ui".into()), ui_regular);
    fonts.families.insert(FontFamily::Name("ui-bold".into()), ui_bold.clone());
    fonts.families.insert(FontFamily::Name("cell".into()), cell_regular);
    fonts.families.insert(FontFamily::Name("cell-bold".into()), cell_bold.clone());
    fonts.families.insert(FontFamily::Name("cell-italic".into()), cell_italic.clone());
    fonts.families.insert(FontFamily::Name("cell-bold-italic".into()), cell_bold.clone());
    fonts.families.insert(FontFamily::Name("serif".into()), serif_chain.clone());
    fonts.families.insert(FontFamily::Name("mono".into()), mono_chain);
    fonts.families.insert(FontFamily::Name("math".into()), serif_chain);
    fonts.families.insert(FontFamily::Name("math-italic".into()), cell_italic);
    fonts.families.insert(FontFamily::Name("math-bold".into()), cell_bold);
    let launch_rounded = with_tail(&["ob_nunito_bold", "ob_inter_bold"], &default_prop_tail);
    fonts.families.insert(FontFamily::Name("ob_launch_rounded".into()), launch_rounded);

    // Phase B1: Load any user-imported .ttf/.otf fonts from filesDir/user_fonts/
    let user_dir = android_saf_bridge::user_fonts_dir();
    if let Ok(entries) = fs::read_dir(&user_dir) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if let Ok(bytes) = fs::read(&path) {
                if storage::looks_like_font(&bytes) {
                    let key = format!(
                        "user_font_{}",
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("custom")
                    );
                    fonts
                        .font_data
                        .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
                    for fam in [
                        FontFamily::Proportional,
                        FontFamily::Name("medium".into()),
                        FontFamily::Name("ui".into()),
                        FontFamily::Name("cell".into()),
                    ] {
                        if let Some(chain) = fonts.families.get_mut(&fam) {
                            if !chain.contains(&key) {
                                chain.push(key.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    fonts
}

fn ensure_unified_fonts(ctx: &egui::Context, unified: &FontDefinitions) {
    let missing = ctx.fonts_mut(|f| {
        let families = f.families();
        !families.contains(&FontFamily::Name("medium".into()))
            || !families.contains(&FontFamily::Name("semibold".into()))
            || !families.contains(&FontFamily::Name("ui".into()))
            || !families.contains(&FontFamily::Name("ui-bold".into()))
            || !families.contains(&FontFamily::Name("cell".into()))
            || !families.contains(&FontFamily::Name("bold".into()))
    });
    if missing {
        ctx.set_fonts(unified.clone());
    }
}

fn build_word_app(tab_id: u64) -> (WordApp, mpsc::Sender<WordControlRequest>, WordInbox) {
    let word_inbox: WordInbox = Arc::new(Mutex::new(Vec::new()));
    let mut word_services = WordServices::default();
    word_services.inbox = Some(word_inbox.clone());
    word_services.open_async = Some(Box::new(move |purpose: &str| {
        launch_pick_for(Some(tab_id), APP_DOC_BREAK, purpose, 0);
    }));
    word_services.file_dialog = Some(Box::new(move |req: FileDialogRequest| {
        let (tx, rx) = mpsc::channel::<FileDialogAnswer>();
        match req {
            FileDialogRequest::Save { name, .. } => {
                let _ = tx.send(Ok(vec![dialog_save_path(tab_id, &name)]));
            }
            FileDialogRequest::Open { purpose } | FileDialogRequest::OpenMany { purpose } => {
                launch_pick_for(Some(tab_id), APP_DOC_BREAK, &purpose, 0);
                let _ = tx.send(Ok(Vec::new()));
            }
        }
        rx
    }));
    word_services.pick_save = Some(Box::new(move |name: &str| Some(dialog_save_path(tab_id, name))));
    word_services.download = Some(Box::new(move |name: &str, bytes: &[u8]| {
        write_download(tab_id, name, bytes)
    }));
    word_services.print_native = Some(Box::new(|pdf_bytes: Vec<u8>, _settings, _collate, _opts| {
        let (tx, rx) = mpsc::channel();
        let res = android_saf_bridge::launch_print_pdf("Office Break Document", &pdf_bytes)
            .map(|_| "Sent to Android Print".to_string());
        let _ = tx.send(res);
        rx
    }));

    let (word_tx, word_rx) = mpsc::channel::<WordControlRequest>();
    let word = WordApp::new(WordSession::new(WordDocument::new()), word_services)
        .with_control(word_rx);
    (word, word_tx, word_inbox)
}

fn build_grid_app(
    tab_id: u64,
    sample_param: Option<&str>,
    title: &str,
) -> (SheetApp, GridInbox, Arc<Mutex<Option<GridInbox>>>) {
    let grid_inbox: GridInbox = Arc::new(Mutex::new(Vec::new()));
    let grid_pic_inbox: Arc<Mutex<Option<GridInbox>>> = Arc::new(Mutex::new(None));
    let pic_slot = grid_pic_inbox.clone();

    let mut grid_services = GridServices::default();
    grid_services.inbox = Some(grid_inbox.clone());
    grid_services.open_async = Some(Box::new(move || {
        launch_pick_for(Some(tab_id), APP_ECLIPSE_BREAK, "document", 0);
    }));
    grid_services.pick_picture_async = Some(Box::new(move |inbox: GridInbox| {
        if let Ok(mut slot) = pic_slot.lock() {
            *slot = Some(inbox);
        }
        launch_pick_for(Some(tab_id), APP_ECLIPSE_BREAK, "picture", 1);
    }));
    grid_services.pick_save = Some(Box::new(move |name: &str| Some(dialog_save_path(tab_id, name))));
    grid_services.download = Some(Box::new(move |name: &str, bytes: &[u8]| {
        // Staged so that the suite can keep a library copy of saved workbooks.
        let path = dialog_save_path(tab_id, name);
        if write_staged(&path, bytes).is_err() {
            let fallback = android_saf_bridge::launch_save_picker(&clean_export_filename(name), bytes);
            if let Err(err) = fallback {
                report_save_error(name, &err);
            }
        }
    }));

    let mut gs = GridSession::new();
    if let Some(sample) = sample_param {
        if let Some(wb) = gridcraft_engine::sample::build(sample) {
            gs.add_document(GridDocState::new(
                wb,
                None,
                title.to_string(),
                GridTrust::Local,
            ));
        } else {
            gs.new_workbook();
        }
    } else {
        gs.new_workbook();
    }
    let sheet = SheetApp::new(gs, grid_services);
    (sheet, grid_inbox, grid_pic_inbox)
}

fn build_slide_app(tab_id: u64, ctx: &egui::Context) -> (SlideApp, mpsc::Sender<DeckControlRequest>, DeckInbox) {
    let deck_inbox: DeckInbox = Arc::new(Mutex::new(Vec::new()));
    let mut deck_services = DeckServices::default();
    deck_services.inbox = Some(deck_inbox.clone());
    deck_services.open_async = Some(Box::new(move |purpose: &str, req_id: u64| {
        launch_pick_for(Some(tab_id), APP_SLIDE_BREAK, purpose, req_id);
    }));
    deck_services.pick_save = Some(Box::new(move |name: &str| Some(dialog_save_path(tab_id, name))));
    deck_services.download = Some(Box::new(move |name: &str, bytes: &[u8]| {
        let _ = write_download(tab_id, name, bytes);
    }));
    deckcraft_ui_egui::install_ime_pass_hooks(ctx);
    let (deck_tx, deck_rx) = mpsc::channel::<DeckControlRequest>();
    let slide = SlideApp::new(DeckSession::with_new(), deck_services).with_control(deck_rx);
    (slide, deck_tx, deck_inbox)
}

enum TabEngine {
    Word(WordApp, mpsc::Sender<WordControlRequest>, WordInbox),
    Sheet(SheetApp, GridInbox, Arc<Mutex<Option<GridInbox>>>),
    Slide(SlideApp, mpsc::Sender<DeckControlRequest>, DeckInbox),
}

struct OpenTab {
    id: u64,
    /// Library ID of the document; assigned even before the first save.
    doc_id: String,
    title: String,
    kind: SuiteKind,
    engine: TabEngine,
    /// Tracks edits that do not yet have a recovery snapshot.
    clock: SnapshotClock,
    /// Password protection was confirmed in a test save.
    protected: bool,
    /// The last copy did not reach storage. The editor already counts it as
    /// saved, so the next snapshot must not rely on the editor's own flag.
    retry_snapshot: bool,
}

impl OpenTab {
    fn file_name(&self) -> String {
        storage::ensure_extension(&self.title, self.kind.ext())
    }

    /// Protected from Home, from the editor's own menu, or opened with a password.
    fn is_protected(&self) -> bool {
        self.protected || matches!(&self.engine, TabEngine::Word(w, _, _) if w.session.password.is_some())
    }

    /// The name to save under; differs from `file_name` when the format must change.
    fn save_name(&self) -> String {
        storage::save_name(&self.file_name(), self.kind.ext(), self.is_protected())
    }

    fn has_changes(&self) -> bool {
        match &self.engine {
            TabEngine::Word(w, _, _) => w.session.dirty,
            TabEngine::Sheet(s, _, _) => s.session.active().is_some_and(|doc| doc.is_dirty()),
            TabEngine::Slide(d, _, _) => d.session.active().is_some_and(|doc| doc.is_dirty()),
        }
    }

    fn mark_unsaved(&mut self) {
        self.clock.note_edit(Instant::now());
        self.retry_snapshot = true;
    }
}

#[derive(Default)]
struct TouchGestureState {
    touches: HashMap<u64, Pos2>,
    single_start: Option<Pos2>,
    single_last: Option<Pos2>,
    single_start_time: Option<Instant>,
    two_finger_start_time: Option<Instant>,
    two_finger_mid: Option<Pos2>,
    two_finger_zoomed: bool,
    scrolling: bool,
    /// Press held back until the finger proves to be a tap or long-press, not a swipe.
    pending_tap: Option<Pos2>,
    /// A long-press sent the press; dragging now selects instead of scrolling.
    pressed: bool,
    pinch_prev_dist: Option<f32>,
    context_menu_trigger: Option<Pos2>,
}

impl TouchGestureState {
    fn process_raw_input(&mut self, raw: &mut egui::RawInput, draw_mode: bool) {
        let mut add_scroll: Option<(f32, f32)> = None;
        let mut add_zoom: Option<f32> = None;
        let mut hold = self.pending_tap.is_some() || self.scrolling || self.touches.len() > 1;
        let mut press: Option<Pos2> = None;
        let mut release = false;

        for ev in &raw.events {
            if let Event::Touch { id, phase, pos, .. } = ev {
                match phase {
                    TouchPhase::Start => {
                        self.touches.insert(id.0, *pos);
                        if self.touches.len() == 1 {
                            self.single_start = Some(*pos);
                            self.single_last = Some(*pos);
                            self.single_start_time = Some(Instant::now());
                            self.scrolling = false;
                            self.pinch_prev_dist = None;
                            self.pressed = false;
                            self.pending_tap = (!draw_mode && pos.y > RIBBON_SAFE_Y).then_some(*pos);
                            hold |= self.pending_tap.is_some();
                        } else if self.touches.len() == 2 {
                            hold = true;
                            self.pending_tap = None;
                            self.scrolling = false;
                            self.single_start_time = None;
                            let pts: Vec<Pos2> = self.touches.values().copied().collect();
                            self.pinch_prev_dist = Some(pts[0].distance(pts[1]).max(1.0));
                            self.two_finger_start_time = Some(Instant::now());
                            self.two_finger_mid = Some(pos2((pts[0].x + pts[1].x) * 0.5, (pts[0].y + pts[1].y) * 0.5));
                            self.two_finger_zoomed = false;
                        }
                    }
                    TouchPhase::Move => {
                        self.touches.insert(id.0, *pos);
                        if self.touches.len() == 2 {
                            let pts: Vec<Pos2> = self.touches.values().copied().collect();
                            let dist = pts[0].distance(pts[1]).max(1.0);
                            if let Some(prev) = self.pinch_prev_dist {
                                if prev > 8.0 {
                                    let factor = (dist / prev).clamp(0.85, 1.18);
                                    if (factor - 1.0).abs() > 0.008 {
                                        add_zoom = Some(factor);
                                        self.two_finger_zoomed = true;
                                    }
                                }
                            }
                            self.pinch_prev_dist = Some(dist);
                        } else if self.touches.len() == 1 && !draw_mode {
                            if let (Some(start), Some(last)) = (self.single_start, self.single_last) {
                                if start.y > RIBBON_SAFE_Y && !self.pressed {
                                    if start.distance(*pos) > 8.0 {
                                        self.single_start_time = None;
                                    }
                                    if !self.scrolling && start.distance(*pos) > 10.0 {
                                        self.scrolling = true;
                                        self.pending_tap = None;
                                    }
                                    if self.scrolling {
                                        let dx = pos.x - last.x;
                                        let dy = pos.y - last.y;
                                        if dx.abs() > 0.2 || dy.abs() > 0.2 {
                                            add_scroll = Some((dx, dy));
                                        }
                                    }
                                }
                            }
                            self.single_last = Some(*pos);
                        }
                    }
                    TouchPhase::End | TouchPhase::Cancel => {
                        self.touches.remove(&id.0);
                        if self.touches.is_empty() {
                            // 2-finger quick tap -> Context Mini-Toolbar
                            if let (Some(t0), Some(mid)) = (self.two_finger_start_time.take(), self.two_finger_mid.take()) {
                                let ms = t0.elapsed().as_millis();
                                if !self.two_finger_zoomed && (15..=320).contains(&ms) && mid.y > RIBBON_SAFE_Y {
                                    self.context_menu_trigger = Some(mid);
                                }
                            }
                            if let Some(p) = self.pending_tap.take() {
                                if phase == &TouchPhase::End {
                                    press = Some(p);
                                    release = true;
                                }
                            }
                            self.single_start = None;
                            self.single_last = None;
                            self.single_start_time = None;
                            self.scrolling = false;
                            self.pinch_prev_dist = None;
                        } else if self.touches.len() == 1 {
                            self.pinch_prev_dist = None;
                        }
                    }
                }
            }
        }

        // 500 ms stationary long-press -> Context Mini-Toolbar
        if !draw_mode && self.touches.len() == 1 {
            if let (Some(t0), Some(start)) = (self.single_start_time, self.single_start) {
                if start.y > RIBBON_SAFE_Y && t0.elapsed().as_millis() >= 500 {
                    self.context_menu_trigger = Some(start);
                    self.single_start_time = None;
                    press = self.pending_tap.take();
                    self.pressed = press.is_some();
                }
            }
        }

        if hold {
            // PointerMoved stays: egui only scrolls the area under the pointer.
            raw.events.retain(|e| !matches!(e, Event::PointerButton { .. }));
        }
        if let Some(pos) = press {
            let button = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let mut click = vec![Event::PointerMoved(pos), button(true)];
            if release {
                click.push(button(false));
            }
            let at = raw.events.iter().position(|e| matches!(e, Event::PointerGone)).unwrap_or(raw.events.len());
            raw.events.splice(at..at, click);
        }

        if let Some(factor) = add_zoom {
            raw.events.push(Event::Zoom(factor));
        } else if let Some((dx, dy)) = add_scroll {
            raw.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(dx, dy),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: MouseWheelSource::Unknown,
            });
        }
    }
}

struct OfficeBreakPcSuite {
    show_home: bool,
    tabs: Vec<OpenTab>,
    active_tab_idx: Option<usize>,
    next_tab_id: u64,
    dragging_tab_id: Option<u64>,
    home: UnifiedHomeState,
    android_app: AndroidApp,
    pending_canvas_zoom: Option<f32>,
    pending_synthetic_events: Vec<Event>,
    touch_keyboard_locked: bool,
    draw_mode_active: bool,
    context_menu_pos: Option<Pos2>,
    touch_gestures: TouchGestureState,
    unified_fonts: FontDefinitions,
    pending_post_open_export: Option<(Instant, u64, String, ExportDelivery)>,
    show_compact_tools: bool,
    /// ID of the tab the Close Tab dialog is about.
    pending_close_tab: Option<u64>,
    /// Tab IDs, most recently shown first.
    recent_tabs: Vec<u64>,
    /// File and shortcut events held until the terms are accepted.
    deferred_events: Vec<NativeBridgeEvent>,
    flush_after_pause: bool,
    launch_started_at: Option<Instant>,
    applied_zoom: f32,
    /// When to bring up the keyboard after a tap on a spreadsheet cell.
    cell_keyboard_due: Option<Instant>,
    folder_copies: FolderCopies,
}

impl OfficeBreakPcSuite {
    fn new(cc: &eframe::CreationContext<'_>, android_app: AndroidApp) -> Self {
        android_saf_bridge::init_android_bridge(&android_app);
        molten_gpu::init_molten_gpu(cc);

        android_saf_bridge::set_wake_context(cc.egui_ctx.clone());

        let data_dir = android_saf_bridge::internal_data_dir();
        // The Activity copies fonts in the background and writes this marker when done.
        // Without it (first start) the UserFontsChanged event triggers the first scan.
        let fonts_ready = data_dir.join(".local/share/fonts/.version").is_file();
        sync_unified_document_fonts(&data_dir, fonts_ready);
        spawn_system_font_loading(cc.egui_ctx.clone());

        let unified_fonts = build_unified_font_definitions();
        cc.egui_ctx.set_fonts(unified_fonts.clone());

        let mut home = UnifiedHomeState::load(data_dir);
        rescue_unfinished_work(&home);
        if home.status_banner.is_none() && !home.recovery_entries().is_empty() {
            home.status_banner = Some("Unsaved work from an earlier session is listed under Recover.".into());
        }
        let show_home = home.options.start_on_home || !home.options.accepted_terms_v1;

        let mut suite = Self {
            show_home,
            tabs: Vec::new(),
            active_tab_idx: None,
            next_tab_id: 1,
            dragging_tab_id: None,
            home,
            android_app,
            pending_canvas_zoom: None,
            pending_synthetic_events: Vec::new(),
            touch_keyboard_locked: false,
            draw_mode_active: false,
            context_menu_pos: None,
            touch_gestures: TouchGestureState::default(),
            unified_fonts,
            pending_post_open_export: None,
            show_compact_tools: false,
            pending_close_tab: None,
            recent_tabs: Vec::new(),
            deferred_events: Vec::new(),
            flush_after_pause: false,
            launch_started_at: Some(Instant::now()),
            applied_zoom: 1.0,
            cell_keyboard_due: None,
            folder_copies: FolderCopies::default(),
        };

        if !show_home {
            suite.create_document(SuiteKind::DocBreak, "Document.docx", "blank", false, &cc.egui_ctx);
        }
        suite
    }

    fn resolve_dark_for_kind(&self, kind: SuiteKind) -> bool {
        let choice = match kind {
            SuiteKind::DocBreak => self.home.options.doc_theme,
            SuiteKind::EclipseBreak => self.home.options.sheet_theme,
            SuiteKind::SlideBreak => self.home.options.slide_theme,
        };
        match choice {
            AppThemeChoice::System => android_saf_bridge::system_is_dark(),
            AppThemeChoice::Light => false,
            AppThemeChoice::Dark => true,
        }
    }

    fn apply_theme_to_tab(tab: &mut OpenTab, dark: bool, ctx: &egui::Context) {
        match &mut tab.engine {
            TabEngine::Word(_, tx, _) => {
                let (req, _) = WordControlRequest::new(
                    "engine.execute",
                    json!({ "command": "ui.theme", "params": { "value": if dark { "dark" } else { "light" } } }),
                );
                let _ = tx.send(req);
            }
            TabEngine::Sheet(sheet, _, _) => {
                sheet.ui.dark = dark;
                sheet.ui.system_theme = false;
                SheetApp::setup_context(ctx, dark);
            }
            TabEngine::Slide(_, tx, _) => {
                let (req, _) = DeckControlRequest::new("ui.set", json!({ "dark": dark }));
                let _ = tx.send(req);
            }
        }
    }

    fn apply_themes_to_all_tabs(&mut self, ctx: &egui::Context) {
        let doc_dark = self.resolve_dark_for_kind(SuiteKind::DocBreak);
        let sheet_dark = self.resolve_dark_for_kind(SuiteKind::EclipseBreak);
        let slide_dark = self.resolve_dark_for_kind(SuiteKind::SlideBreak);
        for tab in &mut self.tabs {
            let dark = match tab.kind {
                SuiteKind::DocBreak => doc_dark,
                SuiteKind::EclipseBreak => sheet_dark,
                SuiteKind::SlideBreak => slide_dark,
            };
            Self::apply_theme_to_tab(tab, dark, ctx);
        }
        ctx.request_repaint();
    }

    fn active_tab_mut(&mut self) -> Option<&mut OpenTab> {
        let idx = self.active_tab_idx?;
        self.tabs.get_mut(idx)
    }

    /// The one-time offer to choose a save folder, after the terms are accepted.
    fn folder_intro_open(&self) -> bool {
        self.launch_started_at.is_none()
            && self.home.options.accepted_terms_v1
            && !self.home.options.save_folder_prompted
            && !self.home.has_open_modal()
            && android_saf_bridge::save_folder_name().is_none()
    }

    fn folder_panel_open(&self) -> bool {
        self.folder_intro_open() || self.folder_copies.asking()
    }

    fn mark_folder_prompted(&mut self) {
        self.home.options.save_folder_prompted = true;
        self.home.save_options();
    }

    fn notify(&mut self, message: impl Into<String>) {
        self.home.status_banner = Some(message.into());
    }

    fn tab_index(&self, tab_id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == tab_id)
    }

    fn tab_index_for_doc(&self, doc_id: &str) -> Option<usize> {
        self.tabs.iter().position(|t| t.doc_id == doc_id)
    }

    fn open_tab_names(&self) -> Vec<String> {
        self.tabs.iter().map(|t| t.title.clone()).collect()
    }

    fn touch_recent(&mut self, tab_id: u64) {
        if self.recent_tabs.first() != Some(&tab_id) {
            self.recent_tabs.retain(|id| *id != tab_id);
            self.recent_tabs.insert(0, tab_id);
        }
    }

    /// The tab that actions for a module apply to: the one shown most recently.
    /// Its name is displayed next to those actions.
    fn target_tab(&self, kind: SuiteKind) -> Option<usize> {
        self.recent_tabs
            .iter()
            .filter_map(|id| self.tab_index(*id))
            .find(|&i| self.tabs[i].kind == kind)
    }

    fn show_tab(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let (id, kind, title) = (tab.id, tab.kind, tab.title.clone());
        self.active_tab_idx = Some(idx);
        self.show_home = false;
        self.context_menu_pos = None;
        self.show_compact_tools = false;
        self.home.sidebar_open_compact = false;
        self.home.active_export_kind = kind;
        self.home.active_doc_name = title;
        self.touch_recent(id);
    }

    fn has_free_tab(&mut self) -> bool {
        if self.tabs.len() < MAX_TABS {
            return true;
        }
        self.notify(format!(
            "Maximum {MAX_TABS} open tabs reached — close an open tab before opening another."
        ));
        self.show_home = true;
        false
    }

    /// Opens a new document from a template, with a name nothing else uses.
    fn create_document(
        &mut self,
        kind: SuiteKind,
        wanted_name: &str,
        template_param: &str,
        is_theme: bool,
        ctx: &egui::Context,
    ) {
        let name = self.home.unique_doc_name(wanted_name, &self.open_tab_names());
        self.open_new_tab(kind, name, storage::unique_doc_id(), Some(template_param), is_theme, ctx);
    }

    fn launch_import_picker(&mut self) {
        if self.has_free_tab() {
            launch_pick_for(None, -1, "document", 0);
        }
    }

    fn open_new_tab(
        &mut self,
        kind: SuiteKind,
        title: String,
        doc_id: String,
        template_param: Option<&str>,
        is_theme: bool,
        ctx: &egui::Context,
    ) -> Option<u64> {
        if !self.has_free_tab() {
            return None;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;

        let engine = match kind {
            SuiteKind::DocBreak => {
                let (word, tx, inbox) = build_word_app(id);
                if let Some(param) = template_param {
                    let (req, _) = WordControlRequest::new(
                        "engine.execute",
                        json!({ "command": "file.new", "params": { "template": param } }),
                    );
                    let _ = tx.send(req);
                }
                TabEngine::Word(word, tx, inbox)
            }
            SuiteKind::EclipseBreak => {
                let sample = template_param.filter(|p| *p != "blank");
                let (sheet, inbox, pic_inbox) = build_grid_app(id, sample, &title);
                TabEngine::Sheet(sheet, inbox, pic_inbox)
            }
            SuiteKind::SlideBreak => {
                let (slide, tx, inbox) = build_slide_app(id, ctx);
                if let Some(param) = template_param {
                    // DeckCraft has no template called "blank"; a plain new deck takes no parameters.
                    let params = if param.is_empty() || param == "blank" {
                        json!({})
                    } else if is_theme {
                        json!({ "theme": param })
                    } else {
                        json!({ "template": param })
                    };
                    let (req, _) = DeckControlRequest::new(
                        "engine.execute",
                        json!({ "command": "file.new", "params": params }),
                    );
                    let _ = tx.send(req);
                }
                TabEngine::Slide(slide, tx, inbox)
            }
        };

        let dark = self.resolve_dark_for_kind(kind);
        let mut new_tab = OpenTab {
            id,
            doc_id,
            title,
            kind,
            engine,
            clock: SnapshotClock::default(),
            protected: false,
            retry_snapshot: false,
        };
        Self::apply_theme_to_tab(&mut new_tab, dark, ctx);
        self.tabs.push(new_tab);
        self.show_tab(self.tabs.len() - 1);
        ctx.request_repaint();
        Some(id)
    }

    /// Shows the tab holding `doc_id`, or opens one and loads `bytes` into it.
    fn open_with_content(
        &mut self,
        kind: SuiteKind,
        doc_id: String,
        name: String,
        bytes: Vec<u8>,
        ctx: &egui::Context,
    ) -> Option<u64> {
        if let Some(idx) = self.tab_index_for_doc(&doc_id) {
            self.show_tab(idx);
            return Some(self.tabs[idx].id);
        }
        let tab_id = self.open_new_tab(kind, name.clone(), doc_id, None, false, ctx)?;
        if !bytes.is_empty() {
            if let Some(tab) = self.active_tab_mut() {
                match &mut tab.engine {
                    TabEngine::Word(_, _, inbox) => {
                        if let Ok(mut q) = inbox.lock() {
                            q.push((name, bytes));
                        }
                    }
                    TabEngine::Sheet(_, inbox, _) => {
                        if let Ok(mut q) = inbox.lock() {
                            q.push((name, bytes));
                        }
                    }
                    TabEngine::Slide(slide, _, _) => {
                        // DeckCraft drops inbox files whose id was not registered by begin_external_file (id: 0).
                        // open_or_insert_bytes registers an internal id and parses the PPTX/POTX archive directly.
                        slide.open_or_insert_bytes(&name, &bytes);
                    }
                }
            }
        }
        Some(tab_id)
    }

    /// Handles a file that came from outside the app.
    fn open_imported_file(
        &mut self,
        kind: SuiteKind,
        name: String,
        bytes: Vec<u8>,
        requester: Option<u64>,
        ctx: &egui::Context,
    ) {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".pdf") || bytes.starts_with(b"%PDF-") {
            self.notify("This file is inaccessible by Office Break.");
            self.show_home = true;
            return;
        }
        // An imported picture goes into the editor that asked for it.
        let is_img = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"].iter().any(|e| lower.ends_with(e));
        if is_img && !bytes.is_empty() {
            let target = match requester {
                Some(id) => self.tab_index(id),
                None => self.active_tab_idx,
            };
            if requester.is_some() && target.is_none() {
                self.notify("The document that asked for this picture has been closed.");
                return;
            }
            if let Some(idx) = target {
                let inserted = match &mut self.tabs[idx].engine {
                    TabEngine::Word(_, _, inbox) => {
                        if let Ok(mut q) = inbox.lock() {
                            q.push((name.clone(), bytes.clone()));
                        }
                        true
                    }
                    TabEngine::Slide(slide, _, _) => {
                        // DeckCraft drops inbox files whose id it did not issue itself via begin_external_file.
                        // Deliver straight to SlideApp so the picture is inserted onto the active slide.
                        slide.open_or_insert_bytes(&name, &bytes);
                        true
                    }
                    TabEngine::Sheet(_, _, _) => false,
                };
                if inserted {
                    self.tabs[idx].clock.note_edit(Instant::now());
                    self.show_tab(idx);
                    return;
                }
            }
        }
        let mut copied = false;
        let (doc_id, stored_name) = if bytes.is_empty() {
            (storage::unique_doc_id(), name)
        } else {
            match self.home.import_library_doc(&name, kind, "", &bytes) {
                Ok(entry) => {
                    copied = true;
                    entry
                }
                Err(err) => {
                    self.notify(format!("Opened \"{name}\" but could not keep a copy: {err}"));
                    (storage::unique_doc_id(), name)
                }
            }
        };
        let notice = format!("Opened \"{stored_name}\" as a copy in My documents. The original file will not change.");
        if self.open_with_content(kind, doc_id, stored_name, bytes, ctx).is_some() && copied {
            self.notify(notice);
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let closed = self.tabs.remove(idx);
        cancel_exports_for_tab(closed.id);
        self.recent_tabs.retain(|id| *id != closed.id);
        if self.tabs.is_empty() {
            self.active_tab_idx = None;
            self.show_home = true;
        } else if let Some(cur) = self.active_tab_idx {
            if cur == idx {
                self.active_tab_idx = Some(idx.min(self.tabs.len() - 1));
            } else if cur > idx {
                self.active_tab_idx = Some(cur - 1);
            }
        }
    }

    /// Closes a tab and throws away its unsaved work.
    fn discard_tab(&mut self, idx: usize) {
        if let Some(tab) = self.tabs.get(idx) {
            self.home.remove_recovery(&tab.doc_id);
        }
        self.close_tab(idx);
    }

    fn send_to_tab(&self, idx: usize, command: &str, params: serde_json::Value) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let body = json!({ "command": command, "params": params });
        match &tab.engine {
            TabEngine::Word(_, tx, _) => {
                let (req, _) = WordControlRequest::new("engine.execute", body);
                let _ = tx.send(req);
            }
            TabEngine::Slide(_, tx, _) => {
                let (req, _) = DeckControlRequest::new("engine.execute", body);
                let _ = tx.send(req);
            }
            TabEngine::Sheet(_, _, _) => {}
        }
    }

    /// Asks the editor in `idx` to write a file at `path`; the extension picks the format.
    /// Returns false when it already knows no file will arrive.
    fn send_write(&mut self, idx: usize, path: &str) -> bool {
        if let Some(TabEngine::Sheet(sheet, _, _)) = self.tabs.get_mut(idx).map(|t| &mut t.engine) {
            let Err(err) = write_workbook(sheet, path) else { return true };
            if let Ok(mut q) = staged_exports().lock() {
                q.retain(|item| item.path != Path::new(path));
            }
            report_save_error(&clean_export_filename(path), &err);
            return false;
        }
        let Some(tab) = self.tabs.get(idx) else { return false };
        let ext = storage::split_name(path).1.map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        match &tab.engine {
            TabEngine::Word(_, _, _) => {
                let command = match ext.as_str() {
                    "pdf" => "file.exportPdf",
                    "png" => "file.exportPng",
                    _ => "file.saveAs",
                };
                self.send_to_tab(idx, command, json!({ "path": path }));
            }
            TabEngine::Slide(_, tx, _) => {
                let method = if matches!(ext.as_str(), "pptx" | "potx") { "app.save" } else { "app.export" };
                let (req, _) = DeckControlRequest::new(method, json!({ "path": path }));
                let _ = tx.send(req);
            }
            TabEngine::Sheet(_, _, _) => {}
        }
        true
    }

    /// Enters a half-typed cell so that a save or export includes it.
    fn finish_cell_edit(&mut self, idx: usize) -> bool {
        if let Some(TabEngine::Sheet(sheet, _, _)) = self.tabs.get_mut(idx).map(|t| &mut t.engine) {
            if !sheet.commit_edit(0, 0, false, false) {
                self.notify("The cell being edited could not be entered. Fix it, then try again.");
                return false;
            }
        }
        true
    }

    fn request_export(&mut self, idx: usize, name: &str, delivery: ExportDelivery) {
        if !self.finish_cell_edit(idx) {
            return;
        }
        let Some(tab) = self.tabs.get(idx) else { return };
        let path = allocate_staged_export(name, delivery, tab.id, true);
        self.send_write(idx, &path);
    }

    fn request_library_save(&mut self, idx: usize, close_after: bool, tag: String) {
        if !self.finish_cell_edit(idx) {
            return;
        }
        let Some(tab) = self.tabs.get(idx) else { return };
        let name = tab.save_name();
        let path = working_path(tab.id, &name);
        stage_export(
            path.clone(),
            &name,
            ExportDelivery::SaveToLibrary { tag, close_after },
            tab.id,
            true,
        );
        if self.send_write(idx, &path.to_string_lossy()) {
            self.tabs[idx].clock.mark_clean();
            self.notify(format!("Saving \"{name}\"…"));
        }
    }

    fn request_snapshot(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get_mut(idx) else { return };
        // A pending save already covers the work.
        if has_pending_library_save(tab.id) {
            return;
        }
        if !std::mem::take(&mut tab.retry_snapshot) && !tab.has_changes() {
            tab.clock.mark_clean();
            return;
        }
        let name = tab.save_name();
        let path = working_path(tab.id, &name);
        stage_export(path.clone(), &name, ExportDelivery::Recovery, tab.id, true);
        let written = self.send_write(idx, &path.to_string_lossy());
        let tab = &mut self.tabs[idx];
        tab.clock.mark_clean();
        if !written {
            tab.mark_unsaved();
        }
    }

    fn run_autosave(&mut self, ctx: &egui::Context) {
        if !self.home.options.autosave_projects {
            return;
        }
        let now = Instant::now();
        for idx in 0..self.tabs.len() {
            if self.tabs[idx].clock.due(now, AUTOSAVE_IDLE, AUTOSAVE_MAX_WAIT) {
                self.request_snapshot(idx);
            }
        }
        if self.tabs.iter().any(|t| t.clock.is_dirty()) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// A file appearing at an editor path that nothing is waiting for was saved
    /// from inside the editor, so it belongs in the library.
    fn adopt_editor_saves(&mut self) {
        let Ok(paths) = EDITOR_PATHS.lock() else { return };
        let Ok(mut q) = staged_exports().lock() else { return };
        for (tab_id, path) in paths.iter() {
            let Some(idx) = self.tab_index(*tab_id) else { continue };
            let written = fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
            if written && !q.iter().any(|item| item.path == *path) {
                let tab_name = self.tabs[idx].save_name();
                let saved_name = path.file_name().and_then(|n| n.to_str()).unwrap_or(&tab_name);
                let extension = |name: &str| storage::split_name(name).1.map(|e| e.to_ascii_lowercase());
                // Another format must not replace the tab's library copy.
                let (display_name, delivery) = if extension(saved_name) == extension(&tab_name) {
                    (tab_name.clone(), ExportDelivery::SaveToLibrary { tag: String::new(), close_after: false })
                } else {
                    (saved_name.to_string(), ExportDelivery::SaveToDevice)
                };
                q.push(StagedExport {
                    path: path.clone(),
                    display_name,
                    delivery,
                    tab_id: *tab_id,
                    created_at: Instant::now(),
                    requested: true,
                    claimable: false,
                    seen: None,
                });
            }
        }
    }

    fn drain_staged_exports(&mut self, force: bool) {
        let errors = SAVE_ERRORS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        for error in errors {
            self.notify(error);
        }
        self.adopt_editor_saves();
        for outcome in collect_exports(force) {
            match outcome {
                ExportOutcome::Ready(item, bytes) => self.deliver_export(item, bytes),
                ExportOutcome::Failed(item) => self.export_failed(item),
            }
        }
    }

    fn export_failed(&mut self, item: StagedExport) {
        if let Some(idx) = self.tab_index(item.tab_id) {
            if matches!(item.delivery, ExportDelivery::SaveToLibrary { .. } | ExportDelivery::Recovery) {
                self.tabs[idx].mark_unsaved();
            }
        }
        let name = item.display_name;
        self.notify(match item.delivery {
            ExportDelivery::SaveToLibrary { .. } => {
                format!("\"{name}\" was NOT saved: the editor produced no file. The tab is still open.")
            }
            ExportDelivery::Recovery => format!("Could not make a recovery copy of \"{name}\"."),
            ExportDelivery::VerifyProtection => {
                format!("Could not confirm password protection for \"{name}\". Treat it as unprotected.")
            }
            _ => format!("Could not export \"{name}\": the editor produced no file."),
        });
    }

    fn deliver_export(&mut self, item: StagedExport, bytes: Vec<u8>) {
        let idx = self.tab_index(item.tab_id);
        let name = item.display_name;
        let is_docx = name.to_ascii_lowercase().ends_with(".docx");
        match item.delivery {
            ExportDelivery::SaveToLibrary { tag, close_after } => {
                let Some(idx) = idx else { return };
                let tab = &self.tabs[idx];
                let (old_id, old_name, kind, protected) =
                    (tab.doc_id.clone(), tab.file_name(), tab.kind, tab.is_protected());
                // A change of format makes a new entry, so the original file stays as it was.
                let converted = storage::split_name(&name).1 != storage::split_name(&old_name).1;
                let (doc_id, title) = if converted {
                    (storage::unique_doc_id(), name)
                } else {
                    (old_id.clone(), old_name.clone())
                };
                let note = match (converted, protected) {
                    (true, true) => format!(" The original \"{old_name}\", if listed there, still has NO password."),
                    (true, false) => format!(" The original \"{old_name}\" was not changed."),
                    _ if storage::loses_formatting(&title) => {
                        " Text files do not keep pictures and most formatting. Export as .docx to keep them.".into()
                    }
                    _ => String::new(),
                };
                match self.home.save_library_doc(&doc_id, &title, kind, &tag, &bytes) {
                    Ok(stored) => {
                        self.home.remove_recovery(&old_id);
                        self.tabs[idx].doc_id = doc_id.clone();
                        self.tabs[idx].title = stored.clone();
                        if protected && is_docx && !storage::is_ole_compound(&bytes) {
                            self.notify(format!("Saved \"{stored}\", but this copy is NOT password protected."));
                        } else {
                            self.notify(format!("Saved \"{stored}\" to My documents.{note}"));
                            if close_after && !self.tabs[idx].clock.is_dirty() {
                                self.close_tab(idx);
                            }
                            self.folder_copies.start(&mut self.home, &doc_id, &stored, bytes, note);
                        }
                    }
                    Err(err) => {
                        self.tabs[idx].mark_unsaved();
                        self.notify(format!("\"{title}\" was NOT saved: {err}. The tab is still open."));
                    }
                }
            }
            ExportDelivery::Recovery => {
                let Some(idx) = idx else { return };
                let tab = &self.tabs[idx];
                if tab.is_protected() && is_docx && !storage::is_ole_compound(&bytes) {
                    self.notify("Recovery copy skipped: it would not have been password protected.");
                } else if !self.home.write_recovery_snapshot(tab.kind, &tab.doc_id, &name, &bytes) {
                    self.tabs[idx].mark_unsaved();
                    self.notify(format!("Could not write a recovery copy of \"{name}\". Check free storage."));
                }
            }
            ExportDelivery::SaveToDevice => {
                if let Some(idx) = idx {
                    if self.tabs[idx].kind == SuiteKind::EclipseBreak && name.to_ascii_lowercase().ends_with(".xlsx") {
                        self.keep_workbook_copy(idx, &name, &bytes);
                    }
                }
                if let Err(err) = android_saf_bridge::launch_save_picker(&name, &bytes) {
                    self.notify(format!("Save failed: {err}"));
                }
            }
            ExportDelivery::ShareSheet(mime) => {
                if let Err(err) = android_saf_bridge::launch_share_file(&name, &mime, &bytes) {
                    self.notify(format!("Sharing failed: {err}"));
                }
            }
            ExportDelivery::PrintPdf => {
                if let Err(err) = android_saf_bridge::launch_print_pdf(&name, &bytes) {
                    self.notify(format!("Printing failed: {err}"));
                }
            }
            ExportDelivery::VerifyProtection => {
                let Some(idx) = idx else { return };
                if storage::is_ole_compound(&bytes) {
                    self.tabs[idx].protected = true;
                    self.home.remove_recovery(&self.tabs[idx].doc_id);
                    self.notify(format!(
                        "Password protection confirmed for \"{}\". Save it to My documents now: until then, the stored copy has no password.",
                        self.tabs[idx].title
                    ));
                } else {
                    self.notify(format!(
                        "Password protection did NOT apply to \"{}\". It would be saved without a password.",
                        self.tabs[idx].title
                    ));
                }
            }
        }
    }

    /// Records a workbook saved from Eclipse Break so it can be reopened.
    fn keep_workbook_copy(&mut self, idx: usize, saved_name: &str, bytes: &[u8]) {
        // A workbook imported as CSV or ODS keeps that entry and gets a new one.
        if !self.tabs[idx].title.to_ascii_lowercase().ends_with(".xlsx") {
            self.tabs[idx].doc_id = storage::unique_doc_id();
            self.tabs[idx].title = saved_name.to_string();
        }
        let (doc_id, title) = (self.tabs[idx].doc_id.clone(), self.tabs[idx].title.clone());
        match self.home.save_library_doc(&doc_id, &title, SuiteKind::EclipseBreak, "", bytes) {
            Ok(stored) => self.tabs[idx].title = stored,
            Err(err) => self.notify(format!("Could not keep a copy in My documents: {err}")),
        }
    }

    fn handle_back_pressed(&mut self) {
        if self.folder_copies.asking() {
            self.folder_copies.back(&mut self.home);
            return;
        }
        if self.folder_intro_open() {
            self.mark_folder_prompted();
            return;
        }
        // Priority: (1) modals -> (2) compact tools / drawer -> (3) context mini-bar -> (4) Draw Mode -> (5) Editor -> Home
        if self.pending_close_tab.is_some() {
            self.pending_close_tab = None;
            return;
        }
        if self.home.close_top_modal() {
            return;
        }
        if self.show_compact_tools {
            self.show_compact_tools = false;
            return;
        }
        if self.home.sidebar_open_compact {
            self.home.sidebar_open_compact = false;
            return;
        }
        if self.context_menu_pos.is_some() {
            self.context_menu_pos = None;
            return;
        }
        if self.draw_mode_active {
            self.draw_mode_active = false;
            return;
        }
        if !self.show_home {
            self.show_home = true;
        }
    }

    fn process_bridge_events(&mut self, ctx: &egui::Context) {
        let mut events = android_saf_bridge::drain_events();
        let accepted = self.home.options.accepted_terms_v1;
        if accepted && !self.deferred_events.is_empty() {
            let mut held = std::mem::take(&mut self.deferred_events);
            held.append(&mut events);
            events = held;
        }
        if events.is_empty() {
            return;
        }
        for ev in events {
            if !accepted
                && matches!(ev, NativeBridgeEvent::SwitchApp(_) | NativeBridgeEvent::FileOpened { .. })
            {
                self.deferred_events.push(ev);
                continue;
            }
            match ev {
                NativeBridgeEvent::FolderSave { req_id, status, detail } => {
                    self.folder_copies.finished(&mut self.home, req_id, status, &detail);
                }
                NativeBridgeEvent::BackPressed => {
                    self.handle_back_pressed();
                }
                NativeBridgeEvent::SystemThemeChanged(_) => {
                    self.apply_themes_to_all_tabs(ctx);
                }
                NativeBridgeEvent::UserFontsChanged => {
                    let data_dir = android_saf_bridge::internal_data_dir();
                    sync_unified_document_fonts(&data_dir, true);
                    self.unified_fonts = build_unified_font_definitions();
                    ctx.set_fonts(self.unified_fonts.clone());
                    ctx.request_repaint();
                }
                NativeBridgeEvent::AppPaused => {
                    // Snapshot unsaved work and flush the library without opening any dialogs.
                    if self.home.options.autosave_projects {
                        for idx in 0..self.tabs.len() {
                            if self.tabs[idx].clock.is_dirty() {
                                self.request_snapshot(idx);
                            }
                        }
                    }
                    self.flush_after_pause = true;
                    self.home.save_index();
                    self.home.save_options();
                }
                NativeBridgeEvent::SwitchApp(hint) => {
                    let kind = match hint {
                        APP_ECLIPSE_BREAK => SuiteKind::EclipseBreak,
                        APP_SLIDE_BREAK => SuiteKind::SlideBreak,
                        _ => SuiteKind::DocBreak,
                    };
                    let title = format!("Document.{}", kind.ext());
                    self.create_document(kind, &title, "blank", false, ctx);
                }
                NativeBridgeEvent::FileOpened {
                    app_hint,
                    req_id,
                    name,
                    bytes,
                } => {
                    let kind = match app_hint {
                        APP_ECLIPSE_BREAK => SuiteKind::EclipseBreak,
                        APP_SLIDE_BREAK => SuiteKind::SlideBreak,
                        _ => SuiteKind::DocBreak,
                    };
                    let requester = take_pick_requester();
                    if req_id > 0 {
                        let lower = name.to_ascii_lowercase();
                        let is_presentation = lower.ends_with(".pptx")
                            || lower.ends_with(".potx")
                            || lower.ends_with(".ppt")
                            || lower.ends_with(".odp");
                        let target = match requester {
                            Some(id) => self.tab_index(id),
                            None => self.active_tab_idx,
                        };
                        if requester.is_some() && target.is_none() {
                            self.notify("The document that asked for this file has been closed.");
                            continue;
                        }
                        if let Some(idx) = target {
                            if matches!(self.tabs[idx].engine, TabEngine::Slide(..)) && is_presentation {
                                // The editor replaces its content with this file, so the tab
                                // must stop saving over the previous document.
                                let (doc_id, stored) = self
                                    .home
                                    .import_library_doc(&name, SuiteKind::SlideBreak, "", &bytes)
                                    .unwrap_or_else(|_| (storage::unique_doc_id(), name.clone()));
                                let tab = &mut self.tabs[idx];
                                tab.doc_id = doc_id;
                                tab.title = stored;
                                tab.clock.mark_clean();
                                tab.protected = false;
                            }
                            match &mut self.tabs[idx].engine {
                                TabEngine::Sheet(_, _, pic_slot) if req_id == 1 => {
                                    if let Ok(mut s) = pic_slot.lock() {
                                        if let Some(pinbox) = s.take() {
                                            if let Ok(mut q) = pinbox.lock() {
                                                q.push((name, bytes));
                                            }
                                            continue;
                                        }
                                    }
                                }
                                TabEngine::Slide(_, _, inbox) => {
                                    if let Ok(mut q) = inbox.lock() {
                                        q.push(DeckInboxEvent::File(DeckInboxFile { id: req_id, name, bytes }));
                                    }
                                    continue;
                                }
                                _ => {}
                            }
                        }
                    }
                    self.open_imported_file(kind, name, bytes, requester, ctx);
                }
                NativeBridgeEvent::FileCancelled { app_hint, req_id } => {
                    let requester = take_pick_requester();
                    if app_hint == APP_SLIDE_BREAK {
                        let target = match requester {
                            Some(id) => self.tab_index(id),
                            None => self.active_tab_idx,
                        };
                        if let Some(tab) = target.and_then(|i| self.tabs.get(i)) {
                            if let TabEngine::Slide(_, _, inbox) = &tab.engine {
                                if let Ok(mut q) = inbox.lock() {
                                    q.push(DeckInboxEvent::Cancelled { id: req_id });
                                }
                            }
                        }
                    }
                }
            }
        }
        ctx.request_repaint();
    }

    /// The tab that the Home screen's actions for `kind` apply to, with a
    /// message when there is none.
    fn require_target(&mut self, kind: SuiteKind) -> Option<usize> {
        let target = self.target_tab(kind);
        if target.is_none() {
            self.notify(format!("Open a {} document first.", kind.label()));
        }
        target
    }

    /// Sends a library document somewhere as PDF, opening it first if needed.
    fn export_library_pdf(
        &mut self,
        doc: LibraryDoc,
        bytes: Vec<u8>,
        delivery: ExportDelivery,
        ctx: &egui::Context,
    ) {
        let stem = storage::split_name(&doc.name).0;
        let pdf_name = format!("{stem}.pdf");
        if let Some(idx) = self.tab_index_for_doc(&doc.id) {
            self.request_export(idx, &pdf_name, delivery);
            self.notify(format!("Preparing \"{}\"…", doc.name));
        } else if bytes.is_empty() {
            self.notify(format!("\"{}\" has no saved content yet.", doc.name));
        } else {
            let name = doc.name.clone();
            if let Some(tab_id) = self.open_with_content(doc.kind, doc.id, doc.name, bytes, ctx) {
                // Give the editor time to load the file before asking for the PDF.
                let due = Instant::now() + Duration::from_millis(800);
                self.pending_post_open_export = Some((due, tab_id, pdf_name, delivery));
                self.show_home = true;
                self.notify(format!("Preparing \"{name}\"…"));
            }
        }
    }

    fn handle_home_action(&mut self, action: HomeAction, ctx: &egui::Context) {
        match action {
            HomeAction::None => {}
            HomeAction::ThemesChanged => {
                self.apply_themes_to_all_tabs(ctx);
            }
            HomeAction::DocDeleted { id } => {
                if let Some(idx) = self.tab_index_for_doc(&id) {
                    self.close_tab(idx);
                }
            }
            HomeAction::DocRenamed { id, name } => {
                if let Some(idx) = self.tab_index_for_doc(&id) {
                    self.tabs[idx].title = name;
                }
            }
            HomeAction::ReloadUserFonts => {
                self.unified_fonts = build_unified_font_definitions();
                ctx.set_fonts(self.unified_fonts.clone());
                ctx.request_repaint();
            }
            HomeAction::LaunchTemplate {
                kind,
                param,
                is_theme,
                title,
            } => {
                self.create_document(kind, &title, param, is_theme, ctx);
            }
            HomeAction::OpenLibraryDoc { doc, bytes } => {
                self.open_with_content(doc.kind, doc.id, doc.name, bytes, ctx);
            }
            HomeAction::RestoreRecovery { kind, name, path } => {
                let Ok(bytes) = fs::read(&path) else {
                    self.notify("Could not read the recovery copy.");
                    return;
                };
                if !self.has_free_tab() {
                    return;
                }
                let (stem, ext) = storage::split_name(&name);
                let wanted = format!("{stem} (recovered).{}", ext.unwrap_or_else(|| kind.ext()));
                match self.home.import_library_doc(&wanted, kind, "", &bytes) {
                    Ok((doc_id, stored)) => {
                        // The content is now safe in the library.
                        UnifiedHomeState::remove_recovery_file(&path);
                        self.open_with_content(kind, doc_id, stored, bytes, ctx);
                    }
                    Err(err) => self.notify(format!("Could not restore: {err}")),
                }
            }
            HomeAction::ImportFromSaf => {
                self.launch_import_picker();
            }
            HomeAction::ExportFormat { kind, ext } => {
                if let Some(idx) = self.require_target(kind) {
                    let title = self.tabs[idx].file_name();
                    let name = format!("{}.{ext}", storage::split_name(&title).0);
                    self.request_export(idx, &name, ExportDelivery::SaveToDevice);
                    self.notify(format!("Exporting \"{name}\"…"));
                }
            }
            HomeAction::ShareNativeDoc { doc, bytes } => {
                if let Some(idx) = self.tab_index_for_doc(&doc.id) {
                    let name = self.tabs[idx].save_name();
                    self.request_export(idx, &name, ExportDelivery::SaveToDevice);
                    self.notify(format!("Saving \"{}\" via Android Files…", doc.name));
                } else if bytes.is_empty() {
                    self.notify(format!("\"{}\" has no saved content yet.", doc.name));
                } else if let Err(err) = android_saf_bridge::launch_save_picker(&doc.name, &bytes) {
                    self.notify(format!("Save failed: {err}"));
                }
            }
            HomeAction::SendToApp { doc, bytes } => {
                if let Some(idx) = self.tab_index_for_doc(&doc.id) {
                    let name = self.tabs[idx].save_name();
                    self.request_export(idx, &name, ExportDelivery::ShareSheet(mime_for_name(&name).into()));
                    self.notify(format!("Preparing \"{}\"…", doc.name));
                } else if bytes.is_empty() {
                    self.notify(format!("\"{}\" has no saved content yet.", doc.name));
                } else if let Err(err) = android_saf_bridge::launch_share_file(&doc.name, mime_for_name(&doc.name), &bytes) {
                    self.notify(format!("Sharing failed: {err}"));
                }
            }
            HomeAction::ShareLibraryDocAsPdf { doc, bytes } => {
                self.export_library_pdf(doc, bytes, ExportDelivery::SaveToDevice, ctx);
            }
            HomeAction::PrintLibraryDoc { doc, bytes } => {
                self.export_library_pdf(doc, bytes, ExportDelivery::PrintPdf, ctx);
            }
            HomeAction::PrintActiveDoc(kind) => {
                if let Some(idx) = self.require_target(kind) {
                    if kind == SuiteKind::DocBreak {
                        self.send_to_tab(idx, "file.print", json!({}));
                    }
                    self.show_tab(idx);
                }
            }
            HomeAction::SaveActiveToLibrary { kind, tag } => {
                if let Some(idx) = self.require_target(kind) {
                    self.request_library_save(idx, false, tag);
                }
            }
            HomeAction::SaveActiveToDevice(kind) => {
                if let Some(idx) = self.require_target(kind) {
                    let name = self.tabs[idx].save_name();
                    self.request_export(idx, &name, ExportDelivery::SaveToDevice);
                }
            }
            HomeAction::EncryptDoc(pw) => {
                if let Some(idx) = self.require_target(SuiteKind::DocBreak) {
                    self.send_to_tab(idx, "file.encrypt", json!({ "password": pw }));
                    // Confirm with a test save rather than assuming the command worked.
                    let title = self.tabs[idx].file_name();
                    let name = format!("{}.docx", storage::split_name(&title).0);
                    self.request_export(idx, &name, ExportDelivery::VerifyProtection);
                    self.notify(format!("Applying a password to \"{title}\"…"));
                }
            }
            HomeAction::UpdateDocProperties {
                title,
                subject,
                author,
                keywords,
                category,
            } => {
                if let Some(idx) = self.require_target(SuiteKind::DocBreak) {
                    self.send_to_tab(
                        idx,
                        "file.properties",
                        json!({
                            "title": title,
                            "subject": subject,
                            "author": author,
                            "keywords": keywords,
                            "category": category,
                        }),
                    );
                    self.tabs[idx].mark_unsaved();
                    let name = self.tabs[idx].title.clone();
                    self.notify(format!("Sent the properties to \"{name}\". Save it to keep them."));
                }
            }
        }
    }

    /// Suite-level hardware keyboard shortcuts (ideal for OnePlus Pad 3 + external keyboard).
    /// Runs before the editors draw so they cannot consume these keys first.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (kb_save, kb_close, kb_next_tab, kb_prev_tab, kb_new) = ctx.input_mut(|i| {
            // Shifted combinations such as Ctrl+Shift+S stay with the editor.
            let plain = !i.modifiers.shift;
            let save = plain && i.consume_key(Modifiers::COMMAND, Key::S);
            let close = plain && i.consume_key(Modifiers::COMMAND, Key::W);
            let prev = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab);
            let next = !prev && i.consume_key(Modifiers::COMMAND, Key::Tab);
            let new_doc = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
            (save, close, next, prev, new_doc)
        });
        if kb_save && !self.show_home {
            if let Some(idx) = self.active_tab_idx {
                let tag = self.home.tag_filter.clone().unwrap_or_default();
                self.request_library_save(idx, false, tag);
            }
        }
        if kb_close && !self.show_home {
            if let Some(idx) = self.active_tab_idx {
                self.pending_close_tab = self.tabs.get(idx).map(|t| t.id);
            }
        }
        if (kb_next_tab || kb_prev_tab) && self.tabs.len() > 1 {
            let len = self.tabs.len();
            let cur = self.active_tab_idx.unwrap_or(0);
            let next_idx = if kb_prev_tab { (cur + len - 1) % len } else { (cur + 1) % len };
            self.show_tab(next_idx);
        }
        if kb_new {
            self.show_home = true;
            self.home.show_create_modal = true;
            self.home.sidebar_open_compact = false;
            self.show_compact_tools = false;
        }
    }

    /// Save and export messages must be visible while editing, not only on Home.
    fn render_editor_notice(&mut self, ctx: &egui::Context, bottom_pad: f32) {
        self.home.tick_banner(ctx);
        let Some(message) = self.home.status_banner.clone() else { return };
        let screen = ctx.content_rect();
        let width = (screen.width() - 24.0).clamp(240.0, 520.0);
        let pos = pos2(screen.left() + 12.0, (screen.bottom() - bottom_pad - 84.0).max(80.0));
        let glass = self.home.glass();
        let mut dismiss = false;
        Area::new(Id::unique("ob_editor_notice"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                glass.floating_bar(ui, |bar| {
                    bar.set_max_width(width);
                    bar.horizontal_wrapped(|h| {
                        h.label(RichText::new(message).size(12.5).color(Color32::WHITE));
                        if h.small_button("Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            self.home.status_banner = None;
        }
    }

    /// Phones get a smaller UI inside the editors so the desktop-style toolbars fit.
    /// Home, and tablets (shortest side 600 dp or more), stay at 1.0.
    fn desired_ui_scale(&self) -> f32 {
        let (os_w, os_h) = android_saf_bridge::screen_size_dp();
        let is_phone_device = os_w > 100.0 && os_h > 100.0 && os_w.min(os_h) < 600.0;
        if self.show_home || self.active_tab_idx.is_none() || !is_phone_device {
            return 1.0;
        }
        let (target_w, target_h) = self.home.options.phone_scale.target_dims();
        (os_w / target_w).min(os_h / target_h).clamp(0.46, 1.0)
    }

    /// GridCraft does not ask Android for the keyboard when a cell is tapped, so the suite does.
    fn show_keyboard_for_cells(&mut self, ctx: &egui::Context) {
        // Waits until the editor has finished closing the previous cell, which hides the keyboard.
        const SETTLE: Duration = Duration::from_millis(150);
        if self.touch_keyboard_locked || self.draw_mode_active || self.pending_close_tab.is_some() {
            self.cell_keyboard_due = None;
            return;
        }
        let Some(TabEngine::Sheet(sheet, _, _)) = self.active_tab_idx.and_then(|i| self.tabs.get(i)).map(|t| &t.engine) else {
            self.cell_keyboard_due = None;
            return;
        };
        let cells = sheet.grid.cells_rect.filter(|_| sheet.dialog.is_none() && sheet.backstage.is_none());
        let tapped = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| cells.is_some_and(|c| c.contains(p)))
        });
        if tapped {
            self.cell_keyboard_due = Some(Instant::now() + SETTLE);
        }
        match self.cell_keyboard_due {
            Some(due) if Instant::now() >= due => {
                self.cell_keyboard_due = None;
                self.android_app.show_soft_input(true);
            }
            Some(_) => ctx.request_repaint_after(SETTLE),
            None => {}
        }
    }

    fn render_context_mini_bar(&mut self, ctx: &egui::Context) {
        let Some(pos) = self.context_menu_pos else { return };
        let screen_w = ctx.content_rect().width().max(320.0);
        let max_bar_w = (screen_w - 24.0).min(360.0);
        // In a spreadsheet the bar goes below the finger when it would cover the ribbon.
        let cells_top = match self.active_tab_idx.and_then(|i| self.tabs.get(i)).map(|t| &t.engine) {
            Some(TabEngine::Sheet(sheet, _, _)) => sheet.grid.cells_rect.map_or(0.0, |r| r.top()),
            _ => 0.0,
        };
        let above = (pos.y - 54.0).max(70.0);
        let anchor = pos2(
            (pos.x - max_bar_w * 0.5).clamp(12.0, (screen_w - max_bar_w - 12.0).max(12.0)),
            if above < cells_top { pos.y.max(cells_top) + 28.0 } else { above },
        );
        let mut dismiss = false;
        let active_kind = self.active_tab_idx.and_then(|i| self.tabs.get(i)).map(|t| t.kind);

        let area_resp = Area::new(Id::unique("ob_context_mini_bar"))
            .fixed_pos(anchor)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                self.home.glass().floating_bar(ui, |bar| {
                        bar.set_max_width(max_bar_w);
                        bar.horizontal_wrapped(|h| {
                            let c = Color32::WHITE;
                            if h.button(RichText::new("Cut").size(12.5).color(c)).clicked() {
                                self.pending_synthetic_events.push(Event::Cut);
                                dismiss = true;
                            }
                            if h.button(RichText::new("Copy").size(12.5).color(c)).clicked() {
                                self.pending_synthetic_events.push(Event::Copy);
                                dismiss = true;
                            }
                            if h.button(RichText::new("Paste").size(12.5).color(c)).clicked() {
                                let text = android_saf_bridge::clipboard_get();
                                if !text.is_empty() {
                                    self.pending_synthetic_events.push(Event::Paste(text));
                                }
                                dismiss = true;
                            }
                            if h.button(RichText::new("A-").size(12.5).color(c)).clicked() {
                                self.pending_canvas_zoom = Some(0.90);
                            }
                            if h.button(RichText::new("A+").size(12.5).color(c)).clicked() {
                                self.pending_canvas_zoom = Some(1.10);
                            }
                            if let Some(kind) = active_kind {
                                if kind == SuiteKind::DocBreak || kind == SuiteKind::SlideBreak {
                                    if h.button(RichText::new("Comment").size(12.5).color(c)).clicked() {
                                        let cmd = if kind == SuiteKind::SlideBreak { "insert.comment" } else { "review.newComment" };
                                        if let Some(idx) = self.active_tab_idx {
                                            self.send_to_tab(idx, cmd, json!({}));
                                        }
                                        dismiss = true;
                                    }
                                }
                            }
                            if h.button(RichText::new("×").size(13.0).color(Color32::from_rgb(148, 163, 184))).clicked() {
                                dismiss = true;
                            }
                        });
                    });
            });

        let tapped_outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .map(|p| !area_resp.response.rect.contains(p))
                    .unwrap_or(false)
        });
        if dismiss || tapped_outside {
            self.context_menu_pos = None;
        }
    }
}

/// Shrinks the whole UI by changing the display density egui is told about.
///
/// The editors set egui's zoom factor themselves, which cancelled a zoom set here.
/// Density is separate from that setting. Returns the scale that was applied.
fn scale_raw_input(raw: &mut egui::RawInput, scale: f32) -> f32 {
    let viewport_id = raw.viewport_id;
    let Some(viewport) = raw.viewports.get_mut(&viewport_id) else {
        return 1.0;
    };
    let native = viewport.native_pixels_per_point.unwrap_or(1.0);
    viewport.native_pixels_per_point = Some(native * scale);

    let unscale = |p: Pos2| pos2(p.x / scale, p.y / scale);
    if let Some(rect) = raw.screen_rect.as_mut() {
        *rect = egui::Rect::from_min_max(unscale(rect.min), unscale(rect.max));
    }
    for event in &mut raw.events {
        match event {
            Event::PointerMoved(pos) => *pos = unscale(*pos),
            Event::PointerButton { pos, .. } | Event::Touch { pos, .. } => *pos = unscale(*pos),
            Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => {
                *delta = vec2(delta.x / scale, delta.y / scale);
            }
            _ => {}
        }
    }
    scale
}

impl eframe::App for OfficeBreakPcSuite {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_bridge_events(ctx);
        self.drain_staged_exports(false);
        self.run_autosave(ctx);
        if !self.show_home {
            if let Some(id) = self.active_tab_idx.and_then(|i| self.tabs.get(i)).map(|t| t.id) {
                self.touch_recent(id);
            }
        }
        for kind in [SuiteKind::DocBreak, SuiteKind::EclipseBreak, SuiteKind::SlideBreak] {
            let name = self.target_tab(kind).map(|i| self.tabs[i].title.clone());
            self.home.export_targets[kind as usize] = name;
        }

        if let Some(pos) = self.touch_gestures.context_menu_trigger.take() {
            self.context_menu_pos = Some(pos);
        }

        // Draw one more frame when the screen changes so the new scale is applied at once.
        if (self.desired_ui_scale() - self.applied_zoom).abs() > 0.001 {
            ctx.request_repaint();
        }

        // Keep Android Back priority flag synchronized without blocking UI thread
        let can_consume_back = self.pending_close_tab.is_some()
            || self.folder_panel_open()
            || self.home.has_open_modal()
            || self.show_compact_tools
            || self.home.sidebar_open_compact
            || self.context_menu_pos.is_some()
            || self.draw_mode_active
            || !self.show_home;
        android_saf_bridge::set_has_back_target(can_consume_back);

        for tab in &mut self.tabs {
            match &mut tab.engine {
                TabEngine::Word(w, _, _) => w.logic(ctx),
                TabEngine::Sheet(s, _, _) => s.logic(ctx),
                TabEngine::Slide(d, _, _) => d.logic(ctx),
            }
        }
        if std::mem::take(&mut self.flush_after_pause) {
            // The app may not get another frame, so collect what the editors just wrote.
            self.drain_staged_exports(true);
            android_saf_bridge::pause_handled();
        }
        let unsaved = has_pending_exports()
            || (self.home.options.autosave_projects && self.tabs.iter().any(|t| t.clock.is_dirty()));
        android_saf_bridge::set_has_unsaved(unsaved);
        if let Some((due, tab_id, name, delivery)) = self.pending_post_open_export.take() {
            if Instant::now() < due {
                self.pending_post_open_export = Some((due, tab_id, name, delivery));
                ctx.request_repaint_after(Duration::from_millis(100));
            } else if let Some(idx) = self.tab_index(tab_id) {
                self.request_export(idx, &name, delivery);
                ctx.request_repaint();
            }
        }
        if has_pending_exports() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        ensure_unified_fonts(ctx, &self.unified_fonts);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Scale first, so gestures and the editors all see the same coordinates.
        self.applied_zoom = scale_raw_input(raw, self.desired_ui_scale());
        // A save folder panel takes all input, so typing a name cannot reach the document.
        if !self.show_home && !self.folder_panel_open() {
            if let Some(factor) = self.pending_canvas_zoom.take() {
                raw.events.push(Event::Zoom(factor));
            }
            raw.events.retain(|e| !matches!(e, Event::Ime(egui::ImeEvent::Commit(t)) if t.is_empty()));
            if !self.pending_synthetic_events.is_empty() {
                raw.events.extend(self.pending_synthetic_events.drain(..));
            }
            self.touch_gestures.process_raw_input(raw, self.draw_mode_active);
            // Anything that can change a document counts; scrolling gestures were removed above.
            let may_edit = raw.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Text(_)
                        | Event::Paste(_)
                        | Event::Cut
                        | Event::Ime(_)
                        | Event::Key { pressed: true, .. }
                        | Event::PointerButton { pressed: false, .. }
                )
            });
            if let Some(tab) = self.active_tab_mut() {
                if may_edit {
                    tab.clock.note_edit(Instant::now());
                }
                match &mut tab.engine {
                    TabEngine::Word(w, _, _) => w.raw_input_hook(ctx, raw),
                    TabEngine::Sheet(s, _, _) => s.raw_input_hook(ctx, raw),
                    TabEngine::Slide(d, _, _) => d.raw_input_hook(ctx, raw),
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let zoom = self.applied_zoom.max(0.46);
        // A folder chosen in Settings also answers the one-time offer.
        if !self.home.options.save_folder_prompted && android_saf_bridge::save_folder_name().is_some() {
            self.mark_folder_prompted();
        }
        let folder_panel = self.folder_panel_open();
        if self.home.options.accepted_terms_v1 && !folder_panel {
            self.handle_shortcuts(ui.ctx());
        }
        let top_inset_dp = android_saf_bridge::inset_top_dp().clamp(18, 64) as f32;
        let top_pad = (top_inset_dp / zoom).round().clamp(18.0, 120.0) as i8;
        let screen_rect = ui.ctx().content_rect();
        let screen_w = screen_rect.width();
        let is_phone = android_saf_bridge::is_phone_device();
        let is_compact = screen_w < 680.0;
        if !is_compact {
            self.show_compact_tools = false;
        }
        if !is_phone {
            self.home.sidebar_open_compact = false;
        }
        // Phones: keep the suite's own controls near 36 dp even when the editor is scaled down.
        let touch = if is_phone { (36.0 / zoom).round().clamp(28.0, 64.0) } else { 28.0 };
        let close_size = if is_phone { vec2(touch * 0.9, touch * 0.9) } else { vec2(22.0, 20.0) };
        let tier = self.home.effective_silica_tier();
        let pal = SilicaPalette::from_tier(tier);
        let glass = self.home.glass();
        let floating = tier.is_gpu();
        let on_home = self.show_home || folder_panel;
        if on_home {
            molten_silica::paint_ambient_backdrop(ui.ctx(), tier, self.home.options.reduce_motion);
        } else if floating {
            // Behind the bar only; the editor covers the rest. Kept still to save battery while typing.
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            painter.rect_filled(screen_rect, 0.0, pal.bg_canvas);
        }
        // On the shader tiers the bar floats as a glass slab below the status bar.
        let top_bg = if floating && on_home { Color32::TRANSPARENT } else { pal.bg_topbar };
        let side_pad = if is_compact { 8 } else { 10 };
        let bar_frame = if floating {
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(side_pad - 2, 4))
                .outer_margin(Margin { left: 6, right: 6, top: top_pad, bottom: if on_home { 0 } else { 5 } })
        } else {
            egui::Frame::NONE
                .fill(top_bg)
                .stroke(Stroke::new(1.0, pal.border_subtle))
                .inner_margin(Margin { left: side_pad, right: side_pad, top: top_pad, bottom: 4 })
        };
        let top_resp = egui::Panel::top("office_break_suite_switcher")
            .show_separator_line(!floating)
            .frame(bar_frame)
            .show(ui, |bar| {
                let bar_slot = bar.painter().add(egui::Shape::Noop);
                let prev_vis = bar.style().visuals.clone();
                bar.style_mut().visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
                bar.style_mut().visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(96, 165, 250));
                bar.style_mut().visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 41, 59);
                bar.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 41, 59);

                let mut close_idx: Option<usize> = None;
                let mut swap_pair: Option<(usize, usize)> = None;

                // The row height is fixed up front so every control is centred on one line.
                let row_w = bar.available_width();
                let row_h = (touch + 4.0).max(close_size.y + 8.0);
                bar.allocate_ui_with_layout(vec2(row_w, row_h), Layout::left_to_right(Align::Center), |h| {
                    h.set_min_height(row_h);
                    h.spacing_mut().item_spacing.x = if is_compact { 5.0 } else { 6.0 };
                    let mut track = glass.track(h);

                    if is_phone && self.show_home {
                        let menu_active = self.home.sidebar_open_compact;
                        let menu_btn = egui::Button::new(
                            RichText::new(if menu_active { "×" } else { "☰" })
                                .size(15.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .min_size(vec2(touch.max(30.0), touch));
                        let menu_fill = if menu_active {
                            Color32::from_rgb(37, 99, 235)
                        } else {
                            Color32::from_rgb(30, 41, 59)
                        };
                        if glass.button(h, menu_btn, 10, Some(menu_fill)).clicked() {
                            self.home.sidebar_open_compact = !self.home.sidebar_open_compact;
                            self.show_compact_tools = false;
                        }
                    }

                    let home_lbl = if is_compact && screen_w < 370.0 { "🏠" } else { "🏠  Home" };
                    let home_min_w = if is_compact && screen_w < 370.0 { 36.0 } else if is_compact { 68.0 } else { 76.0 };
                    let home_btn = egui::Button::new(
                        RichText::new(home_lbl).strong().color(if self.show_home {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(203, 213, 225)
                        }),
                    )
                    .min_size(vec2(home_min_w, touch));
                    let home_fill = if self.show_home {
                        Color32::from_rgb(37, 99, 235)
                    } else {
                        Color32::from_rgb(24, 33, 56)
                    };
                    if glass.choice(h, &mut track, home_btn, 14, self.show_home, home_fill).clicked() {
                        self.show_home = true;
                        self.context_menu_pos = None;
                        self.show_compact_tools = false;
                    }

                    // Strictly reserve width for right-side controls so the middle tab strip
                    // clips cleanly and NEVER overlaps Home or right-side buttons.
                    let right_reserve = if is_compact { touch + 14.0 } else { 316.0 };
                    let mid_w = (h.available_width() - right_reserve).max(48.0);

                    h.allocate_ui_with_layout(
                        vec2(mid_w, row_h),
                        Layout::left_to_right(Align::Center),
                        |mid| {
                            ScrollArea::horizontal()
                                .id_salt("ob_pill_tab_strip")
                                .max_width(mid_w)
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .show(mid, |strip| {
                                    strip.spacing_mut().interact_size.y = row_h - 2.0;
                                    strip.horizontal(|th| {
                                        th.spacing_mut().item_spacing.x = 6.0;
                                        if self.tabs.is_empty() {
                                            for (kind, lbl) in [
                                                (SuiteKind::DocBreak, "W + Doc"),
                                                (SuiteKind::EclipseBreak, "X + Sheet"),
                                                (SuiteKind::SlideBreak, "P + Slide"),
                                            ] {
                                                let (_, col) = kind.badge();
                                                let new_btn = egui::Button::new(RichText::new(lbl).size(12.0).strong().color(col))
                                                    .min_size(vec2(0.0, 26.0));
                                                if glass.button(th, new_btn, 14, None).clicked() {
                                                    let name = format!("Document.{}", kind.ext());
                                                    self.create_document(kind, &name, "blank", false, th.ctx());
                                                }
                                            }
                                        } else {
                                            for i in 0..self.tabs.len() {
                                                let tab_id = self.tabs[i].id;
                                                let tab_kind = self.tabs[i].kind;
                                                let tab_title = self.tabs[i].title.clone();
                                                let is_active = !self.show_home && self.active_tab_idx == Some(i);
                                                let (badge, badge_col) = tab_kind.badge();
                                                let pill_slot = th.painter().add(egui::Shape::Noop);
                                                let fill = if floating {
                                                    Color32::TRANSPARENT
                                                } else {
                                                    pal.tab_pill_fill(is_active, badge_col)
                                                };
                                                let stroke = if floating {
                                                    Stroke::NONE
                                                } else if is_active {
                                                    Stroke::new(1.2, badge_col)
                                                } else {
                                                    Stroke::new(1.0, Color32::from_rgb(42, 56, 88))
                                                };
                                                let pill_resp = egui::Frame::new()
                                                    .fill(fill)
                                                    .stroke(stroke)
                                                    .corner_radius(CornerRadius::same(16))
                                                    .inner_margin(Margin::symmetric(8, 3))
                                                    .show(th, |pill| {
                                                        // Centre the title on the close button.
                                                        pill.spacing_mut().interact_size.y = close_size.y;
                                                        pill.horizontal(|ph| {
                                                            let badge_text = if floating && is_active { Color32::WHITE } else { badge_col };
                                                            ph.label(RichText::new(badge).strong().size(12.0).color(badge_text));
                                                            let max_chars = if is_compact { 10 } else { 14 };
                                                            let short_title: String = if tab_title.chars().count() > max_chars {
                                                                format!("{}…", tab_title.chars().take(max_chars - 1).collect::<String>())
                                                            } else {
                                                                tab_title.clone()
                                                            };
                                                            let title_resp = ph.add(
                                                                egui::Button::new(RichText::new(&short_title).size(12.0).color(Color32::WHITE))
                                                                    .frame(false)
                                                                    .sense(egui::Sense::click_and_drag()),
                                                            );
                                                            if title_resp.clicked() {
                                                                self.show_tab(i);
                                                            }
                                                            if title_resp.drag_started() {
                                                                self.dragging_tab_id = Some(tab_id);
                                                            }
                                                            if self.dragging_tab_id == Some(tab_id) && title_resp.dragged() {
                                                                let dx = title_resp.drag_delta().x;
                                                                if dx > 18.0 && i + 1 < self.tabs.len() {
                                                                    swap_pair = Some((i, i + 1));
                                                                } else if dx < -18.0 && i > 0 {
                                                                    swap_pair = Some((i, i - 1));
                                                                }
                                                            }
                                                            if title_resp.drag_stopped() && self.dragging_tab_id == Some(tab_id) {
                                                                self.dragging_tab_id = None;
                                                            }
                                                            if ph
                                                                .add(
                                                                    egui::Button::new(
                                                                        RichText::new("×").size(13.0).strong().color(Color32::from_rgb(203, 213, 225)),
                                                                    )
                                                                    .fill(Color32::from_rgb(38, 52, 84))
                                                                    .corner_radius(CornerRadius::same(10))
                                                                    .min_size(close_size),
                                                                )
                                                                .clicked()
                                                            {
                                                                close_idx = Some(i);
                                                            }
                                                        });
                                                    })
                                                    .response;
                                                // Keeps the highlight inside the strip when the tab is scrolled half out.
                                                let shown = pill_resp.rect.intersect(th.clip_rect());
                                                if floating && is_active && shown.is_positive() {
                                                    track.select(shown, badge_col.gamma_multiply(0.62).to_opaque());
                                                } else if floating && !is_active {
                                                    glass.fill_slot(th, pill_slot, pill_resp.rect, 14, None);
                                                } else if is_active {
                                                    molten_silica::paint_sliding_tab_highlight(
                                                        th,
                                                        pill_resp.rect,
                                                        badge_col,
                                                        tier,
                                                        self.home.options.reduce_motion,
                                                    );
                                                }
                                            }
                                        }
                                    });
                                });
                        },
                    );

                    h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                        let btn_col = Color32::from_rgb(226, 232, 240);
                        if is_compact {
                            let tools_btn = egui::Button::new(
                                RichText::new("•••").size(12.0).strong().color(Color32::WHITE),
                            )
                            .min_size(vec2(touch.max(34.0), touch));
                            let tools_fill = if self.show_compact_tools {
                                Color32::from_rgb(37, 99, 235)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            };
                            if glass.button(rt, tools_btn, 10, Some(tools_fill)).clicked() {
                                self.show_compact_tools = !self.show_compact_tools;
                                self.home.sidebar_open_compact = false;
                            }
                        } else {
                            let kbd_label = if self.touch_keyboard_locked { "🔒 Kbd" } else { "🔓 Kbd" };
                            let kbd_fill = if self.touch_keyboard_locked {
                                Color32::from_rgb(153, 27, 27)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            };
                            if glass.button(rt, egui::Button::new(RichText::new(kbd_label).size(12.0).color(Color32::WHITE)), 12, Some(kbd_fill)).clicked() {
                                self.touch_keyboard_locked = !self.touch_keyboard_locked;
                                if self.touch_keyboard_locked {
                                    self.android_app.hide_soft_input(true);
                                } else {
                                    self.android_app.show_soft_input(true);
                                }
                            }
                            let draw_fill = if self.draw_mode_active {
                                Color32::from_rgb(217, 119, 6)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            };
                            if glass.button(rt, egui::Button::new(RichText::new("Draw").size(12.0).color(Color32::WHITE)), 10, Some(draw_fill)).clicked() {
                                self.draw_mode_active = !self.draw_mode_active;
                            }
                            if glass.button(rt, egui::Button::new(RichText::new("A+").size(12.0).color(btn_col)), 10, None).clicked() {
                                self.pending_canvas_zoom = Some(1.12);
                            }
                            if glass.button(rt, egui::Button::new(RichText::new("A-").size(12.0).color(btn_col)), 10, None).clicked() {
                                self.pending_canvas_zoom = Some(0.88);
                            }
                            if glass.button(rt, egui::Button::new(RichText::new("PDF").size(12.0).color(btn_col)), 10, None).clicked() {
                                if let Some(idx) = self.active_tab_idx {
                                    if let Some(t) = self.tabs.get(idx) {
                                        self.home.active_export_kind = t.kind;
                                        self.home.active_doc_name = t.title.clone();
                                    }
                                }
                                self.home.section = HomeSection::ExportPrint;
                                self.show_home = true;
                            }
                            if glass.button(rt, egui::Button::new(RichText::new("Open").size(12.0).color(btn_col)), 10, None).clicked() {
                                self.launch_import_picker();
                            }
                        }
                    });
                    glass.flow(h, Id::unique("ob_flow_tabs"), track, 14);
                });

                bar.style_mut().visuals = prev_vis;
                let slab = bar.min_rect().expand2(vec2(f32::from(side_pad - 2), 4.0));
                glass.fill_slot(bar, bar_slot, slab, 16, None);

                if let Some((a, b)) = swap_pair {
                    self.tabs.swap(a, b);
                    if self.active_tab_idx == Some(a) {
                        self.active_tab_idx = Some(b);
                    } else if self.active_tab_idx == Some(b) {
                        self.active_tab_idx = Some(a);
                    }
                }
                if let Some(ci) = close_idx {
                    self.pending_close_tab = self.tabs.get(ci).map(|t| t.id);
                }
            });
        let top_bar_bottom = top_resp.response.rect.bottom();
        // Keep content clear of the navigation bar and the on-screen keyboard.
        let bottom_pad = (android_saf_bridge::inset_bottom_dp().max(android_saf_bridge::inset_ime_dp()) as f32
            / zoom)
            .round();
        if bottom_pad >= 1.0 {
            egui::Panel::bottom("ob_system_bottom_inset")
                .show_separator_line(!floating)
                .exact_size(bottom_pad)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(top_bg))
                .show(ui, |_| {});
        }

        if is_compact && self.show_compact_tools {
            let pop_w = (screen_w - 20.0).min(290.0);
            let pop_pos = pos2((screen_w - pop_w - 10.0).max(10.0), top_bar_bottom + 6.0);
            let mut dismiss_tools = false;
            let pop_resp = Area::new(Id::unique("ob_compact_tools_popover"))
                .fixed_pos(pop_pos)
                .order(Order::Foreground)
                .show(ui.ctx(), |pui| {
                    glass.floating_bar(pui, |box_ui| {
                        box_ui.set_max_width(pop_w);
                        box_ui.horizontal_wrapped(|h| {
                            h.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            let btn_col = Color32::from_rgb(226, 232, 240);
                            if h.add(egui::Button::new(RichText::new("Open").size(12.5).color(btn_col)).corner_radius(CornerRadius::same(8))).clicked() {
                                self.launch_import_picker();
                                dismiss_tools = true;
                            }
                            if h.add(egui::Button::new(RichText::new("PDF").size(12.5).color(btn_col)).corner_radius(CornerRadius::same(8))).clicked() {
                                if let Some(idx) = self.active_tab_idx {
                                    if let Some(t) = self.tabs.get(idx) {
                                        self.home.active_export_kind = t.kind;
                                        self.home.active_doc_name = t.title.clone();
                                    }
                                }
                                self.home.section = HomeSection::ExportPrint;
                                self.show_home = true;
                                dismiss_tools = true;
                            }
                            if h.add(egui::Button::new(RichText::new("A-").size(12.5).color(btn_col)).corner_radius(CornerRadius::same(8))).clicked() {
                                self.pending_canvas_zoom = Some(0.88);
                            }
                            if h.add(egui::Button::new(RichText::new("A+").size(12.5).color(btn_col)).corner_radius(CornerRadius::same(8))).clicked() {
                                self.pending_canvas_zoom = Some(1.12);
                            }
                            let draw_fill = if self.draw_mode_active {
                                Color32::from_rgb(217, 119, 6)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            };
                            if h.add(egui::Button::new(RichText::new("Draw").size(12.5).color(Color32::WHITE)).fill(draw_fill).corner_radius(CornerRadius::same(8))).clicked() {
                                self.draw_mode_active = !self.draw_mode_active;
                                dismiss_tools = true;
                            }
                            let kbd_label = if self.touch_keyboard_locked { "🔒 Kbd" } else { "🔓 Kbd" };
                            let kbd_fill = if self.touch_keyboard_locked {
                                Color32::from_rgb(153, 27, 27)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            };
                            if h.add(egui::Button::new(RichText::new(kbd_label).size(12.5).color(Color32::WHITE)).fill(kbd_fill).corner_radius(CornerRadius::same(8))).clicked() {
                                self.touch_keyboard_locked = !self.touch_keyboard_locked;
                                if self.touch_keyboard_locked {
                                    self.android_app.hide_soft_input(true);
                                } else {
                                    self.android_app.show_soft_input(true);
                                }
                                dismiss_tools = true;
                            }
                        });
                    });
                });
            let tapped_outside = ui.ctx().input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .map(|p| !pop_resp.response.rect.contains(p) && p.y > top_bar_bottom)
                        .unwrap_or(false)
            });
            if dismiss_tools || tapped_outside {
                self.show_compact_tools = false;
            }
        }

        if self.touch_keyboard_locked && !self.show_home && !folder_panel {
            self.android_app.hide_soft_input(true);
        }

        if !self.home.options.accepted_terms_v1 {
            self.show_home = true;
        }
        if self.show_home || self.active_tab_idx.is_none() {
            self.home.folder_panel_open = folder_panel;
            let act = self.home.ui(ui);
            self.handle_home_action(act, ui.ctx());
        } else if folder_panel {
            // The editor is not drawn while a panel is up.
            let tier = self.home.effective_silica_tier();
            let options = &self.home.options;
            molten_silica::render_modal_blocker(ui.ctx(), true, options.modal_dim_backdrop, tier, options.reduce_motion);
        } else if let Some(tab) = self.active_tab_mut() {
            match &mut tab.engine {
                TabEngine::Word(w, _, _) => w.ui(ui),
                TabEngine::Sheet(s, _, _) => s.ui(ui),
                TabEngine::Slide(d, _, _) => d.ui(ui),
            }
            self.show_keyboard_for_cells(ui.ctx());
            // The mini bar would cover the Close Tab dialog.
            if self.pending_close_tab.is_some() {
                self.context_menu_pos = None;
            }
            self.render_context_mini_bar(ui.ctx());
            self.render_editor_notice(ui.ctx(), bottom_pad);
        }
        // Unsaved-changes Close Tab confirmation modal (Molten Silica Foreground)
        if let Some(tab_id) = self.pending_close_tab {
            if let Some(target_idx) = self.tab_index(tab_id) {
                let tab_title = self.tabs[target_idx].title.clone();
                let max_w = (ui.ctx().content_rect().width() - 24.0).clamp(260.0, 380.0);
                let mut do_save_close = false;
                let mut do_discard_close = false;
                let mut do_cancel = false;
                let tier = self.home.effective_silica_tier();
                let pal = SilicaPalette::from_tier(tier);
                let motion = molten_silica::modal_motion(ui.ctx(), "ob_modal_close_tab", true, self.home.options.reduce_motion);

                egui::Window::new("Close Tab?")
                    .order(Order::Foreground)
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(pal.modal_frame(motion))
                    .min_width(max_w.min(340.0))
                    .max_width(max_w)
                    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                    .show(ui.ctx(), |w| {
                        glass.dialog(w);
                        w.horizontal(|hdr| {
                            hdr.label(RichText::new("Close Tab?").size(16.5).strong().color(pal.text_main));
                            hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(pal.text_dim)).frame(false)).clicked() {
                                    do_cancel = true;
                                }
                            });
                        });
                        w.add_space(6.0);
                        w.separator();
                        w.add_space(8.0);
                        let note = format!("Save \"{tab_title}\" to My documents before closing?");
                        w.label(RichText::new(note).size(12.5).color(pal.text_dim));
                        w.add_space(12.0);
                        w.horizontal_wrapped(|h| {
                            let save = egui::Button::new(RichText::new("Save & Close").strong().color(Color32::WHITE));
                            if glass.button(h, save, 8, Some(pal.accent_blue)).clicked() {
                                do_save_close = true;
                            }
                            let discard = egui::Button::new(RichText::new("Discard & Close").color(Color32::from_rgb(248, 113, 113)))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(127, 29, 29)));
                            if glass.button(h, discard, 8, Some(Color32::from_rgb(30, 20, 30))).clicked() {
                                do_discard_close = true;
                            }
                            if h.add(
                                egui::Button::new(RichText::new("Cancel").color(pal.text_main))
                                    .corner_radius(CornerRadius::same(8)),
                            ).clicked() {
                                do_cancel = true;
                            }
                        });
                    });

                if do_save_close {
                    // The tab closes only once the file is confirmed on disk.
                    let tag = self.home.tag_filter.clone().unwrap_or_default();
                    self.request_library_save(target_idx, true, tag);
                    self.pending_close_tab = None;
                    ui.ctx().request_repaint();
                } else if do_discard_close {
                    self.discard_tab(target_idx);
                    self.pending_close_tab = None;
                } else if do_cancel {
                    self.pending_close_tab = None;
                }
            } else {
                self.pending_close_tab = None;
            }
        }

        if self.folder_copies.asking() {
            self.folder_copies.ui(ui.ctx(), &mut self.home, &self.android_app);
        } else if self.folder_intro_open() {
            let tier = self.home.effective_silica_tier();
            match save_folder::intro_panel(ui.ctx(), tier, self.home.options.reduce_motion) {
                Some(IntroChoice::NotNow) => {
                    self.mark_folder_prompted();
                    ui.ctx().request_repaint();
                }
                // The panel stays until a folder is chosen, so a cancelled picker returns to it.
                Some(IntroChoice::Choose) => android_saf_bridge::launch_folder_picker(),
                None => {}
            }
        }

        if let Some(t0) = self.launch_started_at {
            let still_showing = molten_silica::render_launch_face(
                ui.ctx(),
                t0.elapsed().as_secs_f32(),
                self.home.options.reduce_motion,
            );
            if !still_showing {
                self.launch_started_at = None;
            }
        }

        // Android has its own clipboard, so forward text the interface copied.
        let copied = ui.ctx().output(|o| {
            o.commands.iter().rev().find_map(|command| match command {
                egui::OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            })
        });
        if let Some(text) = copied {
            android_saf_bridge::clipboard_set(&text);
        }

        ensure_unified_fonts(ui.ctx(), &self.unified_fonts);
    }
}

#[no_mangle]
pub fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );

    let app_clone = app.clone();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "Office Break",
        options,
        Box::new(move |cc| Ok(Box::new(OfficeBreakPcSuite::new(cc, app_clone)))),
    ) {
        log::error!("Office Break native eframe error: {err}");
    }
}
