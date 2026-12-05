// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Data visualization: line and area charts, bar charts, donut charts, sparklines, and KPI
//! stat cards.
//!
//! Every chart draws itself in when it first becomes visible (a sweep for lines, a staggered
//! rise for bars, an arc for donuts) and glides to new values when its data changes, so a
//! date-range switch morphs the chart instead of snapping. Both follow the animation speed of
//! the active theme and are skipped entirely when animations are off.

use egui::epaint::CornerRadius;
use egui::{
    Align2, Color32, Id, LayerId, Mesh, Order, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, pos2, vec2,
};

use crate::components::feedback::{Badge, BadgeVariant, Intent};
use crate::components::inputs::to_hsv;
use crate::theme::colors::with_alpha;
use crate::theme::{ThemeUiExt, animations, typography};
use crate::utils::icons::{Icon, icon_at, lucide};
use crate::utils::text::galley;

// ------------------------------------------------------------------ palette

/// Series color `i` of the chart palette: the theme accent first, then hues picked to stay
/// apart from it (a palette color within 30° of the accent's hue is skipped).
pub fn chart_color(ui: &Ui, i: usize) -> Color32 {
    let t = ui.tokens();
    if i == 0 {
        return t.readable_accent();
    }
    const DARK: [Color32; 6] = [
        Color32::from_rgb(96, 165, 250),
        Color32::from_rgb(45, 212, 191),
        Color32::from_rgb(251, 191, 36),
        Color32::from_rgb(167, 139, 250),
        Color32::from_rgb(244, 114, 182),
        Color32::from_rgb(163, 230, 53),
    ];
    const LIGHT: [Color32; 6] = [
        Color32::from_rgb(37, 99, 235),
        Color32::from_rgb(13, 148, 136),
        Color32::from_rgb(217, 119, 6),
        Color32::from_rgb(124, 58, 237),
        Color32::from_rgb(219, 39, 119),
        Color32::from_rgb(101, 163, 13),
    ];
    let set = if t.light { LIGHT } else { DARK };
    let [ah, as_, _] = to_hsv(t.accent);
    let apart = |c: &Color32| {
        if as_ < 0.2 {
            return true; // A gray accent clashes with no hue.
        }
        let d = (to_hsv(*c)[0] - ah).abs();
        d.min(1.0 - d) * 360.0 >= 30.0
    };
    let usable: Vec<Color32> = set.iter().copied().filter(apart).collect();
    usable[(i - 1) % usable.len()]
}

// ------------------------------------------------------------------ scales and formatting

/// Rounds `[lo, hi]` out to a "nice" axis range for about `ticks` ticks. Returns
/// `(lo, hi, step)`, where the step is 1, 2, 2.5 or 5 times a power of ten.
pub fn nice_scale(lo: f32, hi: f32, ticks: usize) -> (f32, f32, f32) {
    let (mut lo, mut hi) = if lo.is_finite() && hi.is_finite() { (lo.min(hi), lo.max(hi)) } else { (0.0, 1.0) };
    if hi - lo < 1e-6 {
        if lo == 0.0 {
            hi = 1.0;
        } else {
            let pad = lo.abs() * 0.1;
            lo -= pad;
            hi += pad;
        }
    }
    let raw = (hi - lo) / ticks.max(2) as f32;
    let mag = 10f32.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * mag);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

/// Compact number for axis labels: `950`, `1.2k`, `3.4M`, `0.25`.
pub fn compact_number(v: f32) -> String {
    let a = v.abs();
    let trim = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    if a >= 1e9 {
        format!("{}B", trim(format!("{:.1}", v / 1e9)))
    } else if a >= 1e6 {
        format!("{}M", trim(format!("{:.1}", v / 1e6)))
    } else if a >= 1e4 {
        format!("{}k", trim(format!("{:.1}", v / 1e3)))
    } else if a >= 1000.0 {
        let n = v.round() as i64;
        let (sign, n) = (if n < 0 { "-" } else { "" }, n.abs());
        format!("{sign}{},{:03}", n / 1000, n % 1000)
    } else if a >= 100.0 || v.fract().abs() < 1e-4 {
        format!("{v:.0}")
    } else {
        trim(format!("{v:.2}"))
    }
}

type Format<'a> = Box<dyn Fn(f32) -> String + 'a>;

// ------------------------------------------------------------------ motion

#[derive(Clone, Default)]
struct ChartMotion {
    last_pass: u64,
    since: Option<f64>,
    from: Vec<Vec<f32>>,
    to: Vec<Vec<f32>>,
    changed: f64,
}

/// Entrance progress (linear `0..=1`, from when `rect` first became visible this showing)
/// and `data` glided from its previous values. A chart that was not drawn on the previous
/// pass (another page was open) enters again.
fn chart_motion(ui: &Ui, id: Id, rect: Rect, data: Vec<Vec<f32>>) -> (f32, Vec<Vec<f32>>) {
    let ctx = ui.ctx();
    if animations::anim_off(ctx) {
        return (1.0, data);
    }
    let now = ui.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let mut m = ctx.data(|d| d.get_temp::<ChartMotion>(id)).unwrap_or_default();

    let fresh = m.to.is_empty() || m.last_pass + 1 < pass;
    if fresh {
        m.since = None;
        m.from = data.clone();
        m.to = data.clone();
    }
    if m.since.is_none() && ui.is_rect_visible(rect) {
        m.since = Some(now);
    }
    let glide = animations::secs(ctx, 0.45);
    let p = animations::ease_in_out(((now - m.changed) / glide) as f32);
    if m.to != data {
        let same_shape = m.to.len() == data.len() && m.to.iter().zip(&data).all(|(a, b)| a.len() == b.len());
        m.from = if same_shape { lerp_sets(&m.from, &m.to, p) } else { data.clone() };
        m.to = data;
        m.changed = now;
    }
    let p = animations::ease_in_out(((now - m.changed) / glide) as f32);
    let shown = lerp_sets(&m.from, &m.to, p);
    let enter = m.since.map_or(0.0, |s| ((now - s) / animations::secs(ctx, 0.9)).clamp(0.0, 1.0) as f32);
    m.last_pass = pass;
    ctx.data_mut(|d| d.insert_temp(id, m));
    if p < 1.0 || enter < 1.0 {
        ctx.request_repaint();
    }
    (enter, shown)
}

