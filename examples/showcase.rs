// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Interactive Component Studio & Theme Playground (`showcase.rs`).
//!
//! Demonstrates every catalog page and full runtime theme control:
//! 1. Overview & Themes
//! 2. Buttons & Badges
//! 3. Inputs & Audio Controls
//! 4. Menus & Navigation (dropdowns, menu bar, tabs, breadcrumb, pagination)
//! 5. Feedback (alerts, badges, progress, spinners, empty states)
//! 6. Data & Forms (fields, radio groups, accordion, sortable data table)
//! 7. Cards, Carousels & Skeletons
//! 8. Lists & Drag-and-Drop
//! 9. Overlays & Modals (popover, sheet, dialogs, toasts)

mod common;

use common::{Reveal, ShellRects, caption, content_card, demo_panel, page_title, sidebar_brand};
use egui::*;
use rusty_ui::prelude::Slider as UiSlider;
use rusty_ui::prelude::*;
// Explicit imports win over the `egui::*` glob for names both crates export.
use rusty_ui::prelude::{Button, MenuBar, ProgressBar, Spinner};
use rusty_ui::theme::animations::arrive;
use rusty_ui::theme::typography;
use rusty_ui::utils::text::fold_diacritics;

// ------------------------------------------------------------------ Procedural Artwork Generation

fn generate_procedural_image(seed: u32, w: usize, h: usize) -> ColorImage {
    let mut pixels = Vec::with_capacity(w * h);
    let s = seed as f32;
    for y in 0..h {
        let ty = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let tx = x as f32 / w.max(1) as f32;
            let r = (((tx * 3.1415 + s * 1.1).sin() * 0.5 + 0.5) * 235.0 + 20.0) as u8;
            let g = (((ty * 3.1415 + s * 1.7).cos() * 0.5 + 0.5) * 215.0 + 25.0) as u8;
            let b = ((((tx + ty) * 2.718 + s * 0.9).sin() * 0.5 + 0.5) * 240.0 + 15.0) as u8;
            pixels.push(Color32::from_rgb(r, g, b));
        }
    }
    ColorImage {
        size: [w, h],
        source_size: vec2(w as f32, h as f32),
        pixels,
    }
}

// ------------------------------------------------------------------ Showcase State

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CatalogPage {
    Overview,
    Buttons,
    Inputs,
    Menus,
    Feedback,
    Data,
    Charts,
    Pickers,
    Cards,
    Lists,
    Overlays,
}

impl CatalogPage {
    const ALL: [Self; 11] = [
        Self::Overview,
        Self::Buttons,
        Self::Inputs,
        Self::Menus,
        Self::Feedback,
        Self::Data,
        Self::Charts,
        Self::Pickers,
        Self::Cards,
        Self::Lists,
        Self::Overlays,
    ];

    fn key(&self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Buttons => "buttons",
            Self::Inputs => "inputs",
            Self::Menus => "menus",
            Self::Feedback => "feedback",
            Self::Data => "data",
            Self::Charts => "charts",
            Self::Pickers => "pickers",
            Self::Cards => "cards",
            Self::Lists => "lists",
            Self::Overlays => "overlays",
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Overview => "Overview & Themes",
            Self::Buttons => "Buttons & Badges",
            Self::Inputs => "Inputs & Audio",
            Self::Menus => "Menus & Navigation",
            Self::Feedback => "Feedback",
            Self::Data => "Data & Forms",
            Self::Charts => "Charts",
            Self::Pickers => "Pickers & Layout",
            Self::Cards => "Cards & Skeletons",
            Self::Lists => "Lists & Drag-and-Drop",
            Self::Overlays => "Overlays & Modals",
        }
    }

    fn icon(&self) -> Icon {
        match self {
            Self::Overview => icon::SPARKLES.into(),
            Self::Buttons => icon::PLAY.into(),
            Self::Inputs => icon::SETTINGS.into(),
            Self::Menus => lucide::panel_left(),
            Self::Feedback => lucide::bell(),
            Self::Data => lucide::layout_grid(),
            Self::Charts => lucide::chart_line(),
            Self::Pickers => lucide::calendar(),
            Self::Cards => icon::LIBRARY.into(),
            Self::Lists => icon::LIST_MUSIC.into(),
            Self::Overlays => icon::PICTURE_IN_PICTURE.into(),
        }
    }
}

struct ShowcaseApp {
    page: CatalogPage,
    page_since: f64,
    sidebar_state: SidebarState,
    search_query: String,

    // Global Inspector state
    custom_json_input: String,
    show_json_modal: bool,
    json_error: Option<String>,
    accent_color: Color32,
    frost_glass: bool,

    // Command palette
    palette: CommandPalette<String, &'static str>,

    // Bottom persistent playback bar
    playback_state: PlaybackState,
    kawarp_bg: KawarpBackground,
    cover_tex: Option<TextureHandle>,

    // Page 2: Buttons & Badges
    icon_turned: bool,
    hold_confirmed: bool,
    play_pause_state: bool,
    play_pause_buffering: bool,
    selected_chip_style: usize,
    chip_selection: usize,

    // Page 3: Inputs & Audio
    text_single: String,
    text_multi: String,
    search_inline: String,
    search_command: String,
    toggle_val: bool,
    switch_val: bool,
    checkbox_val: bool,
    slider_normal: f32,
    slider_bipolar: f32,
    volume_val: f32,
    stepper_val: f32,
    select_val: usize,
    eq_bands: [f32; 10],

    // Page 4: Cards & Shelves
    card_textures: Vec<TextureHandle>,

    // Page 5: Lists & Drag-and-Drop
    list_items: Vec<String>,
    list_filter: String,
    list_selection: ListSelection,
    row_drag: Option<RowDrag<String>>,

    // Page 6: Overlays & Modals
    confirm_open: bool,
    destructive_open: bool,
    split_sheet_open: bool,
    split_sheet_tab: usize,
    shortcut_modal_open: bool,
    last_shortcut: Option<String>,
    toast: Option<ToastState>,

    // Pages 4–6 and new overlays
    demo: Demos,
}

impl ShowcaseApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let sample_img = generate_procedural_image(42, 64, 64);
        let art = Art::from_color_image(&sample_img);

        let tex = cc.egui_ctx.load_texture(
            "showcase-cover",
            generate_procedural_image(101, 128, 128),
            TextureOptions::LINEAR,
        );

        let mut card_textures = Vec::new();
        for i in 0..8 {
            card_textures.push(cc.egui_ctx.load_texture(
                format!("card-cover-{i}"),
                generate_procedural_image(i * 17 + 7, 128, 128),
                TextureOptions::LINEAR,
            ));
        }

        let mut list_items = Vec::with_capacity(5000);
        list_items.push("Été Indien (Joe Dassin)".to_string());
        list_items.push("Hôtel California (Eagles)".to_string());
        list_items.push("Clair de Lune (Debussy)".to_string());
        list_items.push("Bohemian Rhapsody (Queen)".to_string());
        list_items.push("Smells Like Teen Spirit (Nirvana)".to_string());
        list_items.push("Billie Jean (Michael Jackson)".to_string());
        list_items.push("Stairway to Heaven (Led Zeppelin)".to_string());
        list_items.push("Imagine (John Lennon)".to_string());
        for i in 8..5000 {
            list_items.push(format!("Track {:04} — Generative Suite", i + 1));
        }

        let mut playback_state = PlaybackState::default();
        playback_state.duration = 248.0;
        playback_state.position = 42.0;
        playback_state.volume = 0.85;

        #[cfg(feature = "glow")]
        let kawarp_bg = cc.gl.as_ref()
            .and_then(|gl| KawarpBackground::new(gl).ok())
            .unwrap_or_else(KawarpBackground::new_cpu);

        #[cfg(not(feature = "glow"))]
        let kawarp_bg = KawarpBackground::new_cpu();

        if let Some(a) = art {
            kawarp_bg.set_art(a);
        }

        Self {
            page: CatalogPage::Overview,
            page_since: 0.0,
            sidebar_state: SidebarState::default(),
            search_query: String::new(),
            custom_json_input: "{\n  \"id\": \"custom-neon\",\n  \"name\": \"Custom Neon\",\n  \"accent\": \"#00ffcc\"\n}".to_string(),
            show_json_modal: false,
            json_error: None,
            accent_color: Color32::from_rgb(255, 48, 72),
            frost_glass: true,
            palette: CommandPalette::new(),
            playback_state,
            kawarp_bg,
            cover_tex: Some(tex),
            icon_turned: false,
            hold_confirmed: false,
            play_pause_state: false,
            play_pause_buffering: false,
            selected_chip_style: 0,
            chip_selection: 0,
            text_single: "Rusty UI Component Studio".to_string(),
            text_multi: "Multi-line text input demonstration.\nType here freely.".to_string(),
            search_inline: String::new(),
            search_command: String::new(),
            toggle_val: true,
            switch_val: false,
            checkbox_val: true,
            slider_normal: 0.65,
            slider_bipolar: 0.0,
            volume_val: 0.8,
            stepper_val: 1.0,
            select_val: 1,
            eq_bands: [0.0, 2.5, -1.0, 4.0, 1.0, -3.0, 0.5, 2.0, 3.5, -0.5],
            card_textures,
            list_items,
            list_filter: String::new(),
            list_selection: ListSelection::new(),
            row_drag: None,
            confirm_open: false,
            destructive_open: false,
            split_sheet_open: false,
            split_sheet_tab: 0,
            shortcut_modal_open: false,
            last_shortcut: None,
            toast: None,
            demo: Demos::new(),
        }
    }
}

