// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Disclosure and wayfinding components: tabs with an animated indicator, collapsibles and
//! accordions, breadcrumbs, and pagination.

use egui::{Align2, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::components::buttons::Button;
use crate::components::feedback::control_radius;
use crate::theme::{ThemeUiExt, animations, colors, typography};
use crate::utils::icons::{Icon, icon, icon_at, icon_turned, lucide};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::galley;

// ------------------------------------------------------------------ Tabs

/// Look of a [`Tabs`] strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabsVariant {
    /// Labels over a hairline, with an accent bar under the active tab.
    #[default]
    Underline,
    /// Labels in a tinted track, with a raised pill behind the active tab.
    Pills,
}

/// Horizontal tab strip whose indicator glides to the selected tab.
pub struct Tabs<'a, T: PartialEq + Clone> {
    selected: &'a mut T,
    tabs: &'a [(T, &'a str)],
    variant: TabsVariant,
    full_width: bool,
}

impl<'a, T: PartialEq + Clone> Tabs<'a, T> {
    pub fn new(selected: &'a mut T, tabs: &'a [(T, &'a str)]) -> Self {
        Self { selected, tabs, variant: TabsVariant::Underline, full_width: false }
    }

    pub fn variant(mut self, variant: TabsVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn pills(self) -> Self {
        self.variant(TabsVariant::Pills)
    }

    /// Stretches tabs to share the available width equally.
    pub fn full_width(mut self, on: bool) -> Self {
        self.full_width = on;
        self
    }

    /// Shows the strip; the response is marked changed when the selection changed.
    pub fn show(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let pills = self.variant == TabsVariant::Pills;
        let (h, pad, inset) = if pills { (36.0, 14.0, 3.0) } else { (38.0, 12.0, 0.0) };
        let font = typography::semibold(13.5);
        let galleys: Vec<_> = self
            .tabs
            .iter()
            .map(|(_, l)| galley(ui, l, font.clone(), Color32::PLACEHOLDER, f32::INFINITY))
            .collect();
        let natural: Vec<f32> = galleys.iter().map(|g| g.size().x + 2.0 * pad).collect();
        let total_natural: f32 = natural.iter().sum::<f32>() + 2.0 * inset;
        let width = if self.full_width { ui.available_width() } else { total_natural };
        let (rect, mut resp) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        let n = self.tabs.len().max(1) as f32;
        let widths: Vec<f32> = if self.full_width {
            vec![(width - 2.0 * inset) / n; self.tabs.len()]
        } else {
            natural
        };

        let radius = control_radius(ui, h);
        if pills {
            ui.painter().rect_filled(rect, radius, t.glass(0.07));
        } else {
            ui.painter()
                .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.glass_panel(0.12)));
        }

        // Tab hit boxes
        let mut x = rect.left() + inset;
        let mut sel_rect = None;
        let mut changed = false;
        let mut cells = Vec::with_capacity(self.tabs.len());
        for (i, (value, label)) in self.tabs.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(x, rect.top() + inset), vec2(widths[i], h - 2.0 * inset));
            x += widths[i];
            let r = named(ui.interact(cell, resp.id.with(("tab", i)), Sense::click()), label)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = *self.selected == *value;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, *label));
            if r.clicked() && !on {
                *self.selected = value.clone();
                changed = true;
            }
            cells.push((cell, r));
        }
        for (i, (value, _)) in self.tabs.iter().enumerate() {
            if *self.selected == *value {
                sel_rect = Some(cells[i].0);
            }
        }

        // Gliding indicator
        if let Some(target) = sel_rect {
            let secs = 0.22 * animations::speed(ui.ctx());
            let x0 = ui.ctx().animate_value_with_time(resp.id.with("ind-x"), target.left(), secs);
            let w = ui.ctx().animate_value_with_time(resp.id.with("ind-w"), target.width(), secs);
            if pills {
                let r = Rect::from_min_size(pos2(x0, target.top()), vec2(w, target.height()));
                let fill = if t.light { Color32::WHITE } else { t.glass(0.14) };
                ui.painter().rect_filled(r, (radius - inset).max(2.0), fill);
                if t.light {
                    ui.painter().rect_stroke(r, (radius - inset).max(2.0), Stroke::new(1.0, t.glass(0.08)), StrokeKind::Inside);
                }
            } else {
                let bar = Rect::from_min_size(pos2(x0 + 6.0, rect.bottom() - 2.0), vec2((w - 12.0).max(4.0), 2.0));
                ui.painter().rect_filled(bar, 1.0, t.accent);
            }
        }

        for (i, ((cell, r), g)) in cells.iter().zip(galleys).enumerate() {
            let on = *self.selected == self.tabs[i].0;
            let hv = animations::anim_bool(ui.ctx(), r.id.with("h"), r.hovered(), 0.12);
            let c = if on { t.text } else { colors::lerp_color(t.text_dim, t.text, hv) };
            ui.painter().galley(cell.center() - g.size() / 2.0, g, c);
            focus_ring(ui, r, *cell, radius);
        }

        if changed {
            resp.mark_changed();
        }
        resp
    }
}

