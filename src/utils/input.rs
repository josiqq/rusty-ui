// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Multilayer hit-testing, accessibility naming, declarative focus rings, press-and-hold
//! confirmation, smooth/kinetic wheel physics, middle-click autoscroll, debounced seek wheel,
//! and directional touch swipe recognition.

use std::hash::Hash;
use std::time::Duration;

use egui::{
    Color32, Event, Id, Key, LayerId, Modifiers, MouseWheelSource, MouseWheelUnit, Order,
    PointerButton, Pos2, Rect, Response, Role, Stroke, StrokeKind, TouchPhase, Ui, Vec2, pos2,
    vec2,
};

use crate::theme::{ThemeContextExt, ThemeUiExt, animations, colors, presets};

// ------------------------------------------------------------------ pointer_on, named & focus_ring

/// Returns `true` when the pointer is over `resp` and no higher `egui` layer occupies that point.
///
/// `egui::Response::contains_pointer` alone looks through the edges of thin interactive strips on
/// higher layers (such as a seek bar above a docked player bar), causing underlying cards or rows
/// to highlight simultaneously.
pub fn pointer_on(resp: &Response) -> bool {
    resp.contains_pointer()
        && resp
            .ctx
            .input(|i| i.pointer.latest_pos())
            .and_then(|p| resp.ctx.layer_id_at(p))
            .is_none_or(|l| l == resp.layer_id)
}

/// Attaches an AccessKit / UI Automation button label (`Role::Button`) to `resp`.
/// Adds `widget` inside `rect`, a region the caller has already allocated, without moving
/// the parent's layout cursor.
///
/// Unlike [`Ui::put`], which advances the cursor to `rect`'s far edge and so swallows the
/// item spacing after a wider allocation, the next widget keeps its normal gap.
pub fn put_inside(ui: &mut Ui, rect: Rect, widget: impl egui::Widget) -> Response {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(widget)
}

pub fn named(resp: Response, name: &str) -> Response {
    named_role(resp, Role::Button, name)
}

/// Attaches an AccessKit / UI Automation label with an explicit `role` to `resp`.
pub fn named_role(resp: Response, role: Role, name: &str) -> Response {
    resp.widget_info(|| egui::WidgetInfo::labeled(role, true, name));
    resp
}

/// Declarative focus indicator style for explicit focus painting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FocusRingStyle {
    /// Crisp outer border with an optional inner contrast separator (`inner_px`).
    Outline {
        color: Color32,
        px: f32,
        inner_px: f32,
    },
    /// Soft diffused outer glow paired with a crisp inner border.
    Glow {
        color: Color32,
        px: f32,
        spread: f32,
    },
}

impl FocusRingStyle {
    /// Resolves a [`FocusRingStyle::Outline`] from a preset's [`presets::FocusRing`] specification.
    pub fn from_preset(ring: &presets::FocusRing, accent: Color32) -> Self {
        Self::Outline {
            color: presets::paint(&ring.color, accent),
            px: ring.px.max(0.0),
            inner_px: ring.inner_px.max(0.0),
        }
    }
}

/// Paints an explicit [`FocusRingStyle`] around `rect` with corner `radius`.
pub fn paint_focus_ring(ui: &Ui, rect: Rect, radius: f32, style: FocusRingStyle) {
    let radius = radius.max(0.0);
    match style {
        FocusRingStyle::Outline {
            color,
            px,
            inner_px,
        } => {
            if !px.is_finite() || px <= 0.0 {
                return;
            }
            let inner = if inner_px.is_finite() {
                inner_px.max(0.0)
            } else {
                0.0
            };
            let outer = rect.expand(px + inner);
            ui.painter().rect_stroke(
                outer,
                radius + px + inner,
                Stroke::new(px, color),
                StrokeKind::Inside,
            );
            if inner > 0.0 {
                ui.painter().rect_stroke(
                    rect.expand(inner),
                    radius + inner,
                    Stroke::new(inner, Color32::BLACK),
                    StrokeKind::Inside,
                );
            }
        }
        FocusRingStyle::Glow { color, px, spread } => {
            let spread = if spread.is_finite() {
                spread.max(0.0)
            } else {
                0.0
            };
            if spread > 0.0 {
                const STEPS: usize = 4;
                for i in 1..=STEPS {
                    let frac = i as f32 / STEPS as f32;
                    let expand = spread * frac;
                    let alpha = 0.28 * (1.0 - frac * 0.72);
                    ui.painter().rect_stroke(
                        rect.expand(expand),
                        radius + expand,
                        Stroke::new((spread / STEPS as f32).max(1.0), colors::with_alpha(color, alpha)),
                        StrokeKind::Outside,
                    );
                }
            }
            if px.is_finite() && px > 0.0 {
                ui.painter().rect_stroke(
                    rect.expand(px),
                    radius + px,
                    Stroke::new(px, color),
                    StrokeKind::Inside,
                );
            }
        }
    }
}

/// Paints the active preset's keyboard focus ring around `rect` when `resp.has_focus()` is `true`.
pub fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: f32) {
    if !resp.has_focus() {
        return;
    }
    let preset = ui.preset();
    let Some(f) = preset.app.controls.focus.as_ref() else {
        return;
    };
    let accent = ui.tokens().accent;
    paint_focus_ring(ui, rect, radius, FocusRingStyle::from_preset(f, accent));
}

// ------------------------------------------------------------------ HoldGesture & hold_to_confirm

#[derive(Clone, Copy, Debug, PartialEq)]
enum HoldPhase {
    Idle,
    Pressed(f64),
    Returning { since: f64, from: f32 },
    Accepted(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldInput {
    Pointer,
    Keyboard,
}

/// Outcome of evaluating [`hold_to_confirm`] for a single frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldOutcome {
    /// `true` on the frame confirmation fires.
    pub activate: bool,
    /// Normalized `0.0..=1.0` hold progress for visual feedback.
    pub progress: f32,
    /// `true` for 3 seconds after an aborted short click/tap so the UI can show a hold hint.
    pub hint: bool,
}

/// Stateful press-and-hold confirmation tracker.
#[derive(Clone, Copy, Debug)]
pub struct HoldGesture {
    phase: HoldPhase,
    pub progress: f32,
    pub hint_until: f64,
}

impl Default for HoldGesture {
    fn default() -> Self {
        Self::new()
    }
}

impl HoldGesture {
    pub const DEFAULT_HOLD_SECS: f64 = 0.6;
    pub const MIN_HOLD_SECS: f64 = 0.2;
    pub const MAX_HOLD_SECS: f64 = 3.0;

    /// Creates an idle [`HoldGesture`].
    pub const fn new() -> Self {
        Self {
            phase: HoldPhase::Idle,
            progress: 0.0,
            hint_until: 0.0,
        }
    }

    fn start_pressed(now: f64) -> Self {
        Self {
            phase: HoldPhase::Pressed(now),
            progress: 0.0,
            hint_until: 0.0,
        }
    }

    fn start_hint(now: f64) -> Self {
        Self {
            phase: HoldPhase::Returning {
                since: now,
                from: 0.0,
            },
            progress: 0.0,
            hint_until: now + 3.0,
        }
    }

    /// Advances the hold state machine at timestamp `now` (seconds).
    /// Returns `true` once on the frame `progress` reaches `1.0`.
    pub fn update(
        &mut self,
        now: f64,
        hold_secs: f64,
        return_secs: f64,
        down: bool,
        released_here: bool,
        clicked: bool,
    ) -> bool {
        let hold_secs = if hold_secs.is_finite() && hold_secs > 0.0 {
            hold_secs
        } else {
            Self::DEFAULT_HOLD_SECS
        };
        let return_secs = if return_secs.is_finite() && return_secs > 0.0 {
            return_secs
        } else {
            1.0
        };

        if matches!(self.phase, HoldPhase::Idle) {
            if down {
                self.phase = HoldPhase::Pressed(now);
            } else if clicked {
                self.hint_until = now + 3.0;
                self.phase = HoldPhase::Returning {
                    since: now,
                    from: 0.0,
                };
                return false;
            } else {
                return false;
            }
        }

        match self.phase {
            HoldPhase::Idle => {}
            HoldPhase::Pressed(start) => {
                let elapsed = ((now - start) / hold_secs).clamp(0.0, 1.0) as f32;
                if elapsed >= 1.0 && (down || released_here) {
                    self.phase = HoldPhase::Accepted(now);
                    self.progress = 1.0;
                    return true;
                }
                if down {
                    self.progress = elapsed;
                } else {
                    if clicked {
                        self.hint_until = now + 3.0;
                    }
                    if released_here {
                        self.progress = elapsed;
                    }
                    self.phase = HoldPhase::Returning {
                        since: now,
                        from: self.progress,
                    };
                }
            }
            HoldPhase::Accepted(_) if !down => {
                self.phase = HoldPhase::Returning {
                    since: now,
                    from: 1.0,
                };
            }
            HoldPhase::Returning { since, from } => {
                if down {
                    self.phase = HoldPhase::Pressed(now);
                    self.progress = 0.0;
                } else {
                    self.progress =
                        from * (1.0 - ((now - since) / return_secs).clamp(0.0, 1.0) as f32);
                    if clicked {
                        self.hint_until = now + 3.0;
                    }
                    if self.progress == 0.0 && now >= self.hint_until {
                        self.phase = HoldPhase::Idle;
                    }
                }
            }
            HoldPhase::Accepted(_) => {}
        }
        false
    }