fn lerp_sets(a: &[Vec<f32>], b: &[Vec<f32>], t: f32) -> Vec<Vec<f32>> {
    if t >= 1.0 || a.len() != b.len() {
        return b.to_vec();
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            if x.len() != y.len() {
                return y.clone();
            }
            x.iter().zip(y).map(|(p, q)| p + (q - p) * t).collect()
        })
        .collect()
}

/// Staggered progress of element `i` of `n` while the whole entrance runs from 0 to 1.
fn staggered(enter: f32, i: usize, n: usize) -> f32 {
    let spread = 0.45;
    let delay = if n > 1 { spread * i as f32 / (n - 1) as f32 } else { 0.0 };
    animations::ease_out((enter - delay) / (1.0 - spread))
}

// ------------------------------------------------------------------ geometry

fn to_points(rect: Rect, values: &[f32], lo: f32, hi: f32) -> Vec<Pos2> {
    let n = values.len().max(2) - 1;
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = if values.len() == 1 { rect.center().x } else { rect.left() + rect.width() * i as f32 / n as f32 };
            pos2(x, rect.bottom() - rect.height() * ((v - lo) / (hi - lo).max(1e-6)))
        })
        .collect()
}

/// Samples a monotone cubic (Fritsch–Carlson) through `p`: smooth like a spline, but it never
/// overshoots past neighboring points, so a flat month stays flat.
fn monotone(p: &[Pos2], samples: usize) -> Vec<Pos2> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let d: Vec<f32> = p.windows(2).map(|w| (w[1].y - w[0].y) / (w[1].x - w[0].x).max(1e-6)).collect();
    let mut m = vec![0.0; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for i in 0..n - 1 {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let k = 3.0 / s.sqrt();
            m[i] = k * a * d[i];
            m[i + 1] = k * b * d[i];
        }
    }
    let mut out = Vec::with_capacity((n - 1) * samples + 1);
    for i in 0..n - 1 {
        let (p0, p1) = (p[i], p[i + 1]);
        let h = p1.x - p0.x;
        for s in 0..samples {
            let t = s as f32 / samples as f32;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p0.y
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (-2.0 * t3 + 3.0 * t2) * p1.y
                + (t3 - t2) * h * m[i + 1];
            out.push(pos2(p0.x + h * t, y));
        }
    }
    out.push(p[n - 1]);
    out
}

/// The part of a left-to-right polyline left of `x`, cut exactly at `x`.
fn clip_to_x(points: &[Pos2], x: f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(points.len());
    for w in points.windows(2) {
        if w[0].x > x {
            break;
        }
        out.push(w[0]);
        if w[1].x > x {
            let t = (x - w[0].x) / (w[1].x - w[0].x).max(1e-6);
            out.push(w[0].lerp(w[1], t));
            return out;
        }
    }
    if let Some(last) = points.last().filter(|p| p.x <= x) {
        out.push(*last);
    }
    out
}

fn area_mesh(points: &[Pos2], base: f32, top: f32, color: Color32, strength: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let h = (base - top).max(1.0);
    for p in points {
        let k = ((base - p.y) / h).clamp(0.0, 1.0);
        mesh.colored_vertex(*p, with_alpha(color, strength * (0.3 + 0.7 * k)));
        mesh.colored_vertex(pos2(p.x, base), with_alpha(color, 0.0));
    }
    for i in 0..points.len().saturating_sub(1) as u32 {
        let b = i * 2;
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b + 1, b + 3, b + 2);
    }
    mesh
}

// ------------------------------------------------------------------ tooltip & legend

/// Floating readout drawn above everything near `anchor`, kept inside the window: a title
/// and one row per value with its color swatch.
fn paint_tooltip(ui: &Ui, id: Id, anchor: Pos2, title: &str, rows: &[(Color32, String, String)]) {
    let t = ui.tokens();
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, id.with("tip")));
    let title_g = painter.layout_no_wrap(title.to_string(), typography::semibold(12.0), t.text);
    let rows_g: Vec<_> = rows
        .iter()
        .map(|(c, name, value)| {
            (
                *c,
                painter.layout_no_wrap(name.clone(), typography::regular(12.0), t.text_dim),
                painter.layout_no_wrap(value.clone(), typography::semibold(12.0), t.text),
            )
        })
        .collect();
    let row_h = 18.0;
    let names_w = rows_g.iter().map(|r| r.1.size().x).fold(0.0, f32::max);
    let values_w = rows_g.iter().map(|r| r.2.size().x).fold(0.0, f32::max);
    let w = (16.0 + names_w + 16.0 + values_w).max(title_g.size().x) + 20.0;
    let h = 10.0 + title_g.size().y + 4.0 + row_h * rows_g.len() as f32 + 6.0;
    let screen = ui.ctx().content_rect();
    let mut tip = Rect::from_min_size(anchor + vec2(14.0, -h / 2.0), vec2(w, h));
    if tip.right() > screen.right() - 8.0 {
        tip = tip.translate(vec2(-w - 28.0, 0.0));
    }
    let tip = tip.translate(vec2(0.0, (screen.top() + 8.0 - tip.top()).max(0.0) - (tip.bottom() - screen.bottom() + 8.0).max(0.0)));

    painter.add(egui::epaint::RectShape::filled(tip.translate(vec2(0.0, 3.0)), 10.0, Color32::from_black_alpha(40)).with_blur_width(12.0));
    painter.rect_filled(tip, 8.0, t.menu_fill_solid);
    painter.rect_stroke(tip, 8.0, Stroke::new(1.0, t.glass(0.12)), StrokeKind::Inside);
    let mut y = tip.top() + 8.0;
    let th = title_g.size().y;
    painter.galley(pos2(tip.left() + 10.0, y), title_g, t.text);
    y += th + 4.0;
    for (c, name, value) in rows_g {
        let cy = y + row_h / 2.0;
        painter.rect_filled(Rect::from_center_size(pos2(tip.left() + 15.0, cy), vec2(8.0, 8.0)), 2.0, c);
        painter.galley(pos2(tip.left() + 26.0, cy - name.size().y / 2.0), name, t.text_dim);
        painter.galley(pos2(tip.right() - 10.0 - value.size().x, cy - value.size().y / 2.0), value, t.text);
        y += row_h;
    }
}

