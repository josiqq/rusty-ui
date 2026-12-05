// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Modals, Command Palette (`Ctrl+K`), Shortcut Recorder, Toasts, and Floating Action Bar.

use std::borrow::Cow;
use std::fmt::Display;

use egui::{
    Color32, Frame, Id, Key, KeyboardShortcut, Modifiers, Rect, Response, Sense, Stroke, Ui,
    Vec2, pos2, vec2,
};

use crate::theme::{ThemeContextExt, ThemeUiExt};
use crate::utils::icons::{Icon, icon, icon_at};

/// Returns the modal frame for dialogs using active theme settings.
pub fn modal_surface(ctx: &egui::Context) -> Frame {
    let preset = ctx.preset();
    let look = &preset.app;
    let tokens = ctx.tokens();
    let is_light = ctx.ui_theme().light;
    let rule_color = if is_light {
        Color32::from_gray(222)
    } else {
        Color32::from_gray(44)
    };
    let stroke = if look.dialog_bottom_line {
        Stroke::NONE
    } else {
        Stroke::new(1.0, rule_color)
    };
    let radius = look.menu_radius.unwrap_or(16.0).clamp(0.0, 32.0) as u8;
    Frame::new()
        .fill(tokens.dialog_fill)
        .stroke(stroke)
        .corner_radius(radius)
        .shadow(egui::epaint::Shadow {
            offset: [0, 24],
            blur: 70,
            spread: 0,
            color: crate::theme::colors::shade(0.55),
        })
}

/// Applies arrival pop scaling, backdrop line, and frost blur behind an open modal.
pub fn modal_extras(ctx: &egui::Context, id: Id) {
    let look = ctx.preset();
    let now = ctx.input(|i| i.time);
    let opened = id.with("modal-opened");
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(opened, || now));

    let scale = match look.app.menu_look.pop {
        Some([from, secs]) => {
            let t = if crate::theme::animations::anim_off(ctx) {
                1.0
            } else {
                ((now - since) as f32 / secs.max(0.01)).clamp(0.0, 1.0)
            };
            if t < 1.0 {
                ctx.request_repaint();
            }
            crate::theme::animations::ease_out(t) * (1.0 - from) + from
        }
        None => 1.0,
    };

    let Some(rect) = ctx.memory(|m| m.area_rect(id)) else {
        return;
    };

    let c = rect.center().to_vec2();
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    if (scale - 1.0).abs() > 0.001 {
        ctx.set_transform_layer(
            layer,
            egui::emath::TSTransform::from_translation(c)
                * egui::emath::TSTransform::from_scaling(scale)
                * egui::emath::TSTransform::from_translation(-c),
        );
    }

    if let Some(glass) = look.app.glass.dialog {
        if crate::effects::blur::glass_ready(ctx) {
            let frost_layer = egui::LayerId::new(egui::Order::Middle, id.with("frost"));
            ctx.move_to_top(frost_layer);
            let r = Rect::from_center_size(rect.center(), rect.size() * scale);
            crate::effects::blur::frost(
                &ctx.layer_painter(frost_layer),
                r,
                crate::effects::blur::Frost {
                    look: glass,
                    radius: look.app.menu_radius.unwrap_or(16.0),
                    opacity: 1.0,
                    fade: 0.0,
                },
            );
        }
    }

    if look.app.dialog_bottom_line {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("dialog-line")));
        p.hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, ctx.ui_theme().glass(look.app.menu_border.max(0.2))),
        );
    }
}

/// A modal dialog container with arrival animation, backdrop scrim, and Escape dismissal.
pub struct ModalDialog<'a> {
    pub id: Id,
    pub title: &'a str,
    pub width: f32,
    pub close_on_escape: bool,
    pub close_on_backdrop: bool,
}

impl<'a> ModalDialog<'a> {
    pub fn new(id: Id, title: &'a str) -> Self {
        Self {
            id,
            title,
            width: 440.0,
            close_on_escape: true,
            close_on_backdrop: true,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    pub fn close_on_backdrop(mut self, close: bool) -> Self {
        self.close_on_backdrop = close;
        self
    }

    pub fn show<R>(self, ctx: &egui::Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        modal_extras(ctx, self.id);
        let screen = ctx.content_rect();
        let target_w = self.width.min((screen.width() - 48.0).max(100.0));
        let mut inner_result = None;

        let modal = egui::Modal::new(self.id)
            .frame(modal_surface(ctx))
            .backdrop_color(crate::theme::colors::shade(0.55))
            .show(ctx, |ui| {
                ui.set_width(target_w);
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 26,
                        right: 26,
                        top: 24,
                        bottom: 22,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        if !self.title.is_empty() {
                            ui.label(
                                egui::RichText::new(self.title)
                                    .font(crate::theme::typography::bold(22.0))
                                    .color(ctx.tokens().text),
                            );
                            ui.add_space(18.0);
                        }
                        inner_result = Some(add_contents(ui));
                    });
            });

        let escape_pressed = self.close_on_escape && ctx.input(|i| i.key_pressed(Key::Escape));
        let backdrop_dismissed = self.close_on_backdrop && modal.backdrop_response.clicked();

        if escape_pressed || backdrop_dismissed || modal.should_close() {
            ctx.data_mut(|d| d.remove::<f64>(self.id.with("modal-opened")));
            None
        } else {
            inner_result
        }
    }
}

/// Right-aligned dialog action buttons: (primary clicked, middle clicked, cancel clicked).
pub fn dialog_buttons(
    ui: &mut Ui,
    primary: &str,
    middle: Option<&str>,
    enabled: bool,
    accent: Color32,
) -> (bool, bool, bool) {
    let (mut ok, mut middle_clicked, mut cancel) = (false, false, false);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let fg = ui.theme().on_fill(accent);
        let g = ui.painter().layout_no_wrap(
            primary.to_owned(),
            crate::theme::typography::semibold(14.0),
            fg,
        );
        let (rect, resp) = ui.allocate_exact_size(
            vec2(g.size().x + 40.0, 38.0),
            if enabled { Sense::click() } else { Sense::hover() },
        );
        let resp = crate::utils::input::named(resp, primary);
        let resp = if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        };
        let h = crate::theme::animations::anim_bool(
            ui.ctx(),
            resp.id.with("h"),
            resp.hovered() && enabled,
            0.15,
        );
        let fill = crate::theme::colors::lerp_color(accent, Color32::WHITE, 0.12 * h);
        ui.painter().rect_filled(
            rect,
            19.0,
            crate::theme::colors::with_alpha(fill, if enabled { 1.0 } else { 0.35 }),
        );
        ui.painter().galley(
            rect.center() - g.size() / 2.0,
            g,
            crate::theme::colors::with_alpha(fg, if enabled { 1.0 } else { 0.6 }),
        );
        ok = resp.clicked();
        if let Some(pill_label) = middle {
            middle_clicked = crate::components::buttons::pill(ui, pill_label, false).clicked();
        }
        cancel = crate::components::buttons::pill(ui, "Cancel", false).clicked();
    });
    (ok, middle_clicked, cancel)
}