    /// Returns `true` when the short-tap hint window (`3.0s`) is active at `now`.
    #[inline]
    pub fn hint_active(&self, now: f64) -> bool {
        now < self.hint_until
    }

    /// Resets progress, phase, and hint state back to idle.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

#[derive(Clone, Copy)]
struct StoredHold {
    target: Id,
    last_pass: u64,
    input: HoldInput,
    gesture: HoldGesture,
}

/// Evaluates a press-and-hold confirmation gesture on `response` keyed by `(response.id, target)`.
///
/// When `require_hold` is `false`, ordinary clicks activate immediately. When `require_hold` is
/// `true`, the pointer button (or `Enter`/`Space` when focused) must be held for `hold_secs` to
/// activate; releasing early decays `progress` smoothly and sets `hint = true` for 3 seconds.
pub fn hold_to_confirm(
    ui: &Ui,
    response: &Response,
    target: impl Hash + std::fmt::Debug,
    require_hold: bool,
    hold_secs: f64,
) -> HoldOutcome {
    hold_to_confirm_ex(ui, response, target, require_hold, hold_secs, None)
}

/// Extended [`hold_to_confirm`] accepting `selected_enter_press` for widgets (such as command
/// palettes) where keyboard focus stays in a search input while `Enter` forwards to the selected row.
pub fn hold_to_confirm_ex(
    ui: &Ui,
    response: &Response,
    target: impl Hash + std::fmt::Debug,
    require_hold: bool,
    hold_secs: f64,
    selected_enter_press: Option<bool>,
) -> HoldOutcome {
    let ctx = ui.ctx();
    let hold_enabled = hold_secs.is_finite() && hold_secs > 0.0;
    let seconds = if hold_enabled {
        hold_secs.clamp(HoldGesture::MIN_HOLD_SECS, HoldGesture::MAX_HOLD_SECS)
    } else {
        HoldGesture::DEFAULT_HOLD_SECS
    };
    let return_secs = animations::secs(ctx, 1.0);
    let target_id = response.id.with(target);
    let state_id = Id::unique("rusty-ui-hold-gesture").with(response.id);
    let pass = ctx.cumulative_pass_nr();

    let (now, mouse_down, mouse_pressed, mouse_released, key_down, key_pressed, key_released) =
        ui.input(|i| {
            let keys = [Key::Enter, Key::Space];
            let keys = if selected_enter_press.is_some() {
                &keys[..1]
            } else {
                &keys[..]
            };
            (
                i.time,
                i.pointer.primary_down(),
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
                keys.iter().any(|&key| i.key_down(key)),
                selected_enter_press.unwrap_or_else(|| {
                    i.events.iter().any(|event| {
                        matches!(
                            event,
                            Event::Key {
                                key,
                                pressed: true,
                                repeat: false,
                                ..
                            } if keys.contains(key)
                        )
                    })
                }),
                keys.iter().any(|&key| i.key_released(key)),
            )
        });

    let focused = response.enabled() && (response.has_focus() || selected_enter_press.is_some());
    let pointer = response.enabled() && response.contains_pointer();
    let start = if pointer && mouse_down && mouse_pressed && response.is_pointer_button_down_on() {
        if hold_enabled && require_hold {
            ctx.stop_dragging();
        }
        Some(HoldInput::Pointer)
    } else if focused && key_down && key_pressed {
        Some(HoldInput::Keyboard)
    } else {
        None
    };

    let input_state = |input| match input {
        HoldInput::Pointer => (pointer && mouse_down, pointer && mouse_released),
        HoldInput::Keyboard => (focused && key_down, focused && key_released),
    };
    let clicked = response.clicked_by(PointerButton::Primary) || (focused && key_released);
    let regular_click = response.clicked();

    let (activate, progress, hint) = ctx.data_mut(|d| {
        let existing = d
            .get_temp::<StoredHold>(state_id)
            .filter(|h| h.target == target_id && pass.saturating_sub(h.last_pass) <= 1);

        if !hold_enabled || !require_hold {
            let completed = existing.filter(|_| hold_enabled && start.is_none());
            let finish_press = completed.is_some_and(|h| {
                let (down, released) = input_state(h.input);
                matches!(h.gesture.phase, HoldPhase::Accepted(_)) && (down || released)
            });
            let progress = if finish_press {
                1.0
            } else {
                completed.map_or(0.0, |h| match h.gesture.phase {
                    HoldPhase::Accepted(at) if now - at < 0.35 => 1.0,
                    HoldPhase::Returning { since, from }
                        if (from - 1.0).abs() < 1e-5 && now - since < 0.35 =>
                    {
                        1.0
                    }
                    _ => 0.0,
                })
            };
            if progress == 0.0 && existing.is_some() {
                d.remove::<StoredHold>(state_id);
            } else if let Some(mut h) = existing {
                h.last_pass = pass;
                d.insert_temp(state_id, h);
            }
            return (regular_click && !finish_press, progress, false);
        }

        let mut stored = if let Some(input) = start {
            StoredHold {
                target: target_id,
                last_pass: pass,
                input,
                gesture: HoldGesture::start_pressed(now),
            }
        } else if let Some(h) = existing {
            h
        } else if clicked {
            StoredHold {
                target: target_id,
                last_pass: pass,
                input: HoldInput::Pointer,
                gesture: HoldGesture::start_hint(now),
            }
        } else {
            return (false, 0.0, false);
        };

        let (down, released_here) = input_state(stored.input);
        let activate =
            stored
                .gesture
                .update(now, seconds, return_secs, down, released_here, clicked);
        stored.last_pass = pass;
        let hint = stored.gesture.hint_active(now);
        let progress = stored.gesture.progress;
        if progress != 0.0 || hint || matches!(stored.gesture.phase, HoldPhase::Pressed(_)) {
            d.insert_temp(state_id, stored);
        } else {
            d.remove::<StoredHold>(state_id);
        }
        (activate, progress, hint)
    });

    if start.is_some() || progress > 0.0 || hint || activate {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    HoldOutcome {
        activate,
        progress,
        hint,
    }
}

/// Paints a floating tooltip pill above `response` prompting the user to hold (e.g. `"Hold to remove"`).
pub fn paint_hold_hint(ui: &Ui, response: &Response, label: &str) {
    if label.is_empty() {
        return;
    }
    let ctx = ui.ctx();
    let theme = ui.theme();
    let layer = LayerId::new(Order::Tooltip, response.id.with("rusty-ui-hold-hint"));
    let painter = ctx.layer_painter(layer);
    let anchor = ctx
        .layer_transform_to_global(response.layer_id)
        .map_or(response.rect, |transform| transform * response.rect);
    let screen = ctx.content_rect();
    let text = theme.text();
    let g = painter.layout_no_wrap(label.to_owned(), theme.semibold(12.0), text);
    let size = g.size() + vec2(16.0, 8.0);
    let left = (anchor.center().x - size.x / 2.0)
        .min(screen.right() - size.x - 4.0)
        .max(screen.left() + 4.0);
    let top = (anchor.top() - size.y - 4.0).max(screen.top() + 4.0);
    let rect = Rect::from_min_size(pos2(left, top), size);
    painter.rect_filled(rect, 7.0, theme.menu_fill_solid());
    painter.galley(rect.min + vec2(8.0, 4.0), g, text);
    ctx.move_to_top(layer);
}

// ------------------------------------------------------------------ SmoothWheel

const WHEEL_GLIDE_TAU: f32 = 0.06;
const TOUCHPAD_COAST_TAU: f32 = 0.25;
const SWIPE_SPEED_WINDOW: f64 = 0.15;
const MAX_COAST_SPEED: f32 = 6000.0 * SmoothWheel::TOUCHPAD_SCALE;

/// Smooth mouse-wheel glide and kinetic touchpad coasting engine.
///
/// Rewrites raw `Event::MouseWheel` events before `egui` processes them:
/// - Discrete mouse-wheel notches (`Line` / `Page`) glide with exponential ease-out (`smooth = true`)
///   or step immediately in sub-8pt increments (`smooth = false`).
/// - Touchpad pixel swipes scale by [`SmoothWheel::TOUCHPAD_SCALE`] (`2.5x`, matching GTK 4) and
///   coast smoothly after lift-off (`kinetic = true`, disabled by default on macOS where the OS
///   supplies native momentum events).
#[derive(Clone, Debug)]
pub struct SmoothWheel {
    pending: Vec2,
    tau: f32,
    mods: Modifiers,
    coasting: bool,
    swipe: Vec<(f64, f32, Vec2)>,
    last_time: f64,
    wheel_spin: bool,
    last_scroll: f64,
    last_part: f64,
    /// Whether touchpad swipes scale up and coast after lift-off.
    pub kinetic: bool,
    /// Whether discrete mouse-wheel notches glide smoothly across frames.
    pub smooth: bool,
}

impl Default for SmoothWheel {
    fn default() -> Self {
        Self {
            pending: Vec2::ZERO,
            tau: WHEEL_GLIDE_TAU,
            mods: Modifiers::NONE,
            coasting: false,
            swipe: Vec::new(),
            last_time: f64::NEG_INFINITY,
            wheel_spin: false,
            last_scroll: f64::NEG_INFINITY,
            last_part: f64::NEG_INFINITY,
            kinetic: !cfg!(target_os = "macos"),
            smooth: true,
        }
    }
}

impl SmoothWheel {
    /// Points scrolled per discrete mouse-wheel notch.
    pub const NOTCH_PX: f32 = 70.0;
    /// Touchpad pixel delta multiplier matching GTK 4's kinetic scroll factor.
    pub const TOUCHPAD_SCALE: f32 = 2.5;
    /// Idle gap (seconds) that separates distinct scroll gestures.
    pub const PAUSE_SECS: f64 = 0.15;

    /// Creates a [`SmoothWheel`] with platform-appropriate defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Convenience wrapper rewriting `raw.events` in place; returns `true` while gliding/coasting.
    pub fn filter_raw_input(&mut self, raw: &mut egui::RawInput) -> bool {
        let time = raw.time.unwrap_or(0.0);
        let viewport_h = raw.screen_rect.map_or(800.0, |r| r.height());
        self.filter(&mut raw.events, time, raw.predicted_dt, viewport_h)
    }

    /// Rewrites one frame's `events` at `time` (seconds). Returns `true` while an active glide or
    /// coast requires another frame.
    pub fn filter(
        &mut self,
        events: &mut Vec<Event>,
        time: f64,
        predicted_dt: f32,
        viewport_h: f32,
    ) -> bool {
        let time = if time.is_finite() { time } else { 0.0 };
        let predicted_dt = if predicted_dt.is_finite() {
            predicted_dt.max(0.001)
        } else {
            1.0 / 60.0
        };
        let viewport_h = if viewport_h.is_finite() && viewport_h > 0.0 {
            viewport_h
        } else {
            800.0
        };

        let gap = ((time - self.last_time) as f32).clamp(0.001, SWIPE_SPEED_WINDOW as f32);
        let first_gap = gap.min(predicted_dt);
        self.last_time = time;

        let notched = events.iter().any(|e| {
            matches!(
                e,
                Event::MouseWheel {
                    unit: MouseWheelUnit::Line | MouseWheelUnit::Page,
                    modifiers,
                    ..
                } if !(modifiers.command || modifiers.ctrl)
            )
        });
        if !cfg!(target_os = "macos")
            && events.iter().any(|e| {
                matches!(
                    e,
                    Event::MouseWheel {
                        unit: MouseWheelUnit::Line,
                        delta,
                        modifiers,
                        ..
                    } if !(modifiers.command || modifiers.ctrl)
                        && (delta.x.fract() != 0.0 || delta.y.fract() != 0.0)
                )
            })
        {
            self.last_part = time;
        }

        let mut at_once: Vec<(Vec2, Modifiers)> = Vec::new();
        for e in std::mem::take(events) {
            let Event::MouseWheel {
                unit,
                delta,
                phase,
                modifiers,
                source,
            } = e
            else {
                if matches!(
                    e,
                    Event::PointerButton { pressed: true, .. } | Event::Key { pressed: true, .. }
                ) {
                    self.stop_coast();
                }
                events.push(e);
                continue;
            };
            if modifiers.command || modifiers.ctrl {
                self.stop_coast();
                events.push(e);
                continue;
            }
            if !delta.x.is_finite() || !delta.y.is_finite() {
                continue;
            }
            let new_scroll =
                time - self.last_scroll > Self::PAUSE_SECS || phase == TouchPhase::Start;
            self.wheel_spin = notched || (self.wheel_spin && !new_scroll);
            self.last_scroll = time;

            let px = match unit {
                MouseWheelUnit::Line => delta * Self::NOTCH_PX,
                MouseWheelUnit::Page => delta * viewport_h * 0.8,
                MouseWheelUnit::Point if !self.kinetic => {
                    events.push(e);
                    continue;
                }
                MouseWheelUnit::Point if self.wheel_spin => {
                    match phase {
                        TouchPhase::End => {}
                        TouchPhase::Start => {
                            events.push(e);
                            events.push(Event::MouseWheel {
                                unit,
                                delta,
                                phase: TouchPhase::Move,
                                modifiers,
                                source,
                            });
                        }
                        _ => events.push(e),
                    }
                    continue;
                }
                MouseWheelUnit::Point => {
                    let delta = delta * Self::TOUCHPAD_SCALE;
                    let scaled = Event::MouseWheel {
                        unit,
                        delta,
                        phase,
                        modifiers,
                        source,
                    };
                    match phase {
                        TouchPhase::Start => {
                            self.stop_coast();
                            self.swipe.clear();
                            self.swipe.push((time, first_gap, delta));
                            events.push(scaled);
                            events.push(Event::MouseWheel {
                                unit,
                                delta,
                                phase: TouchPhase::Move,
                                modifiers,
                                source,
                            });
                        }
                        TouchPhase::Move => {
                            self.swipe.retain(|(t, ..)| *t > time - SWIPE_SPEED_WINDOW);
                            let step_gap = if self.swipe.is_empty() {
                                self.stop_coast();
                                events.push(Event::MouseWheel {
                                    unit,
                                    delta: Vec2::ZERO,
                                    phase: TouchPhase::Start,
                                    modifiers,
                                    source,
                                });
                                first_gap
                            } else {
                                gap
                            };
                            self.swipe.push((time, step_gap, delta));
                            events.push(scaled);
                        }
                        TouchPhase::End => {
                            let coast =
                                delta + lift_off_speed(&self.swipe, time) * TOUCHPAD_COAST_TAU;
                            if coast.length() >= 0.5 {
                                self.pending += coast;
                                self.tau = TOUCHPAD_COAST_TAU;
                                self.coasting = true;
                                self.mods = modifiers;
                            }
                            self.swipe.clear();
                        }
                        TouchPhase::Cancel => {
                            self.swipe.clear();
                            events.push(scaled);
                        }
                    }
                    continue;
                }
            };

            self.stop_coast();
            self.swipe.clear();
            let part_line =
                unit == MouseWheelUnit::Line && time - self.last_part <= Self::PAUSE_SECS;
            if self.pending.y * px.y < 0.0 || self.pending.x * px.x < 0.0 {
                self.pending = Vec2::ZERO;
            }
            if !self.smooth && !part_line {
                add_immediate(&mut at_once, px, modifiers);
                continue;
            }
            self.pending += px;
            self.tau = WHEEL_GLIDE_TAU;
            self.coasting = false;
            self.mods = modifiers;
        }

        for (delta, modifiers) in at_once {
            let n = ((delta.x.abs() + delta.y.abs()) / 7.5).ceil();
            for _ in 0..n as usize {
                events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: delta / n,
                    phase: TouchPhase::Move,
                    modifiers,
                    source: MouseWheelSource::Wheel,
                });
            }
        }

        if self.pending.length() < 0.5 {
            self.coasting = false;
            self.pending = Vec2::ZERO;
            return false;
        }
        let dt = if self.coasting {
            gap.min(0.05)
        } else {
            predicted_dt.clamp(0.001, 0.05)
        };
        let step = self.pending * (1.0 - (-dt / self.tau).exp());
        self.pending -= step;
        events.push(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: step,
            phase: TouchPhase::Move,
            modifiers: self.mods,
            source: MouseWheelSource::Wheel,
        });
        true
    }