/// A row of color swatches with labels, for charts whose built-in legend is turned off.
pub fn chart_legend(ui: &mut Ui, items: &[(&str, Color32)]) -> Response {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (label, color) in items {
            legend_item(ui, label, *color);
        }
    })
    .response
}

fn legend_item(ui: &mut Ui, label: &str, color: Color32) {
    let t = ui.tokens();
    let g = galley(ui, label, typography::regular(12.0), t.text_dim, 240.0);
    let (r, _) = ui.allocate_exact_size(vec2(14.0 + g.size().x, 18.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_center_size(pos2(r.left() + 4.0, r.center().y), vec2(8.0, 8.0)), 2.0, color);
    ui.painter().galley(pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, t.text_dim);
}

// ------------------------------------------------------------------ series

/// How a [`LineChart`] series is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SeriesKind {
    /// A solid line.
    #[default]
    Line,
    /// A solid line over a fill that fades toward the baseline.
    Area,
    /// A dashed line, for comparisons such as "last year" or a target.
    Dashed,
}

/// One named data series of a [`LineChart`] or [`BarChart`].
#[derive(Clone, Debug)]
pub struct Series<'a> {
    name: &'a str,
    values: &'a [f32],
    color: Option<Color32>,
    kind: SeriesKind,
}

impl<'a> Series<'a> {
    pub fn new(name: &'a str, values: &'a [f32]) -> Self {
        Self { name, values, color: None, kind: SeriesKind::Line }
    }

    /// Overrides the palette color.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Fills the area under the line (line charts only).
    pub fn area(mut self) -> Self {
        self.kind = SeriesKind::Area;
        self
    }

    /// Draws the line dashed (line charts only).
    pub fn dashed(mut self) -> Self {
        self.kind = SeriesKind::Dashed;
        self
    }
}

/// What a chart reports back after drawing.
pub struct ChartResponse {
    pub response: Response,
    /// Index of the category under the pointer, if any.
    pub hovered: Option<usize>,
}

/// Shared builder state of the cartesian charts.
struct Axes<'a> {
    id: Id,
    labels: &'a [&'a str],
    series: Vec<Series<'a>>,
    height: f32,
    y_range: Option<(f32, f32)>,
    zero_based: bool,
    y_format: Option<Format<'a>>,
    value_format: Option<Format<'a>>,
    legend: Option<bool>,
    grid: bool,
}

impl<'a> Axes<'a> {
    fn new(id: Id, labels: &'a [&'a str]) -> Self {
        Self {
            id,
            labels,
            series: Vec::new(),
            height: 260.0,
            y_range: None,
            zero_based: true,
            y_format: None,
            value_format: None,
            legend: None,
            grid: true,
        }
    }

    fn colors(&self, ui: &Ui) -> Vec<Color32> {
        let mut auto = 0;
        self.series
            .iter()
            .map(|s| {
                s.color.unwrap_or_else(|| {
                    let c = if s.kind == SeriesKind::Dashed { ui.tokens().text_faint } else { chart_color(ui, auto) };
                    if s.kind != SeriesKind::Dashed {
                        auto += 1;
                    }
                    c
                })
            })
            .collect()
    }

    fn y_label(&self, v: f32) -> String {
        self.y_format.as_ref().map_or_else(|| compact_number(v), |f| f(v))
    }

    fn value_label(&self, v: f32) -> String {
        match (&self.value_format, &self.y_format) {
            (Some(f), _) | (None, Some(f)) => f(v),
            _ => compact_number(v),
        }
    }

    /// Nice axis range for `values` (the stacked totals for stacked bars).
    fn range(&self, values: impl Iterator<Item = f32>) -> (f32, f32) {
        if let Some(r) = self.y_range {
            return r;
        }
        let (mut lo, mut hi) = values.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        if lo > hi {
            (lo, hi) = (0.0, 1.0);
        }
        if self.zero_based {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        let (lo, hi, _) = nice_scale(lo, hi, 5);
        (lo, hi)
    }

    /// Allocates the chart, draws the legend, gridlines and axis labels, and returns the
    /// outer rect, the plot rect and the hover response.
    fn frame(&self, ui: &mut Ui, colors: &[Color32], lo: f32, hi: f32, band: bool) -> (Rect, Rect, Response) {
        let t = ui.tokens();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), self.height.max(100.0)), Sense::hover());
        let mut top = rect.top() + 6.0;
        if self.legend.unwrap_or(self.series.len() > 1) {
            let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 20.0))));
            let items: Vec<(&str, Color32)> = self.series.iter().zip(colors).map(|(s, c)| (s.name, *c)).collect();
            chart_legend(&mut child, &items);
            top += 26.0;
        }

        // Ticks on multiples of the step, so they stay put while a changing range glides.
        let (_, _, step) = nice_scale(lo, hi, 5);
        let mut tick_labels: Vec<(f32, String)> = Vec::new();
        let mut v = (lo / step - 1e-3).ceil() * step;
        while v <= hi + step * 1e-3 && tick_labels.len() < 14 {
            let v0 = if v.abs() < step * 1e-3 { 0.0 } else { v };
            tick_labels.push((v0, self.y_label(v0)));
            v += step;
        }
        let label_w = tick_labels
            .iter()
            .map(|(_, s)| ui.painter().layout_no_wrap(s.clone(), typography::regular(11.0), t.text_faint).size().x)
            .fold(0.0, f32::max);
        let plot = Rect::from_min_max(pos2(rect.left() + label_w + 12.0, top), pos2(rect.right() - 6.0, rect.bottom() - 24.0));

        for (v, s) in &tick_labels {
            let y = plot.bottom() - plot.height() * (v - lo) / (hi - lo).max(1e-6);
            if self.grid || v.abs() < 1e-6 {
                let a = if v.abs() < 1e-6 { 0.14 } else { 0.06 };
                ui.painter().hline(plot.x_range(), y, Stroke::new(1.0, t.glass_panel(a)));
            }
            ui.painter().text(pos2(plot.left() - 10.0, y), Align2::RIGHT_CENTER, s, typography::regular(11.0), t.text_faint);
        }

        // X labels, thinned out so they never collide.
        let n = self.labels.len();
        if n > 0 {
            let widest = self
                .labels
                .iter()
                .map(|l| ui.painter().layout_no_wrap(l.to_string(), typography::regular(11.0), t.text_faint).size().x)
                .fold(0.0, f32::max);
            let slot = if band { plot.width() / n as f32 } else { plot.width() / (n.max(2) - 1) as f32 };
            let every = ((widest + 14.0) / slot.max(1.0)).ceil().max(1.0) as usize;
            for (i, l) in self.labels.iter().enumerate().step_by(every) {
                let x = x_at(plot, i, n, band);
                ui.painter().text(pos2(x, plot.bottom() + 8.0), Align2::CENTER_TOP, *l, typography::regular(11.0), t.text_faint);
            }
        }
        (rect, plot, resp)
    }

    fn hovered(&self, resp: &Response, plot: Rect, band: bool) -> Option<usize> {
        let n = self.labels.len().max(self.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        let p = resp.hover_pos().filter(|p| plot.expand2(vec2(8.0, 16.0)).contains(*p))?;
        if n == 0 {
            return None;
        }
        let f = (p.x - plot.left()) / plot.width();
        let i = if band { (f * n as f32).floor() } else { (f * (n.max(2) - 1) as f32).round() };
        Some((i.max(0.0) as usize).min(n - 1))
    }
}