impl DesktopApp for ShowcaseApp {
    fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar) {
        let ctx = ui.ctx().clone();

        // Advance playback smoothly if playing
        if self.playback_state.playing && !self.playback_state.buffering {
            self.playback_state.position += ui.input(|i| i.stable_dt);
            if self.playback_state.position >= self.playback_state.duration {
                self.playback_state.position = 0.0;
            }
            ctx.request_repaint();
        }

        // Handle Ctrl+K shortcut for command palette
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K) || i.consume_key(Modifiers::CTRL, Key::K)) {
            self.palette.open();
        }
        self.command_palette(&ctx);

        // ---- Shell: page background, top bar, sidebar, content card, playback bar
        let full = ui.max_rect();
        paint_page_background(ui, full, Some(&self.kawarp_bg));
        let shell = ShellRects::new(&ctx, titlebar, full, 76.0);

        let top_resp = ui
            .scope_builder(UiBuilder::new().max_rect(shell.top), |ui| {
                TopBar::new(&mut self.search_query)
                    .search_placeholder("Filter components or search...")
                    .right_slot(|ui| {
                        if Pill::new("Command palette  ·  Ctrl+K").show(ui).clicked() {
                            self.palette.open();
                        }
                    })
                    .show(ui)
            })
            .inner;
        if let Some(s) = top_resp.search_submitted {
            self.toast = Some(ToastState::new(format!("Search submitted: {s}"), ctx.input(|i| i.time)));
        }

        let pages = CatalogPage::ALL;
        let nav_entries: Vec<_> = pages
            .iter()
            .enumerate()
            .map(|(i, p)| NavEntry::new(i, p.icon(), p.label()).selected(self.page == *p))
            .collect();
        let sidebar_resp = ui
            .scope_builder(UiBuilder::new().max_rect(shell.side), |ui| {
                CollapsibleSidebar::new(&mut self.sidebar_state, &nav_entries)
                    .max_width(252.0)
                    .resize_handle(false)
                    .header(|ui, collapsed| {
                        if !collapsed {
                            sidebar_brand(ui, "Rusty UI Studio", "Component showcase");
                        }
                    })
                    .show(ui)
            })
            .inner;
        if let Some(idx) = sidebar_resp.clicked {
            self.go_to(pages[idx], ctx.input(|i| i.time));
        }

        arrive::page(&ctx, self.page_since);
        content_card(ui, shell.content(sidebar_resp.width), self.page.key(), |ui| {
            let r = &mut Reveal::new(ui, ("page", self.page.key()));
            match self.page {
                CatalogPage::Overview => self.render_overview_page(ui, r),
                CatalogPage::Buttons => self.render_buttons_page(ui, r),
                CatalogPage::Inputs => self.render_inputs_page(ui, r),
                CatalogPage::Menus => self.render_menus_page(ui, r),
                CatalogPage::Feedback => self.render_feedback_page(ui, r),
                CatalogPage::Data => self.render_data_page(ui, r),
                CatalogPage::Charts => self.render_charts_page(ui, r),
                CatalogPage::Pickers => self.render_pickers_page(ui, r),
                CatalogPage::Cards => self.render_cards_page(ui, r),
                CatalogPage::Lists => self.render_lists_page(ui, r),
                CatalogPage::Overlays => self.render_overlays_page(ui, r),
            }
        });

        ui.scope_builder(UiBuilder::new().max_rect(shell.bottom), |ui| {
            let artists = [TextLink { label: "Rusty UI Core", clickable: true }];
            let album = TextLink { label: "Design System Showcase", clickable: true };
            let cover_img = self.cover_tex.as_ref().map(CardImage::from).unwrap_or(CardImage::None);
            let track = TrackMeta {
                title: "Vibrant Procedural Horizon",
                badge: Some('E'),
                artists: &artists,
                album: Some(album),
                cover: cover_img,
            };
            let out = PlaybackBar::new(&mut self.playback_state)
                .track(Some(track))
                .backdrop_art(Some(&self.kawarp_bg))
                .show(ui);
            if out.toggle_play {
                self.playback_state.playing = !self.playback_state.playing;
            }
            if let Some(pos) = out.seek_to {
                self.playback_state.position = pos;
            }
            if let Some(vol) = out.volume_changed {
                self.playback_state.volume = vol;
            }
        });

        self.overlays(&ctx);
    }
}

// ------------------------------------------------------------------ Global Overlays

impl ShowcaseApp {
    /// Switches page and stamps the change so the entrance cascade replays.
    fn go_to(&mut self, page: CatalogPage, now: f64) {
        if self.page != page {
            self.page = page;
            self.page_since = now;
        }
    }

    fn command_palette(&mut self, ctx: &Context) {
        let mut items = Vec::new();
        for page in CatalogPage::ALL {
            items.push(PaletteItem::new(format!("nav:{}", page.key()), "Navigation", page.label()).icon(page.icon()));
        }
        items.push(PaletteItem::new("theme:dark".to_string(), "Theme", "Switch to Dark Appearance").icon(icon::SPARKLES));
        items.push(PaletteItem::new("theme:light".to_string(), "Theme", "Switch to Light Appearance").icon(icon::SPARKLES));
        for p in rusty_ui::theme::presets::builtin() {
            items.push(PaletteItem::new(format!("preset:{}", p.id), "Presets", format!("Apply preset: {}", p.name)).icon(icon::SPARKLES));
        }

        if let Some(cmd) = self.palette.show(ctx, &items) {
            if let Some(key) = cmd.strip_prefix("nav:") {
                if let Some(page) = CatalogPage::ALL.into_iter().find(|p| p.key() == key) {
                    self.go_to(page, ctx.input(|i| i.time));
                }
            } else if cmd == "theme:dark" {
                ctx.update_theme(|t| t.appearance = Appearance::Dark);
            } else if cmd == "theme:light" {
                ctx.update_theme(|t| t.appearance = Appearance::Light);
            } else if let Some(id) = cmd.strip_prefix("preset:") {
                ctx.set_preset(id);
            }
            self.palette.close();
        }
    }

    fn overlays(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let d = &mut self.demo;
        let mut saved = false;
        Sheet::new("profile-sheet", "Edit profile", &mut d.sheet_open)
            .description("Make changes to your profile here. Click save when you're done.")
            .show_with_footer(
                ctx,
                |ui| {
                    ui.spacing_mut().item_spacing.y = 14.0;
                    Field::new("Name").required(true).show(ui, |ui| {
                        TextField::new(&mut d.name).hint("Ada Lovelace").width(ui.available_width()).show(ui);
                    });
                    Field::new("Email").description("We'll never share it.").show(ui, |ui| {
                        TextField::new(&mut d.email).hint("ada@example.com").width(ui.available_width()).show(ui);
                    });
                    separator_label(ui, "Notifications");
                    SwitchRow::new(&mut d.notify_email, "Email digests").hint(Some("A weekly summary")).show(ui);
                    SwitchRow::new(&mut d.notify_push, "Push notifications").show(ui);
                },
                Some(|ui: &mut Ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::new("Save").show(ui).clicked() {
                        saved = true;
                    }
                    if Button::new("Cancel").ghost().show(ui).clicked() {
                        saved = false;
                        ui.ctx().data_mut(|m| m.insert_temp(Id::unique("showcase-sheet-cancel"), true));
                    }
                }),
            );
        if saved || ctx.data_mut(|m| m.remove_temp::<bool>(Id::unique("showcase-sheet-cancel"))).unwrap_or(false) {
            self.demo.sheet_open = false;
            if saved {
                self.toast = Some(ToastState::new("Profile saved", now));
            }
        }

        if show_toast(ctx, &mut self.toast) {
            self.toast = None;
        }

        if self.show_json_modal {
            ModalDialog::new(Id::unique("custom-preset-modal"), "Load Custom Preset JSON").show(ctx, |ui| {
                ui.label("Paste preset JSON matching the ytm-rs or rusty-ui schema:");
                ui.add_space(6.0);
                TextField::new(&mut self.custom_json_input).multiline(true).width(ui.available_width()).show(ui);
                if let Some(err) = &self.json_error {
                    ui.label(RichText::new(err).color(Color32::from_rgb(255, 99, 99)));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if Pill::new("Apply JSON").primary(true).show(ui).clicked() {
                        match Preset::from_json_str(&self.custom_json_input) {
                            Ok(preset) => {
                                let id = preset.id.clone();
                                ctx.update_theme(|t| {
                                    t.register_preset(preset);
                                });
                                ctx.set_preset(&id);
                                self.show_json_modal = false;
                                self.json_error = None;
                            }
                            Err(err) => self.json_error = Some(format!("Invalid JSON: {err}")),
                        }
                    }
                    if Pill::new("Cancel").show(ui).clicked() {
                        self.show_json_modal = false;
                        self.json_error = None;
                    }
                });
            });
        }

        if self.confirm_open {
            if let Some(confirmed) = confirm_dialog(
                ctx,
                Id::unique("showcase-confirm-dialog"),
                "Apply Recommended Settings?",
                "This action resets all theme overrides to default values.",
                "Apply",
            ) {
                if confirmed {
                    ctx.set_preset("rusty-ui");
                    self.toast = Some(ToastState::new("Settings applied successfully", ctx.input(|i| i.time)));
                }
                self.confirm_open = false;
            }
        }

        if self.destructive_open {
            if let Some(confirmed) = confirm_destructive(
                ctx,
                Id::unique("showcase-destructive-dialog"),
                "Delete Custom Preset?",
                "Are you sure you want to permanently delete this preset? This action cannot be undone.",
                "Delete Preset",
            ) {
                if confirmed {
                    self.toast = Some(ToastState::with_undo("Custom preset deleted", ctx.input(|i| i.time)));
                }
                self.destructive_open = false;
            }
        }

        if self.split_sheet_open {
            let tabs = [
                (0, "General", Icon::glyph(icon::SETTINGS)),
                (1, "Theme & Display", Icon::glyph(icon::SPARKLES)),
                (2, "Audio Controls", Icon::glyph(icon::VOLUME_2)),
            ];
            let frost_glass = &mut self.frost_glass;
            let filter = &self.search_inline;
            SplitModalSheet::new(
                "Showcase Settings",
                &mut self.split_sheet_open,
                &mut self.split_sheet_tab,
                &tabs,
                |ui, tab| {
                    with_settings_filter(ui, filter, |ui| match tab {
                        0 => settings_section(ui, "General Preferences", None, None, |ui| {
                            setting_row(ui, "Launch on Startup", Some("Open studio at login"), |ui| {
                                let mut launch = true;
                                toggle(ui, &mut launch, "Launch");
                            });
                            setting_row(ui, "Hardware Acceleration", Some("Enable OpenGL/WebGPU"), |ui| {
                                let mut hw = true;
                                toggle(ui, &mut hw, "HW");
                            });
                        }),
                        1 => settings_section(ui, "Appearance", None, None, |ui| {
                            setting_row(ui, "Frosted Glass", Some("Blur background elements"), |ui| {
                                toggle(ui, frost_glass, "Glass");
                            });
                        }),
                        _ => settings_section(ui, "Playback Quality", None, None, |ui| {
                            setting_row(ui, "Volume Normalization", Some("ReplayGain 2.0"), |ui| {
                                let mut norm = true;
                                toggle(ui, &mut norm, "Norm");
                            });
                        }),
                    });
                },
            )
            .show(ctx);
        }

        if self.shortcut_modal_open {
            let res = ShortcutRecorderModal::show(ctx, "Record Key Combination", |shortcut| {
                if shortcut.modifiers.is_none() && shortcut.logical_key == Key::Escape {
                    Err("Escape cannot be assigned as a shortcut".to_string())
                } else {
                    Ok(())
                }
            });
            match res {
                ShortcutRecordResult::Recorded(sc) => {
                    self.last_shortcut = Some(sc.format(&egui::ModifierNames::NAMES, false));
                    self.shortcut_modal_open = false;
                }
                ShortcutRecordResult::Canceled | ShortcutRecordResult::Cleared => {
                    self.shortcut_modal_open = false;
                }
                ShortcutRecordResult::Listening => {}
            }
        }
    }
}

