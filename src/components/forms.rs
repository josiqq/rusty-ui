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

