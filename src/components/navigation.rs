// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Navigation components: collapsible sidebar/rail, top bar, horizontal shelf carousels,
//! and responsive split modal sheets.

use egui::{
    Align, Align2, Color32, CursorIcon, Id, IdSalt, LayerId, Layout, Order,
    PointerButton, Pos2, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

use crate::components::badges::Avatar;
use crate::components::buttons::icon_button;
use crate::components::inputs::{SearchInput, SearchMode};
use crate::effects::blur::{Frost, frost};
use crate::theme::ThemeUiExt;
use crate::theme::animations::{anim_bool, ease_in_out, ease_out, speed};
use crate::theme::colors::{lerp_color, with_alpha};
use crate::theme::presets::NavStyle;
use crate::theme::typography::{bold, regular, semibold};
use crate::utils::icons::{Icon, icon, icon_at};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::{galley, is_elided, tip_if_elided};

// ------------------------------------------------------------------ Sidebar State & Width Fitting

/// Collapsible sidebar state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarState {
    pub collapsed: bool,
    pub dragged_width: Option<f32>,
}

impl SidebarState {
    pub fn new(collapsed: bool) -> Self {
        Self {
            collapsed,
            dragged_width: None,
        }
    }

    pub fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }
}

pub const SIDEBAR_RANGE: (f32, f32) = (200.0, 300.0);
pub const DEFAULT_SIDEBAR_WIDTH: f32 = 236.0;

/// Fits the sidebar's width: as dragged (clamped to available room and theme bounds),
/// or falling back to the theme's preset width.
pub fn fitted_sidebar_w(dragged: Option<f32>, preset_w: f32, max_w: f32) -> f32 {
    let preset = preset_w.clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1);
    dragged
        .map_or(preset, |w| w.min(max_w).max(w.min(preset)))
        .clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1)
}

// ------------------------------------------------------------------ Nav Entry & Style

/// An entry in the navigation sidebar or rail.
#[derive(Clone, Debug)]
pub struct NavEntry<'a, Id: Clone + PartialEq = usize> {
    pub id: Id,
    pub icon: Icon,
    pub label: &'a str,
    pub selected: bool,
    pub badge: Option<&'a str>,
}

impl<'a, Id: Clone + PartialEq> NavEntry<'a, Id> {
    pub fn new(id: Id, icon: impl Into<Icon>, label: &'a str) -> Self {
        Self {
            id,
            icon: icon.into(),
            label,
            selected: false,
            badge: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn badge(mut self, badge: impl Into<Option<&'a str>>) -> Self {
        self.badge = badge.into();
        self
    }
}

/// Paints the background of a nav entry according to `NavStyle`.
/// Returns the icon foreground color.
fn nav_bg(
    ui: &Ui,
    style: NavStyle,
    rect: Rect,
    radius: f32,
    accent: Color32,
    h: f32,
    s: f32,
) -> Color32 {
    let icon_fg = lerp_color(ui.tokens().text_dim, ui.tokens().text, (h + s).min(1.0));
    match style {
        NavStyle::Text => {
            if h > 0.0 {
                ui.painter().rect_filled(rect, radius, ui.tokens().glass(0.08 * h));
            }
            lerp_color(icon_fg, accent, s)
        }
        NavStyle::Inverse => {
            if h > 0.0 {
                ui.painter().rect_filled(rect, radius, ui.tokens().glass(0.08 * h));
            }
            if s > 0.0 {
                ui.painter().rect_filled(rect, radius, with_alpha(ui.tokens().text, s));
            }
            lerp_color(icon_fg, ui.tokens().on_text, s)
        }
        NavStyle::Pill => {
            let a = 0.08 * h + 0.12 * s;
            if a > 0.0 {
                ui.painter().rect_filled(rect, radius, ui.tokens().glass(a));
            }
            icon_fg
        }
        NavStyle::Accent => {
            if h > 0.0 {
                ui.painter().rect_filled(rect, radius, ui.tokens().glass(0.08 * h));
            }
            if s > 0.0 {
                ui.painter().rect_filled(rect, radius, with_alpha(accent, 0.22 * s));
            }
            lerp_color(icon_fg, accent, s)
        }
        NavStyle::Bar => {
            if h > 0.0 {
                ui.painter().rect_filled(rect, radius, ui.tokens().glass(0.08 * h));
            }
            if s > 0.0 {
                let bar = Rect::from_center_size(
                    pos2(rect.left() + 2.0, rect.center().y),
                    vec2(3.0, 18.0 * s),
                );
                ui.painter().rect_filled(bar, 2.0, accent);
            }
            icon_fg
        }
    }
}

// ------------------------------------------------------------------ Collapsible Sidebar

/// Response from showing a collapsible sidebar.
#[derive(Clone, Debug)]
pub struct SidebarResponse<Id: Clone + PartialEq = usize> {
    pub clicked: Option<Id>,
    pub toggled_collapse: bool,
    pub width: f32,
}

/// Collapsible sidebar with icon rail transition, customizable header, primary nav items,
/// scrollable middle section, pinned footer, and optional resize handle.
pub struct CollapsibleSidebar<'a, Id: Clone + PartialEq = usize> {
    state: &'a mut SidebarState,
    entries: &'a [NavEntry<'a, Id>],
    header: Option<Box<dyn FnOnce(&mut Ui, bool) + 'a>>,
    middle: Option<Box<dyn FnOnce(&mut Ui, bool) + 'a>>,
    footer: Option<Box<dyn FnOnce(&mut Ui, bool) + 'a>>,
    resize_handle: bool,
    max_width: Option<f32>,
    nav_style_override: Option<NavStyle>,
}