    /// Stops all remaining wheel glide, coasting momentum, and in-flight swipe history.
    pub fn stop(&mut self) {
        self.pending = Vec2::ZERO;
        self.coasting = false;
        self.swipe.clear();
    }

    /// Stops touchpad coasting momentum while leaving any discrete wheel glide intact.
    pub fn stop_coast(&mut self) {
        if self.coasting {
            self.pending = Vec2::ZERO;
            self.coasting = false;
        }
    }

    /// Whether touchpad momentum coasting is currently active.
    #[inline]
    pub fn is_coasting(&self) -> bool {
        self.coasting
    }

    /// Remaining scroll distance (points) queued for upcoming frames.
    #[inline]
    pub fn pending(&self) -> Vec2 {
        self.pending
    }
}

fn add_immediate(at_once: &mut Vec<(Vec2, Modifiers)>, delta: Vec2, mods: Modifiers) {
    match at_once.last_mut() {
        Some((d, m)) if *m == mods => *d += delta,
        _ if delta != Vec2::ZERO => at_once.push((delta, mods)),
        _ => {}
    }
}

fn lift_off_speed(swipe: &[(f64, f32, Vec2)], time: f64) -> Vec2 {
    let Some(i) = swipe.iter().position(|(t, ..)| *t > time - SWIPE_SPEED_WINDOW) else {
        return Vec2::ZERO;
    };
    let (first, gap, _) = swipe[i];
    let denom = ((time - first) as f32 + gap).max(0.001);
    let speed = swipe[i..].iter().fold(Vec2::ZERO, |sum, (.., d)| sum + *d) / denom;
    if speed.length() > MAX_COAST_SPEED {
        speed * (MAX_COAST_SPEED / speed.length())
    } else {
        speed
    }
}

