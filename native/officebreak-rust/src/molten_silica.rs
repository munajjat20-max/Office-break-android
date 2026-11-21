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
                corner_radius: 16,
            },
            SilicaTier::Clear => Self {
                tint: [16.0 / 255.0, 26.0 / 255.0, 50.0 / 255.0, 0.72],
                blur_radius: 0.0,
                refraction: 0.0,
                edge_strength: 0.24,
                highlight_strength: 0.16,
                opacity: 1.0,
                corner_radius: 16,
            },
            SilicaTier::Frost => Self {
                tint: [16.0 / 255.0, 26.0 / 255.0, 50.0 / 255.0, 0.68],
                blur_radius: 12.0,
                refraction: 1.5,
                edge_strength: 0.30,
                highlight_strength: 0.20,
                opacity: 1.0,
                corner_radius: 16,
            },
            SilicaTier::Lens => Self {
                tint: [18.0 / 255.0, 30.0 / 255.0, 58.0 / 255.0, 0.64],
                blur_radius: 14.0,
                refraction: 3.0,
                edge_strength: 0.36,
                highlight_strength: 0.25,
                opacity: 1.0,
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
                corner_radius: 12,
            },
            _ => Self {
                tint: [24.0 / 255.0, 38.0 / 255.0, 70.0 / 255.0, 0.60],
                blur_radius: 8.0,
                refraction: 1.5,
                edge_strength: 0.22,
                highlight_strength: 0.14,
                opacity: 1.0,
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
            .stroke(Stroke::new(1.0, mat.border_color(motion.edge_light)))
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

/// Paints slowly drifting Molten Silica ambient light orbs behind translucent Home surfaces.
/// Respects both `Solid` tier and `reduce_motion` (zero idle repaints when either is active).
pub fn paint_ambient_backdrop(ctx: &egui::Context, tier: SilicaTier, reduce_motion: bool) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    if tier.is_solid() {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(10, 15, 28));
        return;
    }

    let t = if reduce_motion {
        0.0
    } else {
        ctx.request_repaint_after(Duration::from_millis(33));
        ctx.input(|i| i.time) as f32
    };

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
/// bottom bounce rim, and optional touch-point highlight) on a surface rect.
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
    if matches!(tier, SilicaTier::Frost | SilicaTier::Lens) {
        let mut mat = SilicaMaterial::modal(tier);
        mat.corner_radius = corner_radius.round().clamp(4.0, 32.0) as u8;
        crate::molten_gpu::paint_molten_gpu_surface(
            ui,
            rect,
            mat,
            GlassMotion::default(),
            tier,
            reduce_motion,
        );
    }
    let inset = corner_radius.clamp(6.0, 18.0);
    let painter = ui.painter();

    // 1. Soft upper internal optical sheen (top 28% band, subtle glass thickness)
    let sheen_h = (rect.height() * 0.28).clamp(8.0, 44.0);
    let sheen_rect = Rect::from_min_size(
        pos2(rect.left() + 1.0, rect.top() + 1.0),
        vec2((rect.width() - 2.0).max(0.0), sheen_h),
    );
    let sheen_alpha = match tier {
        SilicaTier::Lens => 16,
        SilicaTier::Frost => 12,
        _ => 9,
    };
    painter.rect_filled(
        sheen_rect,
        CornerRadius {
            nw: corner_radius as u8,
            ne: corner_radius as u8,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(255, 255, 255, sheen_alpha),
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

    // 4. Touch-point / hover local optical highlight (Lens & Frost tiers)
    if matches!(tier, SilicaTier::Frost | SilicaTier::Lens) {
        if let Some(pos) = ui.ctx().input(|i| i.pointer.latest_pos()) {
            if rect.contains(pos) {
                let rad = if tier == SilicaTier::Lens { 58.0 } else { 42.0 };
                let peak = if tier == SilicaTier::Lens { 20 } else { 13 };
                paint_radial_orb(painter, pos, rad, (191, 219, 254), peak);
            }
        }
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
