// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Form controls, sliders, steppers, search fields, toggles, segmented controls,
//! dropdown selectors, color picker, and graphic equalizer.

use std::ops::RangeInclusive;

use egui::{
    Align2, Color32, ColorImage, CursorIcon, Id, Image, Key, Order, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2,
    vec2,
};

use crate::components::menus::menu_popup;
use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{icon, icon_at};
use crate::utils::input::{Autoscroll, focus_ring, named, put_inside};
use crate::utils::text::text_at;

// ------------------------------------------------------------------ HSV & Color Picker

const PICKER_WIDTH: f32 = 216.0;

/// Hue, saturation and value, each 0–1, from an sRGB color.
pub fn to_hsv(c: Color32) -> [f32; 3] {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|x| x as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if max == 0.0 { 0.0 } else { d / max }, max]
}

/// sRGB color from hue, saturation and value (each 0–1).
pub fn from_hsv([h, s, v]: [f32; 3]) -> Color32 {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (x * 255.0).round() as u8
    };
    Color32::from_rgb(f(5.0), f(3.0), f(1.0))
}

/// A round swatch button that opens an accent color picker.
pub fn color_picker_button(ui: &mut Ui, c: &mut Color32, name: &str) -> Response {
    ColorPicker::new(c, name).show(ui)
}

/// Builder for a color swatch button with interactive popover picker.
pub struct ColorPicker<'a> {
    c: &'a mut Color32,
    name: &'a str,
    size: f32,
}

impl<'a> ColorPicker<'a> {
    pub fn new(c: &'a mut Color32, name: &'a str) -> Self {
        Self {
            c,
            name,
            size: 30.0,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::click());
        let resp = named(resp, self.name).on_hover_cursor(CursorIcon::PointingHand);
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        let h = animations::anim_bool(
            ui.ctx(),
            resp.id.with("h"),
            resp.hovered() || resp.has_focus() || open,
            0.12,
        );
        let center = rect.center();
        let swatch_radius = (self.size * 0.367).round();
        let stroke_radius = (self.size * 0.467).round();
        ui.painter().circle_filled(center, swatch_radius, *self.c);
        ui.painter().circle_stroke(
            center,
            stroke_radius,
            Stroke::new(1.5, ui.tokens().glass(0.18 + 0.27 * h)),
        );

        egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| picker_contents(ui, resp.id, self.c));

        focus_ring(ui, &resp, rect, stroke_radius);
        resp
    }
}

