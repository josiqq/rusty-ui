// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Badges: customizable filter chips, supersampled cutout badges, keycaps, status dots,
//! equalizers, avatars, and spinning vinyl discs.

use std::collections::HashMap;
use std::hash::Hash;

use egui::{
    Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use crate::effects::gradients::paint_squircle_image;
use crate::theme::{ThemeUiExt, animations, colors, presets, typography};
use crate::utils::icons::{Icon, icon, icon_at};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::{galley, text_at_elided, tip_if_elided};

// ------------------------------------------------------------------ Chip

/// Visual style variants for a [`Chip`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChipStyle {
    /// Filled background pill (default).
    #[default]
    Filled,
    /// Subtle translucent tint with accent foreground.
    Tonal,
    /// Outline border with transparent or subtle background.
    Outline,
    /// Underline indicator below selected text.
    Underline,
    /// Minimalist borderless style.
    Plain,
}

impl From<presets::ChipStyle> for ChipStyle {
    fn from(s: presets::ChipStyle) -> Self {
        match s {
            presets::ChipStyle::Pill => Self::Filled,
            presets::ChipStyle::Outline => Self::Outline,
            presets::ChipStyle::Accent => Self::Filled,
            presets::ChipStyle::Tonal => Self::Tonal,
            presets::ChipStyle::Ghost => Self::Plain,
        }
    }
}

/// Segmented position within a connected row of chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SegmentPos {
    #[default]
    None,
    First,
    Middle,
    Last,
}

/// Selectable filter or navigation chip.
#[derive(Clone, Debug)]
pub struct Chip<'a> {
    label: &'a str,
    selected: bool,
    icon: Option<Icon>,
    style: Option<ChipStyle>,
    accent: Option<Color32>,
    radius: Option<f32>,
    height: Option<f32>,
    min_width: Option<f32>,
    segment: SegmentPos,
}

impl<'a> Chip<'a> {
    /// Creates a new chip with `label` and selection state.
    pub fn new(label: &'a str, selected: bool) -> Self {
        Self {
            label,
            selected,
            icon: None,
            style: None,
            accent: None,
            radius: None,
            height: None,
            min_width: None,
            segment: SegmentPos::None,
        }
    }

    /// Sets an optional leading icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the visual style.
    pub fn style(mut self, style: impl Into<ChipStyle>) -> Self {
        self.style = Some(style.into());
        self
    }