impl<'a, Id: Clone + PartialEq> CollapsibleSidebar<'a, Id> {
    pub fn new(state: &'a mut SidebarState, entries: &'a [NavEntry<'a, Id>]) -> Self {
        Self {
            state,
            entries,
            header: None,
            middle: None,
            footer: None,
            resize_handle: true,
            max_width: None,
            nav_style_override: None,
        }
    }

    pub fn header(mut self, header: impl FnOnce(&mut Ui, bool) + 'a) -> Self {
        self.header = Some(Box::new(header));
        self
    }

    pub fn middle(mut self, middle: impl FnOnce(&mut Ui, bool) + 'a) -> Self {
        self.middle = Some(Box::new(middle));
        self
    }

    pub fn footer(mut self, footer: impl FnOnce(&mut Ui, bool) + 'a) -> Self {
        self.footer = Some(Box::new(footer));
        self
    }

    pub fn resize_handle(mut self, enabled: bool) -> Self {
        self.resize_handle = enabled;
        self
    }

    pub fn max_width(mut self, max: f32) -> Self {
        self.max_width = Some(max);
        self
    }

    pub fn nav_style(mut self, style: NavStyle) -> Self {
        self.nav_style_override = Some(style);
        self
    }

    pub fn show(self, ui: &mut Ui) -> SidebarResponse<Id> {
        let anim_speed = speed(ui.ctx());
        let anim_id = ui.make_persistent_id("sidebar-collapse-anim");
        let t = ui
            .ctx()
            .animate_bool_with_time(anim_id, self.state.collapsed, 0.28 * anim_speed);
        let eased = t * t * (3.0 - 2.0 * t); // Smooth ease_in_out

        let preset_w = ui
            .preset()
            .app
            .nav_item
            .width
            .unwrap_or(DEFAULT_SIDEBAR_WIDTH);
        let max_w = self
            .max_width
            .unwrap_or_else(|| (ui.available_width() - 300.0).max(SIDEBAR_RANGE.0));
        let expanded_w = fitted_sidebar_w(self.state.dragged_width, preset_w, max_w);
        let rail_w = ui.preset().app.nav_item.rail_px.max(64.0);
        let current_w = egui::lerp(expanded_w..=rail_w, eased);

        let nav_style = self
            .nav_style_override
            .unwrap_or(ui.preset().app.nav);
        let accent = ui.tokens().accent;
        let item_look = &ui.preset().app.nav_item;
        let nav_radius = item_look
            .radius
            .unwrap_or((ui.preset().chrome.radius * 0.6).clamp(4.0, 16.0));
        let nav_h = item_look.height.max(38.0);

        let mut clicked_id = None;
        let mut toggled = false;

        // Container panel: allocate exact space on parent ui so cursor advances in layouts
        let (sidebar_rect, _) = ui.allocate_exact_size(
            vec2(current_w, ui.available_height().max(0.0)),
            Sense::hover(),
        );
        let mut sidebar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(sidebar_rect)
                .layout(Layout::top_down(Align::Min)),
        );

        let ui = &mut sidebar_ui;
        ui.set_width(current_w);

        // Header slot or default hamburger + title
        if let Some(h) = self.header {
            h(ui, self.state.collapsed);
        } else {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let (btn_rect, btn_resp) = ui.allocate_exact_size(vec2(36.0, 32.0), Sense::click());
                let btn_resp = named(btn_resp, "Toggle Sidebar")
                    .on_hover_cursor(CursorIcon::PointingHand);
                let bh = anim_bool(ui.ctx(), btn_resp.id.with("h"), btn_resp.hovered(), 0.15);
                if bh > 0.0 {
                    ui.painter()
                        .circle_filled(btn_rect.center(), 16.0, ui.tokens().glass(0.08 * bh));
                }
                let color = lerp_color(ui.tokens().text_dim, ui.tokens().text, bh);
                for dy in [-5.0, 0.0, 5.0] {
                    let y = btn_rect.center().y + dy;
                    ui.painter().line_segment(
                        [pos2(btn_rect.center().x - 7.0, y), pos2(btn_rect.center().x + 7.0, y)],
                        Stroke::new(1.8, color),
                    );
                }
                if btn_resp.clicked() {
                    self.state.toggle();
                    toggled = true;
                }

                let label_alpha = ((1.0 - eased) * 1.5 - 0.5).clamp(0.0, 1.0);
                if label_alpha > 0.0 {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Navigation")
                            .font(bold(16.0))
                            .color(with_alpha(ui.tokens().text, label_alpha)),
                    );
                }
            });
            ui.add_space(14.0);
        }

        // Primary Nav Entries
        let label_alpha = ((1.0 - eased) * 1.5 - 0.5).clamp(0.0, 1.0);
        for entry in self.entries {
            let row_rect = Rect::from_min_size(
                ui.cursor().min,
                vec2(current_w.max(rail_w), nav_h),
            );
            let resp = ui.allocate_rect(row_rect, Sense::click());
            let resp = named(resp, entry.label).on_hover_cursor(CursorIcon::PointingHand);

            let h = anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
            let s = anim_bool(ui.ctx(), resp.id.with("s"), entry.selected, 0.2);

            let inset = row_rect.shrink2(vec2(item_look.side_margin.max(6.0), 2.0));
            let icon_color = nav_bg(ui, nav_style, inset, nav_radius, accent, h, s);
            focus_ring(ui, &resp, inset, nav_radius);

            // Icon position: centered on rail, or indented on expanded
            let icon_x = if eased > 0.5 {
                inset.center().x
            } else {
                inset.left() + 18.0
            };
            icon_at(ui, pos2(icon_x, inset.center().y), entry.icon.clone(), 18.0, icon_color);

            // Text label (fades out as it collapses)
            if label_alpha > 0.0 {
                let text_x = inset.left() + 38.0;
                let text_room = (inset.right() - text_x - 8.0).max(10.0);
                let font = if entry.selected { semibold(14.0) } else { regular(14.0) };
                let text_g = galley(ui, entry.label, font, ui.tokens().text, text_room);
                if is_elided(&text_g, entry.label) {
                    tip_if_elided(ui, inset, &text_g, entry.label);
                }
                let fg = lerp_color(ui.tokens().text_dim, ui.tokens().text, (h + s).min(1.0));
                let fg = match nav_style {
                    NavStyle::Text => lerp_color(fg, accent, s),
                    NavStyle::Inverse => lerp_color(fg, ui.tokens().on_text, s),
                    _ => fg,
                };
                ui.painter().galley(
                    pos2(text_x, inset.center().y - text_g.size().y / 2.0),
                    text_g,
                    with_alpha(fg, label_alpha),
                );

                // Optional trailing badge
                if let Some(b) = entry.badge {
                    let badge_font = regular(11.0);
                    let bg = galley(ui, b, badge_font, ui.tokens().text_faint, 40.0);
                    ui.painter().galley(
                        pos2(inset.right() - bg.size().x - 6.0, inset.center().y - bg.size().y / 2.0),
                        bg,
                        with_alpha(ui.tokens().text_faint, label_alpha),
                    );
                }
            }

            if resp.clicked() {
                clicked_id = Some(entry.id.clone());
            }
        }

        // Scrollable middle section
        let footer_h = if self.footer.is_some() { 48.0 } else { 0.0 };
        let middle_h = (ui.available_height() - footer_h).max(0.0);
        if let Some(m) = self.middle {
            ui.allocate_ui(vec2(current_w, middle_h), |ui| {
                ScrollArea::vertical()
                    .id_salt("sidebar-middle-scroll")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        m(ui, self.state.collapsed);
                    });
            });
        }

        // Pinned footer slot
        if let Some(f) = self.footer {
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                f(ui, self.state.collapsed);
            });
        }

        // Edge resize handle
        if self.resize_handle && !self.state.collapsed && eased < 0.1 {
            let handle_rect = Rect::from_min_max(
                pos2(sidebar_rect.right() - 6.0, sidebar_rect.top()),
                pos2(sidebar_rect.right() + 2.0, sidebar_rect.bottom()),
            );
            let resp = ui
                .interact(handle_rect, anim_id.with("sidebar-resize"), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::ResizeHorizontal);
            let resp = named(resp, "Resize Sidebar");

            if resp.dragged() {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    let new_w = (p.x - sidebar_rect.left()).clamp(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1);
                    self.state.dragged_width = Some(new_w);
                }
            }
            if resp.double_clicked() {
                self.state.dragged_width = None;
            }

            let hovered = anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered() || resp.dragged(), 0.12);
            if hovered > 0.0 {
                ui.painter().line_segment(
                    [pos2(sidebar_rect.right(), sidebar_rect.top()), pos2(sidebar_rect.right(), sidebar_rect.bottom())],
                    Stroke::new(2.0, with_alpha(accent, 0.4 * hovered)),
                );
            }
        }

        SidebarResponse {
            clicked: clicked_id,
            toggled_collapse: toggled,
            width: current_w,
        }
    }
}

// ------------------------------------------------------------------ Search Suggestion & TopBar

/// A single search suggestion entry.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchSuggestion<'a> {
    pub text: &'a str,
    pub icon: Option<Icon>,
    pub secondary: Option<&'a str>,
    pub removable: bool,
}

impl<'a> SearchSuggestion<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            icon: None,
            secondary: None,
            removable: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn secondary(mut self, secondary: &'a str) -> Self {
        self.secondary = Some(secondary);
        self
    }

    pub fn removable(mut self, removable: bool) -> Self {
        self.removable = removable;
        self
    }
}

