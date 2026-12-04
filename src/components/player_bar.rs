// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Parameterized `PlaybackBar` component (`components/player_bar.rs`).

use egui::{
    Align2, Color32, CursorIcon, Id, Order, PointerButton, Pos2, Rect, Response,
    Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

pub use crate::components::lists::RatingState as TrackRating;
use crate::components::badges::{paint_cutout_badge, paint_disc};
use crate::components::buttons::{icon_button, more_button, pause_bars, play_triangle};
use crate::components::cards::CardImage;
use crate::components::inputs::VolumeSlider;
use crate::components::lists::RatingState;
use crate::components::menus::{menu_action, menu_body, menu_popup, right_click_menu};
use crate::components::tooltips::{TextLink, time_toggle};
use crate::effects::backdrop::{KawarpBackground, KawarpParams};
use crate::effects::blur::{Frost, frost, glass_ready};
use crate::effects::gradients::{hgradient, vgradient};
use crate::effects::shadows::soft_shadow_placed;
use crate::theme::presets::{BarLayout, PlayButton, PlayerBar as PresetPlayerBar, ProgressAt, TimeAt};
use crate::theme::{ThemeContextExt, ThemeUiExt, animations, colors, presets, typography};
use crate::utils::icons::{icon, icon_at, paint_dislike, paint_heart};
use crate::utils::input::{Autoscroll, SeekWheel, named};
use crate::utils::text::{faded_text_at, galley, text_at_elided, time_galley, tip_if_elided};

/// How far above the player bar's progress line, along its top edge, a press still grabs it.
const SEEK_LIP: f32 = 6.0;
const ALBUM_MIN_W: f32 = 48.0;

/// Playback repeat mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// A-B loop segment definition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AbRange {
    pub start: f32,
    pub end: Option<f32>,
}

/// Mutable playback state binding for [`PlaybackBar`].
#[derive(Clone, Debug)]
pub struct PlaybackState {
    pub playing: bool,
    pub buffering: bool,
    pub position: f32,
    pub duration: f32,
    pub seek_drag: Option<f32>,
    pub volume: f32,
    pub muted_restore: Option<f32>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub rating: Option<RatingState>,
    pub ab_loop: Option<AbRange>,
    pub show_remaining: bool,
    pub expanded: bool,
    pub seek_knob_always: bool,
    pub seek_wheel: SeekWheel,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            playing: false,
            buffering: false,
            position: 0.0,
            duration: 0.0,
            seek_drag: None,
            volume: 0.8,
            muted_restore: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            rating: None,
            ab_loop: None,
            show_remaining: false,
            expanded: false,
            seek_knob_always: false,
            seek_wheel: SeekWheel::new(),
        }
    }
}

/// Metadata of the track currently displayed in [`PlaybackBar`].
#[derive(Clone, Default)]
pub struct TrackMeta<'a> {
    pub title: &'a str,
    pub badge: Option<char>,
    pub artists: &'a [TextLink<'a>],
    pub album: Option<TextLink<'a>>,
    pub cover: CardImage<'a>,
}

/// Interaction events emitted by [`PlaybackBar`] in a single frame.
#[derive(Clone, Debug, Default)]
pub struct PlaybackBarOutput {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub seek_to: Option<f32>,
    pub volume_changed: Option<f32>,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub rating_changed: Option<RatingState>,
    pub ab_loop_changed: Option<Option<AbRange>>,
    pub artist_clicked: Option<usize>,
    pub album_clicked: bool,
    pub toggle_expanded: bool,
}

/// Formats seconds as "M:SS" or "H:MM:SS".
pub fn fmt_time(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn fmt_left(pos: f32, total: f32, left: bool) -> Option<String> {
    (left && total > 0.0).then(|| {
        let rem = (total as u32).saturating_sub(pos as u32);
        format!("-{}", fmt_time(rem))
    })
}

fn fmt_running(pos: f32, total: f32, left: bool) -> String {
    format!(
        "{} / {}",
        fmt_left(pos, total, left).unwrap_or_else(|| fmt_time(pos as u32)),
        fmt_time(total as u32)
    )
}

/// Parameterized playback bar builder.
pub struct PlaybackBar<'a> {
    state: &'a mut PlaybackState,
    track: Option<TrackMeta<'a>>,
    backdrop_art: Option<&'a KawarpBackground>,
    track_menu: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
    right_extras: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
    accent: Option<Color32>,
}

impl<'a> PlaybackBar<'a> {
    pub fn new(state: &'a mut PlaybackState) -> Self {
        Self {
            state,
            track: None,
            backdrop_art: None,
            track_menu: None,
            right_extras: None,
            accent: None,
        }
    }

    pub fn track(mut self, track: Option<TrackMeta<'a>>) -> Self {
        self.track = track;
        self
    }

    pub fn backdrop_art(mut self, art: Option<&'a KawarpBackground>) -> Self {
        self.backdrop_art = art;
        self
    }

    pub fn track_menu(mut self, menu: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.track_menu = Some(Box::new(menu));
        self
    }

