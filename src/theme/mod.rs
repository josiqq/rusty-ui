// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Theme subsystem: declarative presets, colors, typography, and motion.
//!
//! All active theme state (`ThemeState`) and local override scopes (`ThemeOverride`) are stored
//! inside `egui::Context` rather than process-global statics, isolating multiple windows and
//! parallel unit tests automatically.

pub mod animations;
pub mod colors;
pub mod presets;
pub mod typography;

use std::sync::Arc;

use egui::{Color32, FontId, Id};

use self::colors::{FileTheme, Tokens};
use self::presets::{Preset, Weight};

/// Light, dark, or system-following appearance preference.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// Display label in American English.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// Stable serialized key (`"system"`, `"light"`, `"dark"`).
    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Parses an appearance mode from its key, defaulting to [`Appearance::System`].
    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|a| a.key() == s)
            .unwrap_or_default()
    }

    /// Resolves whether light mode is active for `ctx`.
    pub fn is_light(self, ctx: &egui::Context) -> bool {
        match self {
            Self::Light => true,
            Self::Dark => false,
            Self::System => {
                system_light().unwrap_or_else(|| ctx.system_theme() == Some(egui::Theme::Light))
            }
        }
    }
}

/// Origin of the active accent color in [`ThemeState`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum AccentSource {
    /// Uses the active preset's accent (falling back to `ThemeState::accent` when set to `"cover"`).
    #[default]
    Preset,
    /// Uses the OS accent color when available, falling back to the preset/default accent.
    System,
    /// Uses `FileTheme::accent` when available, falling back to the preset/default accent.
    File,
    /// Uses an explicit custom accent color.
    Custom(Color32),
}

/// Per-`egui::Context` theme configuration and resolved base state.
#[derive(Clone, Debug)]
pub struct ThemeState {
    pub appearance: Appearance,
    pub light: bool,
    pub preset: Arc<Preset>,
    pub accent: Color32,
    pub accent_source: AccentSource,
    pub file_theme: Option<FileTheme>,
    pub anim_speed: f32,
    pub glass_enabled: bool,
    pub font_choice: String,
    pub custom_presets: Vec<Arc<Preset>>,
}

impl Default for ThemeState {
    fn default() -> Self {
        let preset = presets::get_builtin(presets::DEFAULT_ID);
        let accent = preset.accent(colors::DEFAULT_ACCENT);
        Self {
            appearance: Appearance::System,
            light: false,
            preset,
            accent,
            accent_source: AccentSource::Preset,
            file_theme: None,
            anim_speed: 1.0,
            glass_enabled: true,
            font_choice: String::new(),
            custom_presets: Vec::new(),
        }
    }
}

impl ThemeState {
    /// Looks up a preset by `id` across `custom_presets` first, then built-in presets.
    pub fn find_preset(&self, id: &str) -> Arc<Preset> {
        if let Some(custom) = self.custom_presets.iter().find(|p| p.id == id) {
            return custom.clone();
        }
        presets::get_builtin(id)
    }

    /// Registers or replaces a custom runtime preset in `custom_presets`.
    pub fn register_preset(&mut self, preset: Preset) -> Arc<Preset> {
        let arc = Arc::new(preset);
        if let Some(slot) = self.custom_presets.iter_mut().find(|p| p.id == arc.id) {
            *slot = arc.clone();
        } else {
            self.custom_presets.push(arc.clone());
        }
        arc
    }

    fn resolve(&mut self, ctx: &egui::Context, before: Option<&ThemeState>) {
        self.light = self
            .file_theme
            .and_then(|ft| ft.light())
            .unwrap_or_else(|| self.appearance.is_light(ctx));
        self.anim_speed = animations::sanitize_anim_speed(self.anim_speed);

        if let Some(prev) = before {
            let accent_edited_directly = self.accent != prev.accent
                && self.accent_source == prev.accent_source
                && matches!(self.accent_source, AccentSource::Preset)
                && Arc::ptr_eq(&self.preset, &prev.preset)
                && presets::hex(&self.preset.accent).is_some();
            if accent_edited_directly {
                self.accent_source = AccentSource::Custom(self.accent);
            }
        }

        self.accent = match self.accent_source {
            AccentSource::Custom(c) => c,
            AccentSource::System => colors::system_accent(self.light)
                .unwrap_or_else(|| self.preset.accent(colors::DEFAULT_ACCENT)),
            AccentSource::File => self
                .file_theme
                .and_then(|ft| ft.accent)
                .unwrap_or_else(|| self.preset.accent(colors::DEFAULT_ACCENT)),
            AccentSource::Preset => {
                let fallback = match before {
                    Some(prev)
                        if !Arc::ptr_eq(&self.preset, &prev.preset)
                            && presets::hex(&prev.preset.accent).is_some()
                            && presets::hex(&self.preset.accent).is_none() =>
                    {
                        colors::DEFAULT_ACCENT
                    }
                    _ => self.accent,
                };
                if self.preset.accent == "system" {
                    colors::system_accent(self.light).unwrap_or(fallback)
                } else {
                    self.preset.accent(fallback)
                }
            }
        };
    }
}

/// Scoped override pushed onto `egui::Context` during `ui.with_dark_mode` / `ui.with_accent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemeOverride {
    pub light: Option<bool>,
    pub accent: Option<Color32>,
}

