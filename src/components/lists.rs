// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Virtualized lists, media rows, multiple selection, and drag-and-drop row reordering.

use std::collections::HashSet;

use egui::{
    Align2, Color32, CursorIcon, Id, LayerId, Modifiers, Order, PointerButton, Pos2, Rangef,
    Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::components::badges::{PlayingEqualizer, title_with_badge};
use crate::components::cards::CardImage;
use crate::components::inputs::Checkbox;
use crate::components::menus::right_click_menu;
use crate::components::tooltips::{TextLink, linked_text};
use crate::theme::ThemeUiExt;
use crate::theme::animations::anim_bool;
use crate::theme::colors::{lerp_color, with_alpha};
use crate::theme::typography::{regular, semibold};
use crate::utils::icons::{icon, icon_at, paint_dislike, paint_heart};
use crate::utils::input::{focus_ring, named, pointer_on};
use crate::utils::text::{galley, is_elided, time_galley, tip_if_elided};

// ------------------------------------------------------------------ Virtualized Row Rendering

/// Renders a virtualized list of rows, only creating the rows visible in the viewport.
///
/// Guards against `count == 0` and non-positive or non-finite `row_h`.
pub fn visible_rows(ui: &mut Ui, count: usize, row_h: f32, row: impl FnMut(&mut Ui, usize)) {
    visible_rows_gap(ui, count, row_h, 0, 0.0, row);
}

/// Renders a virtualized list of rows with an extra `gap` below row `after`.
///
/// Guards against `count == 0` and non-positive or non-finite `row_h` / `gap`.
pub fn visible_rows_gap(
    ui: &mut Ui,
    count: usize,
    row_h: f32,
    after: usize,
    gap: f32,
    mut row: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let h = if row_h > 0.0 && row_h.is_finite() {
        row_h
    } else {
        ui.preset().app.row_look.height.max(1.0)
    };
    let gap = if gap.is_finite() && gap > 0.0 && after < count {
        gap
    } else {
        0.0
    };

    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    let below = (after + 1) as f32;
    let f = (clip.top() - top) / h;
    let first = if f < below {
        f.floor()
    } else {
        ((clip.top() - top - gap) / h).floor().max(below)
    };
    let first = (first.max(0.0) as usize).min(count);
    let last = ((((clip.bottom() - top) / h).ceil().max(0.0)) as usize + 1).clamp(first, count);

    ui.add_space(first as f32 * h + if first > after { gap } else { 0.0 });
    for i in first..last {
        ui.push_id(i, |ui| row(ui, i));
        if i == after && gap > 0.0 {
            ui.add_space(gap);
        }
    }
    ui.add_space((count - last) as f32 * h + if last <= after { gap } else { 0.0 });
}

// ------------------------------------------------------------------ Rating State & Media Row

/// Song or media rating state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RatingState {
    #[default]
    None,
    Indifferent,
    Liked,
    Disliked,
}

impl RatingState {
    pub fn is_liked(&self) -> bool {
        matches!(self, Self::Liked)
    }

    pub fn is_disliked(&self) -> bool {
        matches!(self, Self::Disliked)
    }
}

/// Leading visual element for a `MediaRow`.
#[derive(Clone)]
pub enum MediaRowLeading<'a> {
    Index(usize),
    Image(CardImage<'a>),
}

/// Properties configuring a `MediaRow`.
pub struct MediaRowProps<'a> {
    pub leading: Option<MediaRowLeading<'a>>,
    pub title: &'a str,
    pub badge: Option<char>,
    pub subtitle: Option<&'a str>,
    pub links: &'a [TextLink<'a>],
    pub secondary_columns: &'a [&'a str],
    pub right_text: Option<&'a str>,
    pub right_duration: Option<f32>,
    pub current: bool,
    pub playing: bool,
    pub liked: Option<RatingState>,
    pub selected: Option<bool>,
    pub removable_on_hover: bool,
}

impl<'a> Default for MediaRowProps<'a> {
    fn default() -> Self {
        Self {
            leading: None,
            title: "",
            badge: None,
            subtitle: None,
            links: &[],
            secondary_columns: &[],
            right_text: None,
            right_duration: None,
            current: false,
            playing: false,
            liked: None,
            selected: None,
            removable_on_hover: false,
        }
    }
}

/// Response returned by showing a `MediaRow`.
#[derive(Clone, Debug)]
pub struct MediaRowResponse {
    pub response: Response,
    pub clicked: bool,
    pub double_clicked: bool,
    pub rating_toggled: Option<RatingState>,
    pub link_clicked: Option<usize>,
    pub column_clicked: Option<usize>,
    pub remove_clicked: bool,
}

