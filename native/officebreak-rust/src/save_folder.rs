#![cfg(target_os = "android")]

//! The folder the user picks for copies of saved documents, and its Molten Silica panels.

use android_activity::AndroidApp;
use egui::{Align2, Button, Color32, CornerRadius, Order, RichText, TextEdit, Ui, Vec2, vec2};

use crate::android_saf_bridge;
use crate::molten_silica::{self, SilicaPalette, SilicaTier};
use crate::storage;
use crate::unified_home::UnifiedHomeState;

/// Results reported by `writeToSaveFolder` in the Activity. Any other value is a failure.
const SAVED: i32 = 0;
const EXISTS: i32 = 1;

enum Stage {
    Writing,
    /// A file of this name is in the folder; the user has to choose.
    Exists,
    /// The user is typing another name.
    Renaming(String),
}

struct FolderCopy {
    req_id: u64,
    doc_id: String,
    name: String,
    bytes: Vec<u8>,
    /// Anything else the user must know about this save, added to the result message.
    note: String,
    stage: Stage,
}

enum Choice {
    Overwrite,
    SaveAs,
    UseName(String),
    Back,
    Cancel,
}

/// Copies on their way to the save folder.
#[derive(Default)]
pub struct FolderCopies {
    copies: Vec<FolderCopy>,
    last_req_id: u64,
}

fn folder_label() -> String {
    android_saf_bridge::save_folder_name().unwrap_or_else(|| "the save folder".into())
}

fn not_copied(name: &str, reason: &str) -> String {
    format!("\"{name}\" was NOT copied to {}: {reason} It is saved in My documents.", folder_label())
}

impl FolderCopies {
    /// Copies a document just saved to My documents into the chosen folder, if there is one.
    pub fn start(&mut self, home: &mut UnifiedHomeState, doc_id: &str, library_name: &str, bytes: Vec<u8>, note: String) {
        if android_saf_bridge::save_folder_name().is_none() {
            return;
        }
        let wanted = home.folder_file_name(doc_id).unwrap_or_else(|| library_name.to_string());
        let name = storage::renamed_copy(&wanted, &wanted).unwrap_or(wanted);
        // A newer save replaces one that is still waiting.
        self.copies.retain(|c| c.doc_id != doc_id);
        self.last_req_id += 1;
        self.copies.push(FolderCopy {
            req_id: self.last_req_id,
            doc_id: doc_id.to_string(),
            name,
            bytes,
            note,
            stage: Stage::Writing,
        });
        self.send(self.copies.len() - 1, false, home);
    }

    fn send(&mut self, index: usize, overwrite: bool, home: &mut UnifiedHomeState) {
        let copy = &mut self.copies[index];
        copy.stage = Stage::Writing;
        if let Err(err) = android_saf_bridge::write_to_save_folder(copy.req_id, &copy.name, &copy.bytes, overwrite) {
            let copy = self.copies.remove(index);
            home.status_banner = Some(not_copied(&copy.name, &format!("{err}.")) + &copy.note);
        }
    }

    /// Handles the Activity's answer. `detail` is the file name, or the reason for a failure.
    pub fn finished(&mut self, home: &mut UnifiedHomeState, req_id: u64, status: i32, detail: &str) {
        let Some(index) = self.copies.iter().position(|c| c.req_id == req_id) else { return };
        match status {
            EXISTS => self.copies[index].stage = Stage::Exists,
            SAVED => {
                let copy = self.copies.remove(index);
                home.set_folder_file_name(&copy.doc_id, detail);
                home.status_banner = Some(format!("Saved \"{detail}\" to My documents and {}.{}", folder_label(), copy.note));
            }
            _ => {
                let copy = self.copies.remove(index);
                home.status_banner = Some(not_copied(&copy.name, detail) + &copy.note);
            }
        }
    }

    fn waiting(&self) -> Option<usize> {
        self.copies.iter().position(|c| !matches!(c.stage, Stage::Writing))
    }

    /// True while a panel is waiting for the user.
    pub fn asking(&self) -> bool {
        self.waiting().is_some()
    }

    /// Android Back: leaves the name field, otherwise cancels.
    pub fn back(&mut self, home: &mut UnifiedHomeState) {
        match self.waiting() {
            Some(index) if matches!(self.copies[index].stage, Stage::Renaming(_)) => {
                self.copies[index].stage = Stage::Exists;
            }
            _ => self.cancel(home),
        }
    }

    /// Drops the copy the panel is asking about.
    fn cancel(&mut self, home: &mut UnifiedHomeState) {
        if let Some(index) = self.waiting() {
            let copy = self.copies.remove(index);
            home.status_banner = Some(not_copied(&copy.name, "you cancelled.") + &copy.note);
        }
    }

