#![cfg(target_os = "android")]

//! Molten Silica Glass Design System — Drop 1 (v3.5.2).
//!
//! Provides independent `SilicaMaterial` definitions, configurable quality tiers
//! (`Solid | Clear | Frost | Lens`), layered optical glass surfaces (internal sheen,
//! top/bottom specular bevels, touch-point local highlight, zero-dimming modal input blocker),
//! and `egui 0.37` motion physics (dialog entrance, button compression, sliding tab highlight,
//! ambient orb drift, and full Reduced Motion support).

use std::time::Duration;

use egui::{
    Color32, CornerRadius, Frame, Id, Margin, Order, Pos2, Rect, Response, Shadow, Stroke, Ui,
    pos2, vec2,
};
use serde::{Deserialize, Serialize};

/// Configurable Molten Silica rendering quality tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SilicaTier {
    /// Flat opaque fallback (minimum GPU load, zero translucency).
    Solid,
    /// Translucent glass fills, specular rims, soft shadows, and motion.
    Clear,
    /// Default tier: Clear + frosted glass elevation & richer optical layering.
    #[default]
    Frost,
    /// Maximum optical tier: Frost + enhanced refractive edge highlights & touch glow.
    Lens,
}

impl SilicaTier {
    pub fn is_solid(self) -> bool {
        matches!(self, Self::Solid)
    }

    /// Tiers whose surfaces are drawn by the glass shader.
    pub fn is_gpu(self) -> bool {
        matches!(self, Self::Frost | Self::Lens)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Clear => "Clear",
            Self::Frost => "Frost",
            Self::Lens => "Lens",
        }
    }
}

/// Independent optical material parameters (separated from modal presence and background dimming).
#[derive(Debug, Clone, Copy)]
pub struct SilicaMaterial {
    pub tint: [f32; 4],
    pub blur_radius: f32,
    pub refraction: f32,
    pub edge_strength: f32,
    pub highlight_strength: f32,
    pub opacity: f32,
    /// Lowest alpha of the body. Dialogs use 1.0, so page text never shows through them.
    pub min_alpha: f32,
    pub corner_radius: u8,
}

impl SilicaMaterial {
    pub fn modal(tier: SilicaTier) -> Self {
        match tier {
            SilicaTier::Solid => Self {
                tint: [17.0 / 255.0, 24.0 / 255.0, 39.0 / 255.0, 1.0],
                blur_radius: 0.0,
                refraction: 0.0,
                edge_strength: 0.12,
                highlight_strength: 0.0,
                opacity: 1.0,
                min_alpha: 1.0,
                corner_radius: 16,
            },
            SilicaTier::Clear => Self {
                tint: [16.0 / 255.0, 26.0 / 255.0, 50.0 / 255.0, 0.72],
                blur_radius: 0.0,
                refraction: 0.0,
                edge_strength: 0.24,
                highlight_strength: 0.16,
                opacity: 1.0,
                min_alpha: 1.0,
                corner_radius: 16,
            },
            SilicaTier::Frost => Self {
                tint: [16.0 / 255.0, 26.0 / 255.0, 50.0 / 255.0, 0.70],
                blur_radius: 12.0,
                refraction: 1.5,
                edge_strength: 0.30,
                highlight_strength: 0.20,
                opacity: 1.0,
                min_alpha: 1.0,
                corner_radius: 16,
            },
            SilicaTier::Lens => Self {
                tint: [18.0 / 255.0, 30.0 / 255.0, 58.0 / 255.0, 0.66],
                blur_radius: 14.0,
                refraction: 3.0,
                edge_strength: 0.36,
                highlight_strength: 0.25,
                opacity: 1.0,
                min_alpha: 1.0,
                corner_radius: 16,
            },
        }
    }

    pub fn card(tier: SilicaTier) -> Self {
        match tier {
            SilicaTier::Solid => Self {
                tint: [21.0 / 255.0, 30.0 / 255.0, 52.0 / 255.0, 1.0],
                blur_radius: 0.0,
                refraction: 0.0,
                edge_strength: 0.10,
                highlight_strength: 0.0,
                opacity: 1.0,
                min_alpha: 0.0,
                corner_radius: 12,
            },
            SilicaTier::Clear => Self {
                tint: [24.0 / 255.0, 38.0 / 255.0, 70.0 / 255.0, 0.60],
                blur_radius: 0.0,
                refraction: 0.0,
                edge_strength: 0.22,
                highlight_strength: 0.14,
                opacity: 1.0,
                min_alpha: 0.0,
                corner_radius: 12,
            },
            _ => Self {
                tint: [30.0 / 255.0, 44.0 / 255.0, 76.0 / 255.0, 0.55],
                blur_radius: 8.0,
                refraction: if tier == SilicaTier::Lens { 3.0 } else { 1.5 },
                edge_strength: if tier == SilicaTier::Lens { 0.44 } else { 0.34 },
                highlight_strength: if tier == SilicaTier::Lens { 0.30 } else { 0.22 },
                opacity: 1.0,
                min_alpha: 0.0,
                corner_radius: 12,
            },
        }
    }