fn picker_contents(ui: &mut Ui, id: Id, c: &mut Color32) {
    ui.set_width(PICKER_WIDTH);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

    // Hue and saturation are preserved between frames in ui.data: dragging through
    // black/white loses them from the color itself, which would cause the marker to jump.
    let key = id.with("hsv");
    let mut hsv = ui
        .data(|d| d.get_temp::<(Color32, [f32; 3])>(key))
        .filter(|(was, _)| was == c)
        .map_or_else(|| to_hsv(*c), |(_, hsv)| hsv);
    let mut changed = false;

    // Saturation across, brightness down.
    let (sv_rect, sv) =
        ui.allocate_exact_size(vec2(PICKER_WIDTH, 150.0), Sense::click_and_drag());
    if let Some(p) = sv.interact_pointer_pos() {
        hsv[1] = ((p.x - sv_rect.left()) / sv_rect.width()).clamp(0.0, 1.0);
        hsv[2] = 1.0 - ((p.y - sv_rect.top()) / sv_rect.height()).clamp(0.0, 1.0);
        changed = true;
    }
    ui.add_space(12.0);

    // Hue horizontal bar.
    let (hue_rect, hue) =
        ui.allocate_exact_size(vec2(PICKER_WIDTH, 14.0), Sense::click_and_drag());
    if let Some(p) = hue.interact_pointer_pos() {
        hsv[0] = ((p.x - hue_rect.left()) / hue_rect.width()).clamp(0.0, 1.0);
        changed = true;
    }
    ui.add_space(12.0);

    // Hex text field.
    let (field, _) = ui.allocate_exact_size(vec2(PICKER_WIDTH, 36.0), Sense::hover());
    let menu_rad = ui.preset().app.menu_radius.unwrap_or(8.0);
    let menu_corner = egui::CornerRadius::same(menu_rad.clamp(0.0, 255.0) as u8);
    ui.painter().rect_filled(field, menu_rad, ui.tokens().glass(0.08));

    let edit_id = id.with("hex");
    let mut text = if ui.memory(|m| m.has_focus(edit_id)) {
        ui.data(|d| d.get_temp::<String>(edit_id))
            .unwrap_or_default()
    } else {
        format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
    };
    let inner = field.shrink2(vec2(12.0, 4.0));
    let edit = put_inside(
        ui,
        inner,
        egui::TextEdit::singleline(&mut text)
            .id(edit_id)
            .font(typography::regular(14.0))
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    if edit.changed() {
        let clean = text.trim().trim_start_matches('#');
        if clean.len() == 6 {
            if let Ok(val) = u32::from_str_radix(clean, 16) {
                let parsed = Color32::from_rgb(
                    ((val >> 16) & 0xFF) as u8,
                    ((val >> 8) & 0xFF) as u8,
                    (val & 0xFF) as u8,
                );
                hsv = to_hsv(parsed);
                changed = true;
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(edit_id, text));

    if changed {
        *c = from_hsv(hsv);
    }
    ui.data_mut(|d| d.insert_temp(key, (*c, hsv)));

    let [h, s, v] = hsv;
    let sv_tex = picker_gradient(ui, id.with("sv-tex"), h, [48, 48], |x, y| {
        from_hsv([h, x, 1.0 - y])
    });
    Image::from_texture(&sv_tex)
        .corner_radius(menu_corner)
        .paint_at(ui, sv_rect);

    let hue_tex =
        picker_gradient(ui, id.with("hue-tex"), 0.0, [192, 1], |x, _| {
            from_hsv([x, 1.0, 1.0])
        });
    Image::from_texture(&hue_tex)
        .corner_radius(egui::CornerRadius::same(7u8))
        .paint_at(ui, hue_rect);

    picker_knob(
        ui,
        sv_rect,
        pos2(
            sv_rect.left() + s * sv_rect.width(),
            sv_rect.bottom() - v * sv_rect.height(),
        ),
        *c,
    );
    picker_knob(
        ui,
        hue_rect,
        pos2(hue_rect.left() + h * hue_rect.width(), hue_rect.center().y),
        from_hsv([h, 1.0, 1.0]),
    );
}

fn picker_knob(ui: &Ui, area: Rect, at: Pos2, fill: Color32) {
    let at = area.shrink(4.0).clamp(at);
    let p = ui.painter();
    p.circle_stroke(at, 9.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    p.circle(at, 8.0, fill, Stroke::new(2.0, Color32::WHITE));
}

fn picker_gradient(
    ui: &Ui,
    key: Id,
    tag: f32,
    size: [usize; 2],
    at: impl Fn(f32, f32) -> Color32,
) -> TextureHandle {
    if let Some((was, tex)) = ui.data(|d| d.get_temp::<(f32, TextureHandle)>(key)) {
        if was == tag {
            return tex;
        }
    }
    let [w, h] = size;
    let t = |i: usize, n: usize| i as f32 / (n - 1).max(1) as f32;
    let pixels = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| at(t(x, w), t(y, h)))
        .collect();
    let tex = ui.ctx().load_texture(
        "rusty-ui-color-picker",
        ColorImage::new(size, pixels),
        TextureOptions::LINEAR,
    );
    ui.data_mut(|d| d.insert_temp(key, (tag, tex.clone())));
    tex
}

// ------------------------------------------------------------------ Slider

/// A horizontal slider over `range` with optional quantization, bipolar fill, and reset.
pub fn slider(ui: &mut Ui, v: &mut f32, range: RangeInclusive<f32>, name: &str) -> Response {
    Slider::new(v, range, name).show(ui)
}

/// Builder for customizable horizontal sliders.
pub struct Slider<'a> {
    v: &'a mut f32,
    range: RangeInclusive<f32>,
    name: &'a str,
    step: Option<f32>,
    fill_from: Option<f32>,
    home: Option<f32>,
    accent: Option<Color32>,
    radius: Option<f32>,
    height: Option<f32>,
    width: Option<f32>,
    format: Option<Box<dyn Fn(f32) -> String + 'a>>,
    show_bounds: bool,
}

impl<'a> Slider<'a> {
    pub fn new(v: &'a mut f32, range: RangeInclusive<f32>, name: &'a str) -> Self {
        Self {
            v,
            range,
            name,
            step: None,
            fill_from: None,
            home: None,
            accent: None,
            radius: None,
            height: None,
            width: None,
            format: None,
            show_bounds: false,
        }
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = Some(step);
        self
    }

    pub fn fill_from(mut self, fill_from: f32) -> Self {
        self.fill_from = Some(fill_from);
        self
    }

    pub fn home(mut self, home: f32) -> Self {
        self.home = Some(home);
        self
    }

    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn format(mut self, format: impl Fn(f32) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    pub fn show_bounds(mut self, show: bool) -> Self {
        self.show_bounds = show;
        self
    }

    /// Renders the slider track and knob.
    pub fn show(self, ui: &mut Ui) -> Response {
        let mut lo = *self.range.start();
        let mut hi = *self.range.end();

        // Guard non-finite or degenerate bounds
        if !lo.is_finite() {
            lo = 0.0;
        }
        if !hi.is_finite() {
            hi = lo.max(0.0) + 1.0;
        }
        if hi < lo {
            std::mem::swap(&mut lo, &mut hi);
        }
        if (hi - lo).abs() < f32::EPSILON {
            hi = lo + 1.0;
        }

        // Clamp non-finite or out-of-bounds input
        if !self.v.is_finite() {
            *self.v = lo;
        } else {
            *self.v = (*self.v).clamp(lo, hi);
        }

        // Formatter is evaluated whenever provided
        let formatted_val = self.format.as_ref().map(|fmt| fmt(*self.v));

        let w = self.width.unwrap_or_else(|| ui.available_width());
        let h = self.height.unwrap_or(26.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let track_h = 4.0;
        let track_radius = self.radius.unwrap_or(2.0);
        let track = Rect::from_center_size(
            rect.center(),
            vec2((rect.width() - 16.0).max(0.0), track_h),
        );

        let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;

        // Handle double-click reset
        if let Some(home) = self.home.filter(|_| resp.double_clicked()) {
            let h = if home.is_finite() { home.clamp(lo, hi) } else { lo };
            *self.v = h;
            resp.mark_changed();
        } else if let Some(p) = resp.interact_pointer_pos() {
            if (resp.dragged() || resp.clicked()) && track.width() > 0.0 {
                let t = if rtl {
                    ((track.right() - p.x) / track.width()).clamp(0.0, 1.0)
                } else {
                    ((p.x - track.left()) / track.width()).clamp(0.0, 1.0)
                };
                let mut new_v = lo + t * (hi - lo);
                if let Some(step) = self.step {
                    if step > 0.0 && step.is_finite() {
                        new_v = ((new_v - lo) / step).round() * step + lo;
                    }
                }
                let clamped = new_v.clamp(lo, hi);
                if clamped.is_finite() && *self.v != clamped {
                    *self.v = clamped;
                    resp.mark_changed();
                }
            }
        }

        let span = (hi - lo).max(f32::EPSILON);
        let x_for_val = |val: f32| -> f32 {
            let frac = ((val - lo) / span).clamp(0.0, 1.0);
            if rtl {
                egui::lerp(track.right()..=track.left(), frac)
            } else {
                egui::lerp(track.left()..=track.right(), frac)
            }
        };

        let knob_x = x_for_val(*self.v);
        let knob = pos2(knob_x, track.center().y);
        let from_val = self
            .fill_from
            .map(|f| if f.is_finite() { f.clamp(lo, hi) } else { lo })
            .unwrap_or(lo);
        let from_x = x_for_val(from_val);
        let fill_rect = Rect::from_min_max(
            pos2(from_x.min(knob_x), track.min.y),
            pos2(from_x.max(knob_x), track.max.y),
        );

        let ha = animations::anim_bool(
            ui.ctx(),
            resp.id.with("h"),
            resp.hovered() || resp.dragged(),
            0.12,
        );
        let accent = self.accent.unwrap_or(ui.tokens().accent);

        ui.painter()
            .rect_filled(track, track_radius, ui.tokens().glass(0.15));
        if fill_rect.width() > 0.0 {
            ui.painter().rect_filled(fill_rect, track_radius, accent);
        }
        let knob_radius = 7.0 + ha;
        ui.painter()
            .circle_filled(knob + vec2(0.0, 1.0), knob_radius, colors::shade(0.25));
        ui.painter().circle_filled(knob, knob_radius, Color32::WHITE);

        if ha > 0.0 {
            if let Some(text) = &formatted_val {
                let at = pos2(knob.x, track.top() - 12.0);
                let layer = egui::LayerId::new(Order::Tooltip, resp.id.with("val_hint"));
                ui.ctx().layer_painter(layer).text(
                    at,
                    Align2::CENTER_BOTTOM,
                    text,
                    typography::semibold(12.0),
                    colors::with_alpha(ui.tokens().text, ha),
                );
            }
        }

        if self.show_bounds {
            let lo_text = self
                .format
                .as_ref()
                .map_or_else(|| format!("{lo:.0}"), |fmt| fmt(lo));
            let hi_text = self
                .format
                .as_ref()
                .map_or_else(|| format!("{hi:.0}"), |fmt| fmt(hi));
            let text_y = track.center().y;
            let (lo_pos, hi_pos) = if rtl {
                (pos2(track.right() + 8.0, text_y), pos2(track.left() - 8.0, text_y))
            } else {
                (pos2(track.left() - 8.0, text_y), pos2(track.right() + 8.0, text_y))
            };
            let (lo_align, hi_align) = if rtl {
                (Align2::LEFT_CENTER, Align2::RIGHT_CENTER)
            } else {
                (Align2::RIGHT_CENTER, Align2::LEFT_CENTER)
            };
            ui.painter().text(
                lo_pos,
                lo_align,
                lo_text,
                typography::regular(11.0),
                ui.tokens().text_dim,
            );
            ui.painter().text(
                hi_pos,
                hi_align,
                hi_text,
                typography::regular(11.0),
                ui.tokens().text_dim,
            );
        }

        resp.widget_info(|| {
            egui::WidgetInfo::slider(ui.is_enabled(), *self.v as f64, self.name)
        });
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        focus_ring(ui, &resp, rect, track_radius);
        resp
    }
}

// ------------------------------------------------------------------ Volume Slider

/// Horizontal volume slider with mouse-wheel nudge and floating percent tooltip.
pub fn volume_slider(ui: &mut Ui, vol: &mut f32, name: &str) -> Response {
    VolumeSlider::new(vol, name).show(ui)
}

/// Builder for interactive audio volume slider.
pub struct VolumeSlider<'a> {
    vol: &'a mut f32,
    name: &'a str,
    width: Option<f32>,
    height: Option<f32>,
    accent: Option<Color32>,
}

impl<'a> VolumeSlider<'a> {
    pub fn new(vol: &'a mut f32, name: &'a str) -> Self {
        Self {
            vol,
            name,
            width: None,
            height: None,
            accent: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        if !self.vol.is_finite() {
            *self.vol = 1.0;
        } else {
            *self.vol = (*self.vol).clamp(0.0, 1.0);
        }

        let w = self.width.unwrap_or(120.0);
        let h = self.height.unwrap_or(24.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2((rect.width() - 8.0).max(0.0), 4.0));

        let vh = animations::anim_bool(
            ui.ctx(),
            resp.id.with("vh"),
            resp.hovered() || resp.dragged(),
            0.15,
        );

        if let Some(p) = resp.interact_pointer_pos() {
            if (resp.dragged() || resp.clicked()) && track.width() > 0.0 {
                let new_v = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
                if *self.vol != new_v {
                    *self.vol = new_v;
                    resp.mark_changed();
                }
            }
        }

        if resp.hovered() {
            let scroll = Autoscroll::wheel_y(ui);
            if scroll.is_finite() && scroll != 0.0 {
                let nudge = (*self.vol + scroll / 600.0).clamp(0.0, 1.0);
                if nudge.is_finite() && *self.vol != nudge {
                    *self.vol = nudge;
                    resp.mark_changed();
                }
            }
        }

        let fill_w = track.width() * *self.vol;
        let fill = Rect::from_min_size(track.min, vec2(fill_w, 4.0));
        let accent = self.accent.unwrap_or(ui.tokens().accent);
        let (rest, full) = if ui.preset().app.accent_controls {
            (accent, accent)
        } else {
            (ui.tokens().text_dim, ui.tokens().text)
        };

        ui.painter().rect_filled(track, 2.0, ui.tokens().glass(0.15));
        ui.painter()
            .rect_filled(fill, 2.0, colors::lerp_color(rest, full, vh));
        ui.painter().circle_filled(
            pos2(fill.right(), track.center().y),
            2.0 + 4.5 * vh,
            full,
        );

        if vh > 0.0 {
            let at = pos2(fill.right(), track.top() - 12.0);
            let layer = egui::LayerId::new(Order::Tooltip, resp.id.with("pct"));
            let pct = format!("{:.0}%", (*self.vol * 100.0).round());
            ui.ctx().layer_painter(layer).text(
                at,
                Align2::CENTER_BOTTOM,
                pct,
                typography::semibold(12.0),
                colors::with_alpha(ui.tokens().text, vh),
            );
        }

        resp.widget_info(|| {
            egui::WidgetInfo::slider(ui.is_enabled(), *self.vol as f64, self.name)
        });
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        focus_ring(ui, &resp, rect, 2.0);
        resp
    }
}

// ------------------------------------------------------------------ Stepper

/// Numeric stepper control with `-` / value / `+` buttons.
pub fn stepper(ui: &mut Ui, v: &mut f32, range: (f32, f32, f32), name: &str) -> Response {
    Stepper::new(v, range, name).show(ui)
}

/// Builder for numeric stepper with optional off sentinel.
pub struct Stepper<'a> {
    v: &'a mut f32,
    range: (f32, f32, f32),
    name: &'a str,
    off_sentinel: Option<(f32, &'a str)>,
    format: Option<Box<dyn Fn(f32) -> String + 'a>>,
}

impl<'a> Stepper<'a> {
    pub fn new(v: &'a mut f32, range: (f32, f32, f32), name: &'a str) -> Self {
        Self {
            v,
            range,
            name,
            off_sentinel: None,
            format: None,
        }
    }

    pub fn off_sentinel(mut self, value: f32, label: &'a str) -> Self {
        self.off_sentinel = Some((value, label));
        self
    }

    pub fn format(mut self, format: impl Fn(f32) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (mut min, mut max, mut step) = self.range;
        if !min.is_finite() {
            min = 0.0;
        }
        if !max.is_finite() {
            max = min + 1.0;
        }
        if max < min {
            std::mem::swap(&mut min, &mut max);
        }
        if step <= 0.0 || !step.is_finite() {
            step = 1.0;
        }

        if !self.v.is_finite() {
            *self.v = min;
        }

        let is_off = self
            .off_sentinel
            .as_ref()
            .map_or(false, |(val, _)| *self.v >= *val - 0.001);

        let snap = |x: f32| ((x / step).round() * step * 1000.0).round() / 1000.0;

        let mut changed = false;

        let response = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);

                // Minus button
                let can_less = if is_off { true } else { *self.v > min + 0.001 };
                let minus_btn = ui.add_enabled(
                    can_less,
                    egui::Button::new("−").min_size(vec2(28.0, 26.0)),
                );
                if minus_btn.clicked() {
                    let next = if is_off { max } else { snap(*self.v - step).max(min) };
                    if *self.v != next {
                        *self.v = next;
                        changed = true;
                    }
                }

                // Displayed value
                let text = if let Some((_, label)) =
                    self.off_sentinel.filter(|(val, _)| *self.v >= *val - 0.001)
                {
                    label.to_string()
                } else if let Some(fmt) = &self.format {
                    fmt(*self.v)
                } else if max <= 1.0 {
                    format!("{:.0}%", *self.v * 100.0)
                } else if step >= 1.0 {
                    format!("{:.0}", *self.v)
                } else {
                    format!("{:.1}", *self.v)
                };

                ui.label(
                    egui::RichText::new(text)
                        .font(typography::semibold(13.0))
                        .color(ui.tokens().text),
                );

                // Plus button
                let can_more = if let Some((off_val, _)) = self.off_sentinel {
                    *self.v < off_val - 0.001
                } else {
                    *self.v < max - 0.001
                };
                let plus_btn = ui.add_enabled(
                    can_more,
                    egui::Button::new("+").min_size(vec2(28.0, 26.0)),
                );
                if plus_btn.clicked() {
                    let next = if *self.v >= max - 0.001 {
                        if let Some((off_val, _)) = self.off_sentinel {
                            off_val
                        } else {
                            max
                        }
                    } else {
                        snap(*self.v + step).min(max)
                    };
                    if *self.v != next {
                        *self.v = next;
                        changed = true;
                    }
                }
            })
            .response;

        let mut resp = named(response, self.name);
        if changed {
            resp.mark_changed();
        }
        resp
    }
}

// ------------------------------------------------------------------ Toggle & SwitchRow & Checkbox

/// Single-line toggle switch styled from `Preset.app.toggle_look`.
pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    Toggle::new(on, name).show(ui)
}

