// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Action buttons: icon buttons, primary/secondary pills with press-and-hold confirmation,
//! more buttons, and animated play/pause buttons with smooth morphing and buffering rings.

use std::time::Duration;

use egui::{
    Color32, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::effects::shadows::soft_shadow;
use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{Icon, icon, icon_at, icon_turned};
use crate::utils::input::{focus_ring, hold_to_confirm_ex, named, paint_hold_hint, pointer_on};
use crate::utils::text::galley;

/// Helper conversion trait allowing duration to be specified as `f32`, `f64`, or [`Duration`].
pub trait IntoHoldSecs {
    fn into_hold_secs(self) -> f64;
}

impl IntoHoldSecs for f32 {
    fn into_hold_secs(self) -> f64 {
        self as f64
    }
}

impl IntoHoldSecs for f64 {
    fn into_hold_secs(self) -> f64 {
        self
    }
}

impl IntoHoldSecs for Duration {
    fn into_hold_secs(self) -> f64 {
        self.as_secs_f64()
    }
}

/// Response returned by [`Pill::show`].
///
/// Implements [`std::ops::Deref<Target = Response>`] so all standard `egui::Response`
/// inspection methods are available directly.
#[derive(Clone, Debug)]
pub struct PillResponse {
    pub response: Response,
    /// `true` when activated: on normal click when no hold is configured,
    /// or only on hold completion when `hold_to_confirm` is set.
    pub activated: bool,
}

impl std::ops::Deref for PillResponse {
    type Target = Response;
    fn deref(&self) -> &Self::Target {
        &self.response
    }
}

// ------------------------------------------------------------------ Pill

/// Rounded pill button with optional icon, primary/secondary tinting, and press-and-hold confirmation.
#[derive(Clone, Debug)]
pub struct Pill<'a> {
    label: &'a str,
    icon: Option<Icon>,
    primary: bool,
    accent: Option<Color32>,
    height: Option<f32>,
    radius: Option<f32>,
    padding_x: Option<f32>,
    hold: Option<(f64, &'a str)>,
    disabled: bool,
}

impl<'a> Pill<'a> {
    /// Creates a new pill button with `label`.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            primary: false,
            accent: None,
            height: None,
            radius: None,
            padding_x: None,
            hold: None,
            disabled: false,
        }
    }

    /// Sets an optional leading icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets whether this is a primary emphasized button.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Sets an explicit accent color override for primary fill or hold indicators.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Sets an explicit height override (defaults to 38.0).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets an explicit corner radius override (defaults to half height).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Sets an explicit horizontal padding override.
    pub fn padding_x(mut self, padding_x: f32) -> Self {
        self.padding_x = Some(padding_x);
        self
    }

    /// Sets whether the button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Configures press-and-hold confirmation for destructive or consequential actions.
    pub fn hold_to_confirm(mut self, duration: impl IntoHoldSecs, hint: &'a str) -> Self {
        self.hold = Some((duration.into_hold_secs(), hint));
        self
    }

    /// Allocates and paints the pill button into `ui`.
    pub fn show(self, ui: &mut Ui) -> PillResponse {
        let height = self.height.unwrap_or(38.0).max(16.0);
        let radius = self.radius.unwrap_or(height / 2.0);
        let pad_x = self.padding_x.unwrap_or(36.0);
        let text = galley(
            ui,
            self.label,
            typography::semibold(14.0),
            Color32::PLACEHOLDER,
            f32::INFINITY,
        );
        let icon_w = if self.icon.is_some() { 24.0 } else { 0.0 };
        let width = (text.size().x + icon_w + pad_x).max(height);

        let sense = if self.disabled {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), sense);
        let resp = named(resp, self.label).on_hover_cursor(if self.disabled {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::PointingHand
        });

        let h = animations::anim_bool(
            ui.ctx(),
            resp.id.with("h"),
            resp.hovered() && !self.disabled,
            0.15,
        );
        let c = &ui.preset().app.controls;
        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);

        let (fill, fg) = if self.primary && c.accent_primary {
            (
                colors::lerp_color(accent, Color32::WHITE, 0.12 * h),
                colors::on_fill(accent),
            )
        } else if self.primary {
            if ui.tokens().light {
                (
                    colors::lerp_color(ui.tokens().text, Color32::BLACK, h),
                    Color32::WHITE,
                )
            } else {
                (
                    colors::lerp_color(Color32::from_gray(240), Color32::WHITE, h),
                    Color32::from_gray(12),
                )
            }
        } else {
            (
                ui.tokens().glass(c.button_fill + c.button_hover * h),
                ui.tokens().text,
            )
        };

        let is_down = resp.is_pointer_button_down_on() && !self.disabled;
        let r = rect.shrink(if is_down {
            (1.0 - c.press_scale) * 10.0
        } else {
            0.0
        });

        if let Some([y, blur, a]) = c.shadow {
            soft_shadow(ui, r.translate(vec2(0.0, y)), radius, blur, a);
        }
        ui.painter().rect_filled(r, radius, fill);

        if c.press_fill > 0.0 && !self.primary && is_down {
            ui.painter()
                .rect_filled(r, radius, ui.tokens().glass(c.press_fill));
        }

        let edge = c.ghost_outline + c.hover_border * h;
        if edge > 0.0 && !self.primary {
            ui.painter().rect_stroke(
                r,
                radius,
                Stroke::new(1.0, ui.tokens().glass(edge)),
                StrokeKind::Inside,
            );
        }
        focus_ring(ui, &resp, r, radius);

        let (activated, progress) = if let Some((duration, hint)) = self.hold {
            if self.disabled {
                (false, 0.0)
            } else {
                let outcome = hold_to_confirm_ex(ui, &resp, resp.id, true, duration, None);
                if outcome.hint {
                    paint_hold_hint(ui, &resp, hint);
                }
                (outcome.activate, outcome.progress)
            }
        } else {
            (resp.clicked() && !self.disabled, 0.0)
        };

        if progress > 0.0 {
            let prog_w = (r.width() - 8.0) * progress;
            let prog_rect = Rect::from_min_max(
                pos2(r.left() + 4.0, r.bottom() - 3.0),
                pos2(r.left() + 4.0 + prog_w, r.bottom() - 1.0),
            );
            ui.painter().rect_filled(prog_rect, 1.0, accent);
        }

        let mut x = r.left() + (pad_x / 2.0);
        if let Some(icon) = &self.icon {
            icon_at(ui, pos2(x + 8.0, r.center().y), icon.clone(), 17.0, fg);
            x += icon_w;
        }
        ui.painter()
            .galley(pos2(x, r.center().y - text.size().y / 2.0), text, fg);

        PillResponse {
            response: resp,
            activated,
        }
    }
}

