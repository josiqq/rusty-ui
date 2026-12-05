// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Pickers: a searchable [`Combobox`], a month [`Calendar`] for single dates or ranges, and a
//! [`DatePicker`] that opens a calendar from a trigger. Dates use the small [`Date`] type, so no
//! date crate is needed.

use egui::{
    Align2, CursorIcon, Id, Key, Modifiers, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::components::dialogs::fuzzy_score;
use crate::components::menus::popup_extras;
use crate::theme::colors::with_alpha;
use crate::theme::{ThemeContextExt, ThemeUiExt, animations, typography};
use crate::utils::icons::{Icon, icon, icon_at, lucide};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::galley;

// ------------------------------------------------------------------ Date

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];

/// A calendar date (proleptic Gregorian), ordered chronologically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    /// `1..=12`.
    pub month: u32,
    /// `1..=31`.
    pub day: u32,
}

impl Date {
    /// A valid date, or `None` for things like February 30.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= Self::days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// Today's date in UTC, from the system clock.
    pub fn today() -> Self {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        Self::from_days(secs.div_euclid(86_400))
    }

    pub fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    pub fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if Self::is_leap_year(year) => 29,
            2 => 28,
            _ => 0,
        }
    }

    /// Days since 1970-01-01 (negative before it).
    pub fn to_days(self) -> i64 {
        let (m, d) = (self.month as i64, self.day as i64);
        let y = self.year as i64 - i64::from(m <= 2);
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The date `days` days after 1970-01-01.
    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days(self.to_days() + days)
    }

    /// Moves by whole months, clamping the day (Jan 31 + 1 month = Feb 28/29).
    pub fn add_months(self, months: i32) -> Self {
        let total = self.year * 12 + self.month as i32 - 1 + months;
        let (year, month) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
        Self { year, month, day: self.day.min(Self::days_in_month(year, month)) }
    }

    /// Day of the week, `0` = Monday … `6` = Sunday.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// Full English month name.
    pub fn month_name(self) -> &'static str {
        MONTHS[(self.month as usize).clamp(1, 12) - 1]
    }

    /// `"Dec 5, 2026"`.
    pub fn format(self) -> String {
        format!("{} {}, {}", &self.month_name()[..3], self.day, self.year)
    }

    /// `"2026-12-05"`.
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Parses `YYYY-MM-DD`.
    pub fn parse_iso(s: &str) -> Option<Self> {
        let mut it = s.trim().splitn(3, '-');
        let year = it.next()?.parse().ok()?;
        let month = it.next()?.parse().ok()?;
        let day = it.next()?.parse().ok()?;
        Self::new(year, month, day)
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.iso())
    }
}

/// A span of days; `end` stays `None` until the second click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub start: Option<Date>,
    pub end: Option<Date>,
}

impl DateRange {
    pub fn new(start: Date, end: Date) -> Self {
        let (a, b) = if start <= end { (start, end) } else { (end, start) };
        Self { start: Some(a), end: Some(b) }
    }

    pub fn is_complete(&self) -> bool {
        self.start.is_some() && self.end.is_some()
    }

    pub fn contains(&self, d: Date) -> bool {
        match (self.start, self.end) {
            (Some(a), Some(b)) => a <= d && d <= b,
            (Some(a), None) => a == d,
            _ => false,
        }
    }

    /// Number of days covered, both ends included.
    pub fn days(&self) -> Option<i64> {
        Some(self.end?.to_days() - self.start?.to_days() + 1)
    }

    /// `"Dec 1 – 9, 2026"`, `"Nov 28 – Dec 3, 2026"`, or `"Dec 28, 2026 – Jan 3, 2027"`.
    pub fn format(&self) -> String {
        match (self.start, self.end) {
            (Some(a), Some(b)) if a.year != b.year => format!("{} – {}", a.format(), b.format()),
            (Some(a), Some(b)) if a.month != b.month => {
                format!("{} {} – {} {}, {}", &a.month_name()[..3], a.day, &b.month_name()[..3], b.day, b.year)
            }
            (Some(a), Some(b)) => format!("{} {} – {}, {}", &a.month_name()[..3], a.day, b.day, b.year),
            (Some(a), None) => format!("{} – …", a.format()),
            _ => String::new(),
        }
    }
}

