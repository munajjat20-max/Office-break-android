#![cfg(target_os = "android")]

//! Molten Silica Glass Design System for Office Break v3.5.0 (Animated).
//!
//! Renders translucent obsidian-glass surfaces, slowly drifting ambient cobalt/violet/amber
//! refraction orbs, animated specular shimmer highlights, and smooth modal scrim fades in pure
//! native `egui 0.37` + `wgpu`. Respects `reduce_glass` (T0 Solid) for zero-animation opaque mode.

use std::time::Duration;

use egui::{Color32, CornerRadius, Frame, Margin, Order, Rect, Shadow, Stroke, Ui, pos2};

/// Molten Silica theme tokens derived from the user's `reduce_glass` preference.
#[derive(Clone, Copy)]
pub struct SilicaPalette {
    pub glass: bool,
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_topbar: Color32,
    pub bg_card: Color32,
    pub bg_modal: Color32,
    pub border_subtle: Color32,
    pub border_glass: Color32,
    pub specular_rim: Color32,
    pub text_main: Color32,
    pub text_dim: Color32,
    pub accent_blue: Color32,
}

impl SilicaPalette {
    pub fn new(reduce_glass: bool) -> Self {
        if reduce_glass {
            Self {
                glass: false,
                bg_canvas: Color32::from_rgb(10, 15, 28),
                bg_sidebar: Color32::from_rgb(15, 22, 39),
                bg_topbar: Color32::from_rgb(10, 15, 28),
                bg_card: Color32::from_rgb(21, 30, 52),
                bg_modal: Color32::from_rgb(17, 24, 39),
                border_subtle: Color32::from_rgb(36, 48, 76),
                border_glass: Color32::from_rgb(51, 65, 95),
                specular_rim: Color32::TRANSPARENT,
                text_main: Color32::from_rgb(241, 245, 249),
                text_dim: Color32::from_rgb(148, 163, 184),
                accent_blue: Color32::from_rgb(59, 130, 246),
            }
        } else {
            Self {
                glass: true,
                bg_canvas: Color32::from_rgb(7, 11, 22),
                bg_sidebar: Color32::from_rgba_unmultiplied(14, 21, 40, 204),
                bg_topbar: Color32::from_rgba_unmultiplied(10, 16, 32, 218),
                bg_card: Color32::from_rgba_unmultiplied(22, 34, 62, 176),
                bg_modal: Color32::from_rgba_unmultiplied(13, 20, 38, 236),
                border_subtle: Color32::from_rgba_unmultiplied(148, 184, 255, 34),
                border_glass: Color32::from_rgba_unmultiplied(165, 200, 255, 58),
                specular_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 44),
                text_main: Color32::from_rgb(244, 247, 252),
                text_dim: Color32::from_rgb(156, 172, 198),
                accent_blue: Color32::from_rgb(59, 130, 246),
            }
        }
    }

    pub fn modal_frame(self) -> Frame {
        let shadow = if self.glass {
            Shadow {
                offset: [0, 12],
                blur: 28,
                spread: 2,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            }
        } else {
            Shadow::NONE
        };
        Frame::NONE
            .fill(self.bg_modal)
            .stroke(Stroke::new(1.0, self.border_glass))
            .corner_radius(CornerRadius::same(16))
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
                Color32::from_rgba_unmultiplied(96, 165, 250, 120),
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
                (accent.r() as u16 / 3 + 12) as u8,
                (accent.g() as u16 / 3 + 18) as u8,
                (accent.b() as u16 / 3 + 36) as u8,
                190,
            )
        } else {
            Color32::from_rgba_unmultiplied(24, 35, 62, 150)
        }
    }
}