/// Convenience function to render a standard [`Pill`].
pub fn pill(ui: &mut Ui, label: &str, primary: bool) -> Response {
    Pill::new(label).primary(primary).show(ui).response
}

// ------------------------------------------------------------------ IconButton

/// Compact circular icon button with hover animations, turning, and accessible naming.
#[derive(Clone, Debug)]
pub struct IconButton<'a> {
    icon: Icon,
    a11y_name: &'a str,
    size: Option<f32>,
    icon_size: Option<f32>,
    accent: Option<Color32>,
    radius: Option<f32>,
    height: Option<f32>,
    active: bool,
    turned: Option<[f32; 2]>,
    disabled: bool,
}

impl<'a> IconButton<'a> {
    /// Creates a new icon button with `icon` and accessible name.
    pub fn new(icon: impl Into<Icon>, a11y_name: &'a str) -> Self {
        Self {
            icon: icon.into(),
            a11y_name,
            size: None,
            icon_size: None,
            accent: None,
            radius: None,
            height: None,
            active: false,
            turned: None,
            disabled: false,
        }
    }

    /// Sets button diameter / size.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets glyph / icon size.
    pub fn icon_size(mut self, icon_size: f32) -> Self {
        self.icon_size = Some(icon_size);
        self
    }

    /// Sets explicit accent color.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Sets explicit corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Sets explicit height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets whether the icon button is currently active / selected.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Configures hover growth and rotation `[scale, degrees]`.
    pub fn turned(mut self, hover: Option<[f32; 2]>) -> Self {
        self.turned = hover;
        self
    }