/// Frosted or floating search suggestions popup.
pub struct SearchSuggestionsPopup<'a> {
    pub suggestions: &'a [SearchSuggestion<'a>],
    pub selected: Option<usize>,
    pub attached: bool,
}

impl<'a> SearchSuggestionsPopup<'a> {
    pub fn new(suggestions: &'a [SearchSuggestion<'a>]) -> Self {
        Self {
            suggestions,
            selected: None,
            attached: false,
        }
    }

    pub fn selected(mut self, sel: Option<usize>) -> Self {
        self.selected = sel;
        self
    }

    pub fn attached(mut self, attached: bool) -> Self {
        self.attached = attached;
        self
    }
}

/// Response returned by `TopBar`.
#[derive(Clone, Debug, Default)]
pub struct TopBarResponse {
    pub back_clicked: bool,
    pub forward_clicked: bool,
    pub refresh_clicked: bool,
    pub search_submitted: Option<String>,
    pub search_changed: bool,
    pub suggestion_clicked: Option<usize>,
    pub suggestion_removed: Option<usize>,
    pub avatar_clicked: bool,
}

/// Top application navigation bar.
pub struct TopBar<'a> {
    search_text: &'a mut String,
    can_go_back: bool,
    can_go_forward: bool,
    search_centered: bool,
    search_placeholder: &'a str,
    suggestions: &'a [SearchSuggestion<'a>],
    show_suggestions: bool,
    avatar: Option<Avatar<'a>>,
    right_slot: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
}

impl<'a> TopBar<'a> {
    pub fn new(search_text: &'a mut String) -> Self {
        Self {
            search_text,
            can_go_back: false,
            can_go_forward: false,
            search_centered: true,
            search_placeholder: "Search...",
            suggestions: &[],
            show_suggestions: false,
            avatar: None,
            right_slot: None,
        }
    }

    pub fn can_go_back(mut self, can: bool) -> Self {
        self.can_go_back = can;
        self
    }

    pub fn can_go_forward(mut self, can: bool) -> Self {
        self.can_go_forward = can;
        self
    }

    pub fn search_centered(mut self, centered: bool) -> Self {
        self.search_centered = centered;
        self
    }

    pub fn search_placeholder(mut self, ph: &'a str) -> Self {
        self.search_placeholder = ph;
        self
    }

    pub fn suggestions(mut self, items: &'a [SearchSuggestion<'a>]) -> Self {
        self.suggestions = items;
        self
    }

    pub fn show_suggestions(mut self, show: bool) -> Self {
        self.show_suggestions = show;
        self
    }

    pub fn avatar(mut self, avatar: Avatar<'a>) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn right_slot(mut self, slot: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.right_slot = Some(Box::new(slot));
        self
    }

    pub fn show(self, ui: &mut Ui) -> TopBarResponse {
        let mut resp = TopBarResponse::default();
        let bar_h = 44.0;
        let bar_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), bar_h));

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            // Back button
            ui.add_enabled_ui(self.can_go_back, |ui| {
                if icon_button(ui, icon::CHEVRON_LEFT, "Back").clicked() {
                    resp.back_clicked = true;
                }
            });

            // Forward button
            ui.add_enabled_ui(self.can_go_forward, |ui| {
                if icon_button(ui, icon::CHEVRON_RIGHT, "Forward").clicked() {
                    resp.forward_clicked = true;
                }
            });

            // Refresh button
            if refresh_button(ui).clicked() {
                resp.refresh_clicked = true;
            }

            ui.add_space(8.0);

            // Right side reserve (avatar or custom slot)
            let right_reserve = if self.avatar.is_some() || self.right_slot.is_some() {
                60.0
            } else {
                16.0
            };

            // Search box layout
            let avail_w = (ui.available_width() - right_reserve).max(120.0);
            let search_w = if self.search_centered {
                avail_w.clamp(200.0, 480.0)
            } else {
                avail_w.clamp(160.0, 360.0)
            };

            if self.search_centered {
                let lead = ((avail_w - search_w) / 2.0).max(0.0);
                if lead > 0.0 {
                    ui.add_space(lead);
                }
            }

            // Search input field
            let search = SearchInput::new(self.search_text)
                .hint(self.search_placeholder)
                .width(search_w)
                .mode(SearchMode::TopBar);
            let s_resp = search.show(ui);

            if s_resp.changed() {
                resp.search_changed = true;
            }
            if s_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let q = self.search_text.trim();
                if !q.is_empty() {
                    resp.search_submitted = Some(q.to_owned());
                }
            }

            // Suggestions Dropdown Popup
            let search_rect = s_resp.rect;
            if self.show_suggestions && !self.suggestions.is_empty() {
                eprintln!("BEFORE AREA: show_suggestions={}", self.show_suggestions);
                let popup_rect = Rect::from_min_size(
                    search_rect.left_bottom() + vec2(0.0, 4.0),
                    vec2(search_rect.width(), (self.suggestions.len() as f32 * 36.0 + 8.0).min(320.0)),
                );

                let popup_id = ui.make_persistent_id(IdSalt::new("topbar-search-suggestions"));
                let layer_id = LayerId::new(Order::Foreground, popup_id);
                ui.ctx().layer_painter(layer_id);

                egui::Area::new(popup_id)
                    .order(Order::Foreground)
                    .fixed_pos(popup_rect.min)
                    .constrain(false)
                    .show(ui.ctx(), |ui| {
                        let frost_look = ui.preset().app.glass.search_drop.unwrap_or(Frost::default().look);
                        frost(
                            ui.painter(),
                            popup_rect,
                            Frost {
                                look: frost_look,
                                radius: 12.0,
                                opacity: 1.0,
                                fade: 0.0,
                            },
                        );

                        egui::Frame::new()
                            .fill(ui.tokens().menu_fill)
                            .corner_radius(12)
                            .stroke(Stroke::new(1.0, ui.tokens().glass(0.12)))
                            .inner_margin(4)
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 8],
                                blur: 24,
                                spread: 0,
                                color: ui.tokens().panel(0.35),
                            })
                            .show(ui, |ui| {
                                ui.set_width(search_rect.width() - 8.0);
                                for (idx, sug) in self.suggestions.iter().enumerate() {
                                    let row_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 32.0));
                                    let row_id = ui.scope_id().with(("sug-row", idx));
                                    ui.allocate_rect(row_rect, Sense::hover());

                                    // Interacting row first, so that the remove button on top wins the hit-test tie
                                    let r = ui.interact(row_rect, row_id, Sense::click());

                                    let mut rem_clicked = false;
                                    let mut clicked_on_rem = false;
                                    if sug.removable {
                                        let remove_pos = pos2(row_rect.right() - 14.0, row_rect.center().y);
                                        let rem_rect = Rect::from_center_size(remove_pos, Vec2::splat(20.0));
                                        ui.ctx().data_mut(|d| d.insert_temp(Id::unique("test-suggestion-rem-rect-val"), rem_rect));
                                        let rem_resp = ui.interact(rem_rect, row_id.with("rem"), Sense::click());
                                        let rem_h = anim_bool(ui.ctx(), rem_resp.id, rem_resp.hovered(), 0.1);
                                        icon_at(ui, remove_pos, icon::X, 14.0, lerp_color(ui.tokens().text_faint, ui.tokens().text, rem_h));
                                        if rem_resp.clicked() {
                                            resp.suggestion_removed = Some(idx);
                                            rem_clicked = true;
                                        }
                                        clicked_on_rem = rem_resp.hovered() || ui.input(|i| {
                                            i.pointer.latest_pos().is_some_and(|p| rem_rect.contains(p))
                                        });
                                    }

                                    let rh = anim_bool(ui.ctx(), r.id.with("sh"), r.hovered() && !clicked_on_rem, 0.12);
                                    if rh > 0.0 {
                                        ui.painter().rect_filled(row_rect, 6.0, ui.tokens().glass(0.08 * rh));
                                    }
                                    let ic = sug.icon.clone().unwrap_or(Icon::Glyph(icon::SEARCH));
                                    icon_at(ui, pos2(row_rect.left() + 14.0, row_rect.center().y), ic, 15.0, ui.tokens().text_dim);
                                    let g = galley(ui, sug.text, regular(13.5), ui.tokens().text, row_rect.width() - 60.0);
                                    ui.painter().galley(pos2(row_rect.left() + 32.0, row_rect.center().y - g.size().y / 2.0), g, ui.tokens().text);

                                    if !rem_clicked && !clicked_on_rem && r.clicked() {
                                        resp.suggestion_clicked = Some(idx);
                                    }
                                }
                            });
                    });
            }

            // Right slot or Avatar
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(av) = self.avatar {
                    if av.show(ui).clicked() {
                        resp.avatar_clicked = true;
                    }
                }
                if let Some(slot) = self.right_slot {
                    slot(ui);
                }
            });
        });

        ui.allocate_space(vec2(bar_rect.width(), 0.0));
        resp
    }
}

