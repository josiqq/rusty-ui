// Shared layout helpers for the rusty-ui examples.
#![allow(dead_code)]

use egui::*;
use rusty_ui::prelude::*;
use rusty_ui::theme::animations::arrive;
use rusty_ui::theme::colors::on_fill;
use rusty_ui::theme::typography;
use rusty_ui::utils::icons::icon_at;

/// Window regions for a top bar / sidebar / content shell that stays clear of the
/// custom window buttons drawn by [`Titlebar`].
pub struct ShellRects {
    pub top: Rect,
    pub side: Rect,
    pub body: Rect,
    pub bottom: Rect,
}

impl ShellRects {
    pub const PAD: f32 = 10.0;
    pub const TOP_H: f32 = 52.0;

    /// `bottom_h` reserves a full-width strip at the bottom (e.g. for a playback bar).
    pub fn new(ctx: &Context, titlebar: &Titlebar, full: Rect, bottom_h: f32) -> Self {
        let buttons = titlebar
            .buttons_rect(ctx)
            .map_or(Self::PAD, |b| full.right() - b.left() + Self::PAD);
        let top = Rect::from_min_max(
            pos2(full.left() + Self::PAD, full.top() + 4.0),
            pos2(full.right() - buttons, full.top() + Self::TOP_H),
        );
        let bottom = Rect::from_min_max(pos2(full.left(), full.bottom() - bottom_h), full.max);
        let body_bottom = if bottom_h > 0.0 { bottom.top() - 8.0 } else { full.bottom() - Self::PAD };
        let body = Rect::from_min_max(
            pos2(full.left() + Self::PAD, top.bottom() + 6.0),
            pos2(full.right() - Self::PAD, body_bottom),
        );
        Self { top, side: body, body, bottom }
    }

    /// The content area to the right of a sidebar that is `sidebar_w` wide.
    pub fn content(&self, sidebar_w: f32) -> Rect {
        self.body.with_min_x(self.body.left() + sidebar_w + Self::PAD)
    }
}

/// Rounded surface that hosts a page with comfortable margins and vertical scrolling.
/// `scroll_key` gives each page its own scroll position, so a new page opens at the top.
pub fn content_card<R>(
    ui: &mut Ui,
    rect: Rect,
    scroll_key: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let t = ui.tokens();
    ui.painter().rect_filled(rect, 14.0, t.surface_fill);
    ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0, t.glass(0.06)), StrokeKind::Inside);
    let inner = rect.shrink2(vec2(4.0, 6.0));
    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        ScrollArea::vertical()
            .id_salt(("content-scroll", scroll_key))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::NONE
                    .inner_margin(Margin::symmetric(24, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let r = add(ui);
                        ui.add_space(20.0);
                        r
                    })
                    .inner
            })
            .inner
    })
    .inner
}

/// App mark + name shown at the top of a sidebar.
pub fn sidebar_brand(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        let (mark, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        ui.painter().rect_filled(mark, 9.0, ui.tokens().accent);
        icon_at(ui, mark.center(), icon::SPARKLES, 16.0, on_fill(ui.tokens().accent));
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(title).font(typography::bold(15.0)).color(ui.tokens().text));
            ui.label(RichText::new(subtitle).font(typography::regular(11.5)).color(ui.tokens().text_dim));
        });
    });
    ui.add_space(16.0);
}

/// Page heading with a dimmed one-line description.
pub fn page_title(ui: &mut Ui, title: &str, hint: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).font(typography::bold(24.0)).color(ui.tokens().text));
    ui.add_space(2.0);
    ui.label(RichText::new(hint).font(typography::regular(13.0)).color(ui.tokens().text_dim));
    ui.add_space(18.0);
}

/// Section heading with a dimmed description.
pub fn section_title(ui: &mut Ui, title: &str, hint: &str) {
    ui.label(RichText::new(title).font(typography::bold(17.0)).color(ui.tokens().text));
    if !hint.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(hint).font(typography::regular(12.5)).color(ui.tokens().text_dim));
    }
}

/// A titled, softly outlined panel used to group one family of components.
pub fn demo_panel<R>(ui: &mut Ui, title: &str, hint: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = ui.tokens();
    let r = Frame::new()
        .fill(t.glass(0.035))
        .stroke(Stroke::new(1.0, t.glass(0.07)))
        .corner_radius(12)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).font(typography::semibold(14.5)).color(t.text));
            if !hint.is_empty() {
                ui.label(RichText::new(hint).font(typography::regular(12.0)).color(t.text_dim));
            }
            ui.add_space(12.0);
            add(ui)
        })
        .inner;
    ui.add_space(14.0);
    r
}

/// Small dimmed caption placed above a control.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(typography::semibold(11.5)).color(ui.tokens().text_faint));
}

/// ytm-rs style staggered entrance: each block of a page rises and fades in a beat after
/// the previous one. Built on [`rusty_ui::theme::animations::arrive`]; pair it with
/// `arrive::page(ctx, changed_at)` so switching pages replays the cascade.
pub struct Reveal {
    since: Option<f64>,
    seq: usize,
}

impl Reveal {
    const RISE: f32 = 28.0;

    /// Starts a cascade group; `key` identifies the group (e.g. the page) across frames.
    pub fn new(ui: &Ui, key: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self { since: arrive::group(ui, key), seq: 0 }
    }

    /// Lays out the next block of the cascade.
    pub fn next<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let seq = self.seq;
        self.seq += 1;
        self.at(ui, seq, add)
    }

    /// Lays out block `seq` (e.g. a row or card index) of the cascade.
    pub fn at<R>(&self, ui: &mut Ui, seq: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
        arrive::item(ui, self.since, seq, Self::RISE, add)
    }
}