/// Media row builder widget.
pub struct MediaRow<'a> {
    props: MediaRowProps<'a>,
    context_menu: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
}

impl<'a> MediaRow<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            props: MediaRowProps {
                title,
                ..Default::default()
            },
            context_menu: None,
        }
    }

    pub fn index(mut self, idx: usize) -> Self {
        self.props.leading = Some(MediaRowLeading::Index(idx));
        self
    }

    pub fn image(mut self, img: CardImage<'a>) -> Self {
        self.props.leading = Some(MediaRowLeading::Image(img));
        self
    }

    pub fn badge(mut self, badge: char) -> Self {
        self.props.badge = Some(badge);
        self
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.props.subtitle = Some(subtitle);
        self
    }

    pub fn links(mut self, links: &'a [TextLink<'a>]) -> Self {
        self.props.links = links;
        self
    }

    pub fn secondary(mut self, columns: &'a [&'a str]) -> Self {
        self.props.secondary_columns = columns;
        self
    }

    pub fn right_text(mut self, text: &'a str) -> Self {
        self.props.right_text = Some(text);
        self
    }

    pub fn duration(mut self, secs: f32) -> Self {
        self.props.right_duration = Some(secs);
        self
    }

    pub fn current(mut self, current: bool) -> Self {
        self.props.current = current;
        self
    }

    pub fn playing(mut self, playing: bool) -> Self {
        self.props.playing = playing;
        self
    }

    pub fn liked(mut self, liked: RatingState) -> Self {
        self.props.liked = Some(liked);
        self
    }

    pub fn selected(mut self, selected: Option<bool>) -> Self {
        self.props.selected = selected;
        self
    }

    pub fn removable_on_hover(mut self, removable: bool) -> Self {
        self.props.removable_on_hover = removable;
        self
    }

    pub fn context_menu(mut self, menu: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.context_menu = Some(Box::new(menu));
        self
    }

    pub fn show(self, ui: &mut Ui) -> MediaRowResponse {
        let (mut resp, row_resp) = media_row_internal(ui, &self.props);
        if let Some(menu) = self.context_menu {
            right_click_menu(&row_resp).show(menu);
        }
        resp.response = row_resp;
        resp
    }
}

/// Shows a media row with the specified properties.
pub fn media_row<'a>(ui: &mut Ui, props: MediaRowProps<'a>) -> MediaRowResponse {
    let (mut res, resp) = media_row_internal(ui, &props);
    res.response = resp;
    res
}

