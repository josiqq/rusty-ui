// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Form building blocks: radio groups and labelled fields with help and error text.

use egui::{Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::components::feedback::Intent;
use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{icon_at, lucide};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::{galley, galley_wrapped};

// ------------------------------------------------------------------ RadioGroup

/// Mutually exclusive options, each with an optional description line.
pub struct RadioGroup<'a, T: PartialEq + Clone> {
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    descriptions: &'a [&'a str],
    horizontal: bool,
}

impl<'a, T: PartialEq + Clone> RadioGroup<'a, T> {
    pub fn new(value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self { value, options, descriptions: &[], horizontal: false }
    }

    /// One description per option, shown dimmed under its label.
    pub fn descriptions(mut self, descriptions: &'a [&'a str]) -> Self {
        self.descriptions = descriptions;
        self
    }

    /// Lays the options out in a row instead of a column.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.horizontal = on;
        self
    }

    /// Returns a response marked changed when the selection changed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let mut changed = false;
        let layout = if self.horizontal {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        let mut resp = ui
            .with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing = if self.horizontal { vec2(22.0, 0.0) } else { vec2(0.0, 6.0) };
                for (i, (value, label)) in self.options.iter().enumerate() {
                    let desc = self.descriptions.get(i).copied();
                    let on = *self.value == *value;
                    if radio_row(ui, on, label, desc).clicked() && !on {
                        *self.value = value.clone();
                        changed = true;
                    }
                }
            })
            .response;
        if changed {
            resp.mark_changed();
        }
        resp
    }
}

fn radio_row(ui: &mut Ui, on: bool, label: &str, desc: Option<&str>) -> Response {
    let t = ui.tokens();
    let max_w = (ui.available_width() - 28.0).max(60.0);
    let label_g = galley(ui, label, typography::regular(14.0), t.text, max_w);
    let desc_g = desc.map(|d| galley_wrapped(ui, d, typography::regular(12.5), t.text_dim, max_w, 4));
    let text_w = label_g.size().x.max(desc_g.as_ref().map_or(0.0, |g| g.size().x));
    let h = (label_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 1.0)).max(22.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0 + text_w, h), Sense::click());
    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));

    let k = animations::anim_bool(ui.ctx(), resp.id.with("on"), on, 0.16);
    let hv = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let c = pos2(rect.left() + 9.0, rect.top() + label_g.size().y / 2.0);
    let ring = colors::lerp_color(t.glass(0.30 + 0.15 * hv), t.accent, k);
    ui.painter().circle_filled(c, 9.0, t.glass(0.06 + 0.04 * hv));
    ui.painter().circle_stroke(c, 8.5, Stroke::new(1.5, ring));
    if k > 0.0 {
        ui.painter().circle_filled(c, 4.5 * k, t.accent);
    }
    focus_ring(ui, &resp, Rect::from_center_size(c, vec2(18.0, 18.0)), 9.0);

    let lh = label_g.size().y;
    ui.painter().galley(pos2(rect.left() + 28.0, rect.top()), label_g, t.text);
    if let Some(g) = desc_g {
        ui.painter().galley(pos2(rect.left() + 28.0, rect.top() + lh + 1.0), g, t.text_dim);
    }
    resp
}

// ------------------------------------------------------------------ Field

/// Wraps a form control with a label, an optional required marker, and either a help line
/// or, when set, an error message.
pub struct Field<'a> {
    label: &'a str,
    description: Option<&'a str>,
    error: Option<&'a str>,
    required: bool,
}

impl<'a> Field<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, description: None, error: None, required: false }
    }

    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    /// Error text; replaces the description while set.
    pub fn error(mut self, error: Option<&'a str>) -> Self {
        self.error = error;
        self
    }

    pub fn required(mut self, on: bool) -> Self {
        self.required = on;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> R) -> R {
        let t = ui.tokens();
        let red = Intent::Destructive.color(ui);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.label(egui::RichText::new(self.label).font(typography::semibold(13.0)).color(t.text));
                if self.required {
                    ui.label(egui::RichText::new("*").font(typography::semibold(13.0)).color(red));
                }
            });
            let r = control(ui);
            match (self.error, self.description) {
                (Some(err), _) => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (ir, _) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
                        icon_at(ui, ir.center(), lucide::circle_alert(), 13.0, red);
                        ui.label(egui::RichText::new(err).font(typography::regular(12.5)).color(red));
                    });
                }
                (None, Some(d)) => {
                    ui.label(egui::RichText::new(d).font(typography::regular(12.5)).color(t.text_dim));
                }
                (None, None) => {}
            }
            r
        })
        .inner
    }
}


// ------------------------------------------------------------------ Textarea

/// Multi-line text input that grows with its content between a minimum and maximum number of
/// rows, then scrolls. An optional character limit adds a live counter under the box.
pub struct Textarea<'a> {
    text: &'a mut String,
    hint: &'a str,
    rows: (usize, usize),
    max_chars: Option<usize>,
    width: Option<f32>,
}

