#![cfg(target_os = "android")]

use std::sync::{Arc, Mutex};

use android_activity::AndroidApp;
use deckcraft_engine::Session as DeckSession;
use deckcraft_ui_egui::{
    Inbox as DeckInbox, InboxEvent as DeckInboxEvent, InboxFile as DeckInboxFile,
    Services as DeckServices, SlideApp,
};
use egui::{Color32, FontData, FontDefinitions, FontFamily, RichText};
use gridcraft_engine::Session as GridSession;
use gridcraft_ui_egui::{Inbox as GridInbox, Services as GridServices, SheetApp};
use wordcraft_doc::Document as WordDocument;
use wordcraft_engine::Session as WordSession;
use wordcraft_ui_egui::{Inbox as WordInbox, Services as WordServices, WordApp};

use crate::android_saf_bridge::{
    self, NativeBridgeEvent, APP_DOC_BREAK, APP_ECLIPSE_BREAK, APP_SLIDE_BREAK,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveSuiteApp {
    DocBreak,
    EclipseBreak,
    SlideBreak,
}

impl ActiveSuiteApp {
    fn to_hint(self) -> i32 {
        match self {
            Self::DocBreak => APP_DOC_BREAK,
            Self::EclipseBreak => APP_ECLIPSE_BREAK,
            Self::SlideBreak => APP_SLIDE_BREAK,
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

/// Builds a single unified `egui::FontDefinitions` shared across Doc Break (WordCraft),
/// Eclipse Break (GridCraft), and Slide Break (DeckCraft) using authentic open-source fonts.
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

    // WordCraft custom families
    fonts.families.insert(FontFamily::Name("medium".into()), ui_regular.clone());
    fonts.families.insert(FontFamily::Name("semibold".into()), ui_bold.clone());

    // DeckCraft custom family
    fonts.families.insert(FontFamily::Name("bold".into()), ui_bold.clone());

    // GridCraft custom families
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

struct OfficeBreakPcSuite {
    active: ActiveSuiteApp,
    word: WordApp,
    sheet: SheetApp,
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

        // WordCraft (Doc Break) native SAF Services
        let word_inbox: WordInbox = Arc::new(Mutex::new(Vec::new()));
        let mut word_services = WordServices::default();
        word_services.inbox = Some(word_inbox.clone());
        word_services.open_async = Some(Box::new(|purpose: &str| {
            android_saf_bridge::launch_open_picker(APP_DOC_BREAK, purpose, 0);
        }));
        word_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
            android_saf_bridge::launch_save_picker(name, bytes)
        }));
        let word = WordApp::new(WordSession::new(WordDocument::new()), word_services);

        // GridCraft (Eclipse Break) native SAF Services
        let grid_inbox: GridInbox = Arc::new(Mutex::new(Vec::new()));
        let grid_pic_inbox: Arc<Mutex<Option<GridInbox>>> = Arc::new(Mutex::new(None));
        let grid_pic_slot = grid_pic_inbox.clone();
        let mut grid_services = GridServices::default();
        grid_services.inbox = Some(grid_inbox.clone());
        grid_services.open_async = Some(Box::new(|| {
            android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "document", 0);
        }));
        grid_services.pick_picture_async = Some(Box::new(move |inbox: GridInbox| {
            if let Ok(mut slot) = grid_pic_slot.lock() {
                *slot = Some(inbox);
            }
            android_saf_bridge::launch_open_picker(APP_ECLIPSE_BREAK, "picture", 1);
        }));
        grid_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
            let _ = android_saf_bridge::launch_save_picker(name, bytes);
        }));
        let mut grid_session = GridSession::new();
        grid_session.new_workbook();
        let sheet = SheetApp::new(grid_session, grid_services);

        // DeckCraft (Slide Break) native SAF Services
        let deck_inbox: DeckInbox = Arc::new(Mutex::new(Vec::new()));
        let mut deck_services = DeckServices::default();
        deck_services.inbox = Some(deck_inbox.clone());
        deck_services.open_async = Some(Box::new(|purpose: &str, req_id: u64| {
            android_saf_bridge::launch_open_picker(APP_SLIDE_BREAK, purpose, req_id);
        }));
        deck_services.download = Some(Box::new(|name: &str, bytes: &[u8]| {
            let _ = android_saf_bridge::launch_save_picker(name, bytes);
        }));
        deckcraft_ui_egui::install_ime_pass_hooks(&cc.egui_ctx);
        let slide = SlideApp::new(DeckSession::with_new(), deck_services);

        Self {
            active: ActiveSuiteApp::DocBreak,
            word,
            sheet,
            slide,
            word_inbox,
            grid_inbox,
            grid_pic_inbox,
            deck_inbox,
            android_app,
            ui_zoom: 1.0,
            unified_fonts,
        }
    }

    fn process_bridge_events(&mut self, ctx: &egui::Context) {
        let events = android_saf_bridge::drain_events();
        if events.is_empty() {
            return;
        }
        for ev in events {
            match ev {
                NativeBridgeEvent::SwitchApp(hint) => {
                    self.active = ActiveSuiteApp::from_hint(hint);
                }
                NativeBridgeEvent::FileOpened {
                    app_hint,
                    req_id,
                    name,
                    bytes,
                } => {
                    self.active = ActiveSuiteApp::from_hint(app_hint);
                    match self.active {
                        ActiveSuiteApp::DocBreak => {
                            if let Ok(mut q) = self.word_inbox.lock() {
                                q.push((name, bytes));
                            }
                        }
                        ActiveSuiteApp::EclipseBreak => {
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
                        ActiveSuiteApp::SlideBreak => {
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
}

impl eframe::App for OfficeBreakPcSuite {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_bridge_events(ctx);
        ctx.set_zoom_factor(self.ui_zoom);
        match self.active {
            ActiveSuiteApp::DocBreak => self.word.logic(ctx),
            ActiveSuiteApp::EclipseBreak => self.sheet.logic(ctx),
            ActiveSuiteApp::SlideBreak => self.slide.logic(ctx),
        }
        ensure_unified_fonts(ctx, &self.unified_fonts);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        match self.active {
            ActiveSuiteApp::DocBreak => self.word.raw_input_hook(ctx, raw),
            ActiveSuiteApp::EclipseBreak => self.sheet.raw_input_hook(ctx, raw),
            ActiveSuiteApp::SlideBreak => self.slide.raw_input_hook(ctx, raw),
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
                    let doc_sel = self.active == ActiveSuiteApp::DocBreak;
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
                        self.active = ActiveSuiteApp::DocBreak;
                    }

                    let sheet_sel = self.active == ActiveSuiteApp::EclipseBreak;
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
                        self.active = ActiveSuiteApp::EclipseBreak;
                    }

                    let slide_sel = self.active == ActiveSuiteApp::SlideBreak;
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
                        self.active = ActiveSuiteApp::SlideBreak;
                    }

                    h.separator();

                    let btn_color = Color32::from_rgb(226, 232, 240);
                    if h.button(RichText::new("Open").color(btn_color)).clicked() {
                        android_saf_bridge::launch_open_picker(
                            self.active.to_hint(),
                            "document",
                            0,
                        );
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
            ActiveSuiteApp::DocBreak => self.word.ui(ui),
            ActiveSuiteApp::EclipseBreak => self.sheet.ui(ui),
            ActiveSuiteApp::SlideBreak => self.slide.ui(ui),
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