// ------------------------------------------------------------------ Page Renderers

impl ShowcaseApp {
    fn render_theme_controls(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(22.0, 14.0);

            ui.vertical(|ui| {
                caption(ui, "PRESET");
                let builtin_presets = rusty_ui::theme::presets::builtin();
                let active = ctx.preset();
                let mut options: Vec<(String, &str)> = builtin_presets.iter().map(|p| (p.id.clone(), p.name.as_str())).collect();
                // A preset loaded from JSON is not built in: list it too so the selector shows it.
                if !options.iter().any(|(id, _)| *id == active.id) {
                    options.push((active.id.clone(), active.name.as_str()));
                }
                let mut selected_id = active.id.clone();
                ui.horizontal(|ui| {
                    if Select::new(&mut selected_id, &options).name("Preset").width(170.0).show(ui).changed() {
                        ctx.set_preset(&selected_id);
                    }
                    if Pill::new("Load JSON…").show(ui).clicked() {
                        self.show_json_modal = true;
                    }
                });
            });

            ui.vertical(|ui| {
                caption(ui, "APPEARANCE");
                let mut app_choice = match ctx.theme_state().appearance {
                    Appearance::System => 0,
                    Appearance::Dark => 1,
                    Appearance::Light => 2,
                };
                let app_options = [(0, "System"), (1, "Dark"), (2, "Light")];
                if SegmentedControl::new(&mut app_choice, &app_options).width(240.0).show(ui).changed() {
                    let new_mode = match app_choice {
                        0 => Appearance::System,
                        1 => Appearance::Dark,
                        _ => Appearance::Light,
                    };
                    ctx.update_theme(|t| t.appearance = new_mode);
                }
            });

            ui.vertical(|ui| {
                caption(ui, "ACCENT");
                ui.horizontal(|ui| {
                    if ColorPicker::new(&mut self.accent_color, "Accent Color").size(28.0).show(ui).changed() {
                        ctx.update_theme(|t| t.accent = self.accent_color);
                    }
                    if Pill::new("Extract from art").show(ui).clicked() {
                        let img = generate_procedural_image(ui.ctx().cumulative_frame_nr() as u32, 64, 64);
                        if let Some(art) = Art::from_color_image(&img) {
                            let extracted = art.accent;
                            self.accent_color = extracted;
                            ctx.update_theme(|t| t.accent = extracted);
                            self.kawarp_bg.set_art(art);
                        }
                    }
                });
            });

            ui.vertical(|ui| {
                caption(ui, "FROSTED GLASS");
                if Toggle::new(&mut self.frost_glass, "Frost Glass").show(ui).changed() {
                    ctx.update_theme(|t| t.glass_enabled = self.frost_glass);
                }
            });

            ui.vertical(|ui| {
                caption(ui, "ANIMATION SPEED");
                let mut speed = ctx.theme_state().anim_speed;
                if Stepper::new(&mut speed, (1.0, 4.0, 0.25), "Anim Speed")
                    .off_sentinel(ANIM_OFF, "Off")
                    .show(ui)
                    .changed()
                {
                    ctx.update_theme(|t| t.anim_speed = speed);
                }
            });
        });
    }

    fn render_overview_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Overview & Themes", "Switch presets, appearance and accent at runtime. Every component follows along."));

        r.next(ui, |ui| demo_panel(ui, "Theme controls", "", |ui| self.render_theme_controls(ui)));

        r.next(ui, |ui| demo_panel(ui, "Built-in presets", "Click a card to activate that preset globally.", |ui| {
            let current_id = ui.ctx().preset().id.clone();
            let cards = Reveal::new(ui, "preset-cards");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                for (i, preset) in rusty_ui::theme::presets::builtin().iter().enumerate() {
                    let resp = cards.at(ui, i, |ui| GalleryCard::new(preset).width(176.0).selected(preset.id == current_id).show(ui));
                    if resp.clicked() {
                        ui.ctx().set_preset(&preset.id);
                    }
                }
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Kawarp backdrop", "Domain-warped, blurred artwork rendered on the GPU.", |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
            let params = KawarpParams {
                time: ui.ctx().input(|i| i.time) as f32,
                blend: 1.0,
                dim: 0.7,
                ..Default::default()
            };
            self.kawarp_bg.paint(ui.painter(), rect, params);
            ui.ctx().request_repaint();
        }));

        r.next(ui, |ui| demo_panel(ui, "Tokens & WCAG contrast", "Contrast ratio of each token against the page background.", |ui| {
            let tokens = ui.tokens();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                let swatches = [
                    ("accent", tokens.accent),
                    ("bg", tokens.bg),
                    ("surface", tokens.surface_fill),
                    ("text", tokens.text),
                    ("text_dim", tokens.text_dim),
                    ("text_faint", tokens.text_faint),
                ];
                for (name, col) in swatches {
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 64.0), Sense::hover());
                    ui.painter().rect_filled(r, 10.0, col);
                    ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0, tokens.glass(0.12)), StrokeKind::Inside);
                    let contrast = rusty_ui::theme::colors::contrast_ratio(col, tokens.bg);
                    let text_col = rusty_ui::theme::colors::on_fill(col);
                    ui.painter().text(r.left_top() + vec2(10.0, 10.0), Align2::LEFT_TOP, name, typography::semibold(12.0), text_col);
                    ui.painter().text(r.left_bottom() + vec2(10.0, -10.0), Align2::LEFT_BOTTOM, format!("{contrast:.1}:1"), typography::regular(11.5), text_col);
                }
            });
        }));
    }

    fn render_buttons_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Buttons & Badges", "Pills, icon buttons, chips and small status elements."));
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| demo_panel(ui, "Buttons", "Six variants, three sizes, icons, loading and disabled states.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (label, v) in [
                    ("Default", ButtonVariant::Default),
                    ("Secondary", ButtonVariant::Secondary),
                    ("Outline", ButtonVariant::Outline),
                    ("Ghost", ButtonVariant::Ghost),
                    ("Destructive", ButtonVariant::Destructive),
                    ("Link", ButtonVariant::Link),
                ] {
                    if Button::new(label).variant(v).show(ui).clicked() {
                        self.toast = Some(ToastState::new(format!("{label} button"), now));
                    }
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                Button::new("Small").small().secondary().show(ui);
                Button::new("Medium").secondary().show(ui);
                Button::new("Large").large().secondary().show(ui);
                ui.add_space(12.0);
                Button::new("New file").icon(lucide::file_plus()).show(ui);
                Button::new("Share").outline().icon(lucide::share()).show(ui);
                Button::icon_only(lucide::pencil(), "Edit").outline().show(ui);
                Button::icon_only(icon::TRASH_2, "Delete").show(ui);
                ui.add_space(12.0);
                let saving = now < self.demo.save_until;
                if Button::new(if saving { "Saving…" } else { "Save changes" })
                    .icon(lucide::save())
                    .loading(saving)
                    .show(ui)
                    .clicked()
                {
                    self.demo.save_until = now + 2.0;
                }
                Button::new("Disabled").disabled(true).show(ui);
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Pill buttons", "Default, primary and hold-to-confirm.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if Pill::new("Default Pill").show(ui).clicked() {
                    self.toast = Some(ToastState::new("Clicked Default Pill", now));
                }
                if Pill::new("Primary Pill").primary(true).show(ui).clicked() {
                    self.toast = Some(ToastState::new("Clicked Primary Pill", now));
                }
                if Pill::new("Hold 1.5s to confirm").hold_to_confirm(1.5, "Release to cancel").show(ui).activated {
                    self.hold_confirmed = true;
                    self.toast = Some(ToastState::new("Hold confirmed!", now));
                }
                if self.hold_confirmed {
                    ui.label(RichText::new("✔ Confirmed").color(ui.tokens().accent));
                }
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Icon buttons & play/pause morph", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let turn_angle = if self.icon_turned { [1.0, 0.0] } else { [0.0, 1.0] };
                if IconButton::new(icon::CHEVRON_RIGHT, "Turn Chevron").turned(Some(turn_angle)).show(ui).clicked() {
                    self.icon_turned = !self.icon_turned;
                }
                IconButton::new(icon::HEART, "Like").show(ui);
                IconButton::new(icon::SHUFFLE, "Shuffle").show(ui);
                if PlayPauseButton::new(self.play_pause_state)
                    .buffering(self.play_pause_buffering)
                    .size(44.0)
                    .show(ui)
                    .clicked()
                {
                    self.play_pause_state = !self.play_pause_state;
                }
                checkbox(ui, &mut self.play_pause_buffering, "Simulate buffering");
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Chips", "All five styles, plus a segmented group.", |ui| {
            let styles = [
                ("Filled", ChipStyle::Filled),
                ("Tonal", ChipStyle::Tonal),
                ("Outline", ChipStyle::Outline),
                ("Underline", ChipStyle::Underline),
                ("Plain", ChipStyle::Plain),
            ];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (idx, (label, style)) in styles.iter().enumerate() {
                    if Chip::new(*label, self.selected_chip_style == idx).style(*style).show(ui).clicked() {
                        self.selected_chip_style = idx;
                    }
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (idx, seg) in [SegmentPos::First, SegmentPos::Middle, SegmentPos::Last].into_iter().enumerate() {
                    let label = ["Day", "Week", "Month"][idx];
                    if Chip::new(label, self.chip_selection == idx).segment(seg).show(ui).clicked() {
                        self.chip_selection = idx;
                    }
                }
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Badges", "Solid, soft and outline, in every intent.", |ui| {
            for variant in [BadgeVariant::Solid, BadgeVariant::Soft, BadgeVariant::Outline] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    Badge::new("Neutral").neutral().variant(variant).show(ui);
                    Badge::new("Accent").variant(variant).show(ui);
                    Badge::new("Info").intent(Intent::Info).variant(variant).show(ui);
                    Badge::new("Paid").intent(Intent::Success).icon(icon::CHECK).variant(variant).show(ui);
                    Badge::new("Pending").intent(Intent::Warning).variant(variant).show(ui);
                    Badge::new("Failed").intent(Intent::Destructive).variant(variant).show(ui);
                });
                ui.add_space(6.0);
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "Badges, avatars & equalizers", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 22.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 36.0), Sense::hover());
                StatusBadge::new(Color32::from_rgb(52, 199, 89)).pulsing(true).show(ui, r.center());

                let (r, _) = ui.allocate_exact_size(vec2(64.0, 36.0), Sense::hover());
                Keycap::new("Ctrl+P").show(ui, r.right_center());

                Avatar::new().name("Ada Lovelace").size(36.0).squircle(true).show(ui);
                Avatar::new().name("Grace Hopper").size(36.0).show(ui);
                PlayingEqualizer::new(self.play_pause_state).size(vec2(24.0, 20.0)).show(ui);
                SpinningDisc::new().radius(20.0).playing(self.play_pause_state).show(ui);
            });
        }));
    }

    fn render_inputs_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Inputs & Audio Controls", "Text entry, toggles, selectors, sliders and a graphic EQ."));

        r.next(ui, |ui| demo_panel(ui, "Text fields & search", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                TextField::new(&mut self.text_single).hint("Single-line text...").width(260.0).show(ui);
                SearchInput::new(&mut self.search_inline).mode(SearchMode::Inline).width(220.0).height(42.0).show(ui);
                SearchInput::new(&mut self.search_command).mode(SearchMode::Command).width(220.0).height(42.0).show(ui);
            });
            ui.add_space(10.0);
            TextField::new(&mut self.text_multi).multiline(true).width(ui.available_width().min(720.0)).show(ui);
        }));

        r.next(ui, |ui| demo_panel(ui, "Toggles & checkboxes", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                Toggle::new(&mut self.toggle_val, "Toggle Switch").show(ui);
                checkbox(ui, &mut self.checkbox_val, "Direct checkbox");
            });
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.set_max_width(520.0);
                SwitchRow::new(&mut self.switch_val, "SwitchRow component").hint(Some("Sub-label explaining the setting")).show(ui);
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Selectors & steppers", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.vertical(|ui| {
                    caption(ui, "AUDIO OUTPUT");
                    let select_options = [(0, "Stereo 2.0"), (1, "Surround 5.1"), (2, "Dolby Atmos")];
                    Select::new(&mut self.select_val, &select_options).name("Audio Output").width(200.0).show(ui);
                });
                ui.vertical(|ui| {
                    caption(ui, "PITCH MULTIPLIER");
                    Stepper::new(&mut self.stepper_val, (0.5, 2.0, 0.25), "Pitch Multiplier").show(ui);
                });
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Sliders", "Unipolar, bipolar with a center detent, and volume.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(28.0, 10.0);
                ui.vertical(|ui| {
                    caption(ui, "PROGRESS");
                    UiSlider::new(&mut self.slider_normal, 0.0..=1.0, "Progress Slider").width(240.0).show(ui);
                });
                ui.vertical(|ui| {
                    caption(ui, "PAN");
                    UiSlider::new(&mut self.slider_bipolar, -10.0..=10.0, "Pan Slider")
                        .fill_from(0.0)
                        .home(0.0)
                        .format(|v| format!("{v:+.1} dB"))
                        .width(240.0)
                        .show(ui);
                });
                ui.vertical(|ui| {
                    caption(ui, "VOLUME");
                    VolumeSlider::new(&mut self.volume_val, "Volume").show(ui);
                });
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "10-band graphic equalizer", "", |ui| {
            let labels = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
            ui.scope(|ui| {
                ui.set_max_width(720.0);
                EqualizerBands::new(&mut self.eq_bands).labels(&labels).max_db(12.0).height(160.0).show(ui);
            });
        }));
    }

    fn render_cards_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Cards & Skeletons", "Carousels, feature tiles, headers and loading states."));

        let arrows = shelf_arrows(ui, "featured-carousel", false);
        let (left, right) = r.next(ui, |ui| shelf_header(ui, "Featured Releases", Some("Weekly selection"), None, Some(arrows)));
        let shelf = Reveal::new(ui, "featured-cards");
        let names = ["Midnight Static", "Glass Gardens", "Copper Skies", "Low Orbit", "Paper Moons", "Signal Fire", "Northbound", "Soft Machines"];
        let textures = &self.card_textures;
        ShelfCarousel::new("featured-carousel", textures.len(), 176.0, |ui| {
            for (i, tex) in textures.iter().enumerate() {
                let links = [TextLink { label: "Artist Band", clickable: true }];
                shelf.at(ui, i, |ui| MediaCard::new(names[i % names.len()], "Album · 2026").image(tex).links(&links).width(176.0).show(ui));
            }
        })
        .nudge(right as i32 - left as i32)
        .gap(16.0)
        .show(ui);
        ui.add_space(24.0);

        r.next(ui, |ui| demo_panel(ui, "Featured, stripe & progress cards", "", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                if let Some(tex) = self.card_textures.first() {
                    FeaturedCard::new("Spotlight Premiere", "Full spectrum audio architecture").image(tex).width(360.0).show(ui);
                }
                StripeTile::new("Heavy Metal & Rock", Color32::from_rgb(255, 60, 90)).width(180.0).show(ui);
                StripeTile::new("Ambient & Chill", Color32::from_rgb(60, 140, 255)).width(180.0).show(ui);
                ProgressCard::new("Downloading Studio FLAC", "42 / 100 MB", 0.42).width(280.0).show(ui);
            });
        }));

        if let Some(tex) = self.card_textures.get(3) {
            r.next(ui, |ui| HeroHeader::new("PLAYLIST", "Deep Focus & Flow", "Curated by Rusty UI Team")
                .cover(tex)
                .description(Some("High performance generative waveforms designed for focus and productivity."))
                .show(ui, |ui| {
                    if Pill::new("Play").primary(true).show(ui).clicked() {
                        self.toast = Some(ToastState::new("Playing playlist", ui.ctx().input(|i| i.time)));
                    }
                }));
            ui.add_space(20.0);
        }

        r.next(ui, |ui| demo_panel(ui, "Skeletons & morph loader", "", |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 140.0).clamp(200.0, 520.0));
                    caption(ui, "SKELETON ROWS");
                    Skeleton::new(3).rows(ui);
                });
                ui.add_space(40.0);
                ui.vertical(|ui| {
                    caption(ui, "MORPH LOADER");
                    ui.add_space(8.0);
                    MorphLoader::new().size(40.0).show(ui);
                });
            });
        }));
    }

    fn render_lists_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(
            ui,
            "Lists & Drag-and-Drop",
            "5,000 virtualized rows, accent-insensitive filtering ('ete' finds 'Été') and Shift/Ctrl multi-select.",
        ));

        r.next(ui, |ui| inline_filter_box(ui, &mut self.list_filter, Some(&format!("{} items", self.list_items.len()))));
        ui.add_space(10.0);

        let folded_q = fold_diacritics(&self.list_filter);
        let filtered_indices: Vec<usize> = self
            .list_items
            .iter()
            .enumerate()
            .filter(|(_, item)| folded_q.is_empty() || fold_diacritics(item).contains(&folded_q))
            .map(|(i, _)| i)
            .collect();

        let row_h = ui.preset().app.row_look.height.max(40.0);
        let list_id = Id::unique("showcase-dnd-list");
        let list_h = (ui.available_height() - 20.0).clamp(320.0, 560.0);
        let (list_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), list_h), Sense::hover());
        let t = ui.tokens();
        ui.painter().rect_stroke(list_rect, 12.0, Stroke::new(1.0, t.glass(0.08)), StrokeKind::Inside);

        ui.scope_builder(UiBuilder::new().max_rect(list_rect.shrink(6.0)), |ui| {
            let top_cursor = ui.cursor().top();
            if let Some(d) = self.row_drag.as_ref() {
                if d.list == list_id && !ui.input(|i| i.pointer.primary_down()) {
                    let pointer_y = ui.input(|i| i.pointer.latest_pos()).map(|p| p.y).unwrap_or(top_cursor);
                    let target_idx = ((pointer_y - top_cursor) / row_h).round().max(0.0) as usize;
                    let from = d.from;
                    if from < self.list_items.len() {
                        let item = self.list_items.remove(from);
                        let insert_at = if target_idx > from { target_idx.saturating_sub(1) } else { target_idx };
                        self.list_items.insert(insert_at.min(self.list_items.len()), item);
                    }
                    self.row_drag = None;
                }
            }

            ScrollArea::vertical().id_salt("showcase-list").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let rows = Reveal::new(ui, "list-rows");
                visible_rows(ui, filtered_indices.len(), row_h, |ui, display_idx| rows.at(ui, display_idx, |ui| {
                    let Some(&original_idx) = filtered_indices.get(display_idx) else { return };
                    let title = &self.list_items[original_idx];
                    let is_sel = self.list_selection.is_selected(original_idx);
                    grip(ui, &mut self.row_drag, list_id, original_idx, title, row_h);
                    let resp = MediaRow::new(title)
                        .index(original_idx + 1)
                        .selected(Some(is_sel))
                        .secondary(&["Master Suite", "FLAC 96kHz/24bit"])
                        .duration(180.0 + (original_idx % 120) as f32)
                        .show(ui);
                    if resp.clicked {
                        let mods = ui.input(|i| i.modifiers);
                        if mods.ctrl || mods.command {
                            self.list_selection.toggle(original_idx);
                        } else if mods.shift {
                            let anchor = self.list_selection.anchor.unwrap_or(0);
                            let (lo, hi) = if anchor < original_idx { (anchor, original_idx) } else { (original_idx, anchor) };
                            for k in lo..=hi {
                                self.list_selection.selected.insert(k);
                            }
                        } else {
                            self.list_selection.clear();
                            self.list_selection.toggle(original_idx);
                            self.list_selection.anchor = Some(original_idx);
                        }
                    }
                }));
            });
        });

        carry(ui, &mut self.row_drag, list_id, |ui, item| {
            ui.label(RichText::new(format!("Moving: {item}")).color(ui.tokens().accent));
        });

        let sel_count = self.list_selection.selected.len();
        if sel_count > 0 {
            let out = FloatingActionBar::new(sel_count)
                .count_label(format!("{sel_count} selected"))
                .action(BatchAction::new(0, "Play next", icon::PLAY).primary(true))
                .action(BatchAction::new(1, "Add to playlist", icon::LIST_PLUS))
                .action(BatchAction::new(2, "Remove", icon::TRASH_2))
                .show(ui.ctx(), list_rect, 24.0);

            if let Some(act) = out.action_clicked {
                let now = ui.ctx().input(|i| i.time);
                match act {
                    0 => self.toast = Some(ToastState::new(format!("Playing {sel_count} tracks"), now)),
                    1 => self.toast = Some(ToastState::new(format!("Added {sel_count} tracks to playlist"), now)),
                    _ => {
                        let to_remove = self.list_selection.selected.clone();
                        self.list_items = self.list_items.iter().enumerate().filter(|(i, _)| !to_remove.contains(i)).map(|(_, v)| v.clone()).collect();
                        self.list_selection.clear();
                        self.toast = Some(ToastState::with_undo("Items removed from list", now));
                    }
                }
            }
        }
    }

    fn render_overlays_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Overlays & Modals", "Menus, dialogs, sheets, shortcut recording and toasts."));
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| demo_panel(ui, "Triggers", "Each button opens a different overlay.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                let menu_resp = Pill::new("Right-click for menu").show(ui).response;
                right_click_menu(&menu_resp).show(|ui| {
                    menu_body(ui, 200.0);
                    if menu_action(ui, Some(icon::PLAY), "Play now") {
                        self.toast = Some(ToastState::new("Triggered Play Now", now));
                    }
                    if menu_action(ui, Some(icon::HEART), "Add to favorites") {
                        self.toast = Some(ToastState::new("Added to Favorites", now));
                    }
                    menu_divider(ui);
                    menu_choice(ui, "High fidelity", true);
                });
                if Pill::new("Confirm dialog").show(ui).clicked() {
                    self.confirm_open = true;
                }
                if Pill::new("Destructive dialog").show(ui).clicked() {
                    self.destructive_open = true;
                }
                if Pill::new("Split settings sheet").show(ui).clicked() {
                    self.split_sheet_open = true;
                }
                if Pill::new("Record shortcut").show(ui).clicked() {
                    self.shortcut_modal_open = true;
                }
                if Pill::new("Toast with undo").primary(true).show(ui).clicked() {
                    self.toast = Some(ToastState::with_undo("Operation succeeded", now));
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let trigger = Button::new("Popover").outline().trailing_icon(icon::CHEVRON_DOWN).show(ui);
                let d = &mut self.demo;
                Popover::new(&trigger).width(300.0).show(|ui| {
                    ui.label(RichText::new("Playback").font(typography::semibold(15.0)));
                    ui.label(RichText::new("Clicks inside keep the popover open.").font(typography::regular(12.5)).color(ui.tokens().text_dim));
                    ui.add_space(10.0);
                    Field::new("Display name").show(ui, |ui| {
                        TextField::new(&mut d.pop_name).width(ui.available_width()).show(ui);
                    });
                    ui.add_space(6.0);
                    caption(ui, "VOLUME");
                    UiSlider::new(&mut d.pop_volume, 0.0..=1.0, "Volume").width(ui.available_width()).show(ui);
                    ui.add_space(6.0);
                    SwitchRow::new(&mut d.pop_notify, "Notify on track change").show(ui);
                });
                if Button::new("Open sheet").icon(lucide::panel_left()).show(ui).clicked() {
                    self.demo.sheet_open = true;
                }
            });
            if let Some(sc) = &self.last_shortcut {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Recorded shortcut:").color(ui.tokens().text_dim));
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 28.0), Sense::hover());
                    Keycap::new(sc).show(ui, r.right_center());
                });
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "MiniMarkdown", "Lightweight rich text rendering.", |ui| {
            let sample_md = "### Welcome to Rusty UI\nThis is **bold text**, `inline code`, and a [clickable link](https://github.com).\n- Fast & responsive\n- Dual-Kawase frosted glass\n- Smooth spring physics";
            let blocks = MiniMarkdown::parse(sample_md);
            MiniMarkdown::show(ui, &blocks, 14.0);
        }));
    }
}

