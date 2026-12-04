// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Cards, settings containers with live speculative filtering, headers, and skeleton loaders.

use std::sync::Arc;
use std::time::Duration;

use egui::{
    Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rangef, Rect,
    Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::effects::blur::frost;
use crate::effects::gradients::{paint_squircle_image, picture_wash};
use crate::effects::shadows::soft_shadow;
use crate::theme::presets::{ChipStyle, NavStyle, PlayerBar, Preset, SidebarStyle};
use crate::theme::{ThemeUiExt, animations, colors};
use crate::utils::icons::{Icon, icon, icon_at};
use crate::utils::input::{named, pointer_on};
use crate::components::tooltips::{TextLink, linked_text};
use crate::utils::text::{bidi, fold_diacritics, galley_based, galley_tipped, galley_wrapped, galley_wrapped_based, is_elided, text_at};

// ------------------------------------------------------------------ CardImage & paint_cover_image

/// Source for cover artwork on cards and headers.
#[derive(Clone, Default)]
pub enum CardImage<'a> {
    /// Standard egui image source (URI, bytes, etc.).
    Source(egui::ImageSource<'a>),
    /// Procedural or custom painter closure `(ui, rect, radius)`.
    Custom(&'a dyn Fn(&Ui, Rect, f32)),
    /// Centered fallback icon placeholder.
    #[default]
    None,
}

impl<'a> CardImage<'a> {
    /// Creates a card image from an `ImageSource`.
    pub fn source(source: impl Into<egui::ImageSource<'a>>) -> Self {
        Self::Source(source.into())
    }
}

impl<'a> From<egui::ImageSource<'a>> for CardImage<'a> {
    fn from(source: egui::ImageSource<'a>) -> Self {
        Self::Source(source)
    }
}

impl<'a> From<&'a egui::TextureHandle> for CardImage<'a> {
    fn from(handle: &'a egui::TextureHandle) -> Self {
        Self::Source(egui::ImageSource::from(handle))
    }
}

impl<'a> From<egui::load::SizedTexture> for CardImage<'a> {
    fn from(st: egui::load::SizedTexture) -> Self {
        Self::Source(egui::ImageSource::from(st))
    }
}

/// Shimmer band sweeping across `r`, for loading skeletons and pending cover artwork.
pub fn shimmer_band(ui: &Ui, r: Rect, radius: f32, time: f64) {
    if !r.is_positive() || !radius.is_finite() || !time.is_finite() {
        return;
    }
    let phase = ((time * 0.8) % 1.6) as f32 - 0.3;
    let x = r.left() + (r.width() + 400.0) * phase - 200.0;
    let band = Rect::from_min_max(
        pos2((x - 120.0).max(r.left()), r.top()),
        pos2((x + 120.0).min(r.right()), r.bottom()),
    );
    if band.width() > 0.0 {
        ui.painter()
            .rect_filled(band, radius, ui.tokens().glass_panel(0.04));
    }
}

/// Paints a cover image: shimmer while texture load is pending, 0.22s fade-in once ready,
/// squircle/rounded corner support, and fallback centered icon glyph when failed or `None`.
pub fn paint_cover_image(
    ui: &Ui,
    rect: Rect,
    image: &CardImage<'_>,
    radius: f32,
    zoom: f32,
    fallback_icon: char,
) {
    if !rect.is_positive() {
        return;
    }
    let radius = if radius.is_finite() { radius.max(0.0) } else { 0.0 };
    let zoom = if zoom.is_finite() { zoom.max(1.0) } else { 1.0 };
    let bg_color = ui.tokens().glass_panel(0.07);
    ui.painter().rect_filled(rect, radius, bg_color);

    match image {
        CardImage::Custom(painter) => {
            painter(ui, rect, radius);
        }
        CardImage::None => {
            icon_at(
                ui,
                rect.center(),
                fallback_icon,
                rect.width() * 0.3,
                ui.tokens().text_faint,
            );
        }
        CardImage::Source(src) => {
            let fade_secs = (0.22 / animations::anim_speed(ui.ctx()) as f64).max(0.01);
            let now = ui.ctx().input(|i| i.time);
            let id = ui.scope_id().with(("cover_fade", format!("{src:?}")));

            let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if zoom > 1.0 {
                let c = uv.center();
                let half = uv.size() / (2.0 * zoom);
                uv = Rect::from_center_size(c, half * 2.0);
            }

            let img = egui::Image::new(src.clone());
            match img.load_for_size(ui.ctx(), rect.size()) {
                Ok(egui::load::TexturePoll::Ready { texture }) => {
                    let a = match ui.ctx().data(|d| d.get_temp::<Option<f64>>(id)) {
                        Some(Some(t0)) if now - t0 < fade_secs => {
                            ((now - t0) / fade_secs) as f32
                        }
                        Some(None) => {
                            ui.ctx().data_mut(|d| d.insert_temp(id, Some(now)));
                            0.0
                        }
                        _ => 1.0,
                    };
                    if a < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let tint = Color32::WHITE.gamma_multiply(animations::ease_out(a));
                    let use_squircle =
                        ui.preset().app.squircle && radius >= 6.0;
                    if use_squircle {
                        paint_squircle_image(
                            ui.painter(),
                            texture.id,
                            rect,
                            radius,
                            uv,
                            tint,
                        );
                    } else {
                        let cr = CornerRadius::same(radius as u8);
                        egui::Image::from_texture(texture)
                            .uv(uv)
                            .corner_radius(cr)
                            .tint(tint)
                            .paint_at(ui, rect);
                    }
                }
                Ok(egui::load::TexturePoll::Pending { .. }) => {
                    ui.ctx().data_mut(|d| d.insert_temp::<Option<f64>>(id, None));
                    shimmer_band(ui, rect, radius, now);
                    ui.ctx().request_repaint_after(Duration::from_millis(66));
                }
                Err(_) => {
                    icon_at(
                        ui,
                        rect.center(),
                        fallback_icon,
                        rect.width() * 0.3,
                        ui.tokens().text_faint,
                    );
                }
            }
        }
    }
}

// ------------------------------------------------------------------ MediaCard

/// Response from a `MediaCard` interaction.
#[derive(Clone, Debug)]
pub struct CardResponse {
    /// Underlying egui card response.
    pub response: Response,
    /// Card body clicked (excluding more button).
    pub clicked: bool,
    /// Floating play FAB button clicked.
    pub play_clicked: bool,
    /// Index of subtitle text link clicked, if any.
    pub link_clicked: Option<usize>,
}

/// Album/playlist/artist/song card with hover zoom, scrim, download progress, and a play FAB.
pub struct MediaCard<'a> {
    title: &'a str,
    subtitle: &'a str,
    image: CardImage<'a>,
    round: bool,
    badge: Option<char>,
    links: &'a [TextLink<'a>],
    active: Option<bool>,
    download_progress: Option<f32>,
    width: f32,
    accent: Option<Color32>,
    radius: Option<f32>,
    context_menu: Option<Box<dyn FnOnce(&mut Ui) + 'a>>,
}

impl<'a> MediaCard<'a> {
    /// Creates a new `MediaCard` with `title` and `subtitle`.
    pub fn new(title: &'a str, subtitle: &'a str) -> Self {
        Self {
            title,
            subtitle,
            image: CardImage::None,
            round: false,
            badge: None,
            links: &[],
            active: None,
            download_progress: None,
            width: 180.0,
            accent: None,
            radius: None,
            context_menu: None,
        }
    }

    /// Sets the card image.
    pub fn image(mut self, image: impl Into<CardImage<'a>>) -> Self {
        self.image = image.into();
        self
    }

    /// Sets circular cover geometry (e.g. for artists).
    pub fn round(mut self, round: bool) -> Self {
        self.round = round;
        self
    }

    /// Optional explicit/status badge char.
    pub fn badge(mut self, badge: Option<char>) -> Self {
        self.badge = badge;
        self
    }