fn media_row_internal(ui: &mut Ui, props: &MediaRowProps<'_>) -> (MediaRowResponse, Response) {
    let row_look = &ui.preset().app.row_look;
    let height = row_look.height.max(40.0);
    let (rect, base_resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let resp = named(base_resp, props.title).on_hover_cursor(CursorIcon::PointingHand);

    let hovered = pointer_on(&resp) && ui.ctx().dragged_id().is_none();
    let h = anim_bool(ui.ctx(), resp.id.with("h"), hovered, 0.15);
    let accent = ui.tokens().accent;
    let radius = row_look.radius;

    // Row background highlighting
    if props.selected == Some(true) {
        ui.painter().rect_filled(rect, radius, with_alpha(accent, 0.14));
    } else if props.current {
        let fill = with_alpha(accent, 0.12 + 0.05 * h);
        ui.painter().rect_filled(rect, radius, fill);
        if row_look.current_bar > 0.0 {
            let bar_rect = Rect::from_min_size(rect.min, vec2(row_look.current_bar, rect.height()));
            ui.painter().rect_filled(bar_rect, row_look.current_bar / 2.0, accent);
        }
    } else if h > 0.0 {
        ui.painter().rect_filled(rect, radius, ui.tokens().glass(0.08 * h));
    }

    focus_ring(ui, &resp, rect, radius);

    let mut cursor_x = rect.left() + row_look.pad.max(8.0);
    let cy = rect.center().y;

    // Checkbox if in multi-selection mode
    if let Some(mut checked) = props.selected {
        let cb_rect = Rect::from_center_size(pos2(cursor_x + 8.0, cy), Vec2::splat(18.0));
        let mut cb_ui = ui.new_child(egui::UiBuilder::new().max_rect(cb_rect));
        let _ = Checkbox::new(&mut checked, "").show(&mut cb_ui);
        cursor_x += 28.0;
    }

    // Leading index, cover image, or playing equalizer
    match &props.leading {
        Some(MediaRowLeading::Index(idx)) => {
            let slot = Rect::from_center_size(pos2(cursor_x + 10.0, cy), vec2(22.0, 22.0));
            if props.current && props.playing {
                let _ = PlayingEqualizer::new(true)
                    .size(vec2(16.0, 14.0))
                    .color(accent)
                    .show(ui);
            } else if hovered {
                crate::components::buttons::play_triangle(ui, slot.center() + vec2(1.0, 0.0), 5.5, ui.tokens().text);
            } else {
                ui.painter().text(
                    slot.center(),
                    Align2::CENTER_CENTER,
                    idx.to_string(),
                    regular(13.5),
                    ui.tokens().text_dim,
                );
            }
            cursor_x += 30.0;
        }
        Some(MediaRowLeading::Image(img)) => {
            let thumb_size = row_look.thumb_px.max(32.0).min(rect.height() - 8.0);
            let img_rect = Rect::from_center_size(pos2(cursor_x + thumb_size / 2.0, cy), Vec2::splat(thumb_size));
            crate::components::cards::paint_cover_image(ui, img_rect, img, 4.0, 1.0, icon::MUSIC);

            if props.current && props.playing {
                ui.painter().rect_filled(img_rect, 4.0, ui.tokens().panel(0.4));
                let _ = PlayingEqualizer::new(true)
                    .size(vec2(18.0, 16.0))
                    .color(Color32::WHITE)
                    .show(ui);
            }
            cursor_x += thumb_size + 12.0;
        }
        None => {}
    }

    // Right-hand reserve for duration, rating, remove button
    let mut right_x = rect.right() - 12.0;
    let mut remove_clicked = false;
    let mut rating_toggled = None;

    if props.removable_on_hover && hovered {
        let remove_rect = Rect::from_center_size(pos2(right_x - 10.0, cy), Vec2::splat(22.0));
        let rem_resp = ui.interact(remove_rect, resp.id.with("rem"), Sense::click());
        let rem_h = anim_bool(ui.ctx(), rem_resp.id, rem_resp.hovered(), 0.1);
        icon_at(ui, remove_rect.center(), icon::X, 14.0, lerp_color(ui.tokens().text_dim, ui.tokens().text, rem_h));
        if rem_resp.clicked() {
            remove_clicked = true;
        }
        right_x -= 28.0;
    }

    // Right duration / text
    if let Some(dur) = props.right_duration {
        let mins = (dur as u32) / 60;
        let secs = (dur as u32) % 60;
        let dur_str = format!("{mins}:{secs:02}");
        let dur_g = time_galley(ui, &dur_str, regular(13.0), ui.tokens().text_dim);
        ui.painter().galley(
            pos2(right_x - dur_g.size().x, cy - dur_g.size().y / 2.0),
            dur_g.clone(),
            ui.tokens().text_dim,
        );
        right_x -= dur_g.size().x + 16.0;
    } else if let Some(rt) = props.right_text {
        let rg = galley(ui, rt, regular(13.0), ui.tokens().text_dim, 120.0);
        ui.painter().galley(
            pos2(right_x - rg.size().x, cy - rg.size().y / 2.0),
            rg.clone(),
            ui.tokens().text_dim,
        );
        right_x -= rg.size().x + 16.0;
    }

    // Rating Heart / Dislike Icon
    if let Some(rating) = props.liked {
        let heart_rect = Rect::from_center_size(pos2(right_x - 10.0, cy), Vec2::splat(22.0));
        let heart_resp = ui.interact(heart_rect, resp.id.with("rate"), Sense::click());
        let rh = anim_bool(ui.ctx(), heart_resp.id, heart_resp.hovered(), 0.1);

        let heart_color = if rating == RatingState::Liked {
            accent
        } else if rating == RatingState::Disliked {
            Color32::from_rgb(239, 68, 68)
        } else {
            lerp_color(ui.tokens().text_faint, ui.tokens().text, rh)
        };

        if rating == RatingState::Disliked {
            paint_dislike(ui, heart_rect.center(), 14.0, true, heart_color);
        } else {
            paint_heart(
                ui,
                heart_rect.center(),
                14.0,
                if rating == RatingState::Liked { 1.0 } else { 0.0 },
                heart_color,
                if rating == RatingState::Liked { heart_color } else { Color32::TRANSPARENT },
            );
        }

        if heart_resp.clicked() {
            rating_toggled = match rating {
                RatingState::Liked => Some(RatingState::Indifferent),
                RatingState::Indifferent | RatingState::None => Some(RatingState::Liked),
                RatingState::Disliked => Some(RatingState::Indifferent),
            };
        }
        right_x -= 28.0;
    }

    // Secondary columns layout when row has room (e.g. rect.width() >= 520.0)
    let mut column_clicked = None;
    if rect.width() >= 520.0 && !props.secondary_columns.is_empty() {
        let num_cols = props.secondary_columns.len() as f32;
        let col_w = ((right_x - cursor_x) * 0.35 / num_cols).clamp(60.0, 200.0);
        let cols_total_w = col_w * num_cols;
        let cols_x = right_x - cols_total_w;
        for (c_idx, col_text) in props.secondary_columns.iter().enumerate() {
            let col_rect = Rect::from_min_size(
                pos2(cols_x + c_idx as f32 * col_w, rect.top() + 4.0),
                vec2(col_w - 8.0, rect.height() - 8.0),
            );
            if c_idx == 0 {
                ui.ctx().data_mut(|d| d.insert_temp(Id::unique("test-media-row-col0-rect"), col_rect));
            }
            let col_resp = ui
                .interact(col_rect, resp.id.with(("col", c_idx)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let col_h = anim_bool(ui.ctx(), col_resp.id.with("h"), col_resp.hovered(), 0.12);
            let fg = lerp_color(ui.tokens().text_dim, ui.tokens().text, col_h);
            let cg = galley(ui, col_text, regular(13.0), fg, col_rect.width());
            if is_elided(&cg, col_text) {
                tip_if_elided(ui, col_rect, &cg, col_text);
            }
            ui.painter().galley(
                pos2(col_rect.left(), cy - cg.size().y / 2.0),
                cg,
                fg,
            );
            if col_resp.clicked() {
                column_clicked = Some(c_idx);
            }
        }
        right_x = cols_x - 12.0;
    }

    // Title & Subtitle in middle space
    let title_font = if props.current { semibold(14.0) } else { regular(14.0) };
    let title_color = if props.current { accent } else { ui.tokens().text };

    let text_w = (right_x - cursor_x).max(40.0);
    let title_y = if props.subtitle.is_some() || !props.links.is_empty() {
        cy - 10.0
    } else {
        cy
    };

    // Title with optional badge
    if let Some(b) = props.badge {
        title_with_badge(
            ui,
            pos2(cursor_x, title_y),
            props.title,
            Some(b),
            title_font.clone(),
            title_color,
            text_w,
        );
    } else {
        let tg = galley(ui, props.title, title_font, title_color, text_w);
        if is_elided(&tg, props.title) {
            tip_if_elided(ui, rect, &tg, props.title);
        }
        ui.painter().galley(pos2(cursor_x, title_y - tg.size().y / 2.0), tg, title_color);
    }

    // Subtitle links or text
    let mut link_clicked = None;
    if !props.links.is_empty() {
        let (links_rect, clicked) = linked_text(
            ui,
            pos2(cursor_x, cy + 3.0),
            props.subtitle.unwrap_or(""),
            props.links,
            regular(12.5),
            ui.tokens().text_dim,
            text_w,
        );
        link_clicked = clicked;
        let _ = links_rect;
    } else if let Some(sub) = props.subtitle {
        let sub_g = galley(ui, sub, regular(12.5), ui.tokens().text_dim, text_w);
        ui.painter().galley(pos2(cursor_x, cy + 3.0), sub_g, ui.tokens().text_dim);
    }

    let clicked = resp.clicked()
        && link_clicked.is_none()
        && rating_toggled.is_none()
        && !remove_clicked
        && column_clicked.is_none();
    let double_clicked = resp.double_clicked();

    (
        MediaRowResponse {
            response: resp.clone(),
            clicked,
            double_clicked,
            rating_toggled,
            link_clicked,
            column_clicked,
            remove_clicked,
        },
        resp,
    )
}

// ------------------------------------------------------------------ Multi-Selection Logic

/// Computes a contiguous selection run in visual order: from `anchor` to `clicked`
/// according to the displayed slice `order`, or plain linear range if `None`.
pub fn selection_run(order: Option<&[usize]>, anchor: usize, clicked: usize) -> Vec<usize> {
    let Some(s) = order else {
        return (anchor.min(clicked)..=anchor.max(clicked)).collect();
    };
    match (
        s.iter().position(|&r| r == anchor),
        s.iter().position(|&r| r == clicked),
    ) {
        (Some(a), Some(b)) => s[a.min(b)..=a.max(b)].to_vec(),
        _ => vec![clicked],
    }
}

/// Helper managing multiple item selection across Shift-runs and Ctrl-toggles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSelection {
    pub selected: HashSet<usize>,
    pub anchor: Option<usize>,
}

impl ListSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    pub fn select_all(&mut self, count: usize) {
        self.selected = (0..count).collect();
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    pub fn toggle(&mut self, index: usize) {
        if self.selected.contains(&index) {
            self.selected.remove(&index);
        } else {
            self.selected.insert(index);
        }
        self.anchor = Some(index);
    }

    pub fn handle_click(
        &mut self,
        index: usize,
        modifiers: Modifiers,
        order: Option<&[usize]>,
    ) {
        if modifiers.shift {
            let anchor = self.anchor.unwrap_or(index);
            let run = selection_run(order, anchor, index);
            for i in run {
                self.selected.insert(i);
            }
        } else if modifiers.command || modifiers.ctrl {
            self.toggle(index);
        } else {
            self.selected.clear();
            self.selected.insert(index);
            self.anchor = Some(index);
        }
    }

    pub fn len(&self) -> usize {
        self.selected.len()
    }

    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }
}

// ------------------------------------------------------------------ RowDrag & Drag-and-Drop

const SCROLL_EDGE: f32 = 56.0;
const SCROLL_SPEED: f32 = 900.0;
const SIDE_MARGIN: f32 = 40.0;

/// State for an ongoing row drag operation parameterized by payload `T`.
pub struct RowDrag<T: Clone> {
    pub list: Id,
    pub from: usize,
    pub item: T,
    pub seen: u64,
}

/// Geometry description of the list's rows for safe gap calculations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowsGeometry {
    pub top: f32,
    pub first: usize,
    pub lowest: usize,
    pub end: usize,
    pub accent: Color32,
    pub spaced: Option<(usize, f32)>,
}