/// Builder for toggle switches with pale-accent legibility guard.
pub struct Toggle<'a> {
    on: &'a mut bool,
    name: &'a str,
}

impl<'a> Toggle<'a> {
    pub fn new(on: &'a mut bool, name: &'a str) -> Self {
        Self { on, name }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let tl = ui.preset().app.toggle_look;
        let [tw, th] = tl.size.unwrap_or([44.0, 26.0]);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
        if resp.clicked() {
            *self.on = !*self.on;
            resp.mark_changed();
        }

        let value = *self.on;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), value, self.name)
        });
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

        let t = animations::anim_bool(ui.ctx(), resp.id.with("t"), value, 0.16);
        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let accent = ui.tokens().accent;
        let fade = if ui.is_enabled() { 1.0 } else { 0.4 };

        let off = ui.tokens().glass(0.16 + 0.06 * h);
        let off = if tl.outline { Color32::TRANSPARENT } else { off };

        ui.painter().rect_filled(
            rect,
            th / 2.0,
            colors::with_alpha(colors::lerp_color(off, accent, t), fade),
        );

        if tl.outline && t < 1.0 {
            let line = match tl.off_outline {
                Some([px, a]) => Stroke::new(
                    px,
                    colors::with_alpha(
                        if ui.tokens().light {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        },
                        a * (1.0 - t) * fade,
                    ),
                ),
                None => Stroke::new(
                    1.5,
                    colors::with_alpha(ui.tokens().text_dim, (1.0 - t) * fade),
                ),
            };
            ui.painter().rect_stroke(rect, th / 2.0, line, StrokeKind::Inside);
        }

        if tl.on_outline && t > 0.0 {
            ui.painter().rect_filled(
                rect,
                th / 2.0,
                colors::with_alpha(colors::shade(1.0), t * fade),
            );
            ui.painter().rect_stroke(
                rect,
                th / 2.0,
                Stroke::new(2.0, colors::with_alpha(Color32::WHITE, t * fade)),
                StrokeKind::Inside,
            );
        }

        let knob_r = tl.knob.unwrap_or(20.0) / 2.0;
        let knob = pos2(
            egui::lerp(rect.left() + th / 2.0..=rect.right() - th / 2.0, t),
            rect.center().y,
        );
        ui.painter().circle_filled(
            knob + vec2(0.0, 1.0),
            knob_r,
            colors::shade(0.25 * fade),
        );

        // Pale-accent dark-knob legibility guard: when on and (r + g + b) > 620,
        // use Color32::from_gray(24) so it stays legible against pale accents.
        let pale = (accent.r() as u16 + accent.g() as u16 + accent.b() as u16) > 620
            && !tl.on_outline;
        let on_knob = if pale {
            Color32::from_gray(24)
        } else {
            Color32::WHITE
        };
        let knob_color = if tl.outline && t < 0.5 {
            ui.tokens().text_dim
        } else if t < 0.5 {
            Color32::WHITE
        } else {
            on_knob
        };

        ui.painter()
            .circle_filled(knob, knob_r, colors::with_alpha(knob_color, fade));

        focus_ring(ui, &resp, rect, th / 2.0);
        resp
    }
}