/// Center x of category `i` of `n`: on the gridline for lines, mid-band for bars.
fn x_at(plot: Rect, i: usize, n: usize, band: bool) -> f32 {
    if band {
        plot.left() + plot.width() * (i as f32 + 0.5) / n as f32
    } else if n < 2 {
        plot.center().x
    } else {
        plot.left() + plot.width() * i as f32 / (n - 1) as f32
    }
}

macro_rules! axes_builders {
    () => {
        /// Adds a data series; each value lines up with the label at the same index.
        pub fn series(mut self, series: Series<'a>) -> Self {
            self.axes.series.push(series);
            self
        }

        /// Total height including the axis labels and legend (default 260).
        pub fn height(mut self, height: f32) -> Self {
            self.axes.height = height;
            self
        }

        /// Fixes the y axis instead of fitting it to the data.
        pub fn y_range(mut self, lo: f32, hi: f32) -> Self {
            self.axes.y_range = Some((lo.min(hi), lo.max(hi)));
            self
        }

        /// Fits the y axis to the data rather than always including zero.
        pub fn fit_data(mut self) -> Self {
            self.axes.zero_based = false;
            self
        }

        /// Formats the y-axis labels, e.g. `|v| format!("${v:.0}k")`. Also used in the
        /// tooltip unless [`Self::value_format`] is set.
        pub fn y_format(mut self, f: impl Fn(f32) -> String + 'a) -> Self {
            self.axes.y_format = Some(Box::new(f));
            self
        }

        /// Formats values in the hover tooltip.
        pub fn value_format(mut self, f: impl Fn(f32) -> String + 'a) -> Self {
            self.axes.value_format = Some(Box::new(f));
            self
        }

        /// Shows or hides the legend (shown by default with two or more series).
        pub fn legend(mut self, show: bool) -> Self {
            self.axes.legend = Some(show);
            self
        }

        /// Hides the horizontal gridlines, keeping the baseline.
        pub fn no_grid(mut self) -> Self {
            self.axes.grid = false;
            self
        }
    };
}

// ------------------------------------------------------------------ LineChart

/// Line and area chart over categorical x labels, with a hover guide and tooltip.
///
/// ```ignore
/// LineChart::new("revenue", &MONTHS)
///     .series(Series::new("This year", &revenue).area())
///     .series(Series::new("Last year", &last_year).dashed())
///     .y_format(|v| format!("${v:.0}k"))
///     .show(ui);
/// ```
pub struct LineChart<'a> {
    axes: Axes<'a>,
    curved: bool,
    points: bool,
}

impl<'a> LineChart<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, labels: &'a [&'a str]) -> Self {
        Self { axes: Axes::new(Id::unique(("rusty-ui-line-chart", id_salt)), labels), curved: true, points: false }
    }

    axes_builders!();

    /// Straight segments between points instead of a smooth monotone curve.
    pub fn straight(mut self) -> Self {
        self.curved = false;
        self
    }

    /// Marks every data point with a dot.
    pub fn points(mut self, show: bool) -> Self {
        self.points = show;
        self
    }

    pub fn show(self, ui: &mut Ui) -> ChartResponse {
        let a = &self.axes;
        let colors = a.colors(ui);
        let (lo, hi) = a.range(a.series.iter().flat_map(|s| s.values.iter().copied()));
        let mut data: Vec<Vec<f32>> = a.series.iter().map(|s| s.values.to_vec()).collect();
        data.push(vec![lo, hi]);
        let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), a.height));
        let (enter, mut shown) = chart_motion(ui, a.id, rect, data);
        let range = shown.pop().unwrap_or_default();
        let (lo, hi) = (range.first().copied().unwrap_or(lo), range.get(1).copied().unwrap_or(hi));

        let (_, plot, resp) = a.frame(ui, &colors, lo, hi, false);
        let t = ui.tokens();
        let sweep = plot.left() + plot.width() * animations::ease_in_out(enter);
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(plot.expand(4.0)));

        // Areas first, so every line sits above every fill.
        let areas = a.series.iter().filter(|s| s.kind == SeriesKind::Area).count().max(1) as f32;
        let curves: Vec<Vec<Pos2>> = shown
            .iter()
            .map(|v| {
                let raw = to_points(plot, v, lo, hi);
                if self.curved { monotone(&raw, 10) } else { raw }
            })
            .collect();
        let base = plot.bottom() - plot.height() * ((0.0f32.clamp(lo, hi) - lo) / (hi - lo).max(1e-6));
        for ((s, c), curve) in a.series.iter().zip(&colors).zip(&curves) {
            if s.kind == SeriesKind::Area {
                let pts = clip_to_x(curve, sweep);
                painter.add(Shape::mesh(area_mesh(&pts, base, plot.top(), *c, 0.34 / areas.sqrt())));
            }
        }
        for ((s, c), curve) in a.series.iter().zip(&colors).zip(&curves) {
            let pts = clip_to_x(curve, sweep);
            if pts.len() < 2 {
                continue;
            }
            match s.kind {
                SeriesKind::Dashed => {
                    painter.add(Shape::dashed_line(&pts, Stroke::new(1.5, *c), 5.0, 4.0));
                }
                _ => {
                    painter.add(Shape::line(pts, Stroke::new(2.25, *c)));
                }
            }
        }
        if self.points {
            for ((v, c), s) in shown.iter().zip(&colors).zip(&a.series) {
                if s.kind == SeriesKind::Dashed {
                    continue;
                }
                for p in to_points(plot, v, lo, hi).into_iter().filter(|p| p.x <= sweep + 0.5) {
                    painter.circle_filled(p, 3.0, *c);
                    painter.circle_stroke(p, 3.0, Stroke::new(1.5, t.bg));
                }
            }
        }

        let hovered = if enter >= 1.0 { a.hovered(&resp, plot, false) } else { None };
        if let Some(i) = hovered {
            let n = a.labels.len().max(shown.iter().map(Vec::len).max().unwrap_or(0));
            let x = x_at(plot, i, n, false);
            painter.vline(x, plot.y_range(), Stroke::new(1.0, t.glass(0.25)));
            let mut rows = Vec::new();
            let mut top_y = plot.bottom();
            for ((s, v), c) in a.series.iter().zip(&shown).zip(&colors) {
                let Some(val) = v.get(i) else { continue };
                let p = to_points(plot, v, lo, hi)[i];
                top_y = top_y.min(p.y);
                painter.circle_filled(p, 4.5, *c);
                painter.circle_stroke(p, 4.5, Stroke::new(2.0, t.bg));
                rows.push((*c, s.name.to_string(), a.value_label(*val)));
            }
            let title = a.labels.get(i).copied().unwrap_or("");
            paint_tooltip(ui, a.id, pos2(x, top_y.max(plot.top() + 30.0)), title, &rows);
        }
        ChartResponse { response: resp, hovered }
    }
}