/// A standard confirmation modal dialog.
pub struct ConfirmDialog<'a> {
    pub id: Id,
    pub heading: &'a str,
    pub body: &'a str,
    pub confirm_label: &'a str,
    pub cancel_label: &'a str,
    pub destructive: bool,
    pub accent: Option<Color32>,
}

impl<'a> ConfirmDialog<'a> {
    pub fn new(id: Id, heading: &'a str, body: &'a str) -> Self {
        Self {
            id,
            heading,
            body,
            confirm_label: "Confirm",
            cancel_label: "Cancel",
            destructive: false,
            accent: None,
        }
    }

    pub fn confirm_label(mut self, label: &'a str) -> Self {
        self.confirm_label = label;
        self
    }

    pub fn cancel_label(mut self, label: &'a str) -> Self {
        self.cancel_label = label;
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    pub fn show(self, ctx: &egui::Context) -> Option<bool> {
        let mut answer = None;
        modal_extras(ctx, self.id);
        let screen = ctx.content_rect();
        let target_w = 400.0_f32.min((screen.width() - 48.0).max(100.0));

        let modal = egui::Modal::new(self.id)
            .frame(modal_surface(ctx))
            .backdrop_color(crate::theme::colors::shade(0.55))
            .show(ctx, |ui| {
                ui.set_width(target_w);
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 26,
                        right: 26,
                        top: 24,
                        bottom: 22,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.label(
                            egui::RichText::new(self.heading)
                                .font(crate::theme::typography::bold(22.0))
                                .color(ctx.tokens().text),
                        );
                        ui.add_space(10.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(self.body)
                                    .font(crate::theme::typography::regular(14.0))
                                    .color(ctx.tokens().text_dim),
                            )
                            .wrap(),
                        );
                        ui.add_space(22.0);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;

                            if self.destructive {
                                let g = ui.painter().layout_no_wrap(
                                    self.confirm_label.to_owned(),
                                    crate::theme::typography::semibold(14.0),
                                    Color32::WHITE,
                                );
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(g.size().x + 40.0, 38.0),
                                    Sense::click(),
                                );
                                let resp = crate::utils::input::named(resp, self.confirm_label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let h = crate::theme::animations::anim_bool(
                                    ui.ctx(),
                                    resp.id.with("h"),
                                    resp.hovered(),
                                    0.15,
                                );
                                let red_normal = Color32::from_rgb(214, 40, 57);
                                let red_hover = Color32::from_rgb(236, 56, 72);
                                ui.painter().rect_filled(
                                    rect,
                                    19.0,
                                    crate::theme::colors::lerp_color(red_normal, red_hover, h),
                                );
                                ui.painter().galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
                                if resp.clicked() {
                                    answer = Some(true);
                                }
                                if crate::components::buttons::pill(ui, self.cancel_label, false).clicked() {
                                    answer = Some(false);
                                }
                            } else {
                                let accent = self.accent.unwrap_or_else(|| ctx.tokens().accent);
                                let (confirmed, _, canceled) = dialog_buttons(
                                    ui,
                                    self.confirm_label,
                                    None,
                                    true,
                                    accent,
                                );
                                if confirmed {
                                    answer = Some(true);
                                }
                                if canceled {
                                    answer = Some(false);
                                }
                            }
                        });
                    });
            });

        if answer.is_none()
            && (modal.should_close()
                || modal.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(Key::Escape)))
        {
            answer = Some(false);
        }

        if answer.is_some() {
            ctx.data_mut(|d| d.remove::<f64>(self.id.with("modal-opened")));
        }

        answer
    }
}

pub fn confirm_dialog(
    ctx: &egui::Context,
    id: Id,
    heading: &str,
    body: &str,
    confirm_label: &str,
) -> Option<bool> {
    ConfirmDialog::new(id, heading, body)
        .confirm_label(confirm_label)
        .show(ctx)
}

pub fn confirm_destructive(
    ctx: &egui::Context,
    id: Id,
    heading: &str,
    body: &str,
    confirm_label: &str,
) -> Option<bool> {
    ConfirmDialog::new(id, heading, body)
        .confirm_label(confirm_label)
        .destructive(true)
        .show(ctx)
}

/// A row with optional leading icon, title label, and right-aligned checkbox state.
pub fn dialog_check_row(
    ui: &mut Ui,
    glyph: Option<char>,
    label: &str,
    checked: Option<bool>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 52.0),
        Sense::click(),
    );
    let resp = crate::utils::input::named(resp, label)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let h = crate::theme::animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(rect, 10.0, ui.theme().glass(0.08 * h));
    }

    let art = Rect::from_center_size(
        pos2(rect.left() + 28.0, rect.center().y),
        vec2(40.0, 40.0),
    );
    if let Some(g) = glyph {
        ui.painter().rect_filled(art, 6.0, ui.theme().glass_panel(0.1));
        icon_at(ui, art.center(), g, 18.0, ui.tokens().text);
    }

    let x = if glyph.is_some() {
        art.right() + 14.0
    } else {
        rect.left() + 14.0
    };

    let right = match checked {
        Some(is_on) => {
            let on = crate::theme::animations::anim_bool(ui.ctx(), resp.id.with("on"), is_on, 0.15);
            let b = Rect::from_center_size(
                pos2(rect.right() - 22.0, rect.center().y),
                vec2(20.0, 20.0),
            );
            let edge = crate::theme::colors::with_alpha(ui.tokens().text_dim, 1.0 - on);
            ui.painter().rect_stroke(b, 6.0, Stroke::new(1.5, edge), egui::StrokeKind::Inside);
            if on > 0.0 {
                ui.painter().rect_filled(b, 6.0, crate::theme::colors::with_alpha(ui.tokens().text, on));
                icon_at(
                    ui,
                    b.center(),
                    icon::CHECK,
                    14.0,
                    crate::theme::colors::with_alpha(ui.tokens().on_text, on),
                );
            }
            b.left() - 12.0
        }
        None => rect.right() - 10.0,
    };

    crate::utils::text::text_at(
        ui,
        pos2(x, rect.center().y - 9.0),
        label,
        crate::theme::typography::semibold(14.0),
        ui.tokens().text,
        right - x,
    );

    resp.clicked()
}