    pub fn right_extras(mut self, extras: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.right_extras = Some(Box::new(extras));
        self
    }

    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn show(self, ui: &mut Ui) -> PlaybackBarOutput {
        let mut out = PlaybackBarOutput::default();

        // Review Focus #1: sanitize numeric inputs
        let safe_duration = if self.state.duration.is_finite() && self.state.duration > 0.0 {
            self.state.duration
        } else {
            0.0
        };
        self.state.duration = safe_duration;

        let safe_position = if self.state.position.is_finite() {
            if safe_duration > 0.0 {
                self.state.position.clamp(0.0, safe_duration)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.state.position = safe_position;

        let safe_volume = if self.state.volume.is_finite() {
            self.state.volume.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.state.volume = safe_volume;

        let full_allocated = ui.max_rect();
        if !full_allocated.is_positive() {
            return out;
        }

        let ctx = ui.ctx().clone();
        let preset = ctx.preset();
        let chrome = &preset.chrome;
        let tokens = ui.tokens();
        let accent = self.accent.unwrap_or(tokens.accent);

        let is_floating = chrome.player_bar == PresetPlayerBar::Floating;
        let full = if is_floating {
            let [margin_x, margin_y] = chrome.bar_margin;
            let max_w = chrome.bar_max_px.unwrap_or(full_allocated.width());
            let w = (full_allocated.width() - 2.0 * margin_x).min(max_w).max(0.0);
            let h = chrome.bar_height.min(full_allocated.height());
            let center_x = full_allocated.center().x;
            let bottom = full_allocated.bottom() - margin_y;
            Rect::from_center_size(pos2(center_x, bottom - h / 2.0), vec2(w, h))
        } else {
            full_allocated
        };

        if !full.is_positive() {
            return out;
        }

        let now = ctx.input(|i| i.time);

        // Empty space click opens / toggles expanded
        let bg_resp = ui.interact(full, ui.scope_id().with("bar-bg"), Sense::click());
        if bg_resp.clicked() {
            self.state.expanded = !self.state.expanded;
            out.toggle_expanded = true;
        }

        // Render bar background
        let bar_radius = if is_floating {
            chrome.bar_radius.min(full.height() / 2.0)
        } else {
            0.0
        };

        let bar_fill_color = presets::hex(&chrome.bar_color)
            .filter(|_| !tokens.light)
            .unwrap_or_else(|| tokens.panel(preset.app.bar_alpha));

        if is_floating {
            // Soft shadow behind floating pill
            if let Some([_px_down, blur, alpha]) = chrome.bar_shadow {
                soft_shadow_placed(ui, full, bar_radius, blur, alpha);
            } else {
                soft_shadow_placed(ui, full, bar_radius, 24.0, 0.35);
            }

            // Dual-Kawase frost blur when glass is ready, fallback alpha >= 0.85
            if glass_ready(&ctx) {
                frost(
                    ui.painter(),
                    full,
                    Frost {
                        look: preset.app.glass.bar.unwrap_or([16.0, 1.2, 1.0]),
                        radius: bar_radius,
                        opacity: 1.0,
                        fade: 0.0,
                    },
                );
                ui.painter().rect_filled(full, bar_radius, bar_fill_color);
            } else {
                let fallback = if tokens.light {
                    colors::with_alpha(Color32::WHITE, 0.88)
                } else {
                    colors::with_alpha(Color32::from_gray(18), 0.92)
                };
                ui.painter().rect_filled(full, bar_radius, fallback);
            }

            if let Some(border_a) = chrome.bar_border_alpha {
                ui.painter().rect_stroke(
                    full,
                    bar_radius,
                    Stroke::new(1.0, tokens.glass(border_a)),
                    StrokeKind::Inside,
                );
            }
        } else {
            // Docked bar background
            ui.painter().rect_filled(full, 0.0, bar_fill_color);

            // Bar tint multi-stop gradient if specified
            if chrome.bar_tint.len() >= 2 && chrome.bar_tint_alpha > 0.0 && !tokens.light {
                let stops = chrome.bar_tint.len();
                for i in 0..stops - 1 {
                    let at = |k: usize| {
                        let c = presets::paint(&chrome.bar_tint[k], accent);
                        colors::with_alpha(c, chrome.bar_tint_alpha)
                    };
                    let seg = Rect::from_min_max(
                        pos2(egui::lerp(full.x_range(), i as f32 / (stops - 1) as f32), full.top()),
                        pos2(egui::lerp(full.x_range(), (i + 1) as f32 / (stops - 1) as f32), full.bottom()),
                    );
                    hgradient(ui.painter(), seg, at(i), at(i + 1));
                }
            }

            if chrome.bar_edge_top && chrome.bar_border_alpha.is_some() && (chrome.bar_np_border || !self.state.expanded) {
                let a = chrome.bar_border_alpha.unwrap_or(0.1);
                let c = presets::hex(&chrome.bar_edge_color).map_or(tokens.glass(a), |c| colors::with_alpha(c, a));
                ui.painter().hline(full.x_range(), full.top() + 0.5, Stroke::new(1.0, c));
            }

            if let Some([px, a]) = chrome.bar_docked_shadow.filter(|_| !self.state.expanded) {
                let p = ctx.layer_painter(egui::LayerId::new(Order::Middle, Id::unique("bar-shadow")));
                vgradient(&p, Rect::from_min_max(pos2(full.left(), full.top() - px), pos2(full.right(), full.top())), Color32::TRANSPARENT, colors::shade(a));
            }
        }

        // Cover art tint showing through bar
        if chrome.bar_cover_alpha > 0.0 && !self.state.expanded && self.track.is_some() {
            if let Some(bg) = self.backdrop_art {
                let b = &preset.background;
                let screen = ctx.content_rect();
                bg.paint(
                    &ui.painter().with_clip_rect(full),
                    screen,
                    KawarpParams {
                        time: 0.0,
                        blend: 1.0,
                        intensity: 0.0,
                        saturation: b.saturation,
                        dim: chrome.bar_cover_alpha,
                        scale: b.scale,
                        contrast: 1.0,
                        dither: b.dither,
                        rotate: 0.0,
                        alpha: 1.0,
                    },
                );
            }
        }

        // Progress line calculations
        let inset = if is_floating { bar_radius } else { 0.0 }.max(chrome.progress_inset);
        let track_rect = full.shrink2(vec2(inset, 0.0));
        let progress_px = chrome.progress_px;
        let progress_r = chrome.progress_radius;
        let progress_thumb = chrome.progress_thumb;
        let at_bottom = chrome.progress_at == ProgressAt::Bottom;
        let above = chrome.progress_at == ProgressAt::AboveTransport;

        let progress_color_raw = presets::paint(&chrome.progress_color, accent);
        let progress_color = if chrome.progress_color == "white" { tokens.text } else { progress_color_raw };
        let progress_track = colors::over(tokens.glass(chrome.progress_track), tokens.bg);
        let readable = |c: Color32| if tokens.light { colors::deepen(c, progress_track, 3.0) } else { c };
        let progress_color = colors::with_alpha(readable(progress_color), chrome.progress_alpha);

        let edge_y = if at_bottom {
            full.bottom() - progress_px
        } else if above {
            full.top() + 18.0
        } else {
            full.top()
        };

        let progress_track_rect = if above {
            let pw = chrome.progress_width_frac.unwrap_or(0.33) * full.width();
            Rect::from_center_size(
                pos2(full.center().x + chrome.transport_shift + chrome.transport_shift_frac * full.width(), edge_y),
                vec2(pw.max(20.0), progress_px),
            )
        } else {
            Rect::from_min_size(pos2(track_rect.left(), edge_y), vec2(track_rect.width(), progress_px))
        };

        // Interactive hit area around progress bar
        let bar_hit = if above {
            progress_track_rect.expand2(vec2(0.0, 6.0))
        } else if at_bottom {
            Rect::from_min_max(pos2(track_rect.left(), full.bottom() - 14.0), pos2(track_rect.right(), full.bottom()))
        } else {
            Rect::from_min_size(pos2(track_rect.left(), edge_y), vec2(track_rect.width(), 14.0))
        };

        let resp = ui.interact(bar_hit, ui.scope_id().with("progress"), Sense::click_and_drag());
        let resp = if safe_duration > 0.0 { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };

        // Knob area and hit
        let effective_pos = self.state.seek_drag.unwrap_or(self.state.position);
        let knob_frac = if safe_duration > 0.0 { (effective_pos / safe_duration).clamp(0.0, 1.0) } else { 0.0 };
        let knob_at = pos2(
            progress_track_rect.left() + progress_track_rect.width() * knob_frac,
            progress_track_rect.center().y,
        );
        let knob_size = chrome.progress_thumb_pill.map_or(Vec2::splat(2.0 * chrome.progress_thumb_px), |[w, h]| vec2(w, h));
        let knob_rect = Rect::from_center_size(knob_at, knob_size);
        let always = progress_thumb && self.state.seek_knob_always && safe_duration > 0.0;

        let knob_resp = always.then(|| {
            let knob = egui::Area::new(ui.scope_id().with("seek-knob-hit"))
                .order(Order::Middle)
                .constrain(false)
                .fixed_pos(knob_rect.min)
                .show(ui.ctx(), |ui| ui.allocate_rect(knob_rect, Sense::click_and_drag()));
            ui.ctx().move_to_top(knob.response.layer_id);
            knob.inner.on_hover_cursor(CursorIcon::PointingHand)
        });

        let lip = Rect::from_min_max(pos2(track_rect.left(), edge_y - SEEK_LIP), pos2(track_rect.right(), edge_y));
        let lip_resp = (!above && !at_bottom && safe_duration > 0.0).then(|| {
            let area = egui::Area::new(ui.scope_id().with("seek-lip-hit"))
                .order(Order::Middle)
                .constrain(false)
                .fixed_pos(lip.min)
                .show(ui.ctx(), |ui| ui.allocate_rect(lip, Sense::click_and_drag()));
            area.inner.on_hover_cursor(CursorIcon::PointingHand)
        });

        let any = |f: fn(&Response) -> bool| f(&resp) || knob_resp.as_ref().is_some_and(f) || lip_resp.as_ref().is_some_and(f);
        let at_pos = |f: fn(&Response) -> Option<Pos2>| f(&resp).or_else(|| knob_resp.as_ref().and_then(f)).or_else(|| lip_resp.as_ref().and_then(f));

        self.state.seek_wheel.hover(&resp);
        if let Some(k) = &knob_resp {
            self.state.seek_wheel.hover(k);
        }
        if let Some(l) = &lip_resp {
            self.state.seek_wheel.hover(l);
        }

        // Handle seek clicks and drags
        if safe_duration > 0.0 {
            if let Some(p) = at_pos(Response::interact_pointer_pos) {
                let t = ((p.x - progress_track_rect.left()) / progress_track_rect.width().max(1.0)).clamp(0.0, 1.0) * safe_duration;
                if any(|r| r.dragged_by(PointerButton::Primary)) {
                    self.state.seek_drag = Some(t);
                }
                if any(|r| r.drag_stopped_by(PointerButton::Primary)) || any(Response::clicked) {
                    self.state.seek_drag = None;
                    out.seek_to = Some(t);
                }
            }
        }

        let dragging = any(|r| r.dragged_by(PointerButton::Primary));
        let was_drag_id = ui.scope_id().with("seek-was-dragged");
        if ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(was_drag_id), dragging))
            && !dragging
            && let Some(t) = self.state.seek_drag.take()
        {
            out.seek_to = Some(t);
        }

        // Paint progress bar
        let h_anim = animations::anim_bool(&ctx, "progress-h", any(Response::hovered) || any(Response::dragged), 0.15);
        let thick = progress_px + if progress_thumb { 2.0 * h_anim } else { 0.0 };
        let line_y = if at_bottom { edge_y - (thick - progress_px) } else { edge_y };
        let line = Rect::from_min_size(pos2(progress_track_rect.left(), line_y), vec2(progress_track_rect.width(), thick));

        ui.painter().rect_filled(line, progress_r, tokens.glass(chrome.progress_track));
        let filled = Rect::from_min_size(line.min, vec2(line.width() * knob_frac, thick));

        if chrome.progress_gradient.len() >= 2 {
            let stops = chrome.progress_gradient.len();
            let at = |i: usize| readable(presets::paint(&chrome.progress_gradient[i], accent));
            for i in 0..stops - 1 {
                let (a, b) = (i as f32 / (stops - 1) as f32, (i + 1) as f32 / (stops - 1) as f32);
                if a >= knob_frac {
                    break;
                }
                let end = b.min(knob_frac);
                let seg = Rect::from_min_max(
                    pos2(line.left() + line.width() * a, line.top()),
                    pos2(line.left() + line.width() * end, line.bottom()),
                );
                hgradient(ui.painter(), seg, at(i), colors::lerp_color(at(i), at(i + 1), (end - a) / (b - a)));
            }
        } else {
            ui.painter().rect_filled(filled, progress_r, progress_color);
        }

        // Paint A-B loop segment on progress line
        if let Some(ab) = self.state.ab_loop.filter(|_| safe_duration > 0.0) {
            let x_at = |s: f32| line.left() + line.width() * (s / safe_duration).clamp(0.0, 1.0);
            let tick = |at: f32| {
                let r = Rect::from_center_size(pos2(at, line.center().y), vec2(2.0, line.height() + 8.0));
                ui.painter().rect_filled(r, 1.0, colors::with_alpha(tokens.text, 0.9));
                ui.painter().rect_stroke(r, 1.0, Stroke::new(1.0, colors::shade(0.35)), StrokeKind::Outside);
            };
            if let Some(end) = ab.end {
                let band = Rect::from_min_max(pos2(x_at(ab.start), line.top()), pos2(x_at(end), line.bottom()));
                ui.painter().rect_filled(band, progress_r, colors::with_alpha(tokens.text, 0.35));
                tick(x_at(end));
            }
            tick(x_at(ab.start));
        }

        // A-B Loop right-click context menu
        if safe_duration > 0.0 {
            let at_id = resp.id.with("loop-at");
            if resp.secondary_clicked() && let Some(p) = resp.interact_pointer_pos() {
                let t = ((p.x - line.left()) / line.width().max(1.0)).clamp(0.0, 1.0) * safe_duration;
                ctx.data_mut(|d| d.insert_temp(at_id, t));
            }
            let is_looping = self.state.ab_loop.is_some();
            right_click_menu(&resp).show(|ui| {
                menu_body(ui, 190.0);
                let click_t = ctx.data(|d| d.get_temp::<f32>(at_id)).unwrap_or(safe_position);
                if menu_action(ui, Some(icon::REPEAT), "Set A (loop start)") {
                    let mut ab = self.state.ab_loop.unwrap_or(AbRange { start: 0.0, end: None });
                    ab.start = click_t;
                    if ab.end.is_some_and(|e| e < ab.start + 2.0) {
                        ab.end = None;
                    }
                    self.state.ab_loop = Some(ab);
                    out.ab_loop_changed = Some(Some(ab));
                }
                if menu_action(ui, Some(icon::REPEAT), "Set B (loop end)") {
                    let mut ab = self.state.ab_loop.unwrap_or(AbRange { start: 0.0, end: None });
                    if click_t < ab.start + 2.0 {
                        ab.start = 0.0;
                    }
                    ab.end = if click_t >= 2.0 { Some(click_t) } else { None };
                    self.state.ab_loop = Some(ab);
                    out.ab_loop_changed = Some(Some(ab));
                }
                if is_looping && menu_action(ui, Some(icon::X), "Clear A-B loop") {
                    self.state.ab_loop = None;
                    out.ab_loop_changed = Some(None);
                }
            });
        }

        // Paint knob thumb and tooltip on hover
        if (h_anim > 0.0 || always) && safe_duration > 0.0 {
            if progress_thumb {
                let over = ctx.layer_painter(egui::LayerId::new(Order::Middle, ui.scope_id().with("seek-knob")));
                let k = if always { 1.0 } else { h_anim };
                let knob = pos2(filled.right(), line.center().y);
                let edge = (tokens.light && presets::hex(&chrome.progress_thumb_color).is_some()).then(|| Stroke::new(1.0, colors::shade(0.15)));
                let knob_c = match edge {
                    Some(_) => Color32::WHITE,
                    None if chrome.progress_thumb_color.is_empty() => progress_color,
                    None => presets::paint(&chrome.progress_thumb_color, accent),
                };
                match chrome.progress_thumb_pill {
                    Some([kw, kh]) => {
                        let r = Rect::from_center_size(knob, vec2(kw, kh) * k);
                        over.rect_filled(r, kw.min(kh) / 2.0, knob_c);
                        if let Some(s) = edge {
                            over.rect_stroke(r, kw.min(kh) / 2.0, s, StrokeKind::Outside);
                        }
                    }
                    None => {
                        over.circle_filled(knob, chrome.progress_thumb_px * k, knob_c);
                        if let Some(s) = edge {
                            over.circle_stroke(knob, chrome.progress_thumb_px * k + 0.5, s);
                        }
                    }
                }
                if chrome.progress_thumb_dot {
                    let dot_c = if chrome.progress_thumb_dot_color.is_empty() { tokens.on_text } else { presets::paint(&chrome.progress_thumb_dot_color, accent) };
                    over.circle_filled(knob, chrome.progress_thumb_px * chrome.progress_thumb_dot_frac * k, dot_c);
                }
            }
            if let Some(p) = at_pos(Response::hover_pos) {
                let over = ctx.layer_painter(egui::LayerId::new(Order::Foreground, ui.scope_id().with("seek-over")));
                let t = ((p.x - line.left()) / line.width().max(1.0)).clamp(0.0, 1.0) * safe_duration;
                let tip = pos2(p.x, line.top() - 16.0);
                let tip_text = presets::hex(&chrome.tip_text).unwrap_or(Color32::WHITE);
                let g = time_galley(ui, &fmt_time(t as u32), typography::semibold(12.0), tip_text);
                let bg = Rect::from_center_size(tip, g.size() + vec2(12.0, 6.0));
                over.rect_filled(bg, 6.0, presets::hex(&chrome.tip_fill).unwrap_or(colors::shade(0.75)));
                over.galley(bg.min + vec2(6.0, 3.0), g, tip_text);
            }
        }

        // Controls Layout & Geometry
        let [pad_x, pad_top] = chrome.bar_pad.unwrap_or([16.0, 6.0]);
        let row = Rect::from_min_max(pos2(full.left() + pad_x, full.top() + pad_top), pos2(full.right() - pad_x, full.bottom()));
        let cy = row.center().y;
        let time_under = chrome.time_at == TimeAt::UnderTransport;
        let time_over = chrome.time_at == TimeAt::AboveProgress;
        let song_middle = chrome.bar_layout == BarLayout::SongMiddle;
        let bar_scale = chrome.icon_scale.clamp(0.75, 1.5);

        // Time strings
        let time_c = [colors::with_alpha(tokens.text_dim, chrome.time_alpha), tokens.text];
        let time_str = fmt_running(safe_position, safe_duration, self.state.show_remaining);
        let time_g = (safe_duration > 0.0).then(|| time_galley(ui, &time_str, typography::weighted(chrome.time_weight, 13.0), time_c[0]));
        let time_w = time_g.as_ref().map_or(0.0, |g| g.size().x.max(70.0));

        // Responsive folding measurements
        let art_side = chrome.thumb_px.unwrap_or(full.height() - 26.0).clamp(28.0, 64.0);
        let title_w = |room: f32| (row.width() * 0.3 - 110.0).max(80.0).min(room).max(10.0);

        let free_space = row.width() - 320.0 - (if song_middle { 140.0 } else { 0.0 });
        let tight = free_space < 180.0 || row.width() < 640.0;
        let compact_vol = free_space < 100.0 || chrome.volume_on_hover || chrome.hide_volume || row.width() < 720.0;
        let show_time = !tight && !time_under && !time_over && safe_duration > 0.0;

        // Left track information
        if let Some(track) = &self.track {
            let art_x = if song_middle {
                (row.center().x - 120.0).max(row.left() + 240.0)
            } else {
                row.left() + art_side / 2.0
            };
            let song_x = art_x + art_side / 2.0 + 14.0 + chrome.disc_secs.map_or(0.0, |_| art_side * 0.46);
            let art = Rect::from_center_size(pos2(art_x, cy), Vec2::splat(art_side));
            let thumb_r = chrome.thumb_radius.unwrap_or(6.0);

            // Vinyl platter peeking out behind thumbnail
            if let Some(secs) = chrome.disc_secs {
                let turn = if self.state.playing { (now / secs.max(1.0) as f64 % 1.0) as f32 * std::f32::consts::TAU } else { 0.0 };
                let c = art.center().lerp(art.right_center(), 1.0);
                paint_disc(ui, c, art.height() * 0.46, turn, accent);
            }

            // Cover artwork or spinning disc
            if let Some(secs) = chrome.thumb_disc_secs {
                let turn = if self.state.playing { (now / secs.max(1.0) as f64 % 1.0) as f32 * std::f32::consts::TAU } else { 0.0 };
                paint_disc(ui, art.center(), art.width() / 2.0, turn, Color32::WHITE);
            } else {
                crate::components::cards::paint_cover_image(ui, art, &track.cover, thumb_r, 1.0, icon::MUSIC);
            }

            let ar = ui.interact(art, ui.scope_id().with("art-toggle"), Sense::click());
            if ar.clicked() {
                self.state.expanded = !self.state.expanded;
                out.toggle_expanded = true;
            }

            // Track title & badge
            let title_font = typography::weighted(chrome.bar_title_weight, chrome.bar_title_px);
            // Song-in-the-middle layouts start right of center, so their room runs to the
            // right-hand cluster (rating, volume) instead of to the centered transport.
            let room = if song_middle { row.right() - 220.0 - song_x } else { row.center().x - 140.0 - song_x };
            let title_max_w = title_w(room);
            let (tr, elided) = if let Some(badge) = track.badge {
                let ppp = ctx.pixels_per_point();
                let b_size = (title_font.size * 0.8 * ppp).round().max(9.0);
                let (r, el) = text_at_elided(ui, pos2(song_x, cy - 18.0), track.title, title_font.clone(), tokens.text, title_max_w - b_size / ppp - 4.0);
                let b_rect = Rect::from_min_size(pos2(r.right() + 4.0, r.center().y - b_size / ppp / 2.0), Vec2::splat(b_size / ppp));
                paint_cutout_badge(ui, b_rect, badge, tokens.text);
                (r.union(b_rect), el)
            } else {
                text_at_elided(ui, pos2(song_x, cy - 18.0), track.title, title_font.clone(), tokens.text, title_max_w)
            };
            if elided {
                tip_if_elided(ui, tr, &galley(ui, track.title, title_font.clone(), tokens.text, title_max_w), track.title);
            }

            // Artists byline with optional hover marquee
            let byline_font = typography::regular(chrome.bar_byline_px);
            let byline_color = colors::with_alpha(tokens.text_dim, chrome.bar_byline_alpha);
            let byline_area = Rect::from_min_size(pos2(song_x, cy + 2.0), vec2(title_max_w, chrome.bar_byline_px + 4.0));
            let mut ax = song_x;

            if chrome.byline_marquee && ui.rect_contains_pointer(byline_area) {
                let full_byline = track.artists.iter().map(|a| a.label).collect::<Vec<_>>().join(", ");
                let r = faded_text_at(ui, byline_area.min, &full_byline, byline_font.clone(), byline_color, title_max_w, chrome.marquee_fade.max(12.0));
                ax = r.right();
            } else {
                for (i, link) in track.artists.iter().enumerate() {
                    let sep = if i + 1 < track.artists.len() { ", " } else { "" };
                    let full = format!("{}{sep}", link.label);
                    let (r, el) = text_at_elided(ui, pos2(ax, cy + 2.0), &full, byline_font.clone(), byline_color, (song_x + title_max_w - ax).max(10.0));
                    let l_resp = ui.interact(r, ui.scope_id().with(("art-lnk", i)), Sense::click());
                    if l_resp.hovered() {
                        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, tokens.text_dim));
                    }
                    if l_resp.clicked() {
                        out.artist_clicked = Some(i);
                    }
                    if el {
                        tip_if_elided(ui, r, &galley(ui, link.label, byline_font.clone(), byline_color, title_max_w), link.label);
                    }
                    ax = r.right();
                    if ax > song_x + title_max_w {
                        break;
                    }
                }
            }

            // Optional album link
            if let Some(album) = track.album {
                let sep = " • ";
                let sep_w = galley(ui, sep, byline_font.clone(), byline_color, f32::INFINITY).size().x;
                if song_x + title_max_w - ax > sep_w + ALBUM_MIN_W {
                    ui.painter().text(pos2(ax, cy + 2.0), Align2::LEFT_TOP, sep, byline_font.clone(), byline_color);
                    let (ar, el) = text_at_elided(ui, pos2(ax + sep_w, cy + 2.0), album.label, byline_font.clone(), byline_color, (song_x + title_max_w - ax - sep_w).max(10.0));
                    let alb_resp = ui.interact(ar, ui.scope_id().with("alb-lnk"), Sense::click());
                    if alb_resp.hovered() {
                        ui.painter().hline(ar.x_range(), ar.bottom(), Stroke::new(1.0, tokens.text_dim));
                    }
                    if alb_resp.clicked() {
                        out.album_clicked = true;
                    }
                    if el {
                        tip_if_elided(ui, ar, &galley(ui, album.label, byline_font.clone(), byline_color, title_max_w), album.label);
                    }
                    ax = ar.right();
                }
            }

            // Rating buttons (Heart + Dislike)
            let rating = self.state.rating.unwrap_or(RatingState::None);
            let heart_c = if rating.is_liked() { Color32::from_rgb(239, 68, 68) } else { tokens.text_dim };
            let hr = Rect::from_center_size(pos2(tr.right().max(ax).min(song_x + title_max_w) + 20.0, cy), Vec2::splat(24.0));
            let hresp = ui.interact(hr, ui.scope_id().with("rate-heart"), Sense::click());
            paint_heart(ui, hr.center(), 16.0, if rating.is_liked() { 1.0 } else { 0.0 }, heart_c, heart_c);
            if hresp.clicked() {
                let next = if rating.is_liked() { RatingState::None } else { RatingState::Liked };
                self.state.rating = Some(next);
                out.rating_changed = Some(next);
            }

            let dr = Rect::from_center_size(pos2(hr.right() + 16.0, cy), Vec2::splat(24.0));
            let dresp = ui.interact(dr, ui.scope_id().with("rate-dislike"), Sense::click());
            let dislike_c = if rating.is_disliked() { Color32::from_rgb(239, 68, 68) } else { tokens.text_dim };
            paint_dislike(ui, dr.center(), 16.0, rating.is_disliked(), dislike_c);
            if dresp.clicked() {
                let next = if rating.is_disliked() { RatingState::None } else { RatingState::Disliked };
                self.state.rating = Some(next);
                out.rating_changed = Some(next);
            }

            // Track context menu
            let kr = Rect::from_center_size(pos2(dr.right() + 16.0, cy), Vec2::splat(24.0));
            let more = more_button(ui, kr, ui.scope_id().with("track-more"), "Track options");
            if let Some(menu) = self.track_menu {
                menu_popup(&more).show(|ui| menu(ui));
            } else {
                menu_popup(&more).show(|ui| {
                    menu_body(ui, 140.0);
                    let _ = menu_action(ui, Some(icon::LINK), "Copy link");
                });
            }
        }