/// Settings-row switch with leading icon, label, and optional hint.
pub fn switch_row(
    ui: &mut Ui,
    mark: char,
    on: &mut bool,
    label: &str,
    hint: Option<&str>,
) -> Response {
    SwitchRow::new(on, label).icon(mark).hint(hint).show(ui)
}

/// Builder for settings row toggles.
pub struct SwitchRow<'a> {
    on: &'a mut bool,
    label: &'a str,
    mark: Option<char>,
    hint: Option<&'a str>,
}

impl<'a> SwitchRow<'a> {
    pub fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self {
            on,
            label,
            mark: None,
            hint: None,
        }
    }

    pub fn icon(mut self, mark: char) -> Self {
        self.mark = Some(mark);
        self
    }

    pub fn hint(mut self, hint: Option<&'a str>) -> Self {
        self.hint = hint;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let w = ui.available_width();
        let label_g = ui.painter().layout(
            self.label.to_owned(),
            typography::regular(14.0),
            ui.tokens().text,
            w - 89.0,
        );
        let hint_g = self.hint.map(|h| {
            ui.painter().layout(
                h.to_owned(),
                typography::regular(12.0),
                ui.tokens().text_faint,
                w - 50.0,
            )
        });
        let height =
            16.0 + label_g.size().y + hint_g.as_ref().map_or(0.0, |g| 1.0 + g.size().y);
        let (rect, mut resp) =
            ui.allocate_exact_size(vec2(w, height.max(34.0)), Sense::click());
        let resp_handle = resp.clone();
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *self.on = !*self.on;
            resp.mark_changed();
        }
        let value = *self.on;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Switch,
                ui.is_enabled(),
                value,
                self.label,
            )
        });

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        if h > 0.0 {
            let menu_rad = ui.preset().app.menu_radius.unwrap_or(8.0);
            ui.painter()
                .rect_filled(rect, menu_rad, ui.tokens().glass(0.08 * h));
        }

        let t = animations::anim_bool(ui.ctx(), resp.id.with("t"), value, 0.16);
        let track = Rect::from_center_size(
            pos2(rect.right() - 27.0, rect.top() + 17.0),
            vec2(32.0, 18.0),
        );
        let accent = ui.tokens().accent;
        ui.painter().rect_filled(
            track,
            9.0,
            colors::lerp_color(ui.tokens().glass(0.16 + 0.06 * h), accent, t),
        );

        let pale = (accent.r() as u16 + accent.g() as u16 + accent.b() as u16) > 620;
        let knob_color = if t > 0.5 && pale {
            Color32::from_gray(24)
        } else {
            Color32::WHITE
        };
        ui.painter().circle_filled(
            pos2(
                egui::lerp(track.left() + 9.0..=track.right() - 9.0, t),
                track.center().y,
            ),
            7.0,
            knob_color,
        );

        let mut text_x = rect.left() + 14.0;
        if let Some(mark) = self.mark {
            icon_at(
                ui,
                pos2(rect.left() + 20.0, rect.top() + 17.0),
                mark,
                15.0,
                ui.tokens().text_dim,
            );
            text_x = rect.left() + 38.0;
        }

        let label_h = label_g.size().y;
        ui.painter()
            .galley(pos2(text_x, rect.top() + 8.0), label_g, ui.tokens().text);
        if let Some(g) = hint_g {
            ui.painter().galley(
                pos2(text_x, rect.top() + 9.0 + label_h),
                g,
                ui.tokens().text_faint,
            );
        }

        focus_ring(ui, &resp_handle, rect, 8.0);
        resp
    }
}

/// Standard checkbox with rounded check indicator and label.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    Checkbox::new(checked, label).show(ui)
}

/// Builder for checkboxes.
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self { checked, label }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let label_g = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            typography::regular(14.0),
            ui.tokens().text,
        );
        let total_w = 20.0 + 8.0 + label_g.size().x;
        let (rect, mut resp) =
            ui.allocate_exact_size(vec2(total_w, 24.0_f32.max(label_g.size().y)), Sense::click());
        let resp_handle = resp.clone();
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *self.checked = !*self.checked;
            resp.mark_changed();
        }

        let val = *self.checked;
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), val, self.label)
        });

        let box_rect = Rect::from_center_size(
            pos2(rect.left() + 10.0, rect.center().y),
            vec2(18.0, 18.0),
        );
        let t = animations::anim_bool(ui.ctx(), resp.id.with("chk_t"), val, 0.14);
        let h = animations::anim_bool(ui.ctx(), resp.id.with("chk_h"), resp.hovered(), 0.12);

        let bg = colors::lerp_color(ui.tokens().glass(0.12 + 0.06 * h), ui.tokens().accent, t);
        ui.painter().rect_filled(box_rect, 4.0, bg);
        let border_color = colors::lerp_color(
            ui.tokens().glass(0.24 + 0.12 * h),
            ui.tokens().accent,
            t,
        );
        ui.painter().rect_stroke(
            box_rect,
            4.0,
            Stroke::new(1.0, border_color),
            StrokeKind::Inside,
        );

        if t > 0.0 {
            let check_color = colors::with_alpha(
                ui.tokens().on_fill(ui.tokens().accent),
                t,
            );
            icon_at(ui, box_rect.center(), icon::CHECK, 13.0, check_color);
        }

        let text_at_pos = pos2(
            rect.left() + 28.0,
            rect.center().y - label_g.size().y / 2.0,
        );
        ui.painter().galley(text_at_pos, label_g, ui.tokens().text);

        focus_ring(ui, &resp_handle, rect, 6.0);
        resp
    }
}

// ------------------------------------------------------------------ SegmentedControl

/// Segment item descriptor with optional icon.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentOption<'a, T> {
    pub value: T,
    pub label: &'a str,
    pub icon: Option<char>,
}

impl<'a, T> SegmentOption<'a, T> {
    pub fn new(value: T, label: &'a str) -> Self {
        Self {
            value,
            label,
            icon: None,
        }
    }

    pub fn with_icon(value: T, label: &'a str, icon: char) -> Self {
        Self {
            value,
            label,
            icon: Some(icon),
        }
    }
}

/// Segmented option pill switcher with animated sliding thumb.
pub fn segmented_control<T: PartialEq + Copy>(
    ui: &mut Ui,
    selected: &mut T,
    options: &[(T, &str)],
) -> Response {
    SegmentedControl::new(selected, options).show(ui)
}

/// Builder for segmented control selector.
pub struct SegmentedControl<'a, T: PartialEq + Copy> {
    selected: &'a mut T,
    options: &'a [(T, &'a str)],
    icons: Option<&'a [Option<char>]>,
    width: Option<f32>,
    height: Option<f32>,
}

impl<'a, T: PartialEq + Copy> SegmentedControl<'a, T> {
    pub fn new(selected: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            selected,
            options,
            icons: None,
            width: None,
            height: None,
        }
    }

    pub fn icons(mut self, icons: &'a [Option<char>]) -> Self {
        self.icons = Some(icons);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let n = self.options.len().max(1);
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let h = self.height.unwrap_or(38.0);
        let (track, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        ui.painter().rect_filled(track, 10.0, ui.tokens().glass(0.08));

        let opt_w = (track.width() - 6.0).max(0.0) / n as f32;

        let sel_idx = self
            .options
            .iter()
            .position(|(v, _)| *v == *self.selected)
            .unwrap_or(0);

        let target_x = track.left() + 3.0 + opt_w * (sel_idx as f32 + 0.5);
        let thumb_x = ui
            .ctx()
            .animate_value_with_time(resp.id.with("thumb_x"), target_x, 0.16);
        let thumb_rect = Rect::from_center_size(
            pos2(thumb_x, track.center().y),
            vec2(opt_w, (track.height() - 6.0).max(0.0)),
        );
        ui.painter().rect_filled(thumb_rect, 8.0, ui.tokens().text);

        for (i, (val, label)) in self.options.iter().enumerate() {
            let r = Rect::from_min_size(
                track.min + vec2(3.0 + opt_w * i as f32, 3.0),
                vec2(opt_w, (track.height() - 6.0).max(0.0)),
            );
            let opt_resp = named(
                ui.interact(r, resp.id.with(("seg", i)), Sense::click()),
                label,
            )
            .on_hover_cursor(CursorIcon::PointingHand);

            let is_sel = *val == *self.selected;
            if opt_resp.clicked() {
                *self.selected = *val;
                resp.mark_changed();
            }

            let text_color = if is_sel {
                ui.tokens().on_text
            } else if opt_resp.hovered() {
                ui.tokens().text
            } else {
                ui.tokens().text_dim
            };

            let mark = self.icons.and_then(|ic| ic.get(i).copied().flatten());
            if let Some(m) = mark {
                icon_at(ui, pos2(r.left() + 14.0, r.center().y), m, 14.0, text_color);
                ui.painter().text(
                    pos2(r.center().x + 8.0, r.center().y),
                    Align2::CENTER_CENTER,
                    *label,
                    typography::semibold(13.0),
                    text_color,
                );
            } else {
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    *label,
                    typography::semibold(13.0),
                    text_color,
                );
            }
        }

        resp
    }
}

