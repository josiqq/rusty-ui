// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Linear, multi-stop, and radial mesh gradients, picture washes, and superellipse (`squircle`) geometry.

use egui::{
    Color32, Context, CornerRadius, Id, Mesh, Painter, Pos2, Rangef, Rect, Shape, Stroke,
    TextureHandle, TextureId, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::theme::colors;
use crate::theme::presets::{self, Overlay};
use crate::theme::{ThemeContextExt, ThemeUiExt};

#[inline]
pub(crate) fn is_finite_rect(rect: Rect) -> bool {
    rect.min.x.is_finite()
        && rect.min.y.is_finite()
        && rect.max.x.is_finite()
        && rect.max.y.is_finite()
        && rect.width().is_finite()
        && rect.height().is_finite()
}

#[inline]
pub(crate) fn is_valid_rect(rect: Rect) -> bool {
    is_finite_rect(rect) && rect.is_positive() && rect.width().is_finite() && rect.height().is_finite()
}

/// Paints a four-corner color mesh (`[left_top, right_top, left_bottom, right_bottom]`) over `rect`.
fn gradient_quad(painter: &Painter, rect: Rect, c: [Color32; 4]) {
    if !is_valid_rect(rect) {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), c[0]);
    mesh.colored_vertex(rect.right_top(), c[1]);
    mesh.colored_vertex(rect.left_bottom(), c[2]);
    mesh.colored_vertex(rect.right_bottom(), c[3]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

/// Paints a vertical linear gradient (`top` → `bottom`) over `rect`.
pub fn vgradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    gradient_quad(painter, rect, [top, top, bottom, bottom]);
}

/// Paints a horizontal linear gradient (`left` → `right`) over `rect`.
pub fn hgradient(painter: &Painter, rect: Rect, left: Color32, right: Color32) {
    gradient_quad(painter, rect, [left, right, left, right]);
}

/// Paints an evenly spaced multi-stop horizontal gradient across `rect`.
pub fn multi_hgradient(painter: &Painter, rect: Rect, stops: &[Color32]) {
    multi_hgradient_clipped(painter, rect, stops, 1.0);
}

/// Paints a multi-stop horizontal gradient anchored across `full_rect`, clipped horizontally at `fraction` (`0.0..=1.0`).
pub fn multi_hgradient_clipped(
    painter: &Painter,
    full_rect: Rect,
    stops: &[Color32],
    fraction: f32,
) {
    if !is_valid_rect(full_rect) || stops.is_empty() || !fraction.is_finite() || fraction <= 0.0 {
        return;
    }
    let frac = fraction.clamp(0.0, 1.0);
    if stops.len() == 1 {
        let seg = Rect::from_min_max(
            full_rect.left_top(),
            pos2(full_rect.left() + full_rect.width() * frac, full_rect.bottom()),
        );
        hgradient(painter, seg, stops[0], stops[0]);
        return;
    }
    let count = (stops.len() - 1) as f32;
    for i in 0..stops.len() - 1 {
        let (a, b) = (i as f32 / count, (i + 1) as f32 / count);
        if a >= frac {
            break;
        }
        let end = b.min(frac);
        if end <= a {
            continue;
        }
        let seg = Rect::from_min_max(
            pos2(full_rect.left() + full_rect.width() * a, full_rect.top()),
            pos2(full_rect.left() + full_rect.width() * end, full_rect.bottom()),
        );
        let right_color = colors::lerp_color(stops[i], stops[i + 1], (end - a) / (b - a));
        hgradient(painter, seg, stops[i], right_color);
    }
}

/// Paints a vertical black-alpha wash over an image (`top` alpha down to `ys.min`, ramping to `bottom` at `ys.max`),
/// matching rounded or squircle corners in a single pass via a cached 2×2 bilinear ramp texture.
pub fn picture_wash(
    painter: &Painter,
    rect: Rect,
    cr: CornerRadius,
    radius: f32,
    ys: Rangef,
    top: f32,
    bottom: f32,
) {
    if !is_valid_rect(rect)
        || !top.is_finite()
        || !bottom.is_finite()
        || !ys.min.is_finite()
        || !ys.max.is_finite()
    {
        return;
    }
    let (low, high) = (top.min(bottom).clamp(0.0, 1.0), top.max(bottom).clamp(0.0, 1.0));
    if high <= 0.0 {
        return;
    }
    let r = if radius.is_finite() {
        radius.max(0.0)
    } else {
        0.0
    };
    let use_squircle =
        painter.ctx().preset().app.squircle && r >= 6.0 && cr == CornerRadius::same(cr.nw);
    let ppp = painter.ctx().pixels_per_point();
    let shape = if use_squircle || !ppp.is_finite() || ppp <= 0.0 {
        rect
    } else {
        egui::emath::GuiRounding::round_to_pixels(rect, ppp)
    };
    let span = ys.span().max(1.0);
    let v = |y: f32| {
        let s = (y - ys.min) / span;
        0.25 + 0.5 * if top > bottom { s } else { 1.0 - s }
    };
    let u = 0.75 - 0.5 * low / high;
    let ramp = ramp_texture(painter.ctx());
    let uv = Rect::from_x_y_ranges(u..=u, v(shape.top())..=v(shape.bottom()));
    if use_squircle {
        paint_squircle_image(painter, ramp.id(), rect, r, uv, colors::shade(high));
    } else {
        painter.add(
            egui::epaint::RectShape::filled(rect, cr, colors::shade(high))
                .with_texture(ramp.id(), uv),
        );
    }
}

fn ramp_texture(ctx: &Context) -> TextureHandle {
    let id = Id::unique("rusty-ui-picture-wash-ramp");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let t = ctx.load_texture(
        "rusty-ui-picture-wash-ramp",
        egui::ColorImage::new(
            [2, 2],
            vec![
                Color32::WHITE,
                Color32::WHITE,
                Color32::WHITE,
                Color32::TRANSPARENT,
            ],
        ),
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Paints a soft radial ellipse light overlay defined by `o` inside `area`.
pub fn overlay_light(painter: &Painter, area: Rect, o: &Overlay, accent: Color32) {
    const STEPS: usize = 40;
    const RINGS: [(f32, f32); 4] = [(0.0, 1.0), (0.4, 0.55), (0.72, 0.18), (1.0, 0.0)];

    if !is_valid_rect(area)
        || !o.alpha.is_finite()
        || o.alpha <= 0.0
        || !o.x.is_finite()
        || !o.y.is_finite()
        || !o.rx.is_finite()
        || !o.ry.is_finite()
        || o.rx <= 0.0
        || o.ry <= 0.0
    {
        return;
    }

    let color = colors::with_alpha(presets::paint(&o.color, accent), o.alpha);
    let c = area.min + vec2(area.width() * o.x, area.height() * o.y);
    let (rx, ry) = (area.width() * o.rx, area.height() * o.ry);
    let mut m = Mesh::default();
    for &(t, a) in &RINGS {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            m.colored_vertex(c + vec2(cos * rx, sin * ry) * t, color.gamma_multiply(a));
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS.len() - 1 {
        for i in 0..STEPS {
            m.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            m.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    painter.add(m);
}

/// Computes the outline vertices of `rect` with `superellipse(2)` (`|x|^4 + |y|^4 = 1`) squircle corners of radius `r`.
///
/// Returns an empty `Vec` when `rect` is non-positive or has non-finite bounds, and clamps negative,
/// `NaN`, or oversized radii so every returned `Pos2` is finite and within `rect`.
pub fn squircle(rect: Rect, r: f32) -> Vec<Pos2> {
    if !is_valid_rect(rect) {
        return Vec::new();
    }
    const STEPS: usize = 10;
    let half_min = (rect.width() * 0.5).min(rect.height() * 0.5);
    if !half_min.is_finite() || half_min <= 0.0 {
        return Vec::new();
    }
    let r = if !r.is_finite() || r <= 0.0 {
        0.0
    } else {
        r.clamp(0.0, half_min)
    };

    let mut pts = Vec::with_capacity((STEPS + 1) * 4);
    let corners = [
        (rect.right() - r, rect.top() + r, 1.0, -1.0, false),
        (rect.right() - r, rect.bottom() - r, 1.0, 1.0, true),
        (rect.left() + r, rect.bottom() - r, -1.0, 1.0, false),
        (rect.left() + r, rect.top() + r, -1.0, -1.0, true),
    ];
    for (cx, cy, sx, sy, flip) in corners {
        for i in 0..=STEPS {
            let a = i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let a = if flip {
                std::f32::consts::FRAC_PI_2 - a
            } else {
                a
            };
            let (x, y) = (a.sin().max(0.0).sqrt(), a.cos().max(0.0).sqrt());
            pts.push(pos2(cx + sx * x * r, cy + sy * y * r));
        }
    }
    pts
}

/// Fills `rect` using a squircle polygon when the active preset enables `app.squircle` (`radius >= 4.0`),
/// or a standard rounded rectangle otherwise.
pub fn fill_rounded(ui: &Ui, rect: Rect, radius: f32, fill: Color32) {
    if !is_valid_rect(rect) {
        return;
    }
    let r = if radius.is_finite() {
        radius.max(0.0)
    } else {
        0.0
    };
    if ui.preset().app.squircle && r >= 4.0 {
        let pts = squircle(rect, r);
        if pts.len() >= 3 {
            ui.painter()
                .add(Shape::convex_polygon(pts, fill, Stroke::NONE));
        }
    } else {
        ui.painter().rect_filled(rect, r, fill);
    }
}

/// Paints texture `tex` clipped to a squircle over `rect` using a feathered triangle fan for anti-aliased edges.
pub fn paint_squircle_image(
    painter: &Painter,
    tex: TextureId,
    rect: Rect,
    radius: f32,
    uv: Rect,
    tint: Color32,
) {
    if !is_valid_rect(rect) || !is_finite_rect(uv) {
        return;
    }
    let pts = squircle(rect, radius);
    if pts.len() < 3 {
        return;
    }
    let c = rect.center();
    if !c.x.is_finite() || !c.y.is_finite() {
        return;
    }
    let uv_at = |p: Pos2| {
        pos2(
            egui::remap(p.x, rect.x_range(), uv.x_range()),
            egui::remap(p.y, rect.y_range(), uv.y_range()),
        )
    };
    let uv_c = uv_at(c);
    if !uv_c.x.is_finite() || !uv_c.y.is_finite() {
        return;
    }
    let mut mesh = Mesh::with_texture(tex);
    mesh.vertices.push(egui::epaint::Vertex {
        pos: c,
        uv: uv_c,
        color: tint,
    });
    let n = pts.len() as u32;
    let ppp = painter.ctx().pixels_per_point();
    let feather = if ppp.is_finite() && ppp > 0.0 {
        0.7 / ppp
    } else {
        0.7
    };
    for p in &pts {
        let uv_p = uv_at(*p);
        if !p.x.is_finite() || !p.y.is_finite() || !uv_p.x.is_finite() || !uv_p.y.is_finite() {
            return;
        }
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *p,
            uv: uv_p,
            color: tint,
        });
    }
    for p in &pts {
        let d = *p - c;
        let len = d.length();
        let dir = if len > 1e-6 && len.is_finite() { d / len } else { Vec2::ZERO };
        let out = *p + dir * feather;
        let uv_p = uv_at(*p);
        if !out.x.is_finite() || !out.y.is_finite() {
            return;
        }
        mesh.vertices.push(egui::epaint::Vertex {
            pos: out,
            uv: uv_p,
            color: Color32::TRANSPARENT,
        });
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + j);
        mesh.add_triangle(1 + i, 1 + n + i, 1 + j);
        mesh.add_triangle(1 + j, 1 + n + i, 1 + n + j);
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squircle_produces_only_finite_points_for_zero_and_oversized_radii() {
        for (size, r) in [
            (egui::vec2(100.0, 100.0), 20.0),
            (egui::vec2(10.0, 10.0), 500.0),
            (egui::vec2(0.0, 0.0), 12.0),
            (egui::vec2(-5.0, 10.0), 8.0),
            (egui::vec2(40.0, 20.0), 0.0),
            (egui::vec2(40.0, 20.0), -15.0),
            (egui::vec2(40.0, 20.0), f32::NAN),
            (egui::vec2(40.0, 20.0), f32::INFINITY),
            (egui::vec2(40.0, 20.0), f32::MAX / 2.0),
            (egui::vec2(f32::NAN, 20.0), 8.0),
        ] {
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            let pts = squircle(rect, r);
            assert!(
                pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
                "non-finite squircle vertex for size={size:?}, r={r}"
            );
            if size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0 {
                assert!(!pts.is_empty(), "positive finite rect must yield outline points");
                for p in &pts {
                    assert!(
                        p.x >= rect.left() - 1e-3
                            && p.x <= rect.right() + 1e-3
                            && p.y >= rect.top() - 1e-3
                            && p.y <= rect.bottom() + 1e-3,
                        "point {p:?} escaped {rect:?}"
                    );
                }
            } else {
                assert!(
                    pts.is_empty(),
                    "degenerate rect {rect:?} must yield empty point list"
                );
            }
        }

        // Near-f32::MAX bounds overflowing width/height to infinity must return empty/finite points
        let huge_rect = Rect::from_min_max(pos2(-f32::MAX, -f32::MAX), pos2(f32::MAX, f32::MAX));
        let huge_pts = squircle(huge_rect, f32::MAX / 2.0);
        assert!(huge_pts.is_empty(), "overflowing rect width/height must yield empty squircle");
        assert!(huge_pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }

    #[test]
    fn gradients_and_squircle_meshes_handle_valid_and_degenerate_geometry() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_preset("liquid-glass");

        let valid = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(120.0, 80.0));
        let zero = Rect::from_min_size(Pos2::ZERO, egui::Vec2::ZERO);
        let negative = Rect::from_min_max(egui::pos2(20.0, 20.0), egui::pos2(10.0, 5.0));
        let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
        let stops = [
            Color32::from_rgb(255, 48, 72),
            Color32::from_rgb(56, 189, 248),
            Color32::from_rgb(168, 85, 247),
        ];

        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui.painter();
            vgradient(p, valid, Color32::BLACK, Color32::WHITE);
            hgradient(p, valid, Color32::RED, Color32::BLUE);
            multi_hgradient(p, valid, &stops);
            multi_hgradient_clipped(p, valid, &stops, 0.55);
            picture_wash(
                p,
                valid,
                CornerRadius::same(12),
                12.0,
                Rangef::new(10.0, 90.0),
                0.1,
                0.7,
            );
            overlay_light(
                p,
                valid,
                &Overlay {
                    color: "accent".into(),
                    alpha: 0.25,
                    x: 0.5,
                    y: 0.4,
                    rx: 0.6,
                    ry: 0.5,
                },
                Color32::from_rgb(56, 189, 248),
            );
            fill_rounded(ui, valid, 14.0, Color32::from_rgb(40, 44, 52));
            paint_squircle_image(p, TextureId::default(), valid, 16.0, uv, Color32::WHITE);

            // Degenerate / non-finite calls must never panic or emit NaN vertices.
            for bad in [zero, negative] {
                vgradient(p, bad, Color32::BLACK, Color32::WHITE);
                hgradient(p, bad, Color32::BLACK, Color32::WHITE);
                multi_hgradient(p, bad, &stops);
                multi_hgradient_clipped(p, bad, &stops, f32::NAN);
                picture_wash(
                    p,
                    bad,
                    CornerRadius::same(12),
                    f32::NAN,
                    Rangef::new(0.0, 0.0),
                    0.5,
                    0.8,
                );
                fill_rounded(ui, bad, f32::NAN, Color32::WHITE);
                paint_squircle_image(p, TextureId::default(), bad, f32::NAN, uv, Color32::WHITE);
            }
        });

        let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        out.textures_delta.clear();
        assert!(!meshes.is_empty(), "valid gradient and squircle calls must emit meshes");
        for clipped in &meshes {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(
                        v.pos.x.is_finite()
                            && v.pos.y.is_finite()
                            && v.uv.x.is_finite()
                            && v.uv.y.is_finite(),
                        "non-finite vertex in tessellated mesh: {v:?}"
                    );
                }
            }
        }
    }
}