        // Center Transport
        let dot_floor = full.bottom() - 5.0 - if at_bottom { progress_px } else { 0.0 };
        let center = if song_middle {
            pos2(row.left() + 130.0, cy)
        } else {
            pos2(row.center().x, cy)
        } + vec2(
            chrome.transport_shift + chrome.transport_shift_frac * full.width(),
            if time_under { -9.0 } else { 0.0 },
        );

        let ctl = |ui: &mut Ui, dx: f32, glyph: char, name: &'static str, active: bool, size: f32| -> bool {
            let size = size * bar_scale * chrome.transport_scale.clamp(0.75, 1.5);
            let dx = dx * chrome.transport_gap.clamp(0.7, 1.5);
            let r = Rect::from_center_size(center + vec2(dx, 0.0), Vec2::splat(size + 16.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            if matches!(glyph, icon::SKIP_BACK | icon::SKIP_FORWARD) {
                child.multiply_opacity(chrome.side_alpha.clamp(0.5, 1.0));
            }
            let resp = icon_button(&mut child, glyph, name);
            if active {
                ui.painter().circle_filled(pos2(r.center().x, (r.bottom() + 2.0).min(dot_floor)), 2.0, accent);
            }
            resp.clicked()
        };

        let (outer, inner) = if tight { (108.0, 56.0) } else { (124.0, 64.0) };
        if ctl(ui, -outer, icon::SHUFFLE, "Shuffle", self.state.shuffle, 18.0) {
            self.state.shuffle = !self.state.shuffle;
            out.toggle_shuffle = true;
        }
        if ctl(ui, -inner, icon::SKIP_BACK, "Previous", false, 22.0) {
            out.prev = true;
        }

        let (rep_icon, rep_on) = match self.state.repeat {
            RepeatMode::Off => (icon::REPEAT, false),
            RepeatMode::All => (icon::REPEAT, true),
            RepeatMode::One => (icon::REPEAT_1, true),
        };
        if ctl(ui, inner, icon::SKIP_FORWARD, "Next", false, 22.0) {
            out.next = true;
        }
        if ctl(ui, outer, rep_icon, "Repeat", rep_on, 18.0) {
            self.state.repeat = self.state.repeat.next();
            out.cycle_repeat = true;
        }

        // Center Play/Pause button
        let play_size = chrome.play_scale.clamp(0.8, 1.5);
        let pr = Rect::from_center_size(center, Vec2::splat(46.0 * play_size));
        let presp = ui.interact(pr, ui.scope_id().with("play"), Sense::click());
        let presp = named(presp, if self.state.playing { "Pause" } else { "Play" }).on_hover_cursor(CursorIcon::PointingHand);
        let ph = animations::anim_bool(&ctx, presp.id.with("h"), presp.hovered(), 0.15);
        let scale = play_size * if presp.is_pointer_button_down_on() { 0.92 } else { 1.0 + 0.05 * ph };

        let kind = if preset.app.accent_controls { PlayButton::Accent } else { chrome.play_button };
        let glyph_c = match kind {
            PlayButton::Disc => {
                let rest = if tokens.light { tokens.text } else { Color32::WHITE };
                ui.painter().circle_filled(center, 23.0 * scale, rest);
                tokens.on_text
            }
            PlayButton::Bare => {
                ui.painter().circle_filled(center, 23.0 * scale, tokens.glass(0.1 * ph));
                tokens.text
            }
            PlayButton::Ghost => {
                ui.painter().circle_filled(center, 23.0 * scale, tokens.glass(0.1 + 0.05 * ph));
                ui.painter().circle_stroke(center, 23.0 * scale, Stroke::new(1.0, tokens.glass(0.2)));
                tokens.text
            }
            PlayButton::Accent => {
                ui.painter().circle_filled(center, 23.0 * scale, accent);
                colors::on_fill(accent)
            }
        };

        let morph = animations::anim_bool(&ctx, "play-morph", self.state.playing || self.state.buffering, 0.18);
        if self.state.buffering {
            let a = now as f32 * 6.0;
            ui.painter().add(egui::Shape::Path(egui::epaint::PathShape::line(
                (0..20).map(|i| {
                    let t = a + i as f32 * 0.22;
                    center + vec2(t.cos(), t.sin()) * 9.0
                }).collect(),
                egui::epaint::PathStroke::new(2.5, glyph_c),
            )));
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        } else if morph > 0.5 {
            pause_bars(ui, center, 8.0 * (2.0 * morph - 1.0).max(0.4), glyph_c);
        } else {
            play_triangle(ui, center, 8.5 * (1.0 - 2.0 * morph).max(0.4), glyph_c);
        }

        if presp.clicked() {
            self.state.playing = !self.state.playing;
            out.toggle_play = true;
        }

        // Time toggle below transport if configured
        if time_under && let Some(g) = time_g.clone() {
            let at = pos2(center.x - g.size().x / 2.0, center.y + 21.0);
            let hit = Rect::from_x_y_ranges(center.x - time_w / 2.0..=center.x + time_w / 2.0, at.y.max(pr.bottom())..=at.y + g.size().y);
            time_toggle(ui, hit, at, g, time_c, &mut self.state.show_remaining);
        }

        // Right Controls: volume, time, right_extras
        let mut rx = row.right();

        // Custom right extras
        if let Some(extras) = self.right_extras {
            let extras_rect = Rect::from_min_max(pos2(rx - 80.0, row.top()), pos2(rx, row.bottom()));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(extras_rect));
            extras(&mut child);
            rx -= 84.0;
        }