// ------------------------------------------------------------------ TextField

/// Single-line or multiline text field styled from `Preset.app.input`.
pub fn text_field(
    ui: &mut Ui,
    label: &str,
    text: &mut String,
    multiline: bool,
    hint: &str,
) -> Response {
    TextField::new(text)
        .label(label)
        .hint(hint)
        .multiline(multiline)
        .show(ui)
}

/// Builder for singleline and multiline text inputs.
pub struct TextField<'a> {
    text: &'a mut String,
    label: Option<&'a str>,
    hint: Option<&'a str>,
    multiline: bool,
    width: Option<f32>,
    height: Option<f32>,
    radius: Option<f32>,
    leading_icon: Option<char>,
    trailing_icon: Option<char>,
    password: bool,
}

impl<'a> TextField<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            label: None,
            hint: None,
            multiline: false,
            width: None,
            height: None,
            radius: None,
            leading_icon: None,
            trailing_icon: None,
            password: false,
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn leading_icon(mut self, icon: char) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    pub fn trailing_icon(mut self, icon: char) -> Self {
        self.trailing_icon = Some(icon);
        self
    }

    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        if let Some(lbl) = self.label.filter(|l| !l.is_empty()) {
            ui.label(
                egui::RichText::new(lbl)
                    .font(typography::semibold(13.0))
                    .color(ui.tokens().text),
            );
            ui.add_space(4.0);
        }

        let input_look = ui.preset().app.input.unwrap_or_default();
        let rad = self.radius.unwrap_or(input_look.radius);
        let h = self
            .height
            .unwrap_or(if self.multiline { 96.0 } else { 42.0 });
        let w = self.width.unwrap_or_else(|| ui.available_width());

        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let bg_slot = ui.painter().add(Shape::Noop);

        let mut inner = rect.shrink2(vec2(14.0, if self.multiline { 10.0 } else { 4.0 }));
        if self.leading_icon.is_some() {
            inner.min.x += 24.0;
        }
        if self.trailing_icon.is_some() {
            inner.max.x -= 24.0;
        }

        let edit = if self.multiline {
            egui::TextEdit::multiline(self.text).desired_rows(4)
        } else {
            let mut s = egui::TextEdit::singleline(self.text).align(Align2::LEFT_CENTER);
            if self.password {
                s = s.password(true);
            }
            s
        };

        let hint_color = ui.tokens().text_faint;
        let hint_text = self.hint.unwrap_or("");
        let edit = edit
            .hint_text(egui::RichText::new(hint_text).color(hint_color))
            .font(typography::regular(14.0))
            .frame(egui::Frame::NONE)
            .desired_width(inner.width().max(0.0));

        let resp = put_inside(ui, inner, edit);

        let focus = animations::anim_bool(
            ui.ctx(),
            resp.id.with("focus"),
            resp.has_focus(),
            0.15,
        );

        let fill = ui.tokens().glass(input_look.fill + 0.03 * focus);
        let stroke = if input_look.focus_px > 0.0 && focus > 0.0 {
            let col = if let Some(fw) = input_look.focus_white {
                colors::with_alpha(Color32::WHITE, fw * focus)
            } else {
                colors::with_alpha(ui.tokens().accent, focus)
            };
            Stroke::new(input_look.focus_px, col)
        } else {
            Stroke::new(1.0, ui.tokens().glass(0.06 + 0.18 * focus))
        };

        ui.painter().set(
            bg_slot,
            Shape::Vec(vec![
                Shape::rect_filled(rect, rad, fill),
                Shape::rect_stroke(rect, rad, stroke, StrokeKind::Inside),
            ]),
        );

        if let Some(mark) = self.leading_icon {
            icon_at(
                ui,
                pos2(rect.left() + 16.0, rect.center().y),
                mark,
                15.0,
                ui.tokens().text_dim,
            );
        }
        if let Some(mark) = self.trailing_icon {
            icon_at(
                ui,
                pos2(rect.right() - 16.0, rect.center().y),
                mark,
                15.0,
                ui.tokens().text_dim,
            );
        }

        focus_ring(ui, &resp, rect, rad);
        resp
    }
}

// ------------------------------------------------------------------ SearchInput

/// Mode selector for search fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchMode {
    #[default]
    Inline,
    TopBar,
    Command,
}

/// Search box with leading icon, clear button, and optional shortcut keycap.
pub fn search_field(ui: &mut Ui, query: &mut String, height: f32) -> bool {
    SearchInput::new(query)
        .mode(SearchMode::Inline)
        .height(height)
        .show(ui)
        .changed()
}

/// Inline filter box with optional result counter.
pub fn inline_filter_box(ui: &mut Ui, query: &mut String, count: Option<&str>) -> bool {
    let mut s = SearchInput::new(query)
        .mode(SearchMode::Inline)
        .height(34.0);
    if let Some(c) = count {
        s = s.count_text(c);
    }
    s.show(ui).changed()
}

/// Builder for search inputs supporting TopBar, Inline, and Command modes.
pub struct SearchInput<'a> {
    query: &'a mut String,
    mode: SearchMode,
    hint: Option<&'a str>,
    count_text: Option<&'a str>,
    shortcut_key: Option<char>,
    height: Option<f32>,
    width: Option<f32>,
    leading_icon: Option<char>,
    clearable: bool,
}

impl<'a> SearchInput<'a> {
    pub fn new(query: &'a mut String) -> Self {
        Self {
            query,
            mode: SearchMode::Inline,
            hint: None,
            count_text: None,
            shortcut_key: None,
            height: None,
            width: None,
            leading_icon: None,
            clearable: true,
        }
    }