// ------------------------------------------------------------------ BarChart

/// Vertical bar chart: one bar per series in each category, side by side or stacked.
///
/// ```ignore
/// BarChart::new("orders", &["Mon", "Tue", "Wed"])
///     .series(Series::new("Online", &[120.0, 98.0, 143.0]))
///     .series(Series::new("In store", &[64.0, 71.0, 52.0]))
///     .stacked()
///     .show(ui);
/// ```
pub struct BarChart<'a> {
    axes: Axes<'a>,
    stacked: bool,
}

impl<'a> BarChart<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, labels: &'a [&'a str]) -> Self {
        Self { axes: Axes::new(Id::unique(("rusty-ui-bar-chart", id_salt)), labels), stacked: false }
    }

    axes_builders!();

    /// Stacks the series in each category instead of placing them side by side.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> ChartResponse {
        let a = &self.axes;
        let colors = a.colors(ui);
        let n = a.labels.len().max(a.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
        let value = |s: &Series, i: usize| s.values.get(i).copied().unwrap_or(0.0);
        let (lo, hi) = if self.stacked {
            a.range((0..n).flat_map(|i| {
                let pos: f32 = a.series.iter().map(|s| value(s, i).max(0.0)).sum();
                let neg: f32 = a.series.iter().map(|s| value(s, i).min(0.0)).sum();
                [pos, neg]
            }))
        } else {
            a.range(a.series.iter().flat_map(|s| s.values.iter().copied()))
        };
        let mut data: Vec<Vec<f32>> = a.series.iter().map(|s| (0..n).map(|i| value(s, i)).collect()).collect();
        data.push(vec![lo, hi]);
        let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), a.height));
        let (enter, mut shown) = chart_motion(ui, a.id, rect, data);
        let range = shown.pop().unwrap_or_default();
        let (lo, hi) = (range.first().copied().unwrap_or(lo), range.get(1).copied().unwrap_or(hi));

        let (_, plot, resp) = a.frame(ui, &colors, lo, hi, true);
        let t = ui.tokens();
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(plot.expand(2.0)));
        let hovered = if n > 0 { a.hovered(&resp, plot, true) } else { None };
        let y_of = |v: f32| plot.bottom() - plot.height() * ((v - lo) / (hi - lo).max(1e-6));
        let slot = plot.width() / n.max(1) as f32;
        let k = a.series.len().max(1);
        let group = (slot * 0.72).min(if self.stacked { 64.0 } else { 34.0 * k as f32 + 6.0 * (k as f32 - 1.0) });
        let gap = if self.stacked || k == 1 { 0.0 } else { (group * 0.08).min(6.0) };
        let bar_w = if self.stacked { group } else { (group - gap * (k as f32 - 1.0)) / k as f32 };
        let radius = (bar_w / 2.0).min(6.0);

        if let Some(i) = hovered {
            let band = Rect::from_center_size(pos2(x_at(plot, i, n, true), plot.center().y), vec2(slot * 0.92, plot.height() + 8.0));
            painter.rect_filled(band, 6.0, t.glass(0.05));
        }
        for i in 0..n {
            let grow = staggered(enter, i, n);
            let left = x_at(plot, i, n, true) - group / 2.0;
            let (mut up, mut down) = (0.0f32, 0.0f32);
            for (s, (v, c)) in shown.iter().zip(&colors).enumerate() {
                let v = v.get(i).copied().unwrap_or(0.0) * grow;
                let (x0, from) = if self.stacked {
                    let from = if v >= 0.0 { up } else { down };
                    if v >= 0.0 { up += v } else { down += v }
                    (left, from)
                } else {
                    (left + s as f32 * (bar_w + gap), 0.0)
                };
                let (ya, yb) = (y_of(from.clamp(lo, hi)), y_of((from + v).clamp(lo, hi)));
                if (ya - yb).abs() < 0.5 {
                    continue;
                }
                let r = Rect::from_min_max(pos2(x0, ya.min(yb)), pos2(x0 + bar_w, ya.max(yb)));
                // Round only the outer end: the top of the stack, or the far end of a negative bar.
                let outer = !self.stacked || s + 1 == k || shown[s + 1..].iter().all(|w| w.get(i).copied().unwrap_or(0.0) * v <= 0.0);
                let rr = radius.min(r.height() / 2.0).round() as u8;
                let corners = match (outer, v >= 0.0) {
                    (false, _) => CornerRadius::ZERO,
                    (true, true) => CornerRadius { nw: rr, ne: rr, sw: 0, se: 0 },
                    (true, false) => CornerRadius { nw: 0, ne: 0, sw: rr, se: rr },
                };
                let fill = if hovered.is_some_and(|h| h != i) { with_alpha(*c, 0.55) } else { *c };
                painter.rect_filled(r, corners, fill);
            }
        }

        if let Some(i) = hovered {
            let rows: Vec<_> = a
                .series
                .iter()
                .zip(&colors)
                .map(|(s, c)| (*c, s.name.to_string(), a.value_label(value(s, i))))
                .collect();
            let mut rows = rows;
            if self.stacked && a.series.len() > 1 {
                let total: f32 = a.series.iter().map(|s| value(s, i)).sum();
                rows.push((Color32::TRANSPARENT, "Total".to_string(), a.value_label(total)));
            }
            let x = x_at(plot, i, n, true) + group / 2.0;
            let title = a.labels.get(i).copied().unwrap_or("");
            paint_tooltip(ui, a.id, pos2(x, resp.hover_pos().map_or(plot.center().y, |p| p.y)), title, &rows);
        }
        ChartResponse { response: resp, hovered }
    }
}