// ------------------------------------------------------------------ Menus, Feedback, Data pages

/// One row of the demo invoices table.
struct Invoice {
    id: String,
    customer: &'static str,
    status: (&'static str, Intent),
    method: &'static str,
    amount: f32,
}

/// State for the menus, feedback, data and overlay demos.
struct Demos {
    status_bar: bool,
    line_numbers: bool,
    density: usize,
    zoom: usize,
    tab: usize,
    tab_pills: usize,
    crumb: usize,
    page: usize,
    alert_open: bool,
    save_until: f64,
    name: String,
    email: String,
    plan: usize,
    contact: usize,
    submitted: bool,
    faq: Option<usize>,
    sort: Option<TableSort>,
    selected: Option<usize>,
    table_page: usize,
    invoices: Vec<Invoice>,
    sheet_open: bool,
    pop_name: String,
    pop_volume: f32,
    pop_notify: bool,
    notify_email: bool,
    notify_push: bool,
    chart_seed: u32,
    chart_smooth: bool,
    chart_points: bool,
    bars_stacked: bool,
    donut_pie: usize,
    framework: Option<&'static str>,
    timezone: Option<usize>,
    due: Option<Date>,
    trip: DateRange,
    inline_day: Option<Date>,
    bio: String,
    marks: Vec<u8>,
    align: Option<u8>,
    view: Option<u8>,
    panes: [f32; 3],
    split: [f32; 2],
}

impl Demos {
    fn new() -> Self {
        const CUSTOMERS: [&str; 8] = ["Olivia Martin", "Jackson Lee", "Isabella Nguyen", "William Kim", "Sofia Davis", "Liam Johnson", "Emma Brown", "Noah Wilson"];
        const STATUS: [(&str, Intent); 4] = [("Paid", Intent::Success), ("Pending", Intent::Warning), ("Unpaid", Intent::Info), ("Failed", Intent::Destructive)];
        const METHODS: [&str; 3] = ["Credit card", "PayPal", "Bank transfer"];
        let invoices = (0..42u32)
            .map(|i| Invoice {
                id: format!("INV-{:04}", 1001 + i),
                customer: CUSTOMERS[(i * 5 % 8) as usize],
                status: STATUS[(i * 7 % 11 % 4) as usize],
                method: METHODS[(i % 3) as usize],
                amount: ((i * 7919 % 1000) as f32) * 1.37 + 25.0,
            })
            .collect();
        Self {
            status_bar: true,
            line_numbers: false,
            density: 1,
            zoom: 1,
            tab: 0,
            tab_pills: 0,
            crumb: 3,
            page: 4,
            alert_open: true,
            save_until: 0.0,
            name: String::new(),
            email: String::new(),
            plan: 1,
            contact: 0,
            submitted: false,
            faq: Some(0),
            sort: None,
            selected: None,
            table_page: 0,
            invoices,
            sheet_open: false,
            pop_name: "Ada".to_string(),
            pop_volume: 0.6,
            pop_notify: true,
            notify_email: true,
            notify_push: false,
            chart_seed: 0,
            chart_smooth: true,
            chart_points: false,
            bars_stacked: false,
            donut_pie: 0,
            framework: None,
            timezone: None,
            due: None,
            trip: {
                let today = Date::today();
                DateRange::new(today.add_days(-3), today.add_days(4))
            },
            inline_day: Some(Date::today()),
            bio: String::new(),
            marks: vec![0],
            align: Some(0),
            view: Some(1),
            panes: [0.22, 0.5, 0.28],
            split: [0.65, 0.35],
        }
    }
}

impl ShowcaseApp {
    fn render_menus_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Menus & Navigation", "Dropdowns with shortcuts, checkboxes, radios and submenus, a desktop menu bar, tabs, breadcrumbs and pagination."));
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| demo_panel(ui, "Dropdown menu", "Labels, shortcut hints, toggles, radio groups, submenus and a destructive action.", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let d = &mut self.demo;
                let mut picked: Option<&str> = None;
                DropdownMenu::new("Options").width(240.0).show(ui, |ui| {
                    menu_label(ui, "My account");
                    if MenuItem::new("Profile").icon(icon::USER).shortcut("Ctrl+P").show(ui) {
                        picked = Some("Profile");
                    }
                    if MenuItem::new("Settings").icon(icon::SETTINGS).shortcut("Ctrl+,").show(ui) {
                        picked = Some("Settings");
                    }
                    if MenuItem::new("Keyboard shortcuts").icon(lucide::keyboard()).shortcut("Ctrl+/").show(ui) {
                        picked = Some("Keyboard shortcuts");
                    }
                    menu_divider(ui);
                    menu_label(ui, "View");
                    menu_checkbox(ui, &mut d.status_bar, "Status bar");
                    menu_checkbox(ui, &mut d.line_numbers, "Line numbers");
                    menu_submenu(ui, Some(lucide::layout_grid()), "Density", 180.0, |ui| {
                        menu_radio(ui, &mut d.density, 0, "Compact");
                        menu_radio(ui, &mut d.density, 1, "Comfortable");
                        menu_radio(ui, &mut d.density, 2, "Spacious");
                    });
                    menu_submenu(ui, Some(lucide::share()), "Share", 180.0, |ui| {
                        if MenuItem::new("Copy link").icon(icon::LINK).show(ui) {
                            picked = Some("Copy link");
                        }
                        if MenuItem::new("Email").icon(lucide::mail()).show(ui) {
                            picked = Some("Email");
                        }
                    });
                    menu_divider(ui);
                    MenuItem::new("API (coming soon)").icon(lucide::circle_help()).disabled(true).show(ui);
                    if MenuItem::new("Log out").icon(icon::LOG_OUT).shortcut("Shift+Ctrl+Q").show(ui) {
                        picked = Some("Log out");
                    }
                    if MenuItem::new("Delete project").icon(icon::TRASH_2).destructive(true).show(ui) {
                        picked = Some("Delete project");
                    }
                });

                DropdownMenu::from_button(Button::icon_only(lucide::ellipsis(), "More actions").outline())
                    .width(200.0)
                    .show(ui, |ui| {
                        if MenuItem::new("Edit").icon(lucide::pencil()).shortcut("E").show(ui) {
                            picked = Some("Edit");
                        }
                        if MenuItem::new("Duplicate").icon(icon::COPY).shortcut("Ctrl+D").show(ui) {
                            picked = Some("Duplicate");
                        }
                        menu_divider(ui);
                        if MenuItem::new("Archive").icon(lucide::inbox()).show(ui) {
                            picked = Some("Archive");
                        }
                    });

                let density = ["Compact", "Comfortable", "Spacious"][d.density];
                ui.label(
                    RichText::new(format!(
                        "Status bar: {} · Line numbers: {} · Density: {density}",
                        if d.status_bar { "on" } else { "off" },
                        if d.line_numbers { "on" } else { "off" },
                    ))
                    .font(typography::regular(12.5))
                    .color(ui.tokens().text_dim),
                );
                if let Some(p) = picked {
                    self.toast = Some(ToastState::new(format!("Menu: {p}"), now));
                }
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Menu bar", "Desktop-style menus: once one is open, hovering another title switches to it.", |ui| {
            let d = &mut self.demo;
            let mut picked: Option<&str> = None;
            let t = ui.tokens();
            Frame::new().fill(t.glass(0.04)).corner_radius(8).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                MenuBar::new("showcase-menubar").show(ui, |bar| {
                    bar.menu("File", 230.0, |ui| {
                        if MenuItem::new("New file").icon(lucide::file_plus()).shortcut("Ctrl+N").show(ui) { picked = Some("New file"); }
                        if MenuItem::new("New folder").icon(lucide::folder_plus()).shortcut("Shift+Ctrl+N").show(ui) { picked = Some("New folder"); }
                        if MenuItem::new("Open…").icon(icon::FOLDER_OPEN).shortcut("Ctrl+O").show(ui) { picked = Some("Open"); }
                        menu_divider(ui);
                        if MenuItem::new("Save").icon(lucide::save()).shortcut("Ctrl+S").show(ui) { picked = Some("Save"); }
                        menu_divider(ui);
                        if MenuItem::new("Quit").shortcut("Ctrl+Q").show(ui) { picked = Some("Quit"); }
                    });
                    bar.menu("Edit", 220.0, |ui| {
                        if MenuItem::new("Undo").icon(lucide::undo()).shortcut("Ctrl+Z").show(ui) { picked = Some("Undo"); }
                        if MenuItem::new("Redo").icon(lucide::redo()).shortcut("Ctrl+Y").show(ui) { picked = Some("Redo"); }
                        menu_divider(ui);
                        if MenuItem::new("Copy").icon(icon::COPY).shortcut("Ctrl+C").show(ui) { picked = Some("Copy"); }
                        MenuItem::new("Paste").shortcut("Ctrl+V").disabled(true).show(ui);
                    });
                    bar.menu("View", 220.0, |ui| {
                        menu_checkbox(ui, &mut d.status_bar, "Status bar");
                        menu_checkbox(ui, &mut d.line_numbers, "Line numbers");
                        menu_divider(ui);
                        menu_submenu(ui, None::<Icon>, "Zoom", 160.0, |ui| {
                            menu_radio(ui, &mut d.zoom, 0, "90%");
                            menu_radio(ui, &mut d.zoom, 1, "100%");
                            menu_radio(ui, &mut d.zoom, 2, "125%");
                        });
                    });
                    bar.menu("Help", 220.0, |ui| {
                        if MenuItem::new("Documentation").icon(lucide::circle_help()).shortcut("F1").show(ui) { picked = Some("Documentation"); }
                        if MenuItem::new("About Rusty UI").icon(lucide::info()).show(ui) { picked = Some("About"); }
                    });
                });
            });
            if let Some(p) = picked {
                self.toast = Some(ToastState::new(format!("Menu bar: {p}"), now));
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "Tabs", "Underline and pill variants with a gliding indicator.", |ui| {
            let d = &mut self.demo;
            let tabs = [(0, "Overview"), (1, "Analytics"), (2, "Reports"), (3, "Notifications")];
            Tabs::new(&mut d.tab, &tabs).show(ui);
            ui.add_space(12.0);
            let body = [
                "Your workspace at a glance: 12 projects, 248 assets, 3 collaborators.",
                "Traffic grew 18% this week. Most visits come from the desktop app.",
                "Monthly reports are generated on the first day of each month.",
                "You have 4 unread notifications.",
            ];
            ui.label(RichText::new(body[d.tab]).color(ui.tokens().text_dim));
            ui.add_space(18.0);
            let pills = [(0, "Day"), (1, "Week"), (2, "Month"), (3, "Year")];
            Tabs::new(&mut d.tab_pills, &pills).pills().show(ui);
        }));

        r.next(ui, |ui| demo_panel(ui, "Breadcrumb & pagination", "", |ui| {
            let d = &mut self.demo;
            let crumbs = ["Home", "Library", "Albums", "Glass Gardens"];
            if let Some(i) = Breadcrumb::new(&crumbs[..=d.crumb]).show(ui) {
                d.crumb = i;
            }
            if d.crumb < 3 && Button::new("Back to Glass Gardens").link().small().show(ui).clicked() {
                d.crumb = 3;
            }
            ui.add_space(14.0);
            Pagination::new(&mut d.page, 20).show(ui);
            ui.label(RichText::new(format!("Page {} of 20", d.page + 1)).font(typography::regular(12.5)).color(ui.tokens().text_dim));
        }));
    }

    fn render_feedback_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Feedback", "Alerts, badges, progress, spinners and empty states."));
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| demo_panel(ui, "Alerts", "Four intents; the last one can be dismissed.", |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            Alert::new("Heads up!").description("You can add components to your app using the prelude.").intent(Intent::Info).show(ui);
            Alert::new("Payment received").description("Invoice INV-1042 was paid in full.").intent(Intent::Success).show(ui);
            Alert::new("Storage almost full").description("You've used 92% of your 10 GB. Free some space or upgrade.").intent(Intent::Warning).show(ui);
            let d = &mut self.demo;
            if d.alert_open {
                if Alert::new("Sync failed").description("We couldn't reach the server. Your changes are saved locally.").intent(Intent::Destructive).dismissible(true).show(ui).dismissed {
                    d.alert_open = false;
                }
            } else if Button::new("Restore dismissed alert").outline().small().show(ui).clicked() {
                d.alert_open = true;
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "Progress & loading", "", |ui| {
            let k = ((now * 0.12) % 1.0) as f32;
            ui.ctx().request_repaint();
            caption(ui, "UPLOADING ASSETS");
            ui.scope(|ui| {
                ui.set_max_width(520.0);
                ProgressBar::new(k).show_percentage(true).show(ui);
                ui.add_space(12.0);
                caption(ui, "INDETERMINATE");
                ProgressBar::indeterminate().show(ui);
                ui.add_space(12.0);
                caption(ui, "INTENTS");
                ProgressBar::new(0.82).intent(Intent::Success).show(ui);
                ui.add_space(6.0);
                ProgressBar::new(0.55).intent(Intent::Warning).show(ui);
                ui.add_space(6.0);
                ProgressBar::new(0.28).intent(Intent::Destructive).show(ui);
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                Spinner::new().size(16.0).show(ui);
                Spinner::new().size(24.0).show(ui);
                Spinner::new().size(32.0).color(ui.tokens().text_dim).show(ui);
                let saving = now < self.demo.save_until;
                if Button::new(if saving { "Please wait" } else { "Click to load" })
                    .secondary()
                    .loading(saving)
                    .show(ui)
                    .clicked()
                {
                    self.demo.save_until = now + 2.0;
                }
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Empty state", "", |ui| {
            let mut action = None;
            EmptyState::new(lucide::inbox(), "No messages yet")
                .description("When teammates mention you or share a project, it will show up here.")
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::new("Compose").icon(lucide::plus()).show(ui).clicked() {
                        action = Some("Compose");
                    }
                    if Button::new("Import").outline().show(ui).clicked() {
                        action = Some("Import");
                    }
                });
            if let Some(a) = action {
                self.toast = Some(ToastState::new(a, now));
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "Separators", "", |ui| {
            ui.scope(|ui| {
                ui.set_max_width(420.0);
                Button::new("Continue with email").icon(lucide::mail()).show(ui);
                ui.add_space(6.0);
                separator_label(ui, "or continue with");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    Button::new("GitHub").outline().icon(icon::LINK).show(ui);
                    Button::new("Single sign-on").outline().icon(lucide::log_in()).show(ui);
                });
            });
        }));
    }

    fn render_charts_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Charts", "Line, area, bar and donut charts, sparklines and KPI cards. Shuffle the data to watch them glide."));
        let d = &mut self.demo;
        // Deterministic "random" data, so a shuffle always lands on the same figures.
        let wave = |seed: u32, i: usize, base: f32, amp: f32| {
            let x = (i as u32).wrapping_mul(2_654_435_761).wrapping_add(seed.wrapping_mul(40_503)) % 1000;
            base + i as f32 * amp * 0.18 + (x as f32 / 1000.0 - 0.5) * amp
        };
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let desktop: Vec<f32> = (0..12).map(|i| wave(d.chart_seed, i, 180.0, 70.0).round()).collect();
        let mobile: Vec<f32> = (0..12).map(|i| wave(d.chart_seed + 7, i, 110.0, 50.0).round()).collect();
        let target = [230.0; 12];

        r.next(ui, |ui| {
            let w = ui.available_width();
            let cols = if w > 820.0 { 4 } else { 2 };
            let card_w = (w - 12.0 * (cols as f32 - 1.0)) / cols as f32;
            let visitors = format!("{:.0}", desktop.iter().chain(&mobile).sum::<f32>());
            let cards = [
                StatCard::new("Visitors", &visitors).icon(icon::USERS).delta("+14.2%").sparkline(&desktop),
                StatCard::new("Conversion", "3.42%").icon(lucide::trending_up()).delta("+0.8%").sparkline(&mobile),
                StatCard::new("Bounce rate", "41.3%").icon(lucide::undo()).delta("+2.1%").lower_is_better().sparkline(&desktop[6..]),
                StatCard::new("Avg. session", "4m 12s").icon(lucide::clock()).caption("Last 30 days"),
            ];
            let mut cards = cards.into_iter().peekable();
            while cards.peek().is_some() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for card in cards.by_ref().take(cols) {
                        card.width(card_w).show(ui);
                    }
                });
                ui.add_space(12.0);
            }
        });

        r.next(ui, |ui| demo_panel(ui, "Line & area", "Hover for a readout. Monotone curves never overshoot the data.", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if Button::new("Shuffle data").outline().small().icon(icon::SHUFFLE).show(ui).clicked() {
                    d.chart_seed = d.chart_seed.wrapping_add(1);
                }
                ui.add_space(12.0);
                let dim = ui.tokens().text_dim;
                for (on, label) in [(&mut d.chart_smooth, "Smooth"), (&mut d.chart_points, "Points")] {
                    toggle(ui, on, label);
                    ui.label(RichText::new(label).color(dim));
                    ui.add_space(8.0);
                }
            });
            ui.add_space(10.0);
            let mut chart = LineChart::new("showcase-line", &MONTHS)
                .series(Series::new("Desktop", &desktop).area())
                .series(Series::new("Mobile", &mobile).area())
                .series(Series::new("Target", &target).dashed())
                .points(d.chart_points)
                .height(280.0);
            if !d.chart_smooth {
                chart = chart.straight();
            }
            chart.show(ui);
        }));

        r.next(ui, |ui| demo_panel(ui, "Bar chart", "Grouped or stacked; bars rise in one after another.", |ui| {
            SegmentedControl::new(&mut d.bars_stacked, &[(false, "Grouped"), (true, "Stacked")]).width(220.0).height(32.0).show(ui);
            ui.add_space(10.0);
            let mut bars = BarChart::new("showcase-bars", &MONTHS[..6])
                .series(Series::new("Desktop", &desktop[..6]))
                .series(Series::new("Mobile", &mobile[..6]))
                .height(260.0);
            if d.bars_stacked {
                bars = bars.stacked();
            }
            bars.show(ui);
        }));

        r.next(ui, |ui| demo_panel(ui, "Donut & sparklines", "Hover a slice. Sparklines fit inside rows and tables.", |ui| {
            let browsers = [
                ("Chrome", wave(d.chart_seed, 1, 275.0, 60.0)),
                ("Safari", wave(d.chart_seed, 2, 200.0, 50.0)),
                ("Firefox", wave(d.chart_seed, 3, 187.0, 40.0)),
                ("Edge", wave(d.chart_seed, 4, 173.0, 40.0)),
                ("Other", wave(d.chart_seed, 5, 90.0, 30.0)),
            ];
            let total = compact_number(browsers.iter().map(|b| b.1).sum());
            let wide = ui.available_width() > 760.0;
            let layout = if wide { Layout::left_to_right(Align::Min) } else { Layout::top_down(Align::Min) };
            ui.with_layout(layout, |ui| {
                let half = if wide { (ui.available_width() - 24.0) / 2.0 } else { ui.available_width() };
                ui.allocate_ui_with_layout(vec2(half, 220.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(half);
                    SegmentedControl::new(&mut d.donut_pie, &[(0, "Donut"), (1, "Pie")]).width(160.0).height(30.0).show(ui);
                    ui.add_space(12.0);
                    let donut = DonutChart::new("showcase-donut", &browsers).size(170.0);
                    if d.donut_pie == 0 { donut.center(&total, "Visitors") } else { donut.thickness(1.0) }.show(ui);
                });
                ui.add_space(24.0);
                ui.allocate_ui_with_layout(vec2(half, 220.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(half);
                    ui.add_space(42.0);
                    let t = ui.tokens();
                    for (i, (name, values)) in [("api.acme.dev", &desktop), ("www.acme.dev", &mobile), ("docs.acme.dev", &desktop)].into_iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.set_min_height(44.0);
                            ui.label(RichText::new(name).font(typography::semibold(13.0)).color(t.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let slice: &[f32] = if i == 2 { &values[4..] } else { values };
                                let last = slice.last().copied().unwrap_or_default();
                                ui.label(RichText::new(format!("{last:.0} req/s")).font(typography::regular(12.0)).color(t.text_dim));
                                Sparkline::new(slice).id_salt(("row", i)).color(chart_color(ui, i)).area().size(vec2(120.0, 30.0)).show(ui);
                            });
                        });
                    }
                });
            });
        }));
    }

    fn render_pickers_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Pickers & Layout", "Combobox, date pickers, calendar, textarea, toggle groups, hover cards and resizable panels."));
        let d = &mut self.demo;
        let dim = ui.tokens().text_dim;

        r.next(ui, |ui| demo_panel(ui, "Combobox", "Type to filter (fuzzy, accent-insensitive), arrows to move, Enter to pick.", |ui| {
            const FRAMEWORKS: [(&str, &str); 6] =
                [("next", "Next.js"), ("svelte", "SvelteKit"), ("nuxt", "Nuxt.js"), ("remix", "Remix"), ("astro", "Astro"), ("leptos", "Leptos")];
            const ZONES: [&str; 14] = [
                "America/Asuncion", "America/Bogota", "America/Buenos_Aires", "America/Mexico_City", "America/New_York",
                "America/Santiago", "America/São_Paulo", "Europe/Berlin", "Europe/London", "Europe/Madrid", "Asia/Tokyo",
                "Asia/Kolkata", "Australia/Sydney", "Pacific/Auckland",
            ];
            let zones: Vec<(usize, &str)> = ZONES.iter().copied().enumerate().collect();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 10.0);
                Combobox::new("framework", &mut d.framework, &FRAMEWORKS)
                    .placeholder("Select framework…")
                    .search_hint("Search framework…")
                    .empty_text("No framework found.")
                    .show(ui);
                Combobox::new("timezone", &mut d.timezone, &zones)
                    .placeholder("Time zone")
                    .icon(icon::COMPASS)
                    .width(280.0)
                    .show(ui);
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Date pickers & calendar", "Pick a day, or a range with two clicks. Months slide as you page.", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 10.0);
                DatePicker::new("due", &mut d.due).placeholder("Due date").show(ui);
                DatePicker::range("trip", &mut d.trip).show(ui);
                if let Some(n) = d.trip.days() {
                    ui.label(RichText::new(format!("{n} days")).color(dim));
                }
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                Frame::new()
                    .stroke(Stroke::new(1.0, ui.tokens().glass(0.10)))
                    .corner_radius(12)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        Calendar::new("inline", &mut d.inline_day).monday_first(true).show(ui);
                    });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    let picked = d.inline_day.map_or("Nothing selected".to_string(), |day| day.format());
                    ui.label(RichText::new(picked).font(typography::semibold(15.0)).color(ui.tokens().text));
                    ui.label(RichText::new("Weeks start on Monday here.").color(dim));
                });
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Textarea", "Grows with its content up to six rows, then scrolls.", |ui| {
            ui.scope(|ui| {
                ui.set_max_width(560.0);
                Field::new("Bio").description("Shown on your public profile.").show(ui, |ui| {
                    Textarea::new(&mut d.bio).hint("Tell us a little about yourself").rows(3, 6).max_chars(160).show(ui);
                });
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Toggle groups", "Formatting toggles independently; alignment and view allow one at a time.", |ui| {
            let marks = [
                ToggleItem::icon(0u8, lucide::bold(), "Bold"),
                ToggleItem::icon(1, lucide::italic(), "Italic"),
                ToggleItem::icon(2, lucide::underline(), "Underline"),
            ];
            let aligns = [
                ToggleItem::icon(0u8, lucide::align_left(), "Align left"),
                ToggleItem::icon(1, lucide::align_center(), "Align center"),
                ToggleItem::icon(2, lucide::align_right(), "Align right"),
            ];
            let views = [
                ToggleItem::text(0u8, "Grid").with_icon(lucide::layout_grid()),
                ToggleItem::text(1, "List").with_icon(lucide::list()),
            ];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 10.0);
                ToggleGroup::multiple(&mut d.marks, &marks).show(ui);
                ToggleGroup::single(&mut d.align, &aligns).outline().show(ui);
                ToggleGroup::single(&mut d.view, &views).outline().small().show(ui);
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Hover card", "Rest the pointer on the handle; you can move onto the card.", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Built by").color(dim));
                let handle = ui.add(Label::new(RichText::new("@rusty-ui").color(ui.tokens().readable_accent()).underline()).sense(Sense::hover()));
                HoverCard::new(&handle).width(320.0).show(|ui| {
                    ui.horizontal(|ui| {
                        Avatar::new().name("Rusty UI").size(44.0).show(ui);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new("@rusty-ui").font(typography::semibold(14.0)).color(ui.tokens().text));
                            ui.label(RichText::new("A shadcn-style component kit for egui desktop apps.").color(ui.tokens().text_dim));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                rusty_ui::utils::icons::icon_at(ui, ui.cursor().min + vec2(7.0, 8.0), lucide::calendar(), 13.0, ui.tokens().text_faint);
                                ui.add_space(18.0);
                                ui.label(RichText::new("Joined December 2026").font(typography::regular(12.0)).color(ui.tokens().text_faint));
                            });
                        });
                    });
                });
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Resizable panels", "Drag a divider; double-click it to split its panels evenly.", |ui| {
            let t = ui.tokens();
            Frame::new().stroke(Stroke::new(1.0, t.glass(0.10))).corner_radius(12).show(ui, |ui| {
                let panes = &mut d.panes;
                let split = &mut d.split;
                Resizable::horizontal("editor", panes).height(300.0).min_size(120.0).with_grip(true).show(ui, |ui, i| match i {
                    1 => {
                        Resizable::vertical("editor-split", split).min_size(60.0).show(ui, |ui, j| {
                            let label = if j == 0 { "Editor" } else { "Terminal" };
                            pane(ui, label);
                        });
                    }
                    0 => pane(ui, "Files"),
                    _ => pane(ui, "Preview"),
                });
            });
            let p = &d.panes;
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{:.0}% · {:.0}% · {:.0}%", p[0] * 100.0, p[1] * 100.0, p[2] * 100.0)).color(dim));
        }));
    }

    fn render_data_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Data & Forms", "Validated fields, radio groups, an accordion and a sortable, paginated data table."));
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| demo_panel(ui, "Create account", "Submit with empty fields to see validation.", |ui| {
            let d = &mut self.demo;
            let name_err = (d.submitted && d.name.trim().is_empty()).then_some("Name is required.");
            let email_err = (d.submitted && !d.email.contains('@')).then_some("Enter a valid email address.");
            let mut submit = false;
            ui.scope(|ui| {
                ui.set_max_width(560.0);
                ui.spacing_mut().item_spacing.y = 16.0;
                Field::new("Full name").required(true).error(name_err).show(ui, |ui| {
                    TextField::new(&mut d.name).hint("Ada Lovelace").width(ui.available_width()).show(ui);
                });
                Field::new("Email").required(true).description("We'll send a confirmation link.").error(email_err).show(ui, |ui| {
                    TextField::new(&mut d.email).hint("ada@example.com").width(ui.available_width()).show(ui);
                });
                Field::new("Plan").show(ui, |ui| {
                    let plans = [(0, "Starter"), (1, "Pro"), (2, "Team")];
                    RadioGroup::new(&mut d.plan, &plans)
                        .descriptions(&["Free forever for personal projects.", "$12/month. Unlimited projects and exports.", "$29/seat. Shared libraries and roles."])
                        .show(ui);
                });
                Field::new("Preferred contact").show(ui, |ui| {
                    let ways = [(0, "Email"), (1, "Phone"), (2, "None")];
                    RadioGroup::new(&mut d.contact, &ways).horizontal(true).show(ui);
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::new("Create account").show(ui).clicked() {
                        submit = true;
                    }
                    if Button::new("Reset").ghost().show(ui).clicked() {
                        d.name.clear();
                        d.email.clear();
                        d.submitted = false;
                    }
                });
            });
            if submit {
                d.submitted = true;
                if !d.name.trim().is_empty() && d.email.contains('@') {
                    self.toast = Some(ToastState::new(format!("Welcome, {}!", d.name.trim()), now));
                    d.submitted = false;
                }
            }
        }));

        r.next(ui, |ui| demo_panel(ui, "Accordion", "Only one section stays open at a time.", |ui| {
            let d = &mut self.demo;
            let dim = ui.tokens().text_dim;
            accordion_item(ui, &mut d.faq, 0, "Is it accessible?", |ui| {
                ui.label(RichText::new("Yes. Widgets report roles and names to AccessKit, and every control shows a focus ring.").color(dim));
            });
            accordion_item(ui, &mut d.faq, 1, "Can I theme it?", |ui| {
                ui.label(RichText::new("Pick one of eight presets, load your own JSON preset, or override the accent at runtime.").color(dim));
            });
            accordion_item(ui, &mut d.faq, 2, "Does it animate?", |ui| {
                ui.label(RichText::new("Menus pop in, tabs glide, accordions expand, and pages cascade in. The speed stepper on the Overview page controls it all.").color(dim));
            });
        }));

        r.next(ui, |ui| demo_panel(ui, "Data table", "Click headers to sort (asc → desc → off) and rows to select.", |ui| {
            let d = &mut self.demo;
            const PER_PAGE: usize = 8;
            let mut order: Vec<usize> = (0..d.invoices.len()).collect();
            if let Some(s) = d.sort {
                let inv = &d.invoices;
                order.sort_by(|&a, &b| {
                    let (a, b) = (&inv[a], &inv[b]);
                    let o = match s.column {
                        0 => a.id.cmp(&b.id),
                        1 => a.customer.cmp(b.customer),
                        2 => a.status.0.cmp(b.status.0),
                        4 => a.amount.total_cmp(&b.amount),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if s.ascending { o } else { o.reverse() }
                });
            }
            let pages = order.len().div_ceil(PER_PAGE);
            d.table_page = d.table_page.min(pages.saturating_sub(1));
            let start = d.table_page * PER_PAGE;
            let shown: Vec<usize> = order.iter().copied().skip(start).take(PER_PAGE).collect();
            let columns = [
                Column::new("Invoice").fixed(130.0).sortable(true),
                Column::new("Customer").fill(1.4).sortable(true),
                Column::new("Status").fixed(130.0).sortable(true),
                Column::new("Method").fill(1.0),
                Column::new("Amount").fixed(130.0).sortable(true).numeric(true),
            ];
            let selected_row = d.selected.and_then(|id| shown.iter().position(|&i| i == id));
            let invoices = &d.invoices;
            let out = DataTable::new("invoices", &columns, shown.len())
                .sort(&mut d.sort)
                .selected(selected_row)
                .show(ui, |ui, row, col| {
                    let inv = &invoices[shown[row]];
                    match col {
                        0 => { cell_text(ui, &inv.id, true); }
                        1 => { cell_text(ui, inv.customer, false); }
                        2 => { Badge::new(inv.status.0).intent(inv.status.1).variant(BadgeVariant::Soft).show(ui); }
                        3 => { cell_text(ui, inv.method, false); }
                        _ => { cell_text(ui, &format!("${:.2}", inv.amount), true); }
                    }
                });
            if let Some(row) = out.clicked_row {
                d.selected = Some(shown[row]);
            }
            if out.sort_changed {
                d.table_page = 0;
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let end = (start + PER_PAGE).min(order.len());
                ui.label(RichText::new(format!("Showing {}–{} of {}", start + 1, end, order.len())).font(typography::regular(12.5)).color(ui.tokens().text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        Pagination::new(&mut d.table_page, pages).show(ui);
                    });
                });
            });
        }));
    }
}

// ------------------------------------------------------------------ Main Entry Point

fn main() -> eframe::Result {
    let config = DesktopConfig {
        app_id: "rusty-ui-showcase".into(),
        title: "Rusty UI Component Studio & Theme Playground".into(),
        inner_size: [1280.0, 840.0],
        min_inner_size: [640.0, 480.0],
        titlebar: TitlebarMode::Auto,
        initial_preset: Some("rusty-ui".into()),
        appearance: Appearance::Dark,
        smoke_frames: None,
        ..Default::default()
    };

    rusty_ui::desktop::run(config, |cc| Box::new(ShowcaseApp::new(cc)))
}

/// Placeholder panel content for the resizable demo.
fn pane(ui: &mut Ui, label: &str) {
    let rect = ui.max_rect();
    let t = ui.tokens();
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, typography::semibold(14.0), t.text_dim);
    ui.painter().text(
        rect.center() + vec2(0.0, 20.0),
        Align2::CENTER_CENTER,
        format!("{:.0} × {:.0}", rect.width(), rect.height()),
        typography::regular(12.0),
        t.text_faint,
    );
}
