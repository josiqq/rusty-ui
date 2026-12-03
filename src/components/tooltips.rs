// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Tooltips: elided text hover tooltips, rich link hit-testing, floating hints,
//! seek tooltips, and lightweight Markdown rendering.

use std::sync::Arc;

use egui::text::{CCursor, LayoutJob, TextFormat};
use egui::{
    Color32, FontId, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2,
};

use crate::theme::{ThemeUiExt, typography};
use crate::utils::input::{focus_ring, named};
use crate::utils::text::{bidi, galley};

pub use crate::utils::text::{galley_tipped, text_at, tip_if_elided};

// ------------------------------------------------------------------ TextLink & linked_text

/// Represents a segment of text that can be clicked as a hyperlink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLink<'a> {
    pub label: &'a str,
    pub clickable: bool,
}

/// Paints single-line text with individual clickable link segments.
///
/// Underlines links on hover, changes cursor to [`egui::CursorIcon::PointingHand`],
/// and returns the bounding rectangle and the index of any clicked link.
pub fn linked_text(
    ui: &Ui,
    pos: Pos2,
    text: &str,
    links: &[TextLink<'_>],
    font: FontId,
    color: Color32,
    max_width: f32,
) -> (Rect, Option<usize>) {
    let g = galley(ui, text, font, color, max_width);
    let rect = Rect::from_min_size(pos, g.size());
    let shown = g.job.text.clone();
    let is_rtl = bidi::has_rtl(text);

    let mut clicked_index = None;
    let mut search_from = 0;

    for (i, link) in links.iter().enumerate() {
        if !link.clickable || link.label.is_empty() {
            continue;
        }

        let link_visual = bidi::visual(link.label);
        let from = if is_rtl { 0 } else { search_from };
        let Some(off) = shown[from..].find(link_visual.as_ref()) else {
            continue;
        };
        let start = from + off;
        let end = start + link_visual.len();
        search_from = end;

        let c0 = shown[..start].chars().count();
        let c1 = shown[..end].chars().count();
        let x0 = g.pos_from_cursor(CCursor::new(c0)).min.x;
        let x1 = g.pos_from_cursor(CCursor::new(c1)).min.x;

        if (x1 - x0).abs() < 2.0 {
            continue;
        }

        let link_left = pos.x + x0.min(x1);
        let link_right = pos.x + x0.max(x1);
        let r = Rect::from_min_max(pos2(link_left, rect.top()), pos2(link_right, rect.bottom()));

        let resp = ui.interact(
            r,
            ui.scope_id()
                .with(("linked-text", text, i, pos.x as i32, pos.y as i32)),
            Sense::click(),
        );
        let resp = named(resp, link.label).on_hover_cursor(egui::CursorIcon::PointingHand);

        if resp.hovered() {
            ui.painter()
                .hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, color));
        }

        if resp.clicked() {
            clicked_index = Some(i);
        }
    }

    ui.painter().galley(pos, g.clone(), color);
    if color.a() >= 16 {
        tip_if_elided(ui, rect, &g, text);
    }

    (rect, clicked_index)
}

// ------------------------------------------------------------------ Floating Hint

/// Displays a floating hint bubble centered horizontally above `anchor`.
pub fn floating_hint_above(ui: &Ui, anchor: Rect, label: &str) {
    if label.is_empty() {
        return;
    }
    let ctx = ui.ctx();
    let theme = ui.theme();
    let layer = LayerId::new(Order::Tooltip, Id::unique("rusty-ui-floating-hint"));
    let painter = ctx.layer_painter(layer);

    let screen = ctx.content_rect();
    let text_color = theme.text();
    let g = painter.layout_no_wrap(
        label.to_owned(),
        typography::semibold(12.0),
        text_color,
    );

    let size = g.size() + vec2(16.0, 8.0);
    let left = (anchor.center().x - size.x / 2.0)
        .min(screen.right() - size.x - 4.0)
        .max(screen.left() + 4.0);
    let top = (anchor.top() - size.y - 4.0).max(screen.top() + 4.0);
    let rect = Rect::from_min_size(pos2(left, top), size);

    painter.rect_filled(rect, 7.0, theme.menu_fill_solid());
    painter.galley(rect.min + vec2(8.0, 4.0), g, text_color);
    ctx.move_to_top(layer);
}

// ------------------------------------------------------------------ Time Toggle