impl<'a> Textarea<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self { text, hint: "", rows: (3, 8), max_chars: None, width: None }
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// Grows from `min` to `max` visible rows (default 3 to 8), then scrolls.
    pub fn rows(mut self, min: usize, max: usize) -> Self {
        self.rows = (min.max(1), max.max(min.max(1)));
        self
    }

    /// Caps the length in characters and shows a `used / max` counter.
    pub fn max_chars(mut self, max: usize) -> Self {
        self.max_chars = Some(max);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Shows the box; the response is the text edit's, so `changed()` and focus work as usual.
    pub fn show(self, ui: &mut Ui) -> Response {
        let look = ui.preset().app.input.unwrap_or_default();
        let t = ui.tokens();
        let font = typography::regular(14.0);
        let w = self.width.unwrap_or_else(|| ui.available_width()).max(80.0);
        let pad = egui::vec2(14.0, 10.0);
        let inner_w = w - 2.0 * pad.x;
        let row_h = ui.fonts_mut(|f| f.row_height(&font));
        let content = ui
            .fonts_mut(|f| f.layout(self.text.clone(), font.clone(), t.text, inner_w))
            .size()
            .y
            .max(row_h);
        let (lo, hi) = (self.rows.0 as f32 * row_h, self.rows.1 as f32 * row_h);
        let id = ui.next_auto_id().with("textarea");
        // Grow smoothly instead of jumping a row at a time.
        let target = content.clamp(lo, hi) + 2.0 * pad.y;
        let h = ui.ctx().animate_value_with_time(id.with("h"), target, 0.12 * animations::motion(ui.ctx()) / 0.65);

        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        let bg = ui.interact(rect, id.with("bg"), Sense::click());
        let inner = rect.shrink2(pad);
        let mut child = ui.new_child(
            egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        let mut resp = egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .max_height(inner.height())
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.add(
                    egui::TextEdit::multiline(self.text)
                        .id(id.with("edit"))
                        .hint_text(egui::RichText::new(self.hint).color(t.text_faint))
                        .font(font.clone())
                        .frame(egui::Frame::NONE)
                        .desired_rows(1)
                        .desired_width(inner.width()),
                )
            })
            .inner;
        if bg.clicked() {
            resp.request_focus();
        }
        if let Some(max) = self.max_chars
            && let Some((cut, _)) = self.text.char_indices().nth(max)
        {
            self.text.truncate(cut);
            resp.mark_changed();
        }

        let focus = animations::anim_bool(ui.ctx(), id.with("focus"), resp.has_focus(), 0.15);
        let r = look.radius.min(14.0);
        let stroke = if look.focus_px > 0.0 && focus > 0.0 {
            let c = look.focus_white.map_or(t.accent, |_| egui::Color32::WHITE);
            Stroke::new(look.focus_px.max(1.0), colors::with_alpha(c, focus * look.focus_white.unwrap_or(1.0)))
        } else {
            Stroke::new(1.0, t.glass(0.08 + 0.16 * focus))
        };
        ui.painter().set(
            bg_slot,
            egui::Shape::Vec(vec![
                egui::Shape::rect_filled(rect, r, t.glass(look.fill + 0.03 * focus)),
                egui::Shape::rect_stroke(rect, r, stroke, egui::StrokeKind::Inside),
            ]),
        );

        if let Some(max) = self.max_chars {
            let used = self.text.chars().count();
            let color = if used >= max {
                Intent::Destructive.color(ui)
            } else if used as f32 >= max as f32 * 0.9 {
                Intent::Warning.color(ui)
            } else {
                t.text_faint
            };
            let (row, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), Sense::hover());
            ui.painter().text(
                pos2(row.right() - 2.0, row.center().y + 2.0),
                egui::Align2::RIGHT_CENTER,
                format!("{used} / {max}"),
                typography::regular(12.0),
                color,
            );
        }
        resp
    }
}

// ------------------------------------------------------------------ ToggleGroup

/// One button of a [`ToggleGroup`]: text, an icon, or both.
pub struct ToggleItem<'a, T> {
    value: T,
    label: Option<&'a str>,
    icon: Option<crate::utils::icons::Icon>,
    name: &'a str,
}

impl<'a, T> ToggleItem<'a, T> {
    /// A text button.
    pub fn text(value: T, label: &'a str) -> Self {
        Self { value, label: Some(label), icon: None, name: label }
    }

    /// An icon-only button; `name` is its accessible label and tooltip.
    pub fn icon(value: T, icon: impl Into<crate::utils::icons::Icon>, name: &'a str) -> Self {
        Self { value, label: None, icon: Some(icon.into()), name }
    }