        // Volume control
        let vol = self.state.volume;
        let vi = if compact_vol {
            Rect::from_center_size(pos2(rx - 16.0, cy), Vec2::splat(32.0))
        } else {
            let slider = Rect::from_min_size(pos2(rx - 96.0, cy - 10.0), vec2(90.0, 20.0));
            let mut new_vol = vol;
            let mut s_ui = ui.new_child(egui::UiBuilder::new().max_rect(slider));
            let sresp = VolumeSlider::new(&mut new_vol, "Volume").width(90.0).show(&mut s_ui);
            if sresp.changed() {
                self.state.volume = new_vol;
                out.volume_changed = Some(new_vol);
            }
            Rect::from_center_size(pos2(slider.left() - 18.0, cy), Vec2::splat(32.0))
        };

        let vglyph = if vol == 0.0 { icon::VOLUME_X } else if vol < 0.5 { icon::VOLUME_1 } else { icon::VOLUME_2 };
        let mresp = named(ui.interact(vi, ui.scope_id().with("mute"), Sense::click()), "Mute")
            .on_hover_cursor(CursorIcon::PointingHand);
        icon_at(ui, vi.center(), vglyph, 18.0, if mresp.hovered() { tokens.text } else { tokens.text_dim });

        if compact_vol {
            let pop_id = ui.scope_id().with("vol-pop");
            let pop = Rect::from_center_size(pos2(vi.center().x, full.top() - 30.0), vec2(140.0, 40.0));
            let keep = ctx.pointer_hover_pos().is_some_and(|p| pop.union(vi).expand(4.0).contains(p)) || ctx.input(|i| i.pointer.any_down());
            let open = mresp.hovered() || (ctx.data(|d| d.get_temp::<bool>(pop_id).unwrap_or(false)) && keep);
            ctx.data_mut(|d| d.insert_temp(pop_id, open));
            let a = animations::anim_bool(&ctx, pop_id.with("a"), open, 0.12);
            if a > 0.0 {
                egui::Area::new(pop_id)
                    .order(Order::Foreground)
                    .fixed_pos(pop.min)
                    .interactable(open)
                    .show(&ctx, |ui| {
                        ui.set_opacity(a);
                        let (r, _) = ui.allocate_exact_size(pop.size(), Sense::hover());
                        ui.painter().rect_filled(r, 20.0, tokens.menu_fill);
                        ui.painter().rect_stroke(r, 20.0, Stroke::new(1.0, tokens.glass(0.08)), StrokeKind::Inside);
                        let mut new_vol = vol;
                        let s_rect = Rect::from_center_size(r.center(), vec2(r.width() - 32.0, 20.0));
                        let mut p_ui = ui.new_child(egui::UiBuilder::new().max_rect(s_rect));
                        let resp = VolumeSlider::new(&mut new_vol, "Volume").width(s_rect.width()).show(&mut p_ui);
                        if resp.changed() {
                            self.state.volume = new_vol;
                            out.volume_changed = Some(new_vol);
                        }
                    });
            }
            if mresp.hovered() {
                let scroll = Autoscroll::wheel_y(ui);
                if scroll.is_finite() && scroll != 0.0 {
                    let new_vol = (vol + scroll / 600.0).clamp(0.0, 1.0);
                    self.state.volume = new_vol;
                    out.volume_changed = Some(new_vol);
                }
            }
        }