    /// Subtitle clickable hyperlinks.
    pub fn links(mut self, links: &'a [TextLink<'a>]) -> Self {
        self.links = links;
        self
    }

    /// Playback active state: `Some(true)` = playing, `Some(false)` = paused, `None` = inactive.
    pub fn active(mut self, active: Option<bool>) -> Self {
        self.active = active;
        self
    }

    /// Download progress in `0.0..=1.0`.
    pub fn download_progress(mut self, progress: Option<f32>) -> Self {
        self.download_progress = progress.map(|p| if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.0 });
        self
    }

    /// Explicit card width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 180.0 };
        self
    }

    /// Accent color override.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Corner radius override.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(if radius.is_finite() { radius.max(0.0) } else { 0.0 });
        self
    }

    /// Right-click or more-button context menu contents.
    pub fn context_menu(mut self, menu: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.context_menu = Some(Box::new(menu));
        self
    }

    /// Displays the card in `ui`.
    pub fn show(self, ui: &mut Ui) -> CardResponse {
        let width = self.width;
        // Reserve room for a two-line title plus the subtitle so every card in a shelf
        // shares one height and wrapped titles never spill below the card surface.
        let (title_px, title_weight) = {
            let cl = &ui.preset().app.card_look;
            (cl.title_px, cl.title_weight)
        };
        let (title_id, sub_id) = (ui.theme().weighted(title_weight, title_px), ui.theme().regular(13.0));
        let (title_line, sub_line) = ui.fonts_mut(|f| (f.row_height(&title_id), f.row_height(&sub_id)));
        let height = width + 14.0 + 2.0 * title_line + sub_line + 12.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        let resp = named(resp, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);

        if !ui.is_rect_visible(rect) {
            return CardResponse {
                response: resp,
                clicked: false,
                play_clicked: false,
                link_clicked: None,
            };
        }

        let is_pointer_on = pointer_on(&resp);
        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), is_pointer_on, 0.22);
        let look = ui.preset().app.clone();
        let cl = look.card_look.clone();

        let press = if resp.is_pointer_button_down_on() {
            look.controls.press_cards
        } else {
            1.0
        };

        let img_center = rect.min + Vec2::splat(width / 2.0) - vec2(0.0, cl.lift_px * h);
        let img_size = Vec2::splat(width * (1.0 + (cl.hover_scale - 1.0) * h) * press);
        let img = Rect::from_center_size(img_center, img_size);

        let default_r = if self.round {
            width / 2.0
        } else {
            ui.theme().card_radius().min(width / 2.0)
        };
        let radius = self.radius.unwrap_or(default_r);

        if let Some([y, blur_val, a]) = cl.shadow.filter(|_| cl.shadow_rest || h > 0.0) {
            let shadow_a = if cl.shadow_rest { a } else { a * h };
            soft_shadow(ui, img.translate(vec2(0.0, y)), radius, blur_val, shadow_a);
        }

        if look.card_fill > 0.0 {
            ui.painter().rect_filled(rect, radius, ui.tokens().glass(look.card_fill));
        }
        if look.card_stroke > 0.0 {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, ui.tokens().glass(look.card_stroke)),
                StrokeKind::Inside,
            );
        }

        let zoom = 1.0 + cl.image_zoom * h * ui.theme().hover_k();
        paint_cover_image(ui, img, &self.image, radius, zoom, icon::MUSIC);

        if h > 0.0 && !self.round {
            ui.painter().rect_filled(img, radius, colors::shade(cl.image_dim * h));
        }

        if let Some(p) = self.download_progress {
            if p < 0.999 {
                let y = egui::lerp(img.bottom()..=img.top(), p);
                ui.painter()
                    .with_clip_rect(Rect::from_min_max(img.min, pos2(img.right(), y)))
                    .rect_filled(img, radius, colors::shade(0.62));
            }
        }

        if cl.image_outline > 0.0 {
            ui.painter().rect_stroke(
                img,
                radius,
                Stroke::new(1.0, ui.tokens().glass(cl.image_outline)),
                StrokeKind::Inside,
            );
        }

        // Floating play FAB button
        let active = self.active;
        let fab_h = if active.is_some() { 1.0 } else { h };
        let mut play_clicked = false;

        if fab_h > 0.01 {
            let center = if cl.play_center {
                img.center()
            } else {
                img.right_bottom() + vec2(-30.0, -30.0 + 8.0 * (1.0 - fab_h))
            };
            let play_size = cl.play_px.max(32.0);
            let prect = Rect::from_center_size(center, Vec2::splat(play_size));
            let p_resp = ui.interact(prect, resp.id.with("play"), Sense::click());
            let playing = active == Some(true);
            let p_named = named(p_resp, if playing { "Pause" } else { "Play" })
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let ph = animations::anim_bool(ui.ctx(), p_named.id.with("ph"), p_named.hovered(), 0.12);

            let accent_col = self.accent.unwrap_or(ui.tokens().accent);
            let rest_a = egui::lerp(
                cl.play_alpha..=cl.play_hover_alpha.unwrap_or(cl.play_alpha),
                ph,
            ) * fab_h;
            let back = crate::theme::presets::hex(&cl.play_color)
                .map_or(colors::shade(rest_a), |c| colors::with_alpha(c, rest_a));
            let back = if cl.play_hover_accent {
                colors::lerp_color(back, accent_col, ph)
            } else {
                back
            };

            if let Some(g) = look.glass.card_play {
                let frost_r = Rect::from_center_size(center, prect.size() + Vec2::splat(4.0 * ph));
                frost(
                    ui.painter(),
                    frost_r,
                    crate::effects::blur::Frost {
                        look: g,
                        radius: 999.0,
                        opacity: fab_h,
                        fade: 0.0,
                    },
                );
            }

            let play_r = (prect.width() / 2.0 + 2.0 * ph) * (1.0 + (cl.play_hover_scale - 1.0) * ph);
            if !cl.play_bare {
                ui.painter().circle_filled(center, play_r, back);
            }
            if cl.play_ring > 0.0 {
                ui.painter().circle_stroke(
                    center,
                    play_r - 0.5,
                    Stroke::new(1.0, colors::with_alpha(Color32::WHITE, cl.play_ring * fab_h)),
                );
            }

            let glyph_c = crate::theme::presets::hex(&cl.play_glyph_color).unwrap_or(Color32::WHITE);
            crate::components::buttons::play_pause_glyph(
                ui,
                center,
                cl.play_glyph_px * (1.0 + (cl.play_hover_scale - 1.0) * ph),
                colors::with_alpha(glyph_c, fab_h),
                playing,
            );
            play_clicked = p_named.clicked();
        }

        // Title text (inset when the preset paints a card surface behind it)
        let pad = if look.card_fill > 0.0 || look.card_stroke > 0.0 { 10.0 } else { 0.0 };
        let text_w = (width - 2.0 * pad).max(1.0);
        let tcolor = ui.tokens().text;
        let title_font = ui.theme().weighted(cl.title_weight, cl.title_px);
        let title_pos = pos2(rect.left() + pad, img.bottom() + 10.0);
        let title_h = if let Some(ch) = self.badge {
            let (tr, _) = crate::components::badges::title_with_badge(
                ui,
                title_pos,
                self.title,
                Some(ch),
                title_font,
                tcolor,
                text_w,
            );
            tr.height()
        } else {
            let title_g = galley_wrapped(ui, self.title, title_font, tcolor, text_w, 2);
            let th = title_g.size().y;
            galley_tipped(ui, title_pos, title_g, tcolor, self.title);
            th
        };

        // Subtitle line with TextLink
        let sub_y = img.bottom() + 14.0 + title_h;
        let sub_color = colors::with_alpha(ui.tokens().text_dim, cl.subtitle_alpha);
        let (link_rect, link_hit) = linked_text(
            ui,
            pos2(rect.left() + pad, sub_y),
            self.subtitle,
            self.links,
            ui.theme().regular(13.0),
            sub_color,
            text_w - 36.0,
        );
        let _ = link_rect;

        // Context menu and more button
        let mut more_clicked = false;
        if let Some(menu_fn) = self.context_menu {
            let more_rect = Rect::from_center_size(pos2(rect.right() - 16.0, sub_y + 8.0), Vec2::splat(30.0));
            let more = crate::components::buttons::more_button(ui, more_rect, resp.id.with("more"), "Options");
            more_clicked = more.clicked();

            let menu_shared = Arc::new(std::sync::Mutex::new(Some(menu_fn)));
            let m1 = menu_shared.clone();
            crate::components::menus::menu_popup(&more).show(move |ui| {
                if let Ok(mut lock) = m1.lock() {
                    if let Some(f) = lock.take() {
                        f(ui);
                    }
                }
            });

            let m2 = menu_shared;
            crate::components::menus::right_click_menu(&resp).show(move |ui| {
                if let Ok(mut lock) = m2.lock() {
                    if let Some(f) = lock.take() {
                        f(ui);
                    }
                }
            });
        }

        let clicked = resp.clicked() && !play_clicked && !more_clicked && link_hit.is_none();

        CardResponse {
            response: resp,
            clicked,
            play_clicked,
            link_clicked: link_hit,
        }
    }
}