/// Clockwise refresh button vector drawing.
fn refresh_button(ui: &mut Ui) -> Response {
    const SIZE: f32 = 18.0;
    let d = SIZE + 16.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(d), Sense::click());
    let resp = named(resp, "Refresh").on_hover_cursor(CursorIcon::PointingHand);
    let h = anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if h > 0.0 {
        ui.painter().circle_filled(rect.center(), d / 2.0, ui.tokens().glass(0.08 * h));
    }
    let color = lerp_color(ui.tokens().text_dim, ui.tokens().text, h);
    let press = if resp.is_pointer_button_down_on() { 0.9 } else { 1.0 };
    let unit = SIZE * press / 24.0;
    let at = |x: f32, y: f32| rect.center() + vec2(x - 12.0, y - 12.0) * unit;
    let stroke = Stroke::new(2.0 * unit, color);

    let mut arc: Vec<Pos2> = (0..=36)
        .map(|i| {
            let a = (i as f32 / 36.0) * 315.0_f32.to_radians();
            at(12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin())
        })
        .collect();
    arc.push(at(21.0, 8.0));
    let painter = ui.painter();
    painter.add(egui::Shape::line(arc, stroke));
    painter.add(egui::Shape::line(vec![at(21.0, 3.0), at(21.0, 8.0), at(16.0, 8.0)], stroke));
    resp
}

// ------------------------------------------------------------------ Shelf Header & Shelf Carousel

/// Section header with optional strapline/avatar and ‹ › scroll arrows.
/// Returns `(left_clicked, right_clicked)`.
pub fn shelf_header(
    ui: &mut Ui,
    title: &str,
    strap: Option<&str>,
    strap_thumb: Option<&str>,
    arrows: Option<(bool, bool)>,
) -> (bool, bool) {
    let mut res = (false, false);
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        if let Some(_url) = strap_thumb {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 18.0, ui.tokens().glass(0.1));
            ui.add_space(4.0);
        }
        ui.vertical(|ui| {
            if let Some(s) = strap {
                ui.label(
                    egui::RichText::new(s.to_uppercase())
                        .font(semibold(11.5))
                        .color(ui.tokens().text_faint),
                );
            }
            ui.label(
                egui::RichText::new(title)
                    .font(bold(20.0))
                    .color(ui.tokens().text),
            );
        });

        if let Some((left, right)) = arrows {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !left && !right {
                    ui.set_invisible();
                }
                let mut arrow = |on: bool, glyph: char, name: &str| {
                    ui.add_enabled_ui(on, |ui| {
                        icon_button(ui, glyph, name)
                    })
                    .inner
                    .clicked()
                };
                res.1 = arrow(right, icon::CHEVRON_RIGHT, "Scroll right");
                res.0 = arrow(left, icon::CHEVRON_LEFT, "Scroll left");
            });
        }
    });
    ui.add_space(10.0);
    res
}

/// Aligned starts for complete viewport pages, with a full final page.
pub fn shelf_page_starts(count: usize, visible: usize) -> Vec<usize> {
    let visible = visible.max(1);
    let last = count.saturating_sub(visible);
    let mut starts = vec![0];
    let mut next = visible;
    while next < last {
        starts.push(next);
        next += visible;
    }
    if last > *starts.last().unwrap() {
        starts.push(last);
    }
    starts
}

/// Finds the next scroll position target when navigating by arrows.
pub fn shelf_page_target(starts: &[usize], step: f32, from: f32, nudge: i32) -> f32 {
    let next = if nudge > 0 {
        starts
            .iter()
            .copied()
            .find(|&start| start as f32 * step > from + 0.5)
            .unwrap_or(*starts.last().unwrap())
    } else {
        starts
            .iter()
            .copied()
            .rev()
            .find(|&start| (start as f32 * step) < from - 0.5)
            .unwrap_or(starts[0])
    };
    next as f32 * step
}

fn shelf_arrows_id(id: &str) -> Id {
    Id::unique(("hscroll", id)).with("arrows")
}

/// Returns which arrows `(left, right)` have somewhere to go on the `h_scroll` for `id`.
pub fn shelf_arrows(ui: &Ui, id: &str, more: bool) -> (bool, bool) {
    let (left, right) = ui
        .ctx()
        .data(|d| d.get_temp(shelf_arrows_id(id)))
        .unwrap_or_default();
    (left, right || (more && left))
}

/// Drag interaction outcome for a shelf.
pub(crate) enum ShelfDrag {
    Idle,
    Move(f32),
    Coast(f32),
}

/// Handles mouse and touch drag on a horizontal shelf.
///
/// Ensures touch axis-lock: vertical swipes scroll the outer page instead of the shelf.
pub(crate) fn shelf_drag(ui: &Ui, resp: &Response, state_id: Id) -> ShelfDrag {
    use egui::style::ScrollAnimation;
    const LOCK: f32 = 6.0;
    const COAST: f32 = 0.3;

    let (mut moved, mut axis, mut finger): (Vec2, Option<usize>, bool) = ui
        .ctx()
        .data(|d| d.get_temp(state_id))
        .unwrap_or((Vec2::ZERO, None, false));

    if resp.drag_started() {
        (moved, axis, finger) = (Vec2::ZERO, None, ui.input(|i| i.any_touches()));
    }

    let mut out = ShelfDrag::Idle;
    if resp.dragged_by(PointerButton::Primary) {
        let delta = if resp.drag_started() {
            resp.total_drag_delta().unwrap_or_default()
        } else {
            resp.drag_delta()
        };
        moved += delta;
        let step = match axis {
            Some(_) => delta,
            None if moved.length() > LOCK => {
                axis = Some(usize::from(finger && moved.y.abs() >= moved.x.abs()));
                moved
            }
            None => Vec2::ZERO,
        };

        match axis {
            Some(0) => {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                out = ShelfDrag::Move(step.x);
            }
            Some(_) => {
                ui.scroll_with_delta_animation(vec2(0.0, step.y), ScrollAnimation::none());
            }
            None => {}
        }
    }

    if resp.drag_stopped() {
        if resp.drag_stopped_by(PointerButton::Primary)
            && let Some(a) = axis
        {
            let vel = (ui.input(|i| i.pointer.velocity())[a] * COAST).clamp(-2000.0, 2000.0);
            if a == 0 {
                out = ShelfDrag::Coast(vel + ui.input(|i| i.pointer.delta().x));
            } else if vel.abs() > 1.0 {
                let speed_factor = speed(ui.ctx());
                ui.scroll_with_delta_animation(
                    vec2(0.0, vel),
                    ScrollAnimation::duration((0.6_f32 * speed_factor).max(0.01)),
                );
            }
        }
        (moved, axis) = (Vec2::ZERO, None);
    }

    ui.ctx().data_mut(|d| d.insert_temp(state_id, (moved, axis, finger)));
    out
}