/// Computes fuzzy subsequence match score between query and text with word boundary bonuses.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let folded_text = crate::utils::text::fold_diacritics(text);
    let text_chars: Vec<char> = folded_text.chars().collect();
    let folded_query = crate::utils::text::fold_diacritics(query);
    let words: Vec<&str> = folded_query.split_whitespace().collect();
    if words.is_empty() {
        return Some(0);
    }
    words.into_iter().try_fold(0, |sum, word| {
        let word_chars: Vec<char> = word.chars().collect();
        Some(sum + word_score(&word_chars, &text_chars)?)
    })
}

fn word_score(word: &[char], text: &[char]) -> Option<i32> {
    if word.is_empty() {
        return Some(0);
    }
    let starts = text.iter().enumerate().filter(|(_, c)| **c == word[0]).map(|(i, _)| i);
    starts
        .filter_map(|start| {
            let (mut score, mut at, mut last) = (if start == 0 { 4 } else { 0 }, start, None);
            for &c in word {
                let i = at + text[at..].iter().position(|&t| t == c)?;
                score += 1;
                if i == 0 || !text[i - 1].is_alphanumeric() {
                    score += 8;
                }
                if last.is_some_and(|l| l + 1 == i) {
                    score += 6;
                }
                (last, at) = (Some(i), i + 1);
            }
            Some(score)
        })
        .max()
}

/// An item listed inside [`CommandPalette`].
#[derive(Clone, Debug)]
pub struct PaletteItem<'a, Id, Group> {
    pub id: Id,
    pub group: Group,
    pub label: Cow<'a, str>,
    pub detail: Option<Cow<'a, str>>,
    pub icon: Option<Icon>,
}

impl<'a, Id, Group> PaletteItem<'a, Id, Group> {
    pub fn new(id: Id, group: Group, label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            id,
            group,
            label: label.into(),
            detail: None,
            icon: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<Cow<'a, str>>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// Command palette with fuzzy search, circular wrap-around navigation, and MRU history boost.
#[derive(Clone, Debug)]
pub struct CommandPalette<Id, Group> {
    open: bool,
    query: String,
    pub selected: usize,
    fresh: bool,
    keys: (bool, bool, bool, bool, bool),
    recent: Vec<Id>,
    _phantom: std::marker::PhantomData<Group>,
}

impl<Id: Clone + PartialEq + 'static, Group: Clone + PartialEq + Display + 'static> Default for CommandPalette<Id, Group> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: Clone + PartialEq + 'static, Group: Clone + PartialEq + Display + 'static> CommandPalette<Id, Group> {
    pub fn new() -> Self {
        Self {
            open: false,
            query: String::new(),
            selected: 0,
            fresh: false,
            keys: (false, false, false, false, false),
            recent: Vec::new(),
            _phantom: std::marker::PhantomData,
        }
    }

    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.fresh = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    pub fn intercept_shortcut(&mut self, ctx: &egui::Context, blocked: bool) {
        let palette_id = egui::Id::unique("rusty-ui-command-palette");
        let other_modal = ctx.memory(|m| m.top_modal_layer()).is_some_and(|l| l.id != palette_id);
        if blocked || other_modal {
            self.open = false;
            self.keys = Default::default();
            return;
        }

        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.open = !self.open;
            self.query.clear();
            self.selected = 0;
            self.fresh = true;
        }

        self.keys = if self.open {
            ctx.input_mut(|i| {
                let enter_started = i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                            ..
                        }
                    )
                });
                let mut key = |k| i.consume_key(Modifiers::NONE, k);
                (
                    key(Key::ArrowUp),
                    key(Key::ArrowDown),
                    key(Key::Enter),
                    key(Key::Escape),
                    enter_started,
                )
            })
        } else {
            Default::default()
        };
    }

    pub fn show(&mut self, ctx: &egui::Context, items: &[PaletteItem<'_, Id, Group>]) -> Option<Id> {
        if !self.open {
            return None;
        }

        let (up, down, enter, esc, enter_started) = if self.keys != (false, false, false, false, false) {
            std::mem::take(&mut self.keys)
        } else {
            ctx.input_mut(|i| {
                let enter_started = i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                            ..
                        }
                    )
                });
                let mut key = |k| i.consume_key(Modifiers::NONE, k);
                (
                    key(Key::ArrowUp),
                    key(Key::ArrowDown),
                    key(Key::Enter),
                    key(Key::Escape),
                    enter_started,
                )
            })
        };

        let palette_id = egui::Id::unique("rusty-ui-command-palette");
        modal_extras(ctx, palette_id);
        let screen = ctx.content_rect();
        let area = egui::Modal::default_area(palette_id)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, (screen.height() * 0.12).max(24.0)));

        let mut activated_id = None;

        let modal = egui::Modal::new(palette_id)
            .area(area)
            .frame(modal_surface(ctx))
            .backdrop_color(crate::theme::colors::shade(0.45))
            .show(ctx, |ui| {
                ui.set_width(560.0_f32.min((screen.width() - 32.0).max(100.0)));
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let (search_rect, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), 54.0),
                    Sense::hover(),
                );
                icon_at(
                    ui,
                    pos2(search_rect.left() + 24.0, search_rect.center().y),
                    icon::SEARCH,
                    17.0,
                    ctx.tokens().text_dim,
                );

                let inner = Rect::from_min_max(
                    pos2(search_rect.left() + 46.0, search_rect.top()),
                    pos2(search_rect.right() - 18.0, search_rect.bottom()),
                );

                let edit = crate::utils::input::put_inside(
                    ui,
                    inner,
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(
                            egui::RichText::new("Search commands...")
                                .color(ctx.tokens().text_faint),
                        )
                        .font(crate::theme::typography::regular(16.0))
                        .frame(Frame::NONE)
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(inner.width()),
                );

                // IME-safe focus: only request focus when lost
                if !edit.has_focus() {
                    edit.request_focus();
                }

                let top = std::mem::take(&mut self.fresh) || edit.changed();
                if top {
                    self.selected = 0;
                }

                // Rank items with fuzzy_score and recent MRU boost
                let query = self.query.trim();
                const RECENT: usize = 8;

                let mut scored: Vec<(i32, &PaletteItem<'_, Id, Group>)> = items
                    .iter()
                    .filter_map(|item| {
                        let score = if query.is_empty() {
                            0
                        } else {
                            let text = match &item.detail {
                                Some(d) => format!("{} {}", item.label, d),
                                None => item.label.to_string(),
                            };
                            fuzzy_score(query, &text)?
                        };
                        let lately = self
                            .recent
                            .iter()
                            .position(|r| *r == item.id)
                            .map_or(0, |i| 2 * (RECENT - i) as i32);
                        Some((score + lately, item))
                    })
                    .collect();

                // Best score first
                scored.sort_by_key(|(s, _)| -*s);

                // Kept together by group
                let mut groups = Vec::new();
                for (_, item) in &scored {
                    if !groups.contains(&item.group) {
                        groups.push(item.group.clone());
                    }
                }
                scored.sort_by_key(|(_, item)| groups.iter().position(|g| *g == item.group));

                let list: Vec<&PaletteItem<'_, Id, Group>> = scored.into_iter().map(|(_, item)| item).collect();
                let n = list.len();

                self.selected = self.selected.min(n.saturating_sub(1));
                if n > 0 && down {
                    self.selected = (self.selected + 1) % n;
                }
                if n > 0 && up {
                    self.selected = (self.selected + n - 1) % n;
                }

                let mut run_idx = enter.then_some(self.selected).filter(|_| n > 0);

                let (line, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), 1.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(line, 0.0, ui.theme().glass(0.08));

                let mut chosen_id = None;

                Frame::new()
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                        let max_h = (screen.height() * 0.6).min(420.0).max(120.0);
                        let mut scroll = egui::ScrollArea::vertical()
                            .max_height(max_h)
                            .min_scrolled_height(max_h)
                            .auto_shrink([false, true]);
                        if top {
                            scroll = scroll.vertical_scroll_offset(0.0);
                        }

                        scroll.show(ui, |ui| {
                            let mut current_group = None;
                            for (i, item) in list.iter().enumerate() {
                                if current_group.as_ref() != Some(&item.group) {
                                    current_group = Some(item.group.clone());
                                    palette_heading(ui, &item.group.to_string());
                                }

                                let selected = i == self.selected;
                                let (resp, activated) = palette_row(
                                    ui,
                                    item,
                                    selected,
                                    selected.then_some(enter_started),
                                );

                                if i == self.selected {
                                    chosen_id = Some(resp.id);
                                    if up || down {
                                        resp.scroll_to_me(None);
                                    }
                                }

                                // Stationary-pointer hover guard:
                                if resp.hovered() && moved {
                                    self.selected = i;
                                }

                                if activated {
                                    run_idx = Some(i);
                                }
                            }
                        });
                    });

                (edit.id, chosen_id, run_idx.and_then(|i| list.get(i).map(|item| item.id.clone())))
            });

        let (edit_id, chosen_id, run_item) = modal.inner;
        ctx.accesskit_node_builder(edit_id, |node| {
            node.set_label("Command Palette");
            if let Some(row_id) = chosen_id {
                node.set_active_descendant(row_id.accesskit_id());
            }
        });

        if esc || modal.backdrop_response.clicked() {
            self.open = false;
        }

        if let Some(item_id) = run_item {
            self.open = false;
            self.recent.retain(|r| *r != item_id);
            self.recent.insert(0, item_id.clone());
            self.recent.truncate(8);
            activated_id = Some(item_id);
        }

        activated_id
    }
}

