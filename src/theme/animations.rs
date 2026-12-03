// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Motion curves, context-scoped animation helpers, and staggered page arrival cascades.

use std::hash::Hash;

use super::presets::Preset;

/// Base UI transition time multiplier (`0.65`) at `1.0x` animation speed.
pub const SPEED: f32 = 0.65;

/// `(min, max, step)` user animation speed multiplier range (`1.0x..=4.0x` in `0.25` steps).
pub const ANIM_SPEED_RANGE: (f32, f32, f32) = (1.0, 4.0, 0.25);

/// Sentinel animation speed multiplier representing "Off" (completes within a single frame).
pub const ANIM_OFF: f32 = 1000.0;

#[inline]
fn clamp01(t: f32) -> f32 {
    if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Cubic ease-out curve (`1 - (1 - t)^3`).
#[inline]
pub fn ease_out(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

/// Cubic ease-in-out curve.
#[inline]
pub fn ease_in_out(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Slight overshoot spring curve (`ease-out-back`).
#[inline]
pub fn ease_back(t: f32) -> f32 {
    const C: f32 = 1.70158;
    let u = clamp01(t) - 1.0;
    1.0 + (C + 1.0) * u * u * u + C * u * u
}

/// Sanitizes an animation speed multiplier into `ANIM_SPEED_RANGE` or `ANIM_OFF`.
#[inline]
pub fn sanitize_anim_speed(factor: f32) -> f32 {
    if !factor.is_finite() {
        1.0
    } else if factor >= ANIM_OFF {
        ANIM_OFF
    } else {
        factor.clamp(ANIM_SPEED_RANGE.0, ANIM_SPEED_RANGE.1)
    }
}

/// Preset UI fade duration multiplier (`0.3..=3.0`, defaulting to `1.0`).
#[inline]
pub fn fade_factor(preset: &Preset) -> f32 {
    preset
        .app
        .ui_fade_secs
        .filter(|s| s.is_finite())
        .map_or(1.0, |s| (s / 0.18).clamp(0.3, 3.0))
}

/// Effective animation speed multiplier (`1.0..=4.0` or [`ANIM_OFF`]) stored in `ctx`.
#[inline]
pub fn anim_speed(ctx: &egui::Context) -> f32 {
    super::context_motion_params(ctx).0
}

/// Whether animations are turned off (`anim_speed >= ANIM_OFF`) in `ctx`.
#[inline]
pub fn anim_off(ctx: &egui::Context) -> bool {
    anim_speed(ctx) >= ANIM_OFF
}

/// Base duration fraction (`SPEED / anim_speed(ctx)`) for transitions in `ctx`.
#[inline]
pub fn speed(ctx: &egui::Context) -> f32 {
    SPEED / anim_speed(ctx)
}

/// Effective duration multiplier (`speed(ctx) * fade_factor`) for a `1.0s` UI transition in `ctx`.
#[inline]
pub fn motion(ctx: &egui::Context) -> f32 {
    let (k, fade, _) = super::context_motion_params(ctx);
    (SPEED / k) * fade
}

/// Scales a hand-timed duration (toasts, menu cascades, crossfades) by `ctx`'s animation speed.
#[inline]
pub fn secs(ctx: &egui::Context, written: f64) -> f64 {
    written / f64::from(anim_speed(ctx))
}

#[inline]
fn eased(ctx: &egui::Context, t: f32) -> f32 {
    let (_, _, spring) = super::context_motion_params(ctx);
    if spring { ease_back(t) } else { ease_out(t) }
}

/// Animates smoothly toward `target` over `secs * motion(ctx)`, requesting repaints while moving.
pub fn anim(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    target: f32,
    secs: f32,
) -> f32 {
    ctx.animate_value_with_time(egui::Id::unique(id), target, secs * motion(ctx))
}

/// Animates a boolean between `0.0` and `1.0`, applying `ease_back` when `controls.spring` is
/// enabled on the active preset or `ease_out` otherwise.
pub fn anim_bool(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    on: bool,
    secs: f32,
) -> f32 {
    eased(ctx, anim_bool_linear(ctx, id, on, secs))
}

/// Linear (`uneased`) `0.0..=1.0` boolean transition over `secs * motion(ctx)`.
pub fn anim_bool_linear(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    on: bool,
    secs: f32,
) -> f32 {
    ctx.animate_bool_with_time(egui::Id::unique(id), on, secs * motion(ctx))
}

/// Gentle `ease_in_out` `0.0..=1.0` boolean transition without overshoot.
pub fn anim_bool_soft(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    on: bool,
    secs: f32,
) -> f32 {
    ease_in_out(ctx.animate_bool_with_time(egui::Id::unique(id), on, secs * motion(ctx)))
}

/// Boolean transition ignoring `preset.app.ui_fade_secs` for durations specified directly by a preset.
pub fn anim_bool_timed(
    ctx: &egui::Context,
    id: impl Hash + std::fmt::Debug,
    on: bool,
    secs: f32,
) -> f32 {
    eased(
        ctx,
        ctx.animate_bool_with_time(egui::Id::unique(id), on, secs * speed(ctx)),
    )
}

pub(crate) fn apply_egui_timings(style: &mut egui::Style, anim_speed_val: f32, fade: f32) {
    let k = sanitize_anim_speed(anim_speed_val);
    let spd = SPEED / k;
    style.animation_time = 0.18 * spd * fade;
    let d = egui::style::ScrollAnimation::default();
    style.scroll_animation = egui::style::ScrollAnimation {
        points_per_second: d.points_per_second * k,
        duration: egui::Rangef::new(d.duration.min / k, d.duration.max / k),
    };
}

/// Staggered cascade entrance animations for shelves, grids, and lists.
///
/// Widgets are laid out directly in `ui` (keeping stable IDs, wrapped-row geometry, and in-flight
/// clicks) while their painted shapes and clip rectangles translate smoothly into place.
pub mod arrive {
    use std::collections::HashMap;
    use std::hash::Hash;

    use egui::emath::TSTransform;
    use egui::{Id, Rect, Shape, Ui, vec2};

    const FADE: f64 = 0.86;
    const STEP: f64 = 0.07;
    const MAX_SEQ: usize = 14;
    const SLOWEST: f64 = 1.5;

    pub(super) fn cascade_speed(ctx: &egui::Context) -> f64 {
        let fast = f64::from(super::anim_speed(ctx));
        (f64::from(super::motion(ctx)) * fast).min(SLOWEST) / fast
    }

    #[derive(Clone, Default)]
    struct Shown {
        page: f64,
        groups: HashMap<Id, f64>,
    }

    fn shown_id() -> Id {
        Id::unique("rusty-ui-arrive-shown")
    }

    /// Marks the timestamp when the active page changed, resetting group arrival states on change.
    pub fn page(ctx: &egui::Context, changed: f64) {
        ctx.data_mut(|d| {
            let s = d.get_temp_mut_or_default::<Shown>(shown_id());
            if s.page != changed {
                *s = Shown {
                    page: changed,
                    groups: HashMap::new(),
                };
            }
        });
    }

    /// Records and returns the timestamp when `key`'s group first entered the visible viewport, or
    /// `None` when off-screen or when animations are turned off.
    pub fn group(ui: &Ui, key: impl Hash + std::fmt::Debug) -> Option<f64> {
        if super::anim_off(ui.ctx()) {
            return None;
        }
        let id = Id::unique("rusty-ui-arrive").with(key);
        let at = ui
            .ctx()
            .data(|d| d.get_temp::<Shown>(shown_id()).and_then(|s| s.groups.get(&id).copied()));
        if at.is_some() {
            return at;
        }
        let top = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width().max(1.0), 24.0));
        if !ui.is_rect_visible(top) {
            return None;
        }
        let now = ui.input(|i| i.time);
        ui.ctx().data_mut(|d| {
            d.get_temp_mut_or_default::<Shown>(shown_id())
                .groups
                .insert(id, now);
        });
        Some(now)
    }

    pub(super) fn progress(k: f64, since: f64, seq: usize, now: f64) -> f32 {
        let delay = seq.min(MAX_SEQ) as f64 * STEP * k;
        ((now - since - delay) / (FADE * k)).clamp(0.0, 1.0) as f32
    }

    fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn ease_out_quint(t: f32) -> f32 {
        1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(5)
    }

    /// Lays out item `seq` of a group shown at `since` (from [`group`]), rising `rise` points from
    /// below and fading in while preserving layout positions and pointer interactions.
    pub fn item<R>(
        ui: &mut Ui,
        since: Option<f64>,
        seq: usize,
        rise: f32,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let Some(since) = since else { return add(ui) };
        let k = cascade_speed(ui.ctx());
        let p = progress(k, since, seq, ui.input(|i| i.time));
        if p >= 1.0 {
            return add(ui);
        }
        ui.ctx().request_repaint();
        let layer = ui.layer_id();
        let start = ui.painter().add(Shape::Noop);
        let dy = rise * (1.0 - ease_out_quint(p));
        let (clip, opacity) = (ui.clip_rect(), ui.opacity());
        ui.set_clip_rect(clip.translate(vec2(0.0, -dy)));
        ui.multiply_opacity(smoothstep(0.0, 0.85, p));
        let out = add(ui);
        ui.set_clip_rect(clip);
        ui.set_opacity(opacity);
        if dy > 0.0 {
            ui.ctx().graphics_mut(|g| {
                let list = g.entry(layer);
                let end = list.next_idx();
                list.transform_range(start, end, TSTransform::from_translation(vec2(0.0, dy)));
            });
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::theme::ThemeContextExt;

        #[test]
        fn items_start_one_after_another_and_stop_at_the_cap() {
            let ctx = egui::Context::default();
            let k = cascade_speed(&ctx);
            assert_eq!(progress(k, 0.0, 0, 0.0), 0.0);
            assert!(progress(k, 0.0, 0, STEP * k) > 0.0);
            assert_eq!(progress(k, 0.0, 1, STEP * k), 0.0);
            assert_eq!(progress(k, 0.0, 0, FADE * k), 1.0);
            assert_eq!(progress(k, 0.0, 20, 1.0), progress(k, 0.0, MAX_SEQ, 1.0));
        }

        #[test]
        fn anim_off_disables_arrival_groups() {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.update_theme(|t| t.anim_speed = super::super::ANIM_OFF);
            ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(group(ui, "shelf"), None);
            })
            .textures_delta
            .clear();
        }

        #[test]
        fn wrapped_row_of_items_wraps_as_they_arrive_and_once_settled() {
            let base_ctx = egui::Context::default();
            let k = cascade_speed(&base_ctx);
            for time in [0.1, FADE * k * 0.5, 10.0] {
                let ctx = egui::Context::default();
                let mut rects = Vec::new();
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 2000.0))),
                    time: Some(time),
                    ..Default::default()
                };
                ctx.run_ui(raw, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(20.0, 22.0);
                        for i in 0..12 {
                            rects.push(item(ui, Some(0.0), i, 16.0, |ui| {
                                ui.allocate_exact_size(vec2(180.0, 238.0), egui::Sense::click())
                                    .0
                            }));
                        }
                    });
                })
                .textures_delta
                .clear();
                assert!(
                    rects.iter().all(|r| r.right() <= 600.0),
                    "at {time}: past the edge: {rects:?}"
                );
                let rows = rects
                    .iter()
                    .map(|r| r.top() as i32)
                    .collect::<std::collections::BTreeSet<_>>();
                assert_eq!(rows.len(), 4, "at {time}: expected four wrapped rows");
            }
        }

        #[test]
        fn press_during_arrival_still_clicks_once_settled() {
            use egui::{Event, Modifiers, PointerButton, RawInput};
            let ctx = egui::Context::default();
            let button = std::cell::Cell::new(Rect::NOTHING);
            let clicked = std::cell::Cell::new(false);
            let frame = |time: f64, events: Vec<Event>| {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 300.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                ctx.run_ui(raw, |ui| {
                    let r = item(ui, Some(0.0), 0, 20.0, |ui| ui.button("Open"));
                    button.set(r.rect);
                    clicked.set(clicked.get() || r.clicked());
                })
                .textures_delta
                .clear();
            };
            let k = cascade_speed(&ctx);
            frame(0.0, vec![]);
            let at = button.get().center();
            let press = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(FADE * k * 0.6, vec![Event::PointerMoved(at), press(true)]);
            frame(FADE * k * 0.6 + 0.1, vec![Event::PointerMoved(at)]);
            frame(FADE * k + 0.05, vec![press(false)]);
            frame(FADE * k + 0.1, vec![]);
            assert!(clicked.get(), "click started mid-arrival should register");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeContextExt;

    #[test]
    fn default_speed_and_egui_timings_match_baseline() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        assert_eq!(anim_speed(&ctx), 1.0);
        assert_eq!(speed(&ctx), SPEED);
        assert_eq!(secs(&ctx, 0.32), 0.32);

        let mut s = egui::Style::default();
        apply_egui_timings(&mut s, 1.0, 1.0);
        let d = egui::style::ScrollAnimation::default();
        assert_eq!(
            (s.scroll_animation.points_per_second, s.scroll_animation.duration),
            (d.points_per_second, d.duration)
        );
    }

    #[test]
    fn curves_and_spring_overshoot_behave_as_expected() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!(ease_back(0.5) > 1.0, "ease_back should overshoot slightly past 1.0");
        assert!((ease_back(1.0) - 1.0).abs() < 1e-6);

        let ctx_a = egui::Context::default();
        let ctx_b = egui::Context::default();
        crate::theme::install(&ctx_a);
        crate::theme::install(&ctx_b);
        ctx_a.update_theme(|t| t.anim_speed = 2.0);
        ctx_b.update_theme(|t| t.anim_speed = ANIM_OFF);
        assert_eq!(anim_speed(&ctx_a), 2.0);
        assert!(!anim_off(&ctx_a));
        assert!(anim_off(&ctx_b));
        assert!((secs(&ctx_a, 1.0) - 0.5).abs() < 1e-6);
    }
}