/// Cheaply cloneable resolved theme snapshot for the active `egui::Context` or local UI scope.
#[derive(Clone, Debug)]
pub struct Theme {
    pub state: Arc<ThemeState>,
    pub preset: Arc<Preset>,
    pub tokens: Tokens,
    pub light: bool,
    pub accent: Color32,
    pub anim_speed: f32,
    pub glass_enabled: bool,
    pub glass_ready: bool,
}

impl Theme {
    #[inline]
    pub fn bg(&self) -> Color32 {
        self.tokens.bg
    }

    #[inline]
    pub fn surface_fill(&self) -> Color32 {
        self.tokens.surface_fill
    }

    #[inline]
    pub fn menu_fill(&self) -> Color32 {
        self.tokens.menu_fill
    }

    #[inline]
    pub fn menu_fill_solid(&self) -> Color32 {
        self.tokens.menu_fill_solid
    }

    #[inline]
    pub fn dialog_fill(&self) -> Color32 {
        self.tokens.dialog_fill
    }

    #[inline]
    pub fn toast_fill(&self) -> Color32 {
        self.tokens.toast_fill
    }

    #[inline]
    pub fn text(&self) -> Color32 {
        self.tokens.text
    }

    #[inline]
    pub fn text_dim(&self) -> Color32 {
        self.tokens.text_dim
    }

    #[inline]
    pub fn text_faint(&self) -> Color32 {
        self.tokens.text_faint
    }

    #[inline]
    pub fn on_text(&self) -> Color32 {
        self.tokens.on_text
    }

    #[inline]
    pub fn on_fill(&self, fill: Color32) -> Color32 {
        colors::on_fill(fill)
    }

    #[inline]
    pub fn accent(&self) -> Color32 {
        self.tokens.accent
    }

    #[inline]
    pub fn preset(&self) -> &Preset {
        &self.preset
    }

    #[inline]
    pub fn glass(&self, a: f32) -> Color32 {
        self.tokens.glass(a)
    }

    #[inline]
    pub fn glass_panel(&self, a: f32) -> Color32 {
        self.tokens.glass_panel(a)
    }

    #[inline]
    pub fn panel(&self, a: f32) -> Color32 {
        self.tokens.panel(a)
    }

    #[inline]
    pub fn card_radius(&self) -> f32 {
        self.preset.app.card_radius.clamp(0.0, 40.0)
    }

    #[inline]
    pub fn thumb_radius(&self) -> f32 {
        self.preset.app.thumb_radius.clamp(0.0, 20.0)
    }

    #[inline]
    pub fn panel_radius(&self) -> u8 {
        self.preset.app.panel_radius.clamp(0.0, 32.0) as u8
    }

    #[inline]
    pub fn menu_item_radius(&self) -> f32 {
        (self.panel_radius() as f32 - colors::MENU_INSET as f32).max(0.0)
    }

    #[inline]
    pub fn hover_k(&self) -> f32 {
        self.preset.app.hover.clamp(0.0, 2.5)
    }

    #[inline]
    pub fn menu_frame(&self, style: &egui::Style) -> egui::Frame {
        egui::Frame::popup(style).fill(self.tokens.menu_fill)
    }

    #[inline]
    pub fn regular(&self, size: f32) -> FontId {
        typography::weighted_for(Weight::Regular, size, self.preset.app.all_bold)
    }

    #[inline]
    pub fn semibold(&self, size: f32) -> FontId {
        typography::weighted_for(Weight::Semibold, size, self.preset.app.all_bold)
    }

    #[inline]
    pub fn bold(&self, size: f32) -> FontId {
        typography::bold(size)
    }

    #[inline]
    pub fn weighted(&self, weight: Weight, size: f32) -> FontId {
        typography::weighted_for(weight, size, self.preset.app.all_bold)
    }

    #[inline]
    pub fn icon_font(&self, size: f32) -> FontId {
        typography::icon_font(size)
    }
}

fn state_id() -> Id {
    Id::unique("rusty_ui_theme_state")
}

fn overrides_id() -> Id {
    Id::unique("rusty_ui_theme_overrides")
}

fn applied_glass_id() -> Id {
    Id::unique("rusty_ui_theme_applied_glass")
}

/// Returns whether GPU frosted glass blur is active for `ctx` and `state`.
#[inline]
pub(crate) fn glass_ready(ctx: &egui::Context, state: &ThemeState) -> bool {
    state.glass_enabled && crate::effects::blur::pipeline_installed(ctx)
}

/// Re-applies theme tokens and visuals when [`crate::effects::blur::install_glass`] or
/// [`crate::effects::blur::destroy_glass`] changes `ctx`'s OpenGL blur availability.
#[cfg(feature = "glow")]
pub(crate) fn refresh_glass_state(ctx: &egui::Context) {
    if let Some(state) = ctx.data(|d| d.get_temp::<Arc<ThemeState>>(state_id())) {
        apply_state_to_context(ctx, &state);
    }
}

