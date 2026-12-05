// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! `rusty-ui` — standalone desktop UI component, theme, shader, and shell library for `egui`.

#[cfg(all(feature = "desktop", not(any(feature = "glow", feature = "wgpu"))))]
use eframe as _;
#[cfg(feature = "images")]
use egui_extras as _;

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
use dbus as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2 as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2_app_kit as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2_foundation as _;

pub mod components;
#[cfg(feature = "desktop")]
pub mod desktop;
pub mod effects;
pub mod theme;
pub mod utils;

pub use theme::{ThemeContextExt, ThemeUiExt, install};
pub use utils::icons::{Icon, icon};

/// Ergonomic 1-import public prelude for `rusty-ui`.
pub mod prelude {
    pub use crate::effects::backdrop::{Art, KawarpBackground, KawarpParams, paint_page_background};
    pub use crate::theme::animations::{ANIM_OFF, ANIM_SPEED_RANGE};
    pub use crate::theme::colors::Tokens;
    pub use crate::theme::presets::Preset;
    pub use crate::theme::{
        AccentSource, Appearance, Theme, ThemeContextExt, ThemeOverride, ThemeState, ThemeUiExt,
        install,
    };
    pub use crate::utils::icons::{Icon, icon, lucide};

    #[cfg(feature = "desktop")]
    pub use crate::desktop::{DesktopApp, DesktopConfig, NotchSide, Titlebar, TitlebarMode};

    // Components: buttons & badges
    pub use crate::components::badges::{
        Avatar, Chip, ChipStyle, CutoutBadge, Keycap, PlayingEqualizer, SegmentPos,
        SpinningDisc, StatusBadge, badge_mask, chip, chip_at_least, keycap,
        paint_cutout_badge, paint_disc, paint_equalizer, paint_status_dot, shortcut_keys,
        title_with_badge,
    };
    pub use crate::components::buttons::{
        Button, ButtonSize, ButtonVariant,
        IconButton, IntoHoldSecs, MoreButton, Pill, PillResponse, PlayPauseButton,
        icon_button, more_button, more_pill, pause_bars, pill, play_pause_glyph,
        play_triangle,
    };

    // Components: tooltips & rich text
    pub use crate::components::tooltips::{
        MarkdownBlock, MiniMarkdown, TextLink, floating_hint_above, galley_tipped,
        linked_text, paint_seek_tooltip, parse_markdown, show_markdown, text_at,
        time_toggle, tip_if_elided,
    };

    // Components: charts
    pub use crate::components::charts::{
        BarChart, ChartResponse, DonutChart, LineChart, Series, SeriesKind, Sparkline, StatCard,
        chart_color, chart_legend, compact_number, nice_scale, paint_sparkline,
    };

    // Components: feedback
    pub use crate::components::feedback::{
        Alert, AlertResponse, Badge, BadgeVariant, EmptyState, Intent, ProgressBar, Spinner,
        paint_spinner, separator, separator_label,
    };

    // Components: disclosure & forms
    pub use crate::components::disclosure::{
        Breadcrumb, Collapsible, CollapsibleResponse, Pagination, Tabs, TabsVariant,
        accordion_item, page_slots,
    };
    pub use crate::components::forms::{Field, RadioGroup, Textarea, ToggleGroup, ToggleItem};
    pub use crate::components::layout::Resizable;

    // Components: pickers
    pub use crate::components::pickers::{Calendar, Combobox, Date, DatePicker, DateRange};

    // Components: overlays & data
    pub use crate::components::overlays::{HoverCard, Popover, Sheet, SheetSide};
    pub use crate::components::table::{
        Column, ColumnWidth, DataTable, TableResponse, TableSort, cell_text,
    };

    // Components: menus
    pub use crate::components::menus::{
        DropdownMenu, MenuBar, MenuBarUi, MenuItem, dropdown, menu_checkbox, menu_item,
        menu_label, menu_radio, menu_submenu,
        MenuIconItem, context_popup, menu_action, menu_body, menu_choice, menu_divider,
        menu_icon_strip, menu_popup, popup_extras, right_click_menu,
    };

    // Components: inputs
    pub use crate::components::inputs::{
        Checkbox, ColorPicker, EqualizerBands, SearchInput, SearchMode, SegmentOption,
        SegmentedControl, Select, Slider, Stepper, SwitchRow, TextField, Toggle, VolumeSlider,
        checkbox, color_picker_button, dropdown_button, dropdown_list, eq_bands, from_hsv,
        inline_filter_box, option_row, option_row_marked, search_field, segmented_control,
        slider, stepper, switch_row, text_field, to_hsv, toggle, volume_slider,
    };

    // Components: cards & headers
    pub use crate::components::cards::{
        BannerHeader, CardImage, CardResponse, FeaturedCard, GalleryCard, HeroHeader,
        MediaCard, MorphLoader, ProgressCard, SelectableTile, SettingsFilterScope,
        Skeleton, StripeTile, SurfaceCard, divider, loader, morph_loader,
        paint_cover_image, progress_card, section_label, setting_row, setting_row_wide,
        settings_section, shimmer_band, skeleton_rows, skeleton_shelves, stripe_tile,
        surface_card, theme_preview_card, with_settings_filter,
    };

    // Components: dialogs & modals & toasts
    pub use crate::components::dialogs::{
        BatchAction, CommandPalette, ConfirmDialog, FloatingActionBar, FloatingBarOutput,
        ModalDialog, PaletteItem, ShortcutRecordResult, ShortcutRecorderModal,
        ShortcutRowResponse, ToastState, confirm_destructive, confirm_dialog,
        dialog_buttons, dialog_check_row, fuzzy_score, modal_extras, modal_surface,
        shortcut_binding_row, show_toast,
    };

    // Components: navigation
    pub use crate::components::navigation::{
        CollapsibleSidebar, NavEntry, SearchSuggestion, SearchSuggestionsPopup, ShelfCarousel,
        ShelfCarouselResponse, SidebarResponse, SidebarState, SplitModalSheet, TopBar,
        TopBarResponse, fitted_sidebar_w, h_scroll, settle_room, shelf_arrows, shelf_header,
        shelf_page_starts, shelf_page_target,
    };

    // Components: lists
    pub use crate::components::lists::{
        DropTargetOver, DroppedRow, ListSelection, MediaRow, MediaRowLeading, MediaRowProps,
        MediaRowResponse, RatingState, RowDrag, RowsGeometry, carry, drop_target, feedback,
        grip, is_finger, media_row, note_pointer, receive, scroll_targets, selection_run,
        target, visible_rows, visible_rows_gap,
    };

    // Components: player bar
    pub use crate::components::player_bar::{
        AbRange, PlaybackBar, PlaybackBarOutput, PlaybackState, RepeatMode, TrackMeta,
        TrackRating,
    };
}