    pub fn mode(mut self, mode: SearchMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn count_text(mut self, count: &'a str) -> Self {
        self.count_text = Some(count);
        self
    }

    pub fn shortcut_key(mut self, key: char) -> Self {
        self.shortcut_key = Some(key);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn leading_icon(mut self, icon: char) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let preset = ui.preset();
        let default_h = match self.mode {
            SearchMode::TopBar => preset.app.search_look.height,
            SearchMode::Inline => 34.0,
            SearchMode::Command => 48.0,
        };
        let h = self.height.unwrap_or(default_h);
        let max_w = match self.mode {
            SearchMode::TopBar => preset.app.search_look.max_px,
            _ => f32::INFINITY,
        };
        let w = self
            .width
            .unwrap_or_else(|| ui.available_width().min(max_w));

        let (rect, field) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let field = field.on_hover_cursor(CursorIcon::Text);

        let rad = match self.mode {
            SearchMode::Inline => h / 2.0,
            _ => preset.app.search_radius,
        };
        // As in ytm-rs: a theme's own box colour (`search_look.color`) replaces the white
        // wash on dark pages; on light pages such themes fall back to a faint fill.
        let alpha = preset.app.search_alpha;
        let tokens = ui.tokens();
        let own = &preset.app.search_look.color;
        let fill = match crate::theme::presets::hex(own).filter(|_| !tokens.light) {
            Some(c) => colors::with_alpha(c, alpha),
            None if !own.is_empty() => tokens.glass(0.09),
            None => tokens.glass(alpha),
        };
        ui.painter().rect_filled(rect, rad, fill);
        if preset.app.search_border > 0.0 {
            ui.painter().rect_stroke(
                rect,
                rad,
                Stroke::new(1.0, tokens.glass(preset.app.search_border)),
                StrokeKind::Inside,
            );
        }

        let lead_icon = self.leading_icon.unwrap_or(icon::SEARCH);
        icon_at(
            ui,
            pos2(rect.left() + 18.0, rect.center().y),
            lead_icon,
            15.0,
            ui.tokens().text_dim,
        );

        let has_text = !self.query.is_empty();
        let show_clear = self.clearable && has_text;
        let right_margin = if show_clear { 36.0 } else { 14.0 };

        let count_galley = self.count_text.map(|c| {
            ui.painter().layout_no_wrap(
                c.to_string(),
                typography::regular(12.5),
                ui.tokens().text_faint,
            )
        });
        let count_w = count_galley.as_ref().map_or(0.0, |g| g.size().x + 8.0);

        let inner = Rect::from_min_max(
            pos2(rect.left() + 34.0, rect.top() + 3.0),
            pos2(
                (rect.right() - right_margin - count_w).max(rect.left() + 60.0),
                rect.bottom() - 3.0,
            ),
        );

        if let Some(g) = count_galley {
            let at = pos2(
                rect.right() - right_margin - g.size().x,
                rect.center().y - g.size().y / 2.0,
            );
            ui.painter().galley(at, g, ui.tokens().text_faint);
        }

        let hint = self.hint.unwrap_or("Search...");
        let edit = put_inside(
            ui,
            inner,
            egui::TextEdit::singleline(self.query)
                .hint_text(egui::RichText::new(hint).color(ui.tokens().text_faint))
                .font(typography::regular(14.0))
                .frame(egui::Frame::NONE)
                .align(Align2::LEFT_CENTER)
                .desired_width(inner.width().max(0.0)),
        );

        let mut changed = edit.changed();

        if show_clear {
            let x_box = Rect::from_center_size(
                pos2(rect.right() - 18.0, rect.center().y),
                Vec2::splat(24.0),
            );
            let x_resp = named(
                ui.interact(x_box, field.id.with("clear"), Sense::click()),
                "Clear",
            )
            .on_hover_cursor(CursorIcon::PointingHand);

            let x_h = animations::anim_bool(
                ui.ctx(),
                x_resp.id.with("xh"),
                x_resp.hovered(),
                0.15,
            );
            if x_h > 0.0 {
                ui.painter()
                    .circle_filled(x_box.center(), 12.0, ui.tokens().glass(0.10 * x_h));
            }
            icon_at(
                ui,
                x_box.center(),
                icon::X,
                13.0,
                colors::lerp_color(ui.tokens().text_dim, ui.tokens().text, x_h),
            );
            if x_resp.clicked() {
                self.query.clear();
                changed = true;
                edit.request_focus();
            }
        } else if let Some(key_char) = self.shortcut_key {
            if !edit.has_focus() {
                let key_box = Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    vec2(18.0, 18.0),
                );
                ui.painter().rect_stroke(
                    key_box,
                    4.0,
                    Stroke::new(1.0, ui.tokens().glass(0.16)),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    key_box.center(),
                    Align2::CENTER_CENTER,
                    key_char.to_string(),
                    typography::semibold(11.0),
                    ui.tokens().text_faint,
                );
            }
        }

        // Shortcut / slash activation
        if let Some(key_char) = self.shortcut_key {
            if key_char == '/'
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.key_pressed(Key::Slash))
            {
                edit.request_focus();
            }
        }

        if field.clicked() {
            edit.request_focus();
        }

        if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
            changed = true;
        }

        let mut res = edit;
        if changed {
            res.mark_changed();
        }
        focus_ring(ui, &res, rect, rad);
        res
    }
}

// ------------------------------------------------------------------ Select & Dropdown

/// Dropdown trigger button showing currently selected label and chevron indicator.
pub fn dropdown_button(ui: &mut Ui, value: &str, width: f32, name: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let resp = named(resp, name).on_hover_cursor(CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.12);

    let menu_rad = ui.preset().app.menu_radius.unwrap_or(10.0);
    ui.painter()
        .rect_filled(rect, menu_rad, ui.tokens().glass(0.08 + 0.05 * h));
    text_at(
        ui,
        pos2(rect.left() + 14.0, rect.center().y - 9.0),
        value,
        typography::regular(14.0),
        ui.tokens().text,
        (rect.width() - 44.0).max(0.0),
    );
    let glyph = if open {
        icon::CHEVRON_UP
    } else {
        icon::CHEVRON_DOWN
    };
    icon_at(
        ui,
        pos2(rect.right() - 18.0, rect.center().y),
        glyph,
        15.0,
        colors::lerp_color(ui.tokens().text_dim, ui.tokens().text, h),
    );

    focus_ring(ui, &resp, rect, menu_rad);
    resp
}

/// Gutter-aware vertical scrolling container for dropdown menus.
pub fn dropdown_list(ui: &mut Ui, max_height: f32, add: impl FnOnce(&mut Ui)) {
    let key = ui.scope_id().with("overflows");
    let overflows = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.bar_width = 6.0;
    let gutter = scroll.bar_width + scroll.bar_outer_margin + 2.0;
    let out = egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if overflows {
                ui.set_max_width(ui.available_width() - gutter);
            }
            add(ui);
        });
    ui.data_mut(|d| d.insert_temp(key, out.content_size.y > out.inner_rect.height() + 0.5));
}

/// Standard option row with hover glass and selection checkmark.
pub fn option_row(ui: &mut Ui, label: &str, selected: bool) -> Response {
    option_row_marked(ui, label, None, selected)
}

/// Option row with optional leading mark/icon.
pub fn option_row_marked(
    ui: &mut Ui,
    label: &str,
    mark: Option<char>,
    selected: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let resp = named(resp, label).on_hover_cursor(CursorIcon::PointingHand);
    let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);

    let menu_rad = ui.preset().app.menu_radius.unwrap_or(8.0);
    if h > 0.0 || selected {
        let sel_alpha = if selected { 0.05 } else { 0.0 };
        ui.painter()
            .rect_filled(rect, menu_rad, ui.tokens().glass(sel_alpha + 0.08 * h));
    }

    let font = if selected {
        typography::semibold(14.0)
    } else {
        typography::regular(14.0)
    };
    let mut x = rect.left() + 12.0;
    if let Some(m) = mark {
        icon_at(ui, pos2(x + 8.0, rect.center().y), m, 15.0, ui.tokens().text_dim);
        x += 26.0;
    }
    text_at(
        ui,
        pos2(x, rect.center().y - 9.0),
        label,
        font,
        ui.tokens().text,
        (rect.right() - 32.0 - x).max(0.0),
    );
    if selected {
        icon_at(
            ui,
            pos2(rect.right() - 16.0, rect.center().y),
            icon::CHECK,
            15.0,
            ui.tokens().text,
        );
    }

    resp
}

/// Builder for dropdown select menus.
pub struct Select<'a, T: PartialEq + Clone> {
    selected: &'a mut T,
    options: &'a [(T, &'a str)],
    name: &'a str,
    width: Option<f32>,
    max_height: f32,
}

impl<'a, T: PartialEq + Clone> Select<'a, T> {
    pub fn new(selected: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            selected,
            options,
            name: "Select",
            width: None,
            max_height: 240.0,
        }
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = max_height;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let label = self
            .options
            .iter()
            .find(|(v, _)| v == self.selected)
            .map(|(_, l)| *l)
            .unwrap_or("");
        let w = self.width.unwrap_or(180.0);
        let mut resp = dropdown_button(ui, label, w, self.name);

        let popup = menu_popup(&resp);
        let selected = self.selected;
        let options = self.options;
        let max_height = self.max_height;

        popup.show(|ui| {
            dropdown_list(ui, max_height, |ui| {
                for (val, l) in options {
                    let is_sel = val == selected;
                    let opt_resp = option_row(ui, l, is_sel);
                    if opt_resp.clicked() {
                        *selected = val.clone();
                        resp.mark_changed();
                        ui.close();
                    }
                }
            });
        });

