// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Data table with sortable headers, row hover/selection, and viewport culling.

use egui::{Align, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{icon_at, lucide};
use crate::utils::input::named;
use crate::utils::text::galley;

/// How a [`Column`] claims horizontal space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    /// Exactly this many points.
    Fixed(f32),
    /// A share of the space left after fixed columns, proportional to the weight.
    Fill(f32),
}

/// One table column.
#[derive(Clone, Debug)]
pub struct Column<'a> {
    pub title: &'a str,
    pub width: ColumnWidth,
    pub sortable: bool,
    /// Right-aligns header and cells (numbers, sizes, dates).
    pub numeric: bool,
}

impl<'a> Column<'a> {
    /// A flexible column (`Fill(1.0)`).
    pub fn new(title: &'a str) -> Self {
        Self { title, width: ColumnWidth::Fill(1.0), sortable: false, numeric: false }
    }

    pub fn fixed(mut self, width: f32) -> Self {
        self.width = ColumnWidth::Fixed(width.max(0.0));
        self
    }

    pub fn fill(mut self, weight: f32) -> Self {
        self.width = ColumnWidth::Fill(weight.max(0.01));
        self
    }

    pub fn sortable(mut self, on: bool) -> Self {
        self.sortable = on;
        self
    }

    pub fn numeric(mut self, on: bool) -> Self {
        self.numeric = on;
        self
    }
}

/// Active sort: column index and direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TableSort {
    pub column: usize,
    pub ascending: bool,
}

/// What happened in a [`DataTable`] this frame.
#[derive(Clone, Debug, Default)]
pub struct TableResponse {
    /// A sortable header was clicked; the bound sort state already changed.
    pub sort_changed: bool,
    pub clicked_row: Option<usize>,
    pub double_clicked_row: Option<usize>,
    pub hovered_row: Option<usize>,
    /// Row responses are not kept; this is the response of the body area.
    pub body: Option<Response>,
}

/// Outlined table with a header row. Cells are drawn by a closure, so they can hold any
/// widget (text, badges, buttons). Sorting the data itself is up to the caller.
pub struct DataTable<'a> {
    id: egui::Id,
    columns: &'a [Column<'a>],
    rows: usize,
    row_height: f32,
    sort: Option<&'a mut Option<TableSort>>,
    selected: Option<usize>,
    striped: bool,
}