// ------------------------------------------------------------------ DonutChart

/// Donut (or pie) chart of parts of a whole, with an optional center label and a legend that
/// lists each slice's value and share.
///
/// ```ignore
/// DonutChart::new("traffic", &[("Organic", 4200.0), ("Social", 2700.0), ("Email", 1800.0)])
///     .center("8.7k", "Sessions")
///     .show(ui);
/// ```
pub struct DonutChart<'a> {
    id: Id,
    slices: &'a [(&'a str, f32)],
    colors: Option<&'a [Color32]>,
    size: f32,
    thickness: f32,
    center: Option<(&'a str, &'a str)>,
    legend: bool,
    value_format: Option<Format<'a>>,
}

impl<'a> DonutChart<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, slices: &'a [(&'a str, f32)]) -> Self {
        Self {
            id: Id::unique(("rusty-ui-donut", id_salt)),
            slices,
            colors: None,
            size: 180.0,
            thickness: 0.26,
            center: None,
            legend: true,
            value_format: None,
        }
    }

    /// Diameter of the ring (default 180).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(60.0);
        self
    }

    /// Ring thickness as a fraction of the radius (default 0.26); `1.0` draws a pie.
    pub fn thickness(mut self, fraction: f32) -> Self {
        self.thickness = fraction.clamp(0.08, 1.0);
        self
    }

    /// Overrides the palette colors, in slice order.
    pub fn colors(mut self, colors: &'a [Color32]) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Big value and caption in the middle of the ring.
    pub fn center(mut self, value: &'a str, caption: &'a str) -> Self {
        self.center = Some((value, caption));
        self
    }

    /// Shows or hides the legend beside the ring (shown by default).
    pub fn legend(mut self, show: bool) -> Self {
        self.legend = show;
        self
    }

    /// Formats slice values in the legend and tooltip.
    pub fn value_format(mut self, f: impl Fn(f32) -> String + 'a) -> Self {
        self.value_format = Some(Box::new(f));
        self
    }

    pub fn show(self, ui: &mut Ui) -> ChartResponse {
        let t = ui.tokens();
        let colors: Vec<Color32> = (0..self.slices.len())
            .map(|i| self.colors.and_then(|c| c.get(i).copied()).unwrap_or_else(|| chart_color(ui, i)))
            .collect();
        let fmt = |v: f32| self.value_format.as_ref().map_or_else(|| compact_number(v), |f| f(v));
        let values: Vec<f32> = self.slices.iter().map(|s| s.1.max(0.0)).collect();
        let legend_w = if self.legend { 200.0f32.min(ui.available_width() - self.size - 24.0) } else { 0.0 };
        let side = self.legend && legend_w >= 120.0;
        let legend_h = 22.0 * self.slices.len() as f32;
        let w = ui.available_width();
        let h = if side { self.size.max(legend_h) } else if self.legend { self.size + 16.0 + legend_h } else { self.size };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let ring_rect = if side {
            Rect::from_min_size(pos2(rect.left(), rect.center().y - self.size / 2.0), vec2(self.size, self.size))
        } else {
            Rect::from_center_size(pos2(rect.center().x, rect.top() + self.size / 2.0), vec2(self.size, self.size))
        };
        let (enter, shown) = chart_motion(ui, self.id, rect, vec![values.clone()]);
        let shown = shown.into_iter().next().unwrap_or_default();
        let total: f32 = shown.iter().sum::<f32>().max(1e-6);

        let c = ring_rect.center();
        let r_out = self.size / 2.0 - 4.0;
        let r_in = if self.thickness >= 1.0 { 0.0 } else { r_out * (1.0 - self.thickness) };
        let start = -std::f32::consts::FRAC_PI_2;
        let sweep_all = std::f32::consts::TAU * animations::ease_in_out(enter);
        let pad = if shown.iter().filter(|v| **v > 0.0).count() > 1 { 0.022 } else { 0.0 };

        // Hit-test against the ring.
        let hovered = resp.hover_pos().and_then(|p| {
            let d = p - c;
            let dist = d.length();
            if enter < 1.0 || dist < r_in - 2.0 || dist > r_out + 6.0 {
                return None;
            }
            let ang = (d.y.atan2(d.x) - start).rem_euclid(std::f32::consts::TAU);
            let mut acc = 0.0;
            shown.iter().position(|v| {
                acc += v / total * std::f32::consts::TAU;
                ang < acc
            })
        });

        let mut a0 = start;
        for (i, v) in shown.iter().enumerate() {
            let span = v / total * std::f32::consts::TAU;
            let from = a0 - start;
            a0 += span;
            if span <= 0.0 || from >= sweep_all {
                continue;
            }
            let end = (from + span).min(sweep_all);
            let (s0, s1) = (start + from + pad / 2.0, start + end - pad / 2.0);
            if s1 <= s0 {
                continue;
            }
            let lift = if hovered == Some(i) { 5.0 } else { 0.0 };
            let fill = if hovered.is_some_and(|h| h != i) { with_alpha(colors[i], 0.5) } else { colors[i] };
            ui.painter().add(Shape::mesh(arc_mesh(c, r_in, r_out + lift, s0, s1, fill)));
        }

        if let Some((value, caption)) = self.center.filter(|_| r_in > 30.0) {
            let vg = galley(ui, value, typography::bold((r_in * 0.42).clamp(14.0, 28.0)), t.text, r_in * 1.7);
            let cg = galley(ui, caption, typography::regular(12.0), t.text_dim, r_in * 1.7);
            let total_h = vg.size().y + cg.size().y;
            let y = c.y - total_h / 2.0;
            let (vh, vw, cw) = (vg.size().y, vg.size().x, cg.size().x);
            ui.painter().galley(pos2(c.x - vw / 2.0, y), vg, t.text);
            ui.painter().galley(pos2(c.x - cw / 2.0, y + vh), cg, t.text_dim);
        }

        if self.legend {
            let lr = if side {
                Rect::from_min_max(pos2(ring_rect.right() + 24.0, rect.center().y - legend_h / 2.0), pos2((ring_rect.right() + 24.0 + 300.0).min(rect.right()), rect.center().y + legend_h / 2.0))
            } else {
                Rect::from_min_max(pos2(rect.left(), ring_rect.bottom() + 16.0), rect.max)
            };
            for (i, (label, _)) in self.slices.iter().enumerate() {
                let y = lr.top() + 22.0 * i as f32 + 11.0;
                let dim = hovered.is_some_and(|h| h != i);
                let text = if dim { t.text_faint } else { t.text };
                ui.painter().rect_filled(Rect::from_center_size(pos2(lr.left() + 4.0, y), vec2(8.0, 8.0)), 2.0, colors[i]);
                let share = format!("{:.0}%", values[i] / values.iter().sum::<f32>().max(1e-6) * 100.0);
                let sg = galley(ui, &share, typography::regular(12.0), t.text_faint, 60.0);
                let vg = galley(ui, &fmt(values[i]), typography::semibold(12.5), text, 90.0);
                let (sw, vw) = (sg.size().x, vg.size().x);
                let right = lr.right();
                ui.painter().galley(pos2(right - sw, y - sg.size().y / 2.0), sg, t.text_faint);
                ui.painter().galley(pos2(right - 44.0 - vw, y - vg.size().y / 2.0), vg, text);
                let lg = galley(ui, label, typography::regular(12.5), text, (lr.width() - 14.0 - 44.0 - vw - 10.0).max(20.0));
                ui.painter().galley(pos2(lr.left() + 14.0, y - lg.size().y / 2.0), lg, text);
            }
        }

        if let Some(i) = hovered {
            let share = format!("{:.1}%", values[i] / values.iter().sum::<f32>().max(1e-6) * 100.0);
            let p = resp.hover_pos().unwrap_or(c);
            paint_tooltip(ui, self.id, p, self.slices[i].0, &[(colors[i], fmt(values[i]), share)]);
        }
        ChartResponse { response: resp, hovered }
    }
}