    /// Sets an explicit accent color.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Sets an explicit corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Sets explicit chip height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets minimum width for consistent grid columns.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = Some(min_width);
        self
    }

    /// Sets segmented position in a group.
    pub fn segment(mut self, segment: SegmentPos) -> Self {
        self.segment = segment;
        self
    }

    /// Convenience for setting first segment.
    pub fn segment_first(mut self, is_first: bool) -> Self {
        if is_first {
            self.segment = SegmentPos::First;
        }
        self
    }

    /// Convenience for setting last segment.
    pub fn segment_last(mut self, is_last: bool) -> Self {
        if is_last {
            self.segment = SegmentPos::Last;
        }
        self
    }

    /// Allocates and paints the chip.
    pub fn show(self, ui: &mut Ui) -> Response {
        let chips = &ui.preset().app.chip_look;
        let weight = if self.selected {
            chips.selected_weight.unwrap_or(chips.weight)
        } else {
            chips.weight
        };
        let font = typography::weighted(weight, 13.5);
        let text = galley(ui, self.label, font, Color32::PLACEHOLDER, f32::INFINITY);

        let icon_w = if self.icon.is_some() { 20.0 } else { 0.0 };
        let height = self.height.unwrap_or(chips.height).max(18.0);
        let min_w = self.min_width.unwrap_or(0.0);
        let width = (text.size().x + icon_w + 28.0).max(min_w);

        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        let resp = named(resp, self.label).on_hover_cursor(egui::CursorIcon::PointingHand);

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let s = animations::anim_bool(ui.ctx(), resp.id.with("s"), self.selected, 0.2);

        let effective_style = self
            .style
            .unwrap_or_else(|| ChipStyle::from(ui.preset().app.chip));

        let look = ui.preset();
        let base_radius = self.radius.unwrap_or_else(|| {
            look.app
                .chip_radius
                .unwrap_or((look.chrome.radius * 0.55).clamp(4.0, 17.0))
        });

        let radius = match self.segment {
            SegmentPos::None => base_radius,
            SegmentPos::First => base_radius,
            SegmentPos::Middle => 2.0,
            SegmentPos::Last => base_radius,
        };

        let rad_u8 = if radius.is_finite() {
            radius.clamp(0.0, 255.0).round() as u8
        } else {
            0
        };
        let cr = match self.segment {
            SegmentPos::First => CornerRadius {
                nw: rad_u8,
                sw: rad_u8,
                ne: 2,
                se: 2,
            },
            SegmentPos::Last => CornerRadius {
                nw: 2,
                sw: 2,
                ne: rad_u8,
                se: rad_u8,
            },
            SegmentPos::Middle => CornerRadius::same(2),
            SegmentPos::None => CornerRadius::same(rad_u8),
        };

        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);

        let (on_fill, on_fg) = match effective_style {
            ChipStyle::Filled => {
                if ui.tokens().light {
                    (ui.tokens().text, ui.tokens().on_text)
                } else {
                    (accent, colors::on_fill(accent))
                }
            }
            ChipStyle::Tonal => (ui.tokens().glass(0.20), accent),
            ChipStyle::Outline => (ui.tokens().glass(0.12), accent),
            ChipStyle::Underline => (Color32::TRANSPARENT, accent),
            ChipStyle::Plain => (ui.tokens().glass(0.15), ui.tokens().text),
        };

        let (rest_fill, more_hover) = match effective_style {
            ChipStyle::Outline => (0.0, 0.04),
            ChipStyle::Underline => (0.0, 0.03),
            ChipStyle::Plain => (0.05, 0.05),
            _ => (0.09, 0.06),
        };

        let off_fill =
            ui.tokens().glass(chips.fill.unwrap_or(rest_fill) + chips.hover.unwrap_or(more_hover) * h);
        let fill = colors::lerp_color(off_fill, on_fill, s);

        let press = ui.preset().app.controls.press_chips;
        let r = if press < 1.0 && resp.is_pointer_button_down_on() {
            Rect::from_center_size(rect.center(), rect.size() * press)
        } else {
            rect
        };
        let r = r.translate(vec2(0.0, -chips.hover_lift * h));

        // Draw background
        if effective_style != ChipStyle::Underline || fill != Color32::TRANSPARENT {
            ui.painter().rect(r, cr, fill, Stroke::NONE, StrokeKind::Inside);
        }

        // Underline style indicator
        if effective_style == ChipStyle::Underline && s > 0.0 {
            let line_y = r.bottom() - 1.5;
            let underline_rect = Rect::from_min_max(
                pos2(r.left() + 6.0, line_y - 1.0),
                pos2(r.right() - 6.0, line_y + 1.0),
            );
            ui.painter()
                .rect_filled(underline_rect, 1.0, colors::with_alpha(accent, s));
        }

        // Outline borders
        if effective_style == ChipStyle::Outline {
            let stroke_alpha = (0.35 * (1.0 - s) + 0.65 * s).clamp(0.0, 1.0);
            ui.painter().rect_stroke(
                r,
                cr,
                Stroke::new(1.0, colors::with_alpha(accent, stroke_alpha)),
                StrokeKind::Inside,
            );
        } else if chips.border > 0.0 {
            ui.painter().rect_stroke(
                r,
                cr,
                Stroke::new(1.0, ui.tokens().glass(chips.border)),
                StrokeKind::Inside,
            );
        }

        focus_ring(ui, &resp, r, radius);

        let off_fg = if chips.text_color.is_empty() || ui.tokens().light {
            ui.tokens().text
        } else {
            presets::paint(&chips.text_color, accent)
        };
        let fg = colors::lerp_color(off_fg, on_fg, s);

        let mut x = r.center().x - (text.size().x + icon_w) / 2.0;
        if let Some(icon) = &self.icon {
            icon_at(ui, pos2(x + 7.0, r.center().y), icon.clone(), 14.0, fg);
            x += icon_w;
        }
        ui.painter()
            .galley(pos2(x, r.center().y - text.size().y / 2.0), text, fg);

        resp
    }
}

/// Renders a standard chip.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    chip_at_least(ui, label, selected, 0.0)
}