impl RowsGeometry {
    /// Returns the nearest insertion gap for y-coordinate `y`.
    ///
    /// Safeguards against non-positive and non-finite `row_h`.
    pub fn gap_at(&self, y: f32, row_h: f32) -> usize {
        if row_h <= 0.0 || !row_h.is_finite() {
            return self.lowest.min(self.end);
        }
        let y = match self.spaced {
            Some((after, px)) => {
                let edge = self.top + (after + 1).saturating_sub(self.first) as f32 * row_h;
                if y > edge + px {
                    y - px
                } else {
                    y.min(edge)
                }
            }
            None => y,
        };
        let lowest_rel = self.lowest.saturating_sub(self.first);
        let end_rel = self.end.saturating_sub(self.first);
        let clamped_rel = (((y - self.top) / row_h + 0.5).floor().max(0.0) as usize)
            .clamp(lowest_rel.min(end_rel), end_rel);
        self.first + clamped_rel
    }

    /// Returns the line y-coordinate for insertion gap `g`.
    pub fn gap_y(&self, g: usize, row_h: f32, spacing: f32) -> f32 {
        let extra = self
            .spaced
            .filter(|&(after, _)| g > after)
            .map_or(0.0, |(_, px)| px);
        self.top + g.saturating_sub(self.first) as f32 * row_h + extra - spacing / 2.0
    }
}