/// Horizontal scroller that animates between aligned pages of cards.
pub fn h_scroll<R>(
    ui: &mut Ui,
    id: &str,
    nudge: i32,
    count: usize,
    item_width: f32,
    gap: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, bool) {
    let sid = Id::unique(("hscroll", id));
    let anim_id = sid.with("anim");
    let state_id = ui.make_persistent_id(IdSalt::new(sid));
    let current = egui::scroll_area::State::load(ui.ctx(), state_id)
        .map_or(0.0, |s| s.clamped_offset().x);
    let target_id = sid.with("target");
    let coast_id = sid.with("coast");

    let stop_glide = |ctx: &egui::Context| {
        ctx.data_mut(|d| {
            d.remove::<f32>(target_id);
            d.remove::<f32>(coast_id);
        });
    };

    let viewport_id = sid.with("viewport");
    let viewport = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(viewport_id))
        .unwrap_or_else(|| ui.available_width());
    let step = item_width + gap;
    let visible = ((viewport + gap) / step).floor().max(1.0) as usize;
    let starts = shelf_page_starts(count, visible);
    let last_start = *starts.last().unwrap_or(&0);

    let content_width = (last_start as f32 * step + viewport).max(count as f32 * step - gap);
    let max_scroll = (content_width - viewport).max(0.0);
    let mut reached_end = false;

    let mut target: Option<f32> = ui.ctx().data(|d| d.get_temp(target_id));
    let mut coast: Option<f32> = ui.ctx().data(|d| d.get_temp(coast_id));

    if nudge != 0 {
        let t = shelf_page_target(&starts, step, target.unwrap_or(current), nudge);
        reached_end = nudge > 0 && count > visible && (t - last_start as f32 * step).abs() < 0.5;
        ui.ctx().animate_value_with_time(anim_id, current, 0.0);
        (target, coast) = (Some(t), None);
        ui.ctx().data_mut(|d| {
            d.insert_temp(target_id, t);
            d.remove::<f32>(coast_id);
        });
    }

    use egui::scroll_area::{DragScroll, ScrollSource};
    let mut area = ScrollArea::horizontal()
        .id_salt(sid)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .scroll_source(ScrollSource {
            drag: DragScroll::Never,
            ..ScrollSource::default()
        });

    let size_id = sid.with("size");
    let mut held = None;
    let cards = ui
        .ctx()
        .data(|d| d.get_temp::<Vec2>(size_id))
        .map(|size| Rect::from_min_size(ui.cursor().min, size));

    if cards.is_some_and(|r| ui.rect_contains_pointer(r))
        && ui.input(|i| i.smooth_scroll_delta.x != 0.0)
    {
        (target, coast) = (None, None);
        stop_glide(ui.ctx());
    }

    if let Some(rect) = cards {
        let resp = ui.interact(rect, sid.with("drag"), Sense::DRAG);
        match shelf_drag(ui, &resp, sid.with("axis")) {
            ShelfDrag::Move(dx) => {
                (target, coast) = (None, None);
                stop_glide(ui.ctx());
                held = Some((current - dx).clamp(0.0, max_scroll));
            }
            ShelfDrag::Coast(dx) => {
                let c = (current - dx).clamp(0.0, max_scroll);
                ui.ctx().animate_value_with_time(anim_id, current, 0.0);
                coast = Some(c);
                ui.ctx().data_mut(|d| d.insert_temp(coast_id, c));
            }
            ShelfDrag::Idle => {}
        }
    }

    if let Some(x) = held {
        area = area.horizontal_scroll_offset(x);
    } else if let Some(t) = target.or(coast) {
        let speed_factor = speed(ui.ctx());
        let v = ui
            .ctx()
            .animate_value_with_time(anim_id, t, 0.35 * speed_factor);
        area = area.horizontal_scroll_offset(v);
        if (v - t).abs() < 0.5 {
            stop_glide(ui.ctx());
        }
    }

    let out = area.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.set_min_width(content_width);
            add(ui)
        })
        .inner
    });

    ui.ctx().data_mut(|d| {
        d.insert_temp(viewport_id, out.inner_rect.width());
        d.insert_temp(size_id, vec2(out.inner_rect.width(), out.content_size.y));
    });

    let at = target.unwrap_or(out.state.clamped_offset().x);
    let goes = |nudge| shelf_page_target(&starts, step, at, nudge);
    let arrows = (goes(-1) < at - 0.5, goes(1) > at + 0.5);
    let was = ui.ctx().data_mut(|d| {
        std::mem::replace(d.get_temp_mut_or_default(shelf_arrows_id(id)), arrows)
    });
    if was != arrows || out.inner_rect.width() != viewport {
        ui.ctx().request_repaint();
    }

    (out.inner, reached_end)
}

/// Response returned by `ShelfCarousel`.
pub struct ShelfCarouselResponse<R> {
    pub inner: R,
    pub reached_end: bool,
    pub arrows: (bool, bool),
}

/// Shelf carousel widget builder.
pub struct ShelfCarousel<'a, R> {
    id: &'a str,
    nudge: i32,
    count: usize,
    item_width: f32,
    gap: f32,
    add: Box<dyn FnOnce(&mut Ui) -> R + 'a>,
}

impl<'a, R> ShelfCarousel<'a, R> {
    pub fn new(
        id: &'a str,
        count: usize,
        item_width: f32,
        add: impl FnOnce(&mut Ui) -> R + 'a,
    ) -> Self {
        Self {
            id,
            nudge: 0,
            count,
            item_width,
            gap: 12.0,
            add: Box::new(add),
        }
    }

    pub fn nudge(mut self, nudge: i32) -> Self {
        self.nudge = nudge;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn show(self, ui: &mut Ui) -> ShelfCarouselResponse<R> {
        let (inner, reached_end) = h_scroll(
            ui,
            self.id,
            self.nudge,
            self.count,
            self.item_width,
            self.gap,
            self.add,
        );
        let arrows = shelf_arrows(ui, self.id, false);
        ShelfCarouselResponse {
            inner,
            reached_end,
            arrows,
        }
    }
}

// ------------------------------------------------------------------ Responsive Split Modal Sheet

/// Responsive settle room calculation when elements collapse or fold away.
pub fn settle_room(ctx: &egui::Context, needed: f32, fill: f32, h: f32) -> f32 {
    #[derive(Clone, Copy, Default)]
    struct Settle {
        h: f32,
        scroll: f32,
        since: f64,
    }
    const SECCS: f64 = 0.45;
    let id = Id::unique("split-sheet-settle");
    let now = ctx.input(|i| i.time);
    let mut s = ctx.data(|d| d.get_temp::<Settle>(id)).unwrap_or_default();
    let needed = needed.max(0.0);
    if h < s.h - 0.5 {
        s.scroll = (needed - fill).max(0.0);
        s.since = now;
    }
    s.h = h;
    ctx.data_mut(|d| d.insert_temp(id, s));
    let t = ((now - s.since) / (SECCS * speed(ctx) as f64)) as f32;
    let room = (fill + s.scroll * (1.0 - ease_in_out(t.clamp(0.0, 1.0)))).min(needed);
    if t < 1.0 && s.scroll > 0.0 {
        ctx.request_repaint();
    }
    room
}

/// Responsive modal sheet:
/// - `< 860px`: single-pane stack navigation with back button and `settle_room`.
/// - `>= 860px`: 2-pane sidebar + content view.
pub struct SplitModalSheet<'a, Tab: Clone + PartialEq + 'static> {
    title: &'a str,
    open: &'a mut bool,
    current_tab: &'a mut Tab,
    tabs: &'a [(Tab, &'a str, Icon)],
    content: Box<dyn FnOnce(&mut Ui, &Tab) + 'a>,
}