    pub fn fill_color(self, presence: f32) -> Color32 {
        let r = (self.tint[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.tint[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.tint[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (self.tint[3] * self.opacity * presence.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    pub fn border_color(self, edge_light: f32) -> Color32 {
        let a = ((self.edge_strength * edge_light.clamp(0.2, 1.2) * 255.0).min(130.0)) as u8;
        Color32::from_rgba_unmultiplied(180, 212, 255, a)
    }
}

/// Draws widgets as Molten Silica glass on the shader tiers, and exactly as given on the others.
#[derive(Debug, Clone, Copy)]
pub struct Glass {
    pub tier: SilicaTier,
    pub reduce_motion: bool,
}

/// The one highlight shared by a group of choices. It flows to whichever choice is selected.
pub struct GlassTrack {
    slot: egui::layers::ShapeIdx,
    target: Option<(Rect, Color32)>,
}

impl GlassTrack {
    pub fn select(&mut self, rect: Rect, tint: Color32) {
        self.target = Some((rect, tint));
    }
}

/// Where a highlight is right now, relative to the panel it lives in so scrolling carries it along.
#[derive(Clone, Copy)]
struct FlowState {
    rect: Rect,
    tint: [f32; 3],
    last_pass: u64,
}

/// Moves `current` towards `target`. The edge in front travels faster than the one behind, so
/// the glass stretches like liquid on the way and settles into shape when it arrives.
fn flow_rect(current: Rect, target: Rect, dt: f32) -> Rect {
    let (front, back) = (1.0 - (-24.0 * dt).exp(), 1.0 - (-12.0 * dt).exp());
    let low = |c: f32, t: f32| c + (t - c) * if t < c { front } else { back };
    let high = |c: f32, t: f32| c + (t - c) * if t > c { front } else { back };
    Rect::from_min_max(
        pos2(low(current.min.x, target.min.x), low(current.min.y, target.min.y)),
        pos2(high(current.max.x, target.max.x), high(current.max.y, target.max.y)),
    )
}

/// Thins a stretched highlight across its direction of travel, as if its volume stayed the same.
fn flow_squash(rect: Rect, target: Rect) -> Rect {
    let thin = |len: f32, rest: f32| ((len / rest.max(1.0) - 1.0) * 0.06).clamp(0.0, 0.16);
    let x = rect.width() * thin(rect.height(), target.height()) * 0.5;
    let y = rect.height() * thin(rect.width(), target.width()) * 0.5;
    rect.shrink2(vec2(x, y))
}

impl Glass {
    /// Starts a highlight track. Call it before drawing the choices, so the glass lies under them.
    pub fn track(self, ui: &Ui) -> GlassTrack {
        GlassTrack { slot: ui.painter().add(egui::Shape::Noop), target: None }
    }

    /// Adds one button of a group. The selected one gets the shared highlight instead of its own fill.
    pub fn choice(
        self,
        ui: &mut Ui,
        track: &mut GlassTrack,
        button: egui::Button<'_>,
        corner_radius: u8,
        selected: bool,
        fill: Color32,
    ) -> Response {
        if !selected || !self.tier.is_gpu() {
            return self.button(ui, button, corner_radius, Some(fill));
        }
        let button = button.corner_radius(CornerRadius::same(corner_radius));
        let resp = ui.add(button.fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
        paint_button_press_feedback(ui, &resp, corner_radius, self.tier, self.reduce_motion);
        track.select(resp.rect, fill);
        resp
    }

    /// Draws the track's highlight, on its way to the selected choice. Use the `ui` that made the track.
    pub fn flow(self, ui: &Ui, id: Id, track: GlassTrack, corner_radius: u8) {
        let ctx = ui.ctx();
        let Some((rect, tint)) = track.target.filter(|_| self.tier.is_gpu()) else { return };
        let origin = ui.min_rect().min.to_vec2();
        let target = rect.translate(-origin);
        let goal = [tint.r() as f32, tint.g() as f32, tint.b() as f32];
        let pass = ctx.cumulative_pass_nr();

        let mut state = ctx
            .data(|d| d.get_temp::<FlowState>(id))
            // A highlight that was off screen appears in place instead of flying in.
            .filter(|s| !self.reduce_motion && pass.saturating_sub(s.last_pass) <= 2)
            .unwrap_or(FlowState { rect: target, tint: goal, last_pass: pass });
        let dt = ctx.input(|i| i.stable_dt).min(1.0 / 30.0);
        state.rect = flow_rect(state.rect, target, dt);
        for (c, g) in state.tint.iter_mut().zip(goal) {
            *c += (g - *c) * (1.0 - (-14.0 * dt).exp());
        }
        let left = (state.rect.min - target.min).abs().max_elem().max((state.rect.max - target.max).abs().max_elem());
        let tint_left = state.tint.iter().zip(goal).fold(0.0_f32, |m, (c, g)| m.max((c - g).abs()));
        if left < 0.3 && tint_left < 1.0 {
            state.rect = target;
            state.tint = goal;
        } else {
            ctx.request_repaint();
        }
        state.last_pass = pass;
        ctx.data_mut(|d| d.insert_temp(id, state));

        let [r, g, b] = state.tint.map(|c| c.round() as u8);
        let shape = flow_squash(state.rect, target).translate(origin);
        self.fill_slot(ui, track.slot, shape, corner_radius, Some(Color32::from_rgb(r, g, b)));
    }

    /// Paints a dialog's glass body and gives its plain buttons and checkboxes a visible glass edge.
    pub fn dialog(self, ui: &mut Ui) {
        if let Some(rect) = ui.ctx().memory(|m| m.area_rect(ui.layer_id().id)) {
            paint_glass_surface_effects(ui, rect, 16.0, self.tier, self.reduce_motion);
        }
        self.widget_visuals(ui);
    }

    /// Glass colours for ordinary egui buttons, checkboxes and text fields.
    pub fn widget_visuals(self, ui: &mut Ui) {
        // An open editor changes the shared spacing, which pushed Home's last rows off screen.
        *ui.spacing_mut() = egui::style::Spacing::default();
        if !self.tier.is_gpu() {
            return;
        }
        let light = |a| Color32::from_rgba_unmultiplied(148, 184, 255, a);
        let vis = ui.visuals_mut();
        vis.extreme_bg_color = light(20);
        for (w, fill) in [(&mut vis.widgets.inactive, 28), (&mut vis.widgets.hovered, 46), (&mut vis.widgets.active, 64)] {
            w.bg_fill = light(fill + 14);
            w.weak_bg_fill = light(fill);
            w.bg_stroke = Stroke::new(1.0, light(80));
        }
    }

    /// A small bar floating over an editor.
    pub fn floating_bar(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
        let frame = SilicaPalette::from_tier(self.tier).floating_bar_frame();
        if !self.tier.is_gpu() {
            frame.show(ui, add_contents);
            return;
        }
        self.widget_visuals(ui);
        let slot = ui.painter().add(egui::Shape::Noop);
        let resp = frame.fill(Color32::TRANSPARENT).stroke(Stroke::NONE).show(ui, add_contents).response;
        let mut mat = SilicaMaterial::modal(self.tier);
        mat.corner_radius = 14;
        if let Some(cb) = crate::molten_gpu::molten_gpu_surface(ui, resp.rect, mat, GlassMotion::default(), self.tier, self.reduce_motion) {
            ui.painter().set(slot, cb);
        }
    }

    /// Paints one glass slab under whatever is drawn next on `ui`.
    pub fn slab(self, ui: &Ui, rect: Rect, corner_radius: u8, tint: Option<Color32>) {
        if let Some(cb) = self.surface(ui, rect, corner_radius, tint) {
            ui.painter().add(cb);
        }
    }

    /// Puts glass in a shape slot reserved earlier with `Shape::Noop`.
    pub fn fill_slot(self, ui: &Ui, slot: egui::layers::ShapeIdx, rect: Rect, corner_radius: u8, tint: Option<Color32>) {
        if let Some(cb) = self.surface(ui, rect, corner_radius, tint) {
            ui.painter().set(slot, cb);
        }
    }

    /// Runs `add` and slides glass in behind the area it used. `add` must not paint its own fill.
    pub fn behind(
        self,
        ui: &mut Ui,
        corner_radius: u8,
        tint: Option<Color32>,
        add: impl FnOnce(&mut Ui) -> Response,
    ) -> Response {
        let slot = ui.painter().add(egui::Shape::Noop);
        let resp = add(ui);
        self.fill_slot(ui, slot, resp.rect, corner_radius, tint);
        resp
    }

    /// Fill for small badges and tags that sit on a glass card.
    pub fn chip_fill(self) -> Color32 {
        if self.tier.is_gpu() {
            Color32::from_rgba_unmultiplied(148, 184, 255, 34)
        } else {
            Color32::from_rgb(30, 41, 59)
        }
    }

    /// Adds a button. `fill` is the flat colour, and also tints the glass.
    pub fn button(self, ui: &mut Ui, button: egui::Button<'_>, corner_radius: u8, fill: Option<Color32>) -> Response {
        let button = button.corner_radius(CornerRadius::same(corner_radius));
        if !self.tier.is_gpu() {
            return ui.add(match fill {
                Some(fill) => button.fill(fill),
                None => button,
            });
        }
        let resp = self.behind(ui, corner_radius, fill, |ui| {
            ui.add(button.fill(Color32::TRANSPARENT).stroke(Stroke::NONE))
        });
        paint_button_press_feedback(ui, &resp, corner_radius, self.tier, self.reduce_motion);
        resp
    }

    fn surface(self, ui: &Ui, rect: Rect, corner_radius: u8, tint: Option<Color32>) -> Option<egui::PaintCallback> {
        let mut mat = SilicaMaterial::card(self.tier);
        mat.corner_radius = corner_radius;
        if let Some(c) = tint {
            mat.tint = [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 0.78];
        }
        crate::molten_gpu::molten_gpu_surface(ui, rect, mat, GlassMotion::default(), self.tier, self.reduce_motion)
    }
}

/// Animated optical motion state for modals and floating surfaces.
#[derive(Debug, Clone, Copy)]
pub struct GlassMotion {
    pub progress: f32,
    pub scale: f32,
    pub opacity: f32,
    pub edge_light: f32,
}

impl Default for GlassMotion {
    fn default() -> Self {
        Self {
            progress: 1.0,
            scale: 1.0,
            opacity: 1.0,
            edge_light: 1.0,
        }
    }
}

/// Computes smooth cubic ease-out entrance motion for a dialog (220 ms).
pub fn modal_motion(ctx: &egui::Context, id_salt: &str, open: bool, reduce_motion: bool) -> GlassMotion {
    if reduce_motion {
        return GlassMotion {
            progress: if open { 1.0 } else { 0.0 },
            scale: 1.0,
            opacity: if open { 1.0 } else { 0.0 },
            edge_light: 1.0,
        };
    }
    let raw = ctx.animate_bool_with_time(Id::unique(id_salt), open, 0.22);
    // Cubic ease-out for restrained spring-like settlement without bounce
    let eased = 1.0 - (1.0 - raw).powi(3);
    GlassMotion {
        progress: eased,
        scale: 0.95 + 0.05 * eased,
        opacity: eased.clamp(0.0, 1.0),
        edge_light: 0.40 + 0.60 * eased,
    }
}

/// Molten Silica theme tokens derived from the active [`SilicaTier`].
#[derive(Clone, Copy)]
pub struct SilicaPalette {
    pub tier: SilicaTier,
    pub glass: bool,
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_topbar: Color32,
    pub bg_card: Color32,
    pub bg_modal: Color32,
    pub border_subtle: Color32,
    pub border_glass: Color32,
    pub text_main: Color32,
    pub text_dim: Color32,
    pub accent_blue: Color32,
}

impl SilicaPalette {
    pub fn from_tier(tier: SilicaTier) -> Self {
        if tier.is_solid() {
            Self {
                tier,
                glass: false,
                bg_canvas: Color32::from_rgb(10, 15, 28),
                bg_sidebar: Color32::from_rgb(15, 22, 39),
                bg_topbar: Color32::from_rgb(10, 15, 28),
                bg_card: Color32::from_rgb(21, 30, 52),
                bg_modal: Color32::from_rgb(17, 24, 39),
                border_subtle: Color32::from_rgb(36, 48, 76),
                border_glass: Color32::from_rgb(51, 65, 95),
                text_main: Color32::from_rgb(241, 245, 249),
                text_dim: Color32::from_rgb(148, 163, 184),
                accent_blue: Color32::from_rgb(59, 130, 246),
            }
        } else {
            let modal_mat = SilicaMaterial::modal(tier);
            let card_mat = SilicaMaterial::card(tier);
            Self {
                tier,
                glass: true,
                bg_canvas: Color32::from_rgb(7, 11, 22),
                bg_sidebar: Color32::from_rgba_unmultiplied(14, 21, 40, 186),
                bg_topbar: Color32::from_rgba_unmultiplied(10, 16, 32, 214),
                bg_card: card_mat.fill_color(1.0),
                bg_modal: modal_mat.fill_color(1.0),
                border_subtle: Color32::from_rgba_unmultiplied(148, 184, 255, 36),
                border_glass: modal_mat.border_color(1.0),
                text_main: Color32::from_rgb(244, 247, 252),
                text_dim: Color32::from_rgb(156, 172, 198),
                accent_blue: Color32::from_rgb(59, 130, 246),
            }
        }
    }

    pub fn modal_frame(self, motion: GlassMotion) -> Frame {
        let mat = SilicaMaterial::modal(self.tier);
        let shadow = if self.glass {
            let a = (135.0 * motion.opacity).round() as u8;
            Shadow {
                offset: [0, 12],
                blur: 28,
                spread: 2,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, a),
            }
        } else {
            Shadow::NONE
        };
        Frame::NONE
            .fill(if matches!(self.tier, SilicaTier::Frost | SilicaTier::Lens) {
                Color32::from_rgba_unmultiplied(12, 20, 38, (48.0 * motion.opacity).round() as u8)
            } else {
                mat.fill_color(motion.opacity.max(0.25))
            })
            .stroke(if self.tier.is_gpu() {
                Stroke::NONE // the shader draws the rim
            } else {
                Stroke::new(1.0, mat.border_color(motion.edge_light))
            })
            .corner_radius(CornerRadius::same(mat.corner_radius))
            .inner_margin(Margin::same(18))
            .shadow(shadow)
    }

    pub fn floating_bar_frame(self) -> Frame {
        let shadow = if self.glass {
            Shadow {
                offset: [0, 8],
                blur: 18,
                spread: 1,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 130),
            }
        } else {
            Shadow::NONE
        };
        Frame::NONE
            .fill(self.bg_modal)
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(120, 180, 255, 110),
            ))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(10, 7))
            .shadow(shadow)
    }

    pub fn tab_pill_fill(self, active: bool, accent: Color32) -> Color32 {
        if !self.glass {
            return if active {
                Color32::from_rgb(23, 37, 84)
            } else {
                Color32::from_rgb(20, 28, 48)
            };
        }
        if active {
            Color32::from_rgba_unmultiplied(
                (accent.r() as u16 / 3 + 14) as u8,
                (accent.g() as u16 / 3 + 20) as u8,
                (accent.b() as u16 / 3 + 38) as u8,
                195,
            )
        } else {
            Color32::from_rgba_unmultiplied(24, 35, 62, 145)
        }
    }
}

/// The backdrop stops drifting this long after the last touch or key, to save battery.
const AMBIENT_ACTIVE_SECONDS: f64 = 6.0;

#[derive(Clone, Copy)]
struct AmbientClock {
    phase: f64,
    last_input: f64,
    last_frame: f64,
}

thread_local! {
    static AMBIENT_CLOCK: std::cell::Cell<Option<AmbientClock>> = const { std::cell::Cell::new(None) };
}

/// Advances the animation only while the user has been active recently. The
/// accumulated phase means the orbs resume where they stopped.
fn ambient_phase(ctx: &egui::Context) -> f32 {
    let (now, active) = ctx.input(|i| (i.time, !i.events.is_empty() || i.pointer.any_down()));
    AMBIENT_CLOCK.with(|cell| {
        let mut clock = cell.get().unwrap_or(AmbientClock { phase: 0.0, last_input: now, last_frame: now });
        if active {
            clock.last_input = now;
        }
        if now - clock.last_input < AMBIENT_ACTIVE_SECONDS {
            clock.phase += (now - clock.last_frame).clamp(0.0, 0.1);
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        clock.last_frame = now;
        cell.set(Some(clock));
        clock.phase as f32
    })
}

/// The backdrop's current animation phase, read without advancing it or asking for a repaint.
pub fn glass_phase() -> f32 {
    AMBIENT_CLOCK.with(|cell| cell.get().map_or(0.0, |clock| clock.phase as f32))
}

/// Paints slowly drifting Molten Silica ambient light orbs behind translucent Home surfaces.
/// Respects both `Solid` tier and `reduce_motion` (zero idle repaints when either is active).
pub fn paint_ambient_backdrop(ctx: &egui::Context, tier: SilicaTier, reduce_motion: bool) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    if tier.is_solid() {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(10, 15, 28));
        return;
    }

    let t = if reduce_motion { 0.0 } else { ambient_phase(ctx) };

    painter.rect_filled(rect, 0.0, Color32::from_rgb(7, 11, 22));

    let w = rect.width().max(320.0);
    let h = rect.height().max(320.0);

    let c1 = pos2(
        rect.left() + w * (0.14 + 0.045 * (t * 0.23).sin()),
        rect.top() + h * (0.16 + 0.04 * (t * 0.19).cos()),
    );
    paint_radial_orb(&painter, c1, w * (0.34 + 0.025 * (t * 0.31).sin()), (37, 99, 235), 24);

    let c2 = pos2(
        rect.left() + w * (0.78 + 0.05 * (t * 0.17 + 1.2).cos()),
        rect.top() + h * (0.15 + 0.045 * (t * 0.21 + 0.6).sin()),
    );
    paint_radial_orb(&painter, c2, w * (0.28 + 0.02 * (t * 0.27).cos()), (14, 165, 233), 16);

    let c3 = pos2(
        rect.left() + w * (0.83 + 0.04 * (t * 0.15 + 2.4).sin()),
        rect.top() + h * (0.85 + 0.04 * (t * 0.20 + 1.1).cos()),
    );
    paint_radial_orb(&painter, c3, w * (0.36 + 0.03 * (t * 0.24 + 0.8).sin()), (124, 58, 237), 18);

    let c4 = pos2(
        rect.left() + w * (0.54 + 0.06 * (t * 0.18 + 3.1).cos()),
        rect.top() + h * (0.90 + 0.03 * (t * 0.26).sin()),
    );
    paint_radial_orb(&painter, c4, w * (0.25 + 0.02 * (t * 0.33).cos()), (249, 115, 22), 12);
}

fn paint_radial_orb(
    painter: &egui::Painter,
    center: Pos2,
    max_radius: f32,
    rgb: (u8, u8, u8),
    peak_alpha: u8,
) {
    // 24 smooth overlapping rings with quadratic falloff produce a seamless Gaussian-like glow
    // with zero visible concentric banding rings.
    const STEPS: usize = 24;
    let total_alpha = (peak_alpha as f32) * 1.45;
    for i in (0..STEPS).rev() {
        let t = (i + 1) as f32 / STEPS as f32;
        let radius = max_radius * t;
        let weight = (1.0 - t).powi(2) + 0.08;
        let alpha = ((total_alpha / STEPS as f32) * weight * 2.2).clamp(1.0, 12.0).round() as u8;
        painter.circle_filled(
            center,
            radius,
            Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha),
        );
    }
}