        if mresp.clicked() {
            if vol > 0.0 {
                self.state.muted_restore = Some(vol);
                self.state.volume = 0.0;
                out.volume_changed = Some(0.0);
            } else {
                let restore = self.state.muted_restore.unwrap_or(0.8);
                self.state.volume = restore;
                out.volume_changed = Some(restore);
            }
        }

        // Running time display at far right if visible
        if let Some(g) = time_g.filter(|_| show_time) {
            let gap = if compact_vol { 4.0 } else { 10.0 };
            let right = vi.left() - gap;
            let at = pos2(right - g.size().x, cy - g.size().y / 2.0);
            let hit = Rect::from_x_y_ranges(right - time_w..=right, at.y..=at.y + g.size().y);
            time_toggle(ui, hit, at, g, time_c, &mut self.state.show_remaining);
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeContextExt;

    #[test]
    fn playback_bar_handles_zero_and_nan_durations_and_narrow_widths_across_presets() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for preset_id in ["rusty-ui", "liquid-glass", "vinyl-studio", "spotlight-stage"] {
            ctx.set_preset(preset_id);
            for (w, dur) in [(1200.0, 215.0), (520.0, 215.0), (800.0, 0.0), (800.0, f32::NAN)] {
                let mut state = PlaybackState {
                    duration: dur,
                    position: 42.0,
                    playing: true,
                    ..Default::default()
                };
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, 600.0),
                    )),
                    ..Default::default()
                };
                let mut out = PlaybackBarOutput::default();
                ctx.run_ui(raw, |ui| {
                    egui::Panel::bottom("bar")
                        .exact_size(ctx.preset().chrome.bar_height)
                        .show(ui, |ui| {
                            let meta = TrackMeta {
                                title: "Midnight Drive",
                                badge: Some('E'),
                                ..Default::default()
                            };
                            out = PlaybackBar::new(&mut state)
                                .track(Some(meta))
                                .show(ui);
                        });
                })
                .textures_delta
                .clear();
                assert!(out.seek_to.is_none());
            }
        }
    }

    #[test]
    fn repeat_mode_and_ab_range_transitions() {
        let mut rep = RepeatMode::Off;
        rep = rep.next();
        assert_eq!(rep, RepeatMode::All);
        rep = rep.next();
        assert_eq!(rep, RepeatMode::One);
        rep = rep.next();
        assert_eq!(rep, RepeatMode::Off);

        let ab = AbRange {
            start: 10.0,
            end: Some(25.0),
        };
        assert_eq!(ab.start, 10.0);
        assert_eq!(ab.end, Some(25.0));
    }

    #[test]
    fn playback_bar_interactive_output_and_clamping() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut state = PlaybackState {
            duration: 200.0,
            position: 50.0,
            volume: 0.8,
            playing: false,
            ..Default::default()
        };
        assert!(!state.playing);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 600.0),
            )),
            ..Default::default()
        };
        ctx.run_ui(raw, |ui| {
            let out = PlaybackBar::new(&mut state).show(ui);
            assert!(!out.toggle_play);
            assert_eq!(state.volume, 0.8);
            assert_eq!(state.position, 50.0);
        })
        .textures_delta
        .clear();

        // Test nan and negative duration sanitization directly
        let mut nan_state = PlaybackState {
            duration: f32::NAN,
            position: -5.0,
            volume: f32::NAN,
            ..Default::default()
        };
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = PlaybackBar::new(&mut nan_state).show(ui);
            assert_eq!(nan_state.duration, 0.0);
            assert_eq!(nan_state.position, 0.0);
            assert_eq!(nan_state.volume, 0.0);
        })
        .textures_delta
        .clear();
    }
}