/// Renders a chip with a minimum width constraint.
pub fn chip_at_least(ui: &mut Ui, label: &str, selected: bool, min_width: f32) -> Response {
    Chip::new(label, selected)
        .min_width(min_width)
        .show(ui)
}

// ------------------------------------------------------------------ CutoutBadge

/// Single-letter cutout badge (e.g. YouTube Music explicit "E" badge or category indicators).
#[derive(Clone, Copy, Debug)]
pub struct CutoutBadge {
    pub glyph: char,
    pub size: Option<f32>,
    pub color: Option<Color32>,
}

impl CutoutBadge {
    /// Creates a cutout badge for `glyph`.
    pub fn new(glyph: char) -> Self {
        Self {
            glyph,
            size: None,
            color: None,
        }
    }

    /// Sets explicit badge side length.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets badge tint color.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Paints the badge at `pos` with default sizing.
    pub fn show(self, ui: &Ui, pos: Pos2) -> Rect {
        let size = self.size.unwrap_or(12.0);
        let rect = Rect::from_min_size(pos, Vec2::splat(size));
        let color = self.color.unwrap_or_else(|| ui.tokens().text);
        paint_cutout_badge(ui, rect, self.glyph, color);
        rect
    }
}

/// Tests whether normalized `(gx, gy)` in `[0.0, 1.0]` falls inside the stroke of `glyph`.
fn in_glyph_shape(glyph: char, gx: f32, gy: f32) -> bool {
    if glyph == 'E' {
        let (x0, x1, y0, y1, t, arm) = (0.34, 0.68, 0.22, 0.78, 0.12, 0.63);
        return (x0..x1).contains(&gx)
            && (y0..y1).contains(&gy)
            && (gx < x0 + t || gy < y0 + t || gy > y1 - t || ((gy - 0.5).abs() < t / 2.0 && gx < arm));
    }

    // Distance to line segment helper
    let dist = |ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let dx = bx - ax;
        let dy = by - ay;
        let len_sq = dx * dx + dy * dy;
        if len_sq <= 1e-6 {
            let ex = gx - ax;
            let ey = gy - ay;
            return (ex * ex + ey * ey).sqrt();
        }
        let t = (((gx - ax) * dx + (gy - ay) * dy) / len_sq).clamp(0.0, 1.0);
        let qx = ax + t * dx;
        let qy = ay + t * dy;
        let ex = gx - qx;
        let ey = gy - qy;
        (ex * ex + ey * ey).sqrt()
    };

    let segments: &[(f32, f32, f32, f32)] = match glyph.to_ascii_uppercase() {
        'A' => &[(0.32, 0.78, 0.50, 0.22), (0.50, 0.22, 0.68, 0.78), (0.39, 0.58, 0.61, 0.58)],
        'C' => &[(0.34, 0.22, 0.68, 0.22), (0.34, 0.22, 0.34, 0.78), (0.34, 0.78, 0.68, 0.78)],
        'F' => &[(0.34, 0.22, 0.34, 0.78), (0.34, 0.22, 0.68, 0.22), (0.34, 0.50, 0.60, 0.50)],
        'H' => &[(0.34, 0.22, 0.34, 0.78), (0.66, 0.22, 0.66, 0.78), (0.34, 0.50, 0.66, 0.50)],
        'I' => &[(0.50, 0.22, 0.50, 0.78), (0.38, 0.22, 0.62, 0.22), (0.38, 0.78, 0.62, 0.78)],
        'L' => &[(0.34, 0.22, 0.34, 0.78), (0.34, 0.78, 0.68, 0.78)],
        'T' => &[(0.32, 0.22, 0.68, 0.22), (0.50, 0.22, 0.50, 0.78)],
        'V' => &[(0.32, 0.22, 0.50, 0.78), (0.50, 0.78, 0.68, 0.22)],
        'X' => &[(0.34, 0.22, 0.66, 0.78), (0.66, 0.22, 0.34, 0.78)],
        'Z' => &[(0.34, 0.22, 0.66, 0.22), (0.66, 0.22, 0.34, 0.78), (0.34, 0.78, 0.66, 0.78)],
        _ => &[(0.34, 0.22, 0.34, 0.78), (0.34, 0.22, 0.68, 0.22), (0.34, 0.78, 0.68, 0.78)],
    };

    const THICKNESS: f32 = 0.12;
    segments.iter().any(|&(ax, ay, bx, by)| dist(ax, ay, bx, by) <= THICKNESS / 2.0)
}