// ------------------------------------------------------------------ Autoscroll

const AUTOSCROLL_PROBE: f32 = 0.05;
const AUTOSCROLL_SPEED: f32 = 5.0;
const AUTOSCROLL_ACCEL: f32 = 0.04;
const AUTOSCROLL_MAX_SPEED: f32 = 6000.0;
const AUTOSCROLL_EASE: f32 = 0.08;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum AutoscrollState {
    #[default]
    Off,
    Probe {
        at: Pos2,
        up: bool,
        held: bool,
        moved: bool,
    },
    On {
        at: Pos2,
        held: bool,
        moved: bool,
    },
}

fn button_bit(button: PointerButton) -> u8 {
    1 << button as u8
}

fn autoscroll_speed(dy: f32) -> f32 {
    let past = (dy.abs() - Autoscroll::DEAD_ZONE).max(0.0);
    ((AUTOSCROLL_SPEED * past + AUTOSCROLL_ACCEL * past * past).min(AUTOSCROLL_MAX_SPEED))
        .copysign(dy)
}

fn autoscroll_probing_id() -> Id {
    Id::unique("rusty-ui-autoscroll-probing")
}

fn autoscroll_ours_id() -> Id {
    Id::unique("rusty-ui-autoscroll-ours")
}

/// Browser-style middle-click autoscroll controller and anchor marker overlay.
#[derive(Clone, Debug, Default)]
pub struct Autoscroll {
    state: AutoscrollState,
    pointer: Pos2,
    swallow: u8,
    lost: u8,
    down: u8,
    swallow_esc: bool,
    paste: Option<Event>,
    click: Option<(Pos2, bool)>,
    checked: bool,
    restore: bool,
    restore_next: bool,
    wheeled: bool,
    gone: bool,
    speed: f32,
    last: Option<f64>,
    sent: f32,
    /// Whether velocity transitions ease smoothly (`true`) or jump immediately (`false`).
    pub smooth: bool,
}

impl Autoscroll {
    /// Radius in points around the anchor marker within which scrolling stays stationary.
    pub const DEAD_ZONE: f32 = 14.0;

    /// Creates an idle [`Autoscroll`] controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when probing or actively autoscrolling.
    #[inline]
    pub fn active(&self) -> bool {
        self.state != AutoscrollState::Off
    }

    /// Returns the anchor marker position when active.
    #[inline]
    pub fn anchor(&self) -> Option<Pos2> {
        match self.state {
            AutoscrollState::Off => None,
            AutoscrollState::Probe { at, .. } | AutoscrollState::On { at, .. } => Some(at),
        }
    }

    /// Cancels active autoscroll (e.g. when navigating to another page).
    pub fn cancel(&mut self) {
        if self.active() {
            self.end();
        }
    }

    fn end(&mut self) {
        if matches!(
            self.state,
            AutoscrollState::Probe { held: true, .. } | AutoscrollState::On { held: true, .. }
        ) {
            self.swallow |= button_bit(PointerButton::Middle);
        }
        self.state = AutoscrollState::Off;
        self.paste = None;
        self.speed = 0.0;
        self.restore = true;
    }

    /// Filters raw `events` before `egui` sees them, injecting synthetic scroll steps while
    /// keeping `egui`'s pointer pinned at the anchor. Returns `true` when another frame is needed.
    pub fn filter(&mut self, events: &mut Vec<Event>, now: Option<f64>, predicted_dt: f32) -> bool {
        let predicted_dt = if predicted_dt.is_finite() {
            predicted_dt
        } else {
            1.0 / 60.0
        };
        let dt = match (now, self.last) {
            (Some(n), Some(l)) if n > l && (n - l).is_finite() => (n - l) as f32,
            _ => predicted_dt,
        }
        .clamp(0.001, 0.05);
        self.last = now;
        self.sent = 0.0;

        let mut out = Vec::with_capacity(events.len());
        let mut took_middle = false;
        self.wheeled = false;
        self.restore |= std::mem::take(&mut self.restore_next);
        if self.active() && !std::mem::take(&mut self.checked) {
            self.end();
        }
        self.restore_pointer(&mut out, false);

        for e in std::mem::take(events) {
            match e {
                Event::Key {
                    key: Key::Escape,
                    pressed,
                    ..
                } if self.swallow_esc => self.swallow_esc = pressed,
                Event::MouseWheel { .. } if self.active() => {}
                Event::PointerGone if self.active() => {
                    self.gone = true;
                    if matches!(
                        self.state,
                        AutoscrollState::Probe { held: false, .. }
                            | AutoscrollState::On { held: false, .. }
                    ) {
                        self.end();
                    }
                }
                Event::PointerMoved(p) => {
                    self.pointer = p;
                    self.gone = false;
                    match &mut self.state {
                        AutoscrollState::Off => out.push(e),
                        AutoscrollState::Probe {
                            at,
                            held: true,
                            moved,
                            ..
                        }
                        | AutoscrollState::On {
                            at,
                            held: true,
                            moved,
                        } if p.distance(*at) > Self::DEAD_ZONE => *moved = true,
                        _ => {}
                    }
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } => {
                    self.lost &= !button_bit(button);
                    if !self.active() {
                        self.swallow &= !button_bit(button);
                    }
                    if self.active() {
                        self.end();
                        self.swallow |= button_bit(button);
                        took_middle |= button == PointerButton::Middle;
                    } else if button == PointerButton::Middle
                        && self.down | (self.swallow & !self.lost) == 0
                    {
                        self.restore = false;
                        self.restore_next = false;
                        self.paste = None;
                        self.click = None;
                        self.checked = false;
                        out.push(Event::PointerMoved(pos));
                        self.pointer = pos;
                        self.state = AutoscrollState::Probe {
                            at: pos,
                            up: false,
                            held: true,
                            moved: false,
                        };
                        took_middle = true;
                    } else {
                        self.down |= button_bit(button);
                        out.push(e);
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: false,
                    ..
                } => {
                    if self.swallow & button_bit(button) != 0 {
                        self.swallow &= !button_bit(button);
                        continue;
                    }
                    match &mut self.state {
                        AutoscrollState::Probe { held, .. } if button == PointerButton::Middle => {
                            *held = false;
                        }
                        AutoscrollState::On {
                            held, moved: true, ..
                        } if *held && button == PointerButton::Middle => {
                            *held = false;
                            self.end();
                        }
                        AutoscrollState::On { held, .. } if button == PointerButton::Middle => {
                            *held = false;
                        }
                        AutoscrollState::Off => {
                            self.down &= !button_bit(button);
                            out.push(e);
                        }
                        _ => {}
                    }
                }
                Event::MiddleClickPaste { .. } if took_middle || self.active() => {
                    if matches!(self.state, AutoscrollState::Probe { up: false, .. }) {
                        self.paste = Some(e);
                    }
                }
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } if self.active() => {
                    self.end();
                    self.swallow_esc = true;
                }
                Event::WindowFocused(false) => {
                    self.down = 0;
                    self.swallow_esc = false;
                    if self.active() {
                        self.end();
                    }
                    self.lost = self.swallow;
                    out.push(e);
                }
                Event::MouseWheel { .. } => {
                    self.wheeled = true;
                    out.push(e);
                }
                Event::PointerGone => {
                    self.gone = true;
                    out.push(e);
                }
                _ => out.push(e),
            }
        }

        self.restore_pointer(&mut out, true);
        match self.state {
            AutoscrollState::Off => {}
            AutoscrollState::Probe { up, .. } => {
                self.sent = if up {
                    AUTOSCROLL_PROBE
                } else {
                    -AUTOSCROLL_PROBE
                };
            }
            AutoscrollState::On { at, .. } => {
                let target = autoscroll_speed(self.pointer.y - at.y);
                self.speed = if self.smooth {
                    self.speed + (target - self.speed) * (1.0 - (-dt / AUTOSCROLL_EASE).exp())
                } else {
                    target
                };
                self.sent = -self.speed * dt;
            }
        }

        let n = (self.sent.abs() / 7.5).ceil();
        for _ in 0..n as usize {
            out.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, self.sent / n),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: MouseWheelSource::Wheel,
            });
        }
        *events = out;

        match self.state {
            AutoscrollState::Off => false,
            AutoscrollState::Probe { .. } => true,
            AutoscrollState::On { .. } => self.speed.abs() > 0.5,
        }
    }

    fn restore_pointer(&mut self, out: &mut Vec<Event>, last: bool) {
        if !self.restore {
            return;
        }
        if let Some((at, released)) = self.click.take() {
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Middle,
                pressed,
                modifiers: Modifiers::NONE,
            };
            out.extend([Event::PointerMoved(at), button(true)]);
            if released {
                out.push(button(false));
            } else {
                self.down |= button_bit(PointerButton::Middle);
            }
        }
        if self.paste.is_some() && !last {
            return;
        }
        self.restore = false;
        if let Some(paste) = self.paste.take() {
            if let Event::MiddleClickPaste { pos, .. } = paste {
                out.push(Event::PointerMoved(pos));
            }
            out.push(paste);
            self.restore_next = true;
            return;
        }
        out.push(if self.gone {
            Event::PointerGone
        } else {
            Event::PointerMoved(self.pointer)
        });
    }

    /// Publishes context flags for [`Autoscroll::is_probing`] and [`Autoscroll::wheel_y`].
    pub fn tell(&self, ctx: &egui::Context) {
        let ours = self.active();
        let probing = matches!(self.state, AutoscrollState::Probe { .. }) && !self.wheeled;
        ctx.data_mut(|d| {
            d.insert_temp(autoscroll_probing_id(), probing);
            d.insert_temp(autoscroll_ours_id(), ours);
        });
    }

    /// Evaluates probe consumption at the end of a frame, updates the directional cursor, and
    /// paints the anchor marker overlay on `Order::Tooltip`.
    pub fn after_frame(&mut self, ctx: &egui::Context) {
        self.checked = true;
        let os = |c: &egui::ViewportCommand| {
            matches!(
                c,
                egui::ViewportCommand::StartDrag | egui::ViewportCommand::BeginResize(_)
            )
        };
        if ctx.viewport(|v| v.commands.iter().any(os)) {
            self.down &= !button_bit(PointerButton::Primary);
        }
        let taken = self.sent != 0.0
            && ctx.input(|i| i.smooth_scroll_delta.y.abs() < AUTOSCROLL_PROBE * 0.5);
        if let AutoscrollState::Probe {
            at,
            up,
            held,
            moved,
        } = self.state
        {
            self.state = match (taken, up) {
                (true, _) if !held && moved => {
                    self.restore = true;
                    self.paste = None;
                    AutoscrollState::Off
                }
                (true, _) => {
                    self.paste = None;
                    AutoscrollState::On { at, held, moved }
                }
                (false, false) => AutoscrollState::Probe {
                    at,
                    up: true,
                    held,
                    moved,
                },
                (false, true) => {
                    self.restore = true;
                    self.click = Some((at, !held));
                    AutoscrollState::Off
                }
            };
            ctx.request_repaint();
        }
        let AutoscrollState::On { at, .. } = self.state else {
            if self.restore {
                ctx.request_repaint();
            }
            return;
        };
        let dy = self.pointer.y - at.y;
        ctx.set_cursor_icon(if dy.abs() <= Self::DEAD_ZONE {
            egui::CursorIcon::ResizeVertical
        } else if dy < 0.0 {
            egui::CursorIcon::ResizeNorth
        } else {
            egui::CursorIcon::ResizeSouth
        });
        paint_autoscroll_marker(ctx, at, dy);
    }

    /// Returns `true` when this frame's scroll delta is only [`Autoscroll`]'s tiny probe nudge.
    pub fn is_probing(ctx: &egui::Context) -> bool {
        ctx.data(|d| d.get_temp(autoscroll_probing_id()))
            .unwrap_or(false)
    }

    /// Returns the vertical wheel delta for non-scroll controls (e.g. volume sliders), ignoring
    /// synthetic wheel deltas generated by [`Autoscroll`].
    pub fn wheel_y(ui: &Ui) -> f32 {
        let ours = ui
            .ctx()
            .data(|d| d.get_temp(autoscroll_ours_id()))
            .unwrap_or(false);
        if ours {
            0.0
        } else {
            ui.input(|i| i.smooth_scroll_delta.y)
        }
    }
}

