// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Rounded rectangle drop shadows and radial disc shadows.

use egui::{CornerRadius, Mesh, Pos2, Rect, Shape, Ui, vec2};

use super::gradients::is_valid_rect;
use crate::theme::colors;

/// Paints a soft downward-offset drop shadow (`offset_y = blur * 0.35`) beneath `rect`.
pub fn soft_shadow(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32) {
    let b = if blur.is_finite() {
        blur.clamp(0.0, 255.0)
    } else {
        0.0
    };
    let drop = (b * 0.35).round().clamp(-128.0, 127.0) as i8;
    shadow_dropped(ui, rect, radius, b, alpha, drop);
}

/// Paints a soft shadow directly aligned with `rect` (`offset_y = 0`), for callers applying their own offset.
pub fn soft_shadow_placed(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32) {
    let b = if blur.is_finite() {
        blur.clamp(0.0, 255.0)
    } else {
        0.0
    };
    shadow_dropped(ui, rect, radius, b, alpha, 0);
}

/// Paints a smooth radial shadow behind a circular disc of radius `r`, fading out over `blur` points past its edge.
pub fn disc_shadow(ui: &Ui, center: Pos2, r: f32, blur: f32, alpha: f32) {
    if !center.x.is_finite()
        || !center.y.is_finite()
        || !r.is_finite()
        || r <= 0.0
        || !blur.is_finite()
        || blur < 0.0
        || !alpha.is_finite()
        || alpha <= 0.0
    {
        return;
    }

    const RINGS: usize = 8;
    const STEPS: usize = 120;
    let mut mesh = Mesh::default();
    let inner = (r - 4.0).max(0.0);
    let span = (r + blur - inner).max(0.0);

    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let fade = (1.0 - t) * (1.0 - t);
        let ring_r = inner + span * t;
        let col = colors::shade(alpha * fade);
        for i in 0..STEPS {
            let (s, c) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(c, s) * ring_r, col);
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS {
        for i in 0..STEPS {
            mesh.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            mesh.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

fn shadow_dropped(ui: &Ui, rect: Rect, radius: f32, blur: f32, alpha: f32, drop: i8) {
    if !is_valid_rect(rect) || !alpha.is_finite() || alpha <= 0.0 {
        return;
    }
    let cr = if radius.is_finite() {
        radius.clamp(0.0, 255.0) as u8
    } else {
        0
    };
    let s = egui::epaint::Shadow {
        offset: [0, drop],
        blur: blur.clamp(0.0, 255.0) as u8,
        spread: 0,
        color: colors::shade(alpha),
    };
    ui.painter().add(s.as_shape(rect, CornerRadius::same(cr)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_emit_finite_shapes_and_ignore_degenerate_bounds() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let rect = Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(100.0, 100.0));
        let zero = Rect::from_min_size(Pos2::ZERO, egui::Vec2::ZERO);

        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            soft_shadow(ui, rect, 12.0, 24.0, 0.45);
            soft_shadow_placed(ui, rect, 12.0, 24.0, 0.45);
            disc_shadow(ui, egui::pos2(80.0, 80.0), 48.0, 20.0, 0.5);
            disc_shadow(ui, egui::pos2(80.0, 80.0), 2.0, 12.0, 0.5);

            // Degenerate inputs must never panic or emit NaN vertices.
            soft_shadow(ui, zero, f32::NAN, f32::NAN, 0.5);
            soft_shadow_placed(ui, rect, 8.0, 16.0, 0.0);
            disc_shadow(ui, egui::pos2(f32::NAN, 0.0), 20.0, 10.0, 0.5);
            disc_shadow(ui, Pos2::ZERO, -5.0, 10.0, 0.5);
        });

        let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        out.textures_delta.clear();
        assert!(!meshes.is_empty());
        for clipped in &meshes {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                }
            }
        }
    }
}
