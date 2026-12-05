// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Feedback and status components: alerts, badges, progress bars, spinners, empty states,
//! and labeled separators.

use egui::{
    Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{Icon, icon, icon_at, lucide};
use crate::utils::input::named;
use crate::utils::text::{galley, galley_wrapped};

// ------------------------------------------------------------------ status colors

/// Semantic intent shared by alerts, badges, and progress bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Intent {
    /// Follows the theme accent.
    #[default]
    Accent,
    /// Neutral, informational blue.
    Info,
    /// Positive confirmation green.
    Success,
    /// Cautionary amber.
    Warning,
    /// Errors and irreversible actions.
    Destructive,
}

impl Intent {
    /// The intent's base color for the active appearance (`light` deepens it for legibility).
    pub fn color(self, ui: &Ui) -> Color32 {
        let t = ui.tokens();
        let (dark, light) = match self {
            Intent::Accent => return t.readable_accent(),
            Intent::Info => (Color32::from_rgb(96, 165, 250), Color32::from_rgb(29, 78, 216)),
            Intent::Success => (Color32::from_rgb(74, 222, 128), Color32::from_rgb(21, 128, 61)),
            Intent::Warning => (Color32::from_rgb(251, 191, 36), Color32::from_rgb(180, 83, 9)),
            Intent::Destructive => (Color32::from_rgb(248, 113, 113), Color32::from_rgb(220, 38, 38)),
        };
        if t.light { light } else { dark }
    }

    /// Solid fill used behind high-emphasis content (destructive buttons, filled badges).
    pub fn solid(self, ui: &Ui) -> Color32 {
        match self {
            Intent::Accent => ui.tokens().accent,
            Intent::Info => Color32::from_rgb(37, 99, 235),
            Intent::Success => Color32::from_rgb(22, 163, 74),
            Intent::Warning => Color32::from_rgb(217, 119, 6),
            Intent::Destructive => Color32::from_rgb(220, 38, 38),
        }
    }

    fn default_icon(self) -> Icon {
        match self {
            Intent::Accent => icon::SPARKLES.into(),
            Intent::Info => lucide::info(),
            Intent::Success => lucide::circle_check(),
            Intent::Warning => lucide::triangle_alert(),
            Intent::Destructive => lucide::circle_alert(),
        }
    }
}

/// Corner radius for rectangular controls `h` points tall, derived from the preset's chrome.
pub(crate) fn control_radius(ui: &Ui, h: f32) -> f32 {
    (ui.preset().chrome.radius * 0.45).clamp(4.0, h / 2.0)
}

// ------------------------------------------------------------------ spinner

/// Paints a rotating arc spinner of radius `r` at `center`, requesting continuous repaints.
pub fn paint_spinner(ui: &Ui, center: Pos2, r: f32, color: Color32) {
    let t = ui.input(|i| i.time) as f32;
    ui.ctx().request_repaint();
    let speed = 1.0 / animations::speed(ui.ctx()).max(0.05);
    let start = t * 5.0 * speed;
    let sweep = std::f32::consts::PI * (1.1 + 0.5 * (t * 2.2 * speed).sin());
    let n = 28;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = start + sweep * i as f32 / n as f32;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    let w = (r * 0.28).clamp(1.5, 3.5);
    ui.painter()
        .circle_stroke(center, r, Stroke::new(w, colors::with_alpha(color, 0.18)));
    ui.painter().add(Shape::line(pts, Stroke::new(w, color)));
}

/// Indeterminate loading spinner.
pub struct Spinner {
    size: f32,
    color: Option<Color32>,
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    pub fn new() -> Self {
        Self { size: 20.0, color: None }
    }

    /// Diameter in points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(6.0);
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(self.size, self.size), Sense::hover());
        let color = self.color.unwrap_or_else(|| ui.tokens().accent);
        paint_spinner(ui, rect.center(), self.size / 2.0 - 1.5, color);
        named(resp, "Loading")
    }
}

// ------------------------------------------------------------------ progress bar

/// Linear progress bar: determinate (`0.0..=1.0`) or an indeterminate sweeping segment.
pub struct ProgressBar {
    value: Option<f32>,
    height: f32,
    width: Option<f32>,
    intent: Intent,
    label: bool,
}

impl ProgressBar {
    /// Determinate bar at `fraction` (`0.0..=1.0`).
    pub fn new(fraction: f32) -> Self {
        let v = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
        Self { value: Some(v), height: 6.0, width: None, intent: Intent::Accent, label: false }
    }