/// A row let go in a new location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DroppedRow {
    pub from: usize,
    pub gap: usize,
}

/// Drop target interaction state.
#[derive(Clone, Debug, PartialEq)]
pub enum DropTargetOver<T> {
    Held,
    Dropped(T),
}

fn finger_id() -> Id {
    Id::unique("rusty-ui-row-drag-finger")
}

/// Notes whether pointer events contain a touch, disabling mouse-drag on touchscreens.
pub fn note_pointer(ctx: &egui::Context, events: &[egui::Event]) {
    use egui::Event;
    let touched = events.iter().any(|e| matches!(e, Event::Touch { .. }));
    let pointed = events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }));
    if touched || pointed {
        ctx.data_mut(|d| d.insert_temp(finger_id(), touched));
    }
}

pub fn is_finger(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(finger_id())).unwrap_or(false)
}

/// Grip handle on row `i`.
pub fn grip<T: Clone>(
    ui: &mut Ui,
    drag: &mut Option<RowDrag<T>>,
    list: Id,
    i: usize,
    item: &T,
    row_h: f32,
) {
    let id = list.with(("grip", i));
    let finger = is_finger(ui.ctx());
    let h = if row_h > 0.0 && row_h.is_finite() { row_h } else { 48.0 };
    let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));

    if !finger {
        let grip = ui.interact(rect, id, Sense::DRAG);
        let held = drag.as_ref().is_some_and(|d| d.list == list && d.from == i);
        if grip.dragged_by(PointerButton::Primary)
            && !held
            && ui.input(|input| input.pointer.is_decidedly_dragging())
        {
            *drag = Some(RowDrag {
                list,
                from: i,
                item: item.clone(),
                seen: ui.ctx().cumulative_frame_nr(),
            });
        }
    }

    if drag.as_ref().is_some_and(|d| d.list == list && d.from == i) {
        ui.multiply_opacity(0.35);
    }
}

