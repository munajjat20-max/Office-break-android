#![cfg(target_os = "android")]

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Instant;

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
use crate::molten_silica::{self, SilicaPalette};
use crate::unified_home::{AppThemeChoice, HomeAction, HomeSection, SuiteKind, UnifiedHomeState};

const MAX_TABS: usize = 6;
const RIBBON_SAFE_Y: f32 = 210.0;

#[derive(Clone)]
enum ExportDelivery {
    SaveToLibrary(SuiteKind, String),
    RecoveryOnly(SuiteKind),
    SaveToDevice,
    ShareSheet(String),
    PrintPdf,
}

#[derive(Clone)]
struct StagedExport {
    path: PathBuf,
    display_name: String,
    delivery: ExportDelivery,
    created_at: Instant,
}

struct PendingInternalDelivery {
    kind: SuiteKind,
    display_name: String,
    delivery: ExportDelivery,
    created_at: Instant,
}

static PENDING_INTERNAL_DELIVERIES: OnceLock<Mutex<VecDeque<PendingInternalDelivery>>> = OnceLock::new();

fn queue_internal_delivery(kind: SuiteKind, display_name: String, delivery: ExportDelivery) {
    let q = PENDING_INTERNAL_DELIVERIES.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut lock) = q.lock() {
        lock.retain(|item| item.created_at.elapsed().as_secs() < 5);
        lock.push_back(PendingInternalDelivery {
            kind,
            display_name,
            delivery,
            created_at: Instant::now(),
        });
    }
}

fn take_internal_delivery(kind: SuiteKind) -> Option<(String, ExportDelivery)> {
    let q = PENDING_INTERNAL_DELIVERIES.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut lock) = q.lock() {
        lock.retain(|item| item.created_at.elapsed().as_secs() < 5);
        if let Some(pos) = lock.iter().position(|item| item.kind == kind) {
            let item = lock.remove(pos)?;
            return Some((item.display_name, item.delivery));
        }
    }
    None
}

static LOADED_DOC_FONTS: OnceLock<Mutex<std::collections::HashSet<PathBuf>>> = OnceLock::new();

fn sync_unified_document_fonts(data_dir: &Path) {
    let loaded = LOADED_DOC_FONTS.get_or_init(|| Mutex::new(std::collections::HashSet::new()));
    let dirs = [
        data_dir.join(".local/share/fonts"),
        data_dir.join("user_fonts"),
    ];
    let wc_db = wordcraft_fonts::FontDb::global();
    let dc_db = deckcraft_fonts::FontDb::global();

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
            let already = loaded
                .lock()
                .ok()
                .map(|s| s.contains(&path))
                .unwrap_or(false);
            if already {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                if bytes.len() <= 48 * 1024 * 1024 {
                    let _ = wc_db.add_font(bytes.clone());
                    let _ = dc_db.add_font(bytes);
                    if let Ok(mut s) = loaded.lock() {
                        s.insert(path);
                    }
                }
            }
        }
    }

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
            let already = loaded
                .lock()
                .ok()
                .map(|s| s.contains(&path))
                .unwrap_or(false);
            if already {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                if bytes.len() <= 64 * 1024 * 1024 {
                    let _ = wc_db.add_font(bytes.clone());
                    let _ = dc_db.add_font(bytes);
                    if let Ok(mut s) = loaded.lock() {
                        s.insert(path);
                    }
                }
            }
        }
    }

    gridcraft_ui_egui::fonts::start_scan();
}

static PENDING_EXPORTS: OnceLock<Mutex<Vec<StagedExport>>> = OnceLock::new();
static NEXT_EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);