// ------------------------------------------------------------------ SurfaceCard

/// Container frame for grouping settings rows or controls on a translucent surface.
pub struct SurfaceCard {
    radius: Option<f32>,
    fill_alpha: f32,
    stroke_alpha: f32,
}

impl Default for SurfaceCard {
    fn default() -> Self {
        Self {
            radius: None,
            fill_alpha: 0.06,
            stroke_alpha: 0.05,
        }
    }
}

impl SurfaceCard {
    /// Creates a new surface card container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Corner radius override.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(if radius.is_finite() { radius.max(0.0) } else { 0.0 });
        self
    }

    /// Fill opacity `0.0..=1.0`.
    pub fn fill_alpha(mut self, alpha: f32) -> Self {
        self.fill_alpha = if alpha.is_finite() { alpha.clamp(0.0, 1.0) } else { 0.06 };
        self
    }

    /// Stroke opacity `0.0..=1.0`.
    pub fn stroke_alpha(mut self, alpha: f32) -> Self {
        self.stroke_alpha = if alpha.is_finite() { alpha.clamp(0.0, 1.0) } else { 0.05 };
        self
    }

    /// Shows the surface card frame and executes `add_contents`.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let r = self.radius.unwrap_or(ui.theme().panel_radius() as f32);
        let frame = egui::Frame::new()
            .fill(ui.tokens().glass_panel(self.fill_alpha))
            .stroke(Stroke::new(1.0, ui.tokens().glass_panel(self.stroke_alpha)))
            .corner_radius(CornerRadius::same(r as u8))
            .inner_margin(egui::Margin::symmetric(20, 6));

        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
    }
}

/// Helper function to show a surface card.
pub fn surface_card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    SurfaceCard::new().show(ui, add_contents)
}

// ------------------------------------------------------------------ SettingsFilterScope & Live Filtering

#[derive(Clone, Debug, Default)]
struct SettingsFilterState {
    query: String,
    active: bool,
    section: String,
    in_section: usize,
    total: usize,
}

fn filter_stack_id() -> Id {
    Id::unique("rusty_ui_settings_filter_stack")
}

fn push_filter(ctx: &egui::Context, query: &str) {
    let clean = query.trim().to_lowercase();
    let state = SettingsFilterState {
        query: clean.clone(),
        active: !clean.is_empty(),
        section: String::new(),
        in_section: 0,
        total: 0,
    };
    ctx.data_mut(|d| {
        let mut stack = d.get_temp::<Vec<SettingsFilterState>>(filter_stack_id()).unwrap_or_default();
        stack.push(state);
        d.insert_temp(filter_stack_id(), stack);
    });
}

fn pop_filter(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        if let Some(mut stack) = d.get_temp::<Vec<SettingsFilterState>>(filter_stack_id()) {
            stack.pop();
            d.insert_temp(filter_stack_id(), stack);
        }
    });
}

fn current_filter(ctx: &egui::Context) -> Option<SettingsFilterState> {
    ctx.data(|d| {
        d.get_temp::<Vec<SettingsFilterState>>(filter_stack_id())
            .and_then(|s| s.last().cloned())
    })
}

fn mutate_current_filter(ctx: &egui::Context, f: impl FnOnce(&mut SettingsFilterState)) {
    ctx.data_mut(|d| {
        if let Some(mut stack) = d.get_temp::<Vec<SettingsFilterState>>(filter_stack_id()) {
            if let Some(top) = stack.last_mut() {
                f(top);
                d.insert_temp(filter_stack_id(), stack);
            }
        }
    });
}

/// RAII scope guard managing the active settings filter stack.
pub struct SettingsFilterScope {
    ctx: egui::Context,
}

impl Drop for SettingsFilterScope {
    fn drop(&mut self) {
        pop_filter(&self.ctx);
    }
}

/// Executes `body` within a live settings filter query scope.
pub fn with_settings_filter<R>(ui: &mut Ui, query: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    push_filter(ui.ctx(), query);
    let _guard = SettingsFilterScope { ctx: ui.ctx().clone() };
    body(ui)
}

fn fold_spelling(s: &str) -> String {
    s.replace("centred", "centered")
        .replace("centre", "center")
        .replace("colour", "color")
}

fn matches_filter(query: &str, section: &str, text: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let sec_folded = fold_diacritics(section);
    let txt_folded = fold_diacritics(text);
    let combined = format!("{} {}", sec_folded, txt_folded);
    let combined_spelling = fold_spelling(&combined);

    fold_diacritics(q).split_whitespace().all(|w| {
        let w_spelling = fold_spelling(w);
        combined.contains(w) || combined_spelling.contains(&w_spelling)
    })
}

/// Section heading label with optional right-aligned detail text.
pub fn section_label(ui: &mut Ui, title: &str, value: Option<&str>) {
    ui.add_space(30.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    section_heading(ui, rect, title, value);
    ui.add_space(10.0);
}

fn section_heading(ui: &Ui, rect: Rect, title: &str, value: Option<&str>) {
    ui.painter().text(
        pos2(rect.left() + 2.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        ui.theme().bold(17.0),
        ui.tokens().text,
    );
    if let Some(v) = value {
        ui.painter().text(
            pos2(rect.right() - 2.0, rect.center().y),
            Align2::RIGHT_CENTER,
            v,
            ui.theme().semibold(13.0),
            ui.tokens().text_dim,
        );
    }
}

/// A settings divider line.
pub fn divider(ui: &mut Ui) {
    let filtering = current_filter(ui.ctx()).is_some_and(|f| f.active);
    if !filtering {
        divider_line(ui);
    }
}

fn divider_line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, ui.tokens().glass_panel(0.07));
}

/// A section of Settings: its heading, an optional note, and a card of rows.
/// In a search it displays only rows that match, collapsing to zero vertical height if none do.
pub fn settings_section(
    ui: &mut Ui,
    title: &str,
    value: Option<&str>,
    note: Option<&str>,
    body: impl FnOnce(&mut Ui),
) {
    let filter = current_filter(ui.ctx());
    let filtering = filter.as_ref().is_some_and(|f| f.active);

    if !filtering {
        section_label(ui, title, value);
        if let Some(n) = note {
            ui.label(
                egui::RichText::new(n)
                    .font(ui.theme().regular(13.0))
                    .color(ui.tokens().text_dim),
            );
            ui.add_space(12.0);
        }
        surface_card(ui, body);
        return;
    }

    mutate_current_filter(ui.ctx(), |f| {
        f.section = title.to_owned();
        f.in_section = 0;
    });

    const HEADING: f32 = 60.0;
    let area = ui.available_rect_before_wrap();
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(("settings-section", title))
            .max_rect(area)
            .layout(Layout::top_down(Align::Min)),
    );
    child.add_space(HEADING);

    let frame = egui::Frame::new()
        .fill(ui.tokens().glass_panel(0.06))
        .stroke(Stroke::new(1.0, ui.tokens().glass_panel(0.05)))
        .corner_radius(CornerRadius::same(ui.theme().panel_radius()))
        .inner_margin(egui::Margin::symmetric(20, 6));

    let mut card = frame.begin(&mut child);
    let w = card.content_ui.available_width();
    card.content_ui.set_width(w);
    body(&mut card.content_ui);

    let in_section = current_filter(ui.ctx()).map_or(0, |f| f.in_section);
    if in_section > 0 {
        card.end(&mut child);
        let heading = Rect::from_min_size(
            pos2(area.left(), area.top() + 30.0),
            vec2(area.width(), 20.0),
        );
        section_heading(ui, heading, title, value);
        ui.advance_cursor_after_rect(child.min_rect());
    }
}