fn paint_autoscroll_marker(ctx: &egui::Context, at: Pos2, dy: f32) {
    let painter = ctx.layer_painter(LayerId::new(
        Order::Tooltip,
        Id::unique("rusty-ui-autoscroll-marker"),
    ));
    let tokens = ctx.tokens();
    let fg = tokens.text;
    painter.circle(
        at,
        15.0,
        tokens.panel(0.92),
        Stroke::new(1.0, colors::with_alpha(fg, 0.35)),
    );
    painter.circle_filled(at, 2.0, colors::with_alpha(fg, 0.8));
    for dir in [-1.0_f32, 1.0] {
        let lit = dy * dir > Autoscroll::DEAD_ZONE;
        let tip = at + vec2(0.0, 10.0 * dir);
        let base = at.y + 5.0 * dir;
        let arrow = vec![tip, pos2(at.x - 4.5, base), pos2(at.x + 4.5, base)];
        painter.add(egui::Shape::convex_polygon(
            arrow,
            colors::with_alpha(fg, if lit { 1.0 } else { 0.55 }),
            Stroke::NONE,
        ));
    }
}

// ------------------------------------------------------------------ SeekWheel

const SEEK_NOTCH_PT: f32 = SmoothWheel::NOTCH_PX / SmoothWheel::TOUCHPAD_SCALE;
const SEEK_MIN_DRIFT_SECS: f32 = 1.0;

/// Debounced wheel-and-arrow-key timeline seek state machine.
///
/// Updates the displayed target position immediately as the wheel turns or arrow keys repeat,
/// while coalescing the actual seek command until the wheel/key has rested for [`SeekWheel::SETTLE_SECS`].
#[derive(Clone, Debug)]
pub struct SeekWheel {
    over: Option<Rect>,
    secs: f32,
    target: Option<f32>,
    item_id: Option<String>,
    sent: Option<f64>,
    last: f64,
    notched: f64,
}

impl Default for SeekWheel {
    fn default() -> Self {
        Self::new()
    }
}

impl SeekWheel {
    /// Seconds stepped per discrete wheel notch or arrow key press.
    pub const STEP_SECS: f32 = 5.0;
    /// Idle rest duration (seconds) before emitting the debounced seek target.
    pub const SETTLE_SECS: f64 = 0.3;
    /// Maximum duration (seconds) to hold the preview target while waiting for playback to land.
    pub const HOLD_SECS: f64 = 2.0;
    /// Distance threshold (seconds) within which playback counts as having reached the target.
    pub const NEAR_SECS: f32 = 1.0;
    /// Safety margin (seconds) before `total` so an extra notch near the end never skips the item.
    pub const END_MARGIN_SECS: f32 = 1.0;

    /// Creates an idle [`SeekWheel`].
    pub const fn new() -> Self {
        Self {
            over: None,
            secs: 0.0,
            target: None,
            item_id: None,
            sent: None,
            last: f64::NEG_INFINITY,
            notched: f64::NEG_INFINITY,
        }
    }

    /// Records `resp.interact_rect` when hovered so next frame's [`SeekWheel::take`] captures
    /// wheel events over the seek bar.
    pub fn hover(&mut self, resp: &Response) {
        if resp.hovered() {
            self.over = Some(
                self.over
                    .map_or(resp.interact_rect, |r| r.union(resp.interact_rect)),
            );
        }
    }

    /// Explicitly sets or clears the hovered seek bar rectangle for the upcoming frame.
    pub fn set_hover_rect(&mut self, rect: Option<Rect>) {
        self.over = rect;
    }

    /// Returns the currently registered seek bar hover rectangle, if any.
    #[inline]
    pub fn hover_rect(&self) -> Option<Rect> {
        self.over
    }

    /// Returns `true` when an uncommitted or in-flight seek target is active.
    #[inline]
    pub fn seeking(&self) -> bool {
        self.target.is_some()
    }

    /// Returns the active preview/seek target position in seconds.
    #[inline]
    pub fn target(&self) -> Option<f32> {
        self.target
    }

    /// Returns the identifier of the media item associated with the current seek target.
    #[inline]
    pub fn item_id(&self) -> Option<&str> {
        self.item_id.as_deref()
    }

    /// Updates the active media item identifier.
    pub fn set_item_id(&mut self, id: Option<String>) {
        self.item_id = id;
    }

    /// Consumes non-zoom wheel events occurring over the hovered seek bar, advancing the preview
    /// target within `0.0..=(total - END_MARGIN_SECS)`. Returns `true` if any events were taken.
    pub fn take(
        &mut self,
        events: &mut Vec<Event>,
        time: f64,
        mut pointer: Option<Pos2>,
        pos: f32,
        total: f32,
    ) -> bool {
        let Some(over) = self.over.take().filter(|_| total.is_finite() && total > 0.0) else {
            return false;
        };
        if events.iter().any(|e| {
            matches!(
                e,
                Event::MouseWheel {
                    unit: MouseWheelUnit::Line | MouseWheelUnit::Page,
                    modifiers,
                    ..
                } if !(modifiers.command || modifiers.ctrl)
            )
        }) {
            self.notched = time;
        }
        if time - self.last >= Self::SETTLE_SECS {
            self.secs = 0.0;
        }
        let (before, mut turned) = (events.len(), false);
        events.retain(|e| {
            match e {
                Event::PointerMoved(p) => pointer = Some(*p),
                Event::PointerGone => pointer = None,
                _ => {}
            }
            let Event::MouseWheel {
                unit,
                delta,
                modifiers,
                source,
                ..
            } = e
            else {
                return true;
            };
            if modifiers.command || modifiers.ctrl || !pointer.is_some_and(|p| over.contains(p)) {
                return true;
            }
            if *source == MouseWheelSource::Momentum {
                return false;
            }
            let secs = Self::STEP_SECS
                * match unit {
                    MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y,
                    MouseWheelUnit::Point if time - self.notched <= SmoothWheel::PAUSE_SECS => 0.0,
                    MouseWheelUnit::Point => delta.y / SEEK_NOTCH_PT,
                };
            if secs.is_finite() && secs != 0.0 {
                self.secs += secs;
                turned = true;
            }
            false
        });
        if turned {
            self.last = time;
            if (self.target.is_some() && self.sent.is_none())
                || self.secs.abs() >= SEEK_MIN_DRIFT_SECS
            {
                let secs = std::mem::take(&mut self.secs);
                self.shift(secs, pos, total);
            }
        }
        events.len() != before
    }

