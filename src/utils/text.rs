// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! BiDi display-order text shaping, RTL-aware single-line & multi-line ellipsis truncation,
//! edge-faded galleys, tabular time/digit layout, and diacritic-insensitive word matching.

use std::sync::Arc;

use egui::{Align2, Color32, FontId, Galley, Pos2, Rect, Sense, Ui, pos2, vec2};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::theme::ThemeUiExt;
use crate::theme::colors;

/// Right-to-left (Arabic, Hebrew, Syriac, Thaana, N'Ko, Adlam) word ordering for `egui`.
///
/// `egui` shapes text one font run at a time: `harfrust` orders letters inside an Arabic or Hebrew
/// word right-to-left, while separate runs (words separated by primary-font spaces) are placed
/// left-to-right. This module applies the Unicode Bidirectional Algorithm to order words and
/// mirrored punctuation into display order while keeping each RTL word in its own `LayoutSection`
/// so `harfrust` shapes its letters naturally without double-reversing the sentence.
pub mod bidi {
    use std::borrow::Cow;

    use unicode_bidi::{Level, ParagraphBidiInfo};

    /// Returns `true` when `c` belongs to a right-to-left script shaped right-to-left by fonts.
    #[inline]
    pub fn rtl_letter(c: char) -> bool {
        matches!(
            c as u32,
            0x0590..=0x08FF
                | 0xFB1D..=0xFDFF
                | 0xFE70..=0xFEFF
                | 0x10800..=0x10FFF
                | 0x1E800..=0x1EFFF
        )
    }

    /// Returns `true` when `text` contains at least one right-to-left script character.
    #[inline]
    pub fn has_rtl(text: &str) -> bool {
        text.chars().any(rtl_letter)
    }

    /// Returns `true` when `text`'s first strongly directional character is right-to-left.
    pub fn rtl_base(text: &str) -> bool {
        has_rtl(text) && ParagraphBidiInfo::new(text, None).paragraph_level.is_rtl()
    }

    fn mirror(c: char) -> char {
        match c {
            '(' => ')',
            ')' => '(',
            '[' => ']',
            ']' => '[',
            '{' => '}',
            '}' => '{',
            '<' => '>',
            '>' => '<',
            '«' => '»',
            '»' => '«',
            '‹' => '›',
            '›' => '‹',
            c => c,
        }
    }

    /// Reorders `text` into visual left-to-right display order line by line (`\n`), returning
    /// `Cow::Borrowed(text)` with zero allocation when no RTL characters are present.
    pub fn visual(text: &str) -> Cow<'_, str> {
        if !has_rtl(text) {
            return Cow::Borrowed(text);
        }
        Cow::Owned(
            text.split('\n')
                .map(|l| visual_pieces(l, rtl_base(l)).concat())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// Builds an `egui::text::LayoutJob` placing `text` in display order with each RTL word in its
    /// own unmerged section.
    pub fn job(text: &str, font: egui::FontId, color: egui::Color32) -> egui::text::LayoutJob {
        job_based(text, font, color, None)
    }

    /// Like [`job`], with an optional explicit paragraph base direction (`Some(true)` = RTL,
    /// `Some(false)` = LTR, `None` = inferred per line via [`rtl_base`]).
    pub fn job_based(
        text: &str,
        font: egui::FontId,
        color: egui::Color32,
        base: Option<bool>,
    ) -> egui::text::LayoutJob {
        use egui::epaint::text::{ByteIndex, LayoutSection};

        let mut job = egui::text::LayoutJob::default();
        let format = egui::TextFormat::simple(font, color);
        // Push directly onto `sections` because `LayoutJob::append` merges adjacent sections with identical formats.
        let push = |job: &mut egui::text::LayoutJob, s: &str| {
            let start = job.text.len();
            job.text.push_str(s);
            job.sections.push(LayoutSection {
                leading_space: 0.0,
                byte_range: ByteIndex(start)..ByteIndex(job.text.len()),
                format: format.clone(),
            });
        };
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                push(&mut job, "\n");
            }
            for piece in visual_pieces(line, base.unwrap_or_else(|| rtl_base(line))) {
                push(&mut job, &piece);
            }
        }
        job
    }

    fn visual_pieces(line: &str, rtl: bool) -> Vec<String> {
        if !has_rtl(line) {
            return vec![line.to_owned()];
        }
        let info = ParagraphBidiInfo::new(
            line,
            Some(if rtl { Level::rtl() } else { Level::ltr() }),
        );
        let (levels, runs) = info.visual_runs(0..line.len());
        let mut out = Vec::new();
        for run in runs {
            let text = &line[run.clone()];
            if !levels[run.start].is_rtl() {
                out.push(text.to_owned());
                continue;
            }
            let mut pieces: Vec<Cow<str>> = Vec::new();
            let mut start: Option<usize> = None;
            for (i, c) in text.char_indices() {
                if rtl_letter(c) {
                    start.get_or_insert(i);
                    continue;
                }
                if let Some(s) = start.take() {
                    pieces.push(Cow::Borrowed(&text[s..i]));
                }
                pieces.push(Cow::Owned(mirror(c).to_string()));
            }
            if let Some(s) = start {
                pieces.push(Cow::Borrowed(&text[s..]));
            }
            out.extend(pieces.into_iter().rev().map(Cow::into_owned));
        }
        out
    }
}