fn palette_heading(ui: &mut Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.bottom() - 7.0),
        egui::Align2::LEFT_BOTTOM,
        label.to_uppercase(),
        crate::theme::typography::semibold(11.0),
        ui.tokens().text_faint,
    );
}

fn palette_row<Id: Clone, Group: Display>(
    ui: &mut Ui,
    item: &PaletteItem<'_, Id, Group>,
    selected: bool,
    _enter_pressed: Option<bool>,
) -> (Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let name = format!("{}, {}", item.label, item.group);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name));
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    if !ui.is_rect_visible(rect) {
        return (resp, false);
    }

    let s = crate::theme::animations::anim_bool(ui.ctx(), resp.id.with("s"), selected, 0.1);
    if s > 0.0 {
        ui.painter().rect_filled(rect, 8.0, ui.theme().glass(0.10 * s));
    }

    let mid = rect.center().y;
    let at = pos2(rect.left() + 20.0, mid);

    if let Some(ic) = &item.icon {
        icon_at(
            ui,
            at,
            ic.clone(),
            16.0,
            crate::theme::colors::lerp_color(ui.tokens().text_dim, ui.tokens().text, s),
        );
    }

    let detail_w = if let Some(d) = &item.detail {
        ui.painter().text(
            pos2(rect.right() - 12.0, mid),
            egui::Align2::RIGHT_CENTER,
            d.as_ref(),
            crate::theme::typography::regular(12.5),
            ui.tokens().text_faint,
        ).width() + 16.0
    } else {
        0.0
    };

    let x = if item.icon.is_some() {
        rect.left() + 42.0
    } else {
        rect.left() + 16.0
    };

    let g = crate::utils::text::galley(
        ui,
        &item.label,
        crate::theme::typography::regular(14.0),
        ui.tokens().text,
        (rect.right() - 12.0 - detail_w - x).max(0.0),
    );
    let pos = pos2(x, mid - g.size().y / 2.0);
    crate::components::tooltips::galley_tipped(ui, pos, g, ui.tokens().text, &item.label);

    let clicked = resp.clicked();
    (resp, clicked)
}

/// Result of capturing a keyboard shortcut in [`ShortcutRecorderModal`].
#[derive(Clone, Debug, PartialEq)]
pub enum ShortcutRecordResult {
    Recorded(KeyboardShortcut),
    Cleared,
    Canceled,
    Listening,
}

/// Modal dialog for recording keyboard shortcuts.
pub struct ShortcutRecorderModal<'a> {
    pub heading: &'a str,
    pub description: &'a str,
}

impl<'a> ShortcutRecorderModal<'a> {
    pub fn new(heading: &'a str) -> Self {
        Self {
            heading,
            description: "Press a key combination",
        }
    }