// ------------------------------------------------------------------ trigger

/// Paints a form-control trigger (outlined box with a leading icon, value or placeholder, and a
/// trailing icon) and returns its click response.
fn trigger(
    ui: &mut Ui,
    id: Id,
    width: f32,
    lead: Option<Icon>,
    text: &str,
    placeholder: bool,
    trail: Icon,
    name: &str,
) -> Response {
    let look = ui.preset().app.input.unwrap_or_default();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    let resp = named(resp, name).on_hover_cursor(CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let h = animations::anim_bool(ui.ctx(), id.with("h"), resp.hovered() || open, 0.12);
    let t = ui.tokens();
    let r = look.radius.min(12.0);
    ui.painter().rect_filled(rect, r, t.glass(look.fill * 0.6 + 0.04 * h));
    let stroke = if open { with_alpha(t.accent, 0.7) } else { t.glass(0.14 + 0.08 * h) };
    ui.painter().rect_stroke(rect, r, Stroke::new(1.0, stroke), StrokeKind::Inside);
    let mut x = rect.left() + 12.0;
    if let Some(ic) = lead {
        icon_at(ui, pos2(x + 7.0, rect.center().y), ic, 15.0, t.text_dim);
        x += 24.0;
    }
    let color = if placeholder { t.text_faint } else { t.text };
    let g = galley(ui, text, typography::regular(14.0), color, (rect.right() - 34.0 - x).max(10.0));
    ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color);
    icon_at(ui, pos2(rect.right() - 18.0, rect.center().y), trail, 15.0, t.text_faint);
    focus_ring(ui, &resp, rect, r);
    resp
}

fn popup_frame(ctx: &egui::Context, margin: i8) -> egui::Frame {
    ctx.ui_theme().menu_frame(&ctx.global_style()).inner_margin(egui::Margin::same(margin))
}

// ------------------------------------------------------------------ Combobox

#[derive(Clone, Default)]
struct ComboState {
    query: String,
    active: usize,
    was_open: bool,
}

/// Select with a search box: type to fuzzy-filter, arrows to move, Enter to pick. Picking the
/// selected option again clears it, unless [`Combobox::deselectable`] is turned off.
///
/// ```ignore
/// Combobox::new("framework", &mut framework, &[("next", "Next.js"), ("remix", "Remix")])
///     .placeholder("Select framework…")
///     .show(ui);
/// ```
pub struct Combobox<'a, T: PartialEq + Clone> {
    id: Id,
    selected: &'a mut Option<T>,
    options: &'a [(T, &'a str)],
    placeholder: &'a str,
    search_hint: &'a str,
    empty_text: &'a str,
    width: Option<f32>,
    max_height: f32,
    deselectable: bool,
    icon: Option<Icon>,
}