    fn shift(&mut self, secs: f32, pos: f32, total: f32) {
        let from = self.target.unwrap_or(pos);
        let last = (total - Self::END_MARGIN_SECS).max(from.min(total));
        let t = (from + secs).clamp(0.0, last);
        if self.target != Some(t) && (self.target.is_some() || t != pos) {
            (self.target, self.sent) = (Some(t), None);
        }
    }

    /// Handles a left (`back = true`) or right (`back = false`) arrow key press.
    /// An isolated press while idle returns `Some(target)` immediately; key repeats or presses
    /// during an active seek accumulate and settle via [`SeekWheel::settled`].
    pub fn key(
        &mut self,
        back: bool,
        repeat: bool,
        time: f64,
        pos: f32,
        total: f32,
    ) -> Option<f32> {
        if !total.is_finite() || total <= 0.0 {
            return None;
        }
        let idle = self.target.is_none();
        self.last = time;
        self.shift(
            if back {
                -Self::STEP_SECS
            } else {
                Self::STEP_SECS
            },
            pos,
            total,
        );
        if idle && !repeat && self.target.is_some() {
            self.sent = Some(time);
            return self.target;
        }
        None
    }

    /// Returns `Some(target)` once the wheel/key has rested for [`SeekWheel::SETTLE_SECS`].
    pub fn settled(&mut self, time: f64) -> Option<f32> {
        if self.sent.is_some() || time - self.last < Self::SETTLE_SECS {
            return None;
        }
        self.secs = 0.0;
        self.sent = self.target.map(|_| time);
        self.target
    }

    /// Returns `true` once a dispatched seek has landed near `pos` or timed out after [`SeekWheel::HOLD_SECS`].
    pub fn landed(&self, time: f64, pos: f32) -> bool {
        self.sent.is_some_and(|sent| {
            self.target.is_some_and(|t| (pos - t).abs() < Self::NEAR_SECS)
                || time - sent >= Self::HOLD_SECS
        })
    }

    /// Seconds remaining until the next settle or land check, for `ctx.request_repaint_after_secs`.
    pub fn wait(&self, time: f64) -> Option<f32> {
        let until = match self.sent {
            Some(sent) => sent + Self::HOLD_SECS,
            None if self.target.is_some() || self.secs != 0.0 => self.last + Self::SETTLE_SECS,
            None => return None,
        };
        Some((until - time).max(0.0) as f32)
    }

    /// Returns `true` when external interaction changed `shown` or switched `item_id`.
    pub fn stale(&self, shown: Option<f32>, item_id: Option<&str>) -> bool {
        self.target
            .is_some_and(|t| shown != Some(t) || self.item_id.as_deref() != item_id)
    }

    /// Resets the wheel target if an external seek jumped to a different timestamp `at`.
    pub fn notify_external_seek(&mut self, at: f32) {
        if self.target.is_some_and(|t| (t - at).abs() > 0.01) {
            self.reset();
        }
    }

    /// Clears any pending or dispatched seek target.
    pub fn reset(&mut self) {
        (self.target, self.secs, self.sent) = (None, 0.0, None);
    }
}

// ------------------------------------------------------------------ TouchSwipe

/// Cardinal direction of a recognized touch swipe gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwipeDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Horizontal and vertical touch swipe gesture recognizer.
///
/// Only genuine touch events (`Event::Touch`) are considered, so mouse and trackpad drags never
/// trigger touch swipes. Any touch claimed by an interactive child drag (`dragging == true`, such
/// as a slider or scroll area) is ignored.
#[derive(Clone, Copy, Debug)]
pub struct TouchSwipe {
    start: Option<(Pos2, f64)>,
    taken: bool,
    pub min_distance: f32,
    pub steepness: f32,
    pub max_duration: f64,
}

impl Default for TouchSwipe {
    fn default() -> Self {
        Self::new()
    }
}

impl TouchSwipe {
    /// Default minimum travel distance in points (`40.0`).
    pub const DISTANCE: f32 = 40.0;
    /// Default primary-to-cross-axis ratio (`1.5`) rejecting diagonal drags.
    pub const STEEP: f32 = 1.5;
    /// Default maximum gesture duration in seconds (`1.0`).
    pub const LONGEST: f64 = 1.0;

    /// Creates a [`TouchSwipe`] recognizer with standard thresholds.
    pub const fn new() -> Self {
        Self {
            start: None,
            taken: false,
            min_distance: Self::DISTANCE,
            steepness: Self::STEEP,
            max_duration: Self::LONGEST,
        }
    }

    /// Creates a [`TouchSwipe`] recognizer with custom distance, steepness, and duration thresholds.
    pub const fn with_thresholds(min_distance: f32, steepness: f32, max_duration: f64) -> Self {
        Self {
            start: None,
            taken: false,
            min_distance,
            steepness,
            max_duration,
        }
    }

    /// Feeds one frame's `events` over `area` at `now` (seconds), returning a [`SwipeDirection`]
    /// when a clean swipe finishes.
    pub fn feed(
        &mut self,
        events: &[Event],
        area: Rect,
        now: f64,
        dragging: bool,
    ) -> Option<SwipeDirection> {
        if self.start.is_some() && dragging {
            self.taken = true;
        }
        let mut swiped = None;
        for e in events {
            let Event::Touch { phase, pos, .. } = e else {
                continue;
            };
            match phase {
                TouchPhase::Start => {
                    self.start = area.contains(*pos).then_some((*pos, now));
                    self.taken = false;
                }
                TouchPhase::Move => {}
                TouchPhase::End => {
                    if let Some((from, at)) = self.start.take()
                        && !self.taken
                        && now >= at
                        && now - at <= self.max_duration
                    {
                        let d = *pos - from;
                        let (ax, ay) = (d.x.abs(), d.y.abs());
                        if ay >= self.min_distance && ay >= self.steepness * ax {
                            swiped = Some(if d.y < 0.0 {
                                SwipeDirection::Up
                            } else {
                                SwipeDirection::Down
                            });
                        } else if ax >= self.min_distance && ax >= self.steepness * ay {
                            swiped = Some(if d.x < 0.0 {
                                SwipeDirection::Left
                            } else {
                                SwipeDirection::Right
                            });
                        }
                    }
                }
                TouchPhase::Cancel => {
                    self.start = None;
                }
            }
        }
        if self.start.is_some() && dragging {
            self.taken = true;
        }
        swiped
    }

    /// Feeds one frame's `events` for vertical-only swipes: `Some(true)` = Up, `Some(false)` = Down.
    pub fn feed_vertical(
        &mut self,
        events: &[Event],
        area: Rect,
        now: f64,
        dragging: bool,
    ) -> Option<bool> {
        match self.feed(events, area, now, dragging) {
            Some(SwipeDirection::Up) => Some(true),
            Some(SwipeDirection::Down) => Some(false),
            _ => None,
        }
    }

    /// Feeds one frame's `events` for horizontal-only swipes: `Some(true)` = Right, `Some(false)` = Left.
    pub fn feed_horizontal(
        &mut self,
        events: &[Event],
        area: Rect,
        now: f64,
        dragging: bool,
    ) -> Option<bool> {
        match self.feed(events, area, now, dragging) {
            Some(SwipeDirection::Right) => Some(true),
            Some(SwipeDirection::Left) => Some(false),
            _ => None,
        }
    }

    /// Context-stored convenience helper tracking touch swipes over `area` across frames under `key`.
    /// Any drag except `ignore_dragged` (e.g. a sheet background that swallows input beneath) cancels the swipe.
    pub fn detect(
        ctx: &egui::Context,
        area: Rect,
        key: impl Hash + std::fmt::Debug,
        ignore_dragged: Option<Id>,
    ) -> Option<SwipeDirection> {
        let id = Id::unique("rusty-ui-touch-swipe").with(key);
        let has_touch = ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Touch { .. })));
        if !has_touch
            && ctx
                .data(|d| d.get_temp::<TouchSwipe>(id))
                .is_none_or(|s| !s.is_tracking())
        {
            return None;
        }
        let (events, now) = ctx.input(|i| (i.events.clone(), i.time));
        let dragging = ctx.dragged_id().is_some_and(|d| Some(d) != ignore_dragged);
        let mut swipe = ctx
            .data(|d| d.get_temp::<TouchSwipe>(id))
            .unwrap_or_default();
        let out = swipe.feed(&events, area, now, dragging);
        ctx.data_mut(|d| d.insert_temp(id, swipe));
        out
    }

    /// Returns `true` when a touch is currently in flight inside the tracked area.
    #[inline]
    pub fn is_tracking(&self) -> bool {
        self.start.is_some()
    }

    /// Clears any in-flight touch state.
    pub fn reset(&mut self) {
        self.start = None;
        self.taken = false;
    }
}

