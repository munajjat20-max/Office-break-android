#![cfg(target_os = "android")]

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Color32, CornerRadius, Margin, RichText, ScrollArea, Stroke, Ui, vec2};
use serde::{Deserialize, Serialize};

use crate::android_saf_bridge;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SuiteKind {
    DocBreak,
    EclipseBreak,
    SlideBreak,
}

impl SuiteKind {
    pub fn badge(self) -> (&'static str, Color32) {
        match self {
            Self::DocBreak => ("W", Color32::from_rgb(59, 130, 246)),
            Self::EclipseBreak => ("X", Color32::from_rgb(16, 185, 129)),
            Self::SlideBreak => ("P", Color32::from_rgb(249, 115, 22)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DocBreak => "Doc Break",
            Self::EclipseBreak => "Eclipse Break",
            Self::SlideBreak => "Slide Break",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::DocBreak => "docx",
            Self::EclipseBreak => "xlsx",
            Self::SlideBreak => "pptx",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HomeSection {
    MyDocuments,
    Recent,
    Favorites,
    Recover,
    Info,
    ExportPrint,
    Options,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TemplateFilter {
    All,
    DocBreak,
    EclipseBreak,
    SlideBreak,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    NewestFirst,
    NameAsc,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LibraryDoc {
    pub id: String,
    pub name: String,
    pub kind: SuiteKind,
    pub tag: String,
    pub pinned: bool,
    pub modified_epoch: u64,
    pub size_bytes: u64,
    pub file_rel: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SuiteOptions {
    pub user_name: String,
    pub initials: String,
    pub start_on_home: bool,
    pub ui_zoom: f32,
}

impl Default for SuiteOptions {
    fn default() -> Self {
        Self {
            user_name: "Office Break User".into(),
            initials: "OB".into(),
            start_on_home: true,
            ui_zoom: 1.0,
        }
    }
}

pub struct TemplateDef {
    pub id: &'static str,
    pub kind: SuiteKind,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub default_name: &'static str,
    pub param: &'static str,
    pub is_theme: bool,
}

pub const ALL_TEMPLATES: &[TemplateDef] = &[
    // Doc Break (5)
    TemplateDef { id: "doc_blank", kind: SuiteKind::DocBreak, title: "Blank Document", subtitle: "Clean empty Word document", default_name: "Document.docx", param: "blank", is_theme: false },
    TemplateDef { id: "doc_sample", kind: SuiteKind::DocBreak, title: "Studio Handbook", subtitle: "Team operating guide & checklist", default_name: "Studio Handbook.docx", param: "sample", is_theme: false },
    TemplateDef { id: "doc_letter", kind: SuiteKind::DocBreak, title: "Business Letter", subtitle: "Formal business correspondence", default_name: "Business Letter.docx", param: "letter", is_theme: false },
    TemplateDef { id: "doc_resume", kind: SuiteKind::DocBreak, title: "Modern Résumé", subtitle: "Modern curriculum vitae layout", default_name: "Modern Resume.docx", param: "resume", is_theme: false },
    TemplateDef { id: "doc_report", kind: SuiteKind::DocBreak, title: "Executive Report", subtitle: "Executive spec & analysis report", default_name: "Executive Report.docx", param: "report", is_theme: false },
    // Eclipse Break (4)
    TemplateDef { id: "sheet_blank", kind: SuiteKind::EclipseBreak, title: "Blank Workbook", subtitle: "Empty calculation grid", default_name: "Workbook.xlsx", param: "blank", is_theme: false },
    TemplateDef { id: "sheet_budget", kind: SuiteKind::EclipseBreak, title: "Household Budget", subtitle: "Monthly expenses & formulas", default_name: "Household Budget.xlsx", param: "budget", is_theme: false },
    TemplateDef { id: "sheet_sales", kind: SuiteKind::EclipseBreak, title: "Quarterly Sales", subtitle: "Regional Q1–Q4 revenue tracker", default_name: "Quarterly Sales.xlsx", param: "sales", is_theme: false },
    TemplateDef { id: "sheet_grades", kind: SuiteKind::EclipseBreak, title: "Gradebook", subtitle: "Student scores & averages", default_name: "Gradebook.xlsx", param: "grades", is_theme: false },
    // Slide Break (9)
    TemplateDef { id: "slide_blank", kind: SuiteKind::SlideBreak, title: "Blank Presentation", subtitle: "Clean 16:9 widescreen slide", default_name: "Presentation.pptx", param: "", is_theme: false },
    TemplateDef { id: "slide_deckcraft", kind: SuiteKind::SlideBreak, title: "DeckCraft", subtitle: "Classic crisp presentation theme", default_name: "DeckCraft.pptx", param: "DeckCraft", is_theme: true },
    TemplateDef { id: "slide_harbor", kind: SuiteKind::SlideBreak, title: "Harbor", subtitle: "Cool slate & teal palette", default_name: "Harbor.pptx", param: "Harbor", is_theme: true },
    TemplateDef { id: "slide_ember", kind: SuiteKind::SlideBreak, title: "Ember", subtitle: "Warm terracotta & amber theme", default_name: "Ember.pptx", param: "Ember", is_theme: true },
    TemplateDef { id: "slide_meadow", kind: SuiteKind::SlideBreak, title: "Meadow", subtitle: "Fresh botanical green theme", default_name: "Meadow.pptx", param: "Meadow", is_theme: true },
    TemplateDef { id: "slide_nocturne", kind: SuiteKind::SlideBreak, title: "Nocturne", subtitle: "High-contrast dark keynote theme", default_name: "Nocturne.pptx", param: "Nocturne", is_theme: true },
    TemplateDef { id: "slide_briefing", kind: SuiteKind::SlideBreak, title: "Briefing", subtitle: "Executive status deck", default_name: "Briefing.pptx", param: "Briefing", is_theme: false },
    TemplateDef { id: "slide_lesson", kind: SuiteKind::SlideBreak, title: "Lesson", subtitle: "Structured lecture deck", default_name: "Lesson.pptx", param: "Lesson", is_theme: false },
    TemplateDef { id: "slide_pitch", kind: SuiteKind::SlideBreak, title: "Pitch", subtitle: "Startup & product pitch deck", default_name: "Pitch.pptx", param: "Pitch", is_theme: false },
];

pub const ALL_TAGS: &[&str] = &[
    "General", "Personal", "Work", "Life", "Study", "Projects", "Urgent",
];

pub enum HomeAction {
    None,
    LaunchTemplate {
        kind: SuiteKind,
        param: &'static str,
        is_theme: bool,
        title: String,
    },
    OpenLibraryDoc {
        doc: LibraryDoc,
        bytes: Vec<u8>,
    },
    ImportFromSaf,
    ExportFormat {
        kind: SuiteKind,
        ext: String,
        title: String,
    },
    PrintActiveDoc(SuiteKind),
    SaveActiveToLibrary {
        kind: SuiteKind,
        name: String,
        tag: String,
    },
    SaveActiveToDevice(SuiteKind),
    EncryptDoc(String),
    UpdateDocProperties {
        title: String,
        subject: String,
        author: String,
        keywords: String,
        category: String,
    },
    ApplyUserOptions(SuiteOptions),
    SwitchToEditor(SuiteKind),
    RestoreRecovery {
        kind: SuiteKind,
        name: String,
        bytes: Vec<u8>,
    },
}

pub struct UnifiedHomeState {
    pub section: HomeSection,
    pub template_filter: TemplateFilter,
    pub module_filter: Option<SuiteKind>,
    pub tag_filter: Option<String>,
    pub search_query: String,
    pub sort_order: SortOrder,
    pub docs: Vec<LibraryDoc>,
    pub options: SuiteOptions,
    pub active_export_kind: SuiteKind,
    pub active_doc_name: String,
    pub prop_title: String,
    pub prop_subject: String,
    pub prop_author: String,
    pub prop_keywords: String,
    pub prop_category: String,
    pub encrypt_password: String,
    pub rename_target: Option<(String, String)>,
    pub delete_target: Option<LibraryDoc>,
    pub status_banner: Option<String>,
    pub data_dir: PathBuf,
}

impl UnifiedHomeState {
    pub fn load(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(data_dir.join("library"));
        let _ = fs::create_dir_all(data_dir.join("recovery"));
        let _ = fs::create_dir_all(data_dir.join("exports"));

        let docs: Vec<LibraryDoc> = fs::read_to_string(data_dir.join("library.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let options: SuiteOptions = fs::read_to_string(data_dir.join("options.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        Self {
            section: HomeSection::MyDocuments,
            template_filter: TemplateFilter::All,
            module_filter: None,
            tag_filter: None,
            search_query: String::new(),
            sort_order: SortOrder::NewestFirst,
            docs,
            prop_author: options.user_name.clone(),
            options,
            active_export_kind: SuiteKind::DocBreak,
            active_doc_name: "Document.docx".into(),
            prop_title: String::new(),
            prop_subject: String::new(),
            prop_keywords: String::new(),
            prop_category: String::new(),
            encrypt_password: String::new(),
            rename_target: None,
            delete_target: None,
            status_banner: None,
            data_dir,
        }
    }

    pub fn save_index(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.docs) {
            let _ = fs::write(self.data_dir.join("library.json"), json);
        }
    }

    pub fn save_options(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.options) {
            let _ = fs::write(self.data_dir.join("options.json"), json);
        }
    }

    pub fn upsert_library_doc(&mut self, name: &str, kind: SuiteKind, tag: &str, bytes: &[u8]) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let safe_name = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ' ' { c } else { '_' })
            .collect::<String>();
        let id = format!("doc_{now}_{}", self.docs.len() + 1);
        let rel = format!("library/{id}_{safe_name}");
        if fs::write(self.data_dir.join(&rel), bytes).is_ok() {
            if let Some(existing) = self.docs.iter_mut().find(|d| d.name == name && d.kind == kind) {
                let _ = fs::remove_file(self.data_dir.join(&existing.file_rel));
                existing.file_rel = rel;
                existing.modified_epoch = now;
                existing.size_bytes = bytes.len() as u64;
                if !tag.is_empty() {
                    existing.tag = tag.to_string();
                }
            } else {
                self.docs.push(LibraryDoc {
                    id,
                    name: name.to_string(),
                    kind,
                    tag: if tag.is_empty() { "General".into() } else { tag.to_string() },
                    pinned: false,
                    modified_epoch: now,
                    size_bytes: bytes.len() as u64,
                    file_rel: rel,
                });
            }
            self.save_index();
            self.status_banner = Some(format!("Saved \"{name}\" to My documents"));
        }
    }

    pub fn write_recovery_snapshot(&self, kind: SuiteKind, name: &str, bytes: &[u8]) {
        let fname = match kind {
            SuiteKind::DocBreak => "autosave_doc.docx",
            SuiteKind::EclipseBreak => "autosave_sheet.xlsx",
            SuiteKind::SlideBreak => "autosave_slide.pptx",
        };
        let path = self.data_dir.join("recovery").join(fname);
        let _ = fs::write(path, bytes);
        let meta_path = self.data_dir.join("recovery").join(format!("{fname}.meta"));
        let _ = fs::write(meta_path, name);
    }

    pub fn ui(&mut self, ui: &mut Ui) -> HomeAction {
        let mut action = HomeAction::None;

        let bg_main = Color32::from_rgb(13, 18, 32);
        let bg_sidebar = Color32::from_rgb(17, 24, 42);
        let bg_card = Color32::from_rgb(24, 33, 56);
        let border_col = Color32::from_rgb(42, 56, 88);
        let text_main = Color32::from_rgb(241, 245, 249);
        let text_dim = Color32::from_rgb(148, 163, 184);
        let accent_blue = Color32::from_rgb(59, 130, 246);

        egui::Frame::new()
            .fill(bg_main)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.horizontal_top(|row| {
                    let full_h = row.available_height();
                    // Left Sidebar
                    egui::Frame::new()
                        .fill(bg_sidebar)
                        .stroke(Stroke::new(1.0, border_col))
                        .inner_margin(Margin::same(12))
                        .show(row, |side| {
                            side.set_width(220.0);
                            side.set_min_height(full_h);
                            ScrollArea::vertical().id_salt("home_sidebar").show(side, |s| {
                                s.horizontal(|hdr| {
                                    hdr.label(RichText::new("Office Break").size(18.0).strong().color(text_main));
                                    hdr.label(RichText::new("v3.1.0").size(11.0).color(accent_blue));
                                });
                                s.add_space(10.0);

                                let create_btn = egui::Button::new(
                                    RichText::new("+  Create Blank Doc").strong().color(Color32::WHITE),
                                )
                                .fill(accent_blue)
                                .min_size(vec2(196.0, 34.0))
                                .corner_radius(CornerRadius::same(8));
                                if s.add(create_btn).clicked() {
                                    action = HomeAction::LaunchTemplate {
                                        kind: SuiteKind::DocBreak,
                                        param: "blank",
                                        is_theme: false,
                                        title: "Document.docx".into(),
                                    };
                                }
                                s.add_space(12.0);

                                self.nav_item(s, "My documents", self.docs.len().to_string(), self.section == HomeSection::MyDocuments && self.module_filter.is_none() && self.tag_filter.is_none(), || {}, |me| {
                                    me.section = HomeSection::MyDocuments;
                                    me.module_filter = None;
                                    me.tag_filter = None;
                                });
                                let fav_count = self.docs.iter().filter(|d| d.pinned).count();
                                self.nav_item(s, "Recent documents", String::new(), self.section == HomeSection::Recent, || {}, |me| {
                                    me.section = HomeSection::Recent;
                                    me.module_filter = None;
                                    me.tag_filter = None;
                                });
                                self.nav_item(s, "Favorites (Pinned)", fav_count.to_string(), self.section == HomeSection::Favorites, || {}, |me| {
                                    me.section = HomeSection::Favorites;
                                    me.module_filter = None;
                                    me.tag_filter = None;
                                });
                                self.nav_item(s, "Recover unsaved", String::new(), self.section == HomeSection::Recover, || {}, |me| {
                                    me.section = HomeSection::Recover;
                                });

                                s.add_space(14.0);
                                s.label(RichText::new("SUITE MODULES").size(11.0).strong().color(text_dim));
                                s.add_space(4.0);
                                for kind in [SuiteKind::DocBreak, SuiteKind::EclipseBreak, SuiteKind::SlideBreak] {
                                    let cnt = self.docs.iter().filter(|d| d.kind == kind).count();
                                    let active = self.section == HomeSection::MyDocuments && self.module_filter == Some(kind);
                                    let (badge, _) = kind.badge();
                                    let label = format!("{badge}  {}", kind.label());
                                    if s.selectable_label(active, RichText::new(format!("{label} ({cnt})")).color(text_main)).clicked() {
                                        self.section = HomeSection::MyDocuments;
                                        self.module_filter = Some(kind);
                                        self.tag_filter = None;
                                    }
                                }

                                s.add_space(14.0);
                                s.label(RichText::new("TAGS").size(11.0).strong().color(text_dim));
                                s.add_space(4.0);
                                for tag in ALL_TAGS {
                                    let active = self.section == HomeSection::MyDocuments && self.tag_filter.as_deref() == Some(*tag);
                                    if s.selectable_label(active, RichText::new(format!("•  {tag}")).color(text_main)).clicked() {
                                        self.section = HomeSection::MyDocuments;
                                        self.tag_filter = Some((*tag).to_string());
                                        self.module_filter = None;
                                    }
                                }

                                s.add_space(16.0);
                                s.separator();
                                s.add_space(8.0);
                                s.label(RichText::new("DOCUMENT TOOLS").size(11.0).strong().color(text_dim));
                                s.add_space(4.0);
                                if s.selectable_label(self.section == HomeSection::ExportPrint, RichText::new("Export & Print (PDF...)").color(text_main)).clicked() {
                                    self.section = HomeSection::ExportPrint;
                                }
                                if s.selectable_label(self.section == HomeSection::Info, RichText::new("Info & Protect").color(text_main)).clicked() {
                                    self.section = HomeSection::Info;
                                }
                                if s.selectable_label(self.section == HomeSection::Options, RichText::new("Options / Settings").color(text_main)).clicked() {
                                    self.section = HomeSection::Options;
                                }
                                if s.selectable_label(self.section == HomeSection::About, RichText::new("About & Licenses").color(text_main)).clicked() {
                                    self.section = HomeSection::About;
                                }
                            });
                        });

                    // Main Right Workspace
                    egui::Frame::new()
                        .fill(bg_main)
                        .inner_margin(Margin::same(18))
                        .show(row, |main| {
                            main.set_min_height(full_h);
                            ScrollArea::vertical().id_salt("home_main").show(main, |ui| {
                                if let Some(msg) = self.status_banner.clone() {
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(20, 45, 82))
                                        .stroke(Stroke::new(1.0, accent_blue))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::symmetric(12, 8))
                                        .show(ui, |b| {
                                            b.horizontal(|h| {
                                                h.label(RichText::new(msg).color(text_main));
                                                if h.small_button("Dismiss").clicked() {
                                                    self.status_banner = None;
                                                }
                                            });
                                        });
                                    ui.add_space(10.0);
                                }

                                match self.section {
                                    HomeSection::MyDocuments | HomeSection::Recent | HomeSection::Favorites => {
                                        action = self.render_documents_and_templates(ui, bg_card, border_col, text_main, text_dim, accent_blue);
                                    }
                                    HomeSection::ExportPrint => {
                                        action = self.render_export_print(ui, bg_card, border_col, text_main, text_dim, accent_blue);
                                    }
                                    HomeSection::Info => {
                                        action = self.render_info_protect(ui, bg_card, border_col, text_main, text_dim, accent_blue);
                                    }
                                    HomeSection::Recover => {
                                        action = self.render_recover(ui, bg_card, border_col, text_main, text_dim);
                                    }
                                    HomeSection::Options => {
                                        action = self.render_options(ui, bg_card, border_col, text_main, text_dim, accent_blue);
                                    }
                                    HomeSection::About => {
                                        self.render_about(ui, bg_card, border_col, text_main, text_dim, accent_blue);
                                    }
                                }
                            });
                        });
                });
            });

        // Confirmation Modal for Delete
        if let Some(doc) = self.delete_target.clone() {
            egui::Window::new("Delete Document?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    w.label(format!("Delete \"{}\" ({:.1} KB)?", doc.name, doc.size_bytes as f64 / 1024.0));
                    w.add_space(8.0);
                    w.horizontal(|h| {
                        if h.button("Cancel").clicked() {
                            self.delete_target = None;
                        }
                        if h.button(RichText::new("Delete").color(Color32::from_rgb(248, 113, 113))).clicked() {
                            let _ = fs::remove_file(self.data_dir.join(&doc.file_rel));
                            self.docs.retain(|d| d.id != doc.id);
                            self.save_index();
                            self.delete_target = None;
                        }
                    });
                });
        }

        // Rename Modal
        if let Some((id, mut draft)) = self.rename_target.clone() {
            let mut keep_open = true;
            let mut commit = false;
            egui::Window::new("Rename Document")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    w.text_edit_singleline(&mut draft);
                    w.add_space(8.0);
                    w.horizontal(|h| {
                        if h.button("Cancel").clicked() {
                            keep_open = false;
                        }
                        if h.button("Save Name").clicked() {
                            commit = true;
                            keep_open = false;
                        }
                    });
                });
            if commit && !draft.trim().is_empty() {
                if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
                    d.name = draft.trim().to_string();
                    self.save_index();
                }
            }
            self.rename_target = if keep_open { Some((id, draft)) } else { None };
        }

        action
    }

    fn nav_item<F, G>(&mut self, ui: &mut Ui, label: &str, count: String, active: bool, _prep: F, on_click: G)
    where
        F: FnOnce(),
        G: FnOnce(&mut Self),
    {
        let text = if count.is_empty() {
            label.to_string()
        } else {
            format!("{label}  ({count})")
        };
        if ui.selectable_label(active, RichText::new(text).color(Color32::from_rgb(241, 245, 249))).clicked() {
            on_click(self);
        }
    }

    fn render_documents_and_templates(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) -> HomeAction {
        let mut action = HomeAction::None;

        // Top Bar
        ui.horizontal_wrapped(|h| {
            let title = match self.section {
                HomeSection::Recent => "Recent documents",
                HomeSection::Favorites => "Favorites (Pinned)",
                _ => self.module_filter.map(|m| m.label()).unwrap_or("My documents"),
            };
            h.label(RichText::new(title).size(22.0).strong().color(text_main));
            h.add_space(16.0);
            h.add(egui::TextEdit::singleline(&mut self.search_query).hint_text("Search templates or files...").desired_width(220.0));
            if h.button(RichText::new("Import File...").color(text_main)).clicked() {
                action = HomeAction::ImportFromSaf;
            }
            if h.button(RichText::new("Save Active to Library").color(text_main)).clicked() {
                action = HomeAction::SaveActiveToLibrary {
                    kind: self.active_export_kind,
                    name: self.active_doc_name.clone(),
                    tag: self.tag_filter.clone().unwrap_or_else(|| "General".into()),
                };
            }
            let sort_lbl = match self.sort_order {
                SortOrder::NewestFirst => "Sort: Newest",
                SortOrder::NameAsc => "Sort: Name",
            };
            if h.button(RichText::new(sort_lbl).color(text_main)).clicked() {
                self.sort_order = match self.sort_order {
                    SortOrder::NewestFirst => SortOrder::NameAsc,
                    SortOrder::NameAsc => SortOrder::NewestFirst,
                };
            }
        });

        ui.add_space(14.0);

        // Template Gallery Header + Filter Pills
        ui.horizontal_wrapped(|h| {
            h.label(RichText::new("Start a New Document / Templates").strong().size(15.0).color(text_main));
            h.add_space(12.0);
            for (flt, lbl) in [
                (TemplateFilter::All, "All (18)"),
                (TemplateFilter::DocBreak, "Doc Break (5)"),
                (TemplateFilter::EclipseBreak, "Eclipse Break (4)"),
                (TemplateFilter::SlideBreak, "Slide Break (9)"),
            ] {
                if h.selectable_label(self.template_filter == flt, RichText::new(lbl).color(text_main)).clicked() {
                    self.template_filter = flt;
                }
            }
        });

        ui.add_space(8.0);
        let q = self.search_query.trim().to_lowercase();
        ScrollArea::horizontal().id_salt("templates_strip").show(ui, |strip| {
            strip.horizontal(|h| {
                for tpl in ALL_TEMPLATES {
                    let kind_ok = match self.template_filter {
                        TemplateFilter::All => true,
                        TemplateFilter::DocBreak => tpl.kind == SuiteKind::DocBreak,
                        TemplateFilter::EclipseBreak => tpl.kind == SuiteKind::EclipseBreak,
                        TemplateFilter::SlideBreak => tpl.kind == SuiteKind::SlideBreak,
                    };
                    if !kind_ok {
                        continue;
                    }
                    if !q.is_empty() && !tpl.title.to_lowercase().contains(&q) && !tpl.subtitle.to_lowercase().contains(&q) {
                        continue;
                    }
                    let (badge, badge_col) = tpl.kind.badge();
                    let resp = egui::Frame::new()
                        .fill(bg_card)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(h, |card| {
                            card.set_width(172.0);
                            card.set_height(78.0);
                            card.horizontal(|top| {
                                top.label(RichText::new(badge).strong().color(badge_col));
                                top.label(RichText::new(if tpl.param == "blank" || tpl.param.is_empty() { "BLANK" } else { "TEMPLATE" }).size(10.5).color(text_dim));
                            });
                            card.add_space(4.0);
                            card.label(RichText::new(tpl.title).strong().color(text_main));
                            card.label(RichText::new(tpl.subtitle).size(11.5).color(text_dim));
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        action = HomeAction::LaunchTemplate {
                            kind: tpl.kind,
                            param: tpl.param,
                            is_theme: tpl.is_theme,
                            title: tpl.default_name.to_string(),
                        };
                    }
                }
            });
        });

        ui.add_space(18.0);
        ui.label(RichText::new("Saved Documents").strong().size(15.0).color(text_main));
        ui.add_space(8.0);

        let mut list: Vec<LibraryDoc> = self
            .docs
            .iter()
            .filter(|d| {
                if self.section == HomeSection::Favorites && !d.pinned {
                    return false;
                }
                if let Some(m) = self.module_filter {
                    if d.kind != m {
                        return false;
                    }
                }
                if let Some(t) = &self.tag_filter {
                    if &d.tag != t {
                        return false;
                    }
                }
                if !q.is_empty() && !d.name.to_lowercase().contains(&q) && !d.tag.to_lowercase().contains(&q) {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        match self.sort_order {
            SortOrder::NewestFirst => list.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch)),
            SortOrder::NameAsc => list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }

        if list.is_empty() {
            egui::Frame::new()
                .fill(bg_card)
                .stroke(Stroke::new(1.0, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |empty| {
                    empty.label(RichText::new("No documents in your local library yet. Tap any template above, Import a file, or tap \"Save Active to Library\".").color(text_dim));
                });
        } else {
            for doc in list {
                let (badge, badge_col) = doc.kind.badge();
                egui::Frame::new()
                    .fill(bg_card)
                    .stroke(Stroke::new(1.0, border_col))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |row| {
                        row.horizontal_wrapped(|h| {
                            h.label(RichText::new(badge).strong().size(16.0).color(badge_col));
                            h.add_space(6.0);
                            if h.button(RichText::new(&doc.name).strong().color(text_main)).clicked() {
                                if let Ok(bytes) = fs::read(self.data_dir.join(&doc.file_rel)) {
                                    action = HomeAction::OpenLibraryDoc { doc: doc.clone(), bytes };
                                }
                            }
                            h.label(RichText::new(format!("[{}]", doc.tag)).size(12.0).color(accent_blue));
                            h.label(RichText::new(format!("{:.1} KB", doc.size_bytes as f64 / 1024.0)).size(12.0).color(text_dim));

                            let star_txt = if doc.pinned { "★ Pinned" } else { "☆ Pin" };
                            if h.small_button(star_txt).clicked() {
                                if let Some(target) = self.docs.iter_mut().find(|d| d.id == doc.id) {
                                    target.pinned = !target.pinned;
                                    self.save_index();
                                }
                            }
                            if h.small_button("Export PDF").clicked() {
                                if let Ok(bytes) = fs::read(self.data_dir.join(&doc.file_rel)) {
                                    action = HomeAction::OpenLibraryDoc { doc: doc.clone(), bytes };
                                    self.section = HomeSection::ExportPrint;
                                }
                            }
                            if h.small_button("Rename").clicked() {
                                self.rename_target = Some((doc.id.clone(), doc.name.clone()));
                            }
                            if h.small_button("Delete").clicked() {
                                self.delete_target = Some(doc.clone());
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        }

        action
    }

    fn render_export_print(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) -> HomeAction {
        let mut action = HomeAction::None;
        ui.label(RichText::new("Export & Print").size(22.0).strong().color(text_main));
        ui.label(RichText::new("Exports directly to Android Storage (Downloads / Drive) via SAF, or prints natively via Android PrintManager.").color(text_dim));
        ui.add_space(12.0);

        ui.horizontal(|h| {
            h.label(RichText::new("Active Engine:").color(text_main));
            for kind in [SuiteKind::DocBreak, SuiteKind::EclipseBreak, SuiteKind::SlideBreak] {
                if h.selectable_label(self.active_export_kind == kind, RichText::new(kind.label()).color(text_main)).clicked() {
                    self.active_export_kind = kind;
                }
            }
        });
        ui.add_space(12.0);

        egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |box_ui| {
                box_ui.horizontal_wrapped(|h| {
                    if h.add(egui::Button::new(RichText::new("Export PDF (*.pdf)").strong().color(Color32::WHITE)).fill(accent_blue)).clicked() {
                        action = HomeAction::ExportFormat {
                            kind: self.active_export_kind,
                            ext: "pdf".into(),
                            title: self.active_doc_name.clone(),
                        };
                    }
                    if h.button(RichText::new("Save As to Android Storage...").color(text_main)).clicked() {
                        action = HomeAction::SaveActiveToDevice(self.active_export_kind);
                    }
                    if self.active_export_kind == SuiteKind::DocBreak || self.active_export_kind == SuiteKind::EclipseBreak {
                        if h.button(RichText::new("Print via Android PrintManager").color(text_main)).clicked() {
                            action = HomeAction::PrintActiveDoc(self.active_export_kind);
                        }
                    }
                });
                box_ui.add_space(12.0);
                box_ui.label(RichText::new("All Supported Export Formats:").strong().color(text_main));
                box_ui.add_space(6.0);

                let formats: &[(&str, &str)] = match self.active_export_kind {
                    SuiteKind::DocBreak => &[
                        ("Word Document (*.docx)", "docx"),
                        ("Word XML Document (*.xml)", "xml"),
                        ("OpenDocument Text (*.odt)", "odt"),
                        ("OpenDocument Template (*.ott)", "ott"),
                        ("Flat OpenDocument (*.fodt)", "fodt"),
                        ("Rich Text Format (*.rtf)", "rtf"),
                        ("Web Page (*.html)", "html"),
                        ("Markdown (*.md)", "md"),
                        ("LaTeX (*.tex)", "tex"),
                        ("Plain Text (*.txt)", "txt"),
                        ("Page Image (*.png)", "png"),
                    ],
                    SuiteKind::EclipseBreak => &[
                        ("Excel Workbook (*.xlsx)", "xlsx"),
                        ("PDF Document (*.pdf)", "pdf"),
                        ("CSV (Comma delimited) (*.csv)", "csv"),
                        ("Web Page (*.html)", "html"),
                    ],
                    SuiteKind::SlideBreak => &[
                        ("PowerPoint Presentation (*.pptx)", "pptx"),
                        ("PDF Document (*.pdf)", "pdf"),
                        ("Slide Image (*.png)", "png"),
                    ],
                };
                box_ui.horizontal_wrapped(|h| {
                    for (label, ext) in formats {
                        if h.button(RichText::new(*label).color(text_main)).clicked() {
                            action = HomeAction::ExportFormat {
                                kind: self.active_export_kind,
                                ext: (*ext).to_string(),
                                title: self.active_doc_name.clone(),
                            };
                        }
                    }
                });
            });

        action
    }

    fn render_info_protect(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) -> HomeAction {
        let mut action = HomeAction::None;
        ui.label(RichText::new("Document Info & Protect").size(22.0).strong().color(text_main));
        ui.add_space(12.0);

        egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |f| {
                f.label(RichText::new("Properties (Doc Break)").strong().color(text_main));
                f.add_space(6.0);
                egui::Grid::new("doc_props_grid").num_columns(2).spacing(vec2(12.0, 8.0)).show(f, |g| {
                    g.label(RichText::new("Title").color(text_dim));
                    g.text_edit_singleline(&mut self.prop_title);
                    g.end_row();
                    g.label(RichText::new("Subject").color(text_dim));
                    g.text_edit_singleline(&mut self.prop_subject);
                    g.end_row();
                    g.label(RichText::new("Author").color(text_dim));
                    g.text_edit_singleline(&mut self.prop_author);
                    g.end_row();
                    g.label(RichText::new("Keywords").color(text_dim));
                    g.text_edit_singleline(&mut self.prop_keywords);
                    g.end_row();
                    g.label(RichText::new("Category").color(text_dim));
                    g.text_edit_singleline(&mut self.prop_category);
                    g.end_row();
                });
                f.add_space(8.0);
                if f.button(RichText::new("Apply Properties").color(text_main)).clicked() {
                    action = HomeAction::UpdateDocProperties {
                        title: self.prop_title.clone(),
                        subject: self.prop_subject.clone(),
                        author: self.prop_author.clone(),
                        keywords: self.prop_keywords.clone(),
                        category: self.prop_category.clone(),
                    };
                }

                f.add_space(16.0);
                f.separator();
                f.add_space(10.0);
                f.label(RichText::new("Protect Document (Encrypt with Password)").strong().color(text_main));
                f.label(RichText::new("Encrypts future .docx / .odt saves with your password.").size(12.5).color(text_dim));
                f.add_space(6.0);
                f.horizontal(|h| {
                    h.add(egui::TextEdit::singleline(&mut self.encrypt_password).password(true).hint_text("Enter password..."));
                    if h.add(egui::Button::new(RichText::new("Encrypt").color(Color32::WHITE)).fill(accent_blue)).clicked() && !self.encrypt_password.is_empty() {
                        action = HomeAction::EncryptDoc(self.encrypt_password.clone());
                        self.encrypt_password.clear();
                    }
                });
            });

        action
    }

    fn render_recover(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
    ) -> HomeAction {
        let mut action = HomeAction::None;
        ui.label(RichText::new("Recover Unsaved Documents").size(22.0).strong().color(text_main));
        ui.label(RichText::new("Automatic local recovery snapshots stored offline on your device.").color(text_dim));
        ui.add_space(12.0);

        for (kind, fname, label) in [
            (SuiteKind::DocBreak, "autosave_doc.docx", "Doc Break Auto-Recovery"),
            (SuiteKind::EclipseBreak, "autosave_sheet.xlsx", "Eclipse Break Auto-Recovery"),
            (SuiteKind::SlideBreak, "autosave_slide.pptx", "Slide Break Auto-Recovery"),
        ] {
            let path = self.data_dir.join("recovery").join(fname);
            let meta_path = self.data_dir.join("recovery").join(format!("{fname}.meta"));
            egui::Frame::new()
                .fill(bg_card)
                .stroke(Stroke::new(1.0, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |f| {
                    f.horizontal(|h| {
                        h.label(RichText::new(label).strong().color(text_main));
                        if let Ok(meta) = fs::metadata(&path) {
                            let doc_name = fs::read_to_string(&meta_path).unwrap_or_else(|_| fname.to_string());
                            h.label(RichText::new(format!("({doc_name} · {:.1} KB)", meta.len() as f64 / 1024.0)).color(text_dim));
                            if h.button("Restore").clicked() {
                                if let Ok(bytes) = fs::read(&path) {
                                    action = HomeAction::RestoreRecovery { kind, name: doc_name, bytes };
                                }
                            }
                            if h.button("Discard").clicked() {
                                let _ = fs::remove_file(&path);
                                let _ = fs::remove_file(&meta_path);
                            }
                        } else {
                            h.label(RichText::new("No recovery snapshot saved yet.").color(text_dim));
                        }
                    });
                });
            ui.add_space(8.0);
        }
        action
    }

    fn render_options(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) -> HomeAction {
        let mut action = HomeAction::None;
        ui.label(RichText::new("Options & Preferences").size(22.0).strong().color(text_main));
        ui.add_space(12.0);

        egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |f| {
                f.horizontal(|h| {
                    h.label(RichText::new("User Name:").color(text_dim));
                    h.text_edit_singleline(&mut self.options.user_name);
                });
                f.add_space(8.0);
                f.horizontal(|h| {
                    h.label(RichText::new("Initials:").color(text_dim));
                    h.text_edit_singleline(&mut self.options.initials);
                });
                f.add_space(8.0);
                f.checkbox(&mut self.options.start_on_home, RichText::new("Start on Unified Home screen").color(text_main));
                f.add_space(8.0);
                f.horizontal(|h| {
                    h.label(RichText::new(format!("Interface Scale: {:.0}%", self.options.ui_zoom * 100.0)).color(text_dim));
                    if h.button("-").clicked() {
                        self.options.ui_zoom = (self.options.ui_zoom - 0.1).clamp(0.65, 1.6);
                    }
                    if h.button("+").clicked() {
                        self.options.ui_zoom = (self.options.ui_zoom + 0.1).clamp(0.65, 1.6);
                    }
                });
                f.add_space(12.0);
                if f.add(egui::Button::new(RichText::new("Save Options").color(Color32::WHITE)).fill(accent_blue)).clicked() {
                    self.save_options();
                    action = HomeAction::ApplyUserOptions(self.options.clone());
                    self.status_banner = Some("Options saved.".into());
                }
            });

        action
    }

    fn render_about(
        &self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) {
        ui.label(RichText::new("About & Licenses").size(22.0).strong().color(text_main));
        ui.add_space(12.0);
        egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(14))
            .show(ui, |f| {
                f.label(RichText::new("Office Break v3.1.0 — 100% Native Rust 3-in-1 Office Suite").strong().color(text_main));
                f.label(RichText::new("Powered by WordCraft (v0.18.1), GridCraft (v0.19.1), and DeckCraft (v0.18.1) rendered natively via wgpu + egui 0.37.").color(text_dim));
                f.add_space(10.0);
                f.label(RichText::new("Shared Open-Source Font Library: Inter (OFL-1.1), Carlito (OFL-1.1), Caladea (Apache-2.0), Liberation Sans/Serif/Mono (OFL-1.1), Roboto (Apache-2.0), URW Base 35 (AGPL-3.0 + Font Exception). No Microsoft fonts or renamed internals are bundled.").color(text_dim));
                f.add_space(12.0);
                if f.add(egui::Button::new(RichText::new("Join ArtCraft Community on Discord").color(Color32::WHITE)).fill(accent_blue)).clicked() {
                    android_saf_bridge::open_external_url("https://discord.gg/storytold");
                }
            });
    }
}