/// Feedback indicator during row drag within the list.
pub fn feedback<T: Clone>(
    ui: &mut Ui,
    drag: &mut Option<RowDrag<T>>,
    list: Id,
    rows: RowsGeometry,
    row_h: f32,
    paint_ghost: impl FnOnce(&mut Ui, &T),
) -> Option<DroppedRow> {
    let from = keep(ui, drag, list)?;
    let (pos, down, dt) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.stable_dt));
    let clip = ui.clip_rect();
    let width = ui.max_rect().x_range();
    let over = pos.filter(|p| p.x >= width.min - SIDE_MARGIN && p.x <= width.max + SIDE_MARGIN);
    let gap = over.map(|p| rows.gap_at(p.y, row_h));
    let moves = gap.filter(|&g| g != from && g != from + 1);

    if !down {
        let _ = drag.take();
        return moves.map(|gap| DroppedRow { from, gap });
    }

    if let Some(g) = moves {
        draw_insertion_line(ui, rows.gap_y(g, row_h, ui.spacing().item_spacing.y), width, rows.accent);
    }

    if let Some(p) = over {
        let speed = edge_speed(p.y, clip.top(), clip.bottom());
        if speed != 0.0 {
            ui.scroll_with_delta(Vec2::new(0.0, speed * dt));
        }
    }

    follow(ui, drag, pos, width.span(), paint_ghost);
    None
}

/// Carries a dragged item outside its list.
pub fn carry<T: Clone>(
    ui: &Ui,
    drag: &mut Option<RowDrag<T>>,
    list: Id,
    paint_ghost: impl FnOnce(&mut Ui, &T),
) {
    if keep_ui(ui, drag, list).is_none() {
        return;
    }
    let (pos, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    if !down {
        *drag = None;
        return;
    }
    follow_ui(ui, drag, pos, ui.max_rect().width(), paint_ghost);
}

/// Receives a dragged item into a destination list.
pub fn receive<T: Clone>(
    ui: &Ui,
    drag: &mut Option<RowDrag<T>>,
    list: Id,
    rows: RowsGeometry,
    row_h: f32,
) -> Option<(usize, T)> {
    if !live(ui, drag) || drag.as_ref().is_some_and(|d| d.list == list) {
        return None;
    }
    let (pos, down, dt) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.stable_dt));
    let clip = ui.clip_rect();
    let p = pos.filter(|p| clip.contains(*p))?;
    let gap = rows.gap_at(p.y, row_h);

    if !down {
        return drag.take().map(|d| (gap, d.item));
    }

    draw_insertion_line(ui, rows.gap_y(gap, row_h, ui.spacing().item_spacing.y), ui.max_rect().x_range(), rows.accent);
    let speed = edge_speed(p.y, clip.top(), clip.bottom());
    if speed != 0.0 {
        ui.scroll_with_delta(Vec2::new(0.0, speed * dt));
    }
    None
}