/// Interactive time display that toggles between total duration and remaining time on click.
pub fn time_toggle(
    ui: &Ui,
    hit: Rect,
    at: Pos2,
    g: Arc<egui::Galley>,
    colors: [Color32; 2],
    left: &mut bool,
) {
    let [rest, hover] = colors;
    let resp = ui.interact(hit, ui.scope_id().with("time-toggle"), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    if resp.clicked() {
        *left = !*left;
    }

    let ring = Rect::from_min_size(at, g.size()).expand(2.0);
    focus_ring(ui, &resp, ring, 4.0);

    let lit = resp.hovered() || resp.has_focus();
    ui.painter()
        .galley_with_override_text_color(at, g, if lit { hover } else { rest });
}

// ------------------------------------------------------------------ Seek Tooltip

/// Paints a floating seek tooltip bubble with formatted time above a scrubber position.
pub fn paint_seek_tooltip(ui: &Ui, center_x: f32, bottom_y: f32, time_secs: f64, show_remaining: bool) {
    let total_secs = time_secs.abs().round() as u64;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let formatted = if total_secs >= 3600 {
        let hours = total_secs / 3600;
        let mins = (total_secs % 3600) / 60;
        if show_remaining {
            format!("-{hours}:{mins:02}:{secs:02}")
        } else {
            format!("{hours}:{mins:02}:{secs:02}")
        }
    } else if show_remaining {
        format!("-{mins}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    };

    let anchor = Rect::from_min_max(
        pos2(center_x - 10.0, bottom_y - 2.0),
        pos2(center_x + 10.0, bottom_y),
    );
    floating_hint_above(ui, anchor, &formatted);
}

// ------------------------------------------------------------------ MiniMarkdown

/// Lightweight Markdown block representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownBlock {
    Heading(String),
    Para(String),
    Bullet(String),
}

/// Helper struct for MiniMarkdown rendering.
pub struct MiniMarkdown;

impl MiniMarkdown {
    /// Parses a markdown string into blocks.
    pub fn parse(md: &str) -> Vec<MarkdownBlock> {
        parse_markdown(md)
    }

    /// Renders markdown blocks and returns any clicked URL.
    pub fn show(ui: &mut Ui, blocks: &[MarkdownBlock], base_size: f32) -> Option<String> {
        show_markdown(ui, blocks, base_size)
    }
}

/// Parses Markdown text into [`MarkdownBlock`] items.
pub fn parse_markdown(md: &str) -> Vec<MarkdownBlock> {
    let mut out = Vec::new();
    let mut para = String::new();

    let flush = |para: &mut String, out: &mut Vec<MarkdownBlock>| {
        if !para.trim().is_empty() {
            out.push(MarkdownBlock::Para(para.trim().to_owned()));
        }
        para.clear();
    };

    for line in md.lines() {
        let t = line.trim();
        if t.is_empty() {
            flush(&mut para, &mut out);
        } else if t.starts_with('#') {
            flush(&mut para, &mut out);
            out.push(MarkdownBlock::Heading(
                t.trim_start_matches('#').trim().to_owned(),
            ));
        } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            flush(&mut para, &mut out);
            out.push(MarkdownBlock::Bullet(b.trim().to_owned()));
        } else if let (true, Some(MarkdownBlock::Bullet(b))) = (para.is_empty(), out.last_mut()) {
            b.push(' ');
            b.push_str(t);
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(t);
        }
    }
    flush(&mut para, &mut out);
    out
}

#[derive(Debug, PartialEq)]
struct Span {
    text: String,
    bold: bool,
    link: Option<String>,
}

fn bare_url(s: &str) -> Option<usize> {
    if !(s.starts_with("https://") || s.starts_with("http://")) {
        return None;
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    let url = s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'', '"']);
    (url.len() > "https://".len()).then_some(url.len())
}

fn parse_spans(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut push = |t: &str, bold: bool, link: Option<&str>| match out.last_mut() {
        Some(prev) if prev.bold == bold && prev.link.is_none() && link.is_none() => {
            prev.text.push_str(t)
        }
        _ => out.push(Span {
            text: t.to_owned(),
            bold,
            link: link.map(str::to_owned),
        }),
    };

    let mut rest = s;
    let mut bold = false;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("**") {
            bold = !bold;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('`') {
            let end = r.find('`').unwrap_or(r.len());
            push(&r[..end], bold, None);
            rest = r.get(end + 1..).unwrap_or("");
        } else if let Some(r) = rest.strip_prefix('[')
            && let Some(close) = r.find("](")
            && let Some(end) = r[close..].find(')')
        {
            let url = r[close + 2..close + end].trim();
            let link = (url.starts_with("https://") || url.starts_with("http://")).then_some(url);
            push(&r[..close], bold, link);
            rest = &r[close + end + 1..];
        } else if let Some(n) = bare_url(rest) {
            push(&rest[..n], bold, Some(&rest[..n]));
            rest = &rest[n..];
        } else {
            let next = rest
                .char_indices()
                .skip(1)
                .find(|&(i, c)| {
                    matches!(c, '*' | '`' | '[') || (c == 'h' && bare_url(&rest[i..]).is_some())
                })
                .map_or(rest.len(), |(i, _)| i);
            push(&rest[..next], bold, None);
            rest = &rest[next..];
        }
    }
    out
}

