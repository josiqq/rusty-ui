// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Menus: frosted popups, context menus, action items, radio choices,
//! and action icon strips.

use egui::{Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::components::buttons::Button;
use crate::theme::{ThemeContextExt, ThemeUiExt, animations, colors, typography};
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
    let resp = rich_row(
        ui,
        RowSpec {
            mark: glyph.map_or(Mark::None, Mark::Icon),
            label,
            trailing: if arrow { Trailing::External } else { Trailing::None },
            destructive: false,
            disabled: false,
            highlighted: false,
        },
    );
    if resp.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

/// What sits in a menu row's leading slot.
enum Mark {
    None,
    Icon(Icon),
    Dot,
}

/// What sits at a menu row's trailing edge.
enum Trailing<'a> {
    None,
    Shortcut(&'a str),
    Chevron,
    External,
}

struct RowSpec<'a> {
    mark: Mark,
    label: &'a str,
    trailing: Trailing<'a>,
    destructive: bool,
    disabled: bool,
    /// Keeps the hover look (an open submenu's parent row).
    highlighted: bool,
}

const DESTRUCTIVE_DARK: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
const DESTRUCTIVE_LIGHT: egui::Color32 = egui::Color32::from_rgb(220, 38, 38);

/// Paints one menu row in the preset's menu look and returns its response.
fn rich_row(ui: &mut Ui, spec: RowSpec<'_>) -> Response {
    let m = ui.preset().app.menu_look;
    let sense = if spec.disabled { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), m.row_px.max(26.0)), sense);
    let mut response = named(response, spec.label);
    if !spec.disabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let t = ui.tokens();
    let hot = (response.hovered() || spec.highlighted) && !spec.disabled;

    if hot {
        let fill = if spec.destructive {
            colors::with_alpha(if t.light { DESTRUCTIVE_LIGHT } else { DESTRUCTIVE_DARK }, 0.14)
        } else {
            t.glass(m.hover)
        };
        ui.painter().rect_filled(rect, m.row_radius, fill);
    }

    if m.separator > 0.0 {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() + (ui.spacing().item_spacing.y / 2.0),
            Stroke::new(1.0, t.glass(m.separator)),
        );
    }

    let alpha = if spec.disabled { 0.4 } else { 1.0 };
    let red = if t.light { DESTRUCTIVE_LIGHT } else { DESTRUCTIVE_DARK };
    let text_c = colors::with_alpha(if spec.destructive { red } else { t.text }, alpha);
    let icon_c = colors::with_alpha(
        if spec.destructive {
            red
        } else if hot {
            t.text
        } else {
            t.text_dim
        },
        alpha,
    );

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
        + if m.row_slide > 0.0 && !spec.disabled {
            m.row_slide * animations::anim_bool(ui.ctx(), response.id.with("slide"), hot, 0.12)
        } else {
            0.0
        };

    let (icon_x, text_x) = if m.icon_right {
        (rect.right() - 19.0 + slide, rect.left() + 12.0 + slide)
    } else {
        (rect.left() + 19.0 + slide, rect.left() + 40.0 + slide)
    };
    let cy = rect.center().y;

    match spec.mark {
        Mark::Icon(icon) => icon_at(ui, pos2(icon_x, cy), icon, 16.0, icon_c),
        Mark::Dot => {
            ui.painter().circle_filled(pos2(icon_x, cy), 3.5, icon_c);
        }
        Mark::None => {}
    }

    // Trailing content first, so the label can be elided to the space it leaves.
    let right = rect.right() - if m.icon_right { 36.0 } else { 10.0 };
    let trailing_w = match spec.trailing {
        Trailing::Shortcut(keys) => {
            let r = ui.painter().text(
                pos2(right, cy),
                egui::Align2::RIGHT_CENTER,
                keys,
                typography::regular(12.5),
                colors::with_alpha(t.text_faint, alpha),
            );
            r.width() + 16.0
        }
        Trailing::Chevron => 26.0,
        Trailing::External | Trailing::None => 0.0,
    };
    let label_w = (right - trailing_w - text_x).max(20.0);
    let label_g = crate::utils::text::galley(ui, spec.label, typography::regular(14.0), text_c, label_w);
    ui.painter()
        .galley(pos2(text_x, cy - label_g.size().y / 2.0), label_g, text_c);

    match spec.trailing {
        Trailing::Shortcut(_) => {}
        Trailing::Chevron => icon_at(ui, pos2(right - 5.0, cy), icon::CHEVRON_RIGHT, 14.0, icon_c),
        Trailing::External => {
            ui.painter().text(
                pos2(icon_x, cy),
                egui::Align2::CENTER_CENTER,
                "↗",
                typography::semibold(17.0),
                icon_c,
            );
        }
        Trailing::None => {}
    }

    response
}