pub(crate) fn context_motion_params(ctx: &egui::Context) -> (f32, f32, bool) {
    let maybe_state = ctx.data(|d| d.get_temp::<Arc<ThemeState>>(state_id()));
    match maybe_state {
        Some(s) => (
            animations::sanitize_anim_speed(s.anim_speed),
            animations::fade_factor(&s.preset),
            s.preset.app.controls.spring,
        ),
        None => (1.0, 1.0, false),
    }
}

fn read_state_and_overrides(ctx: &egui::Context) -> (Arc<ThemeState>, Vec<ThemeOverride>) {
    let (maybe_state, overrides) = ctx.data(|d| {
        (
            d.get_temp::<Arc<ThemeState>>(state_id()),
            d.get_temp::<Vec<ThemeOverride>>(overrides_id())
                .unwrap_or_default(),
        )
    });
    let state = maybe_state.unwrap_or_else(|| {
        let mut s = ThemeState::default();
        s.resolve(ctx, None);
        Arc::new(s)
    });
    (state, overrides)
}

fn resolve_theme(ctx: &egui::Context) -> Theme {
    let (state, overrides) = read_state_and_overrides(ctx);
    let mut light = state
        .file_theme
        .and_then(|ft| ft.light())
        .unwrap_or_else(|| state.appearance.is_light(ctx));
    let mut accent = state.accent;
    for ov in &overrides {
        if let Some(l) = ov.light {
            light = l;
        }
        if let Some(a) = ov.accent {
            accent = a;
        }
    }
    let ready = state.glass_enabled && glass_ready(ctx, &state);
    let tokens = Tokens::resolve(
        &state.preset,
        light,
        accent,
        state.file_theme.as_ref(),
        ready,
    );
    Theme {
        preset: state.preset.clone(),
        accent: tokens.accent,
        tokens,
        light,
        anim_speed: state.anim_speed,
        glass_enabled: state.glass_enabled,
        glass_ready: ready,
        state,
    }
}

/// Builds `egui::Visuals` matching the given [`Preset`] and resolved [`Tokens`].
pub fn build_visuals(p: &Preset, tokens: &Tokens) -> egui::Visuals {
    let mut v = if tokens.light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = tokens.bg;
    v.window_fill = tokens.surface_fill;
    v.extreme_bg_color = tokens.glass(0.08);
    v.override_text_color = Some(tokens.text);
    v.selection.bg_fill = colors::with_alpha(tokens.accent, if tokens.light { 0.3 } else { 0.5 });
    v.hyperlink_color = tokens.text;
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let pr = egui::CornerRadius::same(p.app.panel_radius.clamp(0.0, 32.0) as u8);
    v.window_corner_radius = pr;
    v.menu_corner_radius = p
        .app
        .menu_radius
        .map_or(pr, |r| egui::CornerRadius::same(r.clamp(0.0, 32.0) as u8));
    v.window_stroke = egui::Stroke::new(
        1.0,
        if p.app.menu_border > 0.0 {
            colors::with_alpha(
                if tokens.light {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                },
                p.app.menu_border,
            )
        } else {
            tokens.glass(0.08)
        },
    );
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: colors::shade(if tokens.light { 0.16 } else { 0.5 }),
    };
    if let Some([y, blur, a]) = p.app.menu_look.shadow {
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, y as i8],
            blur: blur.clamp(0.0, 255.0) as u8,
            spread: 0,
            color: colors::shade(a),
        };
    }

    let r = egui::CornerRadius::same(p.chrome.radius.clamp(2.0, 28.0) as u8);
    for (w, fill) in [
        (&mut v.widgets.inactive, tokens.glass(0.08)),
        (&mut v.widgets.hovered, tokens.glass(0.14)),
        (&mut v.widgets.active, tokens.glass(0.2)),
        (&mut v.widgets.open, tokens.glass(0.14)),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = egui::Stroke::NONE;
        w.corner_radius = r;
        w.fg_stroke.color = tokens.text;
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, tokens.glass(0.08));

    if let Some(c) = presets::hex(&p.app.scrollbar_color).filter(|_| !tokens.light) {
        v.widgets.inactive.fg_stroke.color = c;
        v.widgets.hovered.fg_stroke.color = c;
        v.widgets.active.fg_stroke.color = c;
    }
    if let Some(i) = p.app.input {
        v.extreme_bg_color = tokens.glass(i.fill);
        v.text_edit_bg_color = Some(tokens.glass(i.fill));
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(i.radius.clamp(0.0, 28.0) as u8);
        if i.focus_px > 0.0 {
            v.selection.stroke = egui::Stroke::new(
                i.focus_px,
                i.focus_white
                    .filter(|_| !tokens.light)
                    .map_or(tokens.accent, |a| colors::with_alpha(Color32::WHITE, a)),
            );
        }
    }
    v
}