    /// Adds a leading icon to a text button.
    pub fn with_icon(mut self, icon: impl Into<crate::utils::icons::Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

enum Toggled<'a, T> {
    Single(&'a mut Option<T>),
    Multiple(&'a mut Vec<T>),
}

/// A row of toggle buttons: pick at most one ([`ToggleGroup::single`]) or any number
/// ([`ToggleGroup::multiple`]), as in a text-formatting toolbar.
pub struct ToggleGroup<'a, T: PartialEq + Clone> {
    state: Toggled<'a, T>,
    items: &'a [ToggleItem<'a, T>],
    outline: bool,
    height: f32,
}

impl<'a, T: PartialEq + Clone> ToggleGroup<'a, T> {
    /// At most one item on; clicking the active item turns it off.
    pub fn single(value: &'a mut Option<T>, items: &'a [ToggleItem<'a, T>]) -> Self {
        Self { state: Toggled::Single(value), items, outline: false, height: 36.0 }
    }

    /// Any number of items on.
    pub fn multiple(values: &'a mut Vec<T>, items: &'a [ToggleItem<'a, T>]) -> Self {
        Self { state: Toggled::Multiple(values), items, outline: false, height: 36.0 }
    }

    /// Joins the buttons inside one bordered box.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// 30-point buttons instead of 36.
    pub fn small(mut self) -> Self {
        self.height = 30.0;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let h = self.height;
        let font = typography::semibold(13.0);
        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|it| {
                let text_w = it.label.map_or(0.0, |l| galley(ui, l, font.clone(), t.text, 400.0).size().x);
                match (it.label, &it.icon) {
                    (None, _) => h,
                    (Some(_), None) => text_w + 24.0,
                    (Some(_), Some(_)) => text_w + 24.0 + 22.0,
                }
            })
            .collect();
        let gap = if self.outline { 0.0 } else { 4.0 };
        let total = widths.iter().sum::<f32>() + gap * (widths.len().saturating_sub(1)) as f32;
        let (rect, mut group) = ui.allocate_exact_size(egui::vec2(total, h), Sense::hover());
        let radius = crate::components::feedback::control_radius(ui, h);
        if self.outline {
            ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, t.glass(0.14)), egui::StrokeKind::Inside);
        }
        let base = group.id;
        let mut x = rect.left();
        for (i, (it, w)) in self.items.iter().zip(&widths).enumerate() {
            let r = Rect::from_min_size(pos2(x, rect.top()), egui::vec2(*w, h));
            x += w + gap;
            let on = match &self.state {
                Toggled::Single(v) => v.as_ref() == Some(&it.value),
                Toggled::Multiple(vs) => vs.contains(&it.value),
            };
            let resp = ui.interact(r, base.with(i), Sense::click());
            let mut resp = named(resp, it.name).on_hover_cursor(egui::CursorIcon::PointingHand);
            if it.label.is_none() {
                resp = resp.on_hover_text(it.name);
            }
            let hv = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.1);
            let k = animations::anim_bool(ui.ctx(), resp.id.with("on"), on, 0.14);
            let corners = if self.outline {
                let rr = radius.round() as u8;
                let first = i == 0;
                let last = i + 1 == self.items.len();
                egui::CornerRadius {
                    nw: if first { rr } else { 0 },
                    sw: if first { rr } else { 0 },
                    ne: if last { rr } else { 0 },
                    se: if last { rr } else { 0 },
                }
            } else {
                egui::CornerRadius::same(radius.round() as u8)
            };
            let fill = t.glass(0.06 * hv + 0.12 * k);
            if fill.a() > 0 {
                ui.painter().rect_filled(r.shrink(if self.outline { 1.0 } else { 0.0 }), corners, fill);
            }
            if self.outline && i > 0 {
                ui.painter().vline(r.left(), r.y_range().shrink(0.0), Stroke::new(1.0, t.glass(0.14)));
            }
            let color = colors::lerp_color(t.text_dim, t.text, k.max(hv));
            match (it.label, &it.icon) {
                (None, Some(ic)) => icon_at(ui, r.center(), ic.clone(), 16.0, color),
                (Some(l), ic) => {
                    let g = galley(ui, l, font.clone(), color, *w);
                    let mut tx = r.center().x - g.size().x / 2.0;
                    if let Some(ic) = ic {
                        tx += 11.0;
                        icon_at(ui, pos2(tx - 13.0, r.center().y), ic.clone(), 15.0, color);
                    }
                    ui.painter().galley(pos2(tx, r.center().y - g.size().y / 2.0), g, color);
                }
                (None, None) => {}
            }
            focus_ring(ui, &resp, r, radius);
            if resp.clicked() {
                match &mut self.state {
                    Toggled::Single(v) => **v = if on { None } else { Some(it.value.clone()) },
                    Toggled::Multiple(vs) => {
                        if on {
                            vs.retain(|x| *x != it.value);
                        } else {
                            vs.push(it.value.clone());
                        }
                    }
                }
                group.mark_changed();
            }
        }
        group
    }
}