/// Paints layered optical glass reflections (top specular bevel, soft internal upper sheen,
/// bottom bounce rim) on a surface rect, or the full glass shader on the `Frost` and `Lens` tiers.
pub fn paint_glass_surface_effects(
    ui: &Ui,
    rect: Rect,
    corner_radius: f32,
    tier: SilicaTier,
    reduce_motion: bool,
) {
    if tier.is_solid() || rect.width() < 24.0 || rect.height() < 16.0 {
        return;
    }
    if tier.is_gpu() {
        // The shader draws its own sheen, rims and touch glow.
        let mut mat = SilicaMaterial::modal(tier);
        mat.corner_radius = corner_radius.round().clamp(4.0, 32.0) as u8;
        if let Some(cb) = crate::molten_gpu::molten_gpu_surface(ui, rect, mat, GlassMotion::default(), tier, reduce_motion) {
            ui.painter().add(cb);
        }
        return;
    }
    let inset = corner_radius.clamp(6.0, 18.0);
    let painter = ui.painter();

    // 1. Soft upper internal optical sheen (top 28% band, subtle glass thickness)
    let sheen_h = (rect.height() * 0.28).clamp(8.0, 44.0);
    let sheen_rect = Rect::from_min_size(
        pos2(rect.left() + 1.0, rect.top() + 1.0),
        vec2((rect.width() - 2.0).max(0.0), sheen_h),
    );
    painter.rect_filled(
        sheen_rect,
        CornerRadius {
            nw: corner_radius as u8,
            ne: corner_radius as u8,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(255, 255, 255, 9),
    );

    // 2. Top specular bevel rim (+ subtle traveling glint when motion is enabled)
    paint_specular_top_rim(ui, rect, inset, false, reduce_motion);

    // 3. Lower-edge subtle cool bounce reflection
    let by = rect.bottom() - 1.0;
    if rect.width() > inset * 2.0 + 8.0 {
        painter.line_segment(
            [pos2(rect.left() + inset, by), pos2(rect.right() - inset, by)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(147, 197, 253, 24)),
        );
    }
}

/// Paints a 1px specular glass highlight with an optional traveling light glint along the top rim.
pub fn paint_specular_top_rim(
    ui: &Ui,
    rect: Rect,
    inset: f32,
    reduce_glass: bool,
    reduce_motion: bool,
) {
    if reduce_glass || rect.width() < inset * 2.0 + 12.0 {
        return;
    }
    let y = rect.top() + 0.9;
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    let span = x1 - x0;

    ui.painter().line_segment(
        [pos2(x0, y), pos2(x1, y)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 48)),
    );

    if reduce_motion {
        return;
    }

    let t = ui.ctx().input(|i| i.time) as f32;
    let phase = (t * 0.18).fract();
    if phase < 0.42 {
        let u = phase / 0.42;
        let glint_w = (span * 0.25).max(18.0);
        let gx0 = (x0 + (span - glint_w) * u).max(x0);
        let gx1 = (gx0 + glint_w).min(x1);
        let fade = (u * std::f32::consts::PI).sin();
        let alpha = (90.0 * fade) as u8;
        ui.painter().line_segment(
            [pos2(gx0, y), pos2(gx1, y)],
            Stroke::new(1.3, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        );
    }
}

/// Animated button press compression & local touch glow (zero action delay).
pub fn paint_button_press_feedback(
    ui: &Ui,
    resp: &Response,
    corner_radius: u8,
    tier: SilicaTier,
    reduce_motion: bool,
) {
    if tier.is_solid() {
        return;
    }
    let pressed = resp.is_pointer_button_down_on();
    let t = if reduce_motion {
        if pressed { 1.0 } else { 0.0 }
    } else {
        ui.ctx()
            .animate_bool_with_time(resp.id.with("ob_silica_press"), pressed, 0.11)
    };
    if t <= 0.01 {
        return;
    }
    let shrink = 1.2 * t;
    let inner = resp.rect.shrink(shrink);
    let alpha = (34.0 * t).round() as u8;
    ui.painter().rect_stroke(
        inner,
        CornerRadius::same(corner_radius),
        Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        egui::StrokeKind::Inside,
    );
}

/// Smoothly glides a luminous glass highlight indicator toward the active tab's rect (200 ms).
pub fn paint_sliding_tab_highlight(
    ui: &Ui,
    active_rect: Rect,
    accent: Color32,
    tier: SilicaTier,
    reduce_motion: bool,
) {
    if tier.is_solid() {
        return;
    }
    let (x, w) = if reduce_motion {
        (active_rect.left(), active_rect.width())
    } else {
        let ax = ui.ctx().animate_value_with_time(
            Id::unique("ob_silica_tab_x"),
            active_rect.left(),
            0.20,
        );
        let aw = ui.ctx().animate_value_with_time(
            Id::unique("ob_silica_tab_w"),
            active_rect.width(),
            0.20,
        );
        (ax, aw)
    };
    let glide_rect = Rect::from_min_size(pos2(x, active_rect.top()), vec2(w.max(24.0), active_rect.height()));
    let y = glide_rect.bottom() - 1.2;
    ui.painter().line_segment(
        [pos2(glide_rect.left() + 10.0, y), pos2(glide_rect.right() - 10.0, y)],
        Stroke::new(
            2.0,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210),
        ),
    );
    paint_specular_top_rim(ui, glide_rect, 10.0, false, reduce_motion);
}