    /// Sets hover growth and rotation degrees.
    pub fn turning(mut self, scale: f32, degrees: f32) -> Self {
        self.turned = Some([scale, degrees]);
        self
    }

    /// Sets whether button is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Allocates and paints the icon button into `ui`.
    pub fn show(self, ui: &mut Ui) -> Response {
        let glyph_size = self.icon_size.unwrap_or(18.0);
        let d = self
            .size
            .or(self.height)
            .unwrap_or(glyph_size + 16.0)
            .max(16.0);
        let radius = self.radius.unwrap_or(d / 2.0);

        let sense = if self.disabled {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(d), sense);
        let resp = named(resp, self.a11y_name)
            .on_hover_text(self.a11y_name)
            .on_hover_cursor(if self.disabled {
                egui::CursorIcon::Default
            } else {
                egui::CursorIcon::PointingHand
            });

        let hovered = pointer_on(&resp) && !self.disabled;
        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), hovered, 0.15);
        let c = &ui.preset().app.controls;

        let turned_t = self.turned.map_or(0.0, |_| {
            animations::anim_bool(ui.ctx(), resp.id.with("turn"), hovered, 0.3)
        });
        let [grow, degrees] = self
            .turned
            .map_or([1.0, 0.0], |[s, a]| [1.0 + (s - 1.0) * turned_t, a * turned_t]);

        if h > 0.0 {
            ui.painter()
                .circle_filled(rect.center(), (d / 2.0) * grow, ui.tokens().glass(0.10 * h));
            let outline = c.ghost_outline.max(c.hover_border);
            if outline > 0.0 {
                ui.painter().circle_stroke(
                    rect.center(),
                    (d / 2.0) * grow,
                    Stroke::new(1.0, ui.tokens().glass(outline * h)),
                );
            }
        }

        if c.press_fill > 0.0 && resp.is_pointer_button_down_on() && !self.disabled {
            ui.painter()
                .circle_filled(rect.center(), d / 2.0, ui.tokens().glass(c.press_fill));
        }

        focus_ring(ui, &resp, rect, radius);

        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);
        let active_color = if self.active {
            accent
        } else {
            ui.tokens().text
        };
        let idle_color = colors::lerp_color(
            colors::with_alpha(ui.tokens().text_dim, c.idle_alpha.clamp(0.5, 1.0)),
            active_color,
            h,
        );
        let color = if self.active { active_color } else { idle_color };

        let press = if resp.is_pointer_button_down_on() && !self.disabled {
            c.press_scale
        } else {
            1.0 + (c.hover_scale - 1.0) * h
        };

        let effective_size = glyph_size * press * grow;
        if degrees != 0.0 {
            icon_turned(
                ui,
                rect.center(),
                self.icon.clone(),
                effective_size,
                color,
                degrees,
            );
        } else {
            icon_at(ui, rect.center(), self.icon.clone(), effective_size, color);
        }

        resp
    }
}

/// Convenience function to render a standard [`IconButton`].
pub fn icon_button(ui: &mut Ui, icon: impl Into<Icon>, a11y_name: &str) -> Response {
    IconButton::new(icon, a11y_name).show(ui)
}

// ------------------------------------------------------------------ MoreButton

/// Button displaying three dots (horizontal or vertical) for opening overflow menus.
#[derive(Clone, Debug)]
pub struct MoreButton<'a> {
    a11y_name: &'a str,
    size: Option<f32>,
    accent: Option<Color32>,
    radius: Option<f32>,
    horizontal: Option<bool>,
}

