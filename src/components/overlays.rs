// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Anchored and edge overlays: popovers attached to a trigger and side sheets (drawers).

use egui::{Id, Order, Rect, Response, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::components::buttons::Button;
use crate::components::menus::popup_extras;
use crate::theme::{ThemeContextExt, ThemeUiExt, animations, typography};
use crate::utils::icons::icon;
use crate::utils::text::{galley, galley_wrapped};

// ------------------------------------------------------------------ Popover

/// Floating panel anchored under a trigger. A click on the trigger toggles it; a click
/// outside closes it, while clicks inside (on inputs, toggles…) keep it open.
pub struct Popover<'a> {
    trigger: &'a Response,
    width: f32,
}

impl<'a> Popover<'a> {
    pub fn new(trigger: &'a Response) -> Self {
        Self { trigger, width: 280.0 }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(80.0);
        self
    }

    /// Whether this trigger's popover is currently open.
    pub fn is_open(trigger: &Response) -> bool {
        egui::Popup::is_id_open(&trigger.ctx, egui::Popup::default_response_id(trigger))
    }

    pub fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let ctx = &self.trigger.ctx;
        popup_extras(ctx, egui::Popup::default_response_id(self.trigger));
        let frame = ctx
            .ui_theme()
            .menu_frame(&ctx.global_style())
            .inner_margin(egui::Margin::same(16));
        let width = self.width;
        egui::Popup::from_toggle_button_response(self.trigger)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(frame)
            .gap(6.0)
            .show(|ui| {
                ui.set_width(width);
                add(ui)
            })
            .map(|r| r.inner)
    }
}

// ------------------------------------------------------------------ Sheet

/// Edge a [`Sheet`] slides in from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetSide {
    #[default]
    Right,
    Left,
}

/// Side drawer over a dimmed scrim, for details, filters, or settings. Escape, the close
/// button, or a click on the scrim sets `*open` to `false`; it then slides out.
pub struct Sheet<'a> {
    id: Id,
    title: &'a str,
    description: Option<&'a str>,
    open: &'a mut bool,
    side: SheetSide,
    width: f32,
}

impl<'a> Sheet<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: &'a str, open: &'a mut bool) -> Self {
        Self {
            id: Id::unique(("rusty-ui-sheet", id_salt)),
            title,
            description: None,
            open,
            side: SheetSide::Right,
            width: 380.0,
        }
    }

    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    pub fn side(mut self, side: SheetSide) -> Self {
        self.side = side;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(200.0);
        self
    }

    /// Shows the sheet while open or animating out. `add` fills the scrollable body and,
    /// optionally, `footer` a pinned action row at the bottom.
    pub fn show<R>(self, ctx: &egui::Context, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        self.show_with_footer(ctx, add, None::<fn(&mut Ui)>)
    }

    pub fn show_with_footer<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut Ui) -> R,
        footer: Option<impl FnOnce(&mut Ui)>,
    ) -> Option<R> {
        let e = animations::anim_bool(ctx, self.id.with("open"), *self.open, 0.24);
        if e <= 0.001 {
            return None;
        }
        let k = animations::ease_out(e);
        let screen = ctx.content_rect();
        let w = self.width.min(screen.width() - 24.0);
        let hidden = (1.0 - k) * (w + 24.0);
        let panel = match self.side {
            SheetSide::Right => Rect::from_min_max(pos2(screen.right() - w + hidden, screen.top()), pos2(screen.right() + hidden, screen.bottom())),
            SheetSide::Left => Rect::from_min_max(pos2(screen.left() - hidden, screen.top()), pos2(screen.left() + w - hidden, screen.bottom())),
        };

        let mut close = false;
        let mut out = None;
        egui::Area::new(self.id)
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                let t = ui.tokens();
                let scrim = ui.interact(screen, self.id.with("scrim"), Sense::click());
                ui.painter().rect_filled(screen, 0.0, t.panel(0.5 * e));
                if scrim.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }

                ui.interact(panel, self.id.with("panel"), Sense::click());
                // Opaque base first: presets may make dialog fills translucent for frosted glass.
                ui.painter().rect_filled(panel, 0.0, t.bg);
                ui.painter().rect_filled(panel, 0.0, t.dialog_fill);
                let edge_x = match self.side {
                    SheetSide::Right => panel.left(),
                    SheetSide::Left => panel.right(),
                };
                ui.painter().vline(edge_x, panel.y_range(), Stroke::new(1.0, t.glass(0.10)));

                // Header
                let pad = 22.0;
                let title_g = galley(ui, self.title, typography::bold(18.0), t.text, w - 2.0 * pad - 36.0);
                let desc_g = self
                    .description
                    .map(|d| galley_wrapped(ui, d, typography::regular(13.0), t.text_dim, w - 2.0 * pad - 36.0, 4));
                let mut y = panel.top() + pad + 4.0;
                let th = title_g.size().y;
                ui.painter().galley(pos2(panel.left() + pad, y), title_g, t.text);
                y += th + 4.0;
                if let Some(g) = desc_g {
                    let dh = g.size().y;
                    ui.painter().galley(pos2(panel.left() + pad, y), g, t.text_dim);
                    y += dh;
                }
                y += 16.0;

                let close_rect = Rect::from_center_size(pos2(panel.right() - pad - 6.0, panel.top() + pad + 14.0), vec2(32.0, 32.0));
                let mut close_ui = ui.new_child(UiBuilder::new().max_rect(close_rect));
                if Button::icon_only(icon::X, "Close").show(&mut close_ui).clicked() {
                    close = true;
                }

                let footer_h = if footer.is_some() { 68.0 } else { 0.0 };
                let body = Rect::from_min_max(pos2(panel.left(), y), pos2(panel.right(), panel.bottom() - footer_h));
                let mut body_ui = ui.new_child(UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                body_ui.set_clip_rect(body.intersect(screen));
                out = Some(
                    egui::ScrollArea::vertical()
                        .id_salt(self.id.with("body"))
                        .auto_shrink([false, false])
                        .show(&mut body_ui, |ui| {
                            egui::Frame::NONE
                                .inner_margin(egui::Margin::symmetric(pad as i8, 0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    add(ui)
                                })
                                .inner
                        })
                        .inner,
                );

                if let Some(f) = footer {
                    let fr = Rect::from_min_max(pos2(panel.left(), panel.bottom() - footer_h), panel.max);
                    ui.painter().hline(fr.x_range(), fr.top(), Stroke::new(1.0, t.glass(0.08)));
                    let mut fui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(fr.shrink2(vec2(pad, 14.0)))
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    f(&mut fui);
                }
            });

        if close {
            *self.open = false;
        }
        out
    }
}