// ------------------------------------------------------------------ rich menu items

/// Builder for a menu row with an optional icon, keyboard shortcut hint, destructive styling,
/// and disabled state. Clicking it closes the menu unless [`MenuItem::keep_open`] is set.
pub struct MenuItem<'a> {
    label: &'a str,
    icon: Option<Icon>,
    shortcut: Option<&'a str>,
    destructive: bool,
    disabled: bool,
    keep_open: bool,
}

impl<'a> MenuItem<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, icon: None, shortcut: None, destructive: false, disabled: false, keep_open: false }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Right-aligned shortcut hint, e.g. `"Ctrl+S"`. Display only: bind the keys yourself.
    pub fn shortcut(mut self, keys: &'a str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn keep_open(mut self, on: bool) -> Self {
        self.keep_open = on;
        self
    }

    /// Shows the row and returns `true` when it was activated.
    pub fn show(self, ui: &mut Ui) -> bool {
        let resp = rich_row(
            ui,
            RowSpec {
                mark: self.icon.map_or(Mark::None, Mark::Icon),
                label: self.label,
                trailing: self.shortcut.map_or(Trailing::None, Trailing::Shortcut),
                destructive: self.destructive,
                disabled: self.disabled,
                highlighted: false,
            },
        );
        let clicked = resp.clicked() && !self.disabled;
        if clicked && !self.keep_open {
            ui.close();
        }
        clicked
    }
}

/// Shorthand for [`MenuItem`] with an icon and shortcut hint.
pub fn menu_item(ui: &mut Ui, icon: Option<impl Into<Icon>>, label: &str, shortcut: Option<&str>) -> bool {
    let mut item = MenuItem::new(label);
    if let Some(i) = icon {
        item = item.icon(i);
    }
    if let Some(k) = shortcut {
        item = item.shortcut(k);
    }
    item.show(ui)
}

/// Small dimmed heading that groups the rows below it.
pub fn menu_label(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 12.0, rect.center().y + 1.0),
        egui::Align2::LEFT_CENTER,
        text,
        typography::semibold(12.0),
        ui.tokens().text_faint,
    );
}

/// Toggle row with a check mark; the menu stays open. Returns `true` when toggled.
pub fn menu_checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let resp = rich_row(
        ui,
        RowSpec {
            mark: if *value { Mark::Icon(icon::CHECK.into()) } else { Mark::None },
            label,
            trailing: Trailing::None,
            destructive: false,
            disabled: false,
            highlighted: false,
        },
    );
    if resp.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// One option of a radio group inside a menu, marked with a dot when `*current == value`.
/// The menu stays open. Returns `true` when this option was picked.
pub fn menu_radio<T: PartialEq + Clone>(ui: &mut Ui, current: &mut T, value: T, label: &str) -> bool {
    let on = *current == value;
    let resp = rich_row(
        ui,
        RowSpec {
            mark: if on { Mark::Dot } else { Mark::None },
            label,
            trailing: Trailing::None,
            destructive: false,
            disabled: false,
            highlighted: false,
        },
    );
    if resp.clicked() && !on {
        *current = value;
        true
    } else {
        false
    }
}

/// Row that opens a nested menu to the side on hover or click. `add` fills the submenu.
pub fn menu_submenu<R>(
    ui: &mut Ui,
    icon: Option<impl Into<Icon>>,
    label: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    // The row id is stable across frames, so the submenu's open state from the last frame
    // decides whether the row keeps its highlight.
    let sub_id_hint = ui.next_auto_id();
    let open = egui::Popup::is_id_open(
        ui.ctx(),
        egui::containers::menu::SubMenu::id_from_widget_id(sub_id_hint),
    );
    let resp = rich_row(
        ui,
        RowSpec {
            mark: icon.map_or(Mark::None, |i| Mark::Icon(i.into())),
            label,
            trailing: Trailing::Chevron,
            destructive: false,
            disabled: false,
            highlighted: open,
        },
    );
    let sub_id = egui::containers::menu::SubMenu::id_from_widget_id(resp.id);
    popup_extras(ui.ctx(), sub_id);
    let fill = ui.tokens().menu_fill;
    let config = egui::containers::menu::MenuConfig::new().style(move |s: &mut egui::Style| {
        egui::containers::menu::menu_style(s);
        s.visuals.window_fill = fill;
    });
    egui::containers::menu::SubMenu::new()
        .config(config)
        .show(ui, &resp, |ui| {
            menu_body(ui, width);
            add(ui)
        })
        .map(|r| r.inner)
}