impl<'a> MoreButton<'a> {
    /// Creates a new more button with accessible name.
    pub fn new(a11y_name: &'a str) -> Self {
        Self {
            a11y_name,
            size: None,
            accent: None,
            radius: None,
            horizontal: None,
        }
    }

    /// Sets explicit diameter / size.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets explicit accent color.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Sets corner radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Overrides orientation to horizontal (`true`) or vertical (`false`).
    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = Some(horizontal);
        self
    }

    /// Allocates and paints the button.
    pub fn show(self, ui: &mut Ui) -> Response {
        let size = self.size.unwrap_or(38.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        self.show_in_rect(ui, rect, resp.id)
    }

    /// Paints the button inside an existing allocated `rect`.
    pub fn show_in_rect(self, ui: &mut Ui, rect: Rect, id: Id) -> Response {
        let resp = named(ui.interact(rect, id, Sense::click()), self.a11y_name)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open, 0.15);

        let radius = self.radius.unwrap_or(rect.height() / 2.0);
        if resp.hovered() || open {
            ui.painter()
                .rect_filled(rect, radius, ui.tokens().glass(0.10 + 0.08 * h));
        }

        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);
        let lit = if ui.preset().app.card_look.menu_hover_accent {
            accent
        } else {
            ui.tokens().text
        };
        let color = if resp.hovered() || open {
            lit
        } else {
            ui.tokens().text_dim
        };

        let across = self
            .horizontal
            .unwrap_or_else(|| ui.preset().app.row_look.menu_dots_across);

        if across {
            for dx in [-5.5, 0.0, 5.5] {
                ui.painter()
                    .circle_filled(rect.center() + vec2(dx, 0.0), 1.7, color);
            }
        } else {
            icon_at(ui, rect.center(), icon::ELLIPSIS_VERTICAL, 18.0, color);
        }

        focus_ring(ui, &resp, rect, radius);
        resp
    }
}

/// A round button the height of a [`pill`], for overflow menus.
pub fn more_pill(ui: &mut Ui, name: &str) -> Response {
    MoreButton::new(name).size(38.0).show(ui)
}

/// Paints a more button in an existing `rect`.
pub fn more_button(ui: &mut Ui, rect: Rect, id: Id, label: &str) -> Response {
    MoreButton::new(label).show_in_rect(ui, rect, id)
}

// ------------------------------------------------------------------ PlayPauseButton

/// Animated play/pause button with smooth geometric morphing between triangle and pause bars,
/// plus an optional buffering spinner ring.
#[derive(Clone, Debug)]
pub struct PlayPauseButton {
    playing: bool,
    size: Option<f32>,
    accent: Option<Color32>,
    buffering: bool,
    a11y_name: Option<&'static str>,
}

impl PlayPauseButton {
    /// Creates a new play/pause button with playback state `playing`.
    pub fn new(playing: bool) -> Self {
        Self {
            playing,
            size: None,
            accent: None,
            buffering: false,
            a11y_name: None,
        }
    }

    /// Sets diameter / size.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets explicit accent color.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Sets whether playback is currently buffering (shows spinning ring).
    pub fn buffering(mut self, buffering: bool) -> Self {
        self.buffering = buffering;
        self
    }

    /// Sets explicit accessible name.
    pub fn a11y_name(mut self, name: &'static str) -> Self {
        self.a11y_name = Some(name);
        self
    }