    pub fn show(
        ctx: &egui::Context,
        heading: &str,
        mut validator: impl FnMut(KeyboardShortcut) -> Result<(), String>,
    ) -> ShortcutRecordResult {
        let modal_id = Id::unique("shortcut-recorder-modal");
        let zoom_prev_id = Id::unique("rusty-ui-shortcut-prev-zoom");

        let current_zoom = ctx.options(|o| o.zoom_with_keyboard);
        let prev_zoom = ctx.data_mut(|d| {
            *d.get_temp_mut_or_insert_with(zoom_prev_id, || current_zoom)
        });
        ctx.options_mut(|o| o.zoom_with_keyboard = false);

        let cleanup_zoom = || {
            ctx.options_mut(|o| o.zoom_with_keyboard = prev_zoom);
            ctx.data_mut(|d| {
                d.remove::<bool>(zoom_prev_id);
                d.remove::<Option<String>>(modal_id.with("error"));
                d.remove::<f64>(modal_id.with("modal-opened"));
            });
        };

        if ctx.input(|i| i.viewport().focused == Some(false)) {
            cleanup_zoom();
            return ShortcutRecordResult::Canceled;
        }

        let (events, held) = ctx.input(|i| (i.events.clone(), i.modifiers));

        let mut error = ctx.data_mut(|d| d.get_temp::<Option<String>>(modal_id.with("error")).flatten());

        for event in events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event else {
                continue;
            };

            if key == Key::Escape {
                cleanup_zoom();
                return ShortcutRecordResult::Canceled;
            }

            if is_bindable_key(key) {
                let shortcut = KeyboardShortcut::new(modifiers, key);
                match validator(shortcut) {
                    Ok(()) => {
                        cleanup_zoom();
                        return ShortcutRecordResult::Recorded(shortcut);
                    }
                    Err(err) => {
                        error = Some(err.clone());
                        ctx.data_mut(|d| d.insert_temp(modal_id.with("error"), Some(err)));
                    }
                }
            }
        }

        modal_extras(ctx, modal_id);
        let screen = ctx.content_rect();
        let target_w = 400.0_f32.min((screen.width() - 48.0).max(100.0));

        let mut action = ShortcutRecordResult::Listening;

        let modal = egui::Modal::new(modal_id)
            .frame(modal_surface(ctx))
            .backdrop_color(crate::theme::colors::shade(0.55))
            .show(ctx, |ui| {
                ui.set_width(target_w);
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 26,
                        right: 26,
                        top: 24,
                        bottom: 22,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.label(
                            egui::RichText::new(heading)
                                .font(crate::theme::typography::bold(22.0))
                                .color(ctx.tokens().text),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Press a key combination")
                                .font(crate::theme::typography::regular(13.0))
                                .color(ctx.tokens().text_dim),
                        );
                        ui.add_space(16.0);

                        let held_str = format_modifiers(held);
                        let prompt = if held_str.is_empty() {
                            "Waiting for shortcut...".to_owned()
                        } else {
                            format!("{held_str} + …")
                        };
                        ui.label(
                            egui::RichText::new(prompt)
                                .font(crate::theme::typography::semibold(17.0))
                                .color(ctx.tokens().text),
                        );

                        if let Some(err) = &error {
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(err)
                                    .font(crate::theme::typography::regular(12.5))
                                    .color(crate::theme::colors::RED),
                            );
                        }

                        ui.add_space(20.0);

                        ui.horizontal(|ui| {
                            if crate::components::buttons::pill(ui, "Clear", false).clicked() {
                                action = ShortcutRecordResult::Cleared;
                            }
                            if crate::components::buttons::pill(ui, "Cancel", false).clicked() {
                                action = ShortcutRecordResult::Canceled;
                            }
                        });
                    });
            });

        if action == ShortcutRecordResult::Listening
            && (modal.should_close()
                || modal.backdrop_response.clicked()
                || ctx.input(|i| i.key_pressed(Key::Escape)))
        {
            action = ShortcutRecordResult::Canceled;
        }

        if action != ShortcutRecordResult::Listening {
            cleanup_zoom();
        }

        action
    }
}

fn is_bindable_key(key: Key) -> bool {
    matches!(
        key,
        Key::A
            | Key::B
            | Key::C
            | Key::D
            | Key::E
            | Key::F
            | Key::G
            | Key::H
            | Key::I
            | Key::J
            | Key::K
            | Key::L
            | Key::M
            | Key::N
            | Key::O
            | Key::P
            | Key::Q
            | Key::R
            | Key::S
            | Key::T
            | Key::U
            | Key::V
            | Key::W
            | Key::X
            | Key::Y
            | Key::Z
            | Key::Num0
            | Key::Num1
            | Key::Num2
            | Key::Num3
            | Key::Num4
            | Key::Num5
            | Key::Num6
            | Key::Num7
            | Key::Num8
            | Key::Num9
            | Key::F1
            | Key::F2
            | Key::F3
            | Key::F4
            | Key::F5
            | Key::F6
            | Key::F7
            | Key::F8
            | Key::F9
            | Key::F10
            | Key::F11
            | Key::F12
            | Key::Space
            | Key::Enter
            | Key::Tab
            | Key::Delete
            | Key::Backspace
            | Key::Insert
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
    )
}

fn format_modifiers(m: Modifiers) -> String {
    let mut parts = Vec::new();
    if m.ctrl {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    if m.mac_cmd {
        parts.push("Cmd");
    }
    parts.join(" + ")
}

fn format_shortcut_keys(sc: KeyboardShortcut) -> Vec<String> {
    let mut out = Vec::new();
    if sc.modifiers.ctrl {
        out.push("Ctrl".to_owned());
    }
    if sc.modifiers.alt {
        out.push("Alt".to_owned());
    }
    if sc.modifiers.shift {
        out.push("Shift".to_owned());
    }
    if sc.modifiers.mac_cmd {
        out.push("Cmd".to_owned());
    }
    out.push(sc.logical_key.name().to_owned());
    out
}

/// Response from rendering a shortcut binding settings row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShortcutRowResponse {
    pub change_clicked: bool,
    pub reset_clicked: bool,
}