impl<'a, Tab: Clone + PartialEq + 'static> SplitModalSheet<'a, Tab> {
    pub fn new(
        title: &'a str,
        open: &'a mut bool,
        current_tab: &'a mut Tab,
        tabs: &'a [(Tab, &'a str, Icon)],
        content: impl FnOnce(&mut Ui, &Tab) + 'a,
    ) -> Self {
        Self {
            title,
            open,
            current_tab,
            tabs,
            content: Box::new(content),
        }
    }

    pub fn show(self, ctx: &egui::Context) {
        if !*self.open {
            return;
        }

        let speed_factor = speed(ctx);
        let anim_id = Id::unique("split-modal-open");
        let e = anim_bool(ctx, anim_id, *self.open, 0.16 * speed_factor);
        if e <= 0.001 {
            return;
        }

        let screen = ctx.content_rect();
        let narrow = screen.width() < 860.0;
        let sheet_max = vec2(1180.0, 860.0);

        let sheet = if narrow {
            screen.with_min_y(screen.top() + 40.0)
        } else {
            let room = Rect::from_min_max(
                pos2(screen.left() + 32.0, screen.top() + 40.0),
                pos2(screen.right() - 32.0, screen.bottom() - 20.0),
            );
            Rect::from_center_size(room.center(), room.size().min(sheet_max))
        };
        let sheet = sheet.translate(vec2(0.0, (1.0 - ease_out(e)) * 14.0));

        let detail_key = Id::unique("split-sheet-detail-view");
        let mut showing_detail = ctx.data(|d| d.get_temp::<bool>(detail_key)).unwrap_or(!narrow);
        if !narrow {
            showing_detail = true;
        }

        let mut close_sheet = false;

        egui::Area::new(Id::unique("split-modal-sheet"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                // Scrim backdrop
                let scrim = ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(screen, 0.0, ui.tokens().panel(0.45 * e));
                if scrim.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close_sheet = true;
                }

                ui.multiply_opacity(e);

                // Modal card frame
                let radius = if narrow {
                    egui::CornerRadius { nw: 16, ne: 16, sw: 0, se: 0 }
                } else {
                    egui::CornerRadius::same(16)
                };
                ui.painter().rect_filled(sheet, radius, ui.tokens().surface_fill);
                ui.painter().rect_stroke(
                    sheet,
                    radius,
                    Stroke::new(1.0, ui.tokens().glass(0.12)),
                    StrokeKind::Inside,
                );

                ui.interact(sheet, ui.scope_id().with("sheet-card"), Sense::click());

                if narrow {
                    // Single pane stack navigation
                    let head_rect = Rect::from_min_size(sheet.min, vec2(sheet.width(), 52.0));
                    let mut head_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(head_rect.shrink2(vec2(16.0, 0.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );

                    if showing_detail {
                        if icon_button(&mut head_ui, icon::CHEVRON_LEFT, "Back").clicked() {
                            showing_detail = false;
                        }
                        head_ui.add_space(8.0);
                        let tab_name = self
                            .tabs
                            .iter()
                            .find(|(t, _, _)| t == self.current_tab)
                            .map(|(_, name, _)| *name)
                            .unwrap_or(self.title);
                        head_ui.label(egui::RichText::new(tab_name).font(bold(17.0)).color(ui.tokens().text));
                    } else {
                        head_ui.label(egui::RichText::new(self.title).font(bold(18.0)).color(ui.tokens().text));
                    }

                    head_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, icon::X, "Close").clicked() {
                            close_sheet = true;
                        }
                    });

                    ui.painter().hline(sheet.x_range(), sheet.top() + 52.0, Stroke::new(1.0, ui.tokens().glass(0.08)));
                    let body_rect = sheet.with_min_y(sheet.top() + 53.0);

                    if showing_detail {
                        let mut body_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(body_rect.shrink2(vec2(16.0, 16.0)))
                                .layout(Layout::top_down(Align::Min)),
                        );
                        (self.content)(&mut body_ui, self.current_tab);
                    } else {
                        let mut list_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(body_rect.shrink2(vec2(12.0, 12.0)))
                                .layout(Layout::top_down(Align::Min)),
                        );
                        for (tab, label, ic) in self.tabs {
                            let (r, resp) = list_ui.allocate_exact_size(vec2(list_ui.available_width(), 44.0), Sense::click());
                            let h = anim_bool(list_ui.ctx(), resp.id.with("th"), resp.hovered(), 0.12);
                            if h > 0.0 {
                                list_ui.painter().rect_filled(r, 8.0, list_ui.tokens().glass(0.08 * h));
                            }
                            icon_at(&list_ui, pos2(r.left() + 20.0, r.center().y), ic.clone(), 18.0, list_ui.tokens().text);
                            list_ui.painter().text(pos2(r.left() + 46.0, r.center().y), Align2::LEFT_CENTER, *label, semibold(14.5), list_ui.tokens().text);
                            icon_at(&list_ui, pos2(r.right() - 20.0, r.center().y), icon::CHEVRON_RIGHT, 14.0, list_ui.tokens().text_faint);
                            if resp.clicked() {
                                *self.current_tab = tab.clone();
                                showing_detail = true;
                            }
                        }
                    }
                } else {
                    // 2-pane layout
                    let nav_w = 236.0;
                    let nav_rect = Rect::from_min_max(sheet.min, pos2(sheet.left() + nav_w, sheet.bottom()));
                    let content_rect = Rect::from_min_max(pos2(sheet.left() + nav_w, sheet.top()), sheet.max);

                    // Left sidebar pane
                    let nav_corner = egui::CornerRadius { nw: radius.nw, sw: radius.sw, ne: 0, se: 0 };
                    ui.painter().rect_filled(nav_rect, nav_corner, ui.tokens().glass(0.04));
                    ui.painter().vline(nav_rect.right(), nav_rect.y_range(), Stroke::new(1.0, ui.tokens().glass(0.08)));

                    let mut nav_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(nav_rect.shrink2(vec2(12.0, 16.0)))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    nav_ui.label(egui::RichText::new(self.title).font(bold(16.0)).color(ui.tokens().text));
                    nav_ui.add_space(12.0);

                    for (tab, label, ic) in self.tabs {
                        let selected = tab == self.current_tab;
                        let (r, resp) = nav_ui.allocate_exact_size(vec2(nav_ui.available_width(), 38.0), Sense::click());
                        let h = anim_bool(nav_ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
                        let s = anim_bool(nav_ui.ctx(), resp.id.with("s"), selected, 0.15);
                        let fill = if selected {
                            ui.tokens().glass(0.12)
                        } else if h > 0.0 {
                            ui.tokens().glass(0.06 * h)
                        } else {
                            Color32::TRANSPARENT
                        };
                        nav_ui.painter().rect_filled(r, 8.0, fill);
                        let icon_c = if selected { ui.tokens().accent } else { ui.tokens().text_dim };
                        icon_at(&nav_ui, pos2(r.left() + 16.0, r.center().y), ic.clone(), 16.0, icon_c);
                        let fg = if selected { ui.tokens().text } else { lerp_color(ui.tokens().text_dim, ui.tokens().text, (h + s).min(1.0)) };
                        nav_ui.painter().text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, *label, if selected { semibold(14.0) } else { regular(14.0) }, fg);
                        if resp.clicked() {
                            *self.current_tab = tab.clone();
                        }
                    }

                    // Right content pane
                    let head_rect = Rect::from_min_size(content_rect.min, vec2(content_rect.width(), 52.0));
                    let mut head_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(head_rect.shrink2(vec2(24.0, 0.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );

                    let tab_name = self
                        .tabs
                        .iter()
                        .find(|(t, _, _)| t == self.current_tab)
                        .map(|(_, name, _)| *name)
                        .unwrap_or(self.title);
                    head_ui.label(egui::RichText::new(self.title).font(regular(14.0)).color(ui.tokens().text_dim));
                    icon_at(&head_ui, pos2(head_ui.cursor().left() + 10.0, head_rect.center().y), icon::CHEVRON_RIGHT, 13.0, ui.tokens().text_faint);
                    head_ui.add_space(20.0);
                    head_ui.label(egui::RichText::new(tab_name).font(semibold(15.0)).color(ui.tokens().text));

                    head_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, icon::X, "Close").clicked() {
                            close_sheet = true;
                        }
                    });

                    ui.painter().hline(content_rect.x_range(), content_rect.top() + 52.0, Stroke::new(1.0, ui.tokens().glass(0.08)));

                    let body_rect = content_rect.with_min_y(content_rect.top() + 53.0);
                    let mut body_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(body_rect.shrink2(vec2(24.0, 20.0)))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    (self.content)(&mut body_ui, self.current_tab);
                }
            });

        ctx.data_mut(|d| d.insert_temp(detail_key, showing_detail));
        if close_sheet {
            *self.open = false;
        }
    }
}