fn apply_state_to_context(ctx: &egui::Context, state: &ThemeState) {
    typography::install_fonts_for(
        ctx,
        &state.preset.app.font,
        &state.font_choice,
        state.preset.app.all_bold,
        &[],
    );

    let ready = state.glass_enabled && glass_ready(ctx, state);
    ctx.data_mut(|d| d.insert_temp(applied_glass_id(), ready));
    let tokens = Tokens::resolve(
        &state.preset,
        state.light,
        state.accent,
        state.file_theme.as_ref(),
        ready,
    );
    let all_bold = state.preset.app.all_bold;
    let fade = animations::fade_factor(&state.preset);
    let visuals = build_visuals(&state.preset, &tokens);

    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.sync_window_theme = false);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.menu_margin = egui::Margin::same(colors::MENU_INSET);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.fade.strength = 0.0;
        s.spacing.scroll.kinetic.rubber_band = cfg!(target_os = "macos");
        if state.preset.app.hide_scrollbars {
            let bar = &mut s.spacing.scroll;
            (
                bar.dormant_handle_opacity,
                bar.active_handle_opacity,
                bar.interact_handle_opacity,
            ) = (0.0, 0.0, 0.0);
            (
                bar.dormant_background_opacity,
                bar.active_background_opacity,
                bar.interact_background_opacity,
            ) = (0.0, 0.0, 0.0);
        }
        if let Some([w, a]) = state.preset.app.scrollbar {
            let bar = &mut s.spacing.scroll;
            bar.bar_width = w;
            (
                bar.dormant_handle_opacity,
                bar.active_handle_opacity,
                bar.interact_handle_opacity,
            ) = (a * 0.6, a, (a * 2.0).min(1.0));
        }

        s.text_styles.insert(
            egui::TextStyle::Body,
            typography::weighted_for(Weight::Regular, 14.0, all_bold),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            typography::weighted_for(Weight::Semibold, 14.0, all_bold),
        );
        s.text_styles
            .insert(egui::TextStyle::Heading, typography::bold(22.0));
        s.text_styles.insert(
            egui::TextStyle::Small,
            typography::weighted_for(Weight::Regular, 12.0, all_bold),
        );
        s.visuals = visuals;
        s.interaction.selectable_labels = false;
        animations::apply_egui_timings(s, state.anim_speed, fade);
    });
}

#[derive(Default)]
struct ThemeSyncPlugin {
    last_font_epoch: u32,
}

impl egui::plugin::Plugin for ThemeSyncPlugin {
    fn debug_name(&self) -> &'static str {
        "rusty-ui-theme-sync"
    }

    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (maybe_state, prev_glass) = ctx.data(|d| {
            (
                d.get_temp::<Arc<ThemeState>>(state_id()),
                d.get_temp::<bool>(applied_glass_id()),
            )
        });
        let Some(state) = maybe_state else {
            return;
        };

        let mut probe = (*state).clone();
        probe.resolve(&ctx, Some(&state));

        let ready = probe.glass_enabled && glass_ready(&ctx, &probe);
        let font_epoch = typography::font_scan_epoch();

        let state_changed = probe.light != state.light || probe.accent != state.accent;
        let glass_changed = prev_glass != Some(ready);
        let fonts_ready = font_epoch != self.last_font_epoch;
        self.last_font_epoch = font_epoch;

        if state_changed || glass_changed || fonts_ready {
            if fonts_ready {
                typography::clear_installed_fonts_cache(&ctx);
            }
            let arc = Arc::new(probe);
            ctx.data_mut(|d| d.insert_temp(state_id(), arc.clone()));
            apply_state_to_context(&ctx, &arc);
            ui.style_mut().visuals = ctx.global_style().visuals.clone();
        }
    }
}

/// Initializes bundled fonts, default [`ThemeState`], spacing, scroll physics, and visuals on `ctx`.
pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(ThemeSyncPlugin {
        last_font_epoch: typography::font_scan_epoch(),
    });
    let existing = ctx.data(|d| d.get_temp::<Arc<ThemeState>>(state_id()));
    let state = match existing {
        Some(s) => {
            let mut updated = (*s).clone();
            updated.resolve(ctx, Some(&s));
            Arc::new(updated)
        }
        None => {
            let mut fresh = ThemeState::default();
            fresh.resolve(ctx, None);
            Arc::new(fresh)
        }
    };
    ctx.data_mut(|d| d.insert_temp(state_id(), state.clone()));
    apply_state_to_context(ctx, &state);
}

/// Notifies the window manager when `light` changes (used on Linux X11 titlebars without pinning macOS `System` mode).
pub fn sync_window_theme(ctx: &egui::Context, light: bool) {
    let id = Id::unique("rusty-ui-window-theme-light");
    if ctx.data(|d| d.get_temp::<bool>(id)) != Some(light) {
        ctx.data_mut(|d| d.insert_temp(id, light));
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if light {
            egui::SystemTheme::Light
        } else {
            egui::SystemTheme::Dark
        }));
    }
}

/// Extension methods on [`egui::Context`] for reading and mutating context-scoped themes.
pub trait ThemeContextExt {
    /// Returns the resolved [`Theme`] for this context (including any active [`ThemeUiExt`] scope overrides).
    fn ui_theme(&self) -> Theme;
    /// Returns the resolved semantic [`Tokens`] for this context.
    fn tokens(&self) -> Tokens;
    /// Returns the active [`Preset`] for this context.
    fn preset(&self) -> Arc<Preset>;
    /// Returns the underlying [`ThemeState`] snapshot stored in this context.
    fn theme_state(&self) -> Arc<ThemeState>;
    /// Mutates [`ThemeState`] in place, re-resolving tokens, fonts, timings, and `egui::Visuals`.
    fn update_theme(&self, f: impl FnOnce(&mut ThemeState));
    /// Switches the active preset by `id` (searching `custom_presets` then built-in presets).
    fn set_preset(&self, id: &str);
}

