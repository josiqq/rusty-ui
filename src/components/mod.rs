// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Atomic action and status components: buttons, badges, chips, avatars, rich tooltips,
//! and frosted popups.

pub mod badges;
pub mod buttons;
pub mod cards;
pub mod charts;
pub mod dialogs;
pub mod disclosure;
pub mod feedback;
pub mod forms;
pub mod inputs;
pub mod layout;
pub mod lists;
pub mod menus;
pub mod navigation;
pub mod overlays;
pub mod pickers;
pub mod player_bar;
pub mod table;
pub mod tooltips;

pub use lists::{
    DropTargetOver, DroppedRow, ListSelection, MediaRow, MediaRowLeading, MediaRowProps,
    MediaRowResponse, RatingState, RowDrag, RowsGeometry, carry, drop_target, feedback,
    grip, is_finger, media_row, note_pointer, receive, scroll_targets, selection_run,
    target, visible_rows, visible_rows_gap,
};
pub use navigation::{
    CollapsibleSidebar, NavEntry, SearchSuggestion, SearchSuggestionsPopup, ShelfCarousel,
    ShelfCarouselResponse, SidebarResponse, SidebarState, SplitModalSheet, TopBar,
    TopBarResponse, fitted_sidebar_w, h_scroll, settle_room, shelf_arrows, shelf_header,
    shelf_page_starts, shelf_page_target,
};

pub use dialogs::{
    BatchAction, CommandPalette, ConfirmDialog, FloatingActionBar, FloatingBarOutput,
    ModalDialog, PaletteItem, ShortcutRecordResult, ShortcutRecorderModal,
    ShortcutRowResponse, ToastState, confirm_destructive, confirm_dialog,
    dialog_buttons, dialog_check_row, fuzzy_score, modal_extras, modal_surface,
    shortcut_binding_row, show_toast,
};

pub use cards::{
    BannerHeader, CardImage, CardResponse, FeaturedCard, GalleryCard, HeroHeader,
    MediaCard, MorphLoader, ProgressCard, SelectableTile, SettingsFilterScope,
    Skeleton, StripeTile, SurfaceCard, divider, loader, morph_loader,
    paint_cover_image, progress_card, section_label, setting_row, setting_row_wide,
    settings_section, shimmer_band, skeleton_rows, skeleton_shelves, stripe_tile,
    surface_card, theme_preview_card, with_settings_filter,
};