    /// Sweeping bar for work of unknown length.
    pub fn indeterminate() -> Self {
        Self { value: None, ..Self::new(0.0) }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.clamp(2.0, 24.0);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(10.0));
        self
    }

    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }

    /// Shows the percentage to the right of the bar.
    pub fn show_percentage(mut self, on: bool) -> Self {
        self.label = on;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let label_w = if self.label && self.value.is_some() { 44.0 } else { 0.0 };
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, resp) =
            ui.allocate_exact_size(vec2(w, self.height.max(if label_w > 0.0 { 18.0 } else { 0.0 })), Sense::hover());
        let track = Rect::from_center_size(
            pos2(rect.left() + (w - label_w) / 2.0, rect.center().y),
            vec2((w - label_w).max(4.0), self.height),
        );
        let r = self.height / 2.0;
        let color = self.intent.color(ui);
        ui.painter().rect_filled(track, r, ui.tokens().glass(0.10));

        match self.value {
            Some(v) => {
                let shown = ui.ctx().animate_value_with_time(
                    resp.id.with("progress"),
                    v,
                    0.25 * animations::speed(ui.ctx()),
                );
                if shown > 0.0 {
                    let fill = track.with_max_x(track.left() + track.width() * shown);
                    ui.painter().rect_filled(fill, r, color);
                }
                if label_w > 0.0 {
                    ui.painter().text(
                        pos2(rect.right(), rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{:.0}%", v * 100.0),
                        typography::semibold(12.0),
                        ui.tokens().text_dim,
                    );
                }
                resp.widget_info(|| {
                    egui::WidgetInfo::slider(true, f64::from(v), "Progress")
                });
            }
            None => {
                ui.ctx().request_repaint();
                let t = (ui.input(|i| i.time) as f32 / (1.4 * animations::speed(ui.ctx()).max(0.05))).fract();
                let seg = track.width() * 0.35;
                let x0 = track.left() - seg + (track.width() + seg) * animations::ease_in_out(t);
                let fill = Rect::from_min_max(
                    pos2(x0.max(track.left()), track.top()),
                    pos2((x0 + seg).min(track.right()), track.bottom()),
                );
                if fill.width() > 0.0 {
                    ui.painter().rect_filled(fill, r, color);
                }
            }
        }
        resp
    }
}

// ------------------------------------------------------------------ badge

/// Visual weight of a [`Badge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgeVariant {
    /// Solid intent fill.
    #[default]
    Solid,
    /// Tinted fill with intent-colored text.
    Soft,
    /// Outline only.
    Outline,
}

/// Small non-interactive status label ("New", "Beta", "3 errors").
pub struct Badge<'a> {
    text: &'a str,
    variant: BadgeVariant,
    intent: Intent,
    icon: Option<Icon>,
    neutral: bool,
}

impl<'a> Badge<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, variant: BadgeVariant::Solid, intent: Intent::Accent, icon: None, neutral: false }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self.neutral = false;
        self
    }

    /// Grey "secondary" badge that ignores the intent color.
    pub fn neutral(mut self) -> Self {
        self.neutral = true;
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let font = typography::semibold(11.5);
        let g = galley(ui, self.text, font, Color32::PLACEHOLDER, f32::INFINITY);
        let icon_w = if self.icon.is_some() { 15.0 } else { 0.0 };
        let h = 20.0;
        let (rect, resp) =
            ui.allocate_exact_size(vec2(g.size().x + icon_w + 16.0, h), Sense::hover());
        let t = ui.tokens();
        let base = if self.neutral { t.text_dim } else { self.intent.color(ui) };
        let (fill, stroke, fg) = match self.variant {
            BadgeVariant::Solid if self.neutral => (t.glass(0.14), Color32::TRANSPARENT, t.text),
            BadgeVariant::Solid => {
                let s = self.intent.solid(ui);
                (s, Color32::TRANSPARENT, colors::on_fill(s))
            }
            BadgeVariant::Soft => (colors::with_alpha(base, 0.16), Color32::TRANSPARENT, base),
            BadgeVariant::Outline => (Color32::TRANSPARENT, colors::with_alpha(base, 0.55), base),
        };
        ui.painter().rect_filled(rect, h / 2.0, fill);
        if stroke != Color32::TRANSPARENT {
            ui.painter().rect_stroke(rect, h / 2.0, Stroke::new(1.0, stroke), StrokeKind::Inside);
        }
        let mut x = rect.left() + 8.0;
        if let Some(i) = self.icon {
            icon_at(ui, pos2(x + 6.0, rect.center().y), i, 12.0, fg);
            x += icon_w;
        }
        ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
        named(resp, self.text)
    }
}

// ------------------------------------------------------------------ alert

/// Result of showing an [`Alert`].
pub struct AlertResponse {
    pub response: Response,
    /// The close button was clicked.
    pub dismissed: bool,
}

/// Inline callout with an icon, title, optional description and optional close button.
pub struct Alert<'a> {
    title: &'a str,
    description: Option<&'a str>,
    intent: Intent,
    icon: Option<Icon>,
    dismissible: bool,
}