    /// Asks whether to overwrite the file in the folder or to save under another name.
    pub fn ui(&mut self, ctx: &egui::Context, home: &mut UnifiedHomeState, android_app: &AndroidApp) {
        let Some(index) = self.waiting() else { return };
        let tier = home.effective_silica_tier();
        let reduce_motion = home.options.reduce_motion;
        let copy = &mut self.copies[index];
        let mut choice = None;

        if let Stage::Renaming(typed) = &mut copy.stage {
            let extension = storage::split_name(&copy.name).1.map(|e| format!(".{e}")).unwrap_or_default();
            // Near the top, so the keyboard does not cover it.
            let place = (Align2::CENTER_TOP, vec2(0.0, 72.0));
            glass_panel(ctx, "ob_save_folder_name", place, tier, reduce_motion, |ui, pal| {
                heading(ui, pal, "Save as");
                ui.label(RichText::new("File name").size(12.5).color(pal.text_dim));
                ui.horizontal(|h| {
                    let width = (h.available_width() - 56.0).max(120.0);
                    let field = h.add(TextEdit::singleline(typed).desired_width(width));
                    if field.gained_focus() || field.clicked() {
                        android_app.show_soft_input(true);
                    }
                    h.label(RichText::new(&extension).color(pal.text_dim));
                });
                ui.add_space(12.0);
                let name = storage::renamed_copy(typed, &copy.name);
                ui.horizontal_wrapped(|h| {
                    if h.add_enabled(name.is_some(), primary("Save", pal)).clicked() {
                        choice = name.clone().map(Choice::UseName);
                    }
                    if h.add(plain("Back", pal.text_main)).clicked() {
                        choice = Some(Choice::Back);
                    }
                });
            });
        } else {
            let note = format!("\"{}\" is already in {}.", copy.name, folder_label());
            let place = (Align2::CENTER_CENTER, Vec2::ZERO);
            glass_panel(ctx, "ob_save_folder_exists", place, tier, reduce_motion, |ui, pal| {
                heading(ui, pal, "File already exists");
                ui.label(RichText::new(note).size(12.5).color(pal.text_dim));
                ui.add_space(12.0);
                ui.horizontal_wrapped(|h| {
                    if h.add(primary("Overwrite", pal)).clicked() {
                        choice = Some(Choice::Overwrite);
                    }
                    if h.add(plain("Save as…", pal.text_main)).clicked() {
                        choice = Some(Choice::SaveAs);
                    }
                    if h.add(plain("Cancel", pal.text_dim)).clicked() {
                        choice = Some(Choice::Cancel);
                    }
                });
            });
        }

        let Some(choice) = choice else { return };
        android_app.hide_soft_input(false);
        match choice {
            Choice::Overwrite => self.send(index, true, home),
            Choice::SaveAs => {
                let copy = &mut self.copies[index];
                let stem = storage::split_name(&copy.name).0.to_string();
                copy.stage = Stage::Renaming(stem);
            }
            Choice::UseName(name) => {
                self.copies[index].name = name;
                // Asks again if this name is taken too.
                self.send(index, false, home);
            }
            Choice::Back => self.copies[index].stage = Stage::Exists,
            Choice::Cancel => self.cancel(home),
        }
        ctx.request_repaint();
    }
}

pub enum IntroChoice {
    NotNow,
    Choose,
}

/// Shown once after the terms are accepted: asks for the folder to keep copies in.
pub fn intro_panel(ctx: &egui::Context, tier: SilicaTier, reduce_motion: bool) -> Option<IntroChoice> {
    let mut choice = None;
    let place = (Align2::CENTER_CENTER, Vec2::ZERO);
    glass_panel(ctx, "ob_save_folder_intro", place, tier, reduce_motion, |ui, pal| {
        heading(ui, pal, "Choose your save folder");
        ui.label(
            RichText::new("Allow Office Break to create and access files in a folder you pick. Each time you save, a copy goes there as well as to My documents.")
                .size(12.5)
                .color(pal.text_main),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("Android asks you to confirm. Pick or create a folder such as Documents/Office Break; the Download folder itself is not allowed. You can change this later in Settings.")
                .size(11.5)
                .color(pal.text_dim),
        );
        ui.add_space(12.0);
        ui.horizontal_wrapped(|h| {
            if h.add(primary("Choose folder", pal)).clicked() {
                choice = Some(IntroChoice::Choose);
            }
            if h.add(plain("Not now", pal.text_main)).clicked() {
                choice = Some(IntroChoice::NotNow);
            }
        });
    });
    choice
}

/// A Molten Silica glass panel above everything else.
fn glass_panel(
    ctx: &egui::Context,
    id: &'static str,
    (align, offset): (Align2, Vec2),
    tier: SilicaTier,
    reduce_motion: bool,
    add_contents: impl FnOnce(&mut Ui, SilicaPalette),
) {
    let pal = SilicaPalette::from_tier(tier);
    let motion = molten_silica::modal_motion(ctx, id, true, reduce_motion);
    let width = (ctx.content_rect().width() - 24.0).clamp(260.0, 400.0);
    egui::Window::new(id)
        .order(Order::Foreground)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .frame(pal.modal_frame(motion))
        .min_width(width.min(340.0))
        .max_width(width)
        .anchor(align, offset)
        .show(ctx, |ui| {
            UnifiedHomeState::apply_dark_hub_visuals(ui);
            if let Some(rect) = ui.ctx().memory(|m| m.area_rect(ui.layer_id().id)) {
                molten_silica::paint_glass_surface_effects(ui, rect, 16.0, tier, reduce_motion);
            }
            add_contents(ui, pal);
        });
}

fn heading(ui: &mut Ui, pal: SilicaPalette, title: &str) {
    ui.label(RichText::new(title).size(16.5).strong().color(pal.text_main));
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(8.0);
}

fn primary(label: &'static str, pal: SilicaPalette) -> Button<'static> {
    Button::new(RichText::new(label).strong().color(Color32::WHITE))
        .fill(pal.accent_blue)
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(0.0, 34.0))
}

fn plain(label: &'static str, color: Color32) -> Button<'static> {
    Button::new(RichText::new(label).color(color))
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(0.0, 34.0))
}