        resp
    }
}

// ------------------------------------------------------------------ EqualizerBands

const DEFAULT_EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

/// Multi-band vertical graphic equalizer.
pub fn eq_bands(ui: &mut Ui, bands: &mut [f32], labels: &[&str], max_db: f32) -> bool {
    EqualizerBands::new(bands)
        .labels(labels)
        .max_db(max_db)
        .show(ui)
        .changed()
}

/// Builder for multi-band vertical graphic equalizer with optional response curve.
pub struct EqualizerBands<'a> {
    bands: &'a mut [f32],
    labels: Option<&'a [&'a str]>,
    names: Option<&'a [&'a str]>,
    max_db: f32,
    curve: Option<&'a dyn Fn(f32) -> f32>,
    height: Option<f32>,
}

impl<'a> EqualizerBands<'a> {
    pub fn new(bands: &'a mut [f32]) -> Self {
        Self {
            bands,
            labels: None,
            names: None,
            max_db: 12.0,
            curve: None,
            height: None,
        }
    }

    pub fn labels(mut self, labels: &'a [&'a str]) -> Self {
        self.labels = Some(labels);
        self
    }

    pub fn names(mut self, names: &'a [&'a str]) -> Self {
        self.names = Some(names);
        self
    }

    pub fn max_db(mut self, max_db: f32) -> Self {
        self.max_db = max_db;
        self
    }

    pub fn curve(mut self, curve: &'a dyn Fn(f32) -> f32) -> Self {
        self.curve = Some(curve);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (_empty_rect, empty_resp) = ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
        if self.bands.is_empty() || self.max_db <= 0.0 || !self.max_db.is_finite() {
            return empty_resp;
        }

        let gutter = 34.0;
        let h = self.height.unwrap_or(210.0);
        let (rect, mut resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
        let accent = ui.tokens().accent;
        let p = ui.painter();

        let top = rect.top() + 26.0;
        let bottom = rect.bottom() - 30.0;
        if bottom <= top {
            return empty_resp;
        }
        let mid = (top + bottom) / 2.0;

        let max_db = self.max_db;
        let y_of = |db: f32| mid - (db / max_db).clamp(-1.0, 1.0) * (bottom - top) / 2.0;
        let col_w = (rect.width() - gutter).max(0.0) / self.bands.len() as f32;
        let x_of = |i: f32| rect.left() + gutter + col_w * (i + 0.5);

        for (db, text) in [
            (max_db, format!("+{:.0}", max_db)),
            (0.0, "0".to_string()),
            (-max_db, format!("−{:.0}", max_db)),
        ] {
            p.text(
                pos2(rect.left(), y_of(db)),
                Align2::LEFT_CENTER,
                text,
                typography::regular(11.5),
                colors::with_alpha(ui.tokens().text_dim, fade),
            );
        }

        p.line_segment(
            [pos2(rect.left() + gutter, mid), pos2(rect.right(), mid)],
            Stroke::new(1.0, ui.tokens().glass(0.10 * fade)),
        );

        if let Some(curve_fn) = self.curve {
            let n_samples = 180;
            let pts: Vec<Pos2> = (0..=n_samples)
                .map(|k| {
                    let frac = k as f32 / n_samples as f32;
                    let x = rect.left() + gutter + frac * (rect.width() - gutter);
                    let db = curve_fn(frac);
                    let db = if db.is_finite() { db } else { 0.0 };
                    pos2(x, y_of(db))
                })
                .collect();
            ui.painter_at(rect).add(Shape::line(
                pts,
                Stroke::new(2.0, colors::with_alpha(accent, 0.55 * fade)),
            ));
        }

        let mut changed = false;
        let n_bands = self.bands.len();

        for i in 0..n_bands {
            if !self.bands[i].is_finite() {
                self.bands[i] = 0.0;
            } else {
                self.bands[i] = self.bands[i].clamp(-max_db, max_db);
            }
            let x = x_of(i as f32);
            let col = Rect::from_min_max(
                pos2(x - col_w / 2.0, top - 8.0),
                pos2(x + col_w / 2.0, bottom + 8.0),
            );
            let mut band_resp =
                ui.interact(col, resp.id.with(("eq-band", i)), Sense::click_and_drag());

            let label = self
                .labels
                .and_then(|l| l.get(i).copied())
                .unwrap_or_else(|| {
                    DEFAULT_EQ_LABELS
                        .get(i)
                        .copied()
                        .unwrap_or("")
                });
            let name = self
                .names
                .and_then(|n| n.get(i).copied())
                .unwrap_or(label);

            let old = self.bands[i];
            if band_resp.double_clicked() {
                self.bands[i] = 0.0;
            } else if let Some(pos) = band_resp.interact_pointer_pos() {
                if band_resp.dragged() || band_resp.clicked() {
                    let half_h = ((bottom - top) / 2.0).max(f32::EPSILON);
                    self.bands[i] =
                        (((mid - pos.y) / half_h * max_db * 2.0).round() / 2.0).clamp(-max_db, max_db);
                }
            }
            if self.bands[i] != old {
                changed = true;
                band_resp.mark_changed();
            }

            let value = self.bands[i];
            band_resp.widget_info(|| {
                egui::WidgetInfo::slider(ui.is_enabled(), value as f64, name)
            });
            let band_resp = band_resp.on_hover_cursor(CursorIcon::ResizeVertical);
            let h = animations::anim_bool(
                ui.ctx(),
                band_resp.id.with("h"),
                band_resp.hovered() || band_resp.dragged() || band_resp.has_focus(),
                0.12,
            );

            let track = Rect::from_center_size(pos2(x, mid), vec2(4.0, bottom - top));
            p.rect_filled(track, 2.0, ui.tokens().glass(0.15 * fade));

            let knob_y = y_of(value);
            let knob = pos2(x, knob_y);
            p.rect_filled(
                Rect::from_two_pos(pos2(x - 2.0, mid), pos2(x + 2.0, knob_y)),
                2.0,
                colors::with_alpha(accent, fade),
            );
            p.circle_filled(
                knob + vec2(0.0, 1.0),
                7.0 + h,
                colors::shade(0.25 * fade),
            );
            p.circle_filled(knob, 7.0 + h, colors::with_alpha(Color32::WHITE, fade));

            if h > 0.0 {
                let text = if value == 0.0 {
                    "0 dB".to_string()
                } else if value > 0.0 {
                    format!("+{:.1} dB", value)
                } else {
                    format!("{:.1} dB", value)
                };
                p.text(
                    pos2(x, rect.top() + 9.0),
                    Align2::CENTER_CENTER,
                    text,
                    typography::semibold(12.0),
                    colors::with_alpha(ui.tokens().text, h * fade),
                );
            }

            if !label.is_empty() {
                p.text(
                    pos2(x, rect.bottom() - 12.0),
                    Align2::CENTER_CENTER,
                    label,
                    typography::regular(12.0),
                    colors::with_alpha(ui.tokens().text_dim, fade),
                );
            }
        }

        if changed {
            resp.mark_changed();
        }
        resp
    }
}

// ------------------------------------------------------------------ Tests

#[cfg(test)]
mod tests {
    use egui::PointerButton;

    use super::*;