/// A settings row with title and description on the left, and a right-aligned control.
pub fn setting_row(
    ui: &mut Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    setting_row_wide(ui, title, desc, 210.0, control);
}

/// A settings row whose control column takes at least `control_w`.
pub fn setting_row_wide(
    ui: &mut Ui,
    title: &str,
    desc: Option<&str>,
    control_w: f32,
    control: impl FnOnce(&mut Ui),
) {
    let filter = current_filter(ui.ctx());
    if let Some(f) = &filter {
        if f.active {
            let combined = format!("{} {}", title, desc.unwrap_or_default());
            if !matches_filter(&f.query, &f.section, &combined) {
                return;
            }
            let first = {
                let mut is_first = false;
                mutate_current_filter(ui.ctx(), |st| {
                    st.in_section += 1;
                    st.total += 1;
                    is_first = st.in_section == 1;
                });
                is_first
            };
            if !first {
                divider_line(ui);
            }
        }
    }

    let w = ui.available_width();
    let drawn = ui.scope_id().with(("setting-control", title));
    let remembered_w = ui.ctx().data(|d| d.get_temp::<f32>(drawn)).unwrap_or(0.0);
    let control_w = (control_w.max(remembered_w)).min(w - 20.0);
    let text_w = (w - control_w - 20.0).max(10.0);

    let title_g = galley_based(ui, title, ui.theme().semibold(14.5), ui.tokens().text, text_w, None);
    let desc_g = desc.map(|d| {
        galley_wrapped_based(
            ui,
            d,
            ui.theme().regular(12.5),
            ui.tokens().text_dim,
            text_w,
            3 * (1 + d.matches('\n').count()),
            None,
        )
    });

    let text_h = title_g.size().y + desc_g.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let h = (text_h + 26.0).max(58.0);
    let (rect, _row) = ui.allocate_exact_size(vec2(w, h), Sense::hover());

    let fade = if ui.is_enabled() { 1.0 } else { 0.45 };
    let top = rect.center().y - text_h / 2.0;

    let is_rtl = bidi::rtl_base(title);
    let title_x = if is_rtl {
        rect.left() + text_w - title_g.size().x
    } else {
        rect.left()
    };
    galley_tipped(
        ui,
        pos2(title_x, top),
        title_g.clone(),
        colors::with_alpha(ui.tokens().text, fade),
        title,
    );

    if let (Some(d), Some(g)) = (desc, desc_g) {
        let desc_x = if is_rtl {
            rect.left() + text_w - g.size().x
        } else {
            rect.left()
        };
        galley_tipped(
            ui,
            pos2(desc_x, top + title_g.size().y + 3.0),
            g,
            colors::with_alpha(ui.tokens().text_dim, fade),
            d,
        );
    }

    let ctl_rect = Rect::from_min_max(pos2(rect.left() + text_w + 20.0, rect.top()), rect.max);
    let mut cui = ui.new_child(
        UiBuilder::new()
            .max_rect(ctl_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    control(&mut cui);
    let used = cui.min_rect().width();
    if used > control_w + 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(drawn, used));
        ui.ctx().request_repaint();
    }
}

// ------------------------------------------------------------------ GalleryCard & SelectableTile

/// Theme gallery card presenting a procedural preview or cover image for any `Preset`.
pub struct GalleryCard<'a> {
    preset: &'a Preset,
    selected: bool,
    width: f32,
    accent: Option<Color32>,
    cover_image: Option<CardImage<'a>>,
}

impl<'a> GalleryCard<'a> {
    /// Creates a gallery card for `preset`.
    pub fn new(preset: &'a Preset) -> Self {
        Self {
            preset,
            selected: false,
            width: 220.0,
            accent: None,
            cover_image: None,
        }
    }

    /// Whether this preset is currently selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Card width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 220.0 };
        self
    }

    /// Accent color override for preview highlights.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Optional cover image overriding procedural preset preview.
    pub fn cover(mut self, cover: impl Into<CardImage<'a>>) -> Self {
        self.cover_image = Some(cover.into());
        self
    }

    /// Shows the gallery card and returns its click response.
    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width;
        let img_h = (w * 0.625).round();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, img_h + 52.0), Sense::click());
        let resp = named(resp, &self.preset.name).on_hover_cursor(egui::CursorIcon::PointingHand);

        if !ui.is_rect_visible(rect) {
            return resp;
        }

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let s = animations::anim_bool(ui.ctx(), resp.id.with("s"), self.selected, 0.2);
        let img = Rect::from_min_size(rect.min, vec2(w, img_h));
        let painter = ui.painter();

        painter.rect_filled(rect.expand(6.0), 16.0, ui.tokens().glass(0.04 * h + 0.06 * s));

        let accent = self.accent.unwrap_or_else(|| self.preset.accent(ui.tokens().accent));

        match &self.cover_image {
            Some(cov) => {
                paint_cover_image(ui, img, cov, 10.0, 1.0, icon::COMPASS);
            }
            None => {
                // Procedural preset preview based directly on Preset declarative fields
                paint_preset_preview(ui, img, self.preset, accent);
            }
        }

        if h > 0.0 {
            painter.rect_filled(img, 10.0, ui.tokens().glass(0.06 * h));
        }

        if s > 0.0 {
            painter.rect_stroke(
                img.expand(2.0),
                12.0,
                Stroke::new(2.5, colors::with_alpha(Color32::WHITE, s)),
                StrokeKind::Outside,
            );
            let badge = pos2(img.right() - 18.0, img.top() + 18.0);
            painter.circle_filled(badge, 12.0 * s, Color32::WHITE);
            icon_at(ui, badge, icon::CHECK, 14.0 * s, Color32::from_gray(15));
        }

        let name_y = img.bottom() + 10.0;
        text_at(
            ui,
            pos2(rect.left() + 2.0, name_y),
            &self.preset.name,
            ui.theme().semibold(14.5),
            ui.tokens().text,
            w - 4.0,
        );

        let by = if self.preset.creators.is_empty() {
            "Built-in".to_owned()
        } else {
            format!("By {}", self.preset.creators.join(", "))
        };
        text_at(
            ui,
            pos2(rect.left() + 2.0, name_y + 20.0),
            &by,
            ui.theme().regular(12.0),
            ui.tokens().text_faint,
            w - 4.0,
        );

        if !self.preset.source.is_empty() {
            resp.clone().on_hover_ui(|ui| {
                ui.label(
                    egui::RichText::new(&self.preset.source)
                        .font(ui.theme().regular(12.0))
                        .color(ui.tokens().text_dim),
                );
            });
        }

        resp
    }
}

/// Helper function to show a theme preview card.
pub fn theme_preview_card(
    ui: &mut Ui,
    preset: &Preset,
    width: f32,
    selected: bool,
    accent: Color32,
) -> Response {
    GalleryCard::new(preset)
        .width(width)
        .selected(selected)
        .accent(accent)
        .show(ui)
}