impl ThemeContextExt for egui::Context {
    fn ui_theme(&self) -> Theme {
        resolve_theme(self)
    }

    fn tokens(&self) -> Tokens {
        resolve_theme(self).tokens
    }

    fn preset(&self) -> Arc<Preset> {
        read_state_and_overrides(self).0.preset.clone()
    }

    fn theme_state(&self) -> Arc<ThemeState> {
        read_state_and_overrides(self).0
    }

    fn update_theme(&self, f: impl FnOnce(&mut ThemeState)) {
        self.add_plugin(ThemeSyncPlugin {
            last_font_epoch: typography::font_scan_epoch(),
        });
        let before = read_state_and_overrides(self).0;
        let mut next = (*before).clone();
        f(&mut next);
        next.resolve(self, Some(&before));
        let arc = Arc::new(next);
        self.data_mut(|d| d.insert_temp(state_id(), arc.clone()));
        apply_state_to_context(self, &arc);
    }

    fn set_preset(&self, id: &str) {
        self.update_theme(|t| {
            t.preset = t.find_preset(id);
        });
    }
}

struct ScopeGuard {
    ctx: egui::Context,
    prev_ctx_visuals: egui::Visuals,
    prev_state: Arc<ThemeState>,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        self.ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<ThemeOverride>>(overrides_id())
                .pop();
        });
        let current_state = self.ctx.theme_state();
        if Arc::ptr_eq(&self.prev_state, &current_state) {
            let prev = std::mem::take(&mut self.prev_ctx_visuals);
            self.ctx.global_style_mut(|s| s.visuals = prev);
        } else {
            let resolved = resolve_theme(&self.ctx);
            let visuals = build_visuals(&resolved.preset, &resolved.tokens);
            self.ctx.global_style_mut(|s| s.visuals = visuals);
        }
    }
}

fn with_override<R>(
    ui: &mut egui::Ui,
    ov: ThemeOverride,
    f: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let prev_ui_visuals = ui.style().visuals.clone();
    let prev_ctx_visuals = ctx.global_style().visuals.clone();
    let prev_state = ctx.theme_state();

    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<ThemeOverride>>(overrides_id())
            .push(ov);
    });
    let guard = ScopeGuard {
        ctx: ctx.clone(),
        prev_ctx_visuals,
        prev_state: prev_state.clone(),
    };

    let scoped = resolve_theme(&ctx);
    let scoped_visuals = build_visuals(&scoped.preset, &scoped.tokens);
    ctx.global_style_mut(|s| s.visuals = scoped_visuals.clone());
    ui.style_mut().visuals = scoped_visuals;

    let out = f(ui);
    drop(guard);
    let current_state = ui.ctx().theme_state();
    if Arc::ptr_eq(&prev_state, &current_state) {
        ui.style_mut().visuals = prev_ui_visuals;
    } else {
        ui.style_mut().visuals = ui.ctx().global_style().visuals.clone();
    }
    out
}

/// Extension methods on [`egui::Ui`] for reading resolved theme tokens and running scoped overrides.
pub trait ThemeUiExt {
    /// Returns the resolved [`Theme`] for this UI scope.
    fn theme(&self) -> Theme;
    /// Returns the resolved semantic [`Tokens`] for this UI scope.
    fn tokens(&self) -> Tokens;
    /// Returns the active [`Preset`] for this UI scope.
    fn preset(&self) -> Arc<Preset>;
    /// Runs `f` with dark-mode tokens and `egui::Visuals`, restoring the outer mode on exit.
    fn with_dark_mode<R>(&mut self, f: impl FnOnce(&mut egui::Ui) -> R) -> R;
    /// Runs `f` with light-mode tokens and `egui::Visuals`, restoring the outer mode on exit.
    fn with_light_mode<R>(&mut self, f: impl FnOnce(&mut egui::Ui) -> R) -> R;
    /// Runs `f` with a custom `accent` color, restoring the outer accent and `egui::Visuals` on exit.
    fn with_accent<R>(&mut self, accent: Color32, f: impl FnOnce(&mut egui::Ui) -> R) -> R;
    /// Runs `f` with an arbitrary [`ThemeOverride`], restoring the outer scope on exit.
    fn with_theme_override<R>(
        &mut self,
        ov: ThemeOverride,
        f: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R;
}

impl ThemeUiExt for egui::Ui {
    fn theme(&self) -> Theme {
        self.ctx().ui_theme()
    }

    fn tokens(&self) -> Tokens {
        self.ctx().tokens()
    }

    fn preset(&self) -> Arc<Preset> {
        self.ctx().preset()
    }

    fn with_dark_mode<R>(&mut self, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
        with_override(
            self,
            ThemeOverride {
                light: Some(false),
                accent: None,
            },
            f,
        )
    }

    fn with_light_mode<R>(&mut self, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
        with_override(
            self,
            ThemeOverride {
                light: Some(true),
                accent: None,
            },
            f,
        )
    }

    fn with_accent<R>(&mut self, accent: Color32, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
        with_override(
            self,
            ThemeOverride {
                light: None,
                accent: Some(accent),
            },
            f,
        )
    }

