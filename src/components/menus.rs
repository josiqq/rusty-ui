// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Menus: frosted popups, context menus, action items, radio choices,
//! and action icon strips.

use egui::{
    Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2,
};

use crate::theme::{ThemeContextExt, ThemeUiExt, animations, typography};
use crate::utils::icons::{Icon, icon, icon_at};
use crate::utils::input::named;

/// Animates menu arrival scaling and renders Dual-Kawase frost blur when supported.
pub fn popup_extras(ctx: &egui::Context, id: Id) {
    let open = egui::Popup::is_id_open(ctx, id);
    let opened = id.with("opened");
    if !open {
        ctx.data_mut(|d| d.remove::<f64>(opened));
        return;
    }

    let look = ctx.preset();
    let now = ctx.input(|i| i.time);
    let since = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(opened, || now));
    ctx.data_mut(|d| d.insert_temp(Id::unique("rusty-ui-menu-opened"), since));

    let since = if animations::anim_off(ctx) {
        f64::NEG_INFINITY
    } else {
        since
    };

    if look.app.menu_look.item_slide > 0.0 && now - since < 0.2 {
        ctx.request_repaint();
    }

    let scale = match look.app.menu_look.pop {
        Some([from, secs]) => {
            let t = ((now - since) as f32 / secs.max(0.01)).clamp(0.0, 1.0);
            if t < 1.0 {
                ctx.request_repaint();
            }
            egui::lerp(from..=1.0, animations::ease_out(t))
        }
        None => 1.0,
    };

    let Some(rect) = ctx.memory(|m| m.area_rect(id)) else {
        return;
    };
    let c = rect.center().to_vec2();
    ctx.set_transform_layer(
        egui::LayerId::new(egui::Order::Foreground, id),
        egui::emath::TSTransform::from_translation(c)
            * egui::emath::TSTransform::from_scaling(scale)
            * egui::emath::TSTransform::from_translation(-c),
    );

    if crate::effects::blur::glass_ready(ctx) && look.app.glass.menu.is_some() {
        let glass_look = look.app.glass.menu.unwrap();
        let layer = egui::LayerId::new(egui::Order::Middle, Id::unique("menu-frost"));
        ctx.move_to_top(layer);
        let painter = ctx.layer_painter(layer);
        let r = Rect::from_center_size(rect.center(), rect.size() * scale);
        let radius = ctx.global_style().visuals.menu_corner_radius.nw as f32;
        crate::effects::blur::frost(
            &painter,
            r,
            crate::effects::blur::Frost {
                look: glass_look,
                radius,
                opacity: 1.0,
                fade: 0.0,
            },
        );
    }
}

/// Creates a standard button menu popup configured with the active theme frame and arrival animation.
pub fn menu_popup<'a>(resp: &Response) -> egui::Popup<'a> {
    popup_extras(&resp.ctx, egui::Popup::default_response_id(resp));
    let frame = resp.ctx.ui_theme().menu_frame(&resp.ctx.global_style());
    egui::Popup::menu(resp).frame(frame)
}

/// A right-click menu that opens at the pointer position when secondary clicked.
pub fn right_click_menu<'a>(resp: &Response) -> egui::Popup<'a> {
    menu_popup(resp)
        .open_memory(if resp.container_secondary_clicked() {
            Some(egui::SetOpenCommand::Bool(true))
        } else if resp.container_clicked() {
            Some(egui::SetOpenCommand::Bool(false))
        } else {
            None
        })
        .at_pointer_fixed()
}

/// Creates a standard right-click context menu popup.
pub fn context_popup<'a>(resp: &Response) -> egui::Popup<'a> {
    popup_extras(&resp.ctx, egui::Popup::default_response_id(resp));
    let frame = resp.ctx.ui_theme().menu_frame(&resp.ctx.global_style());
    egui::Popup::context_menu(resp).frame(frame)
}

/// Prepares menu body dimensions and row spacing.
pub fn menu_body(ui: &mut Ui, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
}

