#![cfg(target_os = "android")]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Instant;

use android_activity::AndroidApp;
use deckcraft_engine::Session as DeckSession;
use deckcraft_ui_egui::{
    ControlRequest as DeckControlRequest, Inbox as DeckInbox, InboxEvent as DeckInboxEvent,
    InboxFile as DeckInboxFile, Services as DeckServices, SlideApp,
};
use egui::{Color32, FontData, FontDefinitions, FontFamily, RichText};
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
use crate::unified_home::{HomeAction, SuiteKind, UnifiedHomeState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Home,
    DocBreak,
    EclipseBreak,
    SlideBreak,
}

impl ActiveTab {
    fn to_kind(self) -> SuiteKind {
        match self {
            Self::EclipseBreak => SuiteKind::EclipseBreak,
            Self::SlideBreak => SuiteKind::SlideBreak,
            _ => SuiteKind::DocBreak,
        }
    }

    fn from_hint(hint: i32) -> Self {
        match hint {
            APP_ECLIPSE_BREAK => Self::EclipseBreak,
            APP_SLIDE_BREAK => Self::SlideBreak,
            _ => Self::DocBreak,
        }
    }
}

#[derive(Clone)]
struct StagedExport {
    path: PathBuf,
    display_name: String,
    save_to_library: Option<(SuiteKind, String)>,
    created_at: Instant,
}

static PENDING_EXPORTS: OnceLock<Mutex<Vec<StagedExport>>> = OnceLock::new();
static NEXT_EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);

fn staged_exports() -> &'static Mutex<Vec<StagedExport>> {
    PENDING_EXPORTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn allocate_staged_export(name: &str, save_to_library: Option<(SuiteKind, String)>) -> String {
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
            save_to_library,
            created_at: Instant::now(),
        });
    }
    path.to_string_lossy().into_owned()
}

/// Unified `egui::FontDefinitions` shared across Home, Doc Break, Eclipse Break, and Slide Break.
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

fn build_grid_services(
    grid_inbox: GridInbox,
    grid_pic_inbox: Arc<Mutex<Option<GridInbox>>>,
) -> GridServices {
    let mut grid_services = GridServices::default();
    grid_services.inbox = Some(grid_inbox);
    grid_services.open_async = Some(Box::new(|| {
        android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "document", 0);
    }));
    grid_services.pick_picture_async = Some(Box::new(move |inbox: GridInbox| {
        if let Ok(mut slot) = grid_pic_inbox.lock() {
            *slot = Some(inbox);
        }
        android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "picture", 1);
    }));
    grid_services.pick_save = Some(Box::new(|name: &str| {
        Some(allocate_staged_export(name, None))
    }));
    grid_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
        let _ = android_saf_bridge::launch_save_picker(name, bytes);
    }));
    grid_services
}

struct OfficeBreakPcSuite {
    active: ActiveTab,
    last_editor: SuiteKind,
    home: UnifiedHomeState,
    word: WordApp,
    word_tx: mpsc::Sender<WordControlRequest>,
    sheet: SheetApp,
    deck_tx: mpsc::Sender<DeckControlRequest>,
    slide: SlideApp,
    word_inbox: WordInbox,
    grid_inbox: GridInbox,
    grid_pic_inbox: Arc<Mutex<Option<GridInbox>>>,
    deck_inbox: DeckInbox,
    android_app: AndroidApp,
    ui_zoom: f32,
    unified_fonts: FontDefinitions,
}