    fn with_theme_override<R>(
        &mut self,
        ov: ThemeOverride,
        f: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        with_override(self, ov, f)
    }
}

// ------------------------------------------------------------------ OS system appearance helpers

#[cfg(all(windows, feature = "os-backdrop"))]
fn system_light() -> Option<bool> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static MODE: Mutex<Option<(Instant, Option<bool>)>> = Mutex::new(None);
    let mut cached = MODE.lock().unwrap_or_else(|e| e.into_inner());
    match *cached {
        Some((at, m)) if at.elapsed() < Duration::from_secs(2) => m,
        _ => {
            let m = read_windows_light();
            *cached = Some((Instant::now(), m));
            m
        }
    }
}

#[cfg(all(windows, feature = "os-backdrop"))]
fn read_windows_light() -> Option<bool> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut v = 0u32;
    let mut size = 4u32;
    // SAFETY: `v` is a 4-byte DWORD matching `size = 4`, and the registry path/key are static wide strings.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut size),
        )
        .is_ok()
        .then_some(v != 0)
    }
}

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
mod portal {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use dbus::arg::{RefArg, Variant};

    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const APPEARANCE: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");

    static PORTAL_LIGHT: Mutex<Option<bool>> = Mutex::new(None);

    pub(super) fn system_light() -> Option<bool> {
        *PORTAL_LIGHT.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn scheme(color_scheme: Option<u64>, gnome: bool) -> Option<bool> {
        match color_scheme {
            Some(1) => Some(false),
            Some(2) => Some(true),
            Some(0) if gnome => Some(true),
            _ => None,
        }
    }

    pub(super) fn variant_number(a: &dyn RefArg) -> Option<u64> {
        a.as_u64()
            .or_else(|| a.as_iter()?.next().and_then(variant_number))
    }

    fn portal_color_scheme(portal: &dbus::blocking::Proxy<&dbus::blocking::Connection>) -> Option<u64> {
        let (v,): (Variant<Box<dyn RefArg>>,) = portal
            .method_call(SETTINGS, "ReadOne", APPEARANCE)
            .or_else(|_| portal.method_call(SETTINGS, "Read", APPEARANCE))
            .ok()?;
        variant_number(&v)
    }

    /// Listens to `org.freedesktop.portal.Settings` `color-scheme` changes on Linux desktops.
    pub fn follow_system_scheme(wake: impl Fn() + Copy + Send + 'static) {
        let gnome = std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("GNOME")));
        let set = move |v: Option<u64>| {
            let next = scheme(v, gnome);
            let mut guard = PORTAL_LIGHT.lock().unwrap_or_else(|e| e.into_inner());
            if *guard != next {
                *guard = next;
                drop(guard);
                wake();
            }
        };
        let (asked, answer) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("rusty-ui-color-scheme".into())
            .spawn(move || {
                let Ok(bus) = dbus::blocking::Connection::new_session() else {
                    return;
                };
                let portal = bus.with_proxy(
                    "org.freedesktop.portal.Desktop",
                    "/org/freedesktop/portal/desktop",
                    Duration::from_secs(2),
                );
                let rule = dbus::message::MatchRule::new_signal(SETTINGS, "SettingChanged")
                    .with_path("/org/freedesktop/portal/desktop");
                let heard = bus
                    .add_match(
                        rule,
                        move |(ns, key, v): (String, String, Variant<Box<dyn RefArg>>), _, _| {
                            if (ns.as_str(), key.as_str()) == APPEARANCE {
                                set(variant_number(&v));
                            }
                            true
                        },
                    )
                    .is_ok();
                let first = portal_color_scheme(&portal);
                set(first);
                let _ = asked.send(());
                if first.is_none() {
                    return;
                }
                let every = Duration::from_secs(if heard { 30 } else { 2 });
                let mut read = Instant::now();
                loop {
                    match every.checked_sub(read.elapsed()) {
                        Some(left) => {
                            if bus.process(left).is_err() {
                                return;
                            }
                        }
                        None => {
                            if let Some(v) = portal_color_scheme(&portal) {
                                set(Some(v));
                            }
                            read = Instant::now();
                        }
                    }
                }
            });
        if spawned.is_ok() {
            let _ = answer.recv_timeout(Duration::from_millis(250));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn portal_color_scheme_reads_nested_variants_and_gnome_default() {
            let once: Box<dyn RefArg> = Box::new(2u32);
            let twice: Box<dyn RefArg> = Box::new(Variant(Box::new(1u32) as Box<dyn RefArg>));
            assert_eq!(variant_number(&Variant(once)), Some(2));
            assert_eq!(variant_number(&Variant(twice)), Some(1));
            assert_eq!(
                variant_number(&Variant(Box::new("dark".to_owned()) as Box<dyn RefArg>)),
                None
            );
            assert_eq!(scheme(Some(1), true), Some(false));
            assert_eq!(scheme(Some(2), false), Some(true));
            assert_eq!(scheme(Some(0), true), Some(true));
            assert_eq!(scheme(Some(0), false), None);
        }
    }
}

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub use portal::follow_system_scheme;

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
fn system_light() -> Option<bool> {
    portal::system_light()
}