#[inline]
fn sanitize_width(width: f32) -> f32 {
    if width.is_nan() {
        10.0
    } else {
        width.max(10.0)
    }
}

/// Single-line text truncated with an ellipsis (`…`) to fit `width`, preserving BiDi display order
/// and truncating RTL text at its logical end.
pub fn galley(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    galley_based(ui, text, font, color, width, None)
}

/// Like [`galley`], with an explicit paragraph base direction (`Some(true)` = RTL,
/// `Some(false)` = LTR, `None` = automatic). Zero, negative, and `NaN` widths clamp safely to `10.0`.
pub fn galley_based(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    base: Option<bool>,
) -> Arc<Galley> {
    let width = sanitize_width(width);
    let rtl = base.unwrap_or_else(|| bidi::rtl_base(text));
    let mut job = if !bidi::has_rtl(text) {
        egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color)
    } else if rtl {
        bidi::job_based(&rtl_fit(ui, text, &font, width), font, color, Some(true))
    } else {
        bidi::job_based(text, font, color, Some(false))
    };
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Shortens RTL `text` at its logical end with `"…"` via binary search until it fits `width`.
fn rtl_fit(ui: &Ui, text: &str, font: &FontId, width: f32) -> String {
    let fits = |s: &str| {
        ui.fonts_mut(|f| {
            f.layout_job(bidi::job(s, font.clone(), Color32::WHITE))
                .size()
                .x
        }) <= width
    };
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let cut = |n: usize| {
        format!(
            "{}…",
            text[..chars.get(n).map_or(text.len(), |c| c.0)].trim_end()
        )
    };
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&cut(mid)) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cut(lo)
}

