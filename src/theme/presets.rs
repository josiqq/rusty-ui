// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Declarative theme presets (`assets/presets/<id>.json`).
//!
//! Every preset describes the interface look over clean base defaults: any omitted field
//! keeps its default rather than inheriting from another theme. No component outside this
//! module's test suite may branch on `preset.id`; every visual difference is expressed as
//! declarative data fields here.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use egui::Color32;
use serde::Deserialize;

/// Built-in default preset identifier.
pub const DEFAULT_ID: &str = "rusty-ui";

/// Legacy upstream default preset identifier, aliased to [`DEFAULT_ID`].
pub const LEGACY_DEFAULT_ID: &str = "ytm-rs";

// ------------------------------------------------------------------ background

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BgMode {
    /// Animated domain-warped, blurred cover (`Kawarp` shader).
    Kawarp,
    /// Blurred cover without motion.
    #[default]
    CoverStatic,
    /// Flat dark surface with a soft gradient in the accent color.
    AccentGradient,
    /// Single solid color.
    Solid,
    /// Fullbleed cover behind a scrim.
    CoverFullbleed,
}

/// A secondary unwarped blurred cover layer beneath the main background.
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverLayer {
    pub opacity: f32,
    /// Seconds per scale pulse (`0.0`: none) and swell magnitude.
    pub pulse_secs: f32,
    pub pulse: f32,
    /// Seconds per full rotation (`0.0`: stationary).
    pub rotate_secs: f32,
    /// Optional brightness and saturation overrides for this layer.
    pub brightness: Option<f32>,
    pub saturate: Option<f32>,
}

/// A soft radial color ellipse positioned in normalized viewport coordinates.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overlay {
    pub color: String,
    pub alpha: f32,
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            color: "white".into(),
            alpha: 0.1,
            x: 0.5,
            y: 0.5,
            rx: 0.5,
            ry: 0.5,
        }
    }
}

/// Overrides applied when a video stream drives the backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VideoBackdrop {
    pub saturation: Option<f32>,
    pub dither: Option<f32>,
    pub auto_dim: Option<f32>,
    pub blur_passes: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    pub mode: BgMode,
    pub solid: String,
    /// Light-mode solid color; when empty, derived automatically from `solid`.
    pub solid_light: String,
    /// Shader intensity, saturation, speed, and scale.
    pub intensity: f32,
    pub saturation: f32,
    pub speed: f32,
    pub scale: f32,
    pub np_dim: f32,
    pub page_dim: f32,
    pub reactive: f32,
    /// Audio reactivity multiplier for warp speed (`0.0`: none).
    pub audio_speed: f32,
    /// Scrim darkening over expanded/now-playing views.
    pub scrim: f32,
    pub layer: Option<CoverLayer>,
    /// Linear black alpha gradient `[start_alpha, end_alpha]` replacing flat `scrim`.
    pub scrim_gradient: Option<[f32; 2]>,
    /// Runs left-to-right instead of top-to-bottom.
    pub scrim_across: bool,
    /// Soft colored radial overlays.
    pub overlays: Vec<Overlay>,
    /// Crossfade duration and start delay in seconds when artwork changes.
    pub crossfade_secs: f32,
    pub crossfade_delay: f32,
    /// Minimum audio level required to drive reactive motion.
    pub beat_threshold: f32,
    /// Maximum automatic dimming applied to bright artwork.
    pub auto_dim: f32,
    /// Brightness threshold above which `auto_dim` ramps up.
    pub auto_dim_from: f32,
    /// Dithering noise amplitude to hide gradient banding.
    pub dither: f32,
    /// Box-blur pass count for backdrop textures.
    pub blur_passes: u32,
    /// Whether video frames can drive the backdrop.
    pub video_backdrop: bool,
    /// Normalized `[start, end]` fade range across fullbleed artwork.
    pub fade: [f32; 2],
    /// Contrast multiplier on expanded/now-playing views.
    pub np_contrast: f32,
    /// Whether fullbleed artwork crossfades between tracks.
    pub fullbleed_fade: bool,
    pub video: VideoBackdrop,
    /// Fullscreen-only fullbleed brightness override.
    pub fullscreen_fullbleed: Option<f32>,
}

impl Background {
    /// Whether fullbleed cover mode is active for the given fullscreen state.
    pub fn fullbleed(&self, fullscreen: bool) -> bool {
        self.mode == BgMode::CoverFullbleed || (fullscreen && self.fullscreen_fullbleed.is_some())
    }
}

impl Default for Background {
    fn default() -> Self {
        Self {
            mode: BgMode::CoverStatic,
            solid: "#030303".into(),
            solid_light: String::new(),
            intensity: 1.0,
            saturation: 1.5,
            speed: 1.0,
            scale: 1.2,
            np_dim: 0.25,
            page_dim: 0.5,
            reactive: 1.0,
            audio_speed: 0.0,
            scrim: 0.0,
            layer: None,
            scrim_gradient: None,
            scrim_across: false,
            overlays: Vec::new(),
            crossfade_secs: 1.4,
            crossfade_delay: 0.0,
            beat_threshold: 0.0,
            auto_dim: 0.0,
            auto_dim_from: 0.0,
            dither: 0.006,
            blur_passes: 6,
            video_backdrop: false,
            fade: [0.4, 1.0],
            np_contrast: 1.0,
            fullbleed_fade: false,
            video: VideoBackdrop::default(),
            fullscreen_fullbleed: None,
        }
    }
}

// ------------------------------------------------------------------ typography & alignment

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Regular,
    Semibold,
    #[default]
    Bold,
    /// Weight 500, halfway between `Regular` and `Semibold`.
    Medium,
    /// Weight 250 in `Inter`; falls back to `Regular` on faces without a light instance.
    Light,
    /// Weight 800 where available; falls back to `Bold` on 4-weight bundled faces.
    ExtraBold,
}

impl Weight {
    /// Ordered from lightest to heaviest.
    pub const ALL: [Weight; 6] = [
        Weight::Light,
        Weight::Regular,
        Weight::Medium,
        Weight::Semibold,
        Weight::Bold,
        Weight::ExtraBold,
    ];

    /// Serialized snake_case key used in preset JSON files.
    pub fn key(self) -> &'static str {
        match self {
            Weight::Light => "light",
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Semibold => "semibold",
            Weight::Bold => "bold",
            Weight::ExtraBold => "extra_bold",
        }
    }

    /// Parses a weight from its snake_case preset key.
    pub fn from_key(key: &str) -> Option<Weight> {
        Weight::ALL.into_iter().find(|w| w.key() == key)
    }
}