impl<'a, T: PartialEq + Clone> Combobox<'a, T> {
    pub fn new(
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        selected: &'a mut Option<T>,
        options: &'a [(T, &'a str)],
    ) -> Self {
        Self {
            id: Id::unique(("rusty-ui-combobox", id_salt)),
            selected,
            options,
            placeholder: "Select…",
            search_hint: "Search…",
            empty_text: "No results found.",
            width: None,
            max_height: 260.0,
            deselectable: true,
            icon: None,
        }
    }

    pub fn placeholder(mut self, text: &'a str) -> Self {
        self.placeholder = text;
        self
    }

    pub fn search_hint(mut self, text: &'a str) -> Self {
        self.search_hint = text;
        self
    }

    /// Shown when nothing matches the search.
    pub fn empty_text(mut self, text: &'a str) -> Self {
        self.empty_text = text;
        self
    }

    /// Trigger width (default 240); the list is at least as wide.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height.max(80.0);
        self
    }

    /// Whether picking the selected option again clears the selection (default `true`).
    pub fn deselectable(mut self, on: bool) -> Self {
        self.deselectable = on;
        self
    }

    /// Leading icon in the trigger.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shows the trigger; the response is marked changed when the selection changes.
    pub fn show(self, ui: &mut Ui) -> Response {
        let current = self.selected.as_ref().and_then(|s| self.options.iter().find(|(v, _)| v == s)).map(|(_, l)| *l);
        let w = self.width.unwrap_or(240.0);
        let mut resp = trigger(
            ui,
            self.id,
            w,
            self.icon.clone(),
            current.unwrap_or(self.placeholder),
            current.is_none(),
            lucide::chevrons_up_down(),
            self.placeholder,
        );
        let ctx = ui.ctx().clone();
        let popup_id = egui::Popup::default_response_id(&resp);
        popup_extras(&ctx, popup_id);
        let state_id = self.id.with("state");
        let mut st: ComboState = ctx.data(|d| d.get_temp(state_id)).unwrap_or_default();
        let selected_index = self.options.iter().position(|(v, _)| Some(v) == self.selected.as_ref());

        let mut picked: Option<usize> = None;
        let (options, selected, max_height) = (self.options, &*self.selected, self.max_height);
        let (search_hint, empty_text) = (self.search_hint, self.empty_text);
        egui::Popup::from_toggle_button_response(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(popup_frame(&ctx, 4))
            .gap(6.0)
            .width(w.max(200.0))
            .show(|ui| {
                let t = ui.tokens();
                // The popup opens inside `show`, so the first frame of content is the opening one.
                let just_opened = !st.was_open;
                st.was_open = true;
                if just_opened {
                    st.query.clear();
                    st.active = selected_index.unwrap_or(0);
                }
                // Keys first, so the text edit never sees them.
                let (down, up, enter) = ui.input_mut(|i| {
                    (
                        i.consume_key(Modifiers::NONE, Key::ArrowDown),
                        i.consume_key(Modifiers::NONE, Key::ArrowUp),
                        i.consume_key(Modifiers::NONE, Key::Enter),
                    )
                });

                // Search row
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
                icon_at(ui, pos2(row.left() + 16.0, row.center().y), icon::SEARCH, 15.0, t.text_faint);
                let edit_rect = Rect::from_min_max(
                    pos2(row.left() + 32.0, row.center().y - 10.0),
                    pos2(row.right() - 8.0, row.center().y + 10.0),
                );
                let edit = crate::utils::input::put_inside(
                    ui,
                    edit_rect,
                    egui::TextEdit::singleline(&mut st.query)
                        .hint_text(egui::RichText::new(search_hint).color(t.text_faint))
                        .font(typography::regular(14.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(edit_rect.width()),
                );
                if just_opened {
                    edit.request_focus();
                }
                ui.painter().hline(
                    (row.left() - 4.0)..=(row.right() + 4.0),
                    row.bottom(),
                    Stroke::new(1.0, t.glass(0.08)),
                );
                ui.add_space(4.0);

                // Filter, best match first.
                let query = st.query.trim();
                let matches: Vec<usize> = if query.is_empty() {
                    (0..options.len()).collect()
                } else {
                    let mut scored: Vec<(i32, usize)> = options
                        .iter()
                        .enumerate()
                        .filter_map(|(i, (_, l))| fuzzy_score(query, l).map(|s| (s, i)))
                        .collect();
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                    scored.into_iter().map(|(_, i)| i).collect()
                };
                if matches.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, empty_text, typography::regular(13.0), t.text_dim);
                    return;
                }
                // The highlight follows the query: a new query starts at the best match.
                let mut pos = if edit.changed() { 0 } else { matches.iter().position(|i| *i == st.active).unwrap_or(0) };
                if down {
                    pos = (pos + 1) % matches.len();
                }
                if up {
                    pos = (pos + matches.len() - 1) % matches.len();
                }
                let keyed = down || up;
                st.active = matches[pos];
                if enter {
                    picked = Some(st.active);
                }

                egui::ScrollArea::vertical().max_height(max_height).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for &i in &matches {
                        let (value, label) = &options[i];
                        let (r, row) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                        let row = named(row, label).on_hover_cursor(CursorIcon::PointingHand);
                        if row.hovered() && ui.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO) {
                            st.active = i;
                        }
                        let on = st.active == i;
                        let h = animations::anim_bool(ui.ctx(), row.id.with("h"), on, 0.1);
                        if h > 0.0 {
                            ui.painter().rect_filled(r, ui.ctx().ui_theme().menu_item_radius(), t.glass(0.08 * h));
                        }
                        let is_sel = selected.as_ref() == Some(value);
                        let g = galley(ui, label, typography::regular(14.0), t.text, r.width() - 44.0);
                        ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, t.text);
                        if is_sel {
                            icon_at(ui, pos2(r.right() - 16.0, r.center().y), icon::CHECK, 15.0, t.text);
                        }
                        if keyed && on {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            picked = Some(i);
                        }
                    }
                });
            });

        if let Some(i) = picked {
            let value = options[i].0.clone();
            if self.deselectable && self.selected.as_ref() == Some(&value) {
                *self.selected = None;
            } else {
                *self.selected = Some(value);
            }
            resp.mark_changed();
            egui::Popup::close_id(&ctx, popup_id);
        }
        st.was_open = egui::Popup::is_id_open(&ctx, popup_id);
        ctx.data_mut(|d| d.insert_temp(state_id, st));
        resp
    }
}