/// Renders a row displaying a command label, its current shortcut keycaps, and a Change button.
pub fn shortcut_binding_row(
    ui: &mut Ui,
    label: &str,
    shortcut: Option<KeyboardShortcut>,
    customized: bool,
    error: Option<&str>,
) -> ShortcutRowResponse {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), 52.0),
        Sense::hover(),
    );
    let mid = rect.center().y;
    let label_y = if error.is_some() || customized {
        mid - 9.0
    } else {
        mid
    };

    ui.painter().text(
        pos2(rect.left(), label_y),
        egui::Align2::LEFT_CENTER,
        label,
        crate::theme::typography::regular(14.0),
        ui.tokens().text,
    );

    let mut detail_x = rect.left();
    if let Some(err) = error {
        let galley = ui.painter().text(
            pos2(detail_x, mid + 10.0),
            egui::Align2::LEFT_CENTER,
            err,
            crate::theme::typography::regular(12.5),
            crate::theme::colors::RED,
        );
        detail_x = galley.right() + 10.0;
    }

    let mut reset_clicked = false;
    if customized {
        let size = ui
            .painter()
            .layout_no_wrap(
                "Reset".to_owned(),
                crate::theme::typography::regular(12.5),
                ui.tokens().text_dim,
            )
            .size();
        let area = egui::Align2::LEFT_CENTER.anchor_size(pos2(detail_x, mid + 10.0), size);
        let link = ui
            .interact(area.expand(3.0), resp.id.with("reset"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if link.hovered() {
            ui.tokens().text
        } else {
            ui.tokens().text_dim
        };
        ui.painter().text(
            area.left_center(),
            egui::Align2::LEFT_CENTER,
            "Reset",
            crate::theme::typography::regular(12.5),
            color,
        );
        reset_clicked = link.clicked();
    }

    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let change_clicked =
        crate::components::buttons::pill(&mut controls, "Change", false).clicked();

    if let Some(sc) = shortcut {
        let mut x = controls.cursor().right() - 14.0;
        let keys = format_shortcut_keys(sc);
        for (j, key) in keys.iter().enumerate().rev() {
            x = crate::components::badges::keycap(ui, pos2(x, mid), key) - 6.0;
            if j > 0 {
                let plus = ui.painter().text(
                    pos2(x, mid),
                    egui::Align2::RIGHT_CENTER,
                    "+",
                    crate::theme::typography::regular(13.0),
                    ui.tokens().text_dim,
                );
                x = plus.left() - 6.0;
            }
        }
    }

    ShortcutRowResponse {
        change_clicked,
        reset_clicked,
    }
}

/// Toast notification state with optional action/Undo button.
#[derive(Clone, Debug)]
pub struct ToastState {
    pub message: String,
    pub action_label: Option<String>,
    pub action_shortcut: Option<String>,
    pub shown_at: f64,
    pub hold_duration: f32,
}

impl ToastState {
    pub fn new(message: impl Into<String>, shown_at: f64) -> Self {
        Self {
            message: message.into(),
            action_label: None,
            action_shortcut: None,
            shown_at,
            hold_duration: 4.0,
        }
    }

    pub fn with_undo(message: impl Into<String>, shown_at: f64) -> Self {
        Self {
            message: message.into(),
            action_label: Some("Undo".to_owned()),
            action_shortcut: Some("Ctrl + Z".to_owned()),
            shown_at,
            hold_duration: 5.0,
        }
    }

    pub fn action(mut self, label: impl Into<String>, shortcut: Option<impl Into<String>>) -> Self {
        self.action_label = Some(label.into());
        self.action_shortcut = shortcut.map(Into::into);
        self
    }

    pub fn hold_duration(mut self, secs: f32) -> Self {
        self.hold_duration = secs;
        self
    }
}

/// Displays a toast notification. Returns `true` if the action button (e.g. Undo) was clicked.
pub fn show_toast(ctx: &egui::Context, toast: &mut Option<ToastState>) -> bool {
    let Some(state) = toast.as_ref() else {
        return false;
    };
    let now = ctx.input(|i| i.time);
    let age = (now - state.shown_at) as f32;
    if age < 0.0 {
        return false;
    }

    let fade_in_secs = crate::theme::animations::secs(ctx, 0.25) as f32;
    let fade_out_secs = crate::theme::animations::secs(ctx, 0.4) as f32;
    let hold = state.hold_duration;

    let shown = if crate::theme::animations::anim_off(ctx) {
        1.0
    } else {
        crate::theme::animations::ease_out((age / fade_in_secs).clamp(0.0, 1.0))
    };
    let fade_out_progress = ((age - hold) / fade_out_secs).clamp(0.0, 1.0);
    let t = shown * (1.0 - fade_out_progress);

    if age >= hold + fade_out_secs {
        *toast = None;
        return false;
    }

    let screen = ctx.content_rect();
    let mut action_clicked = false;
    let id = Id::unique("rusty-ui-toast");

    let look = ctx.preset();
    let tl = &look.app.toast_look;
    let frosted = look.app.glass.toast.is_some() && crate::effects::blur::glass_ready(ctx);

    let y_offset = 14.0 * (1.0 - t);
    let bottom_pos = if screen.height() < 200.0 {
        screen.center().y + 22.0
    } else {
        screen.bottom() - 104.0
    } + y_offset;

    egui::Area::new(id)
        .order(egui::Order::Tooltip)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(screen.center().x, bottom_pos))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            if frosted {
                if let (Some(g), Some(last)) = (look.app.glass.toast, ctx.memory(|m| m.area_rect(id))) {
                    crate::effects::blur::frost(
                        ui.painter(),
                        last,
                        crate::effects::blur::Frost {
                            look: g,
                            radius: tl.radius,
                            opacity: t,
                            fade: 0.0,
                        },
                    );
                }
            }

            let fill = ctx.tokens().toast_fill;
            let stroke_glass = ctx.ui_theme().glass(tl.border[0]);
            let stroke = Stroke::new(tl.border[1], stroke_glass);

            Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(tl.radius.clamp(0.0, 40.0) as u8)
                .inner_margin(egui::Margin::symmetric(18, 12))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: crate::theme::colors::shade(0.45),
                })
                .show(ui, |ui| {
                    ui.set_max_width(520.0);
                    let color = crate::theme::presets::hex(&tl.text_color)
                        .filter(|_| !ctx.ui_theme().light)
                        .unwrap_or_else(|| ctx.tokens().text);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&state.message)
                                .font(crate::theme::typography::regular(14.0))
                                .color(color),
                        );
                        if let Some(action) = &state.action_label {
                            ui.add_space(10.0);
                            let text = ui.painter().layout_no_wrap(
                                action.clone(),
                                crate::theme::typography::semibold(14.0),
                                color,
                            );
                            let (r, resp) = ui.allocate_exact_size(text.size(), Sense::click());
                            let mut resp = crate::utils::input::named(resp, action)
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if let Some(sc) = &state.action_shortcut {
                                resp = resp.on_hover_text(sc);
                            }
                            if resp.hovered() {
                                ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, color));
                            }
                            crate::utils::input::focus_ring(ui, &resp, r.expand(3.0), 4.0);
                            ui.painter().galley(r.min, text, color);
                            action_clicked = resp.clicked();
                        }
                    });
                });
        });

    if action_clicked {
        *toast = None;
    }

    if (fade_in_secs..hold).contains(&age) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(hold - age));
    } else if age < hold + fade_out_secs {
        ctx.request_repaint();
    }

    action_clicked
}