impl<'a> Alert<'a> {
    pub fn new(title: &'a str) -> Self {
        Self { title, description: None, intent: Intent::Info, icon: None, dismissible: false }
    }

    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }

    /// Overrides the intent's default icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Adds a close button; check [`AlertResponse::dismissed`].
    pub fn dismissible(mut self, on: bool) -> Self {
        self.dismissible = on;
        self
    }

    pub fn show(self, ui: &mut Ui) -> AlertResponse {
        let t = ui.tokens();
        let color = self.intent.color(ui);
        let w = ui.available_width();
        let text_x = 44.0;
        let right_pad = if self.dismissible { 40.0 } else { 16.0 };
        let text_w = (w - text_x - right_pad).max(40.0);
        let title_g = galley(ui, self.title, typography::semibold(14.0), t.text, text_w);
        let desc_g = self
            .description
            .map(|d| galley_wrapped(ui, d, typography::regular(13.0), t.text_dim, text_w, 6));
        let body_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
        let h = (body_h + 26.0).max(48.0);

        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let radius = control_radius(ui, 24.0) + 2.0;
        ui.painter().rect_filled(rect, radius, colors::with_alpha(color, if t.light { 0.08 } else { 0.10 }));
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, colors::with_alpha(color, 0.35)),
            StrokeKind::Inside,
        );

        let top = rect.top() + 13.0;
        let ic = self.icon.unwrap_or_else(|| self.intent.default_icon());
        icon_at(ui, pos2(rect.left() + 22.0, top + title_g.size().y / 2.0), ic, 17.0, color);
        let title_h = title_g.size().y;
        ui.painter().galley(pos2(rect.left() + text_x, top), title_g, t.text);
        if let Some(g) = desc_g {
            ui.painter().galley(pos2(rect.left() + text_x, top + title_h + 3.0), g, t.text_dim);
        }

        let mut dismissed = false;
        if self.dismissible {
            let x_rect = Rect::from_center_size(pos2(rect.right() - 22.0, top + title_h / 2.0), vec2(26.0, 26.0));
            let x = named(ui.interact(x_rect, resp.id.with("dismiss"), Sense::click()), "Dismiss")
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let hv = animations::anim_bool(ui.ctx(), x.id.with("h"), x.hovered(), 0.12);
            if hv > 0.0 {
                ui.painter().circle_filled(x_rect.center(), 12.0, t.glass(0.10 * hv));
            }
            icon_at(ui, x_rect.center(), icon::X, 14.0, colors::lerp_color(t.text_dim, t.text, hv));
            dismissed = x.clicked();
        }
        AlertResponse { response: named(resp, self.title), dismissed }
    }
}

// ------------------------------------------------------------------ empty state

/// Centered placeholder for views with nothing to show yet, with optional actions below.
pub struct EmptyState<'a> {
    icon: Icon,
    title: &'a str,
    description: Option<&'a str>,
}

impl<'a> EmptyState<'a> {
    pub fn new(icon: impl Into<Icon>, title: &'a str) -> Self {
        Self { icon: icon.into(), title, description: None }
    }

    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    /// Shows the placeholder; `actions` lays out buttons centered underneath.
    pub fn show<R>(self, ui: &mut Ui, actions: impl FnOnce(&mut Ui) -> R) -> R {
        let t = ui.tokens();
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 28.0, t.glass(0.07));
            icon_at(ui, r.center(), self.icon, 24.0, t.text_dim);
            ui.add_space(12.0);
            ui.label(egui::RichText::new(self.title).font(typography::semibold(16.0)).color(t.text));
            if let Some(d) = self.description {
                ui.add_space(2.0);
                ui.scope(|ui| {
                    ui.set_max_width(380.0);
                    ui.label(egui::RichText::new(d).font(typography::regular(13.0)).color(t.text_dim));
                });
            }
            ui.add_space(14.0);
            let w = ui.available_width();
            let r = ui
                .allocate_ui_with_layout(
                    vec2(w, 40.0),
                    egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Center),
                    actions,
                )
                .inner;
            ui.add_space(24.0);
            r
        })
        .inner
    }
}

// ------------------------------------------------------------------ separator

/// Horizontal rule with a centered caption ("OR", "Advanced").
pub fn separator_label(ui: &mut Ui, text: &str) -> Response {
    let t = ui.tokens();
    let g = galley(ui, &text.to_uppercase(), typography::semibold(11.0), t.text_faint, f32::INFINITY);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let gap = 10.0;
    let mid = rect.center();
    let half = g.size().x / 2.0 + gap;
    let stroke = Stroke::new(1.0, t.glass_panel(0.12));
    ui.painter().hline(rect.left()..=mid.x - half, mid.y, stroke);
    ui.painter().hline(mid.x + half..=rect.right(), mid.y, stroke);
    ui.painter().galley(mid - g.size() / 2.0, g, t.text_faint);
    resp
}

/// Thin horizontal rule spanning the available width.
pub fn separator(ui: &mut Ui) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, ui.tokens().glass_panel(0.12)));
    resp
}