    /// Allocates and paints the button.
    pub fn show(self, ui: &mut Ui) -> Response {
        let size = self.size.unwrap_or(44.0).max(16.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let name = self.a11y_name.unwrap_or(if self.playing {
            "Pause"
        } else {
            "Play"
        });
        let resp = named(resp, name).on_hover_cursor(egui::CursorIcon::PointingHand);

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let accent = self.accent.unwrap_or_else(|| ui.tokens().accent);
        let fill = colors::lerp_color(accent, Color32::WHITE, 0.12 * h);
        let fg = colors::on_fill(accent);

        ui.painter().circle_filled(rect.center(), size / 2.0, fill);
        focus_ring(ui, &resp, rect, size / 2.0);

        let glyph_r = size * 0.28;
        let morph = animations::anim_bool(ui.ctx(), resp.id.with("morph"), self.playing, 0.2);
        paint_play_pause_morphed(ui, rect.center(), glyph_r, fg, morph);

        if self.buffering {
            paint_buffering_spinner(ui, rect.center(), size / 2.0 + 3.0, accent);
        }

        resp
    }
}

/// Paints the play/pause glyph: pause bars when `playing`, play triangle otherwise.
pub fn play_pause_glyph(ui: &Ui, center: Pos2, r: f32, color: Color32, playing: bool) {
    if playing {
        pause_bars(ui, center, r, color);
    } else {
        play_triangle(ui, center, r, color);
    }
}

/// Paints a play triangle with centroid at `center` so it stays optically centered.
pub fn play_triangle(ui: &Ui, center: Pos2, r: f32, color: Color32) {
    let pts = vec![
        center + vec2(-r * 0.6 + (r / 15.0), -r),
        center + vec2(r + (r / 15.0), 0.0),
        center + vec2(-r * 0.6 + (r / 15.0), r),
    ];
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Paints two vertical pause bars centered at `center`.
pub fn pause_bars(ui: &Ui, center: Pos2, r: f32, color: Color32) {
    for dx in [-r * 0.45, r * 0.45] {
        let bar = Rect::from_center_size(center + vec2(dx, 0.0), vec2(r * 0.42, r * 1.7));
        ui.painter().rect_filled(bar, 1.5, color);
    }
}

/// Smoothly morphs two halves of a play triangle into two pause bars based on `t` (`0.0..=1.0`).
fn paint_play_pause_morphed(ui: &Ui, center: Pos2, r: f32, color: Color32, t: f32) {
    if t <= 0.001 {
        play_triangle(ui, center, r, color);
        return;
    }
    if t >= 0.999 {
        pause_bars(ui, center, r, color);
        return;
    }

    // Morph left bar from left half of play triangle to left pause bar.
    // Morph right bar from right tip of play triangle to right pause bar.
    let lerp_pt = |p0: Pos2, p1: Pos2| pos2(egui::lerp(p0.x..=p1.x, t), egui::lerp(p0.y..=p1.y, t));

    // Pause bars geometry
    let l_pause = [
        center + vec2(-0.66 * r, -0.85 * r),
        center + vec2(-0.24 * r, -0.85 * r),
        center + vec2(-0.24 * r, 0.85 * r),
        center + vec2(-0.66 * r, 0.85 * r),
    ];
    let r_pause = [
        center + vec2(0.24 * r, -0.85 * r),
        center + vec2(0.66 * r, -0.85 * r),
        center + vec2(0.66 * r, 0.85 * r),
        center + vec2(0.24 * r, 0.85 * r),
    ];

    // Triangle halves geometry
    let x_back = -0.6 * r + (r / 15.0);
    let x_mid = 0.0;
    let x_tip = r + (r / 15.0);

    let l_play = [
        center + vec2(x_back, -r),
        center + vec2(x_mid, -0.55 * r),
        center + vec2(x_mid, 0.55 * r),
        center + vec2(x_back, r),
    ];
    let r_play = [
        center + vec2(x_mid, -0.55 * r),
        center + vec2(x_tip, 0.0),
        center + vec2(x_tip, 0.0),
        center + vec2(x_mid, 0.55 * r),
    ];

    let l_poly: Vec<Pos2> = l_play
        .iter()
        .zip(&l_pause)
        .map(|(&p0, &p1)| lerp_pt(p0, p1))
        .collect();
    let r_poly: Vec<Pos2> = r_play
        .iter()
        .zip(&r_pause)
        .map(|(&p0, &p1)| lerp_pt(p0, p1))
        .collect();

    ui.painter()
        .add(egui::Shape::convex_polygon(l_poly, color, Stroke::NONE));
    ui.painter()
        .add(egui::Shape::convex_polygon(r_poly, color, Stroke::NONE));
}

/// Paints an animated buffering arc spinner ring.
fn paint_buffering_spinner(ui: &Ui, center: Pos2, radius: f32, color: Color32) {
    let time = ui.ctx().input(|i| i.time) as f32;
    ui.ctx().request_repaint();

    let start_angle = (time * 5.0) % std::f32::consts::TAU;
    let sweep = std::f32::consts::PI * 0.75;
    const STEPS: usize = 16;

    let points: Vec<Pos2> = (0..=STEPS)
        .map(|step| {
            let frac = step as f32 / STEPS as f32;
            let angle = start_angle + frac * sweep;
            let (sin, cos) = angle.sin_cos();
            center + vec2(cos * radius, sin * radius)
        })
        .collect();

    ui.painter().add(egui::Shape::line(
        points,
        Stroke::new(2.0, colors::with_alpha(color, 0.85)),
    ));
}

// ------------------------------------------------------------------ Button (shadcn-style variants)

/// Visual variant of a [`Button`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// Solid accent fill: the main action of a view.
    #[default]
    Default,
    /// Soft neutral fill.
    Secondary,
    /// Transparent with a hairline border.
    Outline,
    /// No chrome until hovered: toolbars and menus.
    Ghost,
    /// Solid red for irreversible actions.
    Destructive,
    /// Accent-colored text that underlines on hover.
    Link,
}

/// Size of a [`Button`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonSize {
    Sm,
    #[default]
    Md,
    Lg,
    /// Square button sized for a single icon.
    Icon,
}