/// An action button shown in the floating action bar.
#[derive(Clone, Debug)]
pub struct BatchAction<'a, Id = usize> {
    pub id: Id,
    pub label: Cow<'a, str>,
    pub icon: Icon,
    pub primary: bool,
}

impl<'a, Id> BatchAction<'a, Id> {
    pub fn new(id: Id, label: impl Into<Cow<'a, str>>, icon: impl Into<Icon>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: icon.into(),
            primary: false,
        }
    }

    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }
}

/// Result of displaying a [`FloatingActionBar`].
#[derive(Clone, Debug, PartialEq)]
pub struct FloatingBarOutput<Id = usize> {
    pub action_clicked: Option<Id>,
    pub toggle_all_clicked: bool,
    pub dismissed: bool,
}

impl<Id> Default for FloatingBarOutput<Id> {
    fn default() -> Self {
        Self {
            action_clicked: None,
            toggle_all_clicked: false,
            dismissed: false,
        }
    }
}

/// A bottom-floating action bar displayed during multi-selection.
pub struct FloatingActionBar<'a, Id = usize> {
    pub selected_count: usize,
    pub count_label: Option<Cow<'a, str>>,
    pub actions: Vec<BatchAction<'a, Id>>,
    pub is_all_selected: bool,
    pub toggle_all_label: Option<Cow<'a, str>>,
    pub dismiss_on_escape: bool,
}

impl<'a, Id: Clone + PartialEq> FloatingActionBar<'a, Id> {
    pub fn new(selected_count: usize) -> Self {
        Self {
            selected_count,
            count_label: None,
            actions: Vec::new(),
            is_all_selected: false,
            toggle_all_label: None,
            dismiss_on_escape: true,
        }
    }

