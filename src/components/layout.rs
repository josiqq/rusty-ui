// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Layout primitives: resizable panel groups with draggable dividers.

use egui::{CursorIcon, Id, Rect, Response, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::theme::colors::with_alpha;
use crate::theme::{ThemeUiExt, animations};
use crate::utils::input::named;

/// Panels side by side (or stacked) with dividers you drag to resize them, like an editor's
/// file tree, editor, and preview. Sizes are fractions of the group that you own, so they
/// persist wherever you keep them; a double-click on a divider splits its two panels evenly.
///
/// ```ignore
/// // state: sizes: [f32; 3] = [0.25, 0.5, 0.25]
/// Resizable::horizontal("editor", &mut sizes).height(420.0).show(ui, |ui, i| {
///     ui.label(format!("Panel {i}"));
/// });
/// ```
pub struct Resizable<'a> {
    id: Id,
    sizes: &'a mut [f32],
    vertical: bool,
    extent: Option<f32>,
    min_px: f32,
    grip: bool,
}

impl<'a> Resizable<'a> {
    /// Panels left to right; `sizes` holds one fraction per panel.
    pub fn horizontal(id_salt: impl std::hash::Hash + std::fmt::Debug, sizes: &'a mut [f32]) -> Self {
        Self { id: Id::unique(("rusty-ui-resizable", id_salt)), sizes, vertical: false, extent: None, min_px: 60.0, grip: false }
    }

    /// Panels top to bottom.
    pub fn vertical(id_salt: impl std::hash::Hash + std::fmt::Debug, sizes: &'a mut [f32]) -> Self {
        Self { vertical: true, ..Self::horizontal(id_salt, sizes) }
    }

    /// Height of a horizontal group, or width of a vertical one (default: all available).
    pub fn height(mut self, extent: f32) -> Self {
        self.extent = Some(extent);
        self
    }

    /// Smallest size a panel can be dragged to, in points (default 60).
    pub fn min_size(mut self, px: f32) -> Self {
        self.min_px = px.max(0.0);
        self
    }

    /// Draws a grip on each divider so it reads as draggable.
    pub fn with_grip(mut self, on: bool) -> Self {
        self.grip = on;
        self
    }

    /// Lays out the panels and calls `add(ui, index)` for each; the response is marked
    /// changed while a divider moves.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut Ui, usize)) -> Response {
        let n = self.sizes.len();
        let avail = ui.available_size();
        let size = if self.vertical {
            vec2(self.extent.unwrap_or(avail.x), avail.y.max(100.0))
        } else {
            vec2(avail.x, self.extent.unwrap_or(avail.y).max(60.0))
        };
        let (rect, mut resp) = ui.allocate_exact_size(size, Sense::hover());
        if n == 0 {
            return resp;
        }
        normalize(self.sizes);
        let total = if self.vertical { rect.height() } else { rect.width() };
        let min_frac = (self.min_px / total.max(1.0)).min(1.0 / n as f32);

        // Panels
        let span = |a: f32, b: f32| {
            if self.vertical {
                Rect::from_min_max(pos2(rect.left(), rect.top() + a * total), pos2(rect.right(), rect.top() + b * total))
            } else {
                Rect::from_min_max(pos2(rect.left() + a * total, rect.top()), pos2(rect.left() + b * total, rect.bottom()))
            }
        };
        let mut at = 0.0;
        for i in 0..n {
            let r = span(at, at + self.sizes[i]);
            at += self.sizes[i];
            let mut child = ui.new_child(UiBuilder::new().id_salt(self.id.with(i)).max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(r.intersect(ui.clip_rect()));
            add(&mut child, i);
        }

        // Dividers, registered last so they win over panel content.
        let t = ui.tokens();
        let mut at = 0.0;
        for i in 0..n - 1 {
            at += self.sizes[i];
            let line = span(at, at);
            let hit = line.expand2(if self.vertical { vec2(0.0, 4.0) } else { vec2(4.0, 0.0) });
            let h = named(ui.interact(hit, self.id.with(("divider", i)), Sense::click_and_drag()), "Resize panels")
                .on_hover_cursor(if self.vertical { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal });
            let k = animations::anim_bool(ui.ctx(), h.id.with("h"), h.hovered() || h.dragged(), 0.12);
            let stroke = Stroke::new(1.0 + k, if k > 0.0 { with_alpha(t.accent, 0.35 + 0.5 * k) } else { t.glass(0.12) });
            if self.vertical {
                ui.painter().hline(line.x_range(), line.top(), stroke);
            } else {
                ui.painter().vline(line.left(), line.y_range(), stroke);
            }
            if self.grip {
                let c = line.center();
                let g = Rect::from_center_size(c, if self.vertical { vec2(22.0, 10.0) } else { vec2(10.0, 22.0) });
                ui.painter().rect_filled(g, 4.0, t.bg);
                ui.painter().rect_filled(g, 4.0, t.glass(0.10 + 0.06 * k));
                ui.painter().rect_stroke(g, 4.0, Stroke::new(1.0, t.glass(0.18)), egui::StrokeKind::Inside);
                for d in [-4.0, 0.0, 4.0] {
                    let p = if self.vertical { c + vec2(d, 0.0) } else { c + vec2(0.0, d) };
                    ui.painter().circle_filled(p, 1.1, t.text_dim);
                }
            }
            if h.dragged() {
                let delta = ui.input(|i| i.pointer.delta());
                let d = if self.vertical { delta.y } else { delta.x } / total.max(1.0);
                if d != 0.0 {
                    let pair = self.sizes[i] + self.sizes[i + 1];
                    let a = (self.sizes[i] + d).clamp(min_frac, (pair - min_frac).max(min_frac));
                    self.sizes[i] = a;
                    self.sizes[i + 1] = pair - a;
                    resp.mark_changed();
                }
            }
            if h.double_clicked() {
                let pair = self.sizes[i] + self.sizes[i + 1];
                self.sizes[i] = pair / 2.0;
                self.sizes[i + 1] = pair / 2.0;
                resp.mark_changed();
            }
        }
        resp
    }
}

/// Scales `sizes` to sum to 1, replacing bad values with an even split.
fn normalize(sizes: &mut [f32]) {
    let sum: f32 = sizes.iter().sum();
    if !sum.is_finite() || sum <= 0.0 || sizes.iter().any(|s| !s.is_finite() || *s < 0.0) {
        let even = 1.0 / sizes.len() as f32;
        sizes.iter_mut().for_each(|s| *s = even);
    } else if (sum - 1.0).abs() > 1e-4 {
        sizes.iter_mut().for_each(|s| *s /= sum);
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn sizes_normalize_or_reset() {
        let mut a = [2.0, 2.0];
        normalize(&mut a);
        assert_eq!(a, [0.5, 0.5]);
        let mut b = [f32::NAN, 1.0, 1.0];
        normalize(&mut b);
        assert!(b.iter().all(|v| (*v - 1.0 / 3.0).abs() < 1e-6));
    }
}