// ------------------------------------------------------------------ cover and now playing

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Split,
    LyricsOnly,
    CoverHero,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Rounded,
    Circle,
    /// Vinyl record disc that rotates while playing.
    Record,
}

/// Fullscreen overrides for [`CoverStyle`].
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverFullscreen {
    pub radius: Option<f32>,
    pub size_vh: Option<f32>,
    pub max_px: Option<f32>,
    pub no_outline: bool,
    pub width_frac: Option<f32>,
    pub plain_shape: bool,
    pub padding: Option<[f32; 2]>,
    pub enter: Option<[f32; 2]>,
    pub leave: Option<[f32; 2]>,
    pub enter_shift_vh: f32,
    pub leave_shift_vh: f32,
    pub settle_fade: f32,
    pub shadow: Option<f32>,
    pub brightness: Option<f32>,
    pub corner_layout: bool,
    pub side: Option<Side>,
    pub layout: Option<Layout>,
    pub radius_pct: Option<f32>,
    pub top_only: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CoverStyle {
    pub layout: Layout,
    pub side: Side,
    pub shape: Shape,
    pub radius: f32,
    pub radius_pct: Option<f32>,
    pub spin_secs: f32,
    pub spin_when_paused: bool,
    pub record_details: bool,
    pub brightness: f32,
    pub size: f32,
    pub size_vh: Option<f32>,
    pub max_px: Option<f32>,
    pub offset_vh: [f32; 2],
    pub shadow: f32,
    pub shadow_blur: f32,
    pub shadow_offset: f32,
    /// `[px, white_alpha]`.
    pub outline: [f32; 2],
    pub opacity: f32,
    pub max_frac: Option<f32>,
    pub shadow2: Option<[f32; 3]>,
    pub shadow3: Option<[f32; 3]>,
    pub shadow4: Option<[f32; 3]>,
    pub shadow5: Option<[f32; 3]>,
    pub open_slide: f32,
    pub open_fade: bool,
    pub overlay_gradient: Option<[f32; 2]>,
    pub fullscreen: Option<CoverFullscreen>,
    pub open_scale: f32,
    pub open_secs: f32,
    pub size_steps: Vec<[f32; 2]>,
    pub top_only: bool,
    pub padding: [f32; 2],
    pub disc_slide_secs: f32,
    pub hover_dim: f32,
}

impl CoverStyle {
    /// Effective layout, accounting for fullscreen overrides.
    pub fn layout_in(&self, fullscreen: bool) -> Layout {
        self.fullscreen
            .filter(|_| fullscreen)
            .and_then(|f| f.layout)
            .unwrap_or(self.layout)
    }
}

impl Default for CoverStyle {
    fn default() -> Self {
        Self {
            layout: Layout::Split,
            side: Side::Left,
            shape: Shape::Rounded,
            radius: 3.0,
            radius_pct: None,
            spin_secs: 60.0,
            spin_when_paused: false,
            record_details: false,
            brightness: 1.0,
            size: 1.0,
            size_vh: None,
            max_px: None,
            offset_vh: [0.0, 0.0],
            shadow: 0.0,
            shadow_blur: 60.0,
            shadow_offset: 0.0,
            outline: [0.0, 0.0],
            opacity: 1.0,
            max_frac: None,
            shadow2: None,
            shadow3: None,
            shadow4: None,
            shadow5: None,
            open_slide: 0.0,
            open_fade: false,
            overlay_gradient: None,
            fullscreen: None,
            open_scale: 1.0,
            open_secs: 0.6,
            size_steps: Vec::new(),
            top_only: false,
            padding: [0.0, 0.0],
            disc_slide_secs: 0.0,
            hover_dim: 0.28,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NoLyrics {
    pub rem: f32,
    pub icon: bool,
    pub center_after: f32,
    pub stays: bool,
}

impl Default for NoLyrics {
    fn default() -> Self {
        Self {
            rem: 1.4,
            icon: false,
            center_after: -1.0,
            stays: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SwitchLook {
    pub back: Option<f32>,
    pub selected: Option<f32>,
    pub radius: Option<f32>,
    pub stroke: f32,
    pub back_black: bool,
    pub shadow: Option<[f32; 3]>,
    pub at_corner: bool,
    pub at_right: bool,
    pub plain: bool,
    pub y_offset_full: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TitleCard {
    pub fill: f32,
    pub stroke: f32,
    pub radius: f32,
    pub dashed: bool,
    pub shadow: Option<[f32; 3]>,
    pub attached: bool,
    pub pad: f32,
}

/// Expanded/now-playing title block and surrounding cover presentation.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NowPlayingStyle {
    pub title_align: Align,
    pub title_px: f32,
    pub artist_px: f32,
    pub title_lyric_font: bool,
    pub show_title: bool,
    pub info_card: bool,
    pub info_card_text_only: bool,
    pub show_video_switch: bool,
    pub video_radius: Option<f32>,
    pub switch: SwitchLook,
    pub title_alpha: f32,
    pub artist_alpha: f32,
    pub title_weight: Weight,
    pub artist_weight: Weight,
    pub title_card: Option<TitleCard>,
    pub info_card_look: [f32; 2],
    pub panel_frac: Option<[f32; 2]>,
    pub cover_controls: bool,
    pub video_lyrics: bool,
    pub video_max_frac: Option<f32>,
    pub no_lyrics_text: String,
    pub no_lyrics: NoLyrics,
    pub video_panel_frac: Option<[f32; 2]>,
    pub video_pill: bool,
    pub title_max_px: Option<f32>,
    pub title_shadow: Option<[f32; 2]>,
    pub cover_buttons: [f32; 3],
    pub fullscreen_cover_buttons: Option<[f32; 3]>,
    pub fullscreen_panel_frac: Option<f32>,
    pub fullscreen_padding: Option<[f32; 2]>,
    pub header_autohide: bool,
    pub cover_play_px: f32,
    pub cover_play_bare: bool,
    pub cover_progress: bool,
    pub fullscreen_progress_px: f32,
    pub title_edge_fade: f32,
    pub info_card_top: bool,
    pub info_card_margin: f32,
    pub info_card_weights: Option<[Weight; 2]>,
    pub fullscreen_title_weight: Option<Weight>,
    pub fullscreen_panel_inset: Option<[f32; 2]>,
    pub fullscreen_progress_radius: f32,
    pub cover_play_hover: f32,
    pub info_card_fullscreen_only: bool,
    pub fullscreen_show_title: Option<bool>,
    pub fullscreen_text_px: Option<[f32; 2]>,
    pub fullscreen_title_card: Option<TitleCard>,
}

impl NowPlayingStyle {
    pub fn shows_title(&self, fullscreen: bool) -> bool {
        self.fullscreen_show_title
            .filter(|_| fullscreen)
            .unwrap_or(self.show_title)
    }

    pub fn shows_info_card(&self, fullscreen: bool) -> bool {
        self.info_card && (fullscreen || !self.info_card_fullscreen_only)
    }
}

impl Default for NowPlayingStyle {
    fn default() -> Self {
        Self {
            title_align: Align::Center,
            title_px: 24.0,
            artist_px: 16.0,
            title_lyric_font: false,
            show_title: true,
            info_card: false,
            info_card_text_only: false,
            show_video_switch: true,
            video_radius: None,
            switch: SwitchLook::default(),
            title_alpha: 1.0,
            artist_alpha: 1.0,
            title_weight: Weight::Bold,
            artist_weight: Weight::Regular,
            title_card: None,
            info_card_look: [0.45, 14.0],
            panel_frac: None,
            cover_controls: false,
            video_lyrics: false,
            video_max_frac: None,
            no_lyrics_text: String::new(),
            no_lyrics: NoLyrics::default(),
            video_panel_frac: None,
            video_pill: false,
            title_max_px: None,
            title_shadow: None,
            cover_buttons: [44.0, 0.5, 1.0],
            fullscreen_cover_buttons: None,
            fullscreen_panel_frac: None,
            fullscreen_padding: None,
            header_autohide: false,
            cover_play_px: 76.0,
            cover_play_bare: false,
            cover_progress: false,
            fullscreen_progress_px: 0.0,
            title_edge_fade: 0.0,
            info_card_top: false,
            info_card_margin: 0.0,
            info_card_weights: None,
            fullscreen_title_weight: None,
            fullscreen_panel_inset: None,
            fullscreen_progress_radius: 0.0,
            cover_play_hover: 1.0,
            info_card_fullscreen_only: false,
            fullscreen_show_title: None,
            fullscreen_text_px: None,
            fullscreen_title_card: None,
        }
    }
}

// ------------------------------------------------------------------ player bar

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerBar {
    #[default]
    Docked,
    Floating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressAt {
    /// Along the bar's top edge.
    #[default]
    Top,
    /// Along the bar's bottom edge.
    Bottom,
    /// Centered above the transport controls.
    AboveTransport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayButton {
    /// High-contrast disc with inverted glyph.
    #[default]
    Disc,
    /// Bare glyph without a backing disc.
    Bare,
    /// Translucent 10% fill with a subtle outline.
    Ghost,
    /// Filled with the active accent color.
    Accent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeAt {
    /// Beside the volume and right-side controls.
    #[default]
    Right,
    /// Under the transport controls.
    UnderTransport,
    /// Above the progress line when `progress_at` is `above_transport`.
    AboveProgress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarLayout {
    /// Track metadata on the left, transport centered.
    #[default]
    SongLeft,
    /// Transport on the left, track metadata centered.
    SongMiddle,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Chrome {
    pub glass: f32,
    pub radius: f32,
    pub player_bar: PlayerBar,
    pub bar_height: f32,
    /// Corner radius of a floating bar (full pill when at least half `bar_height`).
    pub bar_radius: f32,
    /// Base color under `app.bar_alpha`; empty uses dark/light neutral surface.
    pub bar_color: String,
    /// `[sides, bottom]` inset for floating bars.
    pub bar_margin: [f32; 2],
    /// Maximum width in points for floating bars.
    pub bar_max_px: Option<f32>,
    pub progress_at: ProgressAt,
    pub progress_px: f32,
    /// `"accent"`, `"white"`, or `"#rrggbb"`.
    pub progress_color: String,
    pub progress_radius: f32,
    /// Show seek knob on hover.
    pub progress_thumb: bool,
    pub play_button: PlayButton,
    pub hide_volume: bool,
    /// Seconds per rotation for a vinyl disc peeking behind the bar thumbnail.
    pub disc_secs: Option<f32>,
    /// Seconds per rotation when the bar thumbnail itself spins as a disc.
    pub thumb_disc_secs: Option<f32>,
    pub thumb_px: Option<f32>,
    pub thumb_radius: Option<f32>,
    pub bar_title_px: f32,
    pub bar_title_weight: Weight,
    pub bar_byline_px: f32,
    pub bar_byline_alpha: f32,
    /// `[px_down, blur, alpha]`.
    pub bar_shadow: Option<[f32; 3]>,
    pub bar_border_alpha: Option<f32>,
    pub icon_scale: f32,
    pub icon_alpha: f32,
    pub progress_alpha: f32,
    pub progress_track: f32,
    /// Multi-stop gradient color names along the filled progress bar.
    pub progress_gradient: Vec<String>,
    pub time_weight: Weight,
    pub time_alpha: f32,
    pub bar_layout: BarLayout,
    pub bar_np_alpha: Option<f32>,
    pub bar_cover_alpha: f32,
    pub volume_on_hover: bool,
    pub byline_marquee: bool,
    pub marquee_fade: f32,
    pub bar_pad: Option<[f32; 2]>,
    pub transport_gap: f32,
    pub transport_scale: f32,
    pub play_scale: f32,
    pub side_alpha: f32,
    pub transport_shift: f32,
    pub track_block: Option<[f32; 2]>,
    pub time_at: TimeAt,
    pub like_on_hover: bool,
    pub like_hover_scale: f32,
    pub progress_inset: f32,
    pub progress_thumb_px: f32,
    pub progress_thumb_dot: bool,
    pub bar_np_border: bool,
    pub bar_np_no_edge: bool,
    pub bar_tint: Vec<String>,
    pub bar_tint_alpha: f32,
    pub bar_edge_color: String,
    pub bar_edge_top: bool,
    pub bar_docked_shadow: Option<[f32; 2]>,
    pub thumb_glow: Option<[f32; 2]>,
    pub thumb_glow_color: String,
    pub tip_fill: String,
    pub tip_text: String,
    pub progress_width_frac: Option<f32>,
    pub progress_thumb_color: String,
    pub progress_thumb_dot_color: String,
    pub progress_thumb_dot_frac: f32,
    pub progress_thumb_pill: Option<[f32; 2]>,
    pub marquee_secs: Option<f32>,
    pub transport_shift_frac: f32,
}

impl Default for Chrome {
    fn default() -> Self {
        Self {
            glass: 1.0,
            radius: 18.0,
            player_bar: PlayerBar::Docked,
            bar_height: 72.0,
            bar_radius: 18.0,
            bar_color: String::new(),
            bar_margin: [14.0, 14.0],
            bar_max_px: None,
            progress_at: ProgressAt::Top,
            progress_px: 3.0,
            progress_color: "accent".into(),
            progress_radius: 0.0,
            progress_thumb: true,
            play_button: PlayButton::Disc,
            hide_volume: false,
            disc_secs: None,
            thumb_disc_secs: None,
            thumb_px: None,
            thumb_radius: None,
            bar_title_px: 15.0,
            bar_title_weight: Weight::Semibold,
            bar_byline_px: 13.5,
            bar_byline_alpha: 1.0,
            bar_shadow: None,
            bar_border_alpha: None,
            icon_scale: 1.0,
            icon_alpha: 1.0,
            progress_alpha: 1.0,
            progress_track: 0.12,
            progress_gradient: Vec::new(),
            time_weight: Weight::Regular,
            time_alpha: 1.0,
            bar_layout: BarLayout::SongLeft,
            bar_np_alpha: None,
            bar_cover_alpha: 0.0,
            volume_on_hover: false,
            byline_marquee: false,
            marquee_fade: 0.0,
            bar_pad: None,
            transport_gap: 1.0,
            transport_scale: 1.0,
            play_scale: 1.0,
            side_alpha: 1.0,
            transport_shift: 0.0,
            track_block: None,
            time_at: TimeAt::Right,
            like_on_hover: false,
            like_hover_scale: 1.0,
            progress_inset: 0.0,
            progress_thumb_px: 7.0,
            progress_thumb_dot: false,
            bar_np_border: true,
            bar_np_no_edge: false,
            bar_tint: Vec::new(),
            bar_tint_alpha: 0.0,
            bar_edge_color: String::new(),
            bar_edge_top: false,
            bar_docked_shadow: None,
            thumb_glow: None,
            thumb_glow_color: String::new(),
            tip_fill: String::new(),
            tip_text: String::new(),
            progress_width_frac: None,
            progress_thumb_color: String::new(),
            progress_thumb_dot_color: String::new(),
            progress_thumb_dot_frac: 0.4,
            progress_thumb_pill: None,
            marquee_secs: None,
            transport_shift_frac: 0.0,
        }
    }
}

// ------------------------------------------------------------------ application & widget looks

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageBg {
    /// Matches the expanded/now-playing background mode.
    Same,
    /// Blurred cover without motion.
    Static,
    /// Dark surface with a soft gradient in the accent color.
    Accent,
    /// The preset's solid color.
    #[default]
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarStyle {
    Glass,
    #[default]
    Transparent,
    Solid,
    /// Rounded glass panel inset from window edges.
    Floating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavStyle {
    /// Light translucent pill.
    #[default]
    Pill,
    /// Accent-tinted pill and icon.
    Accent,
    /// Accent indicator bar at the leading edge.
    Bar,
    /// No fill; selected item text and icon take the accent color.
    Text,
    /// High-contrast inverted block.
    Inverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChipStyle {
    /// Translucent resting fill; selected uses foreground fill.
    #[default]
    Pill,
    Outline,
    /// Selected chip fills with the accent color.
    Accent,
    /// Selected chip uses translucent accent fill with accent text.
    Tonal,
    /// Translucent 10% fill with a thin outline.
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputLook {
    pub fill: f32,
    pub radius: f32,
    /// Accent ring width in points when focused.
    pub focus_px: f32,
    /// White alpha focus ring override in place of accent.
    pub focus_white: Option<f32>,
}

impl Default for InputLook {
    fn default() -> Self {
        Self {
            fill: 0.08,
            radius: 8.0,
            focus_px: 0.0,
            focus_white: None,
        }
    }
}

/// Keyboard focus indicator ring parameters.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusRing {
    pub color: String,
    pub px: f32,
    /// Dark inner separator line width in points.
    pub inner_px: f32,
}

impl Default for FocusRing {
    fn default() -> Self {
        Self {
            color: "white".into(),
            px: 2.0,
            inner_px: 0.0,
        }
    }
}

/// Dual-Kawase frosted glass parameters per surface: `[blur_px, saturation, contrast]`.
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GlassLook {
    pub top_bar: Option<[f32; 3]>,
    pub bar: Option<[f32; 3]>,
    pub menu: Option<[f32; 3]>,
    pub search_drop: Option<[f32; 3]>,
    pub toast: Option<[f32; 3]>,
    pub dialog: Option<[f32; 3]>,
    pub card_play: Option<[f32; 3]>,
    pub title_card: Option<[f32; 3]>,
    pub tabs: Option<[f32; 3]>,
    pub switch: Option<[f32; 3]>,
    pub resume: Option<[f32; 3]>,
    pub instrumental: Option<[f32; 3]>,
    pub search: Option<[f32; 3]>,
}

/// General interactive control styling and motion.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Controls {
    pub idle_alpha: f32,
    pub ghost_outline: f32,
    pub press_scale: f32,
    pub hover_scale: f32,
    /// Carousel arrow hover transform: `[scale, degrees_turned]`.
    pub arrow_hover: Option<[f32; 2]>,
    pub button_fill: f32,
    pub button_hover: f32,
    pub accent_primary: bool,
    pub hover_border: f32,
    pub press_fill: f32,
    /// `[px_down, blur, alpha]`.
    pub shadow: Option<[f32; 3]>,
    pub press_cards: f32,
    pub press_chips: f32,
    pub press_rows: f32,
    pub play_hover_scale: f32,
    pub focus: Option<FocusRing>,
    /// Slight overshoot spring curve on interactive animations.
    pub spring: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            idle_alpha: 1.0,
            ghost_outline: 0.0,
            press_scale: 0.9,
            hover_scale: 1.0,
            arrow_hover: None,
            button_fill: 0.10,
            button_hover: 0.08,
            accent_primary: false,
            hover_border: 0.0,
            press_fill: 0.0,
            shadow: None,
            press_cards: 1.0,
            press_chips: 1.0,
            press_rows: 1.0,
            play_hover_scale: 1.05,
            focus: None,
            spring: false,
        }
    }
}

/// Sidebar navigation item parameters.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NavItem {
    pub radius: Option<f32>,
    pub height: f32,
    pub hover: f32,
    pub selected: f32,
    pub slide: f32,
    pub rail: bool,
    pub rail_px: f32,
    pub rail_labels: bool,
    pub width: Option<f32>,
    pub press: f32,
    pub hide_divider: bool,
    pub scroll_fill: bool,
    pub side_margin: f32,
    pub playlists_label: String,
    pub playlists_plus: bool,
    pub cover_tint: Option<[f32; 2]>,
    pub selected_fill: String,
    pub bar_px: f32,
    pub rail_height: Option<f32>,
    pub hover_zoom: f32,
}

impl Default for NavItem {
    fn default() -> Self {
        Self {
            radius: None,
            height: 42.0,
            hover: 0.05,
            selected: 0.10,
            slide: 0.0,
            rail: false,
            rail_px: 76.0,
            rail_labels: false,
            width: None,
            press: 0.0,
            hide_divider: false,
            scroll_fill: false,
            side_margin: 0.0,
            playlists_label: String::new(),
            playlists_plus: false,
            cover_tint: None,
            selected_fill: String::new(),
            bar_px: 20.0,
            rail_height: None,
            hover_zoom: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChipLook {
    pub height: f32,
    pub fill: Option<f32>,
    pub hover: Option<f32>,
    pub selected_fill: String,
    pub selected_alpha: f32,
    pub selected_text: String,
    pub weight: Weight,
    pub border: f32,
    pub selected_weight: Option<Weight>,
    /// Joined segmented chip strip: `[outer_radius, inner_radius, gap]`.
    pub segmented: Option<[f32; 3]>,
    pub hover_lift: f32,
    pub text_color: String,
}

impl Default for ChipLook {
    fn default() -> Self {
        Self {
            height: 34.0,
            fill: None,
            hover: None,
            selected_fill: String::new(),
            selected_alpha: 1.0,
            selected_text: String::new(),
            weight: Weight::Semibold,
            border: 0.0,
            selected_weight: None,
            segmented: None,
            hover_lift: 0.0,
            text_color: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardLook {
    pub hover_scale: f32,
    pub shadow: Option<[f32; 3]>,
    pub title_px: f32,
    pub title_weight: Weight,
    pub subtitle_alpha: f32,
    pub image_zoom: f32,
    pub image_dim: f32,
    pub image_outline: f32,
    pub play_px: f32,
    pub play_alpha: f32,
    pub play_hover_accent: bool,
    pub shadow_rest: bool,
    pub lift_px: f32,
    pub play_ring: f32,
    pub play_hover_scale: f32,
    pub menu_hover_accent: bool,
    pub play_center: bool,
    pub play_bare: bool,
    pub play_color: String,
    pub play_glyph_color: String,
    pub play_hover_alpha: Option<f32>,
    pub play_glyph_px: f32,
}

impl Default for CardLook {
    fn default() -> Self {
        Self {
            hover_scale: 1.0,
            shadow: None,
            title_px: 14.5,
            title_weight: Weight::Semibold,
            subtitle_alpha: 1.0,
            image_zoom: 0.06,
            image_dim: 0.28,
            image_outline: 0.0,
            play_px: 44.0,
            play_alpha: 0.62,
            play_hover_accent: false,
            shadow_rest: false,
            lift_px: 0.0,
            play_ring: 0.0,
            play_hover_scale: 1.0,
            menu_hover_accent: false,
            play_center: false,
            play_bare: false,
            play_color: String::new(),
            play_glyph_color: String::new(),
            play_hover_alpha: None,
            play_glyph_px: 10.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RowLook {
    pub height: f32,
    pub thumb_px: f32,
    pub radius: f32,
    pub hover: f32,
    pub current: f32,
    pub current_color: String,
    pub current_bar: f32,
    pub separator: f32,
    pub hover_menu: bool,
    pub menu_dots_across: bool,
    pub hover_scale: f32,
    pub hover_border: f32,
    pub thumb_radius: Option<f32>,
    pub image_zoom: f32,
    pub image_dim: f32,
    pub pad: f32,
    pub byline_alpha: f32,
    pub hover_lift: f32,
}

impl Default for RowLook {
    fn default() -> Self {
        Self {
            height: 56.0,
            thumb_px: 40.0,
            radius: 8.0,
            hover: 0.07,
            current: 0.07,
            current_color: String::new(),
            current_bar: 0.0,
            separator: 0.0,
            hover_menu: false,
            menu_dots_across: false,
            hover_scale: 1.0,
            hover_border: 0.0,
            thumb_radius: None,
            image_zoom: 0.0,
            image_dim: 0.5,
            pad: 10.0,
            byline_alpha: 1.0,
            hover_lift: 0.0,
        }
    }
}

/// Custom SVG path icon definition.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VectorIcon {
    /// `[width, height]` of the SVG viewBox.
    pub view: [f32; 2],
    /// `[x, y]` viewBox origin when non-zero.
    #[serde(default)]
    pub origin: [f32; 2],
    /// SVG path `d` command string.
    pub d: String,
    /// Mirror horizontally.
    #[serde(default)]
    pub flip: bool,
    /// Stroke width in viewBox units (`0.0` fills the path instead).
    #[serde(default)]
    pub stroke: f32,
}

impl Default for VectorIcon {
    fn default() -> Self {
        Self {
            view: [24.0, 24.0],
            origin: [0.0, 0.0],
            d: String::new(),
            flip: false,
            stroke: 0.0,
        }
    }
}

/// Overrides for secondary/queue list rows.
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QueueLook {
    pub thumb_radius: Option<f32>,
    pub radius: Option<f32>,
    pub pad: Option<f32>,
    pub hover_border: Option<f32>,
    pub image_zoom: Option<f32>,
    pub image_dim: Option<f32>,
    pub side_pad: f32,
    pub current_gap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenuLook {
    pub row_px: f32,
    pub hover: f32,
    pub alpha: f32,
    pub icon_right: bool,
    pub shadow: Option<[f32; 3]>,
    pub row_radius: f32,
    pub pop: Option<[f32; 2]>,
    pub item_slide: f32,
    pub separator: f32,
    pub min_px: f32,
    pub row_slide: f32,
    pub dialog_alpha: Option<f32>,
}

impl Default for MenuLook {
    fn default() -> Self {
        Self {
            row_px: 36.0,
            hover: 0.12,
            alpha: 1.0,
            icon_right: false,
            shadow: None,
            row_radius: 7.0,
            pop: None,
            item_slide: 0.0,
            separator: 0.0,
            min_px: 260.0,
            row_slide: 0.0,
            dialog_alpha: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchLook {
    pub height: f32,
    pub max_px: f32,
    pub color: String,
    pub focus_color: String,
    pub focus_ring: f32,
    pub drop_radius: Option<f32>,
    pub accent_icon: bool,
    pub open_color: String,
    pub attached: bool,
    pub underline: bool,
    pub drop_ring: f32,
    pub item_radius: f32,
    pub drop_grow: bool,
    pub drop_alpha: Option<f32>,
}

impl Default for SearchLook {
    fn default() -> Self {
        Self {
            height: 42.0,
            max_px: 560.0,
            color: String::new(),
            focus_color: String::new(),
            focus_ring: 0.0,
            drop_radius: None,
            accent_icon: false,
            open_color: String::new(),
            attached: false,
            underline: false,
            drop_ring: 0.0,
            item_radius: 8.0,
            drop_grow: false,
            drop_alpha: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TopBarLook {
    pub capsule_px: Option<f32>,
    pub capsule: [f32; 2],
    pub band: Option<[f32; 2]>,
    pub band_color: String,
    pub band_on_scroll: bool,
    pub logo_color2: String,
    pub logo_in_bar: bool,
    pub logo_text: String,
    pub logo_color: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToastLook {
    pub color: String,
    pub alpha: f32,
    pub border: [f32; 2],
    pub radius: f32,
    pub secs: f32,
    pub text_color: String,
}

impl Default for ToastLook {
    fn default() -> Self {
        Self {
            color: String::new(),
            alpha: 1.0,
            border: [0.0, 0.0],
            radius: 12.0,
            secs: 4.1,
            text_color: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleLook {
    pub size: Option<[f32; 2]>,
    pub knob: Option<f32>,
    pub outline: bool,
    pub on_outline: bool,
    pub off_outline: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppStyle {
    pub font: String,
    pub page_bg: PageBg,
    pub page_dim: Option<f32>,
    pub sidebar: SidebarStyle,
    pub sidebar_alpha: f32,
    pub sidebar_border: f32,
    pub bar_alpha: f32,
    pub bar_border: bool,
    pub nav: NavStyle,
    pub chip: ChipStyle,
    pub chip_radius: Option<f32>,
    pub card_radius: f32,
    pub card_fill: f32,
    pub card_stroke: f32,
    pub thumb_radius: f32,
    pub panel_radius: f32,
    pub menu_radius: Option<f32>,
    pub menu_border: f32,
    pub menu_color: String,
    pub hover: f32,
    pub text_dim: String,
    pub search_radius: f32,
    pub search_alpha: f32,
    pub search_border: f32,
    pub hide_scrollbars: bool,
    pub accent_controls: bool,
    pub sheet: Option<[f32; 2]>,
    pub all_bold: bool,
    pub controls: Controls,
    pub nav_item: NavItem,
    pub chip_look: ChipLook,
    pub card_look: CardLook,
    pub row_look: RowLook,
    pub menu_look: MenuLook,
    pub search_look: SearchLook,
    pub top_bar: TopBarLook,
    pub toast_look: ToastLook,
    pub toggle_look: ToggleLook,
    pub scrollbar: Option<[f32; 2]>,
    pub heading_px: f32,
    pub heading_weight: Weight,
    pub strap_alpha: f32,
    pub page_wash: Option<[f32; 2]>,
    pub page_wash_color: String,
    pub page_rise_px: f32,
    pub immersive_header: Option<f32>,
    pub header_title_px: f32,
    pub glass: GlassLook,
    pub morph_loader: bool,
    pub squircle: bool,
    pub scrollbar_color: String,
    pub scrollbar_home_hidden: bool,
    pub heading_tracking_em: f32,
    pub header_title_weight: Weight,
    pub header_image_alpha: Option<f32>,
    pub header_gradient: Option<[f32; 2]>,
    pub input: Option<InputLook>,
    pub dialog_bottom_line: bool,
    pub queue_upper: bool,
    pub queue_card: bool,
    pub np_solid: String,
    pub tabular_digits: bool,
    pub page_saturation: Option<f32>,
    pub page_contrast: f32,
    pub page_scale: Option<f32>,
    pub np_open_secs: f32,
    pub text_color: String,
    pub ui_fade_secs: Option<f32>,
    pub header_art_shadow: Option<[f32; 3]>,
    pub header_art_hover: f32,
    pub header_play_shadow: Option<[f32; 3]>,
    pub queue_look: QueueLook,
    pub top_songs_cols: u32,
    pub icons: HashMap<String, VectorIcon>,
}

impl Default for AppStyle {
    fn default() -> Self {
        Self {
            font: "inter".into(),
            page_bg: PageBg::Solid,
            page_dim: None,
            sidebar: SidebarStyle::Transparent,
            sidebar_alpha: 0.28,
            sidebar_border: 0.0,
            bar_alpha: 1.0,
            bar_border: false,
            nav: NavStyle::Pill,
            chip: ChipStyle::Pill,
            chip_radius: None,
            card_radius: 3.0,
            card_fill: 0.0,
            card_stroke: 0.0,
            thumb_radius: 2.0,
            panel_radius: 8.0,
            menu_radius: None,
            menu_border: 0.0,
            menu_color: String::new(),
            hover: 1.0,
            text_dim: "#aaaaaa".into(),
            search_radius: 8.0,
            search_alpha: 0.09,
            search_border: 0.0,
            hide_scrollbars: false,
            accent_controls: false,
            sheet: None,
            all_bold: false,
            controls: Controls::default(),
            nav_item: NavItem::default(),
            chip_look: ChipLook::default(),
            card_look: CardLook::default(),
            row_look: RowLook::default(),
            menu_look: MenuLook::default(),
            search_look: SearchLook::default(),
            top_bar: TopBarLook::default(),
            toast_look: ToastLook::default(),
            toggle_look: ToggleLook::default(),
            scrollbar: None,
            heading_px: 24.0,
            heading_weight: Weight::Bold,
            strap_alpha: 1.0,
            page_wash: None,
            page_wash_color: String::new(),
            page_rise_px: 0.0,
            immersive_header: None,
            header_title_px: 40.0,
            glass: GlassLook::default(),
            morph_loader: false,
            squircle: false,
            scrollbar_color: String::new(),
            scrollbar_home_hidden: false,
            heading_tracking_em: 0.0,
            header_title_weight: Weight::Bold,
            header_image_alpha: None,
            header_gradient: None,
            input: None,
            dialog_bottom_line: false,
            queue_upper: false,
            queue_card: false,
            np_solid: String::new(),
            tabular_digits: false,
            page_saturation: None,
            page_contrast: 1.0,
            page_scale: None,
            np_open_secs: 0.42,
            text_color: String::new(),
            ui_fade_secs: None,
            header_art_shadow: None,
            header_art_hover: 1.0,
            header_play_shadow: None,
            queue_look: QueueLook::default(),
            top_songs_cols: 1,
            icons: HashMap::new(),
        }
    }
}

// ------------------------------------------------------------------ preset root

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub creators: Vec<String>,
    pub blurb: String,
    /// Origin or inspiration of this preset.
    pub source: String,
    pub background: Background,
    /// `"cover"` (sampled from artwork), `"system"` (OS accent color), or `"#rrggbb"`.
    pub accent: String,
    /// Ignored karaoke lyrics block accepted for compatibility with external `ytm-rs` JSON presets.
    #[serde(default)]
    pub lyrics: serde::de::IgnoredAny,
    pub cover: CoverStyle,
    pub now_playing: NowPlayingStyle,
    pub chrome: Chrome,
    pub app: AppStyle,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            creators: Vec::new(),
            blurb: String::new(),
            source: String::new(),
            background: Background::default(),
            accent: "#ff0033".into(),
            lyrics: serde::de::IgnoredAny,
            cover: CoverStyle::default(),
            now_playing: NowPlayingStyle::default(),
            chrome: Chrome::default(),
            app: AppStyle::default(),
        }
    }
}

impl Preset {
    /// Parses a preset from a JSON string, ignoring any `"lyrics"` block while rejecting unknown UI fields.
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        from_json_str(json)
    }

    /// Resolves a fixed `#rrggbb` accent color, or returns `fallback` when set to `"cover"` / `"system"`.
    pub fn accent(&self, fallback: Color32) -> Color32 {
        hex(&self.accent).unwrap_or(fallback)
    }

    /// Resolves the solid page background color for dark or light mode.
    pub fn solid(&self, light: bool, fallback_dark: Color32) -> Color32 {
        let dark = hex(&self.background.solid).unwrap_or(fallback_dark);
        if !light {
            return dark;
        }
        hex(&self.background.solid_light).unwrap_or_else(|| derived_light(dark))
    }
}

/// Parses a `Preset` from JSON text.
pub fn from_json_str(json: &str) -> Result<Preset, serde_json::Error> {
    serde_json::from_str(json)
}

/// Derives a near-white light-mode background color retaining a subtle trace of `dark`'s hue.
pub fn derived_light(dark: Color32) -> Color32 {
    let tint = |c: u8| 243 + (c as u32 * 9 / 255) as u8;
    Color32::from_rgb(tint(dark.r()), tint(dark.g()), tint(dark.b()))
}

/// Resolves a preset color token: `"accent"` / `"cover"`, `"white"` / `""`, or `"#rrggbb"`.
pub fn paint(name: &str, accent: Color32) -> Color32 {
    match name {
        "accent" | "cover" => accent,
        "white" | "" => Color32::WHITE,
        s => hex(s).unwrap_or(Color32::WHITE),
    }
}

/// Parses a 6-digit `"#rrggbb"` hex color string.
pub fn hex(s: &str) -> Option<Color32> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/theme_presets.rs"));

/// Returns all built-in presets: `rusty-ui` first, `classic` second, then the rest alphabetically by name.
pub fn builtin() -> &'static [Arc<Preset>] {
    static BUILTIN: OnceLock<Vec<Arc<Preset>>> = OnceLock::new();
    BUILTIN.get_or_init(|| {
        let mut list: Vec<Arc<Preset>> = FILES
            .iter()
            .filter_map(|(file, json)| match from_json_str(json) {
                Ok(preset) => Some(Arc::new(preset)),
                Err(err) => {
                    log::error!("builtin preset {file}: {err}");
                    None
                }
            })
            .collect();
        let rank = |p: &Preset| match p.id.as_str() {
            DEFAULT_ID => 0,
            "classic" => 1,
            _ => 2,
        };
        list.sort_by_key(|p| (rank(p), p.name.to_lowercase()));
        list
    })
}

/// Looks up a built-in preset by `id`, mapping `"ytm-rs"` or unknown IDs to [`DEFAULT_ID`].
pub fn get_builtin(id: &str) -> Arc<Preset> {
    let target = if id == LEGACY_DEFAULT_ID {
        DEFAULT_ID
    } else {
        id
    };
    let all = builtin();
    all.iter()
        .find(|p| p.id == target)
        .unwrap_or(&all[0])
        .clone()
}

#[cfg(test)]
fn find_preset_id_branch<'a>(text: &str, ids: &'a [&str]) -> Option<&'a str> {
    for &id in ids {
        for pat in [
            format!("id == \"{id}\""),
            format!("id != \"{id}\""),
            format!("id.as_str() == \"{id}\""),
            format!("id.as_str() != \"{id}\""),
        ] {
            if text.contains(&pat) {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(test)]
fn assert_no_preset_id_branches(src: &std::path::Path) {
    let mut ids: Vec<&str> = FILES.iter().map(|(id, _)| *id).collect();
    ids.push(LEGACY_DEFAULT_ID);

    let mut stack = vec![src.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("failed reading {}: {e}", dir.display()))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && path.file_name().and_then(|n| n.to_str()) != Some("presets.rs")
            {
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
                if let Some(id) = find_preset_id_branch(&text, &ids) {
                    panic!("{} branches on preset id '{id}'", path.display());
                }
                assert!(
                    !text.contains("has_light"),
                    "{} contains a per-theme has_light switch",
                    path.display()
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_builtin_presets_parse_and_alias_ytm_rs() {
        assert_eq!(FILES.len(), 9, "expected exactly 9 embedded JSON files");
        assert_eq!(builtin().len(), 9);
        assert_eq!(builtin()[0].id, DEFAULT_ID);
        assert_eq!(builtin()[1].id, "classic");
        assert_eq!(get_builtin("ytm-rs").id, DEFAULT_ID);
        assert_eq!(get_builtin("nonexistent").id, DEFAULT_ID);
        assert_eq!(get_builtin("liquid-glass").id, "liquid-glass");

        let mut seen = std::collections::HashSet::new();
        for (file, json) in FILES {
            let p = from_json_str(json).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert_eq!(p.id, *file, "{file}: id differs from filename");
            assert!(seen.insert(p.id.clone()), "duplicate preset id {}", p.id);
        }

        let expected_ids = [
            "rusty-ui",
            "classic",
            "fluent",
            "liquid-glass",
            "vinyl-studio",
            "material-tonal",
            "minimal-ink",
            "spotlight-stage",
            "ad-nextgen",
        ];
        for id in expected_ids {
            let p = get_builtin(id);
            assert_eq!(p.id, id, "missing builtin preset {id}");
            assert!(!p.name.is_empty(), "{id} missing name");
            assert!(!p.creators.is_empty(), "{id} missing creators");
            assert!(!p.blurb.is_empty(), "{id} missing blurb");
            assert!(!p.source.is_empty(), "{id} missing source");
            assert!(
                matches!(p.accent.as_str(), "cover" | "system") || hex(&p.accent).is_some(),
                "{id} invalid accent {}",
                p.accent
            );
            assert!(
                hex(&p.background.solid).is_some(),
                "{id} invalid background.solid"
            );
            if !p.background.solid_light.is_empty() {
                assert!(
                    hex(&p.background.solid_light).is_some(),
                    "{id} invalid background.solid_light"
                );
            }
            assert!(hex(&p.app.text_dim).is_some(), "{id} invalid app.text_dim");
            assert!(p.cover.spin_secs > 0.0, "{id} spin_secs must be positive");
        }
    }

    #[test]
    fn ytm_rs_preset_with_lyrics_block_loads_while_typos_fail() {
        let with_lyrics = r#"{
            "id": "ext", "name": "Ext", "creators": ["test"], "blurb": "b", "source": "s",
            "lyrics": { "font": "SF Pro", "rem": 16, "unknown_nested": [1, 2, 3] },
            "app": { "squircle": true }
        }"#;
        let parsed = from_json_str(with_lyrics).expect("lyrics block should be ignored cleanly");
        assert!(parsed.app.squircle);
        assert_eq!(Preset::from_json_str(with_lyrics).unwrap().id, "ext");

        let typo = r#"{ "id": "bad", "app": { "squirkle": true } }"#;
        assert!(
            from_json_str(typo).is_err(),
            "unknown UI fields must be rejected"
        );

        let root_typo = r#"{ "id": "bad", "unknown_root_field": 42 }"#;
        assert!(
            from_json_str(root_typo).is_err(),
            "unknown root fields must be rejected"
        );
    }

    #[test]
    fn nothing_outside_presets_branches_on_preset_ids() {
        // Scan every .rs file in src/ except presets.rs and assert none contain `id == "<preset>"`
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert_no_preset_id_branches(&src);

        // Verify detector catches preset-ID branching snippets.
        let ids = ["rusty-ui", "liquid-glass", "ytm-rs"];
        assert_eq!(
            find_preset_id_branch("if preset.id == \"liquid-glass\" {}", &ids),
            Some("liquid-glass")
        );
        assert_eq!(find_preset_id_branch("if preset.app.squircle {}", &ids), None);
    }

    #[test]
    fn color_helpers_and_weight_keys_behave_as_specified() {
        assert_eq!(hex("#ff3048"), Some(Color32::from_rgb(0xff, 0x30, 0x48)));
        assert_eq!(hex("ff3048"), None);
        assert_eq!(hex("#12345"), None);
        assert_eq!(hex("#zzzzzz"), None);

        let accent = Color32::from_rgb(56, 189, 248);
        assert_eq!(paint("accent", accent), accent);
        assert_eq!(paint("cover", accent), accent);
        assert_eq!(paint("white", accent), Color32::WHITE);
        assert_eq!(paint("", accent), Color32::WHITE);
        assert_eq!(paint("#102030", accent), Color32::from_rgb(0x10, 0x20, 0x30));
        assert_eq!(paint("invalid", accent), Color32::WHITE);

        let light = derived_light(Color32::from_rgb(0, 0, 0));
        assert!(light.r() >= 243 && light.g() >= 243 && light.b() >= 243);

        let classic = get_builtin("classic");
        let fallback = Color32::from_rgb(1, 2, 3);
        assert_eq!(classic.accent(fallback), Color32::from_rgb(0xff, 0x30, 0x48));
        assert_eq!(get_builtin("rusty-ui").accent(fallback), fallback);

        let fluent = get_builtin("fluent");
        assert_eq!(
            fluent.solid(false, fallback),
            Color32::from_rgb(0x20, 0x20, 0x20)
        );
        assert_eq!(
            fluent.solid(true, fallback),
            Color32::from_rgb(0xf3, 0xf3, 0xf3)
        );
        let auto_light = classic.solid(true, fallback);
        assert!(auto_light.r() >= 243);

        for w in Weight::ALL {
            assert_eq!(Weight::from_key(w.key()), Some(w));
            assert_eq!(
                serde_json::from_str::<Weight>(&format!("\"{}\"", w.key())).ok(),
                Some(w)
            );
        }
        assert_eq!(Weight::from_key(""), None);
    }

    #[test]
    fn style_predicates_and_custom_icons_deserialize_cleanly() {
        let json = r#"{
            "id": "custom",
            "background": { "mode": "kawarp", "fullscreen_fullbleed": 0.7 },
            "cover": { "layout": "split", "fullscreen": { "layout": "corner" } },
            "now_playing": {
                "show_title": true,
                "fullscreen_show_title": false,
                "info_card": true,
                "info_card_fullscreen_only": true
            },
            "app": {
                "icons": {
                    "home": { "view": [24, 24], "d": "M0 0 L24 24 Z", "stroke": 2.0 }
                }
            }
        }"#;
        let preset = from_json_str(json).expect("valid custom preset");
        assert!(!preset.background.fullbleed(false));
        assert!(preset.background.fullbleed(true));
        assert_eq!(preset.cover.layout_in(false), Layout::Split);
        assert_eq!(preset.cover.layout_in(true), Layout::Corner);
        assert!(preset.now_playing.shows_title(false));
        assert!(!preset.now_playing.shows_title(true));
        assert!(!preset.now_playing.shows_info_card(false));
        assert!(preset.now_playing.shows_info_card(true));
        assert_eq!(preset.app.icons["home"].stroke, 2.0);
    }
}