/// Blocks pointer interaction behind open modals WITHOUT darkening the background by default.
///
/// Only paints a subtle dim overlay if the user explicitly enabled `dim_backdrop` in Settings.
pub fn render_modal_blocker(
    ctx: &egui::Context,
    modal_open: bool,
    dim_backdrop: bool,
    tier: SilicaTier,
    reduce_motion: bool,
) {
    let rect = ctx.content_rect();
    if modal_open {
        egui::Area::new(Id::unique("ob_molten_modal_blocker"))
            .fixed_pos(rect.min)
            .order(Order::Middle)
            .interactable(true)
            .show(ctx, |ui| {
                ui.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
            });
    }

    if !dim_backdrop {
        return;
    }

    let progress = if tier.is_solid() || reduce_motion {
        if modal_open { 1.0 } else { 0.0 }
    } else {
        ctx.animate_bool_with_time(Id::unique("ob_molten_scrim_anim"), modal_open, 0.18)
    };
    if progress <= 0.01 {
        return;
    }
    let alpha = (90.0 * progress).round() as u8;
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Middle,
        Id::unique("ob_molten_modal_scrim"),
    ));
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 7, 16, alpha));
}

/// Procedurally renders the native vector/shader-style "Office Break — with Molten Silica"
/// launch face at full native display resolution (0 static bitmaps, 120Hz animated glow & shimmer).
/// Returns `true` while visible, `false` once faded out or tapped to skip.
pub fn render_launch_face(ctx: &egui::Context, elapsed: f32, reduce_motion: bool) -> bool {
    let total_dur = if reduce_motion { 1.05 } else { 1.85 };
    if elapsed >= total_dur {
        return false;
    }

    let fade_in = (elapsed / 0.34).clamp(0.0, 1.0);
    let fade_in_eased = fade_in * fade_in * (3.0 - 2.0 * fade_in);
    let fade_out_start = total_dur - 0.40;
    let fade_out = if elapsed > fade_out_start {
        1.0 - ((elapsed - fade_out_start) / 0.40).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let fade_out_eased = fade_out * fade_out * (3.0 - 2.0 * fade_out);
    let master_alpha = (fade_in_eased * fade_out_eased).clamp(0.0, 1.0);

    let rect = ctx.content_rect();
    let mut dismissed = false;

    egui::Area::new(Id::unique("ob_launch_face_overlay"))
        .order(egui::Order::Tooltip)
        .fixed_pos(rect.min)
        .interactable(true)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(rect, egui::Sense::click());
            if elapsed > 0.25 && resp.clicked() {
                dismissed = true;
            }
            let painter = ui.painter();

            // 1. Deep navy backdrop matching Android cold-start windowBackground (#0D1324)
            let bg = Color32::from_rgba_unmultiplied(13, 19, 36, (255.0 * master_alpha).round() as u8);
            painter.rect_filled(rect, 0.0, bg);

            let min_dim = rect.width().min(rect.height()).max(260.0);
            let breathe = if reduce_motion { 1.0 } else { 0.92 + 0.08 * (elapsed * 3.2).sin() };

            // 2. Soft multi-ring radial ambient lighting (cobalt behind title + warm amber bottom-right)
            let paint_soft_orb = |center: egui::Pos2, radius: f32, rgb: (u8, u8, u8), peak_a: f32| {
                let steps = 18;
                for i in (1..=steps).rev() {
                    let t = i as f32 / steps as f32;
                    let falloff = (1.0 - t).powf(2.2);
                    let a = (peak_a * falloff * master_alpha).round().clamp(0.0, 255.0) as u8;
                    if a > 0 {
                        painter.circle_filled(
                            center,
                            radius * t,
                            Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, a),
                        );
                    }
                }
            };
            paint_soft_orb(
                egui::pos2(rect.center().x - rect.width() * 0.06, rect.center().y - rect.height() * 0.05),
                min_dim * 0.62,
                (32, 92, 220),
                32.0 * breathe,
            );
            paint_soft_orb(
                egui::pos2(rect.center().x + rect.width() * 0.24, rect.center().y + rect.height() * 0.28),
                min_dim * 0.52,
                (217, 119, 6),
                26.0 * breathe,
            );

            // 3. Hero Title: "Office Break" (Nunito-Bold rounded lettering + multi-pass neon cyan glow)
            let rise = (1.0 - fade_in_eased) * 10.0;
            let title_size = (rect.width() * 0.112).clamp(36.0, 88.0);
            let title_font = egui::FontId::new(title_size, egui::FontFamily::Name("ob_launch_rounded".into()));
            let title_center = egui::pos2(rect.center().x - title_size * 0.12, rect.center().y - rect.height() * 0.04 + rise);

            let galley_measure = painter.layout_no_wrap("Office Break".into(), title_font.clone(), Color32::WHITE);
            let title_pos = egui::pos2(
                title_center.x - galley_measure.size().x * 0.5,
                title_center.y - galley_measure.size().y * 0.5,
            );
            let title_rect = egui::Rect::from_min_size(title_pos, galley_measure.size());

            // Outer royal-blue bloom
            let r_outer = title_size * 0.075;
            let outer_col = Color32::from_rgba_unmultiplied(37, 99, 235, (28.0 * master_alpha * breathe).round() as u8);
            for k in 0..8 {
                let ang = k as f32 * std::f32::consts::TAU / 8.0;
                let off = vec2(ang.cos() * r_outer, ang.sin() * r_outer);
                painter.text(title_pos + off, egui::Align2::LEFT_TOP, "Office Break", title_font.clone(), outer_col);
            }
            // Inner sky-cyan glow
            let r_inner = title_size * 0.032;
            let inner_col = Color32::from_rgba_unmultiplied(56, 189, 248, (54.0 * master_alpha * breathe).round() as u8);
            for k in 0..8 {
                let ang = k as f32 * std::f32::consts::TAU / 8.0;
                let off = vec2(ang.cos() * r_inner, ang.sin() * r_inner);
                painter.text(title_pos + off, egui::Align2::LEFT_TOP, "Office Break", title_font.clone(), inner_col);
            }
            // Crisp glowing cyan core
            let core_col = Color32::from_rgba_unmultiplied(72, 198, 255, (255.0 * master_alpha).round() as u8);
            painter.text(title_pos, egui::Align2::LEFT_TOP, "Office Break", title_font, core_col);

            // 4. Custom Vector Android Mascot peeking over the top-right of 'k'
            let ms_scale = title_size * 0.0155;
            let pivot = egui::pos2(title_rect.right() + title_size * 0.05, title_rect.top() + title_size * 0.25);
            let rot = 0.32_f32; // ~18 deg playful peek
            let (sr, cr) = rot.sin_cos();
            let xform = |lx: f32, ly: f32| -> egui::Pos2 {
                let sx = lx * ms_scale;
                let sy = ly * ms_scale;
                egui::pos2(pivot.x + sx * cr - sy * sr, pivot.y + sx * sr + sy * cr)
            };

            // Soft cyan halo behind mascot
            painter.circle_filled(
                xform(0.0, 2.0),
                24.0 * ms_scale,
                Color32::from_rgba_unmultiplied(56, 189, 248, (34.0 * master_alpha * breathe).round() as u8),
            );
            // Antennae
            let ant_stroke = Stroke::new((2.6 * ms_scale).max(1.5), core_col);
            painter.line_segment([xform(-6.5, -10.5), xform(-10.5, -18.0)], ant_stroke);
            painter.line_segment([xform(6.5, -10.5), xform(10.5, -18.0)], ant_stroke);
            // Dome head (semi-circle polygon)
            let mut dome: Vec<egui::Pos2> = Vec::with_capacity(18);
            for i in 0..=16 {
                let a = std::f32::consts::PI + (i as f32 / 16.0) * std::f32::consts::PI;
                dome.push(xform(a.cos() * 13.5, -1.0 + a.sin() * 12.0));
            }
            painter.add(egui::Shape::convex_polygon(dome, core_col, Stroke::NONE));
            // Eyes (deep navy cutouts)
            let eye_col = Color32::from_rgba_unmultiplied(13, 19, 36, (255.0 * master_alpha).round() as u8);
            painter.circle_filled(xform(-5.2, -6.5), (1.7 * ms_scale).max(1.1), eye_col);
            painter.circle_filled(xform(5.2, -6.5), (1.7 * ms_scale).max(1.1), eye_col);
            // Torso peeking over 'k'
            let torso = vec![
                xform(-12.0, 2.0),
                xform(12.0, 2.0),
                xform(12.0, 14.0),
                xform(-12.0, 14.0),
            ];
            painter.add(egui::Shape::convex_polygon(torso, core_col, Stroke::NONE));
            // Little arms
            let arm_stroke = Stroke::new((4.2 * ms_scale).max(2.0), core_col);
            painter.line_segment([xform(-16.0, 3.5), xform(-16.0, 11.5)], arm_stroke);
            painter.line_segment([xform(16.0, 3.5), xform(16.0, 11.5)], arm_stroke);

            // 4b. Small "Pure Rust" tagline directly beneath the hero title (rust-orange, tracked caps)
            {
                let tag_text = "PURE RUST";
                let tag_size = (title_size * 0.21).clamp(12.0, 22.0);
                let tag_font = egui::FontId::new(tag_size, egui::FontFamily::Name("ob_launch_rounded".into()));
                let tracking = tag_size * 0.32;
                let glyphs: Vec<_> = tag_text
                    .chars()
                    .map(|ch| painter.layout_no_wrap(ch.to_string(), tag_font.clone(), Color32::WHITE))
                    .collect();
                let total_w: f32 = glyphs.iter().map(|g| g.size().x).sum::<f32>()
                    + tracking * (glyphs.len().saturating_sub(1)) as f32;
                let tag_y = title_rect.bottom() + title_size * 0.10;
                let mut x = title_center.x - total_w * 0.5;
                let tag_alpha = (230.0 * master_alpha).round() as u8;
                let glow_col = Color32::from_rgba_unmultiplied(222, 90, 40, (40.0 * master_alpha * breathe).round() as u8);
                let tag_col = Color32::from_rgba_unmultiplied(247, 128, 66, tag_alpha);
                for (ch, g) in tag_text.chars().zip(glyphs.iter()) {
                    let s = ch.to_string();
                    let pos = egui::pos2(x, tag_y);
                    for k in 0..4 {
                        let ang = k as f32 * std::f32::consts::TAU / 4.0;
                        let off = vec2(ang.cos(), ang.sin()) * (tag_size * 0.06);
                        painter.text(pos + off, egui::Align2::LEFT_TOP, s.clone(), tag_font.clone(), glow_col);
                    }
                    painter.text(pos, egui::Align2::LEFT_TOP, s, tag_font.clone(), tag_col);
                    x += g.size().x + tracking;
                }
            }

            // 5. Subtitle: "with Molten Silica" (Glass bevel + cool blue -> warm amber molten gradient + sheen)
            let sub_text = "with Molten Silica";
            let sub_size = (title_size * 0.44).clamp(18.0, 38.0);
            let sub_font = egui::FontId::new(sub_size, egui::FontFamily::Name("semibold".into()));
            let full_sub = painter.layout_no_wrap(sub_text.into(), sub_font.clone(), Color32::WHITE);
            let mut cursor_x = rect.center().x - full_sub.size().x * 0.5;
            let sub_y = rect.top() + rect.height() * 0.77 - full_sub.size().y * 0.5 + rise * 0.6;
            let total_chars = sub_text.chars().count().max(1) as f32;
            let sheen_pos = if reduce_motion { -1.0 } else { (elapsed / 1.35) * 1.4 - 0.2 };

            for (idx, ch) in sub_text.chars().enumerate() {
                let s = ch.to_string();
                let cg = painter.layout_no_wrap(s.clone(), sub_font.clone(), Color32::WHITE);
                let u = idx as f32 / (total_chars - 1.0).max(1.0);
                // Smooth cool blue ("with Molten ") -> warm molten amber ("Silica")
                let warm_t = ((u - 0.58) / 0.42).clamp(0.0, 1.0);
                let warm_s = warm_t * warm_t * (3.0 - 2.0 * warm_t);

                let lerp_u8 = |a: f32, b: f32, t: f32| -> u8 { (a + (b - a) * t).round().clamp(0.0, 255.0) as u8 };
                let glow_r = lerp_u8(56.0, 245.0, warm_s);
                let glow_g = lerp_u8(152.0, 158.0, warm_s);
                let glow_b = lerp_u8(255.0, 56.0, warm_s);

                let sheen = if reduce_motion {
                    0.0
                } else {
                    (1.0 - ((u - sheen_pos).abs() / 0.16)).clamp(0.0, 1.0)
                };

                let p = egui::pos2(cursor_x, sub_y);
                if ch != ' ' {
                    // Ambient glass halo
                    let halo_col = Color32::from_rgba_unmultiplied(
                        glow_r,
                        glow_g,
                        glow_b,
                        ((42.0 + 36.0 * sheen) * master_alpha).round() as u8,
                    );
                    for (ox, oy) in [(-1.8, 0.0), (1.8, 0.0), (0.0, -1.8), (0.0, 1.8)] {
                        painter.text(p + vec2(ox, oy), egui::Align2::LEFT_TOP, &s, sub_font.clone(), halo_col);
                    }
                    // Specular top-left glass rim highlight
                    let rim_col = Color32::from_rgba_unmultiplied(
                        lerp_u8(190.0, 255.0, warm_s.max(sheen)),
                        lerp_u8(232.0, 236.0, warm_s.max(sheen)),
                        lerp_u8(255.0, 200.0, warm_s * (1.0 - sheen)),
                        ((205.0 + 50.0 * sheen) * master_alpha).round().clamp(0.0, 255.0) as u8,
                    );
                    painter.text(p + vec2(-0.8, -0.8), egui::Align2::LEFT_TOP, &s, sub_font.clone(), rim_col);

                    // Translucent liquid-glass inner body
                    let body_col = Color32::from_rgba_unmultiplied(
                        lerp_u8(96.0, 235.0, warm_s),
                        lerp_u8(165.0, 155.0, warm_s),
                        lerp_u8(245.0, 82.0, warm_s),
                        ((150.0 + 85.0 * sheen) * master_alpha).round().clamp(0.0, 255.0) as u8,
                    );
                    painter.text(p, egui::Align2::LEFT_TOP, &s, sub_font.clone(), body_col);
                }
                cursor_x += cg.size().x;
            }
        });

    if !dismissed {
        ctx.request_repaint();
    }
    !dismissed
}