fn paint_preset_preview(ui: &Ui, rect: Rect, preset: &Preset, accent: Color32) {
    let p = ui.painter();
    let bg = preset.solid(false, Color32::from_rgb(22, 18, 28));
    p.rect_filled(rect, 10.0, bg);

    let w = rect.width();
    let h = rect.height();

    // 1. Sidebar indicator (Rail / Panel / Floating)
    let sidebar_w = match preset.app.sidebar {
        SidebarStyle::Transparent => w * 0.12,
        SidebarStyle::Glass => w * 0.18,
        SidebarStyle::Solid => w * 0.22,
        SidebarStyle::Floating => w * 0.20,
    };
    let sidebar_rect = Rect::from_min_size(rect.min, vec2(sidebar_w, h));
    let sidebar_fill = match preset.app.sidebar {
        SidebarStyle::Transparent => colors::with_alpha(Color32::WHITE, 0.04),
        SidebarStyle::Glass => colors::with_alpha(Color32::WHITE, 0.08),
        SidebarStyle::Solid => colors::with_alpha(Color32::BLACK, 0.25),
        SidebarStyle::Floating => colors::with_alpha(Color32::WHITE, 0.06),
    };
    p.rect_filled(sidebar_rect, CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, sidebar_fill);

    // Nav icon dots
    let dot_x = sidebar_rect.center().x;
    for i in 0..3 {
        let dot_y = rect.top() + 16.0 + i as f32 * 14.0;
        let c = if i == 0 {
            match preset.app.nav {
                NavStyle::Accent => accent,
                _ => colors::with_alpha(Color32::WHITE, 0.8),
            }
        } else {
            colors::with_alpha(Color32::WHITE, 0.3)
        };
        p.circle_filled(pos2(dot_x, dot_y), 2.5, c);
    }

    // 2. Main content area (artwork & content cards)
    let content_left = sidebar_rect.right() + 8.0;
    let card_x = content_left + 6.0;
    let card_y = rect.top() + 14.0;
    let card_sz = (h * 0.44).min(w * 0.28);
    let card_rect = Rect::from_min_size(pos2(card_x, card_y), Vec2::splat(card_sz));

    p.rect_filled(
        card_rect,
        preset.app.card_radius.clamp(2.0, 12.0),
        colors::with_alpha(accent, 0.4),
    );

    // Chip indicators
    let chip_x = card_rect.right() + 8.0;
    let chip_y = card_y + 4.0;
    let chip_fill = match preset.app.chip {
        ChipStyle::Accent => accent,
        ChipStyle::Tonal => colors::with_alpha(accent, 0.35),
        _ => colors::with_alpha(Color32::WHITE, 0.12),
    };
    p.rect_filled(
        Rect::from_min_size(pos2(chip_x, chip_y), vec2(w * 0.22, 7.0)),
        3.5,
        chip_fill,
    );

    // Placeholder text rows
    for (i, len) in [0.28f32, 0.22, 0.16].iter().enumerate() {
        let ty = chip_y + 14.0 + i as f32 * 8.0;
        let alpha = if i == 0 { 0.75 } else { 0.35 };
        p.rect_filled(
            Rect::from_min_size(pos2(chip_x, ty), vec2(w * len, 5.0)),
            2.5,
            colors::with_alpha(Color32::WHITE, alpha),
        );
    }

    // 3. Player bar (Docked vs Floating Pill)
    match preset.chrome.player_bar {
        PlayerBar::Floating => {
            let bar_w = w * 0.70;
            let bar_h = 10.0;
            let bar_rect = Rect::from_center_size(
                pos2(rect.center().x + sidebar_w * 0.2, rect.bottom() - 10.0),
                vec2(bar_w, bar_h),
            );
            p.rect_filled(bar_rect, 5.0, colors::with_alpha(Color32::WHITE, 0.18));
            p.circle_filled(pos2(bar_rect.left() + 8.0, bar_rect.center().y), 3.0, accent);
        }
        PlayerBar::Docked => {
            let bar_h = 12.0;
            let bar_rect = Rect::from_min_size(
                pos2(rect.left(), rect.bottom() - bar_h),
                vec2(w, bar_h),
            );
            p.rect_filled(
                bar_rect,
                CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 },
                colors::with_alpha(Color32::BLACK, 0.4),
            );
            let prog_rect = Rect::from_min_size(bar_rect.min, vec2(bar_rect.width() * 0.45, 2.0));
            p.rect_filled(prog_rect, 1.0, accent);
        }
    }
}

/// Generic selectable tile (e.g. for app icon picker or grid choices).
pub struct SelectableTile<'a> {
    title: &'a str,
    selected: bool,
    width: f32,
    accent: Option<Color32>,
    icon: Option<Icon>,
}

impl<'a> SelectableTile<'a> {
    /// Creates a new selectable tile with `title`.
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            selected: false,
            width: 108.0,
            accent: None,
            icon: None,
        }
    }

    /// Whether this tile is selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Tile width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 108.0 };
        self
    }

    /// Accent color override.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Centered tile icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shows the tile and returns its click response.
    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 112.0), Sense::click());
        let resp = named(resp, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);

        if !ui.is_rect_visible(rect) {
            return resp;
        }

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let s = animations::anim_bool(ui.ctx(), resp.id.with("s"), self.selected, 0.2);
        let accent = self.accent.unwrap_or(ui.tokens().accent);

        let painter = ui.painter();
        let bg = ui.tokens().glass(0.03 + 0.04 * h).lerp_to_gamma(colors::with_alpha(accent, 0.14), s);
        painter.rect_filled(rect, 12.0, bg);

        let ring = ui.tokens().glass(0.06).lerp_to_gamma(accent, s);
        painter.rect_stroke(rect, 12.0, Stroke::new(2.0, ring), StrokeKind::Inside);

        if let Some(ic) = self.icon {
            icon_at(
                ui,
                pos2(rect.center().x, rect.top() + 46.0),
                ic,
                32.0,
                if self.selected { accent } else { ui.tokens().text },
            );
        }

        let font = ui.theme().semibold(if w >= 108.0 { 13.0 } else { 12.0 });
        let label_g = galley_based(ui, self.title, font.clone(), ui.tokens().text, w - 8.0, None);
        text_at(
            ui,
            pos2(rect.center().x - label_g.size().x / 2.0, rect.top() + 84.0),
            self.title,
            font,
            ui.tokens().text,
            w - 8.0,
        );

        resp
    }
}

// ------------------------------------------------------------------ StripeTile & ProgressCard

/// Tile with a colored vertical stripe on its leading edge (e.g. mood/genre chip button).
pub struct StripeTile<'a> {
    title: &'a str,
    stripe_color: Color32,
    width: f32,
}

impl<'a> StripeTile<'a> {
    /// Creates a stripe tile with `title` and `stripe_color`.
    pub fn new(title: &'a str, stripe_color: Color32) -> Self {
        Self {
            title,
            stripe_color,
            width: 160.0,
        }
    }

    /// Tile width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 160.0 };
        self
    }

    /// Shows the stripe tile.
    pub fn show(self, ui: &mut Ui) -> Response {
        let w = self.width;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
        let resp = named(resp, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);

        if !ui.is_rect_visible(rect) {
            return resp;
        }

        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
        let radius = (ui.preset().chrome.radius * 0.4).clamp(4.0, 12.0) as u8;
        let p = ui.painter();

        p.rect_filled(rect, radius, ui.tokens().glass(0.08 + 0.06 * h));
        let stripe = Rect::from_min_size(rect.min, vec2(6.0, rect.height()));
        p.rect_filled(
            stripe,
            CornerRadius {
                nw: radius,
                sw: radius,
                ne: 0,
                se: 0,
            },
            self.stripe_color,
        );

        let font = ui.theme().semibold(14.5);
        let row_h = ui.fonts_mut(|f| f.row_height(&font));
        let y = rect.center().y - row_h / 2.0;
        text_at(
            ui,
            pos2(rect.left() + 20.0, y),
            self.title,
            font,
            ui.tokens().text,
            w - 28.0,
        );

        resp
    }
}

/// Helper function to show a stripe tile.
pub fn stripe_tile(ui: &mut Ui, title: &str, stripe_color: Color32, width: f32) -> Response {
    StripeTile::new(title, stripe_color).width(width).show(ui)
}

/// Progress card displaying an active download or operation item with cancel button and progress bar.
pub struct ProgressCard<'a> {
    title: &'a str,
    subtitle: &'a str,
    progress: f32,
    image: CardImage<'a>,
    width: f32,
    canceled: bool,
    accent: Option<Color32>,
}