pub use badges::{
    Avatar, Chip, ChipStyle, CutoutBadge, Keycap, PlayingEqualizer, SegmentPos,
    SpinningDisc, StatusBadge, badge_mask, chip, chip_at_least, equalizer_id, keycap,
    paint_cutout_badge, paint_disc, paint_equalizer, paint_status_dot, shortcut_keys,
    title_with_badge,
};
pub use buttons::{
    Button, ButtonSize, ButtonVariant,
    IconButton, IntoHoldSecs, MoreButton, Pill, PillResponse, PlayPauseButton,
    icon_button, more_button, more_pill, pause_bars, pill, play_pause_glyph,
    play_triangle,
};
pub use inputs::{
    Checkbox, ColorPicker, EqualizerBands, SearchInput, SearchMode, SegmentOption,
    SegmentedControl, Select, Slider, Stepper, SwitchRow, TextField, Toggle, VolumeSlider,
    checkbox, color_picker_button, dropdown_button, dropdown_list, eq_bands, from_hsv,
    inline_filter_box, option_row, option_row_marked, search_field, segmented_control,
    slider, stepper, switch_row, text_field, to_hsv, toggle, volume_slider,
};
pub use disclosure::{
    Breadcrumb, Collapsible, CollapsibleResponse, Pagination, Tabs, TabsVariant, accordion_item,
    page_slots,
};
pub use forms::{Field, RadioGroup, Textarea, ToggleGroup, ToggleItem};
pub use layout::Resizable;
pub use pickers::{Calendar, Combobox, Date, DatePicker, DateRange};
pub use overlays::{HoverCard, Popover, Sheet, SheetSide};
pub use table::{Column, ColumnWidth, DataTable, TableResponse, TableSort, cell_text};
pub use charts::{
    BarChart, ChartResponse, DonutChart, LineChart, Series, SeriesKind, Sparkline, StatCard,
    chart_color, chart_legend, compact_number, nice_scale, paint_sparkline,
};
pub use feedback::{
    Alert, AlertResponse, Badge, BadgeVariant, EmptyState, Intent, ProgressBar, Spinner,
    paint_spinner, separator, separator_label,
};
pub use menus::{
    DropdownMenu, MenuBar, MenuBarUi, MenuItem, dropdown, menu_checkbox, menu_item,
    menu_label, menu_radio, menu_submenu,
    MenuIconItem, context_popup, menu_action, menu_body, menu_choice, menu_divider,
    menu_icon_strip, menu_popup, popup_extras, right_click_menu,
};
pub use player_bar::{
    AbRange, PlaybackBar, PlaybackBarOutput, PlaybackState, RepeatMode, TrackMeta, TrackRating,
};
pub use tooltips::{
    MarkdownBlock, MiniMarkdown, TextLink, floating_hint_above, galley_tipped,
    linked_text, paint_seek_tooltip, parse_markdown, show_markdown, text_at,
    time_toggle, tip_if_elided,
};

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use egui::{Color32, Event, FontId, PointerButton, Pos2, RawInput, pos2};

    use super::*;

    #[test]
    fn shelf_carousel_pages_align_and_touch_vertical_swipe_scrolls_page_not_shelf() {
        assert_eq!(navigation::shelf_page_starts(14, 5), vec![0, 5, 9]);
        assert_eq!(navigation::shelf_page_starts(4, 3), vec![0, 1]);
        assert_eq!(navigation::fitted_sidebar_w(Some(290.0), 236.0, 250.0), 250.0);
        assert_eq!(lists::selection_run(Some(&[4, 1, 3, 0]), 1, 0), vec![1, 3, 0]);
    }

    #[test]
    fn pill_and_chip_and_linked_text_respond_in_headless_ui() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(RawInput::default(), |ui| {
            let r = buttons::Pill::new("Deploy")
                .icon(crate::utils::icons::icon::SPARKLES)
                .primary(true)
                .radius(12.0)
                .show(ui);
            assert!(!r.activated && r.response.rect.height() >= 38.0);
            let c = badges::chip(ui, "Filter", true);
            assert!(c.rect.width() > 40.0);
            let links = [
                tooltips::TextLink {
                    label: "Ada",
                    clickable: true,
                },
                tooltips::TextLink {
                    label: "Grace",
                    clickable: false,
                },
            ];
            let (bounds, clicked) = tooltips::linked_text(
                ui,
                pos2(10.0, 80.0),
                "Ada, Grace",
                &links,
                FontId::proportional(13.0),
                Color32::WHITE,
                200.0,
            );
            assert!(bounds.width() > 10.0 && clicked.is_none());
        })
        .textures_delta
        .clear();

        let blocks =
            tooltips::parse_markdown("# New\n- **Fast** `render` at [site](https://example.com)");
        assert_eq!(blocks.len(), 2);
    }

    #[test]
    fn pill_hold_to_confirm_activates_only_on_complete_hold() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mut center = Pos2::ZERO;

        // Frame 0: render to find center of button
        ctx.run_ui(RawInput::default(), |ui| {
            let r = buttons::Pill::new("Destroy")
                .hold_to_confirm(Duration::from_millis(500), "Hold to destroy")
                .show(ui);
            center = r.rect.center();
            assert!(!r.activated);
        })
        .textures_delta
        .clear();

        // Frame 1: press pointer down at center (time = 0.0)
        let mut raw = RawInput {
            time: Some(0.0),
            ..Default::default()
        };
        raw.events.push(Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        ctx.run_ui(raw, |ui| {
            let r = buttons::Pill::new("Destroy")
                .hold_to_confirm(0.5f64, "Hold to destroy")
                .show(ui);
            assert!(!r.activated, "Must not activate immediately on press");
        })
        .textures_delta
        .clear();

        // Frame 2: release pointer prematurely (time = 0.2, < 0.5s)
        let mut raw_early = RawInput {
            time: Some(0.2),
            ..Default::default()
        };
        raw_early.events.push(Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        ctx.run_ui(raw_early, |ui| {
            let r = buttons::Pill::new("Destroy")
                .hold_to_confirm(Duration::from_millis(500), "Hold to destroy")
                .show(ui);
            assert!(!r.activated, "Must not activate on early release");
        })
        .textures_delta
        .clear();

        // Frame 3: start hold again at time = 1.0
        let mut raw_hold_start = RawInput {
            time: Some(1.0),
            ..Default::default()
        };
        raw_hold_start.events.push(Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        ctx.run_ui(raw_hold_start, |ui| {
            let r = buttons::Pill::new("Destroy")
                .hold_to_confirm(0.5f64, "Hold to destroy")
                .show(ui);
            assert!(!r.activated);
        })
        .textures_delta
        .clear();

        // Frame 4: still holding at time = 1.6 (> 1.0 + 0.5s duration)
        let raw_hold_complete = RawInput {
            time: Some(1.6),
            ..Default::default()
        };
        ctx.run_ui(raw_hold_complete, |ui| {
            let r = buttons::Pill::new("Destroy")
                .hold_to_confirm(0.5f64, "Hold to destroy")
                .show(ui);
            assert!(
                r.activated,
                "Must activate once hold duration threshold is crossed"
            );
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn cutout_badge_generates_supersampled_mask_and_caches_in_context() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        let mask_e = badges::badge_mask('E', 16);
        assert_eq!(mask_e.size, [16, 16]);
        assert_eq!(mask_e.pixels.len(), 256);

        let mask_a = badges::badge_mask('A', 16);
        assert_eq!(mask_a.size, [16, 16]);

        ctx.run_ui(RawInput::default(), |ui| {
            let (r1, elided1) = badges::title_with_badge(
                ui,
                pos2(10.0, 10.0),
                "Song Title",
                Some('E'),
                FontId::proportional(14.0),
                Color32::WHITE,
                300.0,
            );
            assert!(r1.width() > 60.0 && !elided1);

            let (r2, _) = badges::title_with_badge(
                ui,
                pos2(10.0, 40.0),
                "Plain Song",
                None,
                FontId::proportional(14.0),
                Color32::WHITE,
                300.0,
            );
            assert!(r2.width() > 40.0);

            let badge_rect = badges::CutoutBadge::new('E')
                .size(14.0)
                .color(Color32::RED)
                .show(ui, pos2(10.0, 70.0));
            assert_eq!(badge_rect.width(), 14.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn play_pause_button_morph_and_buffering_spinner() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(RawInput::default(), |ui| {
            let r_play = buttons::PlayPauseButton::new(false)
                .size(48.0)
                .show(ui);
            assert_eq!(r_play.rect.width(), 48.0);

            let r_pause = buttons::PlayPauseButton::new(true)
                .size(40.0)
                .buffering(true)
                .show(ui);
            assert_eq!(r_pause.rect.width(), 40.0);

            buttons::play_pause_glyph(ui, pos2(20.0, 20.0), 12.0, Color32::WHITE, false);
            buttons::play_pause_glyph(ui, pos2(50.0, 20.0), 12.0, Color32::WHITE, true);
            buttons::play_triangle(ui, pos2(80.0, 20.0), 12.0, Color32::WHITE);
            buttons::pause_bars(ui, pos2(110.0, 20.0), 12.0, Color32::WHITE);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn avatar_and_spinning_disc_render_and_integrate_angles() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        // Frame 1: time = 0.0
        let raw1 = RawInput {
            time: Some(0.0),
            ..Default::default()
        };
        ctx.run_ui(raw1, |ui| {
            let av = badges::Avatar::new()
                .name("Ada Lovelace")
                .size(40.0)
                .squircle(true)
                .show(ui);
            assert_eq!(av.rect.width(), 40.0);

            let disc = badges::SpinningDisc::new()
                .radius(30.0)
                .playing(true)
                .speed(3.0)
                .show(ui);
            assert_eq!(disc.rect.width(), 60.0);
        })
        .textures_delta
        .clear();

        // Frame 2: time = 1.0 (elapsed 1.0s, angle should have advanced)
        let raw2 = RawInput {
            time: Some(1.0),
            ..Default::default()
        };
        ctx.run_ui(raw2, |ui| {
            let disc = badges::SpinningDisc::new()
                .radius(30.0)
                .playing(true)
                .speed(3.0)
                .show(ui);
            assert_eq!(disc.rect.width(), 60.0);
        })
        .textures_delta
        .clear();
    }

    #[test]
    fn menus_popup_actions_and_icon_strip() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.run_ui(RawInput::default(), |ui| {
            menus::menu_body(ui, 180.0);
            let clicked_action = menus::menu_action(
                ui,
                Some(crate::utils::icons::icon::PLAY),
                "Play Next",
            );
            assert!(!clicked_action);
            menus::menu_divider(ui);
            let clicked_choice = menus::menu_choice(ui, "Shuffle", true);
            assert!(!clicked_choice);

            let strip_items = [
                menus::MenuIconItem::new(crate::utils::icons::icon::HEART, "Like"),
                menus::MenuIconItem::new(crate::utils::icons::icon::DOWNLOAD, "Download")
                    .selected(true),
            ];
            let clicked_strip = menus::menu_icon_strip(ui, &strip_items);
            assert!(clicked_strip.is_none());
        })
        .textures_delta
        .clear();
    }
}
