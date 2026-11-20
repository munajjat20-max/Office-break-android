#![cfg(target_os = "android")]

use android_activity::AndroidApp;
use deckcraft_engine::Session as DeckSession;
use deckcraft_ui_egui::{Services as DeckServices, SlideApp};
use egui::{Color32, RichText};
use gridcraft_engine::Session as GridSession;
use gridcraft_ui_egui::{Services as GridServices, SheetApp};
use wordcraft_doc::Document as WordDocument;
use wordcraft_engine::Session as WordSession;
use wordcraft_ui_egui::{Services as WordServices, WordApp};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveSuiteApp {
    DocBreak,
    EclipseBreak,
    SlideBreak,
}

struct OfficeBreakPcSuite {
    active: ActiveSuiteApp,
    word: WordApp,
    sheet: SheetApp,
    slide: SlideApp,
    android_app: AndroidApp,
    ui_zoom: f32,
}

impl OfficeBreakPcSuite {
    fn new(cc: &eframe::CreationContext<'_>, android_app: AndroidApp) -> Self {
        let word = WordApp::new(WordSession::new(WordDocument::new()), WordServices::default());

        let mut grid_session = GridSession::new();
        grid_session.new_workbook();
        let sheet = SheetApp::new(grid_session, GridServices::default());

        deckcraft_ui_egui::install_ime_pass_hooks(&cc.egui_ctx);
        let slide = SlideApp::new(DeckSession::with_new(), DeckServices::default());

        Self {
            active: ActiveSuiteApp::DocBreak,
            word,
            sheet,
            slide,
            android_app,
            ui_zoom: 1.0,
        }
    }
}

impl eframe::App for OfficeBreakPcSuite {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_zoom_factor(self.ui_zoom);
        match self.active {
            ActiveSuiteApp::DocBreak => self.word.logic(ctx),
            ActiveSuiteApp::EclipseBreak => self.sheet.logic(ctx),
            ActiveSuiteApp::SlideBreak => self.slide.logic(ctx),
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        match self.active {
            ActiveSuiteApp::DocBreak => self.word.raw_input_hook(ctx, raw),
            ActiveSuiteApp::EclipseBreak => self.sheet.raw_input_hook(ctx, raw),
            ActiveSuiteApp::SlideBreak => self.slide.raw_input_hook(ctx, raw),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Top safe-area + unified 3-in-1 PC Suite Switcher Bar
        egui::TopBottomPanel::top("office_break_suite_switcher")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(10, 15, 28))
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 32, // Safe clearance below Android status bar
                        bottom: 6,
                    }),
            )
            .show(&ctx, |bar| {
                bar.horizontal_wrapped(|h| {
                    let doc_sel = self.active == ActiveSuiteApp::DocBreak;
                    if h.selectable_label(
                        doc_sel,
                        RichText::new("W  Doc Break")
                            .strong()
                            .color(if doc_sel { Color32::from_rgb(96, 165, 250) } else { Color32::from_rgb(203, 213, 225) }),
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
                            .color(if sheet_sel { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(203, 213, 225) }),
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
                            .color(if slide_sel { Color32::from_rgb(251, 146, 60) } else { Color32::from_rgb(203, 213, 225) }),
                    )
                    .clicked()
                    {
                        self.active = ActiveSuiteApp::SlideBreak;
                    }

                    h.separator();

                    if h.button("A-").clicked() {
                        self.ui_zoom = (self.ui_zoom - 0.1).clamp(0.65, 1.6);
                    }
                    if h.button("A+").clicked() {
                        self.ui_zoom = (self.ui_zoom + 0.1).clamp(0.65, 1.6);
                    }
                    if h.button("Keyboard").clicked() {
                        self.android_app.show_soft_input(true);
                    }
                });
            });

        // Full 1:1 PC-level ArtCraft UI rendered natively via wgpu (zero WebView/WebGL)
        match self.active {
            ActiveSuiteApp::DocBreak => self.word.ui(ui),
            ActiveSuiteApp::EclipseBreak => self.sheet.ui(ui),
            ActiveSuiteApp::SlideBreak => self.slide.ui(ui),
        }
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