// ------------------------------------------------------------------ Calendar

enum Selection<'a> {
    Single(&'a mut Option<Date>),
    Range(&'a mut DateRange),
}

impl Selection<'_> {
    fn anchor(&self) -> Option<Date> {
        match self {
            Selection::Single(d) => **d,
            Selection::Range(r) => r.start,
        }
    }
}

#[derive(Clone, Copy)]
struct CalState {
    view: Date,
    nav_at: f64,
    dir: f32,
}

/// Month grid for picking a date, or a range with two clicks (the second click before the
/// start begins a new range). Months slide when you page through them.
pub struct Calendar<'a> {
    id: Id,
    selection: Selection<'a>,
    min: Option<Date>,
    max: Option<Date>,
    monday_first: bool,
    months: usize,
    cell: f32,
}

impl<'a> Calendar<'a> {
    /// Single-date calendar.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, date: &'a mut Option<Date>) -> Self {
        Self::with(Id::unique(("rusty-ui-calendar", id_salt)), Selection::Single(date), 1)
    }

    /// Range calendar showing two months side by side.
    pub fn range(id_salt: impl std::hash::Hash + std::fmt::Debug, range: &'a mut DateRange) -> Self {
        Self::with(Id::unique(("rusty-ui-calendar", id_salt)), Selection::Range(range), 2)
    }

    fn with(id: Id, selection: Selection<'a>, months: usize) -> Self {
        Self { id, selection, min: None, max: None, monday_first: false, months, cell: 36.0 }
    }

    /// Earliest selectable day.
    pub fn min(mut self, date: Date) -> Self {
        self.min = Some(date);
        self
    }

    /// Latest selectable day.
    pub fn max(mut self, date: Date) -> Self {
        self.max = Some(date);
        self
    }

    /// Starts weeks on Monday instead of Sunday.
    pub fn monday_first(mut self, on: bool) -> Self {
        self.monday_first = on;
        self
    }

    /// Months shown side by side (1–3).
    pub fn months(mut self, months: usize) -> Self {
        self.months = months.clamp(1, 3);
        self
    }

    /// Day cell size in points (default 36).
    pub fn cell_size(mut self, size: f32) -> Self {
        self.cell = size.clamp(24.0, 64.0);
        self
    }

    fn size(&self) -> egui::Vec2 {
        let gap = 24.0;
        let w = self.months as f32 * 7.0 * self.cell + (self.months as f32 - 1.0) * gap;
        vec2(w, 40.0 + 28.0 + 6.0 * self.cell)
    }

    /// Shows the calendar; the response is marked changed when the selection changes.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        self.show_ref(ui)
    }

    fn show_ref(&mut self, ui: &mut Ui) -> Response {
        let ctx = ui.ctx().clone();
        let size = self.size();
        let (rect, mut resp) = ui.allocate_exact_size(size, Sense::hover());
        let t = ui.tokens();
        let now = ui.input(|i| i.time);
        let today = Date::today();
        let mut st = ctx.data(|d| d.get_temp::<CalState>(self.id)).unwrap_or(CalState {
            view: self.selection.anchor().unwrap_or(today).first_of_month(),
            nav_at: -1.0e6,
            dir: 0.0,
        });

        // Header: previous / next buttons and month titles.
        let gap = 24.0;
        let month_w = 7.0 * self.cell;
        let nav = |ui: &mut Ui, center: Pos2, glyph: char, name: &str, salt: &str| -> bool {
            let r = Rect::from_center_size(center, vec2(28.0, 28.0));
            let b = named(ui.interact(r, self.id.with(salt), Sense::click()), name).on_hover_cursor(CursorIcon::PointingHand);
            let h = animations::anim_bool(ui.ctx(), b.id.with("h"), b.hovered(), 0.1);
            ui.painter().rect_filled(r, 7.0, t.glass(0.04 + 0.08 * h));
            ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0, t.glass(0.12)), StrokeKind::Inside);
            icon_at(ui, center, glyph, 15.0, t.text);
            b.clicked()
        };
        let header_y = rect.top() + 16.0;
        if nav(ui, pos2(rect.left() + 14.0, header_y), icon::CHEVRON_LEFT, "Previous month", "prev") {
            st = CalState { view: st.view.add_months(-1), nav_at: now, dir: -1.0 };
        }
        if nav(ui, pos2(rect.right() - 14.0, header_y), icon::CHEVRON_RIGHT, "Next month", "next") {
            st = CalState { view: st.view.add_months(1), nav_at: now, dir: 1.0 };
        }
        let in_hover = ui.rect_contains_pointer(rect);
        // Slide and fade after paging.
        let p = if animations::anim_off(&ctx) {
            1.0
        } else {
            ((now - st.nav_at) / animations::secs(&ctx, 0.28)) as f32
        };
        let k = animations::ease_out(p);
        if k < 1.0 {
            ctx.request_repaint();
        }
        let dx = st.dir * 18.0 * (1.0 - k);
        let fade = 0.25 + 0.75 * k;
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect.expand(2.0)));

        let pointer = ui.input(|i| i.pointer.hover_pos());
        let mut hovered_day: Option<Date> = None;
        let mut clicked_day: Option<Date> = None;
        let weekdays = if self.monday_first { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] } else { ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] };
        let range_preview = match &self.selection {
            Selection::Range(r) if r.start.is_some() && r.end.is_none() => r.start,
            _ => None,
        };

        // First pass: geometry and interaction for every visible day.
        struct Cell {
            date: Date,
            rect: Rect,
            outside: bool,
            disabled: bool,
            hovered: bool,
        }
        let mut cells: Vec<Cell> = Vec::with_capacity(42 * self.months);
        for m in 0..self.months {
            let month = st.view.add_months(m as i32);
            let left = rect.left() + m as f32 * (month_w + gap) + dx;
            let title = format!("{} {}", month.month_name(), month.year);
            painter.text(
                pos2(left + month_w / 2.0, header_y),
                Align2::CENTER_CENTER,
                title,
                typography::semibold(14.0),
                t.text.gamma_multiply(fade),
            );
            let wy = rect.top() + 40.0 + 12.0;
            for (c, wd) in weekdays.iter().enumerate() {
                painter.text(
                    pos2(left + (c as f32 + 0.5) * self.cell, wy),
                    Align2::CENTER_CENTER,
                    *wd,
                    typography::regular(12.0),
                    t.text_faint.gamma_multiply(fade),
                );
            }
            let first = month.first_of_month();
            let lead = if self.monday_first { first.weekday() } else { (first.weekday() + 1) % 7 } as i64;
            let start = first.add_days(-lead);
            for idx in 0..42 {
                let date = start.add_days(idx);
                let outside = date.month != month.month;
                if outside && self.months > 1 {
                    continue;
                }
                let (row, col) = (idx / 7, idx % 7);
                let r = Rect::from_min_size(
                    pos2(left + col as f32 * self.cell, rect.top() + 68.0 + row as f32 * self.cell),
                    vec2(self.cell, self.cell),
                );
                let disabled = self.min.is_some_and(|m| date < m) || self.max.is_some_and(|m| date > m);
                let hovered = !disabled && k >= 1.0 && pointer.is_some_and(|p| r.shrink(1.0).contains(p)) && in_hover;
                cells.push(Cell { date, rect: r, outside, disabled, hovered });
            }
        }
        let day_resp = ui.interact(rect, self.id.with("days"), Sense::click());
        for c in &cells {
            if c.hovered {
                hovered_day = Some(c.date);
                if day_resp.clicked() {
                    clicked_day = Some(c.date);
                }
            }
        }
        if hovered_day.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        // Range band (committed, or previewed while choosing the end).
        let band = match &self.selection {
            Selection::Range(r) => match (r.start, r.end, range_preview.zip(hovered_day)) {
                (Some(a), Some(b), _) => Some((a, b)),
                (_, _, Some((a, h))) if h > a => Some((a, h)),
                _ => None,
            },
            Selection::Single(_) => None,
        };
        let radius = (self.cell * 0.22).round();
        let accent = t.accent;
        for c in &cells {
            if c.outside {
                continue;
            }
            if let Some((a, b)) = band.filter(|(a, b)| *a <= c.date && c.date <= *b && a != b) {
                let mut r = c.rect.shrink2(vec2(0.0, 2.0));
                if c.date == a {
                    r.min.x = c.rect.center().x;
                }
                if c.date == b {
                    r.max.x = c.rect.center().x;
                }
                let preview = matches!(&self.selection, Selection::Range(rr) if rr.end.is_none());
                painter.rect_filled(r, 0.0, with_alpha(accent, if preview { 0.10 } else { 0.16 } * fade));
            }
        }

        // Days
        for c in &cells {
            let is_selected = match &self.selection {
                Selection::Single(d) => **d == Some(c.date),
                Selection::Range(r) => r.start == Some(c.date) || r.end == Some(c.date),
            };
            let shape = c.rect.shrink(2.0);
            let mut text = if c.outside || c.disabled { t.text_faint } else { t.text };
            if c.disabled {
                text = with_alpha(text, 0.45);
            }
            let mut font = typography::regular(13.5);
            if is_selected && !c.outside {
                painter.rect_filled(shape, radius, accent.gamma_multiply(fade));
                text = t.on_fill(accent);
                font = typography::semibold(13.5);
            } else {
                let h = animations::anim_bool(&ctx, self.id.with(("hover", c.date)), c.hovered, 0.1);
                if h > 0.0 {
                    painter.rect_filled(shape, radius, t.glass(0.10 * h));
                }
                if c.date == today {
                    painter.rect_stroke(shape, radius, Stroke::new(1.0, t.glass(0.22)), StrokeKind::Inside);
                    font = typography::semibold(13.5);
                }
            }
            painter.text(c.rect.center(), Align2::CENTER_CENTER, c.date.day.to_string(), font, text.gamma_multiply(fade));
        }

        // Apply a click.
        if let Some(d) = clicked_day {
            match &mut self.selection {
                Selection::Single(sel) => **sel = Some(d),
                Selection::Range(r) => match (r.start, r.end) {
                    (Some(a), None) if d >= a => r.end = Some(d),
                    _ => **r = DateRange { start: Some(d), end: None },
                },
            }
            if d.month != st.view.month && self.months == 1 {
                let dir = if d > st.view { 1.0 } else { -1.0 };
                st = CalState { view: d.first_of_month(), nav_at: now, dir };
            }
            resp.mark_changed();
        }
        ctx.data_mut(|data| data.insert_temp(self.id, st));
        resp
    }
}