#[cfg(test)]
mod tests {
    use egui::{Area, CentralPanel, RawInput, Sense, TouchDeviceId, TouchId};

    use super::*;

    fn card_with_pointer_at(y: f32) -> (bool, bool, Rect) {
        let ctx = egui::Context::default();
        let card = Rect::from_min_max(pos2(0.0, 400.0), pos2(200.0, 540.0));
        let strip = Rect::from_min_max(pos2(0.0, 534.0), pos2(800.0, 540.0));
        let (mut seen, mut layer) = ((false, false), Rect::NOTHING);
        for i in 0..5 {
            let events = if i == 0 {
                vec![]
            } else {
                vec![Event::PointerMoved(pos2(100.0 + i as f32 * 0.1, y))]
            };
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 560.0))),
                time: Some(f64::from(i) / 10.0),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                CentralPanel::default().show(ui, |ui| {
                    let resp = ui.interact(card, Id::unique("card"), Sense::click());
                    seen = (resp.contains_pointer(), pointer_on(&resp));
                });
                layer = Area::new(Id::unique("strip"))
                    .order(Order::Middle)
                    .constrain(false)
                    .fixed_pos(strip.min)
                    .show(ui.ctx(), |ui| ui.allocate_rect(strip, Sense::click_and_drag()))
                    .response
                    .rect;
            });
            out.textures_delta.clear();
        }
        (seen.0, seen.1, layer)
    }

    #[test]
    fn pointer_on_respects_overlapping_layers_and_focus_rings_paint() {
        assert_eq!(
            card_with_pointer_at(537.0),
            (
                true,
                false,
                Rect::from_min_max(pos2(0.0, 534.0), pos2(800.0, 540.0))
            )
        );
        for y in [470.0, 531.0] {
            assert!(card_with_pointer_at(y).1, "at {y}");
        }

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_preset("fluent");
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let r = Rect::from_min_size(pos2(20.0, 20.0), vec2(80.0, 32.0));
            let resp = named(ui.interact(r, Id::unique("focus-btn"), Sense::click()), "Action");
            resp.request_focus();
            focus_ring(ui, &resp, r, 8.0);
            paint_focus_ring(
                ui,
                r,
                8.0,
                FocusRingStyle::Glow {
                    color: Color32::WHITE,
                    px: 1.5,
                    spread: 6.0,
                },
            );
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }

    #[test]
    fn hold_gesture_scales_restores_and_isolates_targets() {
        for seconds in [0.2, 1.5, 3.0] {
            let mut hold = HoldGesture::new();
            assert!(!hold.update(0.0, seconds, 1.0, true, false, false));
            assert!(!hold.update(seconds / 2.0, seconds, 1.0, true, false, false));
            assert!((hold.progress - 0.5).abs() < 1e-5);
            assert!(!hold.update(seconds / 2.0, seconds, 1.0, false, true, true));
            assert!(hold.hint_active(seconds / 2.0 + 0.1));
            assert!(!hold.update(seconds / 2.0 + 0.5, seconds, 1.0, false, false, false));
            assert!((hold.progress - 0.25).abs() < 1e-5);
            assert!(!hold.update(seconds / 2.0 + 1.0, seconds, 1.0, false, false, false));
            assert_eq!(hold.progress, 0.0);

            hold.reset();
            assert!(!hold.update(10.0, seconds, 1.0, true, false, false));
            assert!(hold.update(10.0 + seconds + 0.001, seconds, 1.0, true, false, false));
            assert_eq!(hold.progress, 1.0);
            assert!(!hold.update(10.0 + seconds + 0.1, seconds, 1.0, true, false, false));
        }

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(44.0, 34.0));
        let center = rect.center();
        let frame = |time: f64, target: &str, require_hold: bool, events: Vec<Event>| {
            let input = RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut result = None;
            ctx.run_ui(input, |ui| {
                let response = ui.interact(rect, Id::unique("hold-btn"), Sense::click());
                let res = hold_to_confirm(ui, &response, target, require_hold, 0.6);
                if res.hint {
                    paint_hold_hint(ui, &response, "Hold to remove");
                }
                result = Some(res);
            })
            .textures_delta
            .clear();
            result.unwrap()
        };
        let press = |pressed| Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(0.0, "first", false, vec![Event::PointerMoved(center)]);
        frame(0.1, "first", false, vec![press(true)]);
        assert!(frame(0.2, "first", false, vec![press(false)]).activate);
        frame(0.3, "first", true, vec![press(true)]);
        let quick = frame(0.4, "first", true, vec![press(false)]);
        assert!(quick.hint && !quick.activate);
        frame(0.5, "first", true, vec![press(true)]);
        assert!(frame(1.0, "first", true, vec![]).progress > 0.0);
        assert_eq!(frame(2.0, "second", true, vec![]).progress, 0.0);
        assert!(!frame(3.7, "second", true, vec![press(false)]).activate);
        frame(4.0, "second", true, vec![press(true)]);
        assert!(!frame(4.59, "second", true, vec![]).activate);
        assert!(frame(4.61, "second", true, vec![]).activate);
        assert!(!frame(4.7, "second", false, vec![press(false)]).activate);
    }

    #[test]
    fn smooth_wheel_glides_notches_coasts_touchpads_and_stops_on_input() {
        const FRAME: f32 = 1.0 / 60.0;
        let wheel_ev = |unit: MouseWheelUnit, phase: TouchPhase, y: f32| Event::MouseWheel {
            unit,
            delta: vec2(0.0, y),
            phase,
            modifiers: Modifiers::NONE,
            source: MouseWheelSource::Unknown,
        };
        let make_glide = || {
            let mut g = SmoothWheel {
                kinetic: true,
                smooth: true,
                ..SmoothWheel::default()
            };
            g.filter(&mut Vec::new(), 0.0, FRAME, 800.0);
            g
        };

        let run_frame = |g: &mut SmoothWheel, mut events: Vec<Event>, time: f64| -> f32 {
            g.filter(&mut events, time, FRAME, 800.0);
            events
                .iter()
                .map(|e| match e {
                    Event::MouseWheel {
                        delta,
                        phase: TouchPhase::Move,
                        ..
                    } => delta.y,
                    _ => 0.0,
                })
                .sum()
        };
        let settle = |g: &mut SmoothWheel, mut time: f64| -> f32 {
            let mut total = 0.0;
            for _ in 0..600 {
                time += f64::from(FRAME);
                let mut events = Vec::new();
                if !g.filter(&mut events, time, FRAME, 800.0) {
                    break;
                }
                total += events
                    .iter()
                    .map(|e| {
                        if let Event::MouseWheel { delta, .. } = e {
                            delta.y
                        } else {
                            0.0
                        }
                    })
                    .sum::<f32>();
            }
            total
        };

        let mut g = make_glide();
        let first = run_frame(
            &mut g,
            vec![wheel_ev(MouseWheelUnit::Line, TouchPhase::Move, -1.0)],
            1.0,
        );
        let share = SmoothWheel::NOTCH_PX * (1.0 - (-FRAME / WHEEL_GLIDE_TAU).exp());
        assert!((first + share).abs() < 0.01, "{first}");
        let total = first + settle(&mut g, 1.0);
        assert!((total + SmoothWheel::NOTCH_PX).abs() < 0.5, "{total}");

        // Touchpad swipe scales by TOUCHPAD_SCALE and coasts after lift-off
        let mut g2 = make_glide();
        let mut t = 1.0;
        let mut touching = run_frame(
            &mut g2,
            vec![wheel_ev(MouseWheelUnit::Point, TouchPhase::Start, -20.0)],
            t,
        );
        for _ in 0..5 {
            t += f64::from(FRAME);
            touching += run_frame(
                &mut g2,
                vec![wheel_ev(MouseWheelUnit::Point, TouchPhase::Move, -20.0)],
                t,
            );
        }
        assert!(
            (touching + 120.0 * SmoothWheel::TOUCHPAD_SCALE).abs() < 0.5,
            "{touching}"
        );
        let coast = run_frame(
            &mut g2,
            vec![wheel_ev(MouseWheelUnit::Point, TouchPhase::End, 0.0)],
            t,
        ) + settle(&mut g2, t);
        assert!(
            (coast + 1200.0 * SmoothWheel::TOUCHPAD_SCALE * TOUCHPAD_COAST_TAU).abs() < 50.0,
            "{coast}"
        );

        // Fingers that rest before lifting do not coast
        let mut g3 = make_glide();
        run_frame(
            &mut g3,
            vec![wheel_ev(MouseWheelUnit::Point, TouchPhase::Start, -20.0)],
            1.0,
        );
        let rested_coast = run_frame(
            &mut g3,
            vec![wheel_ev(MouseWheelUnit::Point, TouchPhase::End, 0.0)],
            1.5,
        ) + settle(&mut g3, 1.5);
        assert_eq!(rested_coast, 0.0);

        // Unsmoothed discrete notch steps in sub-8pt increments in a single frame
        let mut unsmoothed = SmoothWheel {
            smooth: false,
            ..make_glide()
        };
        let mut ev = vec![wheel_ev(MouseWheelUnit::Line, TouchPhase::Move, -1.0)];
        assert!(!unsmoothed.filter(&mut ev, 2.0, FRAME, 800.0));
        let sum_y: f32 = ev
            .iter()
            .map(|e| {
                if let Event::MouseWheel { delta, .. } = e {
                    delta.y
                } else {
                    0.0
                }
            })
            .sum();
        assert!((sum_y + SmoothWheel::NOTCH_PX).abs() < 0.01);
        assert!(ev.iter().all(|e| matches!(e, Event::MouseWheel { delta, .. } if delta.y.abs() < 8.0)));
    }

    #[test]
    fn autoscroll_probes_scrolls_past_deadzone_and_cancels_cleanly() {
        const AT: Pos2 = pos2(300.0, 300.0);
        let press = |button: PointerButton, pressed: bool, pos: Pos2| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let wheel_sum = |events: &[Event]| -> f32 {
            events
                .iter()
                .map(|e| {
                    if let Event::MouseWheel { delta, .. } = e {
                        delta.y
                    } else {
                        0.0
                    }
                })
                .sum()
        };
        let frame = |a: &mut Autoscroll,
                     ctx: &egui::Context,
                     mut events: Vec<Event>,
                     scrolls: bool|
         -> Vec<Event> {
            a.filter(&mut events, None, 1.0 / 60.0);
            a.tell(ctx);
            let raw = RawInput {
                events: events.clone(),
                ..Default::default()
            };
            ctx.run_ui(raw, |ui| {
                if scrolls {
                    ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                }
                if a.active() {
                    assert_eq!(Autoscroll::wheel_y(ui), 0.0);
                }
                a.after_frame(ui.ctx());
            })
            .textures_delta
            .clear();
            events
        };

        let (mut a, ctx) = (Autoscroll::default(), egui::Context::default());
        frame(
            &mut a,
            &ctx,
            vec![
                Event::PointerMoved(AT),
                press(PointerButton::Middle, true, AT),
                press(PointerButton::Middle, false, AT),
            ],
            true,
        );
        assert!(a.active());
        assert_eq!(a.anchor(), Some(AT));

        let near = wheel_sum(&frame(
            &mut a,
            &ctx,
            vec![Event::PointerMoved(AT + vec2(0.0, Autoscroll::DEAD_ZONE - 1.0))],
            true,
        ));
        let some = wheel_sum(&frame(
            &mut a,
            &ctx,
            vec![Event::PointerMoved(AT + vec2(0.0, 60.0))],
            true,
        ));
        let more = wheel_sum(&frame(
            &mut a,
            &ctx,
            vec![Event::PointerMoved(AT + vec2(0.0, 200.0))],
            true,
        ));
        let up = wheel_sum(&frame(
            &mut a,
            &ctx,
            vec![Event::PointerMoved(AT - vec2(0.0, 200.0))],
            true,
        ));
        assert_eq!(near, 0.0);
        assert!(some < 0.0 && more < some);
        assert!(up > 0.0);

        let esc = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut a, &ctx, vec![esc], true);
        assert!(!a.active());

        // Non-scrollable surface probes down then up and replays the middle click
        let (mut a2, ctx2) = (Autoscroll::default(), egui::Context::default());
        frame(
            &mut a2,
            &ctx2,
            vec![press(PointerButton::Middle, true, AT)],
            false,
        );
        assert!(a2.active());
        frame(&mut a2, &ctx2, vec![], false);
        assert!(!a2.active());
        let replayed = frame(
            &mut a2,
            &ctx2,
            vec![press(PointerButton::Middle, false, AT)],
            false,
        );
        let buttons: Vec<bool> = replayed
            .iter()
            .filter_map(|e| {
                if let Event::PointerButton { pressed, .. } = e {
                    Some(*pressed)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(buttons, [true, false]);
    }

    #[test]
    fn seek_wheel_debounces_notches_clamps_bounds_and_handles_keys() {
        const BAR: Rect = Rect {
            min: pos2(0.0, 0.0),
            max: pos2(100.0, 10.0),
        };
        const IN: Option<Pos2> = Some(pos2(50.0, 5.0));
        let notch = |n: f32| Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, n),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
            source: MouseWheelSource::Unknown,
        };
        let turn = |w: &mut SeekWheel, mut events: Vec<Event>, time: f64, pos: f32| -> Option<f32> {
            w.set_hover_rect(Some(BAR));
            assert!(w.take(&mut events, time, IN, pos, 200.0));
            assert!(events.is_empty());
            w.target()
        };

        let mut w = SeekWheel::new();
        w.set_item_id(Some("track-1".into()));
        assert_eq!(turn(&mut w, vec![notch(1.0)], 1.0, 60.0), Some(65.0));
        assert_eq!(turn(&mut w, vec![notch(1.0), notch(1.0)], 1.1, 65.0), Some(75.0));
        assert_eq!(turn(&mut w, vec![notch(-1.0)], 1.2, 75.0), Some(70.0));
        assert_eq!(w.settled(1.2 + SeekWheel::SETTLE_SECS - 0.01), None);
        assert!(w.wait(1.3).is_some());
        assert_eq!(w.settled(1.2 + SeekWheel::SETTLE_SECS), Some(70.0));
        assert_eq!(w.settled(5.0), None);
        assert!(!w.stale(Some(70.0), Some("track-1")));
        assert!(w.stale(Some(70.0), Some("track-2")));
        assert!(w.landed(5.1, 70.2));

        // End clamp stops 1s short of total, and external seeks elsewhere reset target
        let mut w2 = SeekWheel::new();
        assert_eq!(turn(&mut w2, vec![notch(10.0)], 1.0, 190.0), Some(199.0));
        assert_eq!(w2.key(true, false, 2.0, 199.0, 200.0), None);
        assert_eq!(w2.target(), Some(194.0));
        w2.notify_external_seek(10.0);
        assert!(!w2.seeking());
        assert_eq!(w2.key(false, false, 3.0, 60.0, 200.0), Some(65.0));
    }

    #[test]
    fn touch_swipe_recognizes_vertical_and_horizontal_gestures() {
        const BAR: Rect = Rect {
            min: pos2(0.0, 500.0),
            max: pos2(800.0, 580.0),
        };
        let touch = |phase: TouchPhase, x: f32, y: f32| Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(1),
            phase,
            pos: pos2(x, y),
            force: None,
        };
        let run = |s: &mut TouchSwipe,
                   (x, y): (f32, f32),
                   (dx, dy): (f32, f32),
                   secs: f64|
         -> Option<SwipeDirection> {
            let mut out = s.feed(&[touch(TouchPhase::Start, x, y)], BAR, 0.0, false);
            out = out.or(s.feed(
                &[touch(TouchPhase::Move, x + dx / 2.0, y + dy / 2.0)],
                BAR,
                secs / 2.0,
                false,
            ));
            out.or(s.feed(&[touch(TouchPhase::End, x + dx, y + dy)], BAR, secs, false))
        };

        let mut s = TouchSwipe::new();
        assert_eq!(
            run(&mut s, (300.0, 540.0), (5.0, -80.0), 0.2),
            Some(SwipeDirection::Up)
        );
        assert_eq!(
            run(&mut s, (300.0, 520.0), (-5.0, 60.0), 0.2),
            Some(SwipeDirection::Down)
        );
        assert_eq!(
            run(&mut s, (300.0, 540.0), (-90.0, 5.0), 0.2),
            Some(SwipeDirection::Left)
        );
        assert_eq!(
            run(&mut s, (300.0, 540.0), (90.0, -5.0), 0.2),
            Some(SwipeDirection::Right)
        );
        // Diagonal, tap, slow, or outside area are rejected
        assert_eq!(run(&mut s, (300.0, 540.0), (2.0, -3.0), 0.1), None);
        assert_eq!(run(&mut s, (300.0, 540.0), (80.0, -70.0), 0.2), None);
        assert_eq!(run(&mut s, (300.0, 540.0), (0.0, -100.0), 1.5), None);
        assert_eq!(run(&mut s, (300.0, 300.0), (0.0, -100.0), 0.2), None);

        // Child widget claiming drag suppresses swipe
        s.feed(&[touch(TouchPhase::Start, 300.0, 540.0)], BAR, 0.0, false);
        s.feed(&[touch(TouchPhase::Move, 300.0, 480.0)], BAR, 0.1, true);
        assert_eq!(
            s.feed(&[touch(TouchPhase::End, 300.0, 440.0)], BAR, 0.2, false),
            None
        );

        // Canceled touch is rejected
        s.feed(&[touch(TouchPhase::Start, 300.0, 540.0)], BAR, 0.0, false);
        s.feed(&[touch(TouchPhase::Cancel, 300.0, 460.0)], BAR, 0.1, false);
        assert_eq!(
            s.feed(&[touch(TouchPhase::End, 300.0, 440.0)], BAR, 0.2, false),
            None
        );
    }
}