fn arc_mesh(c: Pos2, r_in: f32, r_out: f32, a0: f32, a1: f32, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let steps = (((a1 - a0) / 0.035).ceil() as usize).max(2);
    for s in 0..=steps {
        let a = a0 + (a1 - a0) * s as f32 / steps as f32;
        let dir = vec2(a.cos(), a.sin());
        mesh.colored_vertex(c + dir * r_out, color);
        mesh.colored_vertex(c + dir * r_in, color);
    }
    for s in 0..steps as u32 {
        let b = s * 2;
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b + 1, b + 3, b + 2);
    }
    mesh
}

// ------------------------------------------------------------------ Sparkline

/// Paints a small trend line of `values` into `rect`, drawing only the first `progress`
/// (`0..=1`) of it. `area` adds a soft fill below.
pub fn paint_sparkline(ui: &Ui, rect: Rect, values: &[f32], color: Color32, area: bool, progress: f32) {
    if values.len() < 2 {
        return;
    }
    let lo = values.iter().copied().fold(f32::MAX, f32::min);
    let hi = values.iter().copied().fold(f32::MIN, f32::max);
    let inner = rect.shrink2(vec2(1.0, 3.0));
    let curve = monotone(&to_points(inner, values, lo, hi), 8);
    let pts = clip_to_x(&curve, inner.left() + inner.width() * progress.clamp(0.0, 1.0));
    if pts.len() < 2 {
        return;
    }
    if area {
        ui.painter().add(Shape::mesh(area_mesh(&pts, rect.bottom(), inner.top(), color, 0.3)));
    }
    if let Some(end) = pts.last().copied() {
        ui.painter().add(Shape::line(pts, Stroke::new(1.75, color)));
        if progress >= 1.0 {
            ui.painter().circle_filled(end, 2.5, color);
        }
    }
}

/// Tiny trend chart without axes, for tables and KPI cards.
pub struct Sparkline<'a> {
    id: Option<Id>,
    values: &'a [f32],
    color: Option<Color32>,
    size: egui::Vec2,
    area: bool,
}

impl<'a> Sparkline<'a> {
    pub fn new(values: &'a [f32]) -> Self {
        Self { id: None, values, color: None, size: vec2(96.0, 32.0), area: false }
    }

    /// Stable identity for the entrance animation (otherwise derived from the position in the
    /// parent).
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id = Some(Id::unique(("rusty-ui-sparkline", salt)));
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn size(mut self, size: egui::Vec2) -> Self {
        self.size = size;
        self
    }

    /// Adds a soft fill under the line.
    pub fn area(mut self) -> Self {
        self.area = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let id = self.id.unwrap_or_else(|| ui.next_auto_id().with("sparkline"));
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::hover());
        let (enter, shown) = chart_motion(ui, id, rect, vec![self.values.to_vec()]);
        let color = self.color.unwrap_or_else(|| ui.tokens().readable_accent());
        paint_sparkline(ui, rect, &shown[0], color, self.area, animations::ease_in_out(enter));
        resp
    }
}

// ------------------------------------------------------------------ StatCard