// ------------------------------------------------------------------ Collapsible & Accordion

/// Result of showing a [`Collapsible`].
pub struct CollapsibleResponse<R> {
    /// The clickable header row.
    pub header: Response,
    /// The header was clicked this frame (the open state already flipped).
    pub toggled: bool,
    /// The body closure's output, when the body was laid out this frame.
    pub body: Option<R>,
}

/// Header row that expands to reveal its body with an animated height.
pub struct Collapsible<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    icon: Option<Icon>,
    open: &'a mut bool,
    bordered: bool,
}

impl<'a> Collapsible<'a> {
    pub fn new(title: &'a str, open: &'a mut bool) -> Self {
        Self { title, subtitle: None, icon: None, open, bordered: true }
    }

    pub fn subtitle(mut self, text: &'a str) -> Self {
        self.subtitle = Some(text);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draws a hairline under the section (on by default, as in accordions).
    pub fn bordered(mut self, on: bool) -> Self {
        self.bordered = on;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> CollapsibleResponse<R> {
        let t = ui.tokens();
        let w = ui.available_width();
        let h = if self.subtitle.is_some() { 56.0 } else { 46.0 };
        let (rect, header) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let header = named(header, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);
        let toggled = header.clicked();
        if toggled {
            *self.open = !*self.open;
        }
        let open = *self.open;
        header.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, self.title));

        let hv = animations::anim_bool(ui.ctx(), header.id.with("h"), header.hovered(), 0.12);
        if hv > 0.0 {
            ui.painter().rect_filled(rect, control_radius(ui, 28.0), t.glass(0.05 * hv));
        }
        focus_ring(ui, &header, rect, control_radius(ui, 28.0));

        let mut x = rect.left() + 10.0;
        if let Some(i) = self.icon {
            icon_at(ui, pos2(x + 9.0, rect.center().y), i, 17.0, t.text_dim);
            x += 30.0;
        }
        let title_g = galley(ui, self.title, typography::semibold(14.5), t.text, w - 80.0);
        match self.subtitle {
            Some(sub) => {
                let sub_g = galley(ui, sub, typography::regular(12.5), t.text_dim, w - 80.0);
                let total = title_g.size().y + 2.0 + sub_g.size().y;
                let top = rect.center().y - total / 2.0;
                let th = title_g.size().y;
                ui.painter().galley(pos2(x, top), title_g, t.text);
                ui.painter().galley(pos2(x, top + th + 2.0), sub_g, t.text_dim);
            }
            None => {
                ui.painter().galley(pos2(x, rect.center().y - title_g.size().y / 2.0), title_g, t.text);
            }
        }

        let k = animations::anim_bool_soft(ui.ctx(), header.id.with("open"), open, 0.22);
        icon_turned(
            ui,
            pos2(rect.right() - 18.0, rect.center().y),
            icon::CHEVRON_DOWN,
            16.0,
            colors::lerp_color(t.text_dim, t.text, hv),
            180.0 * k,
        );

        let mut body = None;
        if k > 0.0 {
            // The clip must be set before the body paints, so it uses last frame's height.
            let h_id = header.id.with("body-h");
            let prev_h: f32 = ui.ctx().data(|d| d.get_temp(h_id)).unwrap_or(0.0);
            let top = ui.cursor().min;
            let max = Rect::from_min_size(top, vec2(w, f32::INFINITY));
            let mut child = ui.new_child(UiBuilder::new().max_rect(max).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(Rect::from_min_size(top, vec2(w, (prev_h * k).floor())).intersect(ui.clip_rect()));
            child.multiply_opacity(k);
            let inner = egui::Frame::NONE
                .inner_margin(egui::Margin { left: 10, right: 10, top: 2, bottom: 14 })
                .show(&mut child, add)
                .inner;
            let full_h = child.min_rect().height();
            if (full_h - prev_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(h_id, full_h));
                ui.ctx().request_repaint();
            }
            ui.allocate_rect(Rect::from_min_size(top, vec2(w, (full_h * k).floor())), Sense::hover());
            body = Some(inner);
        }

        if self.bordered {
            let y = ui.cursor().top();
            ui.painter().hline(rect.x_range(), y, Stroke::new(1.0, t.glass_panel(0.10)));
            ui.add_space(1.0);
        }

        CollapsibleResponse { header, toggled, body }
    }
}

/// One section of a single-open accordion: opening it closes whichever was open (`*open`).
pub fn accordion_item<R>(
    ui: &mut Ui,
    open: &mut Option<usize>,
    index: usize,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> CollapsibleResponse<R> {
    let mut is_open = *open == Some(index);
    let out = Collapsible::new(title, &mut is_open).show(ui, add);
    if out.toggled {
        *open = is_open.then_some(index);
    }
    out
}

// ------------------------------------------------------------------ Breadcrumb

/// Path of locations ("Home › Projects › Design"); every crumb but the last is clickable.
pub struct Breadcrumb<'a> {
    items: &'a [&'a str],
}