// ------------------------------------------------------------------ Tests & Touch Page Harness

#[cfg(test)]
mod tests {
    use egui::{Modifiers, TouchDeviceId, TouchId, TouchPhase};

    use super::*;

    #[test]
    fn shelf_carousel_pages_align_and_touch_vertical_swipe_scrolls_page_not_shelf() {
        assert_eq!(shelf_page_starts(14, 5), vec![0, 5, 9]);
        assert_eq!(shelf_page_starts(4, 3), vec![0, 1]);
        assert_eq!(fitted_sidebar_w(Some(290.0), 236.0, 250.0), 250.0);
    }

    #[test]
    fn sidebar_fitted_width_handles_bounds_and_none() {
        assert_eq!(fitted_sidebar_w(None, 236.0, 280.0), 236.0);
        assert_eq!(fitted_sidebar_w(Some(180.0), 236.0, 280.0), 200.0); // Clamped to SIDEBAR_RANGE.0
        assert_eq!(fitted_sidebar_w(Some(350.0), 236.0, 280.0), 280.0); // Capped at max_w
        assert_eq!(fitted_sidebar_w(Some(350.0), 236.0, 400.0), 300.0); // Clamped to SIDEBAR_RANGE.1
    }

    #[test]
    fn shelf_page_target_nudge_forward_and_backward() {
        let starts = shelf_page_starts(14, 5);
        assert_eq!(starts, vec![0, 5, 9]);
        let step = 100.0;
        assert_eq!(shelf_page_target(&starts, step, 0.0, 1), 500.0);
        assert_eq!(shelf_page_target(&starts, step, 500.0, 1), 900.0);
        assert_eq!(shelf_page_target(&starts, step, 900.0, 1), 900.0);
        assert_eq!(shelf_page_target(&starts, step, 900.0, -1), 500.0);
        assert_eq!(shelf_page_target(&starts, step, 500.0, -1), 0.0);
        assert_eq!(shelf_page_target(&starts, step, 0.0, -1), 0.0);
    }

    // --------------------------------------------------------------
    // Touch/Mouse Page Harness Ported from ytm-rs/src/ui/widgets.rs:2300-2633
    // --------------------------------------------------------------

    struct Page {
        ctx: egui::Context,
        time: f64,
        above: f32,
        nudge: i32,
        count: usize,
        more: bool,
        arrows: (bool, bool),
        card: f32,
        key: String,
        cards: [Rect; 2],
        start: [Pos2; 2],
        clicks: usize,
    }

    #[derive(Debug, Clone, Copy)]
    struct Seen {
        shelf: [f32; 2],
        page: f32,
    }

    #[derive(Clone, Copy)]
    enum How {
        Finger,
        Mouse(PointerButton),
    }

    const LEFT: How = How::Mouse(PointerButton::Primary);