/// Generates an 8×8 supersampled cutout mask for `glyph` on a rounded square of `side` pixels.
pub fn badge_mask(glyph: char, side: usize) -> egui::ColorImage {
    let s = side as f32;
    let radius = s * 0.24;

    let in_square = |x: f32, y: f32| {
        let dx = (radius - x).max(x - (s - radius)).max(0.0);
        let dy = (radius - y).max(y - (s - radius)).max(0.0);
        dx * dx + dy * dy <= radius * radius
    };

    const N: usize = 8;
    let pixels = (0..side * side)
        .map(|i| {
            let (px, py) = ((i % side) as f32, (i / side) as f32);
            let hits = (0..N * N)
                .filter(|j| {
                    let x = px + (((j % N) as f32 + 0.5) / N as f32);
                    let y = py + (((j / N) as f32 + 0.5) / N as f32);
                    in_square(x, y) && !in_glyph_shape(glyph, x / s, y / s)
                })
                .count();
            Color32::from_white_alpha((hits * 255 / (N * N)) as u8)
        })
        .collect();

    egui::ColorImage {
        size: [side, side],
        source_size: vec2(s, s),
        pixels,
    }
}

/// Paints a cutout badge into `rect`.
pub fn paint_cutout_badge(ui: &Ui, rect: Rect, glyph: char, color: Color32) {
    let ppp = ui.ctx().pixels_per_point();
    let side = (rect.width() * ppp).round().max(9.0) as usize;

    type Masks = (f32, HashMap<(char, usize), egui::TextureHandle>);
    let id = Id::unique("rusty-ui-cutout-badge-masks");
    let cached = ui.ctx().data_mut(|d| {
        let (scale, masks) = d.get_temp_mut_or_default::<Masks>(id);
        if *scale != ppp {
            *scale = ppp;
            masks.clear();
        }
        masks.get(&(glyph, side)).cloned()
    });

    let tex = cached.unwrap_or_else(|| {
        let mask = badge_mask(glyph, side);
        let t = ui
            .ctx()
            .load_texture("cutout-badge", mask, egui::TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|d| d.get_temp_mut_or_default::<Masks>(id).1.insert((glyph, side), t.clone()));
        t
    });

    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        color,
    );
}

/// Paints a single-line title with an optional following cutout badge.
pub fn title_with_badge(
    ui: &Ui,
    pos: Pos2,
    title: &str,
    badge: Option<char>,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> (Rect, bool) {
    let Some(glyph) = badge else {
        let (r, elided) = text_at_elided(ui, pos, title, font.clone(), color, max_width);
        if elided && color.a() >= 16 {
            tip_if_elided(ui, r, &galley(ui, title, font.clone(), color, max_width), title);
        }
        return (r, elided);
    };

    let ppp = ui.ctx().pixels_per_point();
    let side = (font.size * 0.8 * ppp).round().max(9.0);
    let gap = (side * 0.4).round() / ppp;
    let (r, elided) = text_at_elided(ui, pos, title, font.clone(), color, max_width - (side / ppp) - gap);

    let snap = |v: f32| (v * ppp).round() / ppp;
    let b = Rect::from_min_size(
        pos2(
            snap(r.right() + gap),
            snap(r.center().y - (side / ppp / 2.0)),
        ),
        Vec2::splat(side / ppp),
    );

    paint_cutout_badge(ui, b, glyph, color);

    let union = r.union(b);
    if elided && color.a() >= 16 {
        tip_if_elided(ui, union, &galley(ui, title, font, color, max_width), title);
    }
    (union, elided)
}

// ------------------------------------------------------------------ Keycap

/// Single keyboard keycap badge.
#[derive(Clone, Copy, Debug)]
pub struct Keycap<'a> {
    pub key: &'a str,
    pub height: Option<f32>,
}