impl ButtonSize {
    fn metrics(self) -> (f32, f32, f32) {
        // (height, horizontal padding, font size)
        match self {
            ButtonSize::Sm => (30.0, 12.0, 13.0),
            ButtonSize::Md => (36.0, 16.0, 14.0),
            ButtonSize::Lg => (42.0, 22.0, 15.0),
            ButtonSize::Icon => (36.0, 0.0, 14.0),
        }
    }
}

/// Rectangular button with shadcn-style variants, sizes, icons, and a loading state.
pub struct Button<'a> {
    label: &'a str,
    variant: ButtonVariant,
    size: ButtonSize,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    disabled: bool,
    loading: bool,
    selected: bool,
    min_width: f32,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            variant: ButtonVariant::Default,
            size: ButtonSize::Md,
            icon: None,
            trailing: None,
            disabled: false,
            loading: false,
            selected: false,
            min_width: 0.0,
        }
    }

    /// Square icon-only button; `a11y_name` is announced to screen readers and shown on hover.
    pub fn icon_only(icon: impl Into<Icon>, a11y_name: &'a str) -> Self {
        Self::new(a11y_name).icon(icon).size(ButtonSize::Icon).variant(ButtonVariant::Ghost)
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn secondary(self) -> Self {
        self.variant(ButtonVariant::Secondary)
    }

    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    pub fn destructive(self) -> Self {
        self.variant(ButtonVariant::Destructive)
    }

    pub fn link(self) -> Self {
        self.variant(ButtonVariant::Link)
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn small(self) -> Self {
        self.size(ButtonSize::Sm)
    }

    pub fn large(self) -> Self {
        self.size(ButtonSize::Lg)
    }

    /// Leading icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Trailing icon (e.g. a chevron for dropdown triggers).
    pub fn trailing_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.trailing = Some(icon.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Replaces the leading icon with a spinner and ignores clicks.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Keeps the hovered look, e.g. while the button's menu is open.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width.max(0.0);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (h, pad, font_px) = self.size.metrics();
        let icon_only = self.size == ButtonSize::Icon;
        let font = typography::semibold(font_px);
        let text = (!icon_only).then(|| galley(ui, self.label, font, Color32::PLACEHOLDER, f32::INFINITY));
        let icon_px = font_px + 2.0;
        let gap = 7.0;
        let lead = self.icon.is_some() || self.loading;
        let content_w = text.as_ref().map_or(0.0, |g| g.size().x)
            + if lead { icon_px + if icon_only { 0.0 } else { gap } } else { 0.0 }
            + if self.trailing.is_some() { icon_px + gap } else { 0.0 };
        let width = if icon_only { h } else { (content_w + 2.0 * pad).max(self.min_width) };

        let inert = self.disabled || self.loading;
        let (rect, resp) = ui.allocate_exact_size(vec2(width, h), if inert { Sense::hover() } else { Sense::click() });
        let mut resp = named(resp, self.label);
        if !inert {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        if icon_only {
            resp = resp.on_hover_text(self.label);
        }

        let t = ui.tokens();
        let hot = (resp.hovered() && !inert) || self.selected;
        let hv = animations::anim_bool(ui.ctx(), resp.id.with("h"), hot, 0.12);
        let down = resp.is_pointer_button_down_on() && !inert;
        let radius = (ui.preset().chrome.radius * 0.45).clamp(4.0, h / 2.0);
        let r = if down { rect.shrink(1.0) } else { rect };
        let lift = |c: Color32| {
            if t.light {
                colors::lerp_color(c, Color32::BLACK, 0.10 * hv)
            } else {
                colors::lerp_color(c, Color32::WHITE, 0.12 * hv)
            }
        };

        let destructive = Color32::from_rgb(220, 38, 38);
        let (fill, stroke, fg) = match self.variant {
            ButtonVariant::Default => {
                let a = t.accent;
                (lift(a), None, colors::on_fill(a))
            }
            ButtonVariant::Secondary => (t.glass(0.10 + 0.06 * hv), None, t.text),
            ButtonVariant::Outline => (t.glass(0.07 * hv), Some(t.glass(0.18 + 0.06 * hv)), t.text),
            ButtonVariant::Ghost => (t.glass(0.09 * hv), None, t.text),
            ButtonVariant::Destructive => (lift(destructive), None, Color32::WHITE),
            ButtonVariant::Link => (Color32::TRANSPARENT, None, t.readable_accent()),
        };

        let mut painter = ui.painter().clone();
        if self.disabled {
            painter.set_opacity(0.45);
        }
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(r, radius, fill);
        }
        if let Some(s) = stroke {
            painter.rect_stroke(r, radius, Stroke::new(1.0, s), StrokeKind::Inside);
        }
        focus_ring(ui, &resp, r, radius);

        let mut x = r.center().x - content_w / 2.0;
        let cy = r.center().y;
        if self.loading {
            crate::components::feedback::paint_spinner(ui, pos2(x + icon_px / 2.0, cy), icon_px / 2.0 - 1.0, fg);
            x += icon_px + gap;
        } else if let Some(i) = self.icon.clone() {
            paint_icon_with(&painter, ui, pos2(x + icon_px / 2.0, cy), i, icon_px, fg);
            x += icon_px + if icon_only { 0.0 } else { gap };
        }
        if let Some(g) = text {
            let w = g.size().x;
            let top = cy - g.size().y / 2.0;
            painter.galley(pos2(x, top), g, fg);
            if self.variant == ButtonVariant::Link && hv > 0.0 {
                painter.hline(x..=x + w, top + font_px + 3.0, Stroke::new(1.0, colors::with_alpha(fg, hv)));
            }
            x += w + gap;
        }
        if let Some(i) = self.trailing.clone() {
            paint_icon_with(&painter, ui, pos2(x + icon_px / 2.0, cy), i, icon_px - 2.0, colors::with_alpha(fg, 0.75));
        }

        let enabled = !inert;
        let label = self.label;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        resp
    }
}

/// Paints `icon` honoring the painter's opacity (used for disabled buttons).
fn paint_icon_with(painter: &egui::Painter, ui: &Ui, center: Pos2, icon: Icon, size: f32, color: Color32) {
    let color = colors::with_alpha(color, painter.opacity());
    icon_at(ui, center, icon, size, color);
}