// ------------------------------------------------------------------ DatePicker

/// Trigger that opens a [`Calendar`] in a popover. A single date closes the popover when
/// picked; a range closes once both ends are chosen.
pub struct DatePicker<'a> {
    id: Id,
    salt: Id,
    selection: Selection<'a>,
    placeholder: &'a str,
    width: Option<f32>,
    min: Option<Date>,
    max: Option<Date>,
    monday_first: bool,
}

impl<'a> DatePicker<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, date: &'a mut Option<Date>) -> Self {
        Self::with(Id::unique(("rusty-ui-date-picker", id_salt)), Selection::Single(date), "Pick a date")
    }

    pub fn range(id_salt: impl std::hash::Hash + std::fmt::Debug, range: &'a mut DateRange) -> Self {
        Self::with(Id::unique(("rusty-ui-date-picker", id_salt)), Selection::Range(range), "Pick a date range")
    }

    fn with(id: Id, selection: Selection<'a>, placeholder: &'a str) -> Self {
        Self { id, salt: id.with("calendar"), selection, placeholder, width: None, min: None, max: None, monday_first: false }
    }

    pub fn placeholder(mut self, text: &'a str) -> Self {
        self.placeholder = text;
        self
    }

    /// Trigger width (default 240 for a date, 300 for a range).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn min(mut self, date: Date) -> Self {
        self.min = Some(date);
        self
    }

    pub fn max(mut self, date: Date) -> Self {
        self.max = Some(date);
        self
    }

    pub fn monday_first(mut self, on: bool) -> Self {
        self.monday_first = on;
        self
    }

    /// Shows the trigger; the response is marked changed when the selection changes.
    pub fn show(self, ui: &mut Ui) -> Response {
        let (label, empty, default_w) = match &self.selection {
            Selection::Single(d) => (d.map(Date::format), d.is_none(), 240.0),
            Selection::Range(r) => ((r.start.is_some()).then(|| r.format()), r.start.is_none(), 300.0),
        };
        let w = self.width.unwrap_or(default_w);
        let mut resp = trigger(
            ui,
            self.id,
            w,
            Some(lucide::calendar()),
            label.as_deref().unwrap_or(self.placeholder),
            empty,
            icon::CHEVRON_DOWN.into(),
            self.placeholder,
        );
        let ctx = ui.ctx().clone();
        let popup_id = egui::Popup::default_response_id(&resp);
        popup_extras(&ctx, popup_id);
        let mut close = false;
        let mut changed = false;
        let Self { salt, selection, min, max, monday_first, .. } = self;
        let months = if matches!(selection, Selection::Range(_)) { 2 } else { 1 };
        let mut cal = Calendar::with(salt, selection, months);
        cal.min = min;
        cal.max = max;
        cal.monday_first = monday_first;
        egui::Popup::from_toggle_button_response(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(popup_frame(&ctx, 12))
            .gap(6.0)
            .show(|ui| {
                if cal.show_ref(ui).changed() {
                    changed = true;
                    close = match &cal.selection {
                        Selection::Single(_) => true,
                        Selection::Range(r) => r.is_complete(),
                    };
                }
            });
        if changed {
            resp.mark_changed();
        }
        if close {
            egui::Popup::close_id(&ctx, popup_id);
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Date {
        Date::new(y, m, day).unwrap()
    }

    #[test]
    fn days_round_trip_across_eras_and_leap_years() {
        assert_eq!(d(1970, 1, 1).to_days(), 0);
        assert_eq!(d(2000, 3, 1).to_days() - d(2000, 2, 28).to_days(), 2);
        assert_eq!(d(1900, 3, 1).to_days() - d(1900, 2, 28).to_days(), 1);
        for days in (-800_000..800_000).step_by(997) {
            assert_eq!(Date::from_days(days).to_days(), days);
        }
    }

    #[test]
    fn weekdays_and_month_math() {
        assert_eq!(d(2026, 12, 5).weekday(), 5); // Saturday
        assert_eq!(d(1970, 1, 1).weekday(), 3); // Thursday
        assert_eq!(d(2024, 1, 31).add_months(1), d(2024, 2, 29));
        assert_eq!(d(2026, 1, 15).add_months(-1), d(2025, 12, 15));
        assert_eq!(d(2026, 12, 31).add_days(1), d(2027, 1, 1));
        assert!(Date::new(2026, 2, 29).is_none());
        assert_eq!(Date::parse_iso("2026-12-05"), Some(d(2026, 12, 5)));
        assert_eq!(d(2026, 12, 5).format(), "Dec 5, 2026");
    }

    #[test]
    fn ranges_format_compactly() {
        assert_eq!(DateRange::new(d(2026, 12, 9), d(2026, 12, 1)).format(), "Dec 1 – 9, 2026");
        assert_eq!(DateRange::new(d(2026, 11, 28), d(2026, 12, 3)).format(), "Nov 28 – Dec 3, 2026");
        assert_eq!(DateRange::new(d(2026, 12, 28), d(2027, 1, 3)).format(), "Dec 28, 2026 – Jan 3, 2027");
        assert_eq!(DateRange::new(d(2026, 12, 1), d(2026, 12, 9)).days(), Some(9));
    }
}