/// Multi-line word-wrapped text capped at `rows` lines with `"…"` overflow truncation.
pub fn galley_wrapped(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> Arc<Galley> {
    galley_wrapped_based(ui, text, font, color, width, rows, None)
}

/// Like [`galley_wrapped`], with an explicit paragraph base direction (`base`).
/// Zero, negative, and `NaN` widths clamp safely to `10.0`.
pub fn galley_wrapped_based(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
    base: Option<bool>,
) -> Arc<Galley> {
    let width = sanitize_width(width);
    let rows = rows.max(1);
    if !bidi::has_rtl(text) {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
        job.wrap.max_rows = rows;
        job.wrap.break_anywhere = false;
        job.wrap.overflow_character = Some('…');
        return ui.fonts_mut(|f| f.layout_job(job));
    }
    let measure = |s: &str| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    let rows_text = wrap_rows(text, width, rows, measure);
    let rtl = base.unwrap_or_else(|| bidi::rtl_base(text));
    ui.fonts_mut(|f| {
        f.layout_job(bidi::job_based(
            &rows_text.join("\n"),
            font,
            color,
            Some(rtl),
        ))
    })
}

/// Breaks `text` at word boundaries into at most `rows` lines no wider than `width`, appending
/// `"…"` to the final row when truncated.
fn wrap_rows(text: &str, width: f32, rows: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let rows = rows.max(1);
    let mut out: Vec<String> = Vec::new();
    let mut more = false;
    'lines: for line in text.split('\n') {
        let mut row = String::new();
        for word in line.split(' ').filter(|w| !w.is_empty()) {
            let joined = if row.is_empty() {
                word.to_owned()
            } else {
                format!("{row} {word}")
            };
            if row.is_empty() || measure(&joined) <= width {
                row = joined;
                continue;
            }
            out.push(std::mem::replace(&mut row, word.to_owned()));
            if out.len() == rows {
                more = true;
                break 'lines;
            }
        }
        out.push(row);
        if out.len() == rows {
            more = text.split('\n').count() > rows;
            break;
        }
    }
    if more
        && let Some(last) = out.last_mut()
    {
        let mut words: Vec<&str> = last.split(' ').collect();
        while words.len() > 1 && measure(&format!("{}…", words.join(" "))) > width {
            words.pop();
        }
        *last = format!("{}…", words.join(" "));
    }
    out
}

/// Returns `true` when `g` was truncated with an ellipsis compared to the original `text`.
pub fn is_elided(g: &Galley, text: &str) -> bool {
    if g.elided {
        return true;
    }
    let Some(last) = g.text().lines().last() else {
        return false;
    };
    let orig_last = text.lines().last().unwrap_or(text);
    (last.starts_with('…') && !orig_last.starts_with('…'))
        || (last.ends_with('…') && !orig_last.ends_with('…'))
}

fn tip_full_text(ui: &Ui, rect: Rect, text: &str) {
    if text.is_empty() || ui.is_sizing_pass() {
        return;
    }
    let id = ui
        .scope_id()
        .with(("rusty-ui-elided-tip", text, rect.left() as i32, rect.top() as i32));
    let resp = ui.interact(rect, id, Sense::hover());
    if resp.enabled() {
        resp.on_hover_text(text);
    } else {
        resp.on_disabled_hover_text(text);
    }
}

/// Registers a hover tooltip showing full `text` over `rect` whenever `g` was elided.
pub fn tip_if_elided(ui: &Ui, rect: Rect, g: &Galley, text: &str) {
    if is_elided(g, text) {
        tip_full_text(ui, rect, text);
    }
}

/// Paints `g` at `pos` and attaches a hover tooltip with `text` when `g` was truncated.
pub fn galley_tipped(ui: &Ui, pos: Pos2, g: Arc<Galley>, color: Color32, text: &str) {
    let rect = Rect::from_min_size(pos, g.size());
    ui.painter().galley(pos, g.clone(), color);
    tip_if_elided(ui, rect, &g, text);
}