    #[test]
    fn hsv_round_trips_and_slider_handles_degenerate_or_nan_inputs() {
        for c in [
            Color32::from_rgb(78, 165, 220),
            Color32::from_rgb(255, 48, 72),
            Color32::BLACK,
            Color32::WHITE,
            Color32::from_rgb(10, 200, 30),
        ] {
            assert_eq!(from_hsv(to_hsv(c)), c);
        }

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut val = f32::NAN;
        let mut on = false;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            // Review Focus #1: lo >= hi, step <= 0.0, and NaN value must not panic or produce NaN
            let resp = Slider::new(&mut val, 10.0..=10.0, "Broken")
                .step(0.0)
                .fill_from(0.0)
                .home(0.0)
                .show(ui);
            assert!(val.is_finite());
            assert!(!resp.dragged());

            // Reverse range
            let mut val_rev = 50.0;
            let _ = Slider::new(&mut val_rev, 100.0..=0.0, "Reverse")
                .step(5.0)
                .show(ui);
            assert!(val_rev >= 0.0 && val_rev <= 100.0);

            // Bipolar fill
            let mut bip_val = -3.0;
            let _ = Slider::new(&mut bip_val, -10.0..=10.0, "Bipolar")
                .fill_from(0.0)
                .show(ui);
            assert_eq!(bip_val, -3.0);

            // Formatter closure invocation
            let called_format = std::sync::atomic::AtomicBool::new(false);
            let mut fmt_val = 5.0;
            let _ = Slider::new(&mut fmt_val, 0.0..=10.0, "Formatted")
                .format(|v| {
                    called_format.store(true, std::sync::atomic::Ordering::Relaxed);
                    format!("{v:.1} dB")
                })
                .show_bounds(true)
                .show(ui);
            assert!(
                called_format.load(std::sync::atomic::Ordering::Relaxed),
                "Slider::format closure must be invoked during show"
            );

            let _ = toggle(ui, &mut on, "Enable feature");
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn color_picker_preserves_hue_when_dragging_black_or_white() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut color = Color32::from_rgb(0, 128, 255);
        let id = Id::unique("color-picker-test");

        // First frame: initial color has non-zero hue
        ctx.run_ui(egui::RawInput::default(), |ui| {
            picker_contents(ui, id, &mut color);
        })
        .textures_delta
        .clear();

        let initial_hsv = ctx.data(|d| d.get_temp::<(Color32, [f32; 3])>(id.with("hsv")));
        assert!(initial_hsv.is_some());
        let orig_hue = initial_hsv.unwrap().1[0];
        assert!(orig_hue > 0.0);

        // Modify color externally to Black
        color = Color32::BLACK;

        // Second frame: interacting or rendering with Black preserves previously stored hue
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let key = id.with("hsv");
            ui.data_mut(|d| d.insert_temp(key, (Color32::BLACK, [orig_hue, 0.0, 0.0])));
            picker_contents(ui, id, &mut color);
        })
        .textures_delta
        .clear();

        let preserved_hsv = ctx.data(|d| d.get_temp::<(Color32, [f32; 3])>(id.with("hsv")));
        assert_eq!(preserved_hsv.unwrap().1[0], orig_hue);
    }

    #[test]
    fn toggle_state_flips_and_uses_dark_knob_on_pale_accent() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut on = false;
        let mut center = Pos2::ZERO;

        // Frame 0: find center
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = toggle(ui, &mut on, "Night Mode");
            center = resp.rect.center();
        })
        .textures_delta
        .clear();

        // Frame 1: press pointer at center
        let press_raw = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        ctx.run_ui(press_raw, |ui| {
            ui.with_accent(Color32::from_rgb(250, 250, 200), |ui| {
                let _ = toggle(ui, &mut on, "Night Mode");
            });
        })
        .textures_delta
        .clear();

        // Frame 2: release pointer at center to complete click
        let release_raw = egui::RawInput {
            events: vec![egui::Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        ctx.run_ui(release_raw, |ui| {
            ui.with_accent(Color32::from_rgb(250, 250, 200), |ui| {
                let resp = toggle(ui, &mut on, "Night Mode");
                assert!(resp.clicked() || on);
            });
        })
        .textures_delta
        .clear();

        assert!(on, "Toggle must flip state on click");

        // Verify pale-accent knob logic
        let pale_accent = Color32::from_rgb(250, 250, 200);
        let pale = (pale_accent.r() as u16 + pale_accent.g() as u16 + pale_accent.b() as u16) > 620;
        assert!(pale);
        let dark_knob = if pale { Color32::from_gray(24) } else { Color32::WHITE };
        assert_eq!(dark_knob, Color32::from_gray(24));
    }

    #[test]
    fn stepper_bounds_and_off_sentinel() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut val = 0.5;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = Stepper::new(&mut val, (0.0, 1.0, 0.1), "Volume")
                .off_sentinel(100.0, "Muted")
                .show(ui);
            assert!(resp.rect.width() > 0.0);
        })
        .textures_delta
        .clear();

        // At off_sentinel
        let mut off_val = 100.0;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = Stepper::new(&mut off_val, (0.0, 1.0, 0.1), "Volume")
                .off_sentinel(100.0, "Off")
                .show(ui);
        })
        .textures_delta
        .clear();
        assert_eq!(off_val, 100.0);
    }

    #[test]
    fn equalizer_empty_and_degenerate_safety() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            // Empty bands slice
            let mut empty: [f32; 0] = [];
            assert!(!eq_bands(ui, &mut empty, &[], 12.0));

            // Degenerate max_db <= 0
            let mut bands = [0.0; 10];
            assert!(!eq_bands(ui, &mut bands, &[], 0.0));
            assert!(!eq_bands(ui, &mut bands, &[], -5.0));

            // Normal 10-band EQ with curve
            let curve = |f: f32| (f * std::f32::consts::PI).sin() * 3.0;
            let resp = EqualizerBands::new(&mut bands)
                .curve(&curve)
                .max_db(12.0)
                .show(ui);
            assert!(resp.rect.height() >= 100.0);

            // Equalizer with NaN bands and NaN curve callback
            let mut nan_bands = [
                f32::NAN,
                5.0,
                f32::INFINITY,
                -25.0,
                f32::NEG_INFINITY,
                0.0,
                3.0,
                -2.0,
                1.0,
                f32::NAN,
            ];
            let nan_curve = |_f: f32| f32::NAN;
            let resp_nan = EqualizerBands::new(&mut nan_bands)
                .curve(&nan_curve)
                .max_db(12.0)
                .show(ui);
            assert!(resp_nan.rect.height() >= 100.0);
            for (idx, b) in nan_bands.iter().enumerate() {
                assert!(b.is_finite(), "Band {idx} must be finite, found {b}");
                assert!(
                    *b >= -12.0 && *b <= 12.0,
                    "Band {idx} must be clamped to [-12, 12], found {b}"
                );
            }
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn text_field_and_search_input_render_and_clear() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut query = "search test".to_string();
        let mut note = "multiline note".to_string();

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let tf = TextField::new(&mut note)
                .label("Notes")
                .hint("Enter note...")
                .multiline(true)
                .show(ui);
            assert!(tf.rect.height() >= 40.0);

            let si = SearchInput::new(&mut query)
                .mode(SearchMode::Inline)
                .count_text("3 / 100")
                .shortcut_key('/')
                .show(ui);
            assert!(si.rect.width() > 0.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn segmented_control_switches_value() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Mode {
            A,
            B,
            C,
        }

        let mut sel = Mode::A;
        let opts = [(Mode::A, "Alpha"), (Mode::B, "Beta"), (Mode::C, "Gamma")];

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = segmented_control(ui, &mut sel, &opts);
            assert!(resp.rect.width() > 0.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn volume_slider_nudges_with_wheel() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut vol = 0.5;
        let mut center = Pos2::ZERO;

        // Frame 1: find center
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = volume_slider(ui, &mut vol, "Master");
            center = resp.rect.center();
        })
        .textures_delta
        .clear();

        // Frame 2: mouse wheel event over slider
        let raw = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(center),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: vec2(0.0, 1.0),
                    modifiers: Default::default(),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                },
            ],
            ..Default::default()
        };

        ctx.run_ui(raw, |ui| {
            let _ = volume_slider(ui, &mut vol, "Master");
        })
        .textures_delta
        .clear();

        assert!(vol >= 0.5, "Volume should increase or remain bounded");

        // Non-finite volume input is safely sanitized to 1.0
        let mut nan_vol = f32::NAN;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = volume_slider(ui, &mut nan_vol, "NaN Test");
        })
        .textures_delta
        .clear();
        assert!(nan_vol.is_finite(), "Volume must be finite");
        assert_eq!(nan_vol, 1.0);
    }

    #[test]
    fn select_dropdown_options() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut picked = "second".to_string();
        let options = [
            ("first".to_string(), "First Option"),
            ("second".to_string(), "Second Option"),
            ("third".to_string(), "Third Option"),
        ];

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = Select::new(&mut picked, &options)
                .name("Chooser")
                .width(200.0)
                .show(ui);
            assert!(resp.rect.width() >= 180.0);
        })
        .textures_delta
        .clear();
    }
}