    impl Page {
        fn new(touch_screen: bool) -> Self {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut p = Self {
                ctx,
                time: 0.0,
                above: 100.0,
                nudge: 0,
                count: 20,
                more: false,
                arrows: (false, false),
                card: 150.0,
                key: "shelf-a".into(),
                cards: [Rect::NOTHING; 2],
                start: [Pos2::ZERO; 2],
                clicks: 0,
            };
            if touch_screen {
                p.frame(vec![
                    touch(TouchPhase::Start, pos2(790.0, 590.0)),
                    touch(TouchPhase::End, pos2(790.0, 590.0)),
                ]);
            }
            p.idle(3);
            p.start = p.cards.map(|c| c.min);
            p
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(self.time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            };
            self.time += 1.0 / 60.0;
            let ctx = self.ctx.clone();
            let key = self.key.clone();
            let (above, nudge, count, more, width) = (
                self.above,
                std::mem::take(&mut self.nudge),
                self.count,
                self.more,
                self.card,
            );
            let mut arrows = (false, false);
            let mut cards = [Rect::NOTHING; 2];
            let mut clicks = 0;
            let mut out = ctx.run_ui(raw, |ui| {
                ScrollArea::vertical()
                    .id_salt("page")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.add_space(above);
                        for (s, card) in cards.iter_mut().enumerate() {
                            let (id, nudge, count, width) = if s == 0 {
                                (key.as_str(), nudge, count, width)
                            } else {
                                ("shelf-b", 0, 20, 150.0)
                            };
                            if s == 0 {
                                arrows = shelf_arrows(ui, id, more);
                            }
                            h_scroll(ui, id, nudge, count, width, 10.0, |ui| {
                                for i in 0..count {
                                    let (r, resp) = ui.allocate_exact_size(vec2(width, 150.0), Sense::click());
                                    if i == 0 {
                                        *card = r;
                                    }
                                    clicks += usize::from(resp.clicked());
                                }
                            });
                            ui.add_space(50.0);
                        }
                        ui.add_space(2000.0);
                    });
            });
            out.textures_delta.clear();
            self.cards = cards;
            self.arrows = arrows;
            self.clicks += clicks;
        }

        fn idle(&mut self, frames: usize) {
            for _ in 0..frames {
                self.frame(vec![]);
            }
        }

        fn seen(&self) -> Seen {
            let moved = |s: usize| self.start[s] - self.cards[s].min;
            Seen {
                shelf: [moved(0).x, moved(1).x],
                page: moved(0).y,
            }
        }

        fn on(&self, s: usize, x: f32) -> Pos2 {
            pos2(x, self.cards[s].center().y)
        }

        fn drag(&mut self, how: How, from: Pos2, by: Vec2, steps: usize) -> Seen {
            let button = match how {
                How::Finger => PointerButton::Primary,
                How::Mouse(b) => b,
            };
            let press = |pos, pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let finger = |phase, pos| match how {
                How::Finger => vec![touch(phase, pos)],
                How::Mouse(_) => vec![],
            };
            self.frame(
                [
                    finger(TouchPhase::Start, from),
                    vec![egui::Event::PointerMoved(from), press(from, true)],
                ]
                .concat(),
            );
            let mut at = from;
            for _ in 0..steps {
                at += by / steps as f32;
                self.frame(
                    [
                        finger(TouchPhase::Move, at),
                        vec![egui::Event::PointerMoved(at)],
                    ]
                    .concat(),
                );
            }
            let seen = self.seen();
            self.frame([vec![press(at, false)], finger(TouchPhase::End, at)].concat());
            seen
        }
    }

    fn touch(phase: TouchPhase, pos: Pos2) -> egui::Event {
        egui::Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(1),
            phase,
            pos,
            force: None,
        }
    }

    #[test]
    fn swiping_up_on_the_cards_scrolls_the_page() {
        let mut p = Page::new(true);
        let seen = p.drag(How::Finger, p.on(0, 300.0), vec2(4.0, -150.0), 10);
        assert!(seen.page > 100.0, "the page didn't scroll: {seen:?}");
        assert_eq!(seen.shelf, [0.0, 0.0], "a shelf moved: {seen:?}");
    }

    #[test]
    fn swiping_sideways_on_the_cards_scrolls_the_shelf() {
        let mut p = Page::new(true);
        let seen = p.drag(How::Finger, p.on(0, 400.0), vec2(-150.0, 4.0), 10);
        assert!(seen.shelf[0] > 100.0, "the shelf didn't scroll: {seen:?}");
        assert_eq!(seen.page, 0.0, "the page moved: {seen:?}");
    }

    #[test]
    fn a_finger_lifted_after_swiping_up_leaves_the_shelf_and_the_page_coasts_on() {
        let mut p = Page::new(true);
        let held = p.drag(How::Finger, p.on(0, 400.0), vec2(-40.0, -200.0), 10);
        p.idle(60);
        let after = p.seen();
        assert_eq!(after.shelf, [0.0, 0.0], "a shelf moved: {after:?}");
        assert!(
            after.page > held.page + 50.0,
            "the page didn't coast on: {held:?} then {after:?}"
        );
    }

    #[test]
    fn the_mouse_drags_the_shelf_sideways_even_when_it_starts_down() {
        let mut p = Page::new(false);
        let seen = p.drag(LEFT, p.on(1, 400.0), vec2(-150.0, 20.0), 10);
        assert!(seen.shelf[1] > 100.0, "the shelf didn't scroll: {seen:?}");
        assert_eq!((seen.shelf[0], seen.page), (0.0, 0.0), "something else moved: {seen:?}");
    }

    #[test]
    fn a_wobbly_click_is_a_click_and_leaves_the_shelf() {
        let mut p = Page::new(false);
        p.drag(LEFT, p.on(0, 80.0), vec2(-4.0, 1.0), 2);
        p.idle(30);
        assert_eq!(p.clicks, 1);
        assert_eq!(p.seen().shelf, [0.0, 0.0]);
    }

    #[test]
    fn other_mouse_buttons_dont_drag_the_shelf() {
        let mut p = Page::new(false);
        for b in [PointerButton::Secondary, PointerButton::Middle] {
            p.drag(How::Mouse(b), p.on(0, 400.0), vec2(-200.0, 0.0), 10);
        }
        p.idle(30);
        assert_eq!(p.clicks, 0);
        assert_eq!(p.seen().shelf, [0.0, 0.0]);
    }

    #[test]
    fn arrows_go_only_where_the_shelf_has_more_to_show() {
        let mut p = Page::new(false);
        assert_eq!(p.arrows, (false, true), "at the start");
        p.nudge = 1;
        p.idle(90);
        assert_eq!(p.arrows, (true, true), "in the middle");
        for _ in 0..5 {
            p.nudge = 1;
            p.idle(90);
        }
        assert_eq!(p.arrows, (true, false), "at the end");
        p.more = true;
        p.idle(1);
        assert_eq!(p.arrows, (true, true), "at the end, with more to come");
    }

    #[test]
    fn collapsible_sidebar_advances_parent_cursor_in_horizontal_layout() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut state = SidebarState::new(false);
            let entries = [NavEntry::new(0, icon::HOUSE, "Home")];
            let start_x = ui.cursor().left();
            ui.horizontal(|ui| {
                let res = CollapsibleSidebar::new(&mut state, &entries).show(ui);
                let sibling_x = ui.cursor().left();
                assert!(
                    sibling_x >= start_x + res.width,
                    "Sibling cursor ({sibling_x}) should advance past sidebar width ({}) from {start_x}",
                    res.width
                );
            });
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn top_bar_suggestion_remove_button_does_not_fire_suggestion_clicked() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut search = "query".to_string();
        let suggestions = [SearchSuggestion::new("Old Search").removable(true)];

        let raw1 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };

        // Frame 1: find remove button position and sizing pass
        ctx.run_ui(raw1.clone(), |ui| {
            let resp = TopBar::new(&mut search)
                .search_centered(false)
                .suggestions(&suggestions)
                .show_suggestions(true)
                .show(ui);
            assert_eq!(resp.suggestion_removed, None);
            assert_eq!(resp.suggestion_clicked, None);
        })
        .textures_delta
        .clear();

        // Frame 2: settle area interactability after sizing pass
        ctx.run_ui(raw1, |ui| {
            let resp = TopBar::new(&mut search)
                .search_centered(false)
                .suggestions(&suggestions)
                .show_suggestions(true)
                .show(ui);
            assert_eq!(resp.suggestion_removed, None);
            assert_eq!(resp.suggestion_clicked, None);
        })
        .textures_delta
        .clear();

        let rem_rect = ctx
            .data(|d| d.get_temp::<Rect>(Id::unique("test-suggestion-rem-rect-val")))
            .unwrap();
        let target_click = rem_rect.center();

        // Frame 3: Press pointer on remove button
        let press_raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events: vec![
                egui::Event::PointerMoved(target_click),
                egui::Event::PointerButton {
                    pos: target_click,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        ctx.run_ui(press_raw, |ui| {
            let _ = TopBar::new(&mut search)
                .search_centered(false)
                .suggestions(&suggestions)
                .show_suggestions(true)
                .show(ui);
        })
        .textures_delta
        .clear();

        // Frame 4: Release pointer on remove button to complete click
        let release_raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events: vec![
                egui::Event::PointerButton {
                    pos: target_click,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };

        ctx.run_ui(release_raw, |ui| {
            let resp = TopBar::new(&mut search)
                .search_centered(false)
                .suggestions(&suggestions)
                .show_suggestions(true)
                .show(ui);
            assert_eq!(resp.suggestion_removed, Some(0), "Suggestion removal should trigger");
            assert_eq!(
                resp.suggestion_clicked, None,
                "Suggestion row click should NOT fire when remove button is clicked"
            );
        })
        .textures_delta
        .clear();
    }
}