impl<'a> ProgressCard<'a> {
    /// Creates a new progress card.
    pub fn new(title: &'a str, subtitle: &'a str, progress: f32) -> Self {
        Self {
            title,
            subtitle,
            progress: if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 },
            image: CardImage::None,
            width: 320.0,
            canceled: false,
            accent: None,
        }
    }

    /// Sets the thumbnail image.
    pub fn image(mut self, image: impl Into<CardImage<'a>>) -> Self {
        self.image = image.into();
        self
    }

    /// Explicit card width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 320.0 };
        self
    }

    /// Whether the operation is canceled / stopping.
    pub fn canceled(mut self, canceled: bool) -> Self {
        self.canceled = canceled;
        self
    }

    /// Progress bar accent color override.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Shows the card and returns `true` if the cancel button was clicked.
    pub fn show(self, ui: &mut Ui) -> bool {
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, 64.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 10.0, ui.tokens().glass(0.04));

        let img_rect = Rect::from_min_size(rect.min + vec2(10.0, 10.0), Vec2::splat(44.0));
        let thumb_r = ui.theme().thumb_radius();
        paint_cover_image(ui, img_rect, &self.image, thumb_r, 1.0, icon::DOWNLOAD);

        let close_rect = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), Vec2::splat(32.0));
        let x = img_rect.right() + 14.0;
        let w = (close_rect.left() - 14.0 - x).max(10.0);

        text_at(
            ui,
            pos2(x, rect.top() + 11.0),
            self.title,
            ui.theme().semibold(14.0),
            ui.tokens().text,
            w,
        );

        let sub = if self.canceled { "Stopping…" } else { self.subtitle };
        text_at(
            ui,
            pos2(x, rect.top() + 30.0),
            sub,
            ui.theme().regular(12.5),
            ui.tokens().text_dim,
            w,
        );

        let bar_rect = Rect::from_min_size(pos2(x, rect.bottom() - 12.0), vec2(w, 3.0));
        let f = animations::anim(ui.ctx(), ("progress-card-bar", self.title), self.progress, 0.4);
        let accent = self.accent.unwrap_or(ui.tokens().accent);

        p.rect_filled(bar_rect, 1.5, ui.tokens().glass(0.1));
        p.rect_filled(
            Rect::from_min_size(bar_rect.min, vec2(w * f.clamp(0.0, 1.0), bar_rect.height())),
            1.5,
            accent,
        );

        if self.canceled {
            return false;
        }

        let mut child = ui.new_child(UiBuilder::new().max_rect(close_rect));
        crate::components::buttons::icon_button(&mut child, icon::X, "Cancel").clicked()
    }
}

/// Helper function to show a progress card.
pub fn progress_card<'a>(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    progress: f32,
    image: impl Into<CardImage<'a>>,
    width: f32,
    canceled: bool,
) -> bool {
    ProgressCard::new(title, subtitle, progress)
        .image(image.into())
        .width(width)
        .canceled(canceled)
        .show(ui)
}

// ------------------------------------------------------------------ FeaturedCard, HeroHeader & BannerHeader

/// Top-result / featured item card with floating play FAB.
pub struct FeaturedCard<'a> {
    title: &'a str,
    subtitle: &'a str,
    image: CardImage<'a>,
    round: bool,
    links: &'a [TextLink<'a>],
    active: Option<bool>,
    width: f32,
    accent: Option<Color32>,
}

impl<'a> FeaturedCard<'a> {
    /// Creates a new featured card.
    pub fn new(title: &'a str, subtitle: &'a str) -> Self {
        Self {
            title,
            subtitle,
            image: CardImage::None,
            round: false,
            links: &[],
            active: None,
            width: 420.0,
            accent: None,
        }
    }

    /// Sets the thumbnail image.
    pub fn image(mut self, image: impl Into<CardImage<'a>>) -> Self {
        self.image = image.into();
        self
    }

    /// Sets circular image geometry.
    pub fn round(mut self, round: bool) -> Self {
        self.round = round;
        self
    }

    /// Subtitle hyperlinks.
    pub fn links(mut self, links: &'a [TextLink<'a>]) -> Self {
        self.links = links;
        self
    }

    /// Active playback state.
    pub fn active(mut self, active: Option<bool>) -> Self {
        self.active = active;
        self
    }

    /// Card width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() && width > 0.0 { width } else { 420.0 };
        self
    }

    /// Accent override.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Shows the featured card.
    pub fn show(self, ui: &mut Ui) -> CardResponse {
        let w = self.width.clamp(260.0, 600.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 236.0), Sense::click());
        let resp = named(resp, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);

        if !ui.is_rect_visible(rect) {
            return CardResponse {
                response: resp,
                clicked: false,
                play_clicked: false,
                link_clicked: None,
            };
        }

        let is_on = pointer_on(&resp);
        let h = animations::anim_bool(ui.ctx(), resp.id.with("h"), is_on, 0.2);
        ui.painter().rect_filled(rect, 14.0, ui.tokens().glass(0.07 + 0.05 * h));

        let img_rect = Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(110.0));
        let r = if self.round { 55.0 } else { ui.theme().card_radius() };
        paint_cover_image(ui, img_rect, &self.image, r, 1.0, icon::MUSIC);

        let x = rect.left() + 20.0;
        text_at(
            ui,
            pos2(x, img_rect.bottom() + 16.0),
            self.title,
            ui.theme().bold(26.0),
            ui.tokens().text,
            rect.width() - 40.0,
        );

        let (_, link_hit) = linked_text(
            ui,
            pos2(x, img_rect.bottom() + 52.0),
            self.subtitle,
            self.links,
            ui.theme().regular(14.0),
            ui.tokens().text_dim,
            rect.width() - 40.0,
        );

        // Floating play FAB
        let pc = rect.right_bottom() + vec2(-44.0, -44.0 + 6.0 * (1.0 - h));
        let pr = Rect::from_center_size(pc, Vec2::splat(52.0));
        let active = self.active;
        let playing = active == Some(true);
        let p_interact = ui.interact(pr, resp.id.with("play"), Sense::click());
        let p_named = named(p_interact, if playing { "Pause" } else { "Play" })
            .on_hover_cursor(egui::CursorIcon::PointingHand);

        let accent_col = self.accent.unwrap_or(ui.tokens().accent);
        ui.painter().circle_filled(pc, 26.0, colors::with_alpha(accent_col, 0.4 + 0.6 * h));
        crate::components::buttons::play_pause_glyph(ui, pc, 10.0, Color32::from_gray(15), playing);

        let play_clicked = p_named.clicked();
        let clicked = resp.clicked() && !play_clicked && link_hit.is_none();

        CardResponse {
            response: resp,
            clicked,
            play_clicked,
            link_clicked: link_hit,
        }
    }
}

/// Hero header with cover artwork, title, metadata byline, description, and action button slot.
pub struct HeroHeader<'a> {
    category: &'a str,
    title: &'a str,
    byline: &'a str,
    byline_links: &'a [TextLink<'a>],
    description: Option<&'a str>,
    metadata: Option<&'a str>,
    cover: CardImage<'a>,
    editable: bool,
}

impl<'a> HeroHeader<'a> {
    /// Creates a new hero header.
    pub fn new(category: &'a str, title: &'a str, byline: &'a str) -> Self {
        Self {
            category,
            title,
            byline,
            byline_links: &[],
            description: None,
            metadata: None,
            cover: CardImage::None,
            editable: false,
        }
    }