impl<'a> DataTable<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, columns: &'a [Column<'a>], rows: usize) -> Self {
        Self {
            id: egui::Id::unique(("rusty-ui-table", id_salt)),
            columns,
            rows,
            row_height: 44.0,
            sort: None,
            selected: None,
            striped: false,
        }
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.row_height = h.max(20.0);
        self
    }

    /// Binds the sort state toggled by clicking sortable headers.
    pub fn sort(mut self, sort: &'a mut Option<TableSort>) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Highlights this row as selected.
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = row;
        self
    }

    pub fn striped(mut self, on: bool) -> Self {
        self.striped = on;
        self
    }

    /// Lays out the table; `cell(ui, row, column)` fills each visible cell.
    pub fn show(self, ui: &mut Ui, mut cell: impl FnMut(&mut Ui, usize, usize)) -> TableResponse {
        let t = ui.tokens();
        let mut out = TableResponse::default();
        let w = ui.available_width();
        let head_h = 40.0;
        let total_h = head_h + self.rows as f32 * self.row_height;
        let (rect, body_resp) = ui.allocate_exact_size(vec2(w, total_h.max(head_h)), Sense::hover());
        let radius = (ui.preset().chrome.radius * 0.5).clamp(6.0, 14.0);

        // Column geometry
        let fixed: f32 = self.columns.iter().filter_map(|c| match c.width {
            ColumnWidth::Fixed(f) => Some(f),
            ColumnWidth::Fill(_) => None,
        }).sum();
        let weights: f32 = self.columns.iter().filter_map(|c| match c.width {
            ColumnWidth::Fill(k) => Some(k),
            ColumnWidth::Fixed(_) => None,
        }).sum();
        let spare = (w - fixed).max(0.0);
        let mut xs = Vec::with_capacity(self.columns.len() + 1);
        let mut x = rect.left();
        xs.push(x);
        for c in self.columns {
            x += match c.width {
                ColumnWidth::Fixed(f) => f,
                ColumnWidth::Fill(k) => if weights > 0.0 { spare * k / weights } else { 0.0 },
            };
            xs.push(x);
        }

        ui.painter().rect_filled(rect, radius, t.glass(0.02));
        let head = Rect::from_min_size(rect.min, vec2(w, head_h));
        ui.painter().rect_filled(
            head,
            egui::CornerRadius { nw: radius as u8, ne: radius as u8, sw: 0, se: 0 },
            t.glass(0.05),
        );
        ui.painter().hline(rect.x_range(), head.bottom(), Stroke::new(1.0, t.glass_panel(0.12)));

        // Header cells
        let mut sort = self.sort;
        for (i, c) in self.columns.iter().enumerate() {
            let cr = Rect::from_x_y_ranges(xs[i]..=xs[i + 1], head.y_range());
            let active = sort.as_deref().copied().flatten().filter(|s| s.column == i);
            let mut color = t.text_dim;
            let label_g = galley(ui, c.title, typography::semibold(12.5), color, cr.width() - 40.0);
            let gw = label_g.size().x;
            let arrow_w = if c.sortable { 18.0 } else { 0.0 };
            let lx = if c.numeric { cr.right() - 14.0 - gw - arrow_w } else { cr.left() + 14.0 };
            if c.sortable {
                let hit = Rect::from_min_size(pos2(lx - 6.0, cr.top() + 6.0), vec2(gw + arrow_w + 12.0, head_h - 12.0));
                let r = named(ui.interact(hit, self.id.with(("sort", i)), Sense::click()), c.title)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let hv = animations::anim_bool(ui.ctx(), r.id.with("h"), r.hovered(), 0.12);
                if hv > 0.0 {
                    ui.painter().rect_filled(hit, 6.0, t.glass(0.08 * hv));
                }
                if r.hovered() || active.is_some() {
                    color = t.text;
                }
                if r.clicked() {
                    if let Some(s) = sort.as_deref_mut() {
                        *s = match *s {
                            Some(TableSort { column, ascending: true }) if column == i => Some(TableSort { column: i, ascending: false }),
                            Some(TableSort { column, ascending: false }) if column == i => None,
                            _ => Some(TableSort { column: i, ascending: true }),
                        };
                        out.sort_changed = true;
                    }
                }
                let arrow = match active {
                    Some(TableSort { ascending: true, .. }) => lucide::arrow_up(),
                    Some(TableSort { ascending: false, .. }) => lucide::arrow_down(),
                    None => lucide::arrow_up_down(),
                };
                let ac = if active.is_some() { t.text } else { colors::with_alpha(t.text_faint, 0.7) };
                icon_at(ui, pos2(lx + gw + 11.0, cr.center().y), arrow, 13.0, ac);
            }
            ui.painter().galley(pos2(lx, cr.center().y - label_g.size().y / 2.0), label_g, color);
        }

        // Body rows (only those in view)
        let clip = ui.clip_rect();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for row in 0..self.rows {
            let rr = Rect::from_min_size(
                pos2(rect.left(), head.bottom() + row as f32 * self.row_height),
                vec2(w, self.row_height),
            );
            if !clip.intersects(rr) {
                continue;
            }
            let resp = ui.interact(rr, self.id.with(("row", row)), Sense::click());
            let hovered = pointer.is_some_and(|p| rr.contains(p)) && ui.is_enabled() && resp.hovered();
            if hovered {
                out.hovered_row = Some(row);
            }
            let is_sel = self.selected == Some(row);
            let last = row + 1 == self.rows;
            let corner = if last {
                egui::CornerRadius { nw: 0, ne: 0, sw: radius as u8, se: radius as u8 }
            } else {
                egui::CornerRadius::ZERO
            };
            if is_sel {
                ui.painter().rect_filled(rr, corner, colors::with_alpha(t.accent, 0.13));
            } else if hovered {
                ui.painter().rect_filled(rr, corner, t.glass(0.05));
            } else if self.striped && row % 2 == 1 {
                ui.painter().rect_filled(rr, corner, t.glass(0.025));
            }
            if !last {
                ui.painter().hline(rr.x_range(), rr.bottom(), Stroke::new(1.0, t.glass_panel(0.07)));
            }
            if resp.clicked() {
                out.clicked_row = Some(row);
            }
            if resp.double_clicked() {
                out.double_clicked_row = Some(row);
            }
            for (ci, c) in self.columns.iter().enumerate() {
                let cr = Rect::from_x_y_ranges(xs[ci]..=xs[ci + 1], rr.y_range()).shrink2(vec2(14.0, 0.0));
                let layout = if c.numeric {
                    Layout::right_to_left(Align::Center)
                } else {
                    Layout::left_to_right(Align::Center)
                };
                let mut cui = ui.new_child(UiBuilder::new().id_salt(("cell", row, ci)).max_rect(cr).layout(layout));
                cui.set_clip_rect(cr.intersect(clip));
                cell(&mut cui, row, ci);
            }
        }

        ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, t.glass(0.10)), StrokeKind::Inside);
        out.body = Some(body_resp);
        out
    }
}

/// Paints `text` as a table cell label (`strong` uses the primary text color).
pub fn cell_text(ui: &mut Ui, text: &str, strong: bool) -> Response {
    let t = ui.tokens();
    let (font, color) = if strong {
        (typography::semibold(13.5), t.text)
    } else {
        (typography::regular(13.5), t.text_dim)
    };
    let g = galley(ui, text, font, color, ui.available_width());
    let (r, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(r.min, g, color);
    resp
}