impl<'a> Keycap<'a> {
    pub fn new(key: &'a str) -> Self {
        Self { key, height: None }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn show(self, ui: &Ui, right: Pos2) -> f32 {
        keycap(ui, right, self.key)
    }
}

/// Paints a keycap whose right edge is at `right` and returns its left edge x coordinate.
pub fn keycap(ui: &Ui, right: Pos2, key: &str) -> f32 {
    let g = galley(
        ui,
        key,
        typography::semibold(12.5),
        ui.tokens().text,
        200.0,
    );
    let size = vec2((g.size().x + 18.0).max(30.0), 26.0);
    let rect = Rect::from_min_size(pos2(right.x - size.x, right.y - size.y / 2.0), size);

    ui.painter()
        .rect_filled(rect, 7.0, ui.tokens().glass(0.08));
    ui.painter().rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0, ui.tokens().glass(0.12)),
        StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(rect.left() + 2.0, rect.bottom() - 2.0),
            pos2(rect.right() - 2.0, rect.bottom()),
        ),
        2.0,
        colors::shade(0.25),
    );
    ui.painter()
        .galley(rect.center() - g.size() / 2.0, g, ui.tokens().text);

    rect.left()
}

/// Paints a sequence of keycaps from right to left, returning the leftmost x.
pub fn shortcut_keys(ui: &Ui, mut right: Pos2, keys: &[&str]) -> f32 {
    for (i, key) in keys.iter().rev().enumerate() {
        if i > 0 {
            right.x -= 4.0;
        }
        let left = keycap(ui, right, key);
        right.x = left;
    }
    right.x
}

// ------------------------------------------------------------------ StatusBadge

/// Status dot indicator with optional pulsing halo animation.
#[derive(Clone, Copy, Debug)]
pub struct StatusBadge {
    pub color: Color32,
    pub radius: f32,
    pub pulsing: bool,
}