fn render_rich_text(
    ui: &mut Ui,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
    rect: Rect,
    pos: Pos2,
) -> Option<String> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut links = Vec::new();
    let mut at = 0;

    let link_color = if ui.tokens().light {
        Color32::from_rgb(0, 102, 204)
    } else {
        Color32::from_rgb(62, 166, 255)
    };

    for s in parse_spans(text) {
        let font = if s.bold {
            typography::semibold(size)
        } else {
            typography::regular(size)
        };
        let c = if s.link.is_some() {
            link_color
        } else if s.bold {
            ui.tokens().text
        } else {
            color
        };
        let n = s.text.chars().count();
        if let Some(url) = s.link {
            links.push((at..at + n, url));
        }
        at += n;
        job.append(
            &s.text,
            0.0,
            TextFormat {
                font_id: font,
                color: c,
                line_height: Some(size * 1.5),
                ..Default::default()
            },
        );
    }

    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(pos, g.clone(), color);

    if links.is_empty() {
        return None;
    }

    let mut boxes: Vec<(usize, Rect)> = Vec::new();
    let mut idx = 0;
    for row in &g.rows {
        for glyph in &row.row.glyphs {
            if let Some(l) = links.iter().position(|(r, _)| r.contains(&idx)) {
                let r = glyph.logical_rect().translate(row.pos.to_vec2() + pos.to_vec2());
                match boxes.last_mut() {
                    Some((pl, b)) if *pl == l && (b.center().y - r.center().y).abs() < 1.0 => {
                        *b = b.union(r);
                    }
                    _ => boxes.push((l, r)),
                }
            }
            idx += 1;
        }
        idx += usize::from(row.ends_with_newline);
    }

    let id = ui
        .scope_id()
        .with(("markdown-links", rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, Sense::click());
    let hover_p = resp.hover_pos()?;
    let &(l, _) = boxes.iter().find(|(_, b)| b.contains(hover_p))?;

    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    for (_, b) in boxes.iter().filter(|(bl, _)| *bl == l) {
        let y = b.center().y + size * 0.55;
        ui.painter()
            .line_segment([pos2(b.left(), y), pos2(b.right(), y)], Stroke::new(1.0, link_color));
    }

    if resp.clicked() {
        let url = links[l].1.clone();
        ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
        Some(url)
    } else {
        None
    }
}

/// Renders parsed Markdown blocks with typography, spacing, and interactive links.
pub fn show_markdown(ui: &mut Ui, blocks: &[MarkdownBlock], base_size: f32) -> Option<String> {
    let width = ui.available_width();
    let body_color = ui.tokens().text_dim;
    let mut clicked_url = None;

    for (i, b) in blocks.iter().enumerate() {
        match b {
            MarkdownBlock::Heading(t) => {
                if i > 0 {
                    ui.add_space(12.0);
                }
                let plain_text: String = parse_spans(t).into_iter().map(|s| s.text).collect();
                let g = galley(
                    ui,
                    &plain_text,
                    typography::semibold(base_size + 2.0),
                    ui.tokens().text,
                    width,
                );
                let (rect, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(rect.min, g, ui.tokens().text);
                ui.add_space(4.0);
            }
            MarkdownBlock::Para(t) => {
                let dummy_job = {
                    let mut j = LayoutJob::default();
                    j.wrap.max_width = width;
                    for s in parse_spans(t) {
                        j.append(
                            &s.text,
                            0.0,
                            TextFormat {
                                font_id: typography::regular(base_size),
                                color: body_color,
                                line_height: Some(base_size * 1.5),
                                ..Default::default()
                            },
                        );
                    }
                    j
                };
                let h = ui.fonts_mut(|f| f.layout_job(dummy_job)).size().y;
                let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                if let Some(url) = render_rich_text(ui, t, base_size, body_color, width, rect, rect.min) {
                    clicked_url = Some(url);
                }
                ui.add_space(6.0);
            }
            MarkdownBlock::Bullet(t) => {
                let bullet_w = width - 18.0;
                let dummy_job = {
                    let mut j = LayoutJob::default();
                    j.wrap.max_width = bullet_w;
                    for s in parse_spans(t) {
                        j.append(
                            &s.text,
                            0.0,
                            TextFormat {
                                font_id: typography::regular(base_size),
                                color: body_color,
                                line_height: Some(base_size * 1.5),
                                ..Default::default()
                            },
                        );
                    }
                    j
                };
                let h = ui.fonts_mut(|f| f.layout_job(dummy_job)).size().y;
                let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                let dot = pos2(rect.left() + 6.0, rect.top() + base_size * 0.75);
                ui.painter().circle_filled(dot, 2.2, body_color);
                if let Some(url) = render_rich_text(
                    ui,
                    t,
                    base_size,
                    body_color,
                    bullet_w,
                    rect,
                    rect.min + vec2(18.0, 0.0),
                ) {
                    clicked_url = Some(url);
                }
                ui.add_space(4.0);
            }
        }
    }

    clicked_url
}