#[cfg(not(any(
    all(windows, feature = "os-backdrop"),
    all(target_os = "linux", feature = "linux-portal")
)))]
fn system_light() -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contexts_isolate_themes_and_restore_scoped_overrides() {
        let ctx_a = egui::Context::default();
        let ctx_b = egui::Context::default();
        install(&ctx_a);
        install(&ctx_b);
        ctx_a.update_theme(|t| {
            t.appearance = Appearance::Light;
            t.preset = presets::get_builtin("minimal-ink");
        });
        ctx_b.update_theme(|t| {
            t.appearance = Appearance::Dark;
            t.preset = presets::get_builtin("liquid-glass");
        });

        assert!(ctx_a.ui_theme().tokens.light);
        assert!(!ctx_b.ui_theme().tokens.light);
        assert_eq!(ctx_a.ui_theme().preset.id, "minimal-ink");
        assert_eq!(ctx_b.ui_theme().preset.id, "liquid-glass");

        let custom_pink = Color32::from_rgb(255, 64, 160);
        let outer_accent = ctx_a.tokens().accent;
        let base_dark_accent = ctx_a.theme_state().accent;

        ctx_a
            .run_ui(egui::RawInput::default(), |ui| {
                assert!(ui.tokens().light);
                assert!(!ui.visuals().dark_mode);
                assert_eq!(ui.tokens().accent, outer_accent);

                let inner_light = ui.with_dark_mode(|ui| {
                    assert!(!ui.tokens().light);
                    assert!(ui.visuals().dark_mode);
                    assert_eq!(ui.tokens().accent, base_dark_accent);

                    ui.with_accent(custom_pink, |ui| {
                        assert!(!ui.tokens().light, "nested accent scope keeps dark override");
                        assert_eq!(ui.tokens().accent, custom_pink);
                    });

                    assert_eq!(
                        ui.tokens().accent,
                        base_dark_accent,
                        "dark scope accent restored after nested with_accent"
                    );
                    ui.tokens().light
                });
                assert!(!inner_light);
                assert!(
                    ui.tokens().light,
                    "outer light mode must be restored after with_dark_mode"
                );
                assert_eq!(
                    ui.tokens().accent,
                    outer_accent,
                    "outer light-deepened accent restored after with_dark_mode"
                );
                assert!(!ui.visuals().dark_mode, "egui visuals must be restored");
            })
            .textures_delta
            .clear();

        // Parallel thread isolation check
        let handle = std::thread::spawn(|| {
            let ctx_thread = egui::Context::default();
            install(&ctx_thread);
            ctx_thread.set_preset("vinyl-studio");
            assert_eq!(ctx_thread.preset().id, "vinyl-studio");
        });
        handle.join().unwrap();
        assert_eq!(ctx_a.preset().id, "minimal-ink");
        assert_eq!(ctx_b.preset().id, "liquid-glass");
    }

    #[test]
    fn file_theme_handles_utf16_bom_and_wcag_contrast_and_unfrosted_alpha() {
        let utf16: Vec<u8> = [0xfeffu16]
            .into_iter()
            .chain("accent = #ffff99\nbackground = #fafafa\n".encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let ft = colors::FileTheme::from_bytes(&utf16).filled();
        assert_eq!(ft.light(), Some(true));

        let utf8_bom = b"\xef\xbb\xbfaccent = #ffff99\nbackground = #fafafa\n";
        assert_eq!(colors::FileTheme::from_bytes(utf8_bom).filled(), ft);

        let pale_accent = ft.accent.unwrap();
        let readable = colors::deepen(pale_accent, ft.background.unwrap(), 3.0);
        assert!(colors::contrast_ratio(readable, ft.background.unwrap()) >= 3.0);

        // Spec §6.2: FileTheme background mode takes precedence over Appearance::Dark,
        // and Tokens::resolve enforces >= 3.0:1 WCAG accent contrast on light surfaces
        // while keeping raw un-deepened accent for dark scopes.
        let ctx_ft = egui::Context::default();
        install(&ctx_ft);
        ctx_ft.update_theme(|t| {
            t.appearance = Appearance::Dark;
            t.file_theme = Some(ft);
            t.accent_source = AccentSource::File;
        });
        assert!(
            ctx_ft.tokens().light,
            "FileTheme light background must override Appearance::Dark"
        );
        assert_eq!(ctx_ft.theme_state().accent, pale_accent);
        assert!(
            colors::contrast_ratio(ctx_ft.tokens().accent, ctx_ft.tokens().bg) >= 3.0,
            "Tokens::accent on light background must meet >= 3.0:1 WCAG contrast"
        );
        ctx_ft
            .run_ui(egui::RawInput::default(), |ui| {
                assert!(ui.tokens().light);
                assert!(colors::contrast_ratio(ui.tokens().accent, ui.tokens().bg) >= 3.0);
                ui.with_dark_mode(|ui| {
                    assert!(!ui.tokens().light);
                    assert_eq!(
                        ui.tokens().accent,
                        pale_accent,
                        "with_dark_mode must restore un-deepened accent"
                    );
                });
                assert!(colors::contrast_ratio(ui.tokens().accent, ui.tokens().bg) >= 3.0);
            })
            .textures_delta
            .clear();

        // Review Focus #5: unfrosted glass clamps translucent menu, dialog, and toast alpha >= 0.85
        let min_a = (0.85 * 255.0_f32).ceil() as u8;
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.update_theme(|t| {
            t.preset = presets::get_builtin("liquid-glass");
            t.glass_enabled = false;
        });
        let tok = ctx.ui_theme().tokens;
        assert!(tok.menu_fill.a() >= min_a);
        assert!(tok.dialog_fill.a() >= min_a);
        assert!(tok.toast_fill.a() >= min_a);
    }

    #[test]
    fn system_appearance_syncs_visuals_and_theme_state_across_raw_input_changes() {
        let ctx = egui::Context::default();
        install(&ctx);
        assert_eq!(ctx.theme_state().appearance, Appearance::System);

        ctx.run_ui(
            egui::RawInput {
                system_theme: Some(egui::Theme::Light),
                ..Default::default()
            },
            |ui| {
                assert!(ui.tokens().light);
                assert!(
                    !ui.visuals().dark_mode,
                    "root ui visuals must switch to light when RawInput::system_theme is Light"
                );
                assert_eq!(ui.visuals().override_text_color, Some(colors::TEXT_LIGHT));
                assert!(ui.ctx().theme_state().light);
            },
        )
        .textures_delta
        .clear();
        assert!(ctx.theme_state().light);
        assert!(!ctx.global_style().visuals.dark_mode);

        ctx.run_ui(
            egui::RawInput {
                system_theme: Some(egui::Theme::Dark),
                ..Default::default()
            },
            |ui| {
                assert!(!ui.tokens().light);
                assert!(
                    ui.visuals().dark_mode,
                    "root ui visuals must switch back to dark when OS switches to Dark"
                );
                assert_eq!(ui.visuals().override_text_color, Some(colors::TEXT));
                assert!(!ui.ctx().theme_state().light);
            },
        )
        .textures_delta
        .clear();
        assert!(!ctx.theme_state().light);
        assert!(ctx.global_style().visuals.dark_mode);
    }

    #[test]
    fn install_does_not_pin_os_window_theme_and_syncs_only_on_change() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let sent = out
            .viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .any(|c| matches!(c, egui::ViewportCommand::SetTheme(_)));
        assert!(!sent);

        let sent_cmds = |light: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                sync_window_theme(ui.ctx(), light);
            });
            out.textures_delta.clear();
            out.viewport_output
                .values()
                .flat_map(|v| &v.commands)
                .filter_map(|c| match c {
                    egui::ViewportCommand::SetTheme(t) => Some(*t),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(sent_cmds(false), [egui::SystemTheme::Dark]);
        assert_eq!(sent_cmds(false), []);
        assert_eq!(sent_cmds(true), [egui::SystemTheme::Light]);
        assert_eq!(sent_cmds(true), []);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn touch_scroll_does_not_overscroll_past_top_when_installed() {
        use egui::{
            Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId,
            TouchPhase, pos2, vec2,
        };
        let pulled_past_top = |styled: bool| -> f32 {
            let ctx = egui::Context::default();
            if styled {
                install(&ctx);
            } else {
                typography::install_fonts(&ctx, "", &[]);
            }
            let (mut time, mut past) = (0.0, 0.0_f32);
            let mut frame = |events: Vec<Event>| {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                    time: Some(time),
                    predicted_dt: 1.0 / 60.0,
                    events,
                    ..Default::default()
                };
                time += 1.0 / 60.0;
                let mut out = ctx.run_ui(raw, |ui| {
                    let area = egui::ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| ui.allocate_space(vec2(700.0, 3000.0)));
                    past = past.max(-area.state.overscroll().y);
                });
                out.textures_delta.clear();
            };
            let mut touch = |phase, p: Pos2| {
                let t = Event::Touch {
                    device_id: TouchDeviceId(1),
                    id: TouchId(1),
                    phase,
                    pos: p,
                    force: None,
                };
                let press = |pressed| Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(match phase {
                    TouchPhase::Start => vec![t, Event::PointerMoved(p), press(true)],
                    TouchPhase::Move => vec![t, Event::PointerMoved(p)],
                    _ => vec![t, press(false), Event::PointerGone],
                });
            };
            touch(TouchPhase::Start, pos2(400.0, 500.0));
            touch(TouchPhase::End, pos2(400.0, 500.0));
            touch(TouchPhase::Start, pos2(400.0, 100.0));
            for s in 1..=10 {
                touch(TouchPhase::Move, pos2(400.0, 100.0 + 30.0 * s as f32));
            }
            past
        };
        assert_eq!(pulled_past_top(true), 0.0);
        assert!(pulled_past_top(false) > 10.0);
    }

    #[test]
    fn theme_mutation_inside_override_scope_survives_scope_exit() {
        let ctx = egui::Context::default();
        install(&ctx);
        assert_eq!(ctx.preset().id, "rusty-ui");

        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.with_dark_mode(|ui| {
                ui.ctx().set_preset("minimal-ink");
                ui.ctx().update_theme(|t| t.appearance = Appearance::Light);
            });
        });
        out.textures_delta.clear();

        assert_eq!(ctx.preset().id, "minimal-ink");
        assert!(ctx.ui_theme().light);
        assert!(!ctx.global_style().visuals.dark_mode);
    }
}