    /// Sets byline clickable links.
    pub fn links(mut self, links: &'a [TextLink<'a>]) -> Self {
        self.byline_links = links;
        self
    }

    /// Optional multiline description.
    pub fn description(mut self, description: Option<&'a str>) -> Self {
        self.description = description;
        self
    }

    /// Secondary metadata line (e.g. "50 songs • 2 hr 45 min").
    pub fn metadata(mut self, metadata: Option<&'a str>) -> Self {
        self.metadata = metadata;
        self
    }

    /// Cover artwork.
    pub fn cover(mut self, cover: impl Into<CardImage<'a>>) -> Self {
        self.cover = cover.into();
        self
    }

    /// Shows pencil overlay on cover for editing.
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Shows the hero header and returns `(cover_response, clicked_link_index)`.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        actions: impl FnOnce(&mut Ui) -> R,
    ) -> (Response, Option<usize>) {
        ui.add_space(18.0);
        let mut link_hit = None;
        let mut cover_resp = None;

        ui.horizontal_top(|ui| {
            let (img_rect, resp) = ui.allocate_exact_size(
                Vec2::splat(232.0),
                if self.editable { Sense::click() } else { Sense::hover() },
            );
            let resp = named(resp, self.title).on_hover_cursor(egui::CursorIcon::PointingHand);

            let look = ui.preset().app.clone();
            let img = if look.header_art_hover != 1.0 {
                let h = animations::anim_bool(ui.ctx(), "header-art-h", resp.hovered(), 0.2);
                Rect::from_center_size(img_rect.center(), img_rect.size() * (1.0 + (look.header_art_hover - 1.0) * h))
            } else {
                img_rect
            };

            let [sy, sb, sa] = look.header_art_shadow.unwrap_or([0.0, 40.0, 0.5]);
            soft_shadow(ui, img.translate(vec2(0.0, sy)), 10.0, sb, sa);

            let cr = ui.theme().card_radius() + 2.0;
            paint_cover_image(ui, img, &self.cover, cr, 1.0, icon::MUSIC);

            if self.editable {
                let h = animations::anim_bool(ui.ctx(), resp.id.with("edit"), resp.hovered(), 0.15);
                if h > 0.0 {
                    ui.painter().rect_filled(img, cr, colors::shade(0.45 * h));
                    icon_at(ui, img.center(), icon::COMPASS, 36.0, colors::with_alpha(Color32::WHITE, h));
                }
            }

            cover_resp = Some(resp);
            ui.add_space(26.0);

            ui.vertical(|ui| {
                let full = ui.available_width().max(0.0);
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.set_max_width(full.min(760.0));
                    ui.label(
                        egui::RichText::new(self.category.to_uppercase())
                            .font(ui.theme().semibold(12.0))
                            .color(ui.tokens().text_dim),
                    );
                    let title_font = ui.theme().weighted(look.header_title_weight, look.header_title_px);
                    ui.label(egui::RichText::new(self.title).font(title_font).color(ui.tokens().text));
                    ui.add_space(2.0);

                    let avail_w = ui.available_width().max(0.0);
                    let (r, _) = ui.allocate_exact_size(vec2(avail_w, 20.0), Sense::hover());
                    let (_, hit) = linked_text(
                        ui,
                        r.min,
                        self.byline,
                        self.byline_links,
                        ui.theme().regular(15.0),
                        ui.tokens().text_dim,
                        r.width(),
                    );
                    link_hit = hit;

                    if let Some(meta) = self.metadata {
                        ui.label(
                            egui::RichText::new(meta)
                                .font(ui.theme().regular(13.5))
                                .color(ui.tokens().text_faint),
                        );
                    }

                    if let Some(desc) = self.description.filter(|d| !d.trim().is_empty()) {
                        ui.add_space(6.0);
                        let trimmed = desc.trim();
                        let g = galley_wrapped(
                            ui,
                            trimmed,
                            ui.theme().regular(13.5),
                            ui.tokens().text_dim,
                            ui.available_width(),
                            2,
                        );
                        let resp = ui.label(g.clone());
                        if is_elided(&g, trimmed) {
                            resp.on_hover_text(trimmed);
                        }
                    }
                });
                ui.add_space(16.0);
                actions(ui);
            });
        });

        (
            cover_resp.expect("cover allocated"),
            link_hit,
        )
    }
}

/// Wide panoramic artist or channel banner header with gradient wash and title overlay.
pub struct BannerHeader<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    image: CardImage<'a>,
    accent: Option<Color32>,
}

impl<'a> BannerHeader<'a> {
    /// Creates a new banner header.
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            subtitle: None,
            image: CardImage::None,
            accent: None,
        }
    }

    /// Secondary subtitle/subscriber count text.
    pub fn subtitle(mut self, subtitle: Option<&'a str>) -> Self {
        self.subtitle = subtitle;
        self
    }

    /// Panoramic banner image.
    pub fn image(mut self, image: impl Into<CardImage<'a>>) -> Self {
        self.image = image.into();
        self
    }

    /// Accent tint fallback when no image is loaded.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Shows the banner header.
    pub fn show(self, ui: &mut Ui) -> Response {
        let w = ui.available_width();
        let hero_h = if w.is_finite() { (w * 0.34).clamp(240.0, 380.0) } else { 240.0 };
        let (hero, resp) = ui.allocate_exact_size(vec2(w, hero_h), Sense::hover());

        if !ui.is_rect_visible(hero) {
            return resp;
        }

        let accent = self.accent.unwrap_or(ui.tokens().accent);
        let cr = CornerRadius::same(14);

        match &self.image {
            CardImage::None => {
                ui.painter().rect_filled(hero, 14.0, colors::with_alpha(accent, 0.25));
            }
            img => {
                paint_cover_image(ui, hero, img, 14.0, 1.0, icon::COMPASS);
            }
        }

        let [from, to] = ui.preset().app.header_gradient.unwrap_or([0.0, 0.85]).map(|a| a.clamp(0.0, 1.0));
        let wash = Rangef::new(hero.center().y - 40.0, hero.bottom());
        picture_wash(ui.painter(), hero, cr, 14.0, wash, from, to);

        let base = hero.left_bottom() + vec2(28.0, -30.0);
        let t = egui::remap_clamp(base.y - 10.0, wash.min..=wash.max, 0.0..=1.0);
        let scrim = 1.0 - (1.0 - 0.85 * t) / (1.0 - egui::lerp(from..=to, t)).max(1e-3);
        if scrim > 0.002 {
            picture_wash(
                ui.painter(),
                hero,
                cr,
                14.0,
                Rangef::new(base.y - 210.0, base.y - 110.0),
                0.0,
                scrim,
            );
        }

        ui.painter().text(
            base - vec2(0.0, 44.0),
            Align2::LEFT_BOTTOM,
            self.title,
            ui.theme().bold(58.0),
            Color32::WHITE,
        );

        if let Some(sub) = self.subtitle {
            ui.painter().text(
                base - vec2(0.0, 18.0),
                Align2::LEFT_BOTTOM,
                sub,
                ui.theme().regular(14.0),
                ui.tokens().text_dim,
            );
        }

        resp
    }
}

// ------------------------------------------------------------------ Skeletons & Loaders

/// Shimmering placeholder blocks for song rows while data loads.
pub fn skeleton_rows(ui: &mut Ui, time: f64, rows: usize) {
    let row_h = ui.preset().app.row_look.height;
    for _ in 0..rows {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
        if !ui.is_rect_visible(r) {
            continue;
        }
        let cy = r.center().y;
        for (b, radius) in [
            (
                Rect::from_min_size(pos2(r.left() + 10.0, cy - 20.0), Vec2::splat(40.0)),
                ui.theme().thumb_radius(),
            ),
            (
                Rect::from_min_size(
                    pos2(r.left() + 64.0, cy - 13.0),
                    vec2((r.width() * 0.3).min(260.0), 11.0),
                ),
                4.0,
            ),
            (
                Rect::from_min_size(
                    pos2(r.left() + 64.0, cy + 4.0),
                    vec2((r.width() * 0.18).min(160.0), 9.0),
                ),
                4.0,
            ),
        ] {
            ui.painter().rect_filled(b, radius, ui.tokens().glass_panel(0.06));
            shimmer_band(ui, b, radius, time);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(66));
    }
}

/// Shimmering placeholder card shelves while feeds/grid pages load.
pub fn skeleton_shelves(ui: &mut Ui, time: f64, rows: usize, card: f32) {
    if !card.is_finite() || card <= 0.0 {
        return;
    }
    let shimmer = |ui: &Ui, r: Rect, radius: f32| {
        if !r.is_positive() {
            return;
        }
        ui.painter().rect_filled(r, radius, ui.tokens().glass_panel(0.06));
        shimmer_band(ui, r, radius, time);
    };
    let top = ui.cursor().top();
    for _ in 0..rows {
        ui.add_space(26.0);
        let (t, _) = ui.allocate_exact_size(vec2(220.0, 26.0), Sense::hover());
        shimmer(ui, t, 6.0);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            for _ in 0..8 {
                let (r, _) = ui.allocate_exact_size(vec2(card, card + 50.0), Sense::hover());
                shimmer(ui, Rect::from_min_size(r.min, Vec2::splat(card)), 8.0);
                shimmer(
                    ui,
                    Rect::from_min_size(r.min + vec2(0.0, card + 12.0), vec2(card * 0.8, 12.0)),
                    4.0,
                );
                shimmer(
                    ui,
                    Rect::from_min_size(r.min + vec2(0.0, card + 32.0), vec2(card * 0.5, 10.0)),
                    4.0,
                );
            }
        });
    }
    if ui.is_rect_visible(Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top())) {
        ui.ctx().request_repaint_after(Duration::from_millis(66));
    }
}