impl OfficeBreakPcSuite {
    fn new(cc: &eframe::CreationContext<'_>, android_app: AndroidApp) -> Self {
        android_saf_bridge::init_android_bridge(&android_app);

        let unified_fonts = build_unified_font_definitions();
        cc.egui_ctx.set_fonts(unified_fonts.clone());

        let home = UnifiedHomeState::load(android_saf_bridge::internal_data_dir());
        let start_tab = if home.options.start_on_home {
            ActiveTab::Home
        } else {
            ActiveTab::DocBreak
        };
        let ui_zoom = home.options.ui_zoom;

        // WordCraft (Doc Break)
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
                    let path = allocate_staged_export(&name, None);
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
            Some(allocate_staged_export(name, None))
        }));
        word_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
            android_saf_bridge::launch_save_picker(name, bytes)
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

        // GridCraft (Eclipse Break)
        let grid_inbox: GridInbox = Arc::new(Mutex::new(Vec::new()));
        let grid_pic_inbox: Arc<Mutex<Option<GridInbox>>> = Arc::new(Mutex::new(None));
        let mut grid_session = GridSession::new();
        grid_session.new_workbook();
        let sheet = SheetApp::new(
            grid_session,
            build_grid_services(grid_inbox.clone(), grid_pic_inbox.clone()),
        );

        // DeckCraft (Slide Break)
        let deck_inbox: DeckInbox = Arc::new(Mutex::new(Vec::new()));
        let mut deck_services = DeckServices::default();
        deck_services.inbox = Some(deck_inbox.clone());
        deck_services.open_async = Some(Box::new(|purpose: &str, req_id: u64| {
            android_saf_bridge::launch_open_picker(APP_SLIDE_BREAK, purpose, req_id);
        }));
        deck_services.pick_save = Some(Box::new(|name: &str| {
            Some(allocate_staged_export(name, None))
        }));
        deck_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
            let _ = android_saf_bridge::launch_save_picker(name, bytes);
        }));
        deckcraft_ui_egui::install_ime_pass_hooks(&cc.egui_ctx);
        let (deck_tx, deck_rx) = mpsc::channel::<DeckControlRequest>();
        let slide = SlideApp::new(DeckSession::with_new(), deck_services).with_control(deck_rx);

        Self {
            active: start_tab,
            last_editor: SuiteKind::DocBreak,
            home,
            word,
            word_tx,
            sheet,
            deck_tx,
            slide,
            word_inbox,
            grid_inbox,
            grid_pic_inbox,
            deck_inbox,
            android_app,
            ui_zoom,
            unified_fonts,
        }
    }

    fn send_word_cmd(&self, command: &str, params: serde_json::Value) {
        let (req, _rx) = WordControlRequest::new(
            "engine.execute",
            json!({ "command": command, "params": params }),
        );
        let _ = self.word_tx.send(req);
    }

    fn send_deck_cmd(&self, command: &str, params: serde_json::Value) {
        let (req, _rx) = DeckControlRequest::new(
            "engine.execute",
            json!({ "command": command, "params": params }),
        );
        let _ = self.deck_tx.send(req);
    }

    fn drain_staged_exports(&mut self) {
        let Ok(mut q) = staged_exports().lock() else {
            return;
        };
        let mut remaining = Vec::with_capacity(q.len());
        for item in q.drain(..) {
            if let Ok(bytes) = fs::read(&item.path) {
                if !bytes.is_empty() {
                    let _ = fs::remove_file(&item.path);
                    if let Some((kind, tag)) = item.save_to_library {
                        self.home.upsert_library_doc(&item.display_name, kind, &tag, &bytes);
                        self.home.write_recovery_snapshot(kind, &item.display_name, &bytes);
                    } else {
                        let _ = android_saf_bridge::launch_save_picker(&item.display_name, &bytes);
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

    fn process_bridge_events(&mut self, ctx: &egui::Context) {
        let events = android_saf_bridge::drain_events();
        if events.is_empty() {
            return;
        }
        for ev in events {
            match ev {
                NativeBridgeEvent::SwitchApp(hint) => {
                    self.active = ActiveTab::from_hint(hint);
                    self.last_editor = self.active.to_kind();
                }
                NativeBridgeEvent::FileOpened {
                    app_hint,
                    req_id,
                    name,
                    bytes,
                } => {
                    self.active = ActiveTab::from_hint(app_hint);
                    self.last_editor = self.active.to_kind();
                    self.home.active_export_kind = self.last_editor;
                    self.home.active_doc_name = name.clone();
                    match self.active {
                        ActiveTab::DocBreak | ActiveTab::Home => {
                            if let Ok(mut q) = self.word_inbox.lock() {
                                q.push((name, bytes));
                            }
                        }
                        ActiveTab::EclipseBreak => {
                            if req_id == 1 {
                                if let Ok(mut slot) = self.grid_pic_inbox.lock() {
                                    if let Some(pic_inbox) = slot.take() {
                                        if let Ok(mut q) = pic_inbox.lock() {
                                            q.push((name, bytes));
                                        }
                                        continue;
                                    }
                                }
                            }
                            if let Ok(mut q) = self.grid_inbox.lock() {
                                q.push((name, bytes));
                            }
                        }
                        ActiveTab::SlideBreak => {
                            if let Ok(mut q) = self.deck_inbox.lock() {
                                q.push(DeckInboxEvent::File(DeckInboxFile {
                                    id: req_id,
                                    name,
                                    bytes,
                                }));
                            }
                        }
                    }
                }
                NativeBridgeEvent::FileCancelled { app_hint, req_id } => {
                    if app_hint == APP_SLIDE_BREAK {
                        if let Ok(mut q) = self.deck_inbox.lock() {
                            q.push(DeckInboxEvent::Cancelled { id: req_id });
                        }
                    } else if app_hint == APP_ECLIPSE_BREAK && req_id == 1 {
                        if let Ok(mut slot) = self.grid_pic_inbox.lock() {
                            *slot = None;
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
            HomeAction::LaunchTemplate {
                kind,
                param,
                is_theme,
                title,
            } => {
                self.last_editor = kind;
                self.home.active_export_kind = kind;
                self.home.active_doc_name = title.clone();
                match kind {
                    SuiteKind::DocBreak => {
                        self.send_word_cmd("file.new", json!({ "template": param }));
                        self.active = ActiveTab::DocBreak;
                    }
                    SuiteKind::EclipseBreak => {
                        let mut gs = GridSession::new();
                        if param != "blank" {
                            if let Some(wb) = gridcraft_engine::sample::build(param) {
                                gs.add_document(GridDocState::new(
                                    wb,
                                    None,
                                    title,
                                    GridTrust::Local,
                                ));
                            } else {
                                gs.new_workbook();
                            }
                        } else {
                            gs.new_workbook();
                        }
                        self.sheet = SheetApp::new(
                            gs,
                            build_grid_services(self.grid_inbox.clone(), self.grid_pic_inbox.clone()),
                        );
                        self.active = ActiveTab::EclipseBreak;
                    }
                    SuiteKind::SlideBreak => {
                        let params = if param.is_empty() {
                            json!({})
                        } else if is_theme {
                            json!({ "theme": param })
                        } else {
                            json!({ "template": param })
                        };
                        self.send_deck_cmd("file.new", params);
                        self.active = ActiveTab::SlideBreak;
                    }
                }
                ctx.request_repaint();
            }
            HomeAction::OpenLibraryDoc { doc, bytes } | HomeAction::RestoreRecovery { kind: _, name: _, bytes, .. } => {
                // Both carry (name, bytes) — for RestoreRecovery we derive kind from extension
                let _ = doc;
                let _ = bytes;
            }
            HomeAction::ImportFromSaf => {
                android_saf_bridge::launch_open_picker(-1, "document", 0);
            }
            HomeAction::ExportFormat { kind, ext, title } => {
                let stem = std::path::Path::new(&title)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Document");
                let out_name = format!("{stem}.{ext}");
                match kind {
                    SuiteKind::DocBreak => {
                        if ext == "pdf" {
                            self.send_word_cmd("file.exportPdf", json!({ "path": out_name }));
                        } else if ext == "png" {
                            self.send_word_cmd("file.exportPng", json!({ "path": out_name }));
                        } else {
                            self.send_word_cmd("file.saveAs", json!({ "path": out_name }));
                        }
                    }
                    SuiteKind::EclipseBreak => {
                        self.active = ActiveTab::EclipseBreak;
                        self.home.status_banner = Some(
                            "Switched to Eclipse Break — use File → Export to pick PDF, CSV, or HTML.".into(),
                        );
                    }
                    SuiteKind::SlideBreak => {
                        let out_path = allocate_staged_export(&out_name, None);
                        let (req, _) = DeckControlRequest::new(
                            "app.export",
                            json!({ "path": out_path }),
                        );
                        let _ = self.deck_tx.send(req);
                    }
                }
            }
            HomeAction::PrintActiveDoc(kind) => {
                if kind == SuiteKind::DocBreak {
                    self.send_word_cmd("file.print", json!({}));
                }
                self.active = match kind {
                    SuiteKind::DocBreak => ActiveTab::DocBreak,
                    SuiteKind::EclipseBreak => ActiveTab::EclipseBreak,
                    SuiteKind::SlideBreak => ActiveTab::SlideBreak,
                };
            }
            HomeAction::SaveActiveToLibrary { kind, name, tag } => {
                let fname = if name.contains('.') {
                    name
                } else {
                    format!("{name}.{}", kind.ext())
                };
                match kind {
                    SuiteKind::DocBreak => {
                        let staged = allocate_staged_export(&fname, Some((kind, tag)));
                        self.send_word_cmd("file.saveAs", json!({ "path": staged }));
                    }
                    SuiteKind::SlideBreak => {
                        let staged = allocate_staged_export(&fname, Some((kind, tag)));
                        let (req, _) = DeckControlRequest::new(
                            "app.save",
                            json!({ "path": staged }),
                        );
                        let _ = self.deck_tx.send(req);
                    }
                    SuiteKind::EclipseBreak => {
                        self.home.status_banner = Some(
                            "Use Eclipse Break File → Save As to export your workbook to Android Storage.".into(),
                        );
                    }
                }
            }
            HomeAction::SaveActiveToDevice(kind) => match kind {
                SuiteKind::DocBreak => self.send_word_cmd("file.save", json!({})),
                SuiteKind::SlideBreak => self.send_deck_cmd("file.save", json!({})),
                SuiteKind::EclipseBreak => {
                    self.active = ActiveTab::EclipseBreak;
                }
            },
            HomeAction::EncryptDoc(pw) => {
                self.send_word_cmd("file.encrypt", json!({ "password": pw }));
                self.home.status_banner = Some("Password protection applied to Doc Break document.".into());
            }
            HomeAction::UpdateDocProperties {
                title,
                subject,
                author,
                keywords,
                category,
            } => {
                self.send_word_cmd(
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
            HomeAction::ApplyUserOptions(opts) => {
                self.ui_zoom = opts.ui_zoom;
            }
            HomeAction::SwitchToEditor(kind) => {
                self.last_editor = kind;
                self.active = match kind {
                    SuiteKind::DocBreak => ActiveTab::DocBreak,
                    SuiteKind::EclipseBreak => ActiveTab::EclipseBreak,
                    SuiteKind::SlideBreak => ActiveTab::SlideBreak,
                };
            }
        }
    }

    fn open_bytes_in_suite(&mut self, kind: SuiteKind, name: String, bytes: Vec<u8>) {
        self.last_editor = kind;
        self.home.active_export_kind = kind;
        self.home.active_doc_name = name.clone();
        match kind {
            SuiteKind::DocBreak => {
                if let Ok(mut q) = self.word_inbox.lock() {
                    q.push((name, bytes));
                }
                self.active = ActiveTab::DocBreak;
            }
            SuiteKind::EclipseBreak => {
                if let Ok(mut q) = self.grid_inbox.lock() {
                    q.push((name, bytes));
                }
                self.active = ActiveTab::EclipseBreak;
            }
            SuiteKind::SlideBreak => {
                if let Ok(mut q) = self.deck_inbox.lock() {
                    q.push(DeckInboxEvent::File(DeckInboxFile {
                        id: 0,
                        name,
                        bytes,
                    }));
                }
                self.active = ActiveTab::SlideBreak;
            }
        }
    }
}

impl eframe::App for OfficeBreakPcSuite {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_bridge_events(ctx);
        self.drain_staged_exports();
        ctx.set_zoom_factor(self.ui_zoom);

        // Always tick engines so ControlRequests & Inbox deliveries process even from Unified Home
        self.word.logic(ctx);
        self.sheet.logic(ctx);
        self.slide.logic(ctx);
        ensure_unified_fonts(ctx, &self.unified_fonts);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        match self.active {
            ActiveTab::Home => {}
            ActiveTab::DocBreak => self.word.raw_input_hook(ctx, raw),
            ActiveTab::EclipseBreak => self.sheet.raw_input_hook(ctx, raw),
            ActiveTab::SlideBreak => self.slide.raw_input_hook(ctx, raw),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("office_break_suite_switcher")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(10, 15, 28))
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 32,
                        bottom: 6,
                    }),
            )
            .show(ui, |bar| {
                bar.horizontal_wrapped(|h| {
                    let home_sel = self.active == ActiveTab::Home;
                    if h.selectable_label(
                        home_sel,
                        RichText::new("🏠  Home")
                            .strong()
                            .color(if home_sel {
                                Color32::from_rgb(147, 197, 253)
                            } else {
                                Color32::from_rgb(203, 213, 225)
                            }),
                    )
                    .clicked()
                    {
                        self.active = ActiveTab::Home;
                    }

                    let doc_sel = self.active == ActiveTab::DocBreak;
                    if h.selectable_label(
                        doc_sel,
                        RichText::new("W  Doc Break")
                            .strong()
                            .color(if doc_sel {
                                Color32::from_rgb(96, 165, 250)
                            } else {
                                Color32::from_rgb(203, 213, 225)
                            }),
                    )
                    .clicked()
                    {
                        self.active = ActiveTab::DocBreak;
                        self.last_editor = SuiteKind::DocBreak;
                        self.home.active_export_kind = SuiteKind::DocBreak;
                    }

                    let sheet_sel = self.active == ActiveTab::EclipseBreak;
                    if h.selectable_label(
                        sheet_sel,
                        RichText::new("X  Eclipse Break")
                            .strong()
                            .color(if sheet_sel {
                                Color32::from_rgb(52, 211, 153)
                            } else {
                                Color32::from_rgb(203, 213, 225)
                            }),
                    )
                    .clicked()
                    {
                        self.active = ActiveTab::EclipseBreak;
                        self.last_editor = SuiteKind::EclipseBreak;
                        self.home.active_export_kind = SuiteKind::EclipseBreak;
                    }

                    let slide_sel = self.active == ActiveTab::SlideBreak;
                    if h.selectable_label(
                        slide_sel,
                        RichText::new("P  Slide Break")
                            .strong()
                            .color(if slide_sel {
                                Color32::from_rgb(251, 146, 60)
                            } else {
                                Color32::from_rgb(203, 213, 225)
                            }),
                    )
                    .clicked()
                    {
                        self.active = ActiveTab::SlideBreak;
                        self.last_editor = SuiteKind::SlideBreak;
                        self.home.active_export_kind = SuiteKind::SlideBreak;
                    }

                    h.separator();

                    let btn_color = Color32::from_rgb(226, 232, 240);
                    if h.button(RichText::new("Open").color(btn_color)).clicked() {
                        android_saf_bridge::launch_open_picker(
                            match self.active {
                                ActiveTab::EclipseBreak => APP_ECLIPSE_BREAK,
                                ActiveTab::SlideBreak => APP_SLIDE_BREAK,
                                ActiveTab::DocBreak => APP_DOC_BREAK,
                                ActiveTab::Home => -1,
                            },
                            "document",
                            0,
                        );
                    }
                    if h.button(RichText::new("Export PDF").color(btn_color)).clicked() {
                        self.home.active_export_kind = if self.active == ActiveTab::Home {
                            self.last_editor
                        } else {
                            self.active.to_kind()
                        };
                        self.home.section = unified_home::HomeSection::ExportPrint;
                        self.active = ActiveTab::Home;
                    }
                    if h.button(RichText::new("A-").color(btn_color)).clicked() {
                        self.ui_zoom = (self.ui_zoom - 0.1).clamp(0.65, 1.6);
                    }
                    if h.button(RichText::new("A+").color(btn_color)).clicked() {
                        self.ui_zoom = (self.ui_zoom + 0.1).clamp(0.65, 1.6);
                    }
                    if h.button(RichText::new("Keyboard").color(btn_color)).clicked() {
                        self.android_app.show_soft_input(true);
                    }
                });
            });

        match self.active {
            ActiveTab::Home => {
                let act = self.home.ui(ui);
                match act {
                    HomeAction::OpenLibraryDoc { doc, bytes } => {
                        self.open_bytes_in_suite(doc.kind, doc.name, bytes);
                    }
                    HomeAction::RestoreRecovery { kind, name, bytes } => {
                        self.open_bytes_in_suite(kind, name, bytes);
                    }
                    other => self.handle_home_action(other, ui.ctx()),
                }
            }
            ActiveTab::DocBreak => self.word.ui(ui),
            ActiveTab::EclipseBreak => self.sheet.ui(ui),
            ActiveTab::SlideBreak => self.slide.ui(ui),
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