impl<'a> Breadcrumb<'a> {
    pub fn new(items: &'a [&'a str]) -> Self {
        Self { items }
    }

    /// Returns the index of the clicked crumb, if any.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let t = ui.tokens();
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let last = self.items.len().saturating_sub(1);
            for (i, label) in self.items.iter().enumerate() {
                if i == last {
                    let g = galley(ui, label, typography::semibold(13.5), t.text, f32::INFINITY);
                    let (r, _) = ui.allocate_exact_size(g.size() + vec2(0.0, 6.0), Sense::hover());
                    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, t.text);
                } else {
                    let g = galley(ui, label, typography::regular(13.5), t.text_dim, f32::INFINITY);
                    let (r, resp) = ui.allocate_exact_size(g.size() + vec2(0.0, 6.0), Sense::click());
                    let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
                    let c = if resp.hovered() { t.text } else { t.text_dim };
                    let top = r.center().y - g.size().y / 2.0;
                    let gw = g.size().x;
                    ui.painter().galley(pos2(r.left(), top), g, c);
                    if resp.hovered() {
                        ui.painter().hline(r.left()..=r.left() + gw, top + 16.0, Stroke::new(1.0, c));
                    }
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                    let (sep, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
                    icon_at(ui, sep.center(), icon::CHEVRON_RIGHT, 13.0, t.text_faint);
                }
            }
        });
        clicked
    }
}

// ------------------------------------------------------------------ Pagination

/// Page switcher: previous/next buttons around page numbers, eliding long runs with "…".
pub struct Pagination<'a> {
    page: &'a mut usize,
    pages: usize,
    siblings: usize,
}

impl<'a> Pagination<'a> {
    /// `page` is zero-based; `pages` is the total page count.
    pub fn new(page: &'a mut usize, pages: usize) -> Self {
        Self { page, pages: pages.max(1), siblings: 1 }
    }

    /// How many page numbers to show on each side of the current one (default 1).
    pub fn siblings(mut self, n: usize) -> Self {
        self.siblings = n;
        self
    }

    /// Returns `true` when the page changed.
    pub fn show(self, ui: &mut Ui) -> bool {
        let pages = self.pages;
        *self.page = (*self.page).min(pages - 1);
        let cur = *self.page;
        let mut next = cur;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if Button::new("Previous").ghost().small().icon(lucide::chevrons_left()).disabled(cur == 0).show(ui).clicked() {
                next = cur.saturating_sub(1);
            }
            for slot in page_slots(cur, pages, self.siblings) {
                match slot {
                    Some(p) => {
                        let label = (p + 1).to_string();
                        let b = Button::new(&label).small().min_width(32.0);
                        let b = if p == cur { b.outline() } else { b.ghost() };
                        if b.show(ui).clicked() {
                            next = p;
                        }
                    }
                    None => {
                        let (r, _) = ui.allocate_exact_size(vec2(26.0, 30.0), Sense::hover());
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, "…", typography::regular(14.0), ui.tokens().text_dim);
                    }
                }
            }
            if Button::new("Next")
                .ghost()
                .small()
                .trailing_icon(lucide::chevrons_right())
                .disabled(cur + 1 >= pages)
                .show(ui)
                .clicked()
            {
                next = (cur + 1).min(pages - 1);
            }
        });
        let changed = next != cur;
        *self.page = next;
        changed
    }
}

/// Page numbers to display (`None` = ellipsis): first, last, and `siblings` around `cur`.
pub fn page_slots(cur: usize, pages: usize, siblings: usize) -> Vec<Option<usize>> {
    let pages = pages.max(1);
    let cur = cur.min(pages - 1);
    let lo = cur.saturating_sub(siblings).max(1);
    let hi = (cur + siblings).min(pages.saturating_sub(2));
    let mut out = vec![Some(0)];
    if lo > 1 {
        out.push(if lo == 2 { Some(1) } else { None });
    }
    for p in lo..=hi {
        if p > 0 && p < pages - 1 {
            out.push(Some(p));
        }
    }
    if hi + 2 < pages {
        out.push(if hi + 3 == pages { Some(pages - 2) } else { None });
    }
    if pages > 1 {
        out.push(Some(pages - 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::page_slots;

    #[test]
    fn page_slots_elide_long_runs() {
        assert_eq!(page_slots(0, 1, 1), vec![Some(0)]);
        assert_eq!(page_slots(0, 3, 1), vec![Some(0), Some(1), Some(2)]);
        assert_eq!(page_slots(5, 20, 1), vec![Some(0), None, Some(4), Some(5), Some(6), None, Some(19)]);
        assert_eq!(page_slots(0, 20, 1), vec![Some(0), Some(1), None, Some(19)]);
        assert_eq!(page_slots(19, 20, 1), vec![Some(0), None, Some(18), Some(19)]);
        assert_eq!(page_slots(2, 7, 1), vec![Some(0), Some(1), Some(2), Some(3), None, Some(6)]);
    }
}