/// Skeleton builder.
pub struct Skeleton {
    rows: usize,
    time: Option<f64>,
}

impl Skeleton {
    /// New skeleton with `rows`.
    pub fn new(rows: usize) -> Self {
        Self { rows, time: None }
    }

    /// Explicit animation time override.
    pub fn time(mut self, time: f64) -> Self {
        self.time = Some(time);
        self
    }

    /// Renders list rows skeleton.
    pub fn rows(self, ui: &mut Ui) {
        let t = self.time.unwrap_or_else(|| ui.ctx().input(|i| i.time));
        skeleton_rows(ui, t, self.rows);
    }

    /// Renders card shelves skeleton with square size `card_size`.
    pub fn shelves(self, ui: &mut Ui, card_size: f32) {
        let t = self.time.unwrap_or_else(|| ui.ctx().input(|i| i.time));
        skeleton_shelves(ui, t, self.rows, card_size);
    }
}

/// Dynamic morph loader polygon animation with evolving lobes.
pub fn morph_loader(ui: &mut Ui) {
    MorphLoader::new().show(ui);
}

/// Organic morphing loader widget.
pub struct MorphLoader {
    size: Option<f32>,
    accent: Option<Color32>,
}

impl Default for MorphLoader {
    fn default() -> Self {
        Self {
            size: None,
            accent: None,
        }
    }
}

impl MorphLoader {
    /// Creates a new morph loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// Diameter size in points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(if size.is_finite() && size > 0.0 { size } else { 20.0 });
        self
    }

    /// Accent color override.
    pub fn accent(mut self, accent: Color32) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Shows the morph loader.
    pub fn show(self, ui: &mut Ui) -> Response {
        let sz = self.size.unwrap_or(ui.spacing().interact_size.y);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(sz), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return resp;
        }

        let t = ui.input(|i| i.time) as f32;
        let c = rect.center();
        let r = rect.width() * 0.46;
        const SHAPES: [f32; 4] = [3.0, 5.0, 8.0, 12.0];
        let phase = t * 0.8;
        let (a, b) = (SHAPES[phase as usize % 4], SHAPES[(phase as usize + 1) % 4]);
        let k = animations::ease_in_out(phase.fract());
        let color = self.accent.unwrap_or(ui.tokens().accent);

        let pts: Vec<Pos2> = (0..64)
            .map(|i| {
                let ang = i as f32 / 64.0 * std::f32::consts::TAU;
                let wave = |n: f32| (ang * n + t).cos() * 0.14;
                let rr = r * (0.82 + wave(a) * (1.0 - k) + wave(b) * k);
                c + vec2((ang + t * 0.5).cos(), (ang + t * 0.5).sin()) * rr
            })
            .collect();

        ui.painter()
            .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        resp
    }
}

/// Adaptive activity loader: paints morph loader when `preset.app.morph_loader` is enabled,
/// or a standard spinner otherwise.
pub fn loader(ui: &mut Ui) {
    if ui.preset().app.morph_loader {
        morph_loader(ui);
    } else {
        ui.spinner();
    }
}

// ------------------------------------------------------------------ Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_section_collapses_to_zero_height_when_no_rows_match_filter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut matched_h = 0.0;
        let mut unmatched_h = 0.0;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            with_settings_filter(ui, "equalizer", |ui| {
                let t0 = ui.cursor().top();
                settings_section(ui, "Audio", None, None, |ui| {
                    setting_row(ui, "Equalizer bands", Some("10-band graphic EQ"), |ui| {
                        ui.label("On");
                    });
                });
                matched_h = ui.cursor().top() - t0;

                let t1 = ui.cursor().top();
                settings_section(ui, "Network", None, None, |ui| {
                    setting_row(ui, "Proxy URL", Some("SOCKS5 or HTTP"), |ui| {
                        ui.label("Off");
                    });
                });
                unmatched_h = ui.cursor().top() - t1;
            });
        })
        .textures_delta
        .clear();
        assert!(matched_h > 50.0);
        assert_eq!(
            unmatched_h, 0.0,
            "unmatched section must take zero vertical space"
        );
    }

    #[test]
    fn settings_filter_spelling_variants_and_diacritics() {
        assert!(matches_filter("centered", "Appearance", "Centred search bar"));
        assert!(matches_filter("colour", "Themes", "Accent color"));
        assert!(matches_filter("equalizer", "Audio", "Equalizer bands"));
        assert!(!matches_filter("equalizer", "Network", "Proxy URL"));
        assert!(matches_filter("musique", "Général", "Musique locale"));
    }

    #[test]
    fn media_card_renders_and_returns_interaction_flags() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let link = [TextLink {
            label: "Artist Name",
            clickable: true,
        }];

        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = MediaCard::new("Track Title", "By Artist Name")
                .links(&link)
                .badge(Some('E'))
                .active(Some(true))
                .download_progress(Some(0.42))
                .round(false)
                .show(ui);

            assert!(resp.response.rect.is_positive());
            assert!(!resp.clicked);
            assert!(!resp.play_clicked);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn gallery_card_renders_across_all_builtin_presets() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        for (idx, preset) in crate::theme::presets::builtin().iter().enumerate() {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let resp = GalleryCard::new(preset)
                    .width(180.0)
                    .selected(idx == 0)
                    .show(ui);
                assert!(resp.rect.is_positive());
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn progress_card_and_hero_header_finite_bounds_and_degeneracy() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            // Degenerate inputs must not panic
            let canceled = ProgressCard::new("Downloading", "1/10", f32::NAN)
                .width(-50.0)
                .show(ui);
            assert!(!canceled);

            let (hero_resp, link_hit) = HeroHeader::new("Playlist", "My Favorites", "Curator")
                .description(Some("Long description text here"))
                .metadata(Some("20 tracks • 1 hr"))
                .show(ui, |ui| {
                    let _ = ui.button("Play");
                });
            assert!(hero_resp.rect.is_positive());
            assert_eq!(link_hit, None);

            // Zero and negative available width test for HeroHeader
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::ZERO, Vec2::splat(0.0))), |zero_ui| {
                let (resp, _) = HeroHeader::new("Album", "Zero Width", "Artist").show(zero_ui, |_| {});
                assert!(resp.rect.is_positive());
            });

            let banner = BannerHeader::new("Channel Title")
                .subtitle(Some("1.2M subscribers"))
                .show(ui);
            assert!(banner.rect.is_positive());

            let stripe = StripeTile::new("Rock", Color32::RED)
                .width(f32::NAN)
                .show(ui);
            assert!(stripe.rect.is_positive());

            let tile = SelectableTile::new("Icon Option")
                .selected(true)
                .width(f32::INFINITY)
                .show(ui);
            assert!(tile.rect.is_positive());

            let featured = FeaturedCard::new("Top Hit", "Featured Artist")
                .active(Some(false))
                .show(ui);
            assert!(featured.response.rect.is_positive());
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn skeleton_and_morph_loader_render_safely() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            Skeleton::new(3).rows(ui);
            Skeleton::new(2).shelves(ui, 120.0);
            // Non-finite and negative shelf card size bounds
            Skeleton::new(2).shelves(ui, f32::NAN);
            Skeleton::new(2).shelves(ui, -10.0);
            skeleton_shelves(ui, 0.0, 2, f32::NAN);
            skeleton_shelves(ui, 0.0, 2, -10.0);
            MorphLoader::new().size(32.0).show(ui);
            loader(ui);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn surface_card_nested_filtering_cleanly_restores() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(current_filter(ui.ctx()).is_none());
            with_settings_filter(ui, "outer", |ui| {
                assert!(current_filter(ui.ctx()).is_some());
                with_settings_filter(ui, "inner", |ui| {
                    assert_eq!(current_filter(ui.ctx()).unwrap().query, "inner");
                });
                assert_eq!(current_filter(ui.ctx()).unwrap().query, "outer");
            });
            assert!(current_filter(ui.ctx()).is_none());
        })
        .textures_delta
        .clear();
    }
}
