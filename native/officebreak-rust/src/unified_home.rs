#![cfg(target_os = "android")]

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui::{
    Align, Color32, CornerRadius, Layout, Margin, RichText, ScrollArea, Stroke, Ui, Visuals, vec2,
};
use serde::{Deserialize, Serialize};

use crate::android_saf_bridge;
use crate::molten_silica::{self, Glass, GlassMotion, SilicaPalette, SilicaTier};
use crate::storage;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const MIN_PASSWORD_CHARS: usize = 4;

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

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum AppThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum PhoneScalePreset {
    #[default]
    Auto,
    Compact,
    Larger,
    Largest,
}

impl PhoneScalePreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Compact => "Compact",
            Self::Larger => "Larger",
            Self::Largest => "Largest",
        }
    }

    pub fn target_dims(self) -> (f32, f32) {
        match self {
            Self::Auto => (780.0, 620.0),
            Self::Compact => (880.0, 700.0),
            Self::Larger => (680.0, 540.0),
            Self::Largest => (560.0, 500.0),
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
    #[serde(default = "default_tag")]
    pub tag: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub modified_epoch: u64,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub file_rel: String,
    /// Name of this document's latest copy in the user's save folder.
    #[serde(default)]
    pub folder_name: String,
}

fn default_tag() -> String {
    "General".into()
}

fn parse_index(text: &str) -> Option<Vec<LibraryDoc>> {
    serde_json::from_str(text).ok()
}

/// Keeps every readable entry of an index in which some entries are invalid.
fn salvage_index(text: &str) -> Vec<LibraryDoc> {
    serde_json::from_str::<Vec<serde_json::Value>>(text)
        .map(|items| {
            items
                .into_iter()
                .filter_map(|item| serde_json::from_value(item).ok())
                .collect()
        })
        .unwrap_or_default()
}

pub fn kind_for_extension(ext: &str) -> Option<SuiteKind> {
    match ext.to_ascii_lowercase().as_str() {
        "docx" | "doc" | "xml" | "odt" | "ott" | "fodt" | "rtf" | "html" | "htm" | "md" | "tex" | "txt" => {
            Some(SuiteKind::DocBreak)
        }
        "xlsx" | "xlsm" | "xls" | "ods" | "csv" | "tsv" => Some(SuiteKind::EclipseBreak),
        "pptx" | "potx" | "ppt" | "odp" => Some(SuiteKind::SlideBreak),
        _ => None,
    }
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct RecoveryEntry {
    pub path: PathBuf,
    pub kind: SuiteKind,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SuiteOptions {
    pub user_name: String,
    pub initials: String,
    pub start_on_home: bool,
    pub autosave_projects: bool,
    pub reduce_glass: bool,
    pub doc_theme: AppThemeChoice,
    pub slide_theme: AppThemeChoice,
    pub sheet_theme: AppThemeChoice,
    #[serde(default)]
    pub accepted_terms_v1: bool,
    #[serde(default)]
    pub modal_dim_backdrop: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub silica_tier: SilicaTier,
    #[serde(default)]
    pub phone_scale: PhoneScalePreset,
    /// The user has answered the offer to choose a save folder.
    #[serde(default)]
    pub save_folder_prompted: bool,
}

impl Default for SuiteOptions {
    fn default() -> Self {
        Self {
            user_name: "Office Break User".into(),
            initials: "OB".into(),
            start_on_home: true,
            autosave_projects: true,
            reduce_glass: false,
            doc_theme: AppThemeChoice::System,
            slide_theme: AppThemeChoice::System,
            sheet_theme: AppThemeChoice::System,
            accepted_terms_v1: false,
            modal_dim_backdrop: false,
            reduce_motion: false,
            silica_tier: SilicaTier::Frost,
            phone_scale: PhoneScalePreset::Auto,
            save_folder_prompted: false,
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
    pub accent: Color32,
}

pub const ALL_TEMPLATES: &[TemplateDef] = &[
    TemplateDef { id: "doc_blank", kind: SuiteKind::DocBreak, title: "Blank Document", subtitle: "Clean empty Word document", default_name: "Document.docx", param: "blank", is_theme: false, accent: Color32::from_rgb(59, 130, 246) },
    TemplateDef { id: "doc_sample", kind: SuiteKind::DocBreak, title: "Studio Handbook", subtitle: "Team operating guide & checklist", default_name: "Studio Handbook.docx", param: "sample", is_theme: false, accent: Color32::from_rgb(96, 165, 250) },
    TemplateDef { id: "doc_letter", kind: SuiteKind::DocBreak, title: "Business Letter", subtitle: "Formal business correspondence", default_name: "Business Letter.docx", param: "letter", is_theme: false, accent: Color32::from_rgb(56, 189, 248) },
    TemplateDef { id: "doc_resume", kind: SuiteKind::DocBreak, title: "Modern Résumé", subtitle: "Modern curriculum vitae layout", default_name: "Modern Resume.docx", param: "resume", is_theme: false, accent: Color32::from_rgb(129, 140, 248) },
    TemplateDef { id: "doc_report", kind: SuiteKind::DocBreak, title: "Executive Report", subtitle: "Executive spec & analysis report", default_name: "Executive Report.docx", param: "report", is_theme: false, accent: Color32::from_rgb(37, 99, 235) },
    TemplateDef { id: "sheet_blank", kind: SuiteKind::EclipseBreak, title: "Blank Workbook", subtitle: "Empty calculation grid", default_name: "Workbook.xlsx", param: "blank", is_theme: false, accent: Color32::from_rgb(16, 185, 129) },
    TemplateDef { id: "sheet_budget", kind: SuiteKind::EclipseBreak, title: "Household Budget", subtitle: "Monthly expenses & formulas", default_name: "Household Budget.xlsx", param: "budget", is_theme: false, accent: Color32::from_rgb(52, 211, 153) },
    TemplateDef { id: "sheet_sales", kind: SuiteKind::EclipseBreak, title: "Quarterly Sales", subtitle: "Regional Q1–Q4 revenue tracker", default_name: "Quarterly Sales.xlsx", param: "sales", is_theme: false, accent: Color32::from_rgb(5, 150, 105) },
    TemplateDef { id: "sheet_grades", kind: SuiteKind::EclipseBreak, title: "Gradebook", subtitle: "Student scores & averages", default_name: "Gradebook.xlsx", param: "grades", is_theme: false, accent: Color32::from_rgb(20, 184, 166) },
    TemplateDef { id: "slide_blank", kind: SuiteKind::SlideBreak, title: "Blank Presentation", subtitle: "Clean 16:9 widescreen slide", default_name: "Presentation.pptx", param: "", is_theme: false, accent: Color32::from_rgb(249, 115, 22) },
    TemplateDef { id: "slide_deckcraft", kind: SuiteKind::SlideBreak, title: "DeckCraft", subtitle: "Classic crisp presentation theme", default_name: "DeckCraft.pptx", param: "DeckCraft", is_theme: true, accent: Color32::from_rgb(251, 146, 60) },
    TemplateDef { id: "slide_harbor", kind: SuiteKind::SlideBreak, title: "Harbor", subtitle: "Cool slate & teal palette", default_name: "Harbor.pptx", param: "Harbor", is_theme: true, accent: Color32::from_rgb(45, 212, 191) },
    TemplateDef { id: "slide_ember", kind: SuiteKind::SlideBreak, title: "Ember", subtitle: "Warm terracotta & amber theme", default_name: "Ember.pptx", param: "Ember", is_theme: true, accent: Color32::from_rgb(245, 158, 11) },
    TemplateDef { id: "slide_meadow", kind: SuiteKind::SlideBreak, title: "Meadow", subtitle: "Fresh botanical green theme", default_name: "Meadow.pptx", param: "Meadow", is_theme: true, accent: Color32::from_rgb(34, 197, 94) },
    TemplateDef { id: "slide_nocturne", kind: SuiteKind::SlideBreak, title: "Nocturne", subtitle: "High-contrast dark keynote theme", default_name: "Nocturne.pptx", param: "Nocturne", is_theme: true, accent: Color32::from_rgb(168, 85, 247) },
    TemplateDef { id: "slide_briefing", kind: SuiteKind::SlideBreak, title: "Briefing", subtitle: "Executive status deck", default_name: "Briefing.pptx", param: "Briefing", is_theme: false, accent: Color32::from_rgb(56, 189, 248) },
    TemplateDef { id: "slide_lesson", kind: SuiteKind::SlideBreak, title: "Lesson", subtitle: "Structured lecture deck", default_name: "Lesson.pptx", param: "Lesson", is_theme: false, accent: Color32::from_rgb(234, 179, 8) },
    TemplateDef { id: "slide_pitch", kind: SuiteKind::SlideBreak, title: "Pitch", subtitle: "Startup & product pitch deck", default_name: "Pitch.pptx", param: "Pitch", is_theme: false, accent: Color32::from_rgb(244, 63, 94) },
];

pub const ALL_TAGS: &[(&str, Color32)] = &[
    ("General", Color32::from_rgb(148, 163, 184)),
    ("Personal", Color32::from_rgb(239, 68, 68)),
    ("Work", Color32::from_rgb(249, 115, 22)),
    ("Life", Color32::from_rgb(234, 179, 8)),
    ("Study", Color32::from_rgb(34, 197, 94)),
    ("Projects", Color32::from_rgb(56, 189, 248)),
    ("Urgent", Color32::from_rgb(168, 85, 247)),
];

fn tag_color(tag: &str) -> Color32 {
    ALL_TAGS
        .iter()
        .find(|(name, _)| *name == tag)
        .map(|(_, col)| *col)
        .unwrap_or(Color32::from_rgb(148, 163, 184))
}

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
    },
    SendToApp {
        doc: LibraryDoc,
        bytes: Vec<u8>,
    },
    PrintActiveDoc(SuiteKind),
    ShareNativeDoc {
        doc: LibraryDoc,
        bytes: Vec<u8>,
    },
    ShareLibraryDocAsPdf {
        doc: LibraryDoc,
        bytes: Vec<u8>,
    },
    PrintLibraryDoc {
        doc: LibraryDoc,
        bytes: Vec<u8>,
    },
    SaveActiveToLibrary {
        kind: SuiteKind,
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
    RestoreRecovery {
        kind: SuiteKind,
        name: String,
        path: PathBuf,
    },
    ThemesChanged,
    DocDeleted {
        id: String,
    },
    DocRenamed {
        id: String,
        name: String,
    },
    ReloadUserFonts,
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
    pub show_create_modal: bool,
    pub show_settings_modal: bool,
    pub show_terms_review: bool,
    pub active_export_kind: SuiteKind,
    pub active_doc_name: String,
    pub prop_title: String,
    pub prop_subject: String,
    pub prop_author: String,
    pub prop_keywords: String,
    pub prop_category: String,
    pub encrypt_password: String,
    pub encrypt_confirm: String,
    /// Name of the open document each module's actions apply to, set by the suite.
    pub export_targets: [Option<String>; 3],
    license_view: Option<(String, String)>,
    index_write_failed: Cell<bool>,
    pub rename_target: Option<(String, String)>,
    pub delete_target: Option<LibraryDoc>,
    pub menu_target_id: Option<String>,
    pub share_target: Option<LibraryDoc>,
    pub status_banner: Option<String>,
    last_status_banner: Option<String>,
    status_banner_shown_at: Option<Instant>,
    pub sidebar_open_compact: bool,
    /// A save folder panel is open, set by the suite.
    pub folder_panel_open: bool,
    pub data_dir: PathBuf,
}

impl UnifiedHomeState {
    pub fn load(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(data_dir.join("library"));
        let _ = fs::create_dir_all(data_dir.join("recovery"));
        let _ = fs::create_dir_all(data_dir.join("exports"));

        let loaded = storage::load_with_backup(&data_dir.join("library.json"), parse_index);
        let mut docs = loaded.value.unwrap_or_default();
        let mut startup_notice = None;
        if loaded.damaged {
            if !loaded.used_backup {
                if let Ok(text) = fs::read_to_string(data_dir.join("library.json")) {
                    docs = salvage_index(&text);
                }
            }
            Self::adopt_unlisted_files(&data_dir, &mut docs);
            startup_notice = Some(format!(
                "The document list was damaged and has been rebuilt ({} documents). Check My documents.",
                docs.len()
            ));
        }

        let options: SuiteOptions = fs::read_to_string(data_dir.join("options.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let damaged = loaded.damaged;
        let state = Self {
            section: HomeSection::MyDocuments,
            template_filter: TemplateFilter::All,
            module_filter: None,
            tag_filter: None,
            search_query: String::new(),
            sort_order: SortOrder::NewestFirst,
            docs,
            prop_author: options.user_name.clone(),
            options,
            show_create_modal: false,
            show_settings_modal: false,
            show_terms_review: false,
            active_export_kind: SuiteKind::DocBreak,
            active_doc_name: "Document.docx".into(),
            prop_title: String::new(),
            prop_subject: String::new(),
            prop_keywords: String::new(),
            prop_category: String::new(),
            encrypt_password: String::new(),
            encrypt_confirm: String::new(),
            export_targets: [None, None, None],
            license_view: None,
            index_write_failed: Cell::new(false),
            rename_target: None,
            delete_target: None,
            menu_target_id: None,
            share_target: None,
            status_banner: startup_notice,
            last_status_banner: None,
            status_banner_shown_at: None,
            sidebar_open_compact: false,
            folder_panel_open: false,
            data_dir,
        };
        if damaged {
            state.save_index();
        }
        state
    }

    /// Lists saved files that a damaged index no longer mentions.
    fn adopt_unlisted_files(data_dir: &std::path::Path, docs: &mut Vec<LibraryDoc>) {
        let Ok(entries) = fs::read_dir(data_dir.join("library")) else { return };
        for entry in entries.flatten() {
            let Ok(file_name) = entry.file_name().into_string() else { continue };
            let rel = format!("library/{file_name}");
            let Some((id, name)) = storage::parse_library_file_name(&file_name) else { continue };
            if docs.iter().any(|d| d.file_rel == rel || d.id == id) {
                continue;
            }
            let Some(kind) = storage::split_name(&name).1.and_then(kind_for_extension) else { continue };
            let Ok(meta) = entry.metadata() else { continue };
            let modified_epoch = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let name = storage::unique_name(&name, |n| docs.iter().any(|d| d.name.eq_ignore_ascii_case(n)));
            docs.push(LibraryDoc {
                id,
                name,
                kind,
                tag: default_tag(),
                pinned: false,
                modified_epoch,
                size_bytes: meta.len(),
                file_rel: rel,
                folder_name: String::new(),
            });
        }
    }

    pub fn has_open_modal(&self) -> bool {
        self.show_terms_review || self.share_target.is_some() || self.menu_target_id.is_some() || self.delete_target.is_some()
            || self.rename_target.is_some()
            || self.show_create_modal
            || self.show_settings_modal
    }

    pub fn close_top_modal(&mut self) -> bool {
        if self.show_terms_review {
            self.show_terms_review = false;
            return true;
        }
        if self.share_target.is_some() {
            self.share_target = None;
            return true;
        }
        if self.menu_target_id.is_some() {
            self.menu_target_id = None;
            return true;
        }
        if self.delete_target.is_some() {
            self.delete_target = None;
            return true;
        }
        if self.rename_target.is_some() {
            self.rename_target = None;
            return true;
        }
        if self.show_create_modal {
            self.show_create_modal = false;
            return true;
        }
        if self.show_settings_modal {
            self.show_settings_modal = false;
            return true;
        }
        false
    }

    pub fn save_index(&self) -> bool {
        let saved = serde_json::to_string_pretty(&self.docs)
            .ok()
            .map(|json| {
                storage::save_with_backup(&self.data_dir.join("library.json"), json.as_bytes(), |s| {
                    parse_index(s).is_some()
                })
                .is_ok()
            })
            .unwrap_or(false);
        if !saved {
            log::error!("could not save the document list");
            self.index_write_failed.set(true);
        }
        saved
    }

    pub fn save_options(&self) -> bool {
        let saved = serde_json::to_string_pretty(&self.options)
            .ok()
            .map(|json| storage::write_atomic(&self.data_dir.join("options.json"), json.as_bytes()).is_ok())
            .unwrap_or(false);
        if !saved {
            log::error!("could not save the settings");
        }
        saved
    }

    /// A document name not used by the library or by any of `open_names`.
    pub fn unique_doc_name(&self, desired: &str, open_names: &[String]) -> String {
        storage::unique_name(desired, |candidate| {
            self.docs.iter().any(|d| d.name.eq_ignore_ascii_case(candidate))
                || open_names.iter().any(|n| n.eq_ignore_ascii_case(candidate))
        })
    }

    /// Writes the content of one document, identified by ID, and records it in
    /// the library. The previous copy is removed only after the new file and the
    /// list are safely on disk. Returns the name the document is stored under.
    pub fn save_library_doc(
        &mut self,
        doc_id: &str,
        name: &str,
        kind: SuiteKind,
        tag: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        if bytes.is_empty() {
            return Err("there was no content to save".into());
        }
        let now = now_epoch();
        let rel = format!("library/{}_{}", storage::unique_doc_id(), storage::safe_file_name(name));
        storage::write_atomic(&self.data_dir.join(&rel), bytes).map_err(|e| e.to_string())?;

        let before = self.docs.clone();
        let mut old_rel = String::new();
        let stored_name;
        if let Some(index) = self.docs.iter().position(|d| d.id == doc_id) {
            let doc = &mut self.docs[index];
            old_rel = std::mem::replace(&mut doc.file_rel, rel.clone());
            doc.modified_epoch = now;
            doc.size_bytes = bytes.len() as u64;
            if !tag.is_empty() {
                doc.tag = tag.to_string();
            }
            stored_name = doc.name.clone();
        } else {
            stored_name = self.unique_doc_name(name, &[]);
            self.docs.push(LibraryDoc {
                id: doc_id.to_string(),
                name: stored_name.clone(),
                kind,
                tag: if tag.is_empty() { default_tag() } else { tag.to_string() },
                pinned: false,
                modified_epoch: now,
                size_bytes: bytes.len() as u64,
                file_rel: rel.clone(),
                folder_name: String::new(),
            });
        }
        if !self.save_index() {
            self.docs = before;
            let _ = fs::remove_file(self.data_dir.join(&rel));
            return Err("the document list could not be written (is storage full?)".into());
        }
        if !old_rel.is_empty() && old_rel != rel {
            let _ = fs::remove_file(self.data_dir.join(&old_rel));
        }
        Ok(stored_name)
    }

    pub fn folder_file_name(&self, doc_id: &str) -> Option<String> {
        self.docs
            .iter()
            .find(|d| d.id == doc_id && !d.folder_name.is_empty())
            .map(|d| d.folder_name.clone())
    }

    pub fn set_folder_file_name(&mut self, doc_id: &str, name: &str) {
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == doc_id) {
            doc.folder_name = name.to_string();
            self.save_index();
        }
    }

    /// Adds an imported file without ever replacing a different document.
    /// Returns the ID and name of the library entry holding exactly these bytes.
    pub fn import_library_doc(
        &mut self,
        name: &str,
        kind: SuiteKind,
        tag: &str,
        bytes: &[u8],
    ) -> Result<(String, String), String> {
        let identical = self.docs.iter().find(|d| {
            d.kind == kind
                && d.name.eq_ignore_ascii_case(name)
                && d.size_bytes == bytes.len() as u64
                && !d.file_rel.is_empty()
                && fs::read(self.data_dir.join(&d.file_rel)).map(|old| old == bytes).unwrap_or(false)
        });
        if let Some(doc) = identical {
            return Ok((doc.id.clone(), doc.name.clone()));
        }
        let id = storage::unique_doc_id();
        let stored = self.save_library_doc(&id, name, kind, tag, bytes)?;
        Ok((id, stored))
    }

    /// Reads a library document. Shows a message instead of returning blank
    /// content when the stored file cannot be read.
    pub fn read_doc_bytes(&mut self, doc: &LibraryDoc) -> Option<Vec<u8>> {
        if doc.file_rel.is_empty() {
            return Some(Vec::new());
        }
        match fs::read(self.data_dir.join(&doc.file_rel)) {
            Ok(bytes) => Some(bytes),
            Err(err) => {
                self.status_banner = Some(format!("Could not read \"{}\": {err}", doc.name));
                None
            }
        }
    }

    fn recovery_dir(&self) -> PathBuf {
        self.data_dir.join("recovery")
    }

    /// Keeps one recovery copy per document, keyed by document ID.
    pub fn write_recovery_snapshot(
        &self,
        kind: SuiteKind,
        doc_id: &str,
        name: &str,
        bytes: &[u8],
    ) -> bool {
        let file = format!("{}.{}", storage::safe_file_name(doc_id), kind.ext());
        let path = self.recovery_dir().join(file);
        storage::write_atomic(&path, bytes).is_ok()
            && storage::write_atomic(&storage::with_suffix(&path, ".meta"), format!("{name}\n{doc_id}").as_bytes()).is_ok()
    }

    pub fn remove_recovery(&self, doc_id: &str) {
        for ext in ["docx", "xlsx", "pptx"] {
            let path = self.recovery_dir().join(format!("{}.{ext}", storage::safe_file_name(doc_id)));
            Self::remove_recovery_file(&path);
        }
    }

    pub fn remove_recovery_file(path: &std::path::Path) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(storage::with_suffix(path, ".meta"));
    }

    pub fn recovery_entries(&self) -> Vec<RecoveryEntry> {
        let Ok(entries) = fs::read_dir(self.recovery_dir()) else { return Vec::new() };
        let mut list: Vec<RecoveryEntry> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let kind = match path.extension().and_then(|e| e.to_str()) {
                    Some("docx") => SuiteKind::DocBreak,
                    Some("xlsx") => SuiteKind::EclipseBreak,
                    Some("pptx") => SuiteKind::SlideBreak,
                    _ => return None,
                };
                let size_bytes = entry.metadata().ok()?.len();
                let name = fs::read_to_string(storage::with_suffix(&path, ".meta"))
                    .ok()
                    .and_then(|m| m.lines().next().map(str::to_string))
                    .unwrap_or_else(|| format!("Recovered.{}", kind.ext()));
                Some(RecoveryEntry { path, kind, name, size_bytes })
            })
            .collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    /// Shows the current message and clears it after a few seconds.
    pub fn tick_banner(&mut self, ctx: &egui::Context) {
        if self.index_write_failed.replace(false) {
            self.status_banner = Some("Could not save the document list. Free some storage and try again.".into());
        }
        if self.status_banner != self.last_status_banner {
            self.last_status_banner = self.status_banner.clone();
            self.status_banner_shown_at = self.status_banner.as_ref().map(|_| Instant::now());
        }
        if let Some(shown_at) = self.status_banner_shown_at {
            if shown_at.elapsed().as_secs_f32() >= 8.0 {
                self.status_banner = None;
                self.last_status_banner = None;
                self.status_banner_shown_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
    }

    pub fn effective_silica_tier(&self) -> SilicaTier {
        if self.options.reduce_glass {
            SilicaTier::Solid
        } else {
            self.options.silica_tier
        }
    }

    fn glass(&self) -> Glass {
        Glass { tier: self.effective_silica_tier(), reduce_motion: self.options.reduce_motion }
    }

    fn dark_modal_frame_animated(&self, ctx: &egui::Context, id_salt: &str, open: bool) -> egui::Frame {
        let tier = self.effective_silica_tier();
        let motion = molten_silica::modal_motion(ctx, id_salt, open, self.options.reduce_motion);
        SilicaPalette::from_tier(tier).modal_frame(motion)
    }

    fn dark_modal_frame(&self) -> egui::Frame {
        SilicaPalette::from_tier(self.effective_silica_tier()).modal_frame(GlassMotion::default())
    }

    pub(crate) fn apply_dark_hub_visuals(ui: &mut Ui) {
        let mut vis = Visuals::dark();
        vis.panel_fill = Color32::from_rgb(10, 15, 28);
        vis.window_fill = Color32::from_rgb(17, 24, 39);
        vis.window_stroke = Stroke::new(1.0, Color32::from_rgb(45, 58, 86));
        vis.extreme_bg_color = Color32::from_rgb(15, 23, 42);
        vis.selection.bg_fill = Color32::from_rgb(30, 58, 138);
        vis.selection.stroke = Stroke::new(1.0, Color32::from_rgb(59, 130, 246));
        vis.widgets.inactive.bg_fill = Color32::from_rgb(24, 33, 56);
        vis.widgets.inactive.weak_bg_fill = Color32::from_rgb(24, 33, 56);
        vis.widgets.hovered.bg_fill = Color32::from_rgb(30, 41, 70);
        vis.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 41, 70);
        ui.style_mut().visuals = vis;
    }

    fn paint_share_icon(ui: &mut Ui, color: Color32) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 22.0), egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let c = rect.center();
            let stroke_col = if resp.hovered() { Color32::WHITE } else { color };
            let left = egui::pos2(c.x - 5.0, c.y);
            let top_r = egui::pos2(c.x + 4.5, c.y - 5.0);
            let bot_r = egui::pos2(c.x + 4.5, c.y + 5.0);
            p.line_segment([left, top_r], Stroke::new(1.5, stroke_col));
            p.line_segment([left, bot_r], Stroke::new(1.5, stroke_col));
            p.circle_filled(left, 2.2, stroke_col);
            p.circle_filled(top_r, 2.2, stroke_col);
            p.circle_filled(bot_r, 2.2, stroke_col);
        }
        resp
    }

    fn paint_dots_icon(ui: &mut Ui, color: Color32) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let c = rect.center();
            let col = if resp.hovered() { Color32::WHITE } else { color };
            p.circle_filled(egui::pos2(c.x, c.y - 5.0), 1.8, col);
            p.circle_filled(egui::pos2(c.x, c.y), 1.8, col);
            p.circle_filled(egui::pos2(c.x, c.y + 5.0), 1.8, col);
        }
        resp
    }

    fn paint_square_badge(ui: &mut Ui, bg: Color32, text: &str, font_size: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(10), bg);
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(font_size),
                Color32::WHITE,
            );
        }
    }

    fn paint_printer_badge(ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(10), Color32::from_rgb(36, 46, 68));
            p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, Color32::from_rgb(56, 70, 98)), egui::StrokeKind::Inside);
            let c = rect.center();
            let ink = Color32::from_rgb(226, 232, 240);
            // Top paper tray
            p.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y - 6.0), vec2(10.0, 5.0)),
                CornerRadius::same(1),
                Stroke::new(1.4, ink),
                egui::StrokeKind::Inside,
            );
            // Printer body
            p.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y), vec2(18.0, 9.0)),
                CornerRadius::same(2),
                Stroke::new(1.5, ink),
                egui::StrokeKind::Inside,
            );
            // Bottom paper sheet
            p.rect_filled(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y + 5.5), vec2(10.0, 6.0)),
                CornerRadius::same(1),
                Color32::from_rgb(36, 46, 68),
            );
            p.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y + 5.5), vec2(10.0, 6.0)),
                CornerRadius::same(1),
                Stroke::new(1.4, ink),
                egui::StrokeKind::Inside,
            );
        }
    }

    fn sidebar_row(
        ui: &mut Ui,
        glass: Glass,
        label: &str,
        badge_opt: Option<(&str, Color32)>,
        count_opt: Option<usize>,
        active: bool,
    ) -> bool {
        let on_glass = active && glass.tier.is_gpu();
        let fill = if active && !on_glass {
            Color32::from_rgb(23, 37, 84)
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if active && !on_glass {
            Stroke::new(1.0, Color32::from_rgb(59, 130, 246))
        } else {
            Stroke::NONE
        };
        let text_col = if active {
            Color32::WHITE
        } else {
            Color32::from_rgb(203, 213, 225)
        };
        let row = |ui: &mut Ui| egui::Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |r| {
                r.set_width(r.available_width());
                r.horizontal(|h| {
                    if let Some((b_txt, b_col)) = badge_opt {
                        h.label(RichText::new(b_txt).strong().color(b_col));
                    }
                    h.label(RichText::new(label).size(13.5).color(text_col));
                    if let Some(cnt) = count_opt {
                        h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            let num_col = if active {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(148, 163, 184)
                            };
                            rt.label(RichText::new(cnt.to_string()).size(12.5).color(num_col));
                        });
                    }
                });
            })
            .response;
        let resp = if on_glass {
            glass.behind(ui, 8, Some(Color32::from_rgb(62, 82, 122)), row)
        } else {
            row(ui)
        };
        resp.interact(egui::Sense::click()).clicked()
    }

    fn theme_selector(ui: &mut Ui, value: &mut AppThemeChoice) -> bool {
        let mut changed = false;
        ui.horizontal(|h| {
            for (choice, lbl) in [
                (AppThemeChoice::System, "System"),
                (AppThemeChoice::Light, "Light"),
                (AppThemeChoice::Dark, "Dark"),
            ] {
                let sel = *value == choice;
                let btn = egui::Button::new(
                    RichText::new(lbl).size(12.0).color(if sel { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) }),
                )
                .fill(if sel { Color32::from_rgb(59, 130, 246) } else { Color32::from_rgb(24, 33, 56) })
                .corner_radius(CornerRadius::same(6));
                if h.add(btn).clicked() {
                    *value = choice;
                    changed = true;
                }
            }
        });
        changed
    }

    fn render_sidebar_contents(
        &mut self,
        side: &mut Ui,
        is_phone: bool,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
        tier: SilicaTier,
    ) {
        let glass = self.glass();
        side.horizontal(|hdr| {
            if hdr
                .add(
                    egui::Button::new(RichText::new("⚙").size(16.0).color(text_dim))
                        .frame(false)
                        .min_size(vec2(26.0, 26.0)),
                )
                .on_hover_text("Settings")
                .clicked()
            {
                self.show_settings_modal = true;
                if is_phone {
                    self.sidebar_open_compact = false;
                }
            }
            hdr.label(RichText::new("Office Break").size(17.0).strong().color(text_main));
            egui::Frame::new()
                .fill(glass.chip_fill())
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(7, 2))
                .show(hdr, |pill| {
                    pill.label(RichText::new(concat!("v", env!("CARGO_PKG_VERSION"))).size(10.5).strong().color(Color32::from_rgb(96, 165, 250)));
                });
            if is_phone {
                hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                    if rt
                        .add(
                            egui::Button::new(RichText::new("×").size(18.0).color(text_dim))
                                .frame(false)
                                .min_size(vec2(26.0, 26.0)),
                        )
                        .clicked()
                    {
                        self.sidebar_open_compact = false;
                    }
                });
            }
        });
        side.add_space(10.0);

        ScrollArea::vertical()
            .id_salt("home_sidebar_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(side, |s| {
                let create_btn = egui::Button::new(
                    RichText::new("+  Create").size(14.0).strong().color(Color32::WHITE),
                )
                .min_size(vec2(s.available_width(), 38.0));
                let create_resp = glass.button(s, create_btn, 10, Some(accent_blue));
                if !tier.is_gpu() {
                    molten_silica::paint_specular_top_rim(s, create_resp.rect, 10.0, tier.is_solid(), self.options.reduce_motion);
                    molten_silica::paint_button_press_feedback(s, &create_resp, 10, tier, self.options.reduce_motion);
                }
                if create_resp.clicked() {
                    self.show_create_modal = true;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                s.add_space(14.0);

                if Self::sidebar_row(
                    s,
                    glass,
                    "My documents",
                    None,
                    Some(self.docs.len()),
                    self.section == HomeSection::MyDocuments && self.module_filter.is_none() && self.tag_filter.is_none(),
                ) {
                    self.section = HomeSection::MyDocuments;
                    self.module_filter = None;
                    self.tag_filter = None;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                if Self::sidebar_row(s, glass, "Recent documents", None, None, self.section == HomeSection::Recent) {
                    self.section = HomeSection::Recent;
                    self.module_filter = None;
                    self.tag_filter = None;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                let fav_count = self.docs.iter().filter(|d| d.pinned).count();
                if Self::sidebar_row(s, glass, "Favorites (Pinned)", None, Some(fav_count), self.section == HomeSection::Favorites) {
                    self.section = HomeSection::Favorites;
                    self.module_filter = None;
                    self.tag_filter = None;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                if Self::sidebar_row(s, glass, "Recover unsaved", None, None, self.section == HomeSection::Recover) {
                    self.section = HomeSection::Recover;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }

                s.add_space(16.0);
                s.label(RichText::new("SUITE MODULES").size(11.0).strong().color(text_dim));
                s.add_space(6.0);
                for (kind, sub_label) in [
                    (SuiteKind::DocBreak, "Doc Break"),
                    (SuiteKind::EclipseBreak, "Eclipse Break"),
                    (SuiteKind::SlideBreak, "Slide Break"),
                ] {
                    let cnt = self.docs.iter().filter(|d| d.kind == kind).count();
                    let active = self.section == HomeSection::MyDocuments && self.module_filter == Some(kind);
                    if Self::sidebar_row(s, glass, sub_label, Some(kind.badge()), Some(cnt), active) {
                        self.section = HomeSection::MyDocuments;
                        self.module_filter = Some(kind);
                        self.tag_filter = None;
                        if is_phone {
                            self.sidebar_open_compact = false;
                        }
                    }
                }

                s.add_space(16.0);
                s.label(RichText::new("TAGS").size(11.0).strong().color(text_dim));
                s.add_space(6.0);
                for (tag, dot_col) in ALL_TAGS {
                    let cnt = self.docs.iter().filter(|d| d.tag == *tag).count();
                    let active = self.section == HomeSection::MyDocuments && self.tag_filter.as_deref() == Some(*tag);
                    if Self::sidebar_row(s, glass, tag, Some(("•", *dot_col)), Some(cnt), active) {
                        self.section = HomeSection::MyDocuments;
                        self.tag_filter = Some((*tag).to_string());
                        self.module_filter = None;
                        if is_phone {
                            self.sidebar_open_compact = false;
                        }
                    }
                }

                s.add_space(16.0);
                s.separator();
                s.add_space(8.0);
                if Self::sidebar_row(s, glass, "Export & Print (PDF...)", None, None, self.section == HomeSection::ExportPrint) {
                    self.section = HomeSection::ExportPrint;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                if Self::sidebar_row(s, glass, "Info & Protect", None, None, self.section == HomeSection::Info) {
                    self.section = HomeSection::Info;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                if Self::sidebar_row(s, glass, "Settings", None, None, self.show_settings_modal) {
                    self.show_settings_modal = true;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
                if Self::sidebar_row(s, glass, "Licenses & Notice", None, None, self.section == HomeSection::About) {
                    self.section = HomeSection::About;
                    if is_phone {
                        self.sidebar_open_compact = false;
                    }
                }
            });
    }

    pub fn ui(&mut self, ui: &mut Ui) -> HomeAction {
        let mut action = HomeAction::None;
        let prev_visuals = ui.style().visuals.clone();
        Self::apply_dark_hub_visuals(ui);

        let screen_rect = ui.ctx().content_rect();
        let screen_w = screen_rect.width().max(300.0);
        let screen_h = screen_rect.height().max(300.0);
        // Phone detection (portrait & landscape) via true Android OS displayMetrics (sw600dp); tablets stay 100% untouched.
        let is_phone = android_saf_bridge::is_phone_device();
        let is_narrow = screen_w < 680.0;
        let max_modal_w = (screen_w - 24.0).max(260.0);
        let max_modal_h = (screen_h - 84.0).max(240.0);
        let panel_top = ui.available_rect_before_wrap().top();

        let tier = self.effective_silica_tier();
        let pal = SilicaPalette::from_tier(tier);
        let bg_main = if tier.is_solid() { pal.bg_canvas } else { Color32::TRANSPARENT };
        let bg_sidebar = pal.bg_sidebar;
        let bg_card = pal.bg_card;
        let border_col = pal.border_subtle;
        let text_main = pal.text_main;
        let text_dim = pal.text_dim;
        let accent_blue = pal.accent_blue;
        // Page cards sit on glass, so they bring no fill or border of their own.
        let (page_card, page_border) = if tier.is_gpu() {
            (Color32::TRANSPARENT, Color32::TRANSPARENT)
        } else {
            (bg_card, border_col)
        };

        // Docked Left Sidebar on Tablet ONLY (!is_phone)
        if !is_phone {
            // On the shader tiers the sidebar floats as a glass slab with a gap around it.
            let floating = tier.is_gpu();
            let frame = if floating {
                egui::Frame::NONE
                    .inner_margin(Margin::same(14))
                    .outer_margin(Margin { left: 6, right: 0, top: 6, bottom: 6 })
            } else {
                egui::Frame::NONE
                    .fill(bg_sidebar)
                    .stroke(Stroke::new(1.0, border_col))
                    .inner_margin(Margin::same(14))
            };
            egui::Panel::left("ob_home_sidebar")
                .exact_size(236.0)
                .resizable(false)
                .show_separator_line(!floating)
                .frame(frame)
                .show(ui, |side| {
                    if floating {
                        self.glass().slab(side, side.max_rect().expand(14.0), 16, None);
                    }
                    self.render_sidebar_contents(side, false, text_main, text_dim, accent_blue, tier);
                });
        }

        // Main Workspace CentralPanel
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg_main).inner_margin(Margin::same(if is_phone { 12 } else { 20 })))
            .show(ui, |main| {
                if tier.is_gpu() {
                    main.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(148, 184, 255, 26);
                }
                ScrollArea::vertical().id_salt("home_main_scroll").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(main, |ui| {
                    self.tick_banner(ui.ctx());
                    if let Some(msg) = self.status_banner.clone() {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(23, 37, 84))
                            .stroke(Stroke::new(1.0, accent_blue))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |b| {
                                b.horizontal_wrapped(|h| {
                                    h.label(RichText::new(msg).color(text_main));
                                    if h.small_button("Dismiss").clicked() {
                                        self.status_banner = None;
                                        self.last_status_banner = None;
                                        self.status_banner_shown_at = None;
                                    }
                                });
                            });
                        ui.add_space(12.0);
                    }

                    match self.section {
                        HomeSection::MyDocuments | HomeSection::Recent | HomeSection::Favorites => {
                            action = self.render_documents_and_templates(ui, is_phone, is_narrow, page_card, page_border, text_main, text_dim, accent_blue);
                        }
                        HomeSection::ExportPrint => {
                            action = self.render_export_print(ui, page_card, page_border, text_main, text_dim, accent_blue);
                        }
                        HomeSection::Info => {
                            action = self.render_info_protect(ui, page_card, page_border, text_main, text_dim, accent_blue);
                        }
                        HomeSection::Recover => {
                            action = self.render_recover(ui, page_card, page_border, text_main, text_dim);
                        }
                        HomeSection::About => {
                            self.render_about(ui, page_card, page_border, text_main, text_dim, accent_blue);
                        }
                    }
                });
            });

        // Collapsible Overlay Sidebar Drawer on Phone (both portrait & landscape)
        if is_phone && self.sidebar_open_compact {
            let drawer_w = (screen_w * 0.78).clamp(240.0, 292.0);
            let drawer_h = (screen_h - panel_top).max(200.0);

            // Tap-outside translucent scrim to close drawer
            egui::Area::new(egui::Id::unique("ob_phone_drawer_scrim"))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(0.0, panel_top))
                .show(ui.ctx(), |scrim_ui| {
                    let rect = egui::Rect::from_min_size(egui::pos2(0.0, panel_top), vec2(screen_w, drawer_h));
                    scrim_ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(128));
                    let resp = scrim_ui.allocate_rect(rect, egui::Sense::click());
                    if resp.clicked() {
                        self.sidebar_open_compact = false;
                    }
                });

            egui::Area::new(egui::Id::unique("ob_phone_sidebar_drawer"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(0.0, panel_top))
                .show(ui.ctx(), |area_ui| {
                    Self::apply_dark_hub_visuals(area_ui);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(12, 18, 34, 245))
                        .stroke(Stroke::new(1.0, border_col))
                        .inner_margin(Margin::same(14))
                        .show(area_ui, |side| {
                            side.set_min_size(vec2(drawer_w - 28.0, drawer_h - 28.0));
                            side.set_max_size(vec2(drawer_w - 28.0, drawer_h - 28.0));
                            self.render_sidebar_contents(side, true, text_main, text_dim, accent_blue, tier);
                        });
                });
        }

        let any_modal_open = !self.options.accepted_terms_v1 || self.has_open_modal() || self.folder_panel_open;
        molten_silica::render_modal_blocker(ui.ctx(), any_modal_open, self.options.modal_dim_backdrop, tier, self.options.reduce_motion);

        // First-run Terms & Conditions and Open-Source Licenses Agreement (shown once)
        if !self.options.accepted_terms_v1 || self.show_terms_review {
            let is_first_run = !self.options.accepted_terms_v1;
            let mw = 560.0_f32.min(max_modal_w);
            let mh = 500.0_f32.min(max_modal_h);
            egui::Window::new("Terms & Open-Source Licenses")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .frame(self.dark_modal_frame())
                .fixed_size(vec2(mw, mh))
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) { molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion); }
                    w.horizontal(|hdr| {
                        hdr.allocate_ui(vec2((mw - 68.0).max(160.0), 28.0), |t| {
                            t.label(
                                RichText::new("Terms & Conditions and Open-Source Licenses")
                                    .size(if is_narrow { 15.0 } else { 17.5 })
                                    .strong()
                                    .color(text_main),
                            );
                        });
                        if !is_first_run {
                            hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                    self.show_terms_review = false;
                                }
                            });
                        }
                    });
                    w.add_space(6.0);
                    w.label(
                        RichText::new("By using Office Break, you agree to these Terms & Conditions and the open-source licenses of the bundled software and fonts.")
                            .size(12.5)
                            .color(Color32::from_rgb(147, 197, 253)),
                    );
                    w.add_space(8.0);
                    w.separator();
                    w.add_space(8.0);

                    ScrollArea::vertical().id_salt("ob_terms_scroll").max_height((mh - 178.0).max(100.0)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(w, |s| {
                        let sections: &[(&str, &str)] = &[
                            (
                                "1. Acceptance of Terms",
                                "By tapping 'I Agree & Continue' or using Office Break ('the App'), you enter into a binding agreement to comply with these Terms & Conditions and all applicable third-party open-source licenses. If you do not agree, tap 'Decline & Exit' and uninstall the App.",
                            ),
                            (
                                "2. 100% Offline Local Operation & Privacy",
                                "Office Break operates strictly offline with zero internet permissions, zero telemetry, and zero cloud tracking. All documents, spreadsheets, presentations, settings, and imported fonts remain solely on your device under your exclusive control.",
                            ),
                            (
                                "3. User Responsibility & Backups",
                                "You are solely responsible for maintaining backups of your files, verifying the accuracy of exported PDF/DOCX/XLSX/PPTX files before sharing or printing, and ensuring your use of the App and any fonts or content you import complies with all applicable laws and third-party rights.",
                            ),
                            (
                                "4. Disclaimer of Warranties ('AS IS')",
                                "THE APP IS PROVIDED STRICTLY 'AS IS' AND 'AS AVAILABLE', WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, ACCURACY, DATA INTEGRITY, AND NON-INFRINGEMENT.",
                            ),
                            (
                                "5. Limitation of Liability",
                                "TO THE MAXIMUM EXTENT PERMITTED BY APPLICABLE LAW, IN NO EVENT SHALL THE DEVELOPERS, MAINTAINERS, OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING LOSS OF DATA, BUSINESS INTERRUPTION, OR LOST PROFITS) ARISING IN ANY WAY OUT OF THE USE OF OR INABILITY TO USE THE APP, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.",
                            ),
                            (
                                "6. Trademark & Non-Affiliation Notice",
                                "Office Break is an independent open-source office suite and is not affiliated with, endorsed by, or sponsored by Microsoft Corporation, Google LLC, or Apple Inc. All product names, file formats, and font names mentioned for compatibility (such as Word, Excel, PowerPoint, Aptos, Calibri, and Cambria) are trademarks of their respective owners.",
                            ),
                            (
                                "7. Open-Source Software & Font Licenses",
                                "Office Break incorporates open-source software and fonts governed by their respective licenses, including: MIT and Apache-2.0 (Office Break native wrapper, egui, wgpu), SIL Open Font License 1.1 (Inter, Carlito, Caladea, Roboto, Open Sans, Liberation Sans/Serif/Mono, Lato, Montserrat, Merriweather, Playfair Display, EB Garamond, Comic Neue, Oswald, Lora, Nunito, Caveat, Noto Sans), AGPL-3.0 with Font Exception (URW Base 35: P052, C059, URW Bookman, URW Gothic, Z003), and the upstream Craft document engines. License notices are listed under About.",
                            ),
                            (
                                "8. Severability & Entire Agreement",
                                "If any provision of these Terms is held invalid or unenforceable by a court of competent jurisdiction, the remaining provisions shall remain in full force and effect. These Terms constitute the entire agreement regarding your use of the App.",
                            ),
                        ];
                        for (heading, body) in sections {
                            s.label(RichText::new(*heading).size(13.0).strong().color(text_main));
                            s.add_space(2.0);
                            s.label(RichText::new(*body).size(12.0).color(text_dim));
                            s.add_space(10.0);
                        }
                    });

                    w.add_space(10.0);
                    w.separator();
                    w.add_space(10.0);
                    w.horizontal(|bh| {
                        if is_first_run {
                            if bh
                                .add(
                                    egui::Button::new(RichText::new("Decline & Exit").size(12.5).color(Color32::from_rgb(248, 113, 113)))
                                        .fill(Color32::from_rgb(30, 20, 30))
                                        .stroke(Stroke::new(1.0, Color32::from_rgb(127, 29, 29)))
                                        .corner_radius(CornerRadius::same(8)),
                                )
                                .clicked()
                            {
                                std::process::exit(0);
                            }
                        }
                        bh.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            let label = if is_first_run { "I Agree & Continue" } else { "Close" };
                            if rt
                                .add(
                                    egui::Button::new(RichText::new(label).size(13.0).strong().color(Color32::WHITE))
                                        .fill(accent_blue)
                                        .corner_radius(CornerRadius::same(8))
                                        .min_size(vec2(if is_narrow { 132.0 } else { 160.0 }, 34.0)),
                                )
                                .clicked()
                            {
                                if is_first_run {
                                    self.options.accepted_terms_v1 = true;
                                    self.save_options();
                                }
                                self.show_terms_review = false;
                            }
                        });
                    });
                });
        }

        // Share & Print Modal
        if let Some(share_doc) = self.share_target.clone() {
            let mut keep_open = true;
            let (badge_txt, badge_col) = share_doc.kind.badge();
            let (native_title, native_sub) = match share_doc.kind {
                SuiteKind::DocBreak => ("Doc Break Document (.docx)", "Save editable Doc Break file to storage"),
                SuiteKind::EclipseBreak => ("Eclipse Break Workbook (.xlsx)", "Save editable Eclipse Break file to storage"),
                SuiteKind::SlideBreak => ("Slide Break Presentation (.pptx)", "Save editable Slide Break file to storage"),
            };
            let mw = 420.0_f32.min(max_modal_w);
            let card_w = (mw - 34.0).max(210.0);
            let txt_w = (card_w - 86.0).max(110.0);

            egui::Window::new("Share & Print")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .frame(self.dark_modal_frame_animated(ui.ctx(), "ob_modal_share", true))
                .min_width(mw)
                .max_width(mw)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) { molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion); }
                    w.horizontal(|hdr| {
                        hdr.vertical(|vh| {
                            vh.set_max_width((mw - 68.0).max(160.0));
                            vh.label(RichText::new("Share, Save & Print").size(18.0).strong().color(text_main));
                            vh.label(RichText::new(&share_doc.name).size(12.5).color(text_dim));
                        });
                        hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            if rt.add(egui::Button::new(RichText::new("×").size(19.0).color(text_dim)).frame(false)).clicked() {
                                keep_open = false;
                            }
                        });
                    });
                    w.add_space(8.0);
                    w.separator();
                    w.add_space(10.0);

                    ScrollArea::vertical().id_salt("ob_share_scroll").max_height((max_modal_h - 90.0).max(140.0)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(w, |sw| {
                        // Card 1: Native editable format via SAF
                        let c1 = egui::Frame::new()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0, border_col))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(sw, |c| {
                                c.set_width(card_w);
                                c.horizontal(|h| {
                                    Self::paint_square_badge(h, badge_col, badge_txt, 16.0);
                                    h.add_space(10.0);
                                    h.vertical(|v| {
                                        v.set_max_width(txt_w);
                                        v.label(RichText::new(native_title).strong().size(14.0).color(text_main));
                                        v.label(RichText::new(native_sub).size(11.5).color(text_dim));
                                    });
                                    h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                        rt.label(RichText::new(">").size(16.0).color(text_dim));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if c1.clicked() {
                            if let Some(bytes) = self.read_doc_bytes(&share_doc) {
                                action = HomeAction::ShareNativeDoc { doc: share_doc.clone(), bytes };
                            }
                            keep_open = false;
                        }

                        sw.add_space(10.0);

                        if sw
                            .add(
                                egui::Button::new(RichText::new("Send to another app").strong().size(14.0).color(text_main))
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0, border_col))
                                    .corner_radius(CornerRadius::same(12))
                                    .min_size(vec2(card_w, 48.0)),
                            )
                            .clicked()
                        {
                            if let Some(bytes) = self.read_doc_bytes(&share_doc) {
                                action = HomeAction::SendToApp { doc: share_doc.clone(), bytes };
                            }
                            keep_open = false;
                        }

                        sw.add_space(10.0);

                        // Card 2: PDF Document (.pdf) via SAF
                        let c2 = egui::Frame::new()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0, border_col))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(sw, |c| {
                                c.set_width(card_w);
                                c.horizontal(|h| {
                                    Self::paint_square_badge(h, Color32::from_rgb(220, 38, 38), "PDF", 12.5);
                                    h.add_space(10.0);
                                    h.vertical(|v| {
                                        v.set_max_width(txt_w);
                                        v.label(RichText::new("PDF Document (.pdf)").strong().size(14.0).color(text_main));
                                        v.label(RichText::new("Convert and save as a universal read-only PDF").size(11.5).color(text_dim));
                                    });
                                    h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                        rt.label(RichText::new(">").size(16.0).color(text_dim));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if c2.clicked() {
                            if let Some(bytes) = self.read_doc_bytes(&share_doc) {
                                action = HomeAction::ShareLibraryDocAsPdf { doc: share_doc.clone(), bytes };
                            }
                            keep_open = false;
                        }

                        sw.add_space(10.0);

                        // Card 3: Print / Print Preview
                        let c3 = egui::Frame::new()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0, border_col))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(sw, |c| {
                                c.set_width(card_w);
                                c.horizontal(|h| {
                                    Self::paint_printer_badge(h);
                                    h.add_space(10.0);
                                    h.vertical(|v| {
                                        v.set_max_width(txt_w);
                                        v.label(RichText::new("Print / Print Preview").strong().size(14.0).color(text_main));
                                        v.label(RichText::new("Configure page setup, scaling, copies, and print").size(11.5).color(text_dim));
                                    });
                                    h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                        rt.label(RichText::new(">").size(16.0).color(text_dim));
                                    });
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if c3.clicked() {
                            if let Some(bytes) = self.read_doc_bytes(&share_doc) {
                                action = HomeAction::PrintLibraryDoc { doc: share_doc.clone(), bytes };
                            }
                            keep_open = false;
                        }
                    });
                });

            if !keep_open {
                self.share_target = None;
            }
        }

        // Centered `+ Create` Modal
        if self.show_create_modal {
            let mut open = true;
            let mw = 540.0_f32.min(max_modal_w);
            let mh = 500.0_f32.min(max_modal_h);
            let quick_card_w = if is_narrow { ((mw - 62.0) * 0.5).max(118.0) } else { 226.0 };
            let tpl_cols: usize = if mw < 340.0 { 1 } else { 2 };
            let tpl_card_w = if tpl_cols == 1 { (mw - 44.0).max(180.0) } else if is_narrow { ((mw - 58.0) * 0.5).max(120.0) } else { 232.0 };
            egui::Window::new("Create")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .frame(self.dark_modal_frame_animated(ui.ctx(), "ob_modal_create", true))
                .fixed_size(vec2(mw, mh))
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) { molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion); }
                    w.horizontal(|hdr| {
                        hdr.label(RichText::new("Create").size(18.0).strong().color(text_main));
                        hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                open = false;
                            }
                        });
                    });
                    w.add_space(8.0);
                    w.separator();
                    w.add_space(10.0);

                    ScrollArea::vertical().id_salt("create_modal_all").max_height((mh - 64.0).max(140.0)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(w, |sc| {
                        let quick_rows: &[&[(&str, Color32, &str, &str, Option<SuiteKind>)]] = &[
                            &[
                                ("W", Color32::from_rgb(59, 130, 246), "New doc", "Doc Break", Some(SuiteKind::DocBreak)),
                                ("X", Color32::from_rgb(16, 185, 129), "New sheet", "Eclipse Break", Some(SuiteKind::EclipseBreak)),
                            ],
                            &[
                                ("P", Color32::from_rgb(249, 115, 22), "New slide", "Slide Break", Some(SuiteKind::SlideBreak)),
                                ("+", Color32::from_rgb(100, 116, 139), "Import file", "Open from storage", None),
                            ],
                        ];
                        for (r_idx, row_items) in quick_rows.iter().enumerate() {
                            if r_idx > 0 {
                                sc.add_space(8.0);
                            }
                            sc.horizontal(|row| {
                                for (c_idx, (badge, col, title, sub, kind_opt)) in row_items.iter().enumerate() {
                                    if c_idx > 0 {
                                        row.add_space(8.0);
                                    }
                                    let resp = egui::Frame::new()
                                        .fill(bg_card)
                                        .stroke(Stroke::new(1.0, border_col))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::same(if is_narrow { 8 } else { 12 }))
                                        .show(row, |c| {
                                            c.set_min_size(vec2(quick_card_w, 42.0));
                                            c.set_max_width(quick_card_w);
                                            c.horizontal_centered(|h| {
                                                egui::Frame::new()
                                                    .fill(*col)
                                                    .corner_radius(CornerRadius::same(8))
                                                    .inner_margin(Margin::symmetric(8, 6))
                                                    .show(h, |b| {
                                                        b.set_min_width(14.0);
                                                        b.label(RichText::new(*badge).strong().size(14.0).color(Color32::WHITE));
                                                    });
                                                h.add_space(6.0);
                                                h.vertical(|v| {
                                                    v.label(RichText::new(*title).strong().size(if is_narrow { 12.5 } else { 14.0 }).color(text_main));
                                                    v.label(RichText::new(*sub).size(if is_narrow { 10.5 } else { 11.5 }).color(text_dim));
                                                });
                                            });
                                        })
                                        .response
                                        .interact(egui::Sense::click());
                                    if resp.clicked() {
                                        if let Some(kind) = kind_opt {
                                            action = HomeAction::LaunchTemplate {
                                                kind: *kind,
                                                param: if *kind == SuiteKind::SlideBreak { "" } else { "blank" },
                                                is_theme: false,
                                                title: format!("Document.{}", kind.ext()),
                                            };
                                        } else {
                                            action = HomeAction::ImportFromSaf;
                                        }
                                        self.show_create_modal = false;
                                    }
                                }
                            });
                        }

                        sc.add_space(14.0);
                        sc.label(RichText::new("TEMPLATES & THEMES (DOC BREAK · ECLIPSE BREAK · SLIDE BREAK)").size(10.5).strong().color(text_dim));
                        sc.add_space(8.0);
                        egui::Grid::new("create_tpl_grid").num_columns(tpl_cols).spacing(vec2(10.0, 10.0)).show(sc, |g| {
                            for (idx, tpl) in ALL_TEMPLATES.iter().enumerate() {
                                let (badge, badge_col) = tpl.kind.badge();
                                let resp = egui::Frame::new()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0, border_col))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(10))
                                    .show(g, |card| {
                                        card.set_width(tpl_card_w);
                                        card.vertical(|v| {
                                            let (bar_rect, _) = v.allocate_exact_size(vec2(tpl_card_w, 3.0), egui::Sense::hover());
                                            v.painter().rect_filled(bar_rect, CornerRadius::same(2), tpl.accent);
                                            v.add_space(6.0);
                                            v.horizontal(|top| {
                                                top.label(RichText::new(badge).strong().color(badge_col));
                                                top.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                                    let kind_lbl = if tpl.param == "blank" || tpl.param.is_empty() { "BLANK" } else { "TEMPLATE" };
                                                    rt.label(RichText::new(kind_lbl).size(10.0).color(text_dim));
                                                });
                                            });
                                            v.add_space(4.0);
                                            v.label(RichText::new(tpl.title).strong().size(12.5).color(text_main));
                                            v.label(RichText::new(tpl.subtitle).size(10.5).color(text_dim));
                                        });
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
                                    self.show_create_modal = false;
                                }
                                if tpl_cols == 1 || idx % 2 == 1 {
                                    g.end_row();
                                }
                            }
                        });
                    });
                });
            if !open {
                self.show_create_modal = false;
            }
        }

        // Centered `Settings` Modal
        if self.show_settings_modal {
            let mut open = true;
            let mut dirty = false;
            let mw = 560.0_f32.min(max_modal_w);
            let mh = 500.0_f32.min(max_modal_h);
            let label_max_w = (mw - 92.0).max(160.0);
            egui::Window::new("Settings")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .frame(self.dark_modal_frame_animated(ui.ctx(), "ob_modal_settings", true))
                .fixed_size(vec2(mw, mh))
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) { molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion); }
                    w.horizontal(|hdr| {
                        hdr.label(RichText::new("⚙  Settings").size(18.0).strong().color(text_main));
                        hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                open = false;
                            }
                        });
                    });
                    w.add_space(8.0);
                    w.separator();
                    w.add_space(10.0);
                    ScrollArea::vertical().id_salt("settings_modal_scroll").max_height((mh - 64.0).max(140.0)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(w, |s| {
                        s.horizontal(|h| {
                            h.vertical(|v| {
                                v.set_max_width(label_max_w);
                                v.label(RichText::new("AutoSave Projects").strong().color(text_main));
                                v.label(RichText::new("Keeps a recovery copy of edited documents, spreadsheets and slides.").size(11.5).color(text_dim));
                            });
                            h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.checkbox(&mut self.options.autosave_projects, "").changed() {
                                    dirty = true;
                                }
                            });
                        });
                        s.add_space(10.0);
                        s.separator();
                        s.add_space(10.0);

                        let folder = android_saf_bridge::save_folder_name();
                        s.label(RichText::new("Save Folder").strong().color(text_main));
                        let folder_note = match &folder {
                            Some(name) => format!("A copy of each save goes to {name}."),
                            None => "Not chosen. Saves stay in My documents only.".to_string(),
                        };
                        s.label(RichText::new(folder_note).size(11.5).color(text_dim));
                        s.add_space(6.0);
                        s.horizontal_wrapped(|h| {
                            let label = if folder.is_some() { "Change folder" } else { "Choose folder" };
                            if h.button(RichText::new(label).size(11.5).color(text_main)).clicked() {
                                android_saf_bridge::launch_folder_picker();
                            }
                            if folder.is_some() && h.button(RichText::new("Stop copying").size(11.5).color(text_dim)).clicked() {
                                android_saf_bridge::clear_save_folder();
                            }
                        });
                        s.add_space(10.0);
                        s.separator();
                        s.add_space(10.0);

                        if is_narrow {
                            s.label(RichText::new("Molten Silica Quality").strong().color(text_main));
                            s.label(RichText::new("Choose glass tier: Solid, Clear, Frost, or Lens.").size(11.5).color(text_dim));
                            s.add_space(6.0);
                            s.horizontal_wrapped(|h| {
                                for t_choice in [SilicaTier::Solid, SilicaTier::Clear, SilicaTier::Frost, SilicaTier::Lens] {
                                    let active_t = self.effective_silica_tier() == t_choice;
                                    let btn = egui::Button::new(
                                        RichText::new(t_choice.label())
                                            .size(11.5)
                                            .color(if active_t { Color32::WHITE } else { text_dim }),
                                    )
                                    .fill(if active_t { accent_blue } else { Color32::from_rgb(24, 33, 56) })
                                    .corner_radius(CornerRadius::same(6));
                                    if h.add(btn).clicked() {
                                        self.options.silica_tier = t_choice;
                                        self.options.reduce_glass = t_choice.is_solid();
                                        dirty = true;
                                    }
                                }
                            });
                        } else {
                            s.horizontal(|h| {
                                h.vertical(|v| {
                                    v.set_max_width(250.0);
                                    v.label(RichText::new("Molten Silica Quality").strong().color(text_main));
                                    v.label(RichText::new("Choose glass tier: Solid, Clear, Frost, or Lens.").size(11.5).color(text_dim));
                                });
                                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    for t_choice in [SilicaTier::Lens, SilicaTier::Frost, SilicaTier::Clear, SilicaTier::Solid] {
                                        let active_t = self.effective_silica_tier() == t_choice;
                                        let btn = egui::Button::new(
                                            RichText::new(t_choice.label())
                                                .size(11.5)
                                                .color(if active_t { Color32::WHITE } else { text_dim }),
                                        )
                                        .fill(if active_t { accent_blue } else { Color32::from_rgb(24, 33, 56) })
                                        .corner_radius(CornerRadius::same(6));
                                        if rt.add(btn).clicked() {
                                            self.options.silica_tier = t_choice;
                                            self.options.reduce_glass = t_choice.is_solid();
                                            dirty = true;
                                        }
                                    }
                                });
                            });
                        }
                        s.add_space(10.0);
                        s.horizontal(|h| {
                            h.vertical(|v| {
                                v.set_max_width(label_max_w);
                                v.label(RichText::new("Reduce Motion").strong().color(text_main));
                                v.label(RichText::new("Disable ambient orb drift, shimmer, and transition animations.").size(11.5).color(text_dim));
                            });
                            h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.checkbox(&mut self.options.reduce_motion, "").changed() {
                                    dirty = true;
                                }
                            });
                        });
                        s.add_space(10.0);
                        s.horizontal(|h| {
                            h.vertical(|v| {
                                v.set_max_width(label_max_w);
                                v.label(RichText::new("Dim Background Behind Dialogs").strong().color(text_main));
                                v.label(RichText::new("Optional accessibility scrim when modals are open (off by default).").size(11.5).color(text_dim));
                            });
                            h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.checkbox(&mut self.options.modal_dim_backdrop, "").changed() {
                                    dirty = true;
                                }
                            });
                        });
                        s.add_space(10.0);
                        if is_narrow {
                            s.label(RichText::new("Phone Editor Scale").strong().color(text_main));
                            s.label(RichText::new("Adjusts Doc/Eclipse/Slide Break scale on phones only (tablets stay at 100%).").size(11.5).color(text_dim));
                            s.add_space(6.0);
                            s.horizontal_wrapped(|h| {
                                for preset in [PhoneScalePreset::Auto, PhoneScalePreset::Compact, PhoneScalePreset::Larger, PhoneScalePreset::Largest] {
                                    let active_p = self.options.phone_scale == preset;
                                    let btn = egui::Button::new(
                                        RichText::new(preset.label())
                                            .size(11.5)
                                            .color(if active_p { Color32::WHITE } else { text_dim }),
                                    )
                                    .fill(if active_p { accent_blue } else { Color32::from_rgb(24, 33, 56) })
                                    .corner_radius(CornerRadius::same(6));
                                    if h.add(btn).clicked() {
                                        self.options.phone_scale = preset;
                                        dirty = true;
                                    }
                                }
                            });
                        } else {
                            s.horizontal(|h| {
                                h.vertical(|v| {
                                    v.set_max_width(270.0);
                                    v.label(RichText::new("Phone Editor Scale").strong().color(text_main));
                                    v.label(RichText::new("Adjusts Doc/Eclipse/Slide Break scale on phones only (tablets stay at 100%).").size(11.5).color(text_dim));
                                });
                                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    for preset in [PhoneScalePreset::Largest, PhoneScalePreset::Larger, PhoneScalePreset::Compact, PhoneScalePreset::Auto] {
                                        let active_p = self.options.phone_scale == preset;
                                        let btn = egui::Button::new(
                                            RichText::new(preset.label())
                                                .size(11.5)
                                                .color(if active_p { Color32::WHITE } else { text_dim }),
                                        )
                                        .fill(if active_p { accent_blue } else { Color32::from_rgb(24, 33, 56) })
                                        .corner_radius(CornerRadius::same(6));
                                        if rt.add(btn).clicked() {
                                            self.options.phone_scale = preset;
                                            dirty = true;
                                        }
                                    }
                                });
                            });
                        }
                        s.add_space(10.0);
                        s.separator();
                        s.add_space(10.0);

                        for (title, sub, theme_ref) in [
                            ("Doc Break Theme", "Word editor appearance (System, Light, or Dark).", &mut self.options.doc_theme),
                            ("Slide Break Theme", "Presentation editor appearance (System, Light, or Dark).", &mut self.options.slide_theme),
                            ("Eclipse Break Theme", "Spreadsheet editor appearance (System, Light, or Dark).", &mut self.options.sheet_theme),
                        ] {
                            if is_narrow {
                                s.label(RichText::new(title).strong().color(text_main));
                                s.label(RichText::new(sub).size(11.5).color(text_dim));
                                s.add_space(4.0);
                                if Self::theme_selector(s, theme_ref) {
                                    dirty = true;
                                }
                            } else {
                                s.horizontal(|h| {
                                    h.vertical(|v| {
                                        v.set_max_width(290.0);
                                        v.label(RichText::new(title).strong().color(text_main));
                                        v.label(RichText::new(sub).size(11.5).color(text_dim));
                                    });
                                    h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                        if Self::theme_selector(rt, theme_ref) {
                                            dirty = true;
                                        }
                                    });
                                });
                            }
                            s.add_space(10.0);
                        }

                        s.separator();
                        s.add_space(10.0);
                        s.label(RichText::new(format!("Active Office Suite Modules — Office Break v{APP_VERSION} Native")).strong().color(text_main));
                        s.label(RichText::new("• Doc Break: Word Document Processor (WordCraft 0.19.1)").size(12.0).color(text_dim));
                        s.label(RichText::new("• Eclipse Break: Excel Spreadsheet Processor (GridCraft 0.20.0)").size(12.0).color(text_dim));
                        s.label(RichText::new("• Slide Break: PowerPoint Presentation Studio (DeckCraft 0.20.0)").size(12.0).color(text_dim));

                        s.add_space(12.0);
                        if is_narrow {
                            s.label(RichText::new("Typography & Fonts").strong().color(text_main));
                            s.label(RichText::new("55 bundled open-source fonts (24 families) + custom user fonts.").size(11.5).color(text_dim));
                            s.add_space(6.0);
                            if s.add(egui::Button::new(RichText::new("+ Add Font (.ttf/.otf)").size(12.0).color(Color32::WHITE)).fill(accent_blue).corner_radius(CornerRadius::same(8))).clicked() {
                                android_saf_bridge::launch_font_picker();
                            }
                        } else {
                            s.horizontal(|fh| {
                                fh.vertical(|fv| {
                                    fv.set_max_width(305.0);
                                    fv.label(RichText::new("Typography & Fonts").strong().color(text_main));
                                    fv.label(RichText::new("55 bundled open-source fonts (24 families) + custom user fonts.").size(11.5).color(text_dim));
                                });
                                fh.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    if rt.add(egui::Button::new(RichText::new("+ Add Font (.ttf/.otf)").size(12.0).color(Color32::WHITE)).fill(accent_blue).corner_radius(CornerRadius::same(8))).clicked() {
                                        android_saf_bridge::launch_font_picker();
                                    }
                                });
                            });
                        }
                        let udir = android_saf_bridge::user_fonts_dir();
                        if let Ok(entries) = fs::read_dir(&udir) {
                            let mut names: Vec<String> = entries
                                .flatten()
                                .filter_map(|e| e.file_name().into_string().ok())
                                .collect();
                            names.sort();
                            if !names.is_empty() {
                                s.add_space(6.0);
                                for fname in names {
                                    s.horizontal(|uh| {
                                        uh.label(RichText::new(format!("• {fname}")).size(12.0).color(text_main));
                                        uh.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                            if rt.small_button("Remove").clicked() {
                                                let _ = fs::remove_file(udir.join(&fname));
                                                // The document engines read a second copy from here.
                                                let _ = fs::remove_file(self.data_dir.join(".local/share/fonts").join(&fname));
                                                self.status_banner = Some(format!("Removed {fname}. Restart Office Break to unload it from open documents."));
                                                action = HomeAction::ReloadUserFonts;
                                            }
                                        });
                                    });
                                }
                            }
                        }

                        s.add_space(12.0);
                        s.horizontal(|h| {
                            h.vertical(|v| {
                                v.set_max_width(label_max_w);
                                v.label(RichText::new("Open-Source Attributions").strong().color(text_main));
                                v.label(RichText::new("Dual MIT & Apache-2.0 licenses for WordCraft, GridCraft & DeckCraft.").size(11.5).color(text_dim));
                            });
                            h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.button("View").clicked() {
                                    self.section = HomeSection::About;
                                    self.show_settings_modal = false;
                                }
                            });
                        });
                    });
                });
            if dirty {
                self.save_options();
                action = HomeAction::ThemesChanged;
            }
            if !open {
                self.show_settings_modal = false;
            }
        }

        // Document 3-Dot Menu Modal (Assign Tag/Section + Quick Actions)
        if let Some(target_id) = self.menu_target_id.clone() {
            if let Some(doc_snapshot) = self.docs.iter().find(|d| d.id == target_id).cloned() {
                let mut keep_open = true;
                let mw = 380.0_f32.min(max_modal_w);
                egui::Window::new("Document Options")
                    .order(egui::Order::Foreground)
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(self.dark_modal_frame())
                    .min_width(mw)
                    .max_width(mw)
                    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                    .show(ui.ctx(), |w| {
                        Self::apply_dark_hub_visuals(w);
                        if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) { molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion); }
                        w.horizontal(|hdr| {
                            hdr.label(RichText::new(&doc_snapshot.name).size(15.5).strong().color(text_main));
                            hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                    keep_open = false;
                                }
                            });
                        });
                        w.add_space(6.0);
                        w.separator();
                        w.add_space(8.0);
                        w.label(RichText::new("ASSIGN TO SECTION / TAG").size(11.0).strong().color(text_dim));
                        w.add_space(8.0);
                        w.horizontal_wrapped(|wrap| {
                            wrap.spacing_mut().item_spacing = vec2(8.0, 8.0);
                            for (tag_name, dot_col) in ALL_TAGS {
                                let selected = doc_snapshot.tag == *tag_name;
                                let btn = egui::Button::new(
                                    RichText::new(format!("•  {tag_name}")).size(13.0).color(if selected { Color32::WHITE } else { *dot_col }),
                                )
                                .fill(if selected { accent_blue } else { Color32::from_rgb(24, 33, 56) })
                                .stroke(Stroke::new(1.0, if selected { accent_blue } else { border_col }))
                                .corner_radius(CornerRadius::same(14));
                                if wrap.add(btn).clicked() {
                                    let mut moved_name: Option<String> = None;
                                    if let Some(d) = self.docs.iter_mut().find(|d| d.id == target_id) {
                                        d.tag = (*tag_name).to_string();
                                        moved_name = Some(d.name.clone());
                                    }
                                    if let Some(name) = moved_name {
                                        self.save_index();
                                        self.status_banner = Some(format!("Moved '{}' to {}", name, tag_name));
                                    }
                                    keep_open = false;
                                }
                            }
                        });
                        w.add_space(14.0);
                        w.separator();
                        w.add_space(10.0);
                        w.horizontal_wrapped(|acts| {
                            let pin_lbl = if doc_snapshot.pinned { "☆ Unpin Favorite" } else { "★ Pin to Favorites" };
                            if acts.button(RichText::new(pin_lbl).color(text_main)).clicked() {
                                if let Some(d) = self.docs.iter_mut().find(|d| d.id == target_id) {
                                    d.pinned = !d.pinned;
                                    self.save_index();
                                }
                                keep_open = false;
                            }
                            if acts.button(RichText::new("Rename").color(text_main)).clicked() {
                                self.rename_target = Some((doc_snapshot.id.clone(), doc_snapshot.name.clone()));
                                keep_open = false;
                            }
                            if acts.button(RichText::new("Delete").color(Color32::from_rgb(248, 113, 113))).clicked() {
                                self.delete_target = Some(doc_snapshot.clone());
                                keep_open = false;
                            }
                        });
                    });
                if !keep_open {
                    self.menu_target_id = None;
                }
            } else {
                self.menu_target_id = None;
            }
        }

        // Delete Confirmation Modal
        if let Some(doc) = self.delete_target.clone() {
            let mw = 380.0_f32.min(max_modal_w);
            egui::Window::new("Delete Document?")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .frame(self.dark_modal_frame_animated(ui.ctx(), "ob_modal_delete", true))
                .collapsible(false)
                .resizable(false)
                .min_width(mw.min(340.0))
                .max_width(mw)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) {
                        molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion);
                    }
                    w.horizontal(|hdr| {
                        hdr.label(RichText::new("Delete Document?").size(16.5).strong().color(text_main));
                        hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                self.delete_target = None;
                            }
                        });
                    });
                    w.add_space(6.0);
                    w.separator();
                    w.add_space(8.0);
                    w.label(RichText::new(format!("Delete \"{}\" ({:.1} KB)?", doc.name, doc.size_bytes as f64 / 1024.0)).color(text_dim));
                    w.add_space(8.0);
                    w.horizontal(|h| {
                        if h.button("Cancel").clicked() {
                            self.delete_target = None;
                        }
                        if h.button(RichText::new("Delete").color(Color32::from_rgb(248, 113, 113))).clicked() {
                            let before = self.docs.clone();
                            self.docs.retain(|d| d.id != doc.id);
                            if self.save_index() {
                                if !doc.file_rel.is_empty() {
                                    let _ = fs::remove_file(self.data_dir.join(&doc.file_rel));
                                }
                                self.remove_recovery(&doc.id);
                                action = HomeAction::DocDeleted { id: doc.id.clone() };
                            } else {
                                self.docs = before;
                            }
                            self.delete_target = None;
                        }
                    });
                });
        }

        // Rename Modal
        if let Some((id, mut draft)) = self.rename_target.clone() {
            let mut keep_open = true;
            let mut commit = false;
            let mw = 380.0_f32.min(max_modal_w);
            egui::Window::new("Rename Document")
                .order(egui::Order::Foreground)
                .title_bar(false)
                .frame(self.dark_modal_frame_animated(ui.ctx(), "ob_modal_rename", true))
                .collapsible(false)
                .resizable(false)
                .min_width(mw.min(340.0))
                .max_width(mw)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ui.ctx(), |w| {
                    Self::apply_dark_hub_visuals(w);
                    if let Some(win_rect) = w.ctx().memory(|m| m.area_rect(w.layer_id().id)) {
                        molten_silica::paint_glass_surface_effects(w, win_rect, 16.0, self.effective_silica_tier(), self.options.reduce_motion);
                    }
                    w.horizontal(|hdr| {
                        hdr.label(RichText::new("Rename Document").size(16.5).strong().color(text_main));
                        hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                            if rt.add(egui::Button::new(RichText::new("×").size(18.0).color(text_dim)).frame(false)).clicked() {
                                keep_open = false;
                            }
                        });
                    });
                    w.add_space(6.0);
                    w.separator();
                    w.add_space(8.0);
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
                if let Some(index) = self.docs.iter().position(|d| d.id == id) {
                    let wanted = storage::ensure_extension(draft.trim(), self.docs[index].kind.ext());
                    let name = storage::unique_name(&wanted, |candidate| {
                        self.docs.iter().any(|d| d.id != id && d.name.eq_ignore_ascii_case(candidate))
                    });
                    self.docs[index].name = name.clone();
                    self.docs[index].folder_name.clear();
                    self.save_index();
                    action = HomeAction::DocRenamed { id: id.clone(), name };
                }
            }
            self.rename_target = if keep_open { Some((id, draft)) } else { None };
        }

        ui.style_mut().visuals = prev_visuals;
        action
    }

    fn search_box(ui: &mut Ui, glass: Glass, query: &mut String, hint: &str, width: f32) {
        let edit = egui::TextEdit::singleline(query).hint_text(hint).desired_width(width);
        if glass.tier.is_gpu() {
            glass.behind(ui, 10, None, |ui| ui.add(edit.background_color(Color32::TRANSPARENT)));
        } else {
            ui.add(edit);
        }
    }

    fn render_documents_and_templates(
        &mut self,
        ui: &mut Ui,
        is_phone: bool,
        is_narrow: bool,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) -> HomeAction {
        let glass = self.glass();
        let mut action = HomeAction::None;

        let title = match self.section {
            HomeSection::Recent => "Recent documents",
            HomeSection::Favorites => "Favorites (Pinned)",
            _ => self.module_filter.map(|m| m.label()).unwrap_or("My documents"),
        };
        let sort_lbl = match self.sort_order {
            SortOrder::NewestFirst => "↓ Time ↓",
            SortOrder::NameAsc => "↓ Name ↑",
        };

        if is_narrow {
            // Phone Portrait: 3 clean zero-overlap rows
            ui.horizontal(|h| {
                h.label(RichText::new(title).size(20.0).strong().color(text_main));
                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                    let create = egui::Button::new(RichText::new("+ Create").size(12.5).strong().color(Color32::WHITE));
                    if glass.button(rt, create, 10, Some(accent_blue)).clicked()
                    {
                        self.show_create_modal = true;
                    }
                });
            });
            ui.add_space(8.0);
            let search_w = ui.available_width();
            Self::search_box(ui, glass, &mut self.search_query, "Search documents & templates...", search_w);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|h| {
                h.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if glass.button(h, egui::Button::new(RichText::new("Save Active").size(12.0).color(text_main)), 8, None).clicked() {
                    action = HomeAction::SaveActiveToLibrary {
                        kind: self.active_export_kind,
                        tag: self.tag_filter.clone().unwrap_or_else(|| "General".into()),
                    };
                }
                if glass.button(h, egui::Button::new(RichText::new("Import").size(12.0).color(text_main)), 8, None).clicked() {
                    action = HomeAction::ImportFromSaf;
                }
                if glass.button(h, egui::Button::new(RichText::new(sort_lbl).size(12.0).color(text_main)), 8, None).clicked() {
                    self.sort_order = match self.sort_order {
                        SortOrder::NewestFirst => SortOrder::NameAsc,
                        SortOrder::NameAsc => SortOrder::NewestFirst,
                    };
                }
            });
        } else {
            // Tablet & Phone Landscape (full width with drawer closed)
            ui.horizontal(|h| {
                h.label(RichText::new(title).size(22.0).strong().color(text_main));
                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                    if glass.button(rt, egui::Button::new(RichText::new(sort_lbl).color(text_main)), 8, None).clicked() {
                        self.sort_order = match self.sort_order {
                            SortOrder::NewestFirst => SortOrder::NameAsc,
                            SortOrder::NameAsc => SortOrder::NewestFirst,
                        };
                    }
                    if glass.button(rt, egui::Button::new(RichText::new("Import").color(text_main)), 8, None).clicked() {
                        action = HomeAction::ImportFromSaf;
                    }
                    if glass.button(rt, egui::Button::new(RichText::new("Save Active").color(text_main)), 8, None).clicked() {
                        action = HomeAction::SaveActiveToLibrary {
                            kind: self.active_export_kind,
                            tag: self.tag_filter.clone().unwrap_or_else(|| "General".into()),
                        };
                    }
                    Self::search_box(rt, glass, &mut self.search_query, "Search...", if is_phone { 140.0 } else { 180.0 });
                });
            });
        }

        ui.add_space(if is_phone { 12.0 } else { 16.0 });

        if is_narrow || ui.available_width() < 640.0 {
            ui.label(RichText::new("Start a New Document / Templates").strong().size(14.0).color(text_main));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|h| {
                h.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (flt, lbl) in [
                    (TemplateFilter::All, "All (18)"),
                    (TemplateFilter::DocBreak, "Doc Break"),
                    (TemplateFilter::EclipseBreak, "Eclipse Break"),
                    (TemplateFilter::SlideBreak, "Slide Break"),
                ] {
                    let selected = self.template_filter == flt;
                    let pill = egui::Button::new(
                        RichText::new(lbl).size(11.5).color(if selected { Color32::WHITE } else { text_dim }),
                    )
                    .stroke(Stroke::new(1.0, if selected { accent_blue } else { border_col }));
                    let pill_fill = if selected { accent_blue } else { Color32::from_rgb(24, 33, 56) };
                    if glass.button(h, pill, 14, Some(pill_fill)).clicked() {
                        self.template_filter = flt;
                    }
                }
            });
        } else {
            ui.horizontal(|h| {
                h.label(RichText::new("Start a New Document / Templates").strong().size(14.5).color(text_main));
                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                    for (flt, lbl) in [
                        (TemplateFilter::SlideBreak, "Slide Break"),
                        (TemplateFilter::EclipseBreak, "Eclipse Break"),
                        (TemplateFilter::DocBreak, "Doc Break"),
                        (TemplateFilter::All, "All (18)"),
                    ] {
                        let selected = self.template_filter == flt;
                        let pill = egui::Button::new(
                            RichText::new(lbl).size(12.0).color(if selected { Color32::WHITE } else { text_dim }),
                        )
                        .stroke(Stroke::new(1.0, if selected { accent_blue } else { border_col }));
                        let pill_fill = if selected { accent_blue } else { Color32::from_rgb(24, 33, 56) };
                        if glass.button(rt, pill, 14, Some(pill_fill)).clicked() {
                            self.template_filter = flt;
                        }
                    }
                });
            });
        }

        ui.add_space(10.0);
        let q = self.search_query.trim().to_lowercase();
        let tpl_card_w = if is_narrow { 164.0 } else { 184.0 };
        ScrollArea::horizontal().id_salt("templates_strip").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |strip| {
            strip.horizontal(|h| {
                h.spacing_mut().item_spacing.x = 12.0;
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
                    let resp = glass.behind(h, 10, None, |h| egui::Frame::new()
                        .fill(bg_card)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(12))
                        .show(h, |card| {
                            card.vertical(|v| {
                                v.set_width(tpl_card_w);
                                v.set_min_height(84.0);
                                let (bar_rect, _) = v.allocate_exact_size(vec2(tpl_card_w, 3.0), egui::Sense::hover());
                                v.painter().rect_filled(bar_rect, CornerRadius::same(2), tpl.accent);
                                v.add_space(8.0);
                                v.horizontal(|top| {
                                    egui::Frame::new()
                                        .fill(glass.chip_fill())
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(Margin::symmetric(6, 2))
                                        .show(top, |b| {
                                            b.label(RichText::new(badge).strong().size(11.5).color(badge_col));
                                        });
                                    top.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                        let kind_lbl = if tpl.param == "blank" || tpl.param.is_empty() { "BLANK" } else { "TEMPLATE" };
                                        rt.label(RichText::new(kind_lbl).size(10.0).color(text_dim));
                                    });
                                });
                                v.add_space(6.0);
                                v.label(RichText::new(tpl.title).strong().size(13.5).color(text_main));
                                v.label(RichText::new(tpl.subtitle).size(11.0).color(text_dim));
                            });
                        })
                        .response)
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

        ui.add_space(if is_phone { 14.0 } else { 20.0 });

        if is_narrow {
            ui.label(RichText::new("Documents").size(12.5).strong().color(text_dim));
        } else {
            ui.horizontal(|hdr| {
                hdr.label(RichText::new("Name").size(12.0).color(text_dim));
                hdr.add_space(220.0);
                hdr.label(RichText::new("Tags").size(12.0).color(text_dim));
                hdr.add_space(90.0);
                hdr.label(RichText::new("Size").size(12.0).color(text_dim));
                hdr.with_layout(Layout::right_to_left(Align::Center), |rt| {
                    rt.label(RichText::new("Actions").size(12.0).color(text_dim));
                });
            });
        }
        ui.add_space(6.0);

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
            glass.behind(ui, 10, None, |ui| egui::Frame::new()
                .fill(bg_card)
                .stroke(Stroke::new(1.0, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(16))
                .show(ui, |empty| {
                    empty.label(RichText::new("No documents saved in My documents yet. Tap + Create, any template above, or Import.").color(text_dim));
                })
                .response);
        } else {
            for doc in list {
                let (badge, badge_col) = doc.kind.badge();
                let row_stroke = if doc.pinned {
                    Stroke::new(1.0, Color32::from_rgb(180, 120, 40))
                } else {
                    Stroke::new(1.0, border_col)
                };
                glass.behind(ui, 10, None, |ui| egui::Frame::new()
                    .fill(bg_card)
                    .stroke(row_stroke)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(if is_narrow { 10 } else { 14 }, 10))
                    .show(ui, |row| {
                        row.set_width(row.available_width());
                        if is_narrow {
                            // Phone Portrait: Clean 2-row document card (zero overlap!)
                            row.horizontal(|h| {
                                egui::Frame::new()
                                    .fill(glass.chip_fill())
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(7, 3))
                                    .show(h, |b| {
                                        b.label(RichText::new(badge).strong().size(12.5).color(badge_col));
                                    });
                                h.add_space(6.0);
                                let short_name: String = if doc.name.chars().count() > 24 {
                                    format!("{}…", doc.name.chars().take(23).collect::<String>())
                                } else {
                                    doc.name.clone()
                                };
                                if h.button(RichText::new(&short_name).strong().size(13.0).color(text_main)).clicked() {
                                    if let Some(bytes) = self.read_doc_bytes(&doc) {
                                        action = HomeAction::OpenLibraryDoc { doc: doc.clone(), bytes };
                                    }
                                }
                                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    if Self::paint_dots_icon(rt, text_dim).on_hover_text("Move to section / actions").clicked() {
                                        self.menu_target_id = Some(doc.id.clone());
                                    }
                                    let star_lbl = if doc.pinned {
                                        RichText::new("★").color(Color32::from_rgb(250, 204, 21))
                                    } else {
                                        RichText::new("☆").color(text_dim)
                                    };
                                    if rt.small_button(star_lbl).clicked() {
                                        if let Some(target) = self.docs.iter_mut().find(|d| d.id == doc.id) {
                                            target.pinned = !target.pinned;
                                            self.save_index();
                                        }
                                    }
                                });
                            });
                            row.add_space(6.0);
                            row.horizontal(|h| {
                                egui::Frame::new()
                                    .fill(glass.chip_fill())
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(h, |t| {
                                        t.horizontal(|th| {
                                            th.label(RichText::new("•").color(tag_color(&doc.tag)));
                                            th.label(RichText::new(&doc.tag).size(11.0).color(text_main));
                                        });
                                    });
                                h.add_space(6.0);
                                h.label(RichText::new(format!("{:.1} KB", doc.size_bytes as f64 / 1024.0)).size(11.5).color(text_dim));
                                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    if rt.small_button("Delete").clicked() {
                                        self.delete_target = Some(doc.clone());
                                    }
                                    if rt.small_button("Rename").clicked() {
                                        self.rename_target = Some((doc.id.clone(), doc.name.clone()));
                                    }
                                    if Self::paint_share_icon(rt, text_dim).on_hover_text("Share & Print").clicked() {
                                        self.share_target = Some(doc.clone());
                                    }
                                });
                            });
                        } else {
                            // Tablet & Phone Landscape: Full single-row desktop layout
                            row.horizontal(|h| {
                                egui::Frame::new()
                                    .fill(glass.chip_fill())
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 4))
                                    .show(h, |b| {
                                        b.label(RichText::new(badge).strong().size(13.0).color(badge_col));
                                    });
                                h.add_space(6.0);
                                if h.button(RichText::new(&doc.name).strong().color(text_main)).clicked() {
                                    if let Some(bytes) = self.read_doc_bytes(&doc) {
                                        action = HomeAction::OpenLibraryDoc { doc: doc.clone(), bytes };
                                    }
                                }
                                h.add_space(16.0);
                                egui::Frame::new()
                                    .fill(glass.chip_fill())
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(h, |t| {
                                        t.horizontal(|th| {
                                            th.label(RichText::new("•").color(tag_color(&doc.tag)));
                                            th.label(RichText::new(&doc.tag).size(11.5).color(text_main));
                                        });
                                    });
                                h.add_space(12.0);
                                h.label(RichText::new(format!("{:.1} KB", doc.size_bytes as f64 / 1024.0)).size(12.0).color(text_dim));

                                h.with_layout(Layout::right_to_left(Align::Center), |rt| {
                                    if Self::paint_dots_icon(rt, text_dim).on_hover_text("Move to section / actions").clicked() {
                                        self.menu_target_id = Some(doc.id.clone());
                                    }
                                    if rt.small_button("Delete").clicked() {
                                        self.delete_target = Some(doc.clone());
                                    }
                                    if rt.small_button("Rename").clicked() {
                                        self.rename_target = Some((doc.id.clone(), doc.name.clone()));
                                    }
                                    if Self::paint_share_icon(rt, text_dim).on_hover_text("Share & Print").clicked() {
                                        self.share_target = Some(doc.clone());
                                    }
                                    let star_lbl = if doc.pinned {
                                        RichText::new("★").color(Color32::from_rgb(250, 204, 21))
                                    } else {
                                        RichText::new("☆").color(text_dim)
                                    };
                                    if rt.small_button(star_lbl).clicked() {
                                        if let Some(target) = self.docs.iter_mut().find(|d| d.id == doc.id) {
                                            target.pinned = !target.pinned;
                                            self.save_index();
                                        }
                                    }
                                });
                            });
                        }
                    })
                    .response);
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
        let glass = self.glass();
        let mut action = HomeAction::None;
        ui.label(RichText::new("Export & Print").size(22.0).strong().color(text_main));
        ui.label(RichText::new("Exports directly to Android Storage (Downloads / Drive) via SAF, or prints natively via Android PrintManager.").color(text_dim));
        ui.add_space(12.0);

        ui.horizontal_wrapped(|h| {
            h.label(RichText::new("Active Engine:").color(text_main));
            for kind in [SuiteKind::DocBreak, SuiteKind::EclipseBreak, SuiteKind::SlideBreak] {
                if h.selectable_label(self.active_export_kind == kind, RichText::new(kind.label()).color(text_main)).clicked() {
                    self.active_export_kind = kind;
                }
            }
        });
        ui.add_space(8.0);

        let target = self.export_targets[self.active_export_kind as usize].clone();
        match &target {
            Some(name) => ui.label(RichText::new(format!("Document: {name}")).strong().color(text_main)),
            None => ui.label(RichText::new(format!("No {} document is open.", self.active_export_kind.label())).color(text_dim)),
        };
        ui.add_space(8.0);

        glass.behind(ui, 10, None, |ui| egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |box_ui| {
                box_ui.horizontal_wrapped(|h| {
                    if h.add(egui::Button::new(RichText::new("Export PDF (*.pdf)").strong().color(Color32::WHITE)).fill(accent_blue)).clicked() {
                        action = HomeAction::ExportFormat {
                            kind: self.active_export_kind,
                            ext: "pdf".into(),
                        };
                    }
                    if h.button(RichText::new("Save As to Android Storage...").color(text_main)).clicked() {
                        action = HomeAction::SaveActiveToDevice(self.active_export_kind);
                    }
                    if self.active_export_kind == SuiteKind::DocBreak {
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
                        ("CSV, current sheet only (*.csv)", "csv"),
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
                            };
                        }
                    }
                });
            })
            .response);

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
        let glass = self.glass();
        let mut action = HomeAction::None;
        ui.label(RichText::new("Document Info & Protect").size(22.0).strong().color(text_main));
        ui.add_space(12.0);

        glass.behind(ui, 10, None, |ui| egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |f| {
                let target = self.export_targets[SuiteKind::DocBreak as usize]
                    .clone()
                    .unwrap_or_else(|| "no document open".into());
                f.label(RichText::new(format!("Applies to: {target}")).color(text_dim));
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
                f.horizontal_wrapped(|h| {
                    h.add(egui::TextEdit::singleline(&mut self.encrypt_password).password(true).hint_text("Enter password...").desired_width(180.0));
                    h.add(egui::TextEdit::singleline(&mut self.encrypt_confirm).password(true).hint_text("Repeat password...").desired_width(180.0));
                    if h.add(egui::Button::new(RichText::new("Encrypt").color(Color32::WHITE)).fill(accent_blue)).clicked() {
                        if self.encrypt_password.chars().count() < MIN_PASSWORD_CHARS {
                            self.status_banner = Some(format!("Use a password of at least {MIN_PASSWORD_CHARS} characters."));
                        } else if self.encrypt_password != self.encrypt_confirm {
                            self.status_banner = Some("The two passwords do not match.".into());
                        } else {
                            action = HomeAction::EncryptDoc(std::mem::take(&mut self.encrypt_password));
                            self.encrypt_confirm.clear();
                        }
                    }
                });
            })
            .response);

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
        let glass = self.glass();
        let mut action = HomeAction::None;
        ui.label(RichText::new("Recover Unsaved Documents").size(22.0).strong().color(text_main));
        ui.label(RichText::new("Automatic local recovery snapshots stored offline on your device.").color(text_dim));
        ui.add_space(12.0);

        let entries = self.recovery_entries();
        if entries.is_empty() {
            ui.label(RichText::new("No recovery snapshots.").color(text_dim));
        }
        for entry in entries {
            glass.behind(ui, 10, None, |ui| egui::Frame::new()
                .fill(bg_card)
                .stroke(Stroke::new(1.0, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |f| {
                    f.horizontal_wrapped(|h| {
                        h.label(RichText::new(entry.kind.label()).strong().color(text_main));
                        h.label(RichText::new(format!("{} · {:.1} KB", entry.name, entry.size_bytes as f64 / 1024.0)).color(text_dim));
                        if h.button("Restore").clicked() {
                            action = HomeAction::RestoreRecovery {
                                kind: entry.kind,
                                name: entry.name.clone(),
                                path: entry.path.clone(),
                            };
                        }
                        if h.button("Discard").clicked() {
                            Self::remove_recovery_file(&entry.path);
                        }
                    });
                })
                .response);
            ui.add_space(8.0);
        }
        action
    }

    fn render_about(
        &mut self,
        ui: &mut Ui,
        bg_card: Color32,
        border_col: Color32,
        text_main: Color32,
        text_dim: Color32,
        accent_blue: Color32,
    ) {
        let glass = self.glass();
        ui.label(RichText::new("Licenses & Notice").size(22.0).strong().color(text_main));
        ui.add_space(12.0);
        glass.behind(ui, 10, None, |ui| egui::Frame::new()
            .fill(bg_card)
            .stroke(Stroke::new(1.0, border_col))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |f| {
                f.label(RichText::new(format!("Office Break v{APP_VERSION} — 100% Native Rust 3-in-1 Office Suite")).strong().color(text_main));
                f.label(RichText::new("Powered by WordCraft (v0.19.1), GridCraft (v0.20.0), and DeckCraft (v0.20.0) rendered natively via wgpu + egui 0.37.").color(text_dim));
                f.add_space(10.0);
                f.label(RichText::new("Bundled fonts are under the SIL Open Font License 1.1, except the URW Base 35 families (AGPL-3.0 with font exception). The full list and licence texts are below.").color(text_dim));
                f.add_space(12.0);
                f.horizontal_wrapped(|bh| {
                    if bh.add(egui::Button::new(RichText::new("View Terms & Open-Source Licenses").color(Color32::WHITE)).fill(Color32::from_rgb(38, 52, 84))).clicked() {
                        self.show_terms_review = true;
                    }
                    if bh.add(egui::Button::new(RichText::new("Join ArtCraft Community on Discord").color(Color32::WHITE)).fill(accent_blue)).clicked() {
                        android_saf_bridge::open_external_url("https://discord.gg/storytold");
                    }
                });
                f.add_space(12.0);
                self.render_license_files(f, text_main, text_dim);
            })
            .response);
    }

    /// Licence texts are copied out of the APK to `licenses/` at startup.
    fn render_license_files(&mut self, ui: &mut Ui, text_main: Color32, text_dim: Color32) {
        let dir = self.data_dir.join("licenses");
        let mut names: Vec<String> = fs::read_dir(&dir)
            .map(|entries| entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
            .unwrap_or_default();
        names.sort();
        ui.label(RichText::new("Full licence texts").strong().color(text_main));
        ui.horizontal_wrapped(|h| {
            for name in &names {
                if h.button(RichText::new(name.as_str()).color(text_main)).clicked() {
                    let text = fs::read_to_string(dir.join(name))
                        .unwrap_or_else(|err| format!("Could not read this file: {err}"));
                    self.license_view = Some((name.clone(), text));
                }
            }
        });
        if let Some((name, text)) = &self.license_view {
            ui.add_space(8.0);
            ui.label(RichText::new(name.as_str()).strong().color(text_main));
            ui.label(RichText::new(text.as_str()).size(11.5).color(text_dim));
        }
    }
}