impl StatusBadge {
    pub fn new(color: Color32) -> Self {
        Self {
            color,
            radius: 4.0,
            pulsing: false,
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn pulsing(mut self, pulsing: bool) -> Self {
        self.pulsing = pulsing;
        self
    }

    pub fn show(self, ui: &Ui, center: Pos2) -> Rect {
        paint_status_dot(ui, center, self.radius, self.color, self.pulsing);
        Rect::from_center_size(center, Vec2::splat(self.radius * 2.0))
    }
}

/// Paints a status dot at `center`.
pub fn paint_status_dot(ui: &Ui, center: Pos2, radius: f32, color: Color32, pulsing: bool) {
    if pulsing {
        let time = ui.ctx().input(|i| i.time) as f32;
        ui.ctx().request_repaint();
        let phase = (time * 2.5) % 1.0;
        let pulse_r = radius + (phase * radius * 1.5);
        let alpha = 0.45 * (1.0 - phase);
        ui.painter()
            .circle_filled(center, pulse_r, colors::with_alpha(color, alpha));
    }
    ui.painter().circle_filled(center, radius, color);
}

// ------------------------------------------------------------------ PlayingEqualizer

/// Three animated equalizer bars indicating playback.
#[derive(Clone, Copy, Debug)]
pub struct PlayingEqualizer {
    pub playing: bool,
    pub color: Option<Color32>,
    pub size: Option<Vec2>,
}

impl PlayingEqualizer {
    pub fn new(playing: bool) -> Self {
        Self {
            playing,
            color: None,
            size: None,
        }
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn size(mut self, size: Vec2) -> Self {
        self.size = Some(size);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let size = self.size.unwrap_or(vec2(16.0, 14.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
        let color = self.color.unwrap_or_else(|| ui.tokens().accent);
        let time = ui.ctx().input(|i| i.time);
        paint_equalizer(ui, rect, time, self.playing, color);
        resp
    }
}

/// Stable Id for frame pacing to inspect when equalizer is on-screen.
pub fn equalizer_id() -> Id {
    Id::unique("rusty-ui-equalizer-frame")
}

/// Paints three rounded bars rising and falling at smooth rates.
pub fn paint_equalizer(ui: &Ui, rect: Rect, time: f64, playing: bool, color: Color32) {
    let ctx = ui.ctx();
    let on = animations::anim_bool(ctx, ui.scope_id().with("eq"), playing, 0.35);
    if on > 0.0 {
        let frame = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(equalizer_id(), frame));
    }

    let px = ctx.pixels_per_point();
    let snap = |v: f32| (v * px).round() / px;
    let bar_w = snap((rect.width() * 0.22).max(2.0));
    let gap = snap(bar_w * 0.75);
    let total = bar_w * 3.0 + gap * 2.0;
    let left = snap(rect.center().x - total / 2.0);
    let t = time as f32;

    const WAVES: [(f32, f32, f32); 3] = [(4.1, 2.3, 0.0), (3.3, 5.2, 1.9), (4.7, 2.9, 3.7)];
    for (i, (a, b, off)) in WAVES.into_iter().enumerate() {
        let wave = 0.5 + 0.3 * (t * a + off).sin() + 0.2 * (t * b + off * 1.7).sin();
        let rest = [0.35, 0.60, 0.45][i];
        let amp = rest + (0.30 + 0.70 * wave.clamp(0.0, 1.0) - rest) * on;
        let h = (rect.height() * amp).max(bar_w);
        let x = left + i as f32 * (bar_w + gap);
        let bar = Rect::from_min_max(
            pos2(x, snap(rect.bottom()) - h),
            pos2(x + bar_w, snap(rect.bottom())),
        );
        ui.painter().add(
            egui::epaint::RectShape::filled(bar, bar_w / 2.0, color).with_round_to_pixels(false),
        );
    }
}

// ------------------------------------------------------------------ Avatar

/// Circular or squircle avatar displaying an image, fallback initials, or icon.
#[derive(Clone, Debug)]
pub struct Avatar<'a> {
    name: Option<&'a str>,
    initials: Option<&'a str>,
    image: Option<&'a str>,
    icon: Option<Icon>,
    size: f32,
    radius: Option<f32>,
    squircle: bool,
    accent: Option<Color32>,
}

impl<'a> Default for Avatar<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Avatar<'a> {
    pub fn new() -> Self {
        Self {
            name: None,
            initials: None,
            image: None,
            icon: None,
            size: 36.0,
            radius: None,
            squircle: false,
            accent: None,
        }
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub fn initials(mut self, initials: &'a str) -> Self {
        self.initials = Some(initials);
        self
    }

    pub fn image(mut self, image_url: &'a str) -> Self {
        self.image = Some(image_url);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn squircle(mut self, squircle: bool) -> Self {
        self.squircle = squircle;
        self
    }

    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        let radius = self.radius.unwrap_or(self.size / 2.0);
        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);

        // Attempt image loading
        let mut drew_image = false;
        if let Some(url) = self.image {
            match egui::Image::new(url).load_for_size(ui.ctx(), rect.size()) {
                Ok(egui::load::TexturePoll::Ready { texture }) => {
                    if self.squircle && radius >= 6.0 {
                        paint_squircle_image(
                            ui.painter(),
                            texture.id,
                            rect,
                            radius,
                            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        egui::Image::from_texture(texture)
                            .corner_radius(CornerRadius::same(radius as u8))
                            .paint_at(ui, rect);
                    }
                    drew_image = true;
                }
                _ => {}
            }
        }

        if !drew_image {
            // Draw background fill
            let bg = ui.tokens().glass(0.15);
            if self.squircle {
                ui.painter().rect_filled(rect, radius, bg);
            } else {
                ui.painter().circle_filled(rect.center(), self.size / 2.0, bg);
            }

            // Draw initials or icon
            let derived_initials = if let Some(i) = self.initials {
                Some(i.to_owned())
            } else if let Some(name) = self.name {
                let parts: Vec<&str> = name.split_whitespace().collect();
                if parts.len() >= 2 {
                    let first = parts[0].chars().next().unwrap_or(' ');
                    let second = parts[1].chars().next().unwrap_or(' ');
                    Some(format!("{first}{second}").to_uppercase())
                } else if let Some(first_word) = parts.first() {
                    Some(first_word.chars().take(2).collect::<String>().to_uppercase())
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(initials) = derived_initials {
                let font = typography::semibold((self.size * 0.40).max(11.0));
                let g = galley(ui, &initials, font, accent, f32::INFINITY);
                ui.painter()
                    .galley(rect.center() - g.size() / 2.0, g, accent);
            } else {
                let icon = self.icon.unwrap_or_else(|| icon::USER.into());
                icon_at(ui, rect.center(), icon, self.size * 0.50, accent);
            }
        }

        resp
    }
}

// ------------------------------------------------------------------ SpinningDisc

/// Vinyl platter disc with grooves, label, and smooth angular integration.
#[derive(Clone, Debug)]
pub struct SpinningDisc<'a> {
    radius: f32,
    playing: bool,
    speed: f32,
    tint: Color32,
    id_source: Option<Id>,
    label_text: Option<&'a str>,
}

impl<'a> Default for SpinningDisc<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> SpinningDisc<'a> {
    pub fn new() -> Self {
        Self {
            radius: 32.0,
            playing: false,
            speed: 3.49, // ~33 RPM
            tint: Color32::WHITE,
            id_source: None,
            label_text: None,
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub fn tint(mut self, tint: Color32) -> Self {
        self.tint = tint;
        self
    }

    pub fn id_source(mut self, id_source: impl Hash + std::fmt::Debug) -> Self {
        self.id_source = Some(Id::unique("spinning-disc").with(id_source));
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label_text = Some(label);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.radius * 2.0), Sense::hover());
        let id = self
            .id_source
            .unwrap_or_else(|| resp.id.with("spinning-disc"));

        let now = ui.ctx().input(|i| i.time);

        let angle = ui.ctx().data_mut(|d| {
            let state = d.get_temp_mut_or_insert_with(id, || (now, 0.0f32));
            if self.playing {
                let dt = (now - state.0).clamp(0.0, 0.1) as f32;
                state.1 = (state.1 + dt * self.speed) % std::f32::consts::TAU;
                state.0 = now;
            } else {
                state.0 = now;
            }
            state.1
        });

        if self.playing {
            ui.ctx().request_repaint();
        }

        paint_disc_with_label(ui, rect.center(), self.radius, angle, self.tint, self.label_text);
        resp
    }
}

/// Paints a vinyl platter with concentric sound grooves, a center label, and a spindle hole.
pub fn paint_disc(ui: &Ui, center: Pos2, r: f32, angle: f32, tint: Color32) {
    paint_disc_with_label(ui, center, r, angle, tint, None);
}

/// Paints a vinyl platter with concentric sound grooves, a center label (optionally rendering label text), and a spindle hole.
pub fn paint_disc_with_label(
    ui: &Ui,
    center: Pos2,
    r: f32,
    angle: f32,
    tint: Color32,
    label_text: Option<&str>,
) {
    // 1. Vinyl base platter
    ui.painter()
        .circle_filled(center, r, Color32::from_gray(18));

    // 2. Concentric grooves
    const GROOVES: [f32; 4] = [0.88, 0.76, 0.64, 0.52];
    for frac in GROOVES {
        ui.painter().circle_stroke(
            center,
            r * frac,
            Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 12)),
        );
    }

    // 3. Center label disc
    let label_r = r * 0.38;
    let label_c = colors::lerp_color(ui.tokens().accent, tint, 0.2);
    ui.painter().circle_filled(center, label_r, label_c);

    // Subtle radial lines showing rotation on the label
    let (s, c) = angle.sin_cos();
    let marker_p = center + vec2(c * label_r * 0.7, s * label_r * 0.7);
    ui.painter().circle_filled(
        marker_p,
        label_r * 0.16,
        Color32::from_rgba_unmultiplied(255, 255, 255, 60),
    );

    // Render center label text if requested and disc radius is large enough
    if let Some(text) = label_text {
        if !text.is_empty() && r >= 24.0 {
            let font_size = (label_r * 0.32).clamp(7.5, 13.0);
            let font = typography::semibold(font_size);
            let text_color = colors::on_fill(label_c);
            let g = galley(ui, text, font, text_color, label_r * 1.7);
            let text_pos = pos2(
                center.x - g.size().x / 2.0,
                center.y - label_r * 0.5 - g.size().y / 2.0,
            );
            ui.painter().galley(text_pos, g, text_color);
        }
    }

    // 4. Center spindle hole
    ui.painter()
        .circle_filled(center, (r * 0.08).max(2.0), Color32::from_gray(8));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinning_disc_with_label_renders_cleanly() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            SpinningDisc::new().radius(32.0).label("Side A").show(ui);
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

    #[test]
    fn segmented_outline_chip_renders_cleanly_with_extreme_radius() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            Chip::new("Filter", true)
                .style(ChipStyle::Outline)
                .radius(500.0)
                .segment_first(true)
                .show(ui);
            Chip::new("Middle", false)
                .style(ChipStyle::Outline)
                .radius(f32::NAN)
                .show(ui);
            Chip::new("Last", false)
                .style(ChipStyle::Outline)
                .radius(16.0)
                .segment_last(true)
                .show(ui);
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