/// Paints a thin divider line between menu action groups.
pub fn menu_divider(ui: &mut Ui) {
    ui.add_space(5.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(r.shrink2(vec2(8.0, 0.0)), 0.0, ui.tokens().glass_panel(0.08));
    ui.add_space(5.0);
}

/// Renders a clickable action row inside a menu, returning `true` if clicked.
pub fn menu_action(ui: &mut Ui, glyph: Option<impl Into<Icon>>, label: &str) -> bool {
    menu_row(ui, glyph.map(Into::into), label, false)
}

/// Renders a selectable radio/toggle choice row inside a menu with a checkmark.
pub fn menu_choice(ui: &mut Ui, label: &str, on: bool) -> bool {
    let glyph = on.then_some(icon::CHECK.into());
    menu_row(ui, glyph, label, false)
}

/// Shared internal row implementation for menu items.
fn menu_row(ui: &mut Ui, glyph: Option<Icon>, label: &str, arrow: bool) -> bool {
    let m = ui.preset().app.menu_look;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), m.row_px.max(26.0)),
        Sense::click(),
    );
    let response = named(response, label).on_hover_cursor(egui::CursorIcon::PointingHand);

    if response.hovered() {
        ui.painter()
            .rect_filled(rect, m.row_radius, ui.tokens().glass(m.hover));
    }

    if m.separator > 0.0 {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() + (ui.spacing().item_spacing.y / 2.0),
            Stroke::new(1.0, ui.tokens().glass(m.separator)),
        );
    }

    let color = if response.hovered() {
        ui.tokens().text
    } else {
        ui.tokens().text_dim
    };

    let slide = if m.item_slide > 0.0 && !animations::anim_off(ui.ctx()) {
        let since = ui.ctx().input(|i| i.time)
            - ui.ctx()
                .data(|d| d.get_temp::<f64>(Id::unique("rusty-ui-menu-opened")))
                .unwrap_or(0.0);
        m.item_slide * (1.0 - animations::ease_out((since as f32 / 0.2).clamp(0.0, 1.0)))
    } else {
        0.0
    };
    let slide = slide
        + if m.row_slide > 0.0 {
            m.row_slide
                * animations::anim_bool(
                    ui.ctx(),
                    response.id.with("slide"),
                    response.hovered(),
                    0.12,
                )
        } else {
            0.0
        };

    let (icon_x, text_x) = if m.icon_right {
        (rect.right() - 19.0 + slide, rect.left() + 12.0 + slide)
    } else {
        (rect.left() + 19.0 + slide, rect.left() + 40.0 + slide)
    };

    if let Some(icon) = &glyph {
        icon_at(ui, pos2(icon_x, rect.center().y), icon.clone(), 16.0, color);
    } else if arrow {
        ui.painter().text(
            pos2(icon_x, rect.center().y),
            egui::Align2::CENTER_CENTER,
            "↗",
            typography::semibold(17.0),
            color,
        );
    }

    ui.painter().text(
        pos2(text_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        typography::regular(14.0),
        ui.tokens().text,
    );

    if response.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

// ------------------------------------------------------------------ MenuIconStrip

/// Individual action item for a [`menu_icon_strip`].
#[derive(Clone, Debug)]
pub struct MenuIconItem<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub selected: bool,
}

impl<'a> MenuIconItem<'a> {
    pub fn new(icon: impl Into<Icon>, label: &'a str) -> Self {
        Self {
            icon: icon.into(),
            label,
            selected: false,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// Renders a horizontal strip of icon action buttons (e.g. pin, share, like, download) at the top of a menu.
///
/// Returns the index of the clicked item, if any.
pub fn menu_icon_strip(ui: &mut Ui, items: &[MenuIconItem<'_>]) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let h = 34.0;
    let avail = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(avail, h), Sense::hover());
    let count = items.len() as f32;
    let item_w = (avail / count).floor();
    let mut clicked = None;

    for (i, item) in items.iter().enumerate() {
        let item_rect = Rect::from_min_size(
            pos2(rect.left() + (i as f32 * item_w), rect.top()),
            vec2(item_w, h),
        );
        let resp = ui.interact(
            item_rect,
            ui.scope_id().with(("icon-strip", i)),
            Sense::click(),
        );
        let resp = named(resp, item.label)
            .on_hover_text(item.label)
            .on_hover_cursor(egui::CursorIcon::PointingHand);

        let hovered = resp.hovered();
        if hovered || item.selected {
            let fill = if item.selected {
                ui.tokens().glass(0.20)
            } else {
                ui.tokens().glass(0.10)
            };
            ui.painter().rect_filled(item_rect.shrink(2.0), 6.0, fill);
        }

        let color = if item.selected {
            ui.tokens().accent
        } else if hovered {
            ui.tokens().text
        } else {
            ui.tokens().text_dim
        };

        icon_at(ui, item_rect.center(), item.icon.clone(), 18.0, color);

        if resp.clicked() {
            clicked = Some(i);
        }
    }

    clicked
}