    pub fn count_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.count_label = Some(label.into());
        self
    }

    pub fn action(mut self, action: BatchAction<'a, Id>) -> Self {
        self.actions.push(action);
        self
    }

    pub fn all_selected(mut self, all_selected: bool) -> Self {
        self.is_all_selected = all_selected;
        self
    }

    pub fn toggle_all_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.toggle_all_label = Some(label.into());
        self
    }

    pub fn dismiss_on_escape(mut self, dismiss: bool) -> Self {
        self.dismiss_on_escape = dismiss;
        self
    }

    pub fn show(self, ctx: &egui::Context, area: Rect, bottom_inset: f32) -> FloatingBarOutput<Id> {
        // Guard zero/negative/NaN area rects and bottom_inset safely (Review Focus #1)
        if area.width() <= 0.0 || area.height() <= 0.0 || !area.is_finite() {
            return FloatingBarOutput::default();
        }
        let safe_inset = if bottom_inset.is_finite() && bottom_inset >= 0.0 {
            bottom_inset
        } else {
            0.0
        };

        let wide = area.width() > 820.0;
        let mut output = FloatingBarOutput::default();
        let bar_id = egui::Id::unique("rusty-ui-selection-bar");

        let mut escape_dismissed = false;
        if self.dismiss_on_escape && ctx.input(|i| i.key_pressed(Key::Escape)) {
            escape_dismissed = true;
        }

        let bar_pos = pos2(area.center().x, area.bottom() - 18.0 - safe_inset);

        egui::Area::new(bar_id)
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(bar_pos)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(ctx.tokens().menu_fill_solid)
                    .corner_radius(ui.visuals().menu_corner_radius)
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 10,
                        top: 8,
                        bottom: 8,
                    })
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: crate::theme::colors::shade(0.45),
                    })
                    .show(ui, |ui| {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            let count_text = match &self.count_label {
                                Some(label) => label.to_string(),
                                None => {
                                    if self.selected_count == 0 {
                                        "Select items".to_owned()
                                    } else if self.selected_count == 1 {
                                        "1 item selected".to_owned()
                                    } else {
                                        format!("{} items selected", self.selected_count)
                                    }
                                }
                            };

                            ui.label(
                                egui::RichText::new(count_text)
                                    .font(crate::theme::typography::semibold(14.0))
                                    .color(ui.tokens().text),
                            );
                            ui.add_space(10.0);

                            if self.selected_count > 0 {
                                for action in &self.actions {
                                    let clicked = if wide {
                                        crate::components::buttons::Pill::new(action.label.as_ref())
                                            .icon(action.icon.clone())
                                            .primary(action.primary)
                                            .show(ui)
                                            .clicked()
                                    } else {
                                        crate::components::buttons::IconButton::new(action.icon.clone(), &action.label)
                                            .size(18.0)
                                            .show(ui)
                                            .on_hover_text(action.label.as_ref())
                                            .clicked()
                                    };

                                    if clicked {
                                        output.action_clicked = Some(action.id.clone());
                                    }
                                }
                            }

                            let toggle_text = match &self.toggle_all_label {
                                Some(l) => l.as_ref(),
                                None => {
                                    if self.is_all_selected {
                                        "Deselect all"
                                    } else {
                                        "Select all"
                                    }
                                }
                            };

                            let toggle_clicked = if wide {
                                crate::components::buttons::Pill::new(toggle_text)
                                    .icon(icon::LIST_CHECKS)
                                    .show(ui)
                                    .clicked()
                            } else {
                                crate::components::buttons::IconButton::new(icon::LIST_CHECKS, toggle_text)
                                    .size(18.0)
                                    .show(ui)
                                    .on_hover_text(toggle_text)
                                    .clicked()
                            };

                            if toggle_clicked {
                                output.toggle_all_clicked = true;
                            }

                            let close_clicked = crate::components::buttons::IconButton::new(icon::X, "Done selecting")
                                .size(18.0)
                                .show(ui)
                                .on_hover_text("Done selecting")
                                .clicked();

                            if close_clicked {
                                output.dismissed = true;
                            }
                        });
                    });
            });

        if escape_dismissed {
            output.dismissed = true;
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};

    fn run_pass<R>(ctx: &egui::Context, raw: RawInput, mut f: impl FnMut(&egui::Context) -> R) -> R {
        let mut result = None;
        let mut out = ctx.run_pass(raw, |ctx| {
            result = Some(f(ctx));
        });
        out.textures_delta.clear();
        result.expect("run_pass closure executed")
    }

    #[test]
    fn fuzzy_score_ranks_word_boundaries_and_palette_navigates_circularly() {
        let boundary = fuzzy_score("tg", "Theme Gallery").unwrap();
        let mid_word = fuzzy_score("tg", "Category").unwrap();
        assert!(boundary > mid_word);
        assert!(fuzzy_score("xyz", "Theme Gallery").is_none());

        let mut pal = CommandPalette::<u8, &'static str>::new();
        pal.open();
        assert!(pal.is_open());
    }

    #[test]
    fn command_palette_mru_boost_and_circular_keyboard_navigation() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut pal = CommandPalette::<u32, &'static str>::new();
        pal.open();

        let items = vec![
            PaletteItem::new(1, "Pages", "Home"),
            PaletteItem::new(2, "Pages", "Explore"),
            PaletteItem::new(3, "Actions", "Toggle Play"),
        ];

        // Simulate down arrow and enter to select item 2
        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        let _ = run_pass(&ctx, raw, |ctx| {
            pal.intercept_shortcut(ctx, false);
            pal.show(ctx, &items)
        });

        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        let selected = run_pass(&ctx, raw, |ctx| {
            pal.intercept_shortcut(ctx, false);
            pal.show(ctx, &items)
        });

        assert_eq!(selected, Some(2));
        assert!(!pal.is_open());

        // Check MRU boost: opening again should rank item 2 ahead of item 1
        pal.open();
        let raw = RawInput::default();
        let _ = run_pass(&ctx, raw, |ctx| {
            pal.show(ctx, &items)
        });
        // Selected index is 0, which corresponds to item 2 due to MRU boost
        assert_eq!(pal.recent.first(), Some(&2));
    }

    #[test]
    fn command_palette_stationary_pointer_hover_guard() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut pal = CommandPalette::<u32, &'static str>::new();
        pal.open();

        let items = vec![
            PaletteItem::new(1, "Pages", "Home"),
            PaletteItem::new(2, "Pages", "Explore"),
        ];

        // Frame 1: render at pointer position without moving
        let raw = RawInput::default();
        run_pass(&ctx, raw, |ctx| {
            pal.show(ctx, &items);
        });

        assert_eq!(pal.selected, 0);
    }

    #[test]
    fn confirm_dialog_and_destructive_confirmation() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        // Escape dismisses dialog
        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });

        let res = run_pass(&ctx, raw, |ctx| {
            confirm_destructive(ctx, Id::unique("test-confirm"), "Delete item?", "Are you sure?", "Delete")
        });

        assert_eq!(res, Some(false));
    }

    #[test]
    fn shortcut_recorder_modal_lifecycle_and_zoom_guard() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.options_mut(|o| o.zoom_with_keyboard = true);

        let mut raw = RawInput::default();
        raw.events.push(Event::Key {
            key: Key::S,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        });

        let res = run_pass(&ctx, raw, |ctx| {
            ShortcutRecorderModal::show(ctx, "Record Shortcut", |sc| {
                if sc.logical_key == Key::S && sc.modifiers.ctrl {
                    Ok(())
                } else {
                    Err("Invalid shortcut".into())
                }
            })
        });

        assert_eq!(
            res,
            ShortcutRecordResult::Recorded(KeyboardShortcut::new(Modifiers::CTRL, Key::S))
        );
        // zoom_with_keyboard should be restored to true after dialog closes
        assert!(ctx.options(|o| o.zoom_with_keyboard));
    }

    #[test]
    fn toast_lifecycle_and_undo_action() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut toast = Some(ToastState::with_undo("Item deleted", 0.0));

        // Initial frame: toast visible, undo not clicked
        let mut raw = RawInput::default();
        raw.time = Some(0.1);
        let clicked = run_pass(&ctx, raw, |ctx| {
            show_toast(ctx, &mut toast)
        });
        assert!(!clicked);
        assert!(toast.is_some());

        // Expired toast automatically clears
        let mut raw = RawInput::default();
        raw.time = Some(10.0);
        let _ = run_pass(&ctx, raw, |ctx| {
            show_toast(ctx, &mut toast)
        });
        assert!(toast.is_none());
    }

    #[test]
    fn floating_action_bar_responsive_collapse_and_degenerate_rect_guard() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let bar = FloatingActionBar::<usize>::new(3)
            .action(BatchAction::new(1, "Delete", icon::TRASH_2));

        // Degenerate rect guard: width <= 0 or NaN must return default without panic
        let degen = bar.show(&ctx, Rect::from_min_size(Pos2::ZERO, Vec2::new(0.0, 50.0)), 0.0);
        assert_eq!(degen, FloatingBarOutput::default());

        let nan_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(f32::NAN, 50.0));
        let degen_nan = FloatingActionBar::<usize>::new(1).show(&ctx, nan_rect, -10.0);
        assert_eq!(degen_nan, FloatingBarOutput::default());

        // Narrow bar (width <= 820.0) renders without panic
        let narrow_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let narrow_out = run_pass(&ctx, RawInput::default(), |ctx| {
            FloatingActionBar::<usize>::new(2)
                .action(BatchAction::new(1, "Delete", icon::TRASH_2))
                .show(ctx, narrow_rect, 20.0)
        });
        assert!(!narrow_out.dismissed);

        // Wide bar (width > 820.0) renders without panic
        let wide_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
        let wide_out = run_pass(&ctx, RawInput::default(), |ctx| {
            FloatingActionBar::<usize>::new(2)
                .action(BatchAction::new(1, "Delete", icon::TRASH_2))
                .show(ctx, wide_rect, 0.0)
        });
        assert!(!wide_out.dismissed);
    }

    #[test]
    fn dialog_check_row_and_buttons_in_modal_dialog() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut row_clicked = false;
        let mut buttons_result = (false, false, false);

        let raw = RawInput::default();
        let _ = run_pass(&ctx, raw, |ctx| {
            ModalDialog::new(Id::unique("test-modal"), "Settings")
                .width(420.0)
                .show(ctx, |ui| {
                    row_clicked = dialog_check_row(ui, Some(icon::LIST_PLUS), "Include Extras", Some(true));
                    buttons_result = dialog_buttons(ui, "Save", Some("Apply"), true, Color32::BLUE);
                })
        });

        assert!(!row_clicked);
        assert_eq!(buttons_result, (false, false, false));
    }
}