/// Drop target check for a stationary destination (e.g. sidebar folder or playlist).
pub fn drop_target<T: Clone>(
    ui: &Ui,
    drag: &mut Option<RowDrag<T>>,
    rect: Rect,
) -> Option<DropTargetOver<T>> {
    if !live(ui, drag) {
        return None;
    }
    let (pos, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    if !pos.is_some_and(|p| rect.intersect(ui.clip_rect()).contains(p)) {
        return None;
    }
    if down {
        return Some(DropTargetOver::Held);
    }
    drag.take().map(|d| DropTargetOver::Dropped(d.item))
}

pub fn target<T: Clone>(
    ui: &Ui,
    drag: &mut Option<RowDrag<T>>,
    rect: Rect,
) -> Option<DropTargetOver<T>> {
    drop_target(ui, drag, rect)
}

/// Auto-scrolls drop targets inside their scroll area when pointer is near edges.
pub fn scroll_targets<T: Clone>(ui: &Ui, drag: &Option<RowDrag<T>>) {
    if !live(ui, drag) {
        return;
    }
    let clip = ui.clip_rect();
    let Some(p) = ui.input(|i| i.pointer.latest_pos()).filter(|p| clip.contains(*p)) else { return };
    let speed = edge_speed(p.y, clip.top(), clip.bottom());
    if speed != 0.0 {
        ui.scroll_with_delta(Vec2::new(0.0, speed * ui.input(|i| i.stable_dt)));
    }
}

fn live<T: Clone>(ui: &Ui, drag: &Option<RowDrag<T>>) -> bool {
    drag.as_ref()
        .is_some_and(|d| d.seen + 1 >= ui.ctx().cumulative_frame_nr())
}

fn keep<T: Clone>(ui: &mut Ui, drag: &mut Option<RowDrag<T>>, list: Id) -> Option<usize> {
    let frame = ui.ctx().cumulative_frame_nr();
    let d = drag.as_mut().filter(|d| d.list == list)?;
    if d.seen + 1 < frame {
        *drag = None;
        return None;
    }
    d.seen = frame;
    Some(d.from)
}

fn keep_ui<T: Clone>(ui: &Ui, drag: &mut Option<RowDrag<T>>, list: Id) -> Option<usize> {
    let frame = ui.ctx().cumulative_frame_nr();
    let d = drag.as_mut().filter(|d| d.list == list)?;
    if d.seen + 1 < frame {
        *drag = None;
        return None;
    }
    d.seen = frame;
    Some(d.from)
}

fn draw_insertion_line(ui: &Ui, y: f32, width: Rangef, accent: Color32) {
    if ui.clip_rect().y_range().contains(y) {
        let line = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Debug, Id::unique("row-drag-line")));
        line.hline(width, y, Stroke::new(2.0, accent));
        line.circle_filled(pos2(width.min + 3.0, y), 4.0, accent);
    }
}

fn follow<T: Clone>(
    ui: &Ui,
    drag: &Option<RowDrag<T>>,
    pos: Option<Pos2>,
    width: f32,
    paint_ghost: impl FnOnce(&mut Ui, &T),
) {
    follow_ui(ui, drag, pos, width, paint_ghost);
}