/// Paints slowly drifting Molten Silica ambient light orbs behind translucent Home surfaces.
pub fn paint_ambient_backdrop(ctx: &egui::Context, reduce_glass: bool) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    if reduce_glass {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(10, 15, 28));
        return;
    }

    let t = ctx.input(|i| i.time) as f32;
    // Schedule smooth ~30 FPS ambient drift while Home is visible (0% GPU cost in editors).
    ctx.request_repaint_after(Duration::from_millis(33));

    // Deep obsidian base
    painter.rect_filled(rect, 0.0, Color32::from_rgb(7, 11, 22));

    let w = rect.width().max(320.0);
    let h = rect.height().max(320.0);

    // 1. Upper-left cobalt-sapphire ambient glow (gentle Lissajous drift + breathing radius)
    let c1 = pos2(
        rect.left() + w * (0.14 + 0.045 * (t * 0.23).sin()),
        rect.top() + h * (0.16 + 0.04 * (t * 0.19).cos()),
    );
    let r1 = w * (0.34 + 0.025 * (t * 0.31).sin());
    paint_radial_orb(&painter, c1, r1, (37, 99, 235), 24);

    // 2. Upper-right cyan refraction orb
    let c2 = pos2(
        rect.left() + w * (0.78 + 0.05 * (t * 0.17 + 1.2).cos()),
        rect.top() + h * (0.15 + 0.045 * (t * 0.21 + 0.6).sin()),
    );
    let r2 = w * (0.28 + 0.02 * (t * 0.27).cos());
    paint_radial_orb(&painter, c2, r2, (14, 165, 233), 16);

    // 3. Lower-right molten violet orb
    let c3 = pos2(
        rect.left() + w * (0.83 + 0.04 * (t * 0.15 + 2.4).sin()),
        rect.top() + h * (0.85 + 0.04 * (t * 0.20 + 1.1).cos()),
    );
    let r3 = w * (0.36 + 0.03 * (t * 0.24 + 0.8).sin());
    paint_radial_orb(&painter, c3, r3, (124, 58, 237), 18);

    // 4. Lower-center molten amber ember glow
    let c4 = pos2(
        rect.left() + w * (0.54 + 0.06 * (t * 0.18 + 3.1).cos()),
        rect.top() + h * (0.90 + 0.03 * (t * 0.26).sin()),
    );
    let r4 = w * (0.25 + 0.02 * (t * 0.33).cos());
    paint_radial_orb(&painter, c4, r4, (249, 115, 22), 12);
}

fn paint_radial_orb(
    painter: &egui::Painter,
    center: egui::Pos2,
    max_radius: f32,
    rgb: (u8, u8, u8),
    peak_alpha: u8,
) {
    const STEPS: usize = 5;
    for i in 0..STEPS {
        let t = (i + 1) as f32 / STEPS as f32;
        let radius = max_radius * t;
        let alpha = ((peak_alpha as f32) * (1.0 - t * 0.72)).max(2.0) as u8;
        painter.circle_filled(
            center,
            radius,
            Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha),
        );
    }
}

/// Paints a 1px specular glass highlight with a subtle traveling light glint along the top rim.
pub fn paint_specular_top_rim(ui: &Ui, rect: Rect, inset: f32, reduce_glass: bool) {
    if reduce_glass || rect.width() < inset * 2.0 + 12.0 {
        return;
    }
    let y = rect.top() + 0.8;
    let x0 = rect.left() + inset;
    let x1 = rect.right() - inset;
    let span = x1 - x0;

    // Base specular rim
    ui.painter().line_segment(
        [pos2(x0, y), pos2(x1, y)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
    );

    // Soft traveling glint sweep across the top edge (every ~4.5 seconds)
    let t = ui.ctx().input(|i| i.time) as f32;
    let phase = (t * 0.22).fract();
    if phase < 0.45 {
        let u = phase / 0.45;
        let glint_w = (span * 0.26).max(18.0);
        let gx0 = (x0 + (span - glint_w) * u).max(x0);
        let gx1 = (gx0 + glint_w).min(x1);
        let fade = (u * std::f32::consts::PI).sin();
        let alpha = (95.0 * fade) as u8;
        ui.painter().line_segment(
            [pos2(gx0, y), pos2(gx1, y)],
            Stroke::new(1.3, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        );
    }
}

/// Paints a smooth animated fade-in/out frosted scrim behind open modals.
pub fn paint_modal_scrim(ctx: &egui::Context, modal_open: bool, reduce_glass: bool) {
    let progress = if reduce_glass {
        if modal_open { 1.0 } else { 0.0 }
    } else {
        ctx.animate_bool_with_time(
            egui::Id::unique("ob_molten_scrim_anim"),
            modal_open,
            0.18,
        )
    };
    if progress <= 0.01 {
        return;
    }
    let max_alpha = if reduce_glass { 120.0 } else { 160.0 };
    let alpha = (max_alpha * progress).round() as u8;
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        Order::Middle,
        egui::Id::unique("ob_molten_modal_scrim"),
    ));
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 7, 16, alpha));
}