// ------------------------------------------------------------------ DropdownMenu

/// A [`Button`] that opens a themed menu below it.
///
/// ```ignore
/// DropdownMenu::new("Options").show(ui, |ui| {
///     menu_label(ui, "Project");
///     if MenuItem::new("Rename").icon(lucide::pencil()).shortcut("F2").show(ui) { /* … */ }
///     menu_divider(ui);
///     MenuItem::new("Delete").destructive(true).show(ui);
/// });
/// ```
pub struct DropdownMenu<'a> {
    trigger: Button<'a>,
    width: f32,
}

impl<'a> DropdownMenu<'a> {
    /// Outline trigger labelled `label` with a chevron.
    pub fn new(label: &'a str) -> Self {
        Self::from_button(Button::new(label).outline().trailing_icon(icon::CHEVRON_DOWN))
    }

    /// Uses any [`Button`] as the trigger.
    pub fn from_button(trigger: Button<'a>) -> Self {
        Self { trigger, width: 220.0 }
    }

    /// Menu width in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(80.0);
        self
    }

    /// Shows the trigger and, while open, the menu. Returns the trigger response and the
    /// menu closure's output when it ran this frame.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> (Response, Option<R>) {
        let probe = ui.next_auto_id();
        let open = egui::Popup::is_id_open(ui.ctx(), probe.with("popup"));
        let resp = self.trigger.selected(open).show(ui);
        let inner = dropdown(&resp, self.width, add);
        (resp, inner)
    }
}

/// Attaches a themed dropdown menu to any clicked `trigger` response (icon buttons, avatars…).
pub fn dropdown<R>(trigger: &Response, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    menu_popup(trigger)
        .show(|ui| {
            menu_body(ui, width);
            add(ui)
        })
        .map(|r| r.inner)
}

// ------------------------------------------------------------------ MenuBar

/// Desktop application menu bar ("File  Edit  View  Help"). Once one menu is open, hovering
/// another title switches to it, as in native menu bars.
pub struct MenuBar {
    id: Id,
}

/// Handle passed to [`MenuBar::show`]'s closure for adding top-level menus.
pub struct MenuBarUi<'u> {
    ui: &'u mut Ui,
    id: Id,
}

impl MenuBar {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self { id: Id::unique(("rusty-ui-menubar", id_salt)) }
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut MenuBarUi<'_>) -> R) -> R {
        let id = self.id;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut bar = MenuBarUi { ui, id };
            add(&mut bar)
        })
        .inner
    }
}

impl MenuBarUi<'_> {
    /// Adds a top-level menu titled `title`, `width` points wide.
    pub fn menu<R>(&mut self, title: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let ui = &mut *self.ui;
        let open_key = self.id.with("open-menu");
        let g = crate::utils::text::galley(ui, title, typography::regular(13.5), egui::Color32::PLACEHOLDER, f32::INFINITY);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
        let resp = named(resp, title);
        let popup_id = egui::Popup::default_response_id(&resp);
        let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let bar_open = ui
            .data(|d| d.get_temp::<Id>(open_key))
            .filter(|id| egui::Popup::is_id_open(ui.ctx(), *id));

        let switch_to_me = resp.hovered() && bar_open.is_some_and(|id| id != popup_id);
        let hv = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || open_now, 0.1);
        if hv > 0.0 {
            ui.painter().rect_filled(rect, 6.0, ui.tokens().glass(0.10 * hv));
        }
        ui.painter().galley(rect.center() - g.size() / 2.0, g, ui.tokens().text);

        let mut popup = menu_popup(&resp);
        if switch_to_me {
            popup = popup.open_memory(Some(egui::SetOpenCommand::Bool(true)));
        }
        let shown = popup.show(|ui| {
            menu_body(ui, width);
            add(ui)
        });
        if shown.is_some() {
            ui.data_mut(|d| d.insert_temp(open_key, popup_id));
        }
        shown.map(|r| r.inner)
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