fn staged_exports() -> &'static Mutex<Vec<StagedExport>> {
    PENDING_EXPORTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn clean_export_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);
    if let Some(rest) = base.strip_prefix("ob_") {
        if let Some(idx) = rest.find('_') {
            if !rest[..idx].is_empty() && rest[..idx].chars().all(|c| c.is_ascii_digit()) {
                let trimmed = &rest[idx + 1..];
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    base.to_string()
}

fn allocate_staged_export(name: &str, delivery: ExportDelivery) -> String {
    let seq = NEXT_EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let safe_name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dir = android_saf_bridge::internal_data_dir().join("exports");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(format!("ob_{seq}_{safe_name}"));
    let _ = fs::remove_file(&path);
    if let Ok(mut q) = staged_exports().lock() {
        q.push(StagedExport {
            path: path.clone(),
            display_name: name.to_string(),
            delivery,
            created_at: Instant::now(),
        });
    }
    path.to_string_lossy().into_owned()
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
                if bytes.len() >= 4 {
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

fn build_word_app() -> (WordApp, mpsc::Sender<WordControlRequest>, WordInbox) {
    let word_inbox: WordInbox = Arc::new(Mutex::new(Vec::new()));
    let mut word_services = WordServices::default();
    word_services.inbox = Some(word_inbox.clone());
    word_services.open_async = Some(Box::new(|purpose: &str| {
        android_saf_bridge::launch_open_picker(APP_DOC_BREAK, purpose, 0);
    }));
    word_services.file_dialog = Some(Box::new(|req: FileDialogRequest| {
        let (tx, rx) = mpsc::channel::<FileDialogAnswer>();
        match req {
            FileDialogRequest::Save { name, .. } => {
                let (save_name, delivery) = take_internal_delivery(SuiteKind::DocBreak)
                    .unwrap_or_else(|| (name.clone(), ExportDelivery::SaveToDevice));
                let path = allocate_staged_export(&save_name, delivery);
                let _ = tx.send(Ok(vec![path]));
            }
            FileDialogRequest::Open { purpose } | FileDialogRequest::OpenMany { purpose } => {
                android_saf_bridge::launch_open_picker(APP_DOC_BREAK, &purpose, 0);
                let _ = tx.send(Ok(Vec::new()));
            }
        }
        rx
    }));
    word_services.pick_save = Some(Box::new(|name: &str| {
        let (save_name, delivery) = take_internal_delivery(SuiteKind::DocBreak)
            .unwrap_or_else(|| (name.to_string(), ExportDelivery::SaveToDevice));
        Some(allocate_staged_export(&save_name, delivery))
    }));
    word_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
        if let Some((save_name, delivery)) = take_internal_delivery(SuiteKind::DocBreak) {
            let staged = allocate_staged_export(&save_name, delivery);
            let _ = fs::write(&staged, bytes);
            return Ok(());
        }
        let clean = clean_export_filename(name);
        android_saf_bridge::launch_save_picker(&clean, bytes)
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
    sample_param: Option<&str>,
    title: &str,
) -> (SheetApp, GridInbox, Arc<Mutex<Option<GridInbox>>>) {
    let grid_inbox: GridInbox = Arc::new(Mutex::new(Vec::new()));
    let grid_pic_inbox: Arc<Mutex<Option<GridInbox>>> = Arc::new(Mutex::new(None));
    let pic_slot = grid_pic_inbox.clone();

    let mut grid_services = GridServices::default();
    grid_services.inbox = Some(grid_inbox.clone());
    grid_services.open_async = Some(Box::new(|| {
        android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "document", 0);
    }));
    grid_services.pick_picture_async = Some(Box::new(move |inbox: GridInbox| {
        if let Ok(mut slot) = pic_slot.lock() {
            *slot = Some(inbox);
        }
        android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "picture", 1);
    }));
    grid_services.pick_save = Some(Box::new(|name: &str| {
        Some(allocate_staged_export(name, ExportDelivery::SaveToDevice))
    }));
    grid_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
        let clean = clean_export_filename(name);
        let _ = android_saf_bridge::launch_save_picker(&clean, bytes);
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

fn build_slide_app(ctx: &egui::Context) -> (SlideApp, mpsc::Sender<DeckControlRequest>, DeckInbox) {
    let deck_inbox: DeckInbox = Arc::new(Mutex::new(Vec::new()));
    let mut deck_services = DeckServices::default();
    deck_services.inbox = Some(deck_inbox.clone());
    deck_services.open_async = Some(Box::new(|purpose: &str, req_id: u64| {
        android_saf_bridge::launch_open_picker(APP_SLIDE_BREAK, purpose, req_id);
    }));
    deck_services.pick_save = Some(Box::new(|name: &str| {
        let (save_name, delivery) = take_internal_delivery(SuiteKind::SlideBreak)
            .unwrap_or_else(|| (name.to_string(), ExportDelivery::SaveToDevice));
        Some(allocate_staged_export(&save_name, delivery))
    }));
    deck_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
        if let Some((save_name, delivery)) = take_internal_delivery(SuiteKind::SlideBreak) {
            let staged = allocate_staged_export(&save_name, delivery);
            let _ = fs::write(&staged, bytes);
            return;
        }
        let clean = clean_export_filename(name);
        let _ = android_saf_bridge::launch_save_picker(&clean, bytes);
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
    title: String,
    kind: SuiteKind,
    engine: TabEngine,
}

impl OpenTab {
    fn name_matches(&self, name: &str, kind: SuiteKind) -> bool {
        self.kind == kind && self.title.eq_ignore_ascii_case(name)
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
    pinch_prev_dist: Option<f32>,
    context_menu_trigger: Option<Pos2>,
}

impl TouchGestureState {
    fn process_raw_input(&mut self, raw: &mut egui::RawInput, draw_mode: bool) {
        let mut add_scroll: Option<(f32, f32)> = None;
        let mut add_zoom: Option<f32> = None;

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
                        } else if self.touches.len() == 2 {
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
                                if start.y > RIBBON_SAFE_Y {
                                    if start.distance(*pos) > 8.0 {
                                        self.single_start_time = None;
                                    }
                                    if !self.scrolling && start.distance(*pos) > 10.0 {
                                        self.scrolling = true;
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
                }
            }
        }

        if let Some(factor) = add_zoom {
            raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
            raw.events.push(Event::Zoom(factor));
        } else if let Some((dx, dy)) = add_scroll {
            raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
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
    pending_post_open_export: Option<(u8, SuiteKind, String, ExportDelivery)>,
    show_compact_tools: bool,
    pending_close_tab_idx: Option<usize>,
    pending_save_and_close_tab_id: Option<(u64, u8)>,
    launch_started_at: Option<Instant>,
    applied_zoom: f32,
}

impl OfficeBreakPcSuite {
    fn new(cc: &eframe::CreationContext<'_>, android_app: AndroidApp) -> Self {
        android_saf_bridge::init_android_bridge(&android_app);
        molten_gpu::init_molten_gpu(cc);

        let data_dir = android_saf_bridge::internal_data_dir();
        sync_unified_document_fonts(&data_dir);

        let unified_fonts = build_unified_font_definitions();
        cc.egui_ctx.set_fonts(unified_fonts.clone());

        let home = UnifiedHomeState::load(data_dir);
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
            pending_close_tab_idx: None,
            pending_save_and_close_tab_id: None,
            launch_started_at: Some(Instant::now()),
            applied_zoom: 1.0,
        };

        if !show_home {
            let _ = suite.open_new_tab(SuiteKind::DocBreak, "Document.docx".into(), Some("blank"), false, &cc.egui_ctx);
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

    fn open_new_tab(
        &mut self,
        kind: SuiteKind,
        title: String,
        template_param: Option<&str>,
        is_theme: bool,
        ctx: &egui::Context,
    ) -> bool {
        if self.tabs.len() >= MAX_TABS {
            self.home.status_banner = Some(format!(
                "Maximum {MAX_TABS} open tabs reached — close an open tab before opening another."
            ));
            self.show_home = true;
            return false;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;

        let engine = match kind {
            SuiteKind::DocBreak => {
                let (word, tx, inbox) = build_word_app();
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
                let (sheet, inbox, pic_inbox) = build_grid_app(sample, &title);
                TabEngine::Sheet(sheet, inbox, pic_inbox)
            }
            SuiteKind::SlideBreak => {
                let (slide, tx, inbox) = build_slide_app(ctx);
                if let Some(param) = template_param {
                    let params = if param.is_empty() {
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

        let final_title = if template_param.is_some() {
            self.home.register_created_doc(&title, kind, "General")
        } else {
            title
        };
        let dark = self.resolve_dark_for_kind(kind);
        let mut new_tab = OpenTab {
            id,
            title: final_title.clone(),
            kind,
            engine,
        };
        Self::apply_theme_to_tab(&mut new_tab, dark, ctx);
        self.tabs.push(new_tab);
        let new_idx = self.tabs.len() - 1;
        self.active_tab_idx = Some(new_idx);
        self.show_home = false;
        self.home.active_export_kind = kind;
        self.home.active_doc_name = final_title;
        ctx.request_repaint();
        true
    }

    fn open_bytes_in_new_or_active_tab(
        &mut self,
        kind: SuiteKind,
        name: String,
        bytes: Vec<u8>,
        ctx: &egui::Context,
    ) {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".pdf") || bytes.starts_with(b"%PDF-") {
            self.home.status_banner = Some("This file is inaccessible by Office Break.".into());
            self.show_home = true;
            return;
        }
        // If user imported an image while an editor tab is open, insert it into the active tab!
        let is_img = [".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp"].iter().any(|e| lower.ends_with(e));
        if is_img && !bytes.is_empty() {
            if let Some(tab) = self.active_tab_mut() {
                match &mut tab.engine {
                    TabEngine::Word(_, _, inbox) => {
                        if let Ok(mut q) = inbox.lock() {
                            q.push((name, bytes));
                        }
                        self.show_home = false;
                        return;
                    }
                    TabEngine::Slide(slide, _, _) => {
                        // DeckCraft drops inbox files whose id it did not issue itself via begin_external_file.
                        // Deliver straight to SlideApp so the picture is inserted onto the active slide.
                        slide.open_or_insert_bytes(&name, &bytes);
                        self.show_home = false;
                        return;
                    }
                    _ => {}
                }
            }
        }
        // If already open in a tab, switch straight to it
        if let Some(existing_idx) = self.tabs.iter().position(|t| t.name_matches(&name, kind)) {
            self.active_tab_idx = Some(existing_idx);
            self.show_home = false;
            return;
        }
        if !bytes.is_empty() {
            self.home.upsert_library_doc(&name, kind, "General", &bytes);
        }
        if !self.open_new_tab(kind, name.clone(), None, false, ctx) {
            return;
        }
        if bytes.is_empty() {
            return;
        }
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

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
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

    fn trigger_recovery_snapshot_for_tab(&self, tab: &OpenTab) {
        let fname = if tab.title.contains('.') {
            tab.title.clone()
        } else {
            format!("{}.{}", tab.title, tab.kind.ext())
        };
        match &tab.engine {
            TabEngine::Word(_, tx, _) => {
                let staged = allocate_staged_export(&fname, ExportDelivery::RecoveryOnly(SuiteKind::DocBreak));
                let (req, _) = WordControlRequest::new(
                    "engine.execute",
                    json!({ "command": "file.saveAs", "params": { "path": staged } }),
                );
                let _ = tx.send(req);
            }
            TabEngine::Slide(_, tx, _) => {
                let staged = allocate_staged_export(&fname, ExportDelivery::RecoveryOnly(SuiteKind::SlideBreak));
                let (req, _) = DeckControlRequest::new("app.save", json!({ "path": staged }));
                let _ = tx.send(req);
            }
            TabEngine::Sheet(_, _, _) => {}
        }
    }

    fn save_tab_to_library(&mut self, idx: usize) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let kind = tab.kind;
        let fname = if tab.title.contains('.') {
            tab.title.clone()
        } else {
            format!("{}.{}", tab.title, kind.ext())
        };
        let tag = self.home.tag_filter.clone().unwrap_or_else(|| "General".into());
        match &tab.engine {
            TabEngine::Word(_, tx, _) => {
                queue_internal_delivery(kind, fname.clone(), ExportDelivery::SaveToLibrary(kind, tag));
                let (req, _) = WordControlRequest::new(
                    "engine.execute",
                    json!({ "command": "file.saveAs", "params": {} }),
                );
                let _ = tx.send(req);
            }
            TabEngine::Slide(_, tx, _) => {
                queue_internal_delivery(kind, fname.clone(), ExportDelivery::SaveToLibrary(kind, tag.clone()));
                let staged = allocate_staged_export(&fname, ExportDelivery::SaveToLibrary(kind, tag));
                let (req, _) = DeckControlRequest::new("app.save", json!({ "path": staged }));
                let _ = tx.send(req);
            }
            TabEngine::Sheet(_, _, _) => {
                self.home.status_banner = Some("Use Eclipse Break File → Save As to export your workbook.".into());
            }
        }
    }

    fn send_cmd_to_active_or_kind(&self, kind: SuiteKind, command: &str, params: serde_json::Value) {
        let target = self
            .active_tab_idx
            .and_then(|i| self.tabs.get(i))
            .filter(|t| t.kind == kind)
            .or_else(|| self.tabs.iter().find(|t| t.kind == kind));
        let Some(tab) = target else { return };
        match &tab.engine {
            TabEngine::Word(_, tx, _) => {
                let (req, _) = WordControlRequest::new(
                    "engine.execute",
                    json!({ "command": command, "params": params }),
                );
                let _ = tx.send(req);
            }
            TabEngine::Slide(_, tx, _) => {
                let (req, _) = DeckControlRequest::new(
                    "engine.execute",
                    json!({ "command": command, "params": params }),
                );
                let _ = tx.send(req);
            }
            TabEngine::Sheet(_, _, _) => {}
        }
    }

    fn drain_staged_exports(&mut self) {
        let Ok(mut q) = staged_exports().lock() else { return };
        let mut remaining = Vec::with_capacity(q.len());
        for item in q.drain(..) {
            if let Ok(bytes) = fs::read(&item.path) {
                if !bytes.is_empty() {
                    let _ = fs::remove_file(&item.path);
                    match item.delivery {
                        ExportDelivery::SaveToLibrary(kind, tag) => {
                            self.home.upsert_library_doc(&item.display_name, kind, &tag, &bytes);
                            self.home.write_recovery_snapshot(kind, &item.display_name, &bytes);
                        }
                        ExportDelivery::RecoveryOnly(kind) => {
                            self.home.write_recovery_snapshot(kind, &item.display_name, &bytes);
                        }
                        ExportDelivery::SaveToDevice => {
                            let _ = android_saf_bridge::launch_save_picker(&item.display_name, &bytes);
                        }
                        ExportDelivery::ShareSheet(mime) => {
                            let _ = android_saf_bridge::launch_share_file(&item.display_name, &mime, &bytes);
                        }
                        ExportDelivery::PrintPdf => {
                            let _ = android_saf_bridge::launch_print_pdf(&item.display_name, &bytes);
                        }
                    }
                    continue;
                }
            }
            if item.created_at.elapsed().as_secs() < 15 {
                remaining.push(item);
            } else {
                let _ = fs::remove_file(&item.path);
            }
        }
        *q = remaining;
    }

    fn handle_back_pressed(&mut self) {
        // Priority: (1) modals -> (2) compact tools / drawer -> (3) context mini-bar -> (4) Draw Mode -> (5) Editor -> Home
        if self.pending_close_tab_idx.is_some() {
            self.pending_close_tab_idx = None;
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
        let events = android_saf_bridge::drain_events();
        if events.is_empty() {
            return;
        }
        for ev in events {
            match ev {
                NativeBridgeEvent::BackPressed => {
                    self.handle_back_pressed();
                }
                NativeBridgeEvent::SystemThemeChanged(_) => {
                    self.apply_themes_to_all_tabs(ctx);
                }
                NativeBridgeEvent::UserFontsChanged => {
                    let data_dir = android_saf_bridge::internal_data_dir();
                    sync_unified_document_fonts(&data_dir);
                    self.unified_fonts = build_unified_font_definitions();
                    ctx.set_fonts(self.unified_fonts.clone());
                    ctx.request_repaint();
                }
                NativeBridgeEvent::AppPaused => {
                    // Flush library index & options silently without triggering external SAF save dialogs
                    self.home.save_index();
                    self.home.save_options();
                }
                NativeBridgeEvent::SwitchApp(hint) => {
                    let kind = match hint {
                        APP_ECLIPSE_BREAK => SuiteKind::EclipseBreak,
                        APP_SLIDE_BREAK => SuiteKind::SlideBreak,
                        _ => SuiteKind::DocBreak,
                    };
                    if let Some(idx) = self.tabs.iter().position(|t| t.kind == kind) {
                        self.active_tab_idx = Some(idx);
                        self.show_home = false;
                    } else {
                        let title = format!("Document.{}", kind.ext());
                        self.open_new_tab(kind, title, Some("blank"), false, ctx);
                    }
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
                    if req_id > 0 {
                        let lower = name.to_ascii_lowercase();
                        let is_presentation = lower.ends_with(".pptx")
                            || lower.ends_with(".potx")
                            || lower.ends_with(".ppt")
                            || lower.ends_with(".odp");
                        if let Some(tab) = self.active_tab_mut() {
                            match &mut tab.engine {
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
                                    if is_presentation {
                                        tab.title = name.clone();
                                    }
                                    if let Ok(mut q) = inbox.lock() {
                                        q.push(DeckInboxEvent::File(DeckInboxFile { id: req_id, name, bytes }));
                                    }
                                    continue;
                                }
                                _ => {}
                            }
                        }
                    }
                    self.open_bytes_in_new_or_active_tab(kind, name, bytes, ctx);
                }
                NativeBridgeEvent::FileCancelled { app_hint, req_id } => {
                    if app_hint == APP_SLIDE_BREAK {
                        if let Some(tab) = self.active_tab_mut() {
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

    fn handle_home_action(&mut self, action: HomeAction, ctx: &egui::Context) {
        match action {
            HomeAction::None => {}
            HomeAction::ThemesChanged => {
                self.apply_themes_to_all_tabs(ctx);
            }
            HomeAction::DocDeleted { name, kind } => {
                if let Some(idx) = self.tabs.iter().position(|t| t.name_matches(&name, kind)) {
                    self.close_tab(idx);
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
                self.open_new_tab(kind, title, Some(param), is_theme, ctx);
            }
            HomeAction::OpenLibraryDoc { doc, bytes } => {
                self.open_bytes_in_new_or_active_tab(doc.kind, doc.name, bytes, ctx);
            }
            HomeAction::RestoreRecovery { kind, name, bytes } => {
                self.open_bytes_in_new_or_active_tab(kind, name, bytes, ctx);
            }
            HomeAction::ImportFromSaf => {
                if self.tabs.len() >= MAX_TABS {
                    self.home.status_banner = Some(format!(
                        "Maximum {MAX_TABS} open tabs reached — close an open tab before importing."
                    ));
                } else {
                    android_saf_bridge::launch_open_picker(-1, "document", 0);
                }
            }
            HomeAction::ExportFormat { kind, ext, title } => {
                if !self.tabs.iter().any(|t| t.kind == kind) {
                    self.home.status_banner = Some(format!("Open a {} document tab first before exporting.", kind.label()));
                    return;
                }
                let stem = std::path::Path::new(&title)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Document");
                let out_name = format!("{stem}.{ext}");
                match kind {
                    SuiteKind::DocBreak => {
                        let out_path = allocate_staged_export(&out_name, ExportDelivery::SaveToDevice);
                        if ext == "pdf" {
                            self.send_cmd_to_active_or_kind(kind, "file.exportPdf", json!({ "path": out_path }));
                        } else if ext == "png" {
                            self.send_cmd_to_active_or_kind(kind, "file.exportPng", json!({ "path": out_path }));
                        } else {
                            self.send_cmd_to_active_or_kind(kind, "file.saveAs", json!({ "path": out_path }));
                        }
                    }
                    SuiteKind::EclipseBreak => {
                        if let Some(idx) = self.tabs.iter().position(|t| t.kind == kind) {
                            self.active_tab_idx = Some(idx);
                            self.show_home = false;
                        }
                    }
                    SuiteKind::SlideBreak => {
                        let out_path = allocate_staged_export(&out_name, ExportDelivery::SaveToDevice);
                        if let Some(tab) = self.tabs.iter().find(|t| t.kind == SuiteKind::SlideBreak) {
                            if let TabEngine::Slide(_, tx, _) = &tab.engine {
                                let (req, _) = DeckControlRequest::new("app.export", json!({ "path": out_path }));
                                let _ = tx.send(req);
                            }
                        }
                    }
                }
            }
            HomeAction::ShareNativeDoc { doc, bytes } => {
                let open_idx = self
                    .tabs
                    .iter()
                    .position(|t| t.kind == doc.kind && t.title == doc.name)
                    .or_else(|| self.tabs.iter().position(|t| t.kind == doc.kind));

                if let Some(idx) = open_idx {
                    self.active_tab_idx = Some(idx);
                    match doc.kind {
                        SuiteKind::DocBreak => {
                            let staged = allocate_staged_export(&doc.name, ExportDelivery::SaveToDevice);
                            self.send_cmd_to_active_or_kind(doc.kind, "file.saveAs", json!({ "path": staged }));
                            self.home.status_banner = Some(format!("Saving '{}' via Android Files...", doc.name));
                        }
                        SuiteKind::SlideBreak => {
                            let staged = allocate_staged_export(&doc.name, ExportDelivery::SaveToDevice);
                            if let TabEngine::Slide(_, tx, _) = &self.tabs[idx].engine {
                                let (req, _) = DeckControlRequest::new("app.save", json!({ "path": staged }));
                                let _ = tx.send(req);
                            }
                            self.home.status_banner = Some(format!("Saving '{}' via Android Files...", doc.name));
                        }
                        SuiteKind::EclipseBreak => {
                            if !bytes.is_empty() {
                                let _ = android_saf_bridge::launch_save_picker(&doc.name, &bytes);
                            } else {
                                self.show_home = false;
                                self.home.status_banner = Some("Use File → Save As inside Eclipse Break to save your workbook.".into());
                            }
                        }
                    }
                } else if !bytes.is_empty() {
                    if let Err(e) = android_saf_bridge::launch_save_picker(&doc.name, &bytes) {
                        self.home.status_banner = Some(format!("Save failed: {e}"));
                    }
                } else {
                    self.home.status_banner = Some(format!("Open '{}' first so it can be saved.", doc.name));
                }
            }
            HomeAction::ShareLibraryDocAsPdf { doc, bytes } => {
                let stem = std::path::Path::new(&doc.name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Document");
                let pdf_name = format!("{stem}.pdf");
                let open_idx = self
                    .tabs
                    .iter()
                    .position(|t| t.kind == doc.kind && t.title == doc.name)
                    .or_else(|| self.tabs.iter().position(|t| t.kind == doc.kind));

                if doc.kind == SuiteKind::EclipseBreak {
                    if let Some(idx) = open_idx {
                        self.active_tab_idx = Some(idx);
                        self.show_home = false;
                    } else if !bytes.is_empty() {
                        self.open_bytes_in_new_or_active_tab(doc.kind, doc.name.clone(), bytes, ctx);
                    }
                    self.home.status_banner = Some("Opened workbook — use File → Export PDF in Eclipse Break.".into());
                } else if let Some(idx) = open_idx {
                    self.active_tab_idx = Some(idx);
                    let staged = allocate_staged_export(&pdf_name, ExportDelivery::SaveToDevice);
                    match doc.kind {
                        SuiteKind::DocBreak => {
                            self.send_cmd_to_active_or_kind(doc.kind, "file.exportPdf", json!({ "path": staged }));
                        }
                        SuiteKind::SlideBreak => {
                            if let TabEngine::Slide(_, tx, _) = &self.tabs[idx].engine {
                                let (req, _) = DeckControlRequest::new("app.export", json!({ "path": staged }));
                                let _ = tx.send(req);
                            }
                        }
                        SuiteKind::EclipseBreak => {}
                    }
                    self.home.status_banner = Some(format!("Exporting '{}' to PDF...", doc.name));
                } else if !bytes.is_empty() {
                    self.open_bytes_in_new_or_active_tab(doc.kind, doc.name.clone(), bytes, ctx);
                    self.show_home = true;
                    self.pending_post_open_export = Some((2, doc.kind, pdf_name, ExportDelivery::SaveToDevice));
                    self.home.status_banner = Some(format!("Converting '{}' to PDF...", doc.name));
                } else {
                    self.home.status_banner = Some(format!("Open '{}' first to export it as PDF.", doc.name));
                }
            }
            HomeAction::PrintLibraryDoc { doc, bytes } => {
                let stem = std::path::Path::new(&doc.name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Document");
                let pdf_name = format!("{stem}.pdf");
                let open_idx = self
                    .tabs
                    .iter()
                    .position(|t| t.kind == doc.kind && t.title == doc.name)
                    .or_else(|| self.tabs.iter().position(|t| t.kind == doc.kind));

                if doc.kind == SuiteKind::EclipseBreak {
                    if let Some(idx) = open_idx {
                        self.active_tab_idx = Some(idx);
                        self.show_home = false;
                    } else if !bytes.is_empty() {
                        self.open_bytes_in_new_or_active_tab(doc.kind, doc.name.clone(), bytes, ctx);
                    }
                    self.home.status_banner = Some("Opened workbook — use File → Print in Eclipse Break.".into());
                } else if let Some(idx) = open_idx {
                    self.active_tab_idx = Some(idx);
                    let staged = allocate_staged_export(&pdf_name, ExportDelivery::PrintPdf);
                    match doc.kind {
                        SuiteKind::DocBreak => {
                            self.send_cmd_to_active_or_kind(doc.kind, "file.exportPdf", json!({ "path": staged }));
                        }
                        SuiteKind::SlideBreak => {
                            if let TabEngine::Slide(_, tx, _) = &self.tabs[idx].engine {
                                let (req, _) = DeckControlRequest::new("app.export", json!({ "path": staged }));
                                let _ = tx.send(req);
                            }
                        }
                        SuiteKind::EclipseBreak => {}
                    }
                    self.home.status_banner = Some(format!("Preparing '{}' for Print Preview...", doc.name));
                } else if !bytes.is_empty() {
                    self.open_bytes_in_new_or_active_tab(doc.kind, doc.name.clone(), bytes, ctx);
                    self.show_home = true;
                    self.pending_post_open_export = Some((2, doc.kind, pdf_name, ExportDelivery::PrintPdf));
                    self.home.status_banner = Some(format!("Preparing '{}' for Print Preview...", doc.name));
                } else {
                    self.home.status_banner = Some(format!("Open '{}' first to print it.", doc.name));
                }
            }
            HomeAction::PrintActiveDoc(kind) => {
                if kind == SuiteKind::DocBreak {
                    self.send_cmd_to_active_or_kind(kind, "file.print", json!({}));
                }
                if let Some(idx) = self.tabs.iter().position(|t| t.kind == kind) {
                    self.active_tab_idx = Some(idx);
                    self.show_home = false;
                }
            }
            HomeAction::SaveActiveToLibrary { kind, name, tag } => {
                if !self.tabs.iter().any(|t| t.kind == kind) {
                    self.home.status_banner = Some(format!("Open a {} tab first to save it to My documents.", kind.label()));
                    return;
                }
                let fname = if name.contains('.') { name } else { format!("{name}.{}", kind.ext()) };
                match kind {
                    SuiteKind::DocBreak => {
                        queue_internal_delivery(kind, fname, ExportDelivery::SaveToLibrary(kind, tag));
                        self.send_cmd_to_active_or_kind(kind, "file.saveAs", json!({}));
                    }
                    SuiteKind::SlideBreak => {
                        queue_internal_delivery(kind, fname.clone(), ExportDelivery::SaveToLibrary(kind, tag.clone()));
                        let staged = allocate_staged_export(&fname, ExportDelivery::SaveToLibrary(kind, tag));
                        if let Some(tab) = self.tabs.iter().find(|t| t.kind == SuiteKind::SlideBreak) {
                            if let TabEngine::Slide(_, tx, _) = &tab.engine {
                                let (req, _) = DeckControlRequest::new("app.save", json!({ "path": staged }));
                                let _ = tx.send(req);
                            }
                        }
                    }
                    SuiteKind::EclipseBreak => {
                        self.home.status_banner = Some("Use Eclipse Break File → Save As to export your workbook.".into());
                    }
                }
            }
            HomeAction::SaveActiveToDevice(kind) => match kind {
                SuiteKind::DocBreak | SuiteKind::SlideBreak => self.send_cmd_to_active_or_kind(kind, "file.save", json!({})),
                SuiteKind::EclipseBreak => {
                    if let Some(idx) = self.tabs.iter().position(|t| t.kind == kind) {
                        self.active_tab_idx = Some(idx);
                        self.show_home = false;
                    }
                }
            },
            HomeAction::EncryptDoc(pw) => {
                self.send_cmd_to_active_or_kind(SuiteKind::DocBreak, "file.encrypt", json!({ "password": pw }));
                self.home.status_banner = Some("Password protection applied to active Doc Break document.".into());
            }
            HomeAction::UpdateDocProperties {
                title,
                subject,
                author,
                keywords,
                category,
            } => {
                self.send_cmd_to_active_or_kind(
                    SuiteKind::DocBreak,
                    "file.properties",
                    json!({
                        "title": title,
                        "subject": subject,
                        "author": author,
                        "keywords": keywords,
                        "category": category,
                    }),
                );
                self.home.status_banner = Some("Updated document properties.".into());
            }
        }
    }

    fn render_context_mini_bar(&mut self, ctx: &egui::Context) {
        let Some(pos) = self.context_menu_pos else { return };
        let screen_w = ctx.content_rect().width().max(320.0);
        let max_bar_w = (screen_w - 24.0).min(360.0);
        let anchor = pos2(
            (pos.x - max_bar_w * 0.5).clamp(12.0, (screen_w - max_bar_w - 12.0).max(12.0)),
            (pos.y - 54.0).max(70.0),
        );
        let mut dismiss = false;
        let active_kind = self.active_tab_idx.and_then(|i| self.tabs.get(i)).map(|t| t.kind);

        let area_resp = Area::new(Id::unique("ob_context_mini_bar"))
            .fixed_pos(anchor)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                SilicaPalette::from_tier(self.home.effective_silica_tier())
                    .floating_bar_frame()
                    .show(ui, |bar| {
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
                                        self.send_cmd_to_active_or_kind(kind, cmd, json!({}));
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

impl eframe::App for OfficeBreakPcSuite {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_bridge_events(ctx);
        self.drain_staged_exports();

        if let Some(pos) = self.touch_gestures.context_menu_trigger.take() {
            self.context_menu_pos = Some(pos);
        }

        // Phone-only adaptive viewport scaling using true Android OS displayMetrics (zero feedback loop!).
        // Tablets (min(w, h) >= 600dp, e.g. OnePlus Pad 3) stay at 1.0 zoom 100% untouched.
        let (os_w, os_h) = android_saf_bridge::screen_size_dp();
        let is_phone_device = os_w > 100.0 && os_h > 100.0 && os_w.min(os_h) < 600.0;
        let desired_zoom = if self.show_home || self.active_tab_idx.is_none() || !is_phone_device {
            1.0
        } else {
            let (target_w, target_h) = self.home.options.phone_scale.target_dims();
            let zx = os_w / target_w;
            let zy = os_h / target_h;
            zx.min(zy).clamp(0.46, 1.0)
        };
        if (self.applied_zoom - desired_zoom).abs() > 0.01 {
            ctx.set_zoom_factor(desired_zoom);
            self.applied_zoom = desired_zoom;
        }

        // Keep Android Back priority flag synchronized without blocking UI thread
        let can_consume_back = self.pending_close_tab_idx.is_some()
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
        if let Some((tab_id, delay)) = self.pending_save_and_close_tab_id.take() {
            if delay > 0 {
                self.pending_save_and_close_tab_id = Some((tab_id, delay - 1));
                ctx.request_repaint();
            } else if let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) {
                self.close_tab(pos);
            }
        }
        if let Some((delay, kind, pdf_name, delivery)) = self.pending_post_open_export.take() {
            if delay > 0 {
                self.pending_post_open_export = Some((delay - 1, kind, pdf_name, delivery));
                ctx.request_repaint();
            } else {
                let staged = allocate_staged_export(&pdf_name, delivery);
                match kind {
                    SuiteKind::DocBreak => {
                        self.send_cmd_to_active_or_kind(kind, "file.exportPdf", json!({ "path": staged }));
                    }
                    SuiteKind::SlideBreak => {
                        if let Some(tab) = self.tabs.iter().find(|t| t.kind == SuiteKind::SlideBreak) {
                            if let TabEngine::Slide(_, tx, _) = &tab.engine {
                                let (req, _) = DeckControlRequest::new("app.export", json!({ "path": staged }));
                                let _ = tx.send(req);
                            }
                        }
                    }
                    SuiteKind::EclipseBreak => {}
                }
                ctx.request_repaint();
            }
        }
        ensure_unified_fonts(ctx, &self.unified_fonts);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.show_home {
            if let Some(factor) = self.pending_canvas_zoom.take() {
                raw.events.push(Event::Zoom(factor));
            }
            raw.events.retain(|e| !matches!(e, Event::Ime(egui::ImeEvent::Commit(t)) if t.is_empty()));
            if !self.pending_synthetic_events.is_empty() {
                raw.events.extend(self.pending_synthetic_events.drain(..));
            }
            self.touch_gestures.process_raw_input(raw, self.draw_mode_active);
            if let Some(tab) = self.active_tab_mut() {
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
        let top_inset_dp = android_saf_bridge::inset_top_dp().clamp(18, 32) as f32;
        let top_pad = (top_inset_dp / zoom).round().clamp(18.0, 60.0) as i8;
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
        let tier = self.home.effective_silica_tier();
        let pal = SilicaPalette::from_tier(tier);
        if self.show_home {
            molten_silica::paint_ambient_backdrop(ui.ctx(), tier, self.home.options.reduce_motion);
        }
        let top_bg = pal.bg_topbar;
        let top_resp = egui::Panel::top("office_break_suite_switcher")
            .frame(
                egui::Frame::NONE
                    .fill(top_bg)
                    .stroke(Stroke::new(1.0, pal.border_subtle))
                    .inner_margin(Margin {
                        left: if is_compact { 8 } else { 10 },
                        right: if is_compact { 8 } else { 10 },
                        top: top_pad,
                        bottom: 4,
                    }),
            )
            .show(ui, |bar| {
                let prev_vis = bar.style().visuals.clone();
                bar.style_mut().visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
                bar.style_mut().visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(96, 165, 250));
                bar.style_mut().visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 41, 59);
                bar.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 41, 59);

                let mut close_idx: Option<usize> = None;
                let mut swap_pair: Option<(usize, usize)> = None;

                bar.horizontal(|h| {
                    h.spacing_mut().item_spacing.x = if is_compact { 5.0 } else { 6.0 };

                    if is_phone && self.show_home {
                        let menu_active = self.home.sidebar_open_compact;
                        let menu_btn = egui::Button::new(
                            RichText::new(if menu_active { "×" } else { "☰" })
                                .size(15.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(if menu_active {
                            Color32::from_rgb(37, 99, 235)
                        } else {
                            Color32::from_rgb(30, 41, 59)
                        })
                        .min_size(vec2(30.0, 28.0))
                        .corner_radius(CornerRadius::same(10));
                        if h.add(menu_btn).clicked() {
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
                    .fill(if self.show_home {
                        Color32::from_rgb(37, 99, 235)
                    } else {
                        Color32::from_rgb(24, 33, 56)
                    })
                    .min_size(vec2(home_min_w, 28.0))
                    .corner_radius(CornerRadius::same(14));
                    if h.add(home_btn).clicked() {
                        self.show_home = true;
                        self.context_menu_pos = None;
                        self.show_compact_tools = false;
                    }

                    // Strictly reserve width for right-side controls so the middle tab strip
                    // clips cleanly and NEVER overlaps Home or right-side buttons.
                    let right_reserve = if is_compact { 42.0 } else { 316.0 };
                    let mid_w = (h.available_width() - right_reserve).max(48.0);

                    h.allocate_ui_with_layout(
                        vec2(mid_w, 30.0),
                        Layout::left_to_right(Align::Center),
                        |mid| {
                            ScrollArea::horizontal()
                                .id_salt("ob_pill_tab_strip")
                                .max_width(mid_w)
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .show(mid, |strip| {
                                    strip.horizontal(|th| {
                                        th.spacing_mut().item_spacing.x = 6.0;
                                        if self.tabs.is_empty() {
                                            for (kind, lbl) in [
                                                (SuiteKind::DocBreak, "W + Doc"),
                                                (SuiteKind::EclipseBreak, "X + Sheet"),
                                                (SuiteKind::SlideBreak, "P + Slide"),
                                            ] {
                                                let (_, col) = kind.badge();
                                                if th
                                                    .add(
                                                        egui::Button::new(RichText::new(lbl).size(12.0).strong().color(col))
                                                            .corner_radius(CornerRadius::same(14))
                                                            .min_size(vec2(0.0, 26.0)),
                                                    )
                                                    .clicked()
                                                {
                                                    let name = format!("Document.{}", kind.ext());
                                                    self.home.sidebar_open_compact = false;
                                                    self.show_compact_tools = false;
                                                    self.open_new_tab(kind, name, Some("blank"), false, th.ctx());
                                                }
                                            }
                                        } else {
                                            for i in 0..self.tabs.len() {
                                                let tab_id = self.tabs[i].id;
                                                let tab_kind = self.tabs[i].kind;
                                                let tab_title = self.tabs[i].title.clone();
                                                let is_active = !self.show_home && self.active_tab_idx == Some(i);
                                                let (badge, badge_col) = tab_kind.badge();
                                                let fill = pal.tab_pill_fill(is_active, badge_col);
                                                let stroke = if is_active {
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
                                                        pill.horizontal(|ph| {
                                                            ph.label(RichText::new(badge).strong().size(12.0).color(badge_col));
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
                                                                self.active_tab_idx = Some(i);
                                                                self.show_home = false;
                                                                self.context_menu_pos = None;
                                                                self.show_compact_tools = false;
                                                                self.home.sidebar_open_compact = false;
                                                                self.home.active_export_kind = tab_kind;
                                                                self.home.active_doc_name = tab_title.clone();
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
                                                                    .min_size(vec2(22.0, 20.0)),
                                                                )
                                                                .clicked()
                                                            {
                                                                close_idx = Some(i);
                                                            }
                                                        });
                                                    })
                                                    .response;
                                                if is_active {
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
                            .fill(if self.show_compact_tools {
                                Color32::from_rgb(37, 99, 235)
                            } else {
                                Color32::from_rgb(30, 41, 59)
                            })
                            .min_size(vec2(34.0, 28.0))
                            .corner_radius(CornerRadius::same(10));
                            if rt.add(tools_btn).clicked() {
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
                            if rt.add(egui::Button::new(RichText::new(kbd_label).size(12.0).color(Color32::WHITE)).fill(kbd_fill).corner_radius(CornerRadius::same(12))).clicked() {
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
                            if rt.add(egui::Button::new(RichText::new("Draw").size(12.0).color(Color32::WHITE)).fill(draw_fill).corner_radius(CornerRadius::same(10))).clicked() {
                                self.draw_mode_active = !self.draw_mode_active;
                            }
                            if rt.add(egui::Button::new(RichText::new("A+").size(12.0).color(btn_col)).corner_radius(CornerRadius::same(10))).clicked() {
                                self.pending_canvas_zoom = Some(1.12);
                            }
                            if rt.add(egui::Button::new(RichText::new("A-").size(12.0).color(btn_col)).corner_radius(CornerRadius::same(10))).clicked() {
                                self.pending_canvas_zoom = Some(0.88);
                            }
                            if rt.add(egui::Button::new(RichText::new("PDF").size(12.0).color(btn_col)).corner_radius(CornerRadius::same(10))).clicked() {
                                if let Some(idx) = self.active_tab_idx {
                                    if let Some(t) = self.tabs.get(idx) {
                                        self.home.active_export_kind = t.kind;
                                        self.home.active_doc_name = t.title.clone();
                                    }
                                }
                                self.home.section = HomeSection::ExportPrint;
                                self.show_home = true;
                            }
                            if rt.add(egui::Button::new(RichText::new("Open").size(12.0).color(btn_col)).corner_radius(CornerRadius::same(10))).clicked() {
                                if self.tabs.len() >= MAX_TABS {
                                    self.home.status_banner = Some(format!(
                                        "Maximum {MAX_TABS} open tabs reached — close an open tab before opening another."
                                    ));
                                    self.show_home = true;
                                } else {
                                    android_saf_bridge::launch_open_picker(-1, "document", 0);
                                }
                            }
                        }
                    });
                });

                bar.style_mut().visuals = prev_vis;

                if let Some((a, b)) = swap_pair {
                    self.tabs.swap(a, b);
                    if self.active_tab_idx == Some(a) {
                        self.active_tab_idx = Some(b);
                    } else if self.active_tab_idx == Some(b) {
                        self.active_tab_idx = Some(a);
                    }
                }
                if let Some(ci) = close_idx {
                    self.pending_close_tab_idx = Some(ci);
                }
            });
        let top_bar_bottom = top_resp.response.rect.bottom();

        if is_compact && self.show_compact_tools {
            let pop_w = (screen_w - 20.0).min(290.0);
            let pop_pos = pos2((screen_w - pop_w - 10.0).max(10.0), top_bar_bottom + 6.0);
            let mut dismiss_tools = false;
            let pop_resp = Area::new(Id::unique("ob_compact_tools_popover"))
                .fixed_pos(pop_pos)
                .order(Order::Foreground)
                .show(ui.ctx(), |pui| {
                    pal.floating_bar_frame().show(pui, |box_ui| {
                        box_ui.set_max_width(pop_w);
                        box_ui.horizontal_wrapped(|h| {
                            h.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            let btn_col = Color32::from_rgb(226, 232, 240);
                            if h.add(egui::Button::new(RichText::new("Open").size(12.5).color(btn_col)).corner_radius(CornerRadius::same(8))).clicked() {
                                if self.tabs.len() >= MAX_TABS {
                                    self.home.status_banner = Some(format!(
                                        "Maximum {MAX_TABS} open tabs reached — close an open tab before opening another."
                                    ));
                                    self.show_home = true;
                                } else {
                                    android_saf_bridge::launch_open_picker(-1, "document", 0);
                                }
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

        if self.touch_keyboard_locked && !self.show_home {
            self.android_app.hide_soft_input(true);
        }

        if self.show_home || self.active_tab_idx.is_none() {
            let act = self.home.ui(ui);
            self.handle_home_action(act, ui.ctx());
        } else if let Some(tab) = self.active_tab_mut() {
            match &mut tab.engine {
                TabEngine::Word(w, _, _) => w.ui(ui),
                TabEngine::Sheet(s, _, _) => s.ui(ui),
                TabEngine::Slide(d, _, _) => d.ui(ui),
            }
            self.render_context_mini_bar(ui.ctx());
        }
        // Suite-level hardware keyboard shortcuts (ideal for OnePlus Pad 3 + external keyboard)
        let (kb_save, kb_close, kb_next_tab, kb_prev_tab, kb_new) = ui.ctx().input_mut(|i| {
            let save = i.consume_key(Modifiers::COMMAND, Key::S);
            let close = i.consume_key(Modifiers::COMMAND, Key::W);
            let prev = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab);
            let next = !prev && i.consume_key(Modifiers::COMMAND, Key::Tab);
            let new_doc = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
            (save, close, next, prev, new_doc)
        });
        if kb_save && !self.show_home {
            if let Some(idx) = self.active_tab_idx {
                self.save_tab_to_library(idx);
            }
        }
        if kb_close && !self.show_home {
            if let Some(idx) = self.active_tab_idx {
                self.pending_close_tab_idx = Some(idx);
            }
        }
        if (kb_next_tab || kb_prev_tab) && self.tabs.len() > 1 {
            let len = self.tabs.len();
            let cur = self.active_tab_idx.unwrap_or(0);
            let next_idx = if kb_prev_tab { (cur + len - 1) % len } else { (cur + 1) % len };
            self.active_tab_idx = Some(next_idx);
            self.show_home = false;
            self.context_menu_pos = None;
            self.home.active_export_kind = self.tabs[next_idx].kind;
            self.home.active_doc_name = self.tabs[next_idx].title.clone();
        }
        if kb_new {
            self.show_home = true;
            self.home.show_create_modal = true;
            self.home.sidebar_open_compact = false;
            self.show_compact_tools = false;
        }

        // Unsaved-changes Close Tab confirmation modal (Molten Silica Foreground)
        if let Some(target_idx) = self.pending_close_tab_idx {
            if target_idx < self.tabs.len() {
                let tab_id = self.tabs[target_idx].id;
                let tab_title = self.tabs[target_idx].title.clone();
                let tab_kind = self.tabs[target_idx].kind;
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
                        if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) {
                            molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, tier, self.home.options.reduce_motion);
                        }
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
                        let note = if tab_kind == SuiteKind::EclipseBreak {
                            format!("Close \"{tab_title}\"? Any unsaved changes in this workbook will be lost unless exported.")
                        } else {
                            format!("Save \"{tab_title}\" to My documents before closing?")
                        };
                        w.label(RichText::new(note).size(12.5).color(pal.text_dim));
                        w.add_space(12.0);
                        w.horizontal_wrapped(|h| {
                            if tab_kind != SuiteKind::EclipseBreak {
                                if h.add(
                                    egui::Button::new(RichText::new("Save & Close").strong().color(Color32::WHITE))
                                        .fill(pal.accent_blue)
                                        .corner_radius(CornerRadius::same(8)),
                                ).clicked() {
                                    do_save_close = true;
                                }
                            }
                            if h.add(
                                egui::Button::new(RichText::new("Discard & Close").color(Color32::from_rgb(248, 113, 113)))
                                    .fill(Color32::from_rgb(30, 20, 30))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(127, 29, 29)))
                                    .corner_radius(CornerRadius::same(8)),
                            ).clicked() {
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
                    self.save_tab_to_library(target_idx);
                    self.pending_save_and_close_tab_id = Some((tab_id, 10));
                    self.pending_close_tab_idx = None;
                    ui.ctx().request_repaint();
                } else if do_discard_close {
                    self.close_tab(target_idx);
                    self.pending_close_tab_idx = None;
                } else if do_cancel {
                    self.pending_close_tab_idx = None;
                }
            } else {
                self.pending_close_tab_idx = None;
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