/// Paints single-line truncated text at `pos`, returning `(bounds, was_elided)` without
/// registering an interactive hover region.
pub fn text_at_elided(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> (Rect, bool) {
    let g = galley(ui, text, font, color, width);
    let rect = Rect::from_min_size(pos, g.size());
    let elided = is_elided(&g, text);
    ui.painter().galley(pos, g, color);
    (rect, elided)
}

/// Paints single-line truncated text at `pos`, attaching a full-text tooltip when elided.
pub fn text_at(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Rect {
    let (rect, elided) = text_at_elided(ui, pos, text, font, color, width);
    if elided && color.a() >= 16 {
        tip_full_text(ui, rect, text);
    }
    rect
}

/// Paints single-line text at `pos` clipped to `width`, smoothly fading vertex alpha across the
/// trailing `fade` points when the text overflows `width`.
pub fn faded_text_at(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    fade: f32,
) -> Rect {
    let width = if width.is_nan() { 0.0 } else { width.max(0.0) };
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let rect = Rect::from_min_size(pos, vec2(g.size().x.min(width), g.size().y));
    if width <= 0.0 {
        return rect;
    }
    if g.size().x <= width || !fade.is_finite() || fade <= 0.0 {
        let cut = g.size().x > width;
        ui.painter()
            .with_clip_rect(rect.expand2(vec2(0.0, 2.0)))
            .galley(pos, g, color);
        if cut && color.a() >= 16 {
            tip_full_text(ui, rect, text);
        }
        return rect;
    }
    let [w, h] = ui.fonts_mut(|f| f.font_image_size());
    if w == 0 || h == 0 {
        return rect;
    }
    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
    for row in &g.rows {
        for gl in &row.row.glyphs {
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let r = Rect::from_min_size(
                pos + row.pos.to_vec2() + gl.pos.to_vec2() + uv.offset,
                uv.size,
            );
            let a = |x: f32| ((pos.x + width - x) / fade).clamp(0.0, 1.0);
            let base = mesh.vertices.len() as u32;
            let u = |x: u16| x as f32 / w as f32;
            let v = |y: u16| y as f32 / h as f32;
            let c = |x: f32| colors::with_alpha(color, a(x));
            mesh.vertices.push(egui::epaint::Vertex {
                pos: r.left_top(),
                uv: pos2(u(uv.min[0]), v(uv.min[1])),
                color: c(r.left()),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: r.right_top(),
                uv: pos2(u(uv.max[0]), v(uv.min[1])),
                color: c(r.right()),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: r.right_bottom(),
                uv: pos2(u(uv.max[0]), v(uv.max[1])),
                color: c(r.right()),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: r.left_bottom(),
                uv: pos2(u(uv.min[0]), v(uv.max[1])),
                color: c(r.left()),
            });
            mesh.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    ui.painter()
        .with_clip_rect(rect.expand2(vec2(0.0, 2.0)))
        .add(egui::Shape::mesh(mesh));
    if color.a() >= 16 {
        tip_full_text(ui, rect, text);
    }
    rect
}

/// Lays out `s` with every ASCII digit centered inside a fixed-width cell equal to the widest
/// digit (`0..=9`) in `font`, keeping running timers and counters free of horizontal jitter.
pub fn time_galley(ui: &Ui, s: &str, font: FontId, color: Color32) -> Arc<Galley> {
    use egui::text::{LayoutJob, TextFormat};

    let advance = |g: &Galley| g.rows.first().map_or(0.0, |r| r.row.size.x);
    let width_of =
        |c: char| advance(&ui.painter().layout_no_wrap(c.to_string(), font.clone(), color));
    let widths: [f32; 10] = std::array::from_fn(|d| width_of(char::from(b'0' + d as u8)));
    let cell = widths.iter().copied().fold(0.0_f32, f32::max);
    let format = TextFormat::simple(font.clone(), color);
    let mut job = LayoutJob::default();
    let mut carry = 0.0;
    let mut target = 0.0;
    let mut buf = [0u8; 4];
    for c in s.chars() {
        let pad = c.to_digit(10).map_or(0.0, |d| cell - widths[d as usize]);
        target += if c.is_ascii_digit() {
            cell
        } else {
            width_of(c)
        };
        job.append(c.encode_utf8(&mut buf), carry + pad / 2.0, format.clone());
        carry = pad / 2.0;
    }
    job.append("", carry, format);
    let g = ui.fonts_mut(|f| f.layout_job(job.clone()));
    let off = target - advance(&g);
    if off.abs() < 1e-3 {
        return g;
    }
    if let Some(last) = job.sections.last_mut() {
        last.leading_space = (last.leading_space + off).max(0.0);
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Paints [`time_galley`] anchored by `align` at `pos`, returning its bounding [`Rect`].
pub fn time_at(ui: &Ui, pos: Pos2, align: Align2, s: &str, font: FontId, color: Color32) -> Rect {
    let g = time_galley(ui, s, font, color);
    let rect = align.anchor_size(pos, g.size());
    ui.painter().galley(rect.min, g, color);
    rect
}

/// Paints a right-aligned numeric/duration string ending at `right`, using tabular digit cells
/// when `preset.app.tabular_digits` is enabled.
pub fn digits_at(ui: &Ui, right: Pos2, s: &str, font: FontId, color: Color32) -> Rect {
    if !ui.preset().app.tabular_digits {
        return ui.painter().text(right, Align2::RIGHT_CENTER, s, font, color);
    }
    time_at(ui, right, Align2::RIGHT_CENTER, s, font, color)
}

/// Decomposes `s` (NFD), strips combining diacritical marks, and lowercases it for accent-blind
/// sorting and filtering.
pub fn fold_diacritics(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Returns `true` when every whitespace-separated word in `query` occurs in `text` (case- and
/// diacritic-insensitively). An empty `query` matches everything.
pub fn has_words(text: &str, query: &str) -> bool {
    let folded = fold_diacritics(text);
    fold_diacritics(query)
        .split_whitespace()
        .all(|w| folded.contains(w))
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    #[test]
    fn rtl_bidi_truncation_and_tabular_digits_preserve_layout() {
        assert_eq!(bidi::visual("مرحبا بالعالم"), "بالعالم مرحبا");
        assert!(has_words("Été Indien", "indien ete"));
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let f = egui::FontId::proportional(13.0);
            let w1 = time_galley(ui, "1:11", f.clone(), egui::Color32::WHITE).rows[0]
                .row
                .size
                .x;
            let w0 = time_galley(ui, "0:00", f.clone(), egui::Color32::WHITE).rows[0]
                .row
                .size
                .x;
            assert!((w1 - w0).abs() < 0.02);
            for s in ["1:11", "0:00", "2:47", "9:58", "4:44 / 3:21"] {
                let base = if s.len() > 4 {
                    time_galley(ui, "0:00 / 0:00", f.clone(), Color32::WHITE).rows[0]
                        .row
                        .size
                        .x
                } else {
                    w0
                };
                let w = time_galley(ui, s, f.clone(), Color32::WHITE).rows[0]
                    .row
                    .size
                    .x;
                assert!((w - base).abs() < 0.01, "{s}: {w} vs {base}");
            }
            // Inter's proportional figures differ in plain layout
            let plain1 = ui
                .painter()
                .layout_no_wrap("1:11".into(), f.clone(), egui::Color32::WHITE)
                .size()
                .x;
            let plain0 = ui
                .painter()
                .layout_no_wrap("0:00".into(), f.clone(), egui::Color32::WHITE)
                .size()
                .x;
            assert!((plain1 - plain0).abs() > 0.5);

            // Review Focus #1: zero, negative, and NaN widths clamp safely without panicking
            for bad_w in [0.0, -42.0, f32::NAN, f32::NEG_INFINITY] {
                let g = galley(ui, "Long title", f.clone(), egui::Color32::WHITE, bad_w);
                assert!(!g.rows.is_empty());
                let gw = galley_wrapped(ui, "Long title", f.clone(), egui::Color32::WHITE, bad_w, 2);
                assert!(!gw.rows.is_empty());
            }
            // Positive infinity remains unwrapped for pill/button width measurement
            let unclipped = galley(
                ui,
                "Unwrapped button label",
                f,
                egui::Color32::WHITE,
                f32::INFINITY,
            );
            assert!(!is_elided(&unclipped, "Unwrapped button label"));
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn bidi_visual_and_base_direction_rules() {
        assert!(matches!(bidi::visual("Hello (world)"), Cow::Borrowed(_)));
        assert_eq!(bidi::visual("שלום עולם"), "עולם שלום");
        assert_eq!(bidi::visual("שלום עולם."), ".עולם שלום");
        assert_eq!(bidi::visual("שיר 123"), "123 שיר");
        assert_eq!(
            bidi::visual("אני אוהב Taylor Swift"),
            "Taylor Swift אוהב אני"
        );
        assert_eq!(
            bidi::visual("Song (שלום עולם) remix"),
            "Song (עולם שלום) remix"
        );
        assert_eq!(bidi::visual("(שלום)"), "(שלום)");
        assert!(bidi::rtl_base("שלום world"));
        assert!(!bidi::rtl_base("hello שלום"));

        let display = |text: &str, rtl: bool| {
            bidi::job_based(text, FontId::default(), Color32::WHITE, Some(rtl)).text
        };
        let line = "256 kbps بدلاً من 128.";
        let ltr = display(line, false);
        assert!(ltr.starts_with("256 kbps") && ltr.ends_with('.'), "{ltr}");
        let rtl = display(line, true);
        assert!(rtl.starts_with('.') && rtl.ends_with("kbps 256"), "{rtl}");
        assert_eq!(
            display("الصق الرمز في ListenBrainz", true),
            "ListenBrainz في الرمز الصق"
        );
    }

    #[test]
    fn wrap_rows_and_elision_preserve_whole_words() {
        let char_w = |s: &str| s.chars().count() as f32;
        let arabic = "يُطبَّق بدءاً من الأغنية التالية";
        let rows = wrap_rows(arabic, 14.0, 9, char_w);
        assert_eq!(rows, ["يُطبَّق بدءاً", "من الأغنية", "التالية"]);
        assert_eq!(
            wrap_rows("one two three four five", 9.0, 2, char_w),
            ["one two", "three…"]
        );
        assert_eq!(wrap_rows("a\nb\nc", 9.0, 2, char_w), ["a", "b…"]);
        assert_eq!(wrap_rows("a\nb", 9.0, 2, char_w), ["a", "b"]);
        assert_eq!(
            wrap_rows("hi extraordinarily so", 5.0, 9, char_w),
            ["hi", "extraordinarily", "so"]
        );

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = FontId::proportional(13.0);
            let long =
                "A long setting description that cannot fit in a narrow column without being cut off";
            let cut = galley(ui, long, font.clone(), Color32::WHITE, 80.0);
            assert!(is_elided(&cut, long));
            let fit = galley(ui, "Short", font.clone(), Color32::WHITE, 200.0);
            assert!(!is_elided(&fit, "Short"));
            let literal = galley(ui, "Wait…", font.clone(), Color32::WHITE, 200.0);
            assert!(!is_elided(&literal, "Wait…"));
            let wrap_cut = galley_wrapped(ui, long, font.clone(), Color32::WHITE, 80.0, 2);
            assert!(is_elided(&wrap_cut, long));
            let wrap_fit = galley_wrapped(ui, "Short text", font, Color32::WHITE, 200.0, 2);
            assert!(!is_elided(&wrap_fit, "Short text"));

            // RTL truncation keeps logical start
            let rtl_font = FontId::proportional(20.0);
            let rtl_text = "التالي في الانتظار";
            let full = ui.fonts_mut(|f| {
                f.layout_job(bidi::job(rtl_text, rtl_font.clone(), Color32::WHITE))
                    .size()
                    .x
            });
            let rtl_cut = rtl_fit(ui, rtl_text, &rtl_font, full / 2.0);
            assert!(
                rtl_cut.starts_with("التالي") && rtl_cut.ends_with('…'),
                "{rtl_cut}"
            );

            // Edge-faded text handles narrow and degenerate fade values cleanly
            let r1 = faded_text_at(
                ui,
                egui::pos2(10.0, 10.0),
                long,
                FontId::proportional(14.0),
                Color32::WHITE,
                60.0,
                18.0,
            );
            assert!(r1.width() <= 60.01 && r1.width() > 0.0);
            let r2 = faded_text_at(
                ui,
                egui::pos2(10.0, 30.0),
                long,
                FontId::proportional(14.0),
                Color32::WHITE,
                0.0,
                f32::NAN,
            );
            assert_eq!(r2.width(), 0.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn diacritic_folding_matches_accented_words() {
        assert_eq!(fold_diacritics("Chill Évening Mix"), "chill evening mix");
        assert!(has_words("Chill Évening Mix", ""));
        assert!(has_words("Chill Évening Mix", "mix evening"));
        assert!(has_words("Chill Évening Mix", "  CHILL  "));
        assert!(!has_words("Chill Évening Mix", "chill morning"));
    }
}