fn follow_ui<T: Clone>(
    ui: &Ui,
    drag: &Option<RowDrag<T>>,
    pos: Option<Pos2>,
    width: f32,
    paint_ghost: impl FnOnce(&mut Ui, &T),
) {
    if let (Some(p), Some(d)) = (pos, drag) {
        let ghost_w = width.clamp(160.0, 320.0);
        let ghost_rect = Rect::from_min_size(p + vec2(-24.0, -28.0), vec2(ghost_w, 56.0));

        egui::Area::new(Id::unique("row-drag-ghost"))
            .order(Order::Tooltip)
            .interactable(false)
            .fixed_pos(ghost_rect.min)
            .show(ui.ctx(), |ui| {
                ui.painter().rect_filled(ghost_rect, 8.0, ui.tokens().panel(0.92));
                ui.painter().rect_stroke(
                    ghost_rect,
                    8.0,
                    Stroke::new(1.0, ui.tokens().glass(0.12)),
                    StrokeKind::Inside,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(ghost_rect.shrink(4.0))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                paint_ghost(&mut child, &d.item);
            });
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    ui.ctx().request_repaint();
}

fn edge_speed(y: f32, top: f32, bottom: f32) -> f32 {
    let near = |dist: f32| ((SCROLL_EDGE - dist) / SCROLL_EDGE).clamp(0.0, 1.0);
    SCROLL_SPEED * (near(y - top) - near(bottom - y))
}

// ------------------------------------------------------------------ Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_run_order_and_range() {
        assert_eq!(selection_run(Some(&[4, 1, 3, 0]), 1, 0), vec![1, 3, 0]);
        assert_eq!(selection_run(None, 2, 5), vec![2, 3, 4, 5]);
        assert_eq!(selection_run(None, 5, 2), vec![2, 3, 4, 5]);
        assert_eq!(selection_run(Some(&[10, 20, 30]), 20, 20), vec![20]);
    }

    #[test]
    fn list_selection_shift_and_toggle() {
        let mut sel = ListSelection::new();
        assert!(sel.is_empty());

        let order = [4, 1, 3, 0];
        // Plain click on 1
        sel.handle_click(1, Modifiers::NONE, Some(&order));
        assert_eq!(sel.selected.len(), 1);
        assert!(sel.is_selected(1));

        // Shift click on 0 (should select run: 1, 3, 0)
        sel.handle_click(0, Modifiers::SHIFT, Some(&order));
        assert_eq!(sel.selected.len(), 3);
        assert!(sel.is_selected(1) && sel.is_selected(3) && sel.is_selected(0));

        // Ctrl/Cmd click on 3 (toggles it off)
        sel.handle_click(3, Modifiers::COMMAND, Some(&order));
        assert_eq!(sel.selected.len(), 2);
        assert!(!sel.is_selected(3));
    }

    #[test]
    fn rows_geometry_guards_degenerate_height_and_computes_gap() {
        let geom = RowsGeometry {
            top: 100.0,
            first: 0,
            lowest: 0,
            end: 10,
            accent: Color32::RED,
            spaced: None,
        };

        // Degenerate height safely returns lowest.min(end)
        assert_eq!(geom.gap_at(150.0, 0.0), 0);
        assert_eq!(geom.gap_at(150.0, -10.0), 0);
        assert_eq!(geom.gap_at(150.0, f32::NAN), 0);

        // Normal calculations
        assert_eq!(geom.gap_at(100.0, 50.0), 0);
        assert_eq!(geom.gap_at(160.0, 50.0), 1);
        assert_eq!(geom.gap_at(220.0, 50.0), 2);
    }

    #[test]
    fn visible_rows_guards_zero_count_and_degenerate_geometry() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut rendered = Vec::new();
        let raw = egui::RawInput::default();
        ctx.run_ui(raw, |ui| {
            // Count 0 should render nothing
            visible_rows(ui, 0, 50.0, |_ui, i| rendered.push(i));
            assert!(rendered.is_empty());

            // Degenerate row_h should safely clamp and not panic
            visible_rows(ui, 5, 0.0, |_ui, i| rendered.push(i));
            assert!(!rendered.is_empty());
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn media_row_builder_and_interaction() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let res = MediaRow::new("Track Title")
                .index(1)
                .badge('E')
                .subtitle("Artist Name")
                .duration(180.0)
                .liked(RatingState::Liked)
                .current(true)
                .playing(true)
                .show(ui);

            assert!(!res.clicked);
            assert!(res.response.rect.height() >= 40.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn row_drag_virtualized_insertion_gap_and_drop_target() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut drag: Option<RowDrag<String>> = None;
        let list_id = Id::unique("dnd-list");
        let geom = RowsGeometry {
            top: 50.0,
            first: 10,
            lowest: 10,
            end: 50,
            accent: Color32::BLUE,
            spaced: None,
        };

        ctx.run_ui(egui::RawInput::default(), |ui| {
            // Grip on row 12
            grip(ui, &mut drag, list_id, 12, &"Song 12".to_string(), 48.0);

            // Directly simulate active drag state
            drag = Some(RowDrag {
                list: list_id,
                from: 12,
                item: "Song 12".to_string(),
                seen: ui.ctx().cumulative_frame_nr(),
            });

            // Target drop rect check
            let target_rect = Rect::from_min_size(pos2(400.0, 100.0), vec2(100.0, 100.0));
            let target_res = drop_target(ui, &mut drag, target_rect);
            assert!(target_res.is_none());

            // Math insertion gap computation with virtualized first offset
            let gap = geom.gap_at(50.0 + 48.0 * 3.2, 48.0);
            assert_eq!(gap, 13);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn media_row_secondary_columns_render_and_click() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let raw1 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };

        // Frame 1: render at 800px width (wide enough for secondary columns)
        ctx.run_ui(raw1, |ui| {
            ui.set_width(800.0);
            let res = MediaRow::new("Song Title")
                .secondary(&["My Album"])
                .show(ui);
            assert!(!res.clicked);
            assert_eq!(res.column_clicked, None);
        })
        .textures_delta
        .clear();

        // Frame 2: click on the secondary column position
        let col_rect = ctx
            .data(|d| d.get_temp::<Rect>(Id::unique("test-media-row-col0-rect")))
            .unwrap();
        let click_pos = col_rect.center();
        let raw2 = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };

        ctx.run_ui(raw2, |ui| {
            ui.set_width(800.0);
            let res = MediaRow::new("Song Title")
                .secondary(&["My Album"])
                .show(ui);
            assert_eq!(res.column_clicked, Some(0), "Secondary column 0 should be clicked");
            assert!(
                !res.clicked,
                "Primary row click should NOT fire when secondary column is clicked"
            );
        })
        .textures_delta
        .clear();
    }
}