/// KPI card: a label with an icon, a large value, a trend badge with a caption, and an
/// optional sparkline.
///
/// The badge reads the sign of `delta` ("+12%" is up). Up is good by default; call
/// [`StatCard::lower_is_better`] for metrics such as churn or refund rate.
pub struct StatCard<'a> {
    title: &'a str,
    value: &'a str,
    delta: Option<&'a str>,
    caption: Option<&'a str>,
    icon: Option<Icon>,
    spark: Option<&'a [f32]>,
    lower_is_better: bool,
    width: Option<f32>,
}

impl<'a> StatCard<'a> {
    pub fn new(title: &'a str, value: &'a str) -> Self {
        Self { title, value, delta: None, caption: None, icon: None, spark: None, lower_is_better: false, width: None }
    }

    /// Change versus the previous period, e.g. `"+20.1%"` or `"-3"`.
    pub fn delta(mut self, delta: &'a str) -> Self {
        self.delta = Some(delta);
        self
    }

    /// Text after the badge, e.g. `"vs last month"`.
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = Some(caption);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Trend line drawn beside the value, colored by whether the trend is good.
    pub fn sparkline(mut self, values: &'a [f32]) -> Self {
        self.spark = Some(values);
        self
    }

    /// A falling value is the good direction (refunds, churn, latency).
    pub fn lower_is_better(mut self) -> Self {
        self.lower_is_better = true;
        self
    }

    /// Card width (default: the available width).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let w = self.width.unwrap_or_else(|| ui.available_width()).max(140.0);
        let h = if self.delta.is_some() || self.caption.is_some() { 136.0 } else { 104.0 };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let radius = t_card_radius(ui);
        ui.painter().rect_filled(rect, radius, t.glass(0.035));
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, t.glass(0.08)), StrokeKind::Inside);
        let inner = rect.shrink(20.0);

        let up = self.delta.is_some_and(|d| !d.trim_start().starts_with('-'));
        let good = up != self.lower_is_better;
        let intent = if good { Intent::Success } else { Intent::Destructive };

        let mut icon_w = 0.0;
        if let Some(ic) = self.icon.clone() {
            icon_at(ui, pos2(inner.right() - 8.0, inner.top() + 9.0), ic, 16.0, t.text_faint);
            icon_w = 26.0;
        }
        let tg = galley(ui, self.title, typography::semibold(13.0), t.text_dim, inner.width() - icon_w);
        ui.painter().galley(pos2(inner.left(), inner.top() + 9.0 - tg.size().y / 2.0), tg, t.text_dim);

        let value_y = inner.top() + 26.0;
        let spark_w = if self.spark.is_some() && inner.width() > 200.0 { (inner.width() * 0.34).min(96.0) } else { 0.0 };
        let vg = galley(ui, self.value, typography::bold(26.0), t.text, inner.width() - spark_w - 8.0);
        let vh = vg.size().y;
        ui.painter().galley(pos2(inner.left(), value_y), vg, t.text);
        if let (Some(values), true) = (self.spark, spark_w > 0.0) {
            let sr = Rect::from_min_size(pos2(inner.right() - spark_w, value_y + vh / 2.0 - 15.0), vec2(spark_w, 30.0));
            let mut child = ui.new_child(UiBuilder::new().max_rect(sr));
            let color = if self.delta.is_some() { intent.color(ui) } else { t.readable_accent() };
            Sparkline::new(values).id_salt((self.title, "stat")).size(sr.size()).color(color).show(&mut child);
        }

        if self.delta.is_some() || self.caption.is_some() {
            let row = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 24.0), inner.max);
            let mut child = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.spacing_mut().item_spacing.x = 8.0;
            if let Some(d) = self.delta {
                Badge::new(d)
                    .intent(intent)
                    .icon(if up { lucide::arrow_up() } else { lucide::arrow_down() })
                    .variant(BadgeVariant::Soft)
                    .show(&mut child);
            }
            if let Some(c) = self.caption {
                let g = galley(&child, c, typography::regular(12.0), t.text_faint, child.available_width());
                let (r, _) = child.allocate_exact_size(g.size(), Sense::hover());
                child.painter().galley(r.min, g, t.text_faint);
            }
        }
        resp
    }
}

fn t_card_radius(ui: &Ui) -> f32 {
    ui.preset().chrome.radius.clamp(6.0, 16.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_scale_rounds_out_to_friendly_steps() {
        assert_eq!(nice_scale(0.0, 45.2, 5), (0.0, 50.0, 10.0));
        assert_eq!(nice_scale(0.0, 97.0, 5), (0.0, 100.0, 20.0));
        let (lo, hi, step) = nice_scale(-3.0, 7.0, 4);
        assert!(lo <= -3.0 && hi >= 7.0 && step == 2.5);
        assert!(nice_scale(5.0, 5.0, 4).0 < 5.0);
        assert_eq!(nice_scale(0.0, 0.0, 4), (0.0, 1.0, 0.25));
    }

    #[test]
    fn compact_numbers_stay_short() {
        assert_eq!(compact_number(950.0), "950");
        assert_eq!(compact_number(3_650.0), "3,650");
        assert_eq!(compact_number(12_400.0), "12.4k");
        assert_eq!(compact_number(3_400_000.0), "3.4M");
        assert_eq!(compact_number(0.25), "0.25");
        assert_eq!(compact_number(20.0), "20");
    }

    #[test]
    fn monotone_curve_never_overshoots_its_points() {
        let p = [pos2(0.0, 10.0), pos2(10.0, 0.0), pos2(20.0, 0.0), pos2(30.0, 20.0)];
        let c = monotone(&p, 12);
        assert!(c.iter().all(|q| q.y >= -1e-3 && q.y <= 20.0 + 1e-3));
        // The flat stretch stays flat.
        assert!(c.iter().filter(|q| q.x >= 10.0 && q.x <= 20.0).all(|q| q.y.abs() < 1e-3));
    }

    #[test]
    fn clip_cuts_exactly_at_x() {
        let p = [pos2(0.0, 0.0), pos2(10.0, 10.0), pos2(20.0, 0.0)];
        let c = clip_to_x(&p, 15.0);
        assert_eq!(c.last().copied(), Some(pos2(15.0, 5.0)));
        assert_eq!(clip_to_x(&p, 30.0).len(), 3);
    }
}
