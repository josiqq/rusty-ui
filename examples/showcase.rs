// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Interactive Component Studio & Theme Playground (`showcase.rs`).
//!
//! Demonstrates all 6 catalog pages and full runtime theme control:
//! 1. Overview & Themes
//! 2. Buttons & Badges
//! 3. Inputs & Audio Controls
//! 4. Cards, Carousels & Skeletons
//! 5. Lists & Drag-and-Drop
//! 6. Overlays, Menus & Modals

use egui::*;
use rusty_ui::prelude::Slider as UiSlider;
use rusty_ui::prelude::*;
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
    Cards,
    Lists,
    Overlays,
}

impl CatalogPage {
    fn label(&self) -> &'static str {
        match self {
            Self::Overview => "Overview & Themes",
            Self::Buttons => "Buttons & Badges",
            Self::Inputs => "Inputs & Audio Controls",
            Self::Cards => "Cards & Skeletons",
            Self::Lists => "Lists & Drag-and-Drop",
            Self::Overlays => "Overlays & Modals",
        }
    }

    fn icon(&self) -> Icon {
        match self {
            Self::Overview => Icon::named("palette"),
            Self::Buttons => Icon::glyph(icon::PLAY),
            Self::Inputs => Icon::named("sliders"),
            Self::Cards => Icon::named("image"),
            Self::Lists => Icon::glyph(icon::LIST_MUSIC),
            Self::Overlays => Icon::glyph(icon::PICTURE_IN_PICTURE),
        }
    }
}

struct ShowcaseApp {
    page: CatalogPage,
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
        }
    }
}

impl DesktopApp for ShowcaseApp {
    fn top_notch(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Ctrl+K").clicked() {
                self.palette.open();
            }
        });
    }

    fn ui(&mut self, ui: &mut Ui, _titlebar: &mut Titlebar) {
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

        // Command Palette items
        let palette_items = vec![
            PaletteItem::new("nav:overview".to_string(), "Navigation", "Jump to Overview & Themes").icon(Icon::named("palette")),
            PaletteItem::new("nav:buttons".to_string(), "Navigation", "Jump to Buttons & Badges").icon(icon::PLAY),
            PaletteItem::new("nav:inputs".to_string(), "Navigation", "Jump to Inputs & Audio Controls").icon(Icon::named("sliders")),
            PaletteItem::new("nav:cards".to_string(), "Navigation", "Jump to Cards, Carousels & Skeletons").icon(Icon::named("image")),
            PaletteItem::new("nav:lists".to_string(), "Navigation", "Jump to Lists & Drag-and-Drop").icon(icon::LIST_MUSIC),
            PaletteItem::new("nav:overlays".to_string(), "Navigation", "Jump to Overlays, Menus & Modals").icon(icon::PICTURE_IN_PICTURE),
            PaletteItem::new("theme:dark".to_string(), "Theme", "Switch to Dark Appearance").icon(Icon::named("theme")),
            PaletteItem::new("theme:light".to_string(), "Theme", "Switch to Light Appearance").icon(Icon::named("theme")),
            PaletteItem::new("preset:rusty-ui".to_string(), "Presets", "Apply Preset: rusty-ui").icon(icon::SPARKLES),
            PaletteItem::new("preset:classic".to_string(), "Presets", "Apply Preset: classic").icon(icon::SPARKLES),
            PaletteItem::new("preset:fluent".to_string(), "Presets", "Apply Preset: fluent").icon(icon::SPARKLES),
            PaletteItem::new("preset:liquid-glass".to_string(), "Presets", "Apply Preset: liquid-glass").icon(icon::SPARKLES),
            PaletteItem::new("preset:vinyl-studio".to_string(), "Presets", "Apply Preset: vinyl-studio").icon(icon::SPARKLES),
            PaletteItem::new("preset:material-tonal".to_string(), "Presets", "Apply Preset: material-tonal").icon(icon::SPARKLES),
            PaletteItem::new("preset:minimal-ink".to_string(), "Presets", "Apply Preset: minimal-ink").icon(icon::SPARKLES),
            PaletteItem::new("preset:spotlight-stage".to_string(), "Presets", "Apply Preset: spotlight-stage").icon(icon::SPARKLES),
        ];

        if let Some(cmd) = self.palette.show(&ctx, &palette_items) {
            match cmd.as_str() {
                "nav:overview" => self.page = CatalogPage::Overview,
                "nav:buttons" => self.page = CatalogPage::Buttons,
                "nav:inputs" => self.page = CatalogPage::Inputs,
                "nav:cards" => self.page = CatalogPage::Cards,
                "nav:lists" => self.page = CatalogPage::Lists,
                "nav:overlays" => self.page = CatalogPage::Overlays,
                "theme:dark" => ctx.update_theme(|t| t.appearance = Appearance::Dark),
                "theme:light" => ctx.update_theme(|t| t.appearance = Appearance::Light),
                p if p.starts_with("preset:") => {
                    let id = &p["preset:".len()..];
                    ctx.set_preset(id);
                }
                _ => {}
            }
            self.palette.close();
        }

        // Top navigation bar
        let top_resp = TopBar::new(&mut self.search_query)
            .search_placeholder("Filter components or search...")
            .right_slot(|ui| {
                ui.horizontal(|ui| {
                    if ui.button("Palette (Ctrl+K)").clicked() {
                        self.palette.open();
                    }
                });
            })
            .show(ui);
        if let Some(s) = top_resp.search_submitted {
            self.toast = Some(ToastState::new(format!("Search submitted: {s}"), ctx.input(|i| i.time)));
        }

        // Main Horizontal Area: Sidebar + Catalog Content
        let avail_h = (ui.available_height() - 76.0).max(100.0);
        ui.allocate_ui(vec2(ui.available_width(), avail_h), |ui| {
            ui.horizontal(|ui| {
                // Collapsible Sidebar with navigation items
                let nav_entries = vec![
                    NavEntry::new(0, CatalogPage::Overview.icon(), CatalogPage::Overview.label())
                        .selected(self.page == CatalogPage::Overview),
                    NavEntry::new(1, CatalogPage::Buttons.icon(), CatalogPage::Buttons.label())
                        .selected(self.page == CatalogPage::Buttons),
                    NavEntry::new(2, CatalogPage::Inputs.icon(), CatalogPage::Inputs.label())
                        .selected(self.page == CatalogPage::Inputs),
                    NavEntry::new(3, CatalogPage::Cards.icon(), CatalogPage::Cards.label())
                        .selected(self.page == CatalogPage::Cards),
                    NavEntry::new(4, CatalogPage::Lists.icon(), CatalogPage::Lists.label())
                        .selected(self.page == CatalogPage::Lists),
                    NavEntry::new(5, CatalogPage::Overlays.icon(), CatalogPage::Overlays.label())
                        .selected(self.page == CatalogPage::Overlays),
                ];

                let sidebar_resp = CollapsibleSidebar::new(&mut self.sidebar_state, &nav_entries)
                    .header(|ui, collapsed| {
                        if !collapsed {
                            ui.label(RichText::new("Rusty UI Studio").font(typography::bold(18.0)));
                            ui.label(RichText::new("Component Showcase").font(typography::regular(12.0)).color(ui.tokens().text_dim));
                            ui.add_space(8.0);
                        }
                    })
                    .show(ui);

                if let Some(idx) = sidebar_resp.clicked {
                    self.page = match idx {
                        0 => CatalogPage::Overview,
                        1 => CatalogPage::Buttons,
                        2 => CatalogPage::Inputs,
                        3 => CatalogPage::Cards,
                        4 => CatalogPage::Lists,
                        _ => CatalogPage::Overlays,
                    };
                }

                ui.separator();

                // Main Content Body: Global Theme Inspector + Active Page
                ui.vertical(|ui| {
                    self.render_global_inspector(ui);
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            match self.page {
                                CatalogPage::Overview => self.render_overview_page(ui),
                                CatalogPage::Buttons => self.render_buttons_page(ui),
                                CatalogPage::Inputs => self.render_inputs_page(ui),
                                CatalogPage::Cards => self.render_cards_page(ui),
                                CatalogPage::Lists => self.render_lists_page(ui),
                                CatalogPage::Overlays => self.render_overlays_page(ui),
                            }
                        });
                });
            });
        });

        // Bottom Persistent Playback Bar
        let bar_rect = Rect::from_min_size(
            pos2(ui.max_rect().left(), ui.max_rect().bottom() - 72.0),
            vec2(ui.max_rect().width(), 72.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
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

        // Modals & Toasts
        if show_toast(&ctx, &mut self.toast) {
            self.toast = None;
        }

        if self.show_json_modal {
            ModalDialog::new(Id::unique("custom-preset-modal"), "Load Custom Preset JSON")
                .show(&ctx, |ui| {
                    ui.label("Paste preset JSON matching ytm-rs or rusty-ui schema:");
                    ui.add(egui::TextEdit::multiline(&mut self.custom_json_input).desired_rows(6).desired_width(f32::INFINITY));
                    if let Some(err) = &self.json_error {
                        ui.label(RichText::new(err).color(Color32::RED));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Apply JSON").clicked() {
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
                                Err(err) => {
                                    self.json_error = Some(format!("Invalid JSON: {err}"));
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_json_modal = false;
                            self.json_error = None;
                        }
                    });
                });
        }

        if self.confirm_open {
            if let Some(confirmed) = confirm_dialog(
                &ctx,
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
                &ctx,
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
                (0, "General", Icon::named("sliders")),
                (1, "Theme & Display", Icon::named("palette")),
                (2, "Audio Controls", Icon::glyph(icon::VOLUME_2)),
            ];
            SplitModalSheet::new(
                "Showcase Settings",
                &mut self.split_sheet_open,
                &mut self.split_sheet_tab,
                &tabs,
                |ui, tab| {
                    with_settings_filter(ui, &self.search_inline, |ui| {
                        match tab {
                            0 => {
                                settings_section(ui, "General Preferences", None, None, |ui| {
                                    setting_row(ui, "Launch on Startup", Some("Open studio at login"), |ui| {
                                        let mut launch = true;
                                        toggle(ui, &mut launch, "Launch");
                                    });
                                    setting_row(ui, "Hardware Acceleration", Some("Enable OpenGL/WebGPU"), |ui| {
                                        let mut hw = true;
                                        toggle(ui, &mut hw, "HW");
                                    });
                                });
                            }
                            1 => {
                                settings_section(ui, "Appearance", None, None, |ui| {
                                    setting_row(ui, "Frosted Glass", Some("Blur background elements"), |ui| {
                                        toggle(ui, &mut self.frost_glass, "Glass");
                                    });
                                });
                            }
                            _ => {
                                settings_section(ui, "Playback Quality", None, None, |ui| {
                                    setting_row(ui, "Volume Normalization", Some("ReplayGain 2.0"), |ui| {
                                        let mut norm = true;
                                        toggle(ui, &mut norm, "Norm");
                                    });
                                });
                            }
                        }
                    });
                },
            ).show(&ctx);
        }

        if self.shortcut_modal_open {
            let res = ShortcutRecorderModal::show(&ctx, "Record Key Combination", |shortcut| {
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
    fn render_global_inspector(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Theme Inspector:").font(typography::bold(13.0)));

            // Preset selector
            let builtin_presets = rusty_ui::theme::presets::builtin();
            let current_preset_id = ctx.preset().id.clone();
            let options: Vec<(String, &str)> = builtin_presets.iter().map(|p| (p.id.clone(), p.name.as_str())).collect();
            let mut selected_id = current_preset_id.clone();
            if Select::new(&mut selected_id, &options).name("Preset").width(150.0).show(ui).changed() {
                ctx.set_preset(&selected_id);
            }

            if ui.button("Load JSON...").clicked() {
                self.show_json_modal = true;
            }

            // Appearance mode: System / Dark / Light
            let current_app = ctx.theme_state().appearance;
            let mut app_choice = match current_app {
                Appearance::System => 0,
                Appearance::Dark => 1,
                Appearance::Light => 2,
            };
            let app_options = [
                (0, "System"),
                (1, "Dark"),
                (2, "Light"),
            ];
            if SegmentedControl::new(&mut app_choice, &app_options).show(ui).changed() {
                let new_mode = match app_choice {
                    0 => Appearance::System,
                    1 => Appearance::Dark,
                    _ => Appearance::Light,
                };
                ctx.update_theme(|t| t.appearance = new_mode);
            }

            // Color picker + 1-click procedural accent extraction
            ui.label("Accent:");
            if ColorPicker::new(&mut self.accent_color, "Accent Color").size(24.0).show(ui).changed() {
                ctx.update_theme(|t| t.accent = self.accent_color);
            }

            if ui.button("Extract from Art").clicked() {
                let img = generate_procedural_image(ui.ctx().cumulative_frame_nr() as u32, 64, 64);
                if let Some(art) = Art::from_color_image(&img) {
                    let extracted = art.accent;
                    self.accent_color = extracted;
                    ctx.update_theme(|t| t.accent = extracted);
                    self.kawarp_bg.set_art(art);
                }
            }

            // Frost glass toggle
            if Toggle::new(&mut self.frost_glass, "Frost Glass").show(ui).changed() {
                ctx.update_theme(|t| t.glass_enabled = self.frost_glass);
            }

            // Animation speed Stepper: 1.0..=4.0 + ANIM_OFF
            ui.label("Speed:");
            let mut speed = ctx.theme_state().anim_speed;
            if Stepper::new(&mut speed, (1.0, 4.0, 0.25), "Anim Speed")
                .off_sentinel(ANIM_OFF, "Off")
                .show(ui)
                .changed()
            {
                ctx.update_theme(|t| t.anim_speed = speed);
            }
        });
    }

    fn render_overview_page(&mut self, ui: &mut Ui) {
        ui.heading("Overview & Built-in Themes");
        ui.label("Browse all 8 built-in themes. Clicking any card activates the preset globally.");
        ui.add_space(12.0);

        let builtin_presets = rusty_ui::theme::presets::builtin();
        let current_id = ui.ctx().preset().id.clone();

        ui.horizontal_wrapped(|ui| {
            for preset in builtin_presets {
                let is_selected = preset.id == current_id;
                let resp = GalleryCard::new(preset)
                    .width(180.0)
                    .selected(is_selected)
                    .show(ui);
                if resp.clicked() {
                    ui.ctx().set_preset(&preset.id);
                }
            }
        });

        ui.add_space(20.0);
        ui.heading("Interactive Kawarp Canvas");
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
        let params = KawarpParams {
            time: ui.ctx().input(|i| i.time) as f32,
            blend: 1.0,
            dim: 0.15,
            ..Default::default()
        };
        self.kawarp_bg.paint(ui.painter(), rect, params);

        ui.add_space(20.0);
        ui.heading("Tokens & WCAG Contrast Swatches");
        let tokens = ui.tokens();
        ui.horizontal_wrapped(|ui| {
            let swatches = [
                ("accent", tokens.accent),
                ("bg", tokens.bg),
                ("surface", tokens.surface_fill),
                ("text", tokens.text),
                ("text_dim", tokens.text_dim),
                ("text_faint", tokens.text_faint),
            ];
            for (name, col) in swatches {
                let (r, _) = ui.allocate_exact_size(vec2(100.0, 48.0), Sense::hover());
                ui.painter().rect_filled(r, 6.0, col);
                ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.2)), StrokeKind::Outside);
                let contrast = rusty_ui::theme::colors::contrast_ratio(col, tokens.bg);
                let text_col = rusty_ui::theme::colors::on_fill(col);
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{name}\n{:.1}:1", contrast),
                    typography::semibold(11.0),
                    text_col,
                );
            }
        });
    }

    fn render_buttons_page(&mut self, ui: &mut Ui) {
        ui.heading("Buttons & Badges Catalog");
        ui.add_space(8.0);

        ui.label(RichText::new("Pill Buttons").font(typography::bold(15.0)));
        ui.horizontal_wrapped(|ui| {
            if Pill::new("Default Pill").show(ui).clicked() {
                self.toast = Some(ToastState::new("Clicked Default Pill", ui.ctx().input(|i| i.time)));
            }
            if Pill::new("Primary Pill").primary(true).show(ui).clicked() {
                self.toast = Some(ToastState::new("Clicked Primary Pill", ui.ctx().input(|i| i.time)));
            }
            if Pill::new("Hold 1.5s to Confirm")
                .hold_to_confirm(1.5, "Release to cancel")
                .show(ui)
                .activated
            {
                self.hold_confirmed = true;
                self.toast = Some(ToastState::new("Hold confirmed!", ui.ctx().input(|i| i.time)));
            }
            if self.hold_confirmed {
                ui.label(RichText::new("Hold Confirmed!").color(Color32::GREEN));
            }
        });

        ui.add_space(16.0);
        ui.label(RichText::new("Icon Buttons & Play/Pause Morph").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            let turn_angle = if self.icon_turned { [1.0, 0.0] } else { [0.0, 1.0] };
            if IconButton::new(icon::CHEVRON_RIGHT, "Turn Chevron")
                .turned(Some(turn_angle))
                .show(ui)
                .clicked()
            {
                self.icon_turned = !self.icon_turned;
            }

            if PlayPauseButton::new(self.play_pause_state)
                .buffering(self.play_pause_buffering)
                .size(44.0)
                .show(ui)
                .clicked()
            {
                self.play_pause_state = !self.play_pause_state;
            }
            rusty_ui::components::inputs::checkbox(ui, &mut self.play_pause_buffering, "Simulate Buffering");
        });

        ui.add_space(16.0);
        ui.label(RichText::new("Chips (All 5 Styles + Segmented)").font(typography::bold(15.0)));
        let styles = [
            ("Filled", ChipStyle::Filled),
            ("Tonal", ChipStyle::Tonal),
            ("Outline", ChipStyle::Outline),
            ("Underline", ChipStyle::Underline),
            ("Plain", ChipStyle::Plain),
        ];
        ui.horizontal_wrapped(|ui| {
            for (idx, (label, style)) in styles.iter().enumerate() {
                let is_sel = self.selected_chip_style == idx;
                if Chip::new(*label, is_sel).style(*style).show(ui).clicked() {
                    self.selected_chip_style = idx;
                }
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for idx in 0..3 {
                let seg = match idx {
                    0 => SegmentPos::First,
                    1 => SegmentPos::Middle,
                    _ => SegmentPos::Last,
                };
                let label = format!("Segment {idx}");
                if Chip::new(&label, self.chip_selection == idx).segment(seg).show(ui).clicked() {
                    self.chip_selection = idx;
                }
            }
        });

        ui.add_space(16.0);
        ui.label(RichText::new("Badges, Avatars & Equalizers").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            let center = ui.cursor().min + vec2(10.0, 16.0);
            StatusBadge::new(Color32::GREEN).pulsing(true).show(ui, center);
            ui.add_space(24.0);

            let keycap_pos = ui.cursor().min + vec2(60.0, 16.0);
            Keycap::new("Ctrl+P").show(ui, keycap_pos);
            ui.add_space(80.0);

            Avatar::new().name("Ada Lovelace").size(36.0).squircle(true).show(ui);
            ui.add_space(16.0);

            PlayingEqualizer::new(self.play_pause_state).size(vec2(24.0, 20.0)).show(ui);
            ui.add_space(16.0);

            SpinningDisc::new().radius(22.0).playing(self.play_pause_state).show(ui);
        });
    }

    fn render_inputs_page(&mut self, ui: &mut Ui) {
        ui.heading("Inputs & Audio Controls");
        ui.add_space(8.0);

        ui.label(RichText::new("Text Fields & Search Inputs").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            TextField::new(&mut self.text_single).hint("Single-line text...").width(240.0).show(ui);
            SearchInput::new(&mut self.search_inline).mode(SearchMode::Inline).width(200.0).show(ui);
            SearchInput::new(&mut self.search_command).mode(SearchMode::Command).width(200.0).show(ui);
        });
        TextField::new(&mut self.text_multi).multiline(true).width(ui.available_width().min(660.0)).show(ui);

        ui.add_space(16.0);
        ui.label(RichText::new("Toggles, SwitchRows & Checkboxes").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            Toggle::new(&mut self.toggle_val, "Toggle Switch").show(ui);
            rusty_ui::components::inputs::checkbox(ui, &mut self.checkbox_val, "Direct Checkbox");
        });
        SwitchRow::new(&mut self.switch_val, "SwitchRow Component").hint(Some("Sub-label explaining setting")).show(ui);

        ui.add_space(16.0);
        ui.label(RichText::new("Selectors & Steppers").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            let select_options = [(0, "Stereo 2.0"), (1, "Surround 5.1"), (2, "Dolby Atmos")];
            Select::new(&mut self.select_val, &select_options).name("Audio Output").width(180.0).show(ui);
            Stepper::new(&mut self.stepper_val, (0.5, 2.0, 0.25), "Pitch Multiplier").show(ui);
        });

        ui.add_space(16.0);
        ui.label(RichText::new("Sliders (Normal & Bipolar)").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            UiSlider::new(&mut self.slider_normal, 0.0..=1.0, "Progress Slider").width(240.0).show(ui);
            UiSlider::new(&mut self.slider_bipolar, -10.0..=10.0, "Pan Slider")
                .fill_from(0.0)
                .home(0.0)
                .format(|v| format!("{v:+.1} dB"))
                .width(240.0)
                .show(ui);
            VolumeSlider::new(&mut self.volume_val, "Volume").show(ui);
        });

        ui.add_space(16.0);
        ui.label(RichText::new("10-Band Graphic Equalizer").font(typography::bold(15.0)));
        let labels = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
        EqualizerBands::new(&mut self.eq_bands)
            .labels(&labels)
            .max_db(12.0)
            .height(140.0)
            .show(ui);
    }

    fn render_cards_page(&mut self, ui: &mut Ui) {
        ui.heading("Cards, Carousels & Skeletons");
        ui.add_space(8.0);

        shelf_header(ui, "Featured Releases", Some("Weekly Selection"), None, Some((true, true)));
        ShelfCarousel::new("featured-carousel", self.card_textures.len(), 180.0, |ui| {
            for tex in self.card_textures.iter() {
                let links = [TextLink { label: "Artist Band", clickable: true }];
                MediaCard::new("Album Release", "2026 • Studio Master")
                    .image(tex)
                    .links(&links)
                    .width(180.0)
                    .show(ui);
                ui.add_space(12.0);
            }
        }).show(ui);

        ui.add_space(20.0);
        ui.label(RichText::new("Featured & Stripe & Progress Cards").font(typography::bold(15.0)));
        ui.horizontal_wrapped(|ui| {
            if let Some(tex) = self.card_textures.first() {
                FeaturedCard::new("Spotlight Premiere", "Full spectrum audio architecture")
                    .image(tex)
                    .width(360.0)
                    .show(ui);
            }
            StripeTile::new("Heavy Metal & Rock", Color32::from_rgb(255, 60, 90)).width(180.0).show(ui);
            ProgressCard::new("Downloading Studio Flac", "42 / 100 MB", 0.42).width(200.0).show(ui);
        });

        ui.add_space(20.0);
        ui.label(RichText::new("Hero & Banner Headers").font(typography::bold(15.0)));
        if let Some(tex) = self.card_textures.first() {
            HeroHeader::new("PLAYLIST", "Deep Focus & Flow", "Curated by Rusty UI Team")
                .cover(tex)
                .description(Some("High performance generative waveforms designed for focus and productivity."))
                .show(ui, |ui| {
                    if Pill::new("Play").primary(true).show(ui).clicked() {
                        self.toast = Some(ToastState::new("Playing Playlist", ui.ctx().input(|i| i.time)));
                    }
                });
        }

        ui.add_space(20.0);
        ui.label(RichText::new("Skeletons & Morph Loader").font(typography::bold(15.0)));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label("Skeleton Rows:");
                Skeleton::new(3).rows(ui);
            });
            ui.add_space(40.0);
            ui.vertical(|ui| {
                ui.label("Morph Loader:");
                MorphLoader::new().size(36.0).show(ui);
            });
        });
    }

    fn render_lists_page(&mut self, ui: &mut Ui) {
        ui.heading("5,000-Row Virtualized List & Drag-and-Drop");
        ui.label("Demonstrating diacritic-insensitive filter ('Été Indien' matches 'ete') and row dragging.");
        ui.add_space(8.0);

        inline_filter_box(ui, &mut self.list_filter, Some(&format!("{} items", self.list_items.len())));
        ui.add_space(8.0);

        let filtered_indices: Vec<usize> = self.list_items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if self.list_filter.is_empty() {
                    true
                } else {
                    let folded_q = fold_diacritics(&self.list_filter);
                    let folded_t = fold_diacritics(item);
                    folded_t.contains(&folded_q)
                }
            })
            .map(|(i, _)| i)
            .collect();

        let row_h = 44.0;
        let list_id = Id::unique("showcase-dnd-list");
        let top_cursor = ui.cursor().top();

        if let Some(d) = self.row_drag.as_ref() {
            if d.list == list_id && !ui.input(|i| i.pointer.primary_down()) {
                let pointer_y = ui.input(|i| i.pointer.latest_pos()).map(|p| p.y).unwrap_or(top_cursor);
                let target_idx = ((pointer_y - top_cursor) / row_h).round().max(0.0) as usize;
                let from = d.from;
                if from < self.list_items.len() {
                    let item = self.list_items.remove(from);
                    let insert_at = if target_idx > from { target_idx.saturating_sub(1) } else { target_idx };
                    let insert_at = insert_at.min(self.list_items.len());
                    self.list_items.insert(insert_at, item);
                }
                self.row_drag = None;
            }
        }

        let visible_count = filtered_indices.len();
        ui.allocate_ui(vec2(ui.available_width(), 360.0), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                visible_rows(ui, visible_count, row_h, |ui, display_idx| {
                    if let Some(&original_idx) = filtered_indices.get(display_idx) {
                        let title = &self.list_items[original_idx];
                        let is_sel = self.list_selection.is_selected(original_idx);

                        grip(ui, &mut self.row_drag, list_id, original_idx, title, row_h);

                        let resp = MediaRow::new(title)
                            .index(original_idx + 1)
                            .selected(Some(is_sel))
                            .secondary(&["Master Suite", "FLAC 96kHz/24bit"])
                            .show(ui);

                        if resp.clicked {
                            if ui.input(|i| i.modifiers.ctrl || i.modifiers.command) {
                                self.list_selection.toggle(original_idx);
                            } else if ui.input(|i| i.modifiers.shift) {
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
                    }
                });
            });
        });

        carry(ui, &mut self.row_drag, list_id, |ui, item| {
            ui.label(RichText::new(format!("Moving: {item}")).color(ui.tokens().accent));
        });

        let sel_count = self.list_selection.selected.len();
        if sel_count > 0 {
            let out = FloatingActionBar::new(sel_count)
                .count_label(format!("{sel_count} items selected"))
                .action(BatchAction::new(0, "Play Next", icon::PLAY).primary(true))
                .action(BatchAction::new(1, "Add to Playlist", Icon::named("plus")))
                .action(BatchAction::new(2, "Remove", Icon::named("trash")))
                .show(ui.ctx(), ui.max_rect(), 80.0);

            if let Some(act) = out.action_clicked {
                match act {
                    0 => self.toast = Some(ToastState::new(format!("Playing {sel_count} tracks"), ui.ctx().input(|i| i.time))),
                    1 => self.toast = Some(ToastState::new(format!("Added {sel_count} tracks to playlist"), ui.ctx().input(|i| i.time))),
                    _ => {
                        let to_remove = self.list_selection.selected.clone();
                        self.list_items = self.list_items.iter().enumerate().filter(|(i, _)| !to_remove.contains(i)).map(|(_, v)| v.clone()).collect();
                        self.list_selection.clear();
                        self.toast = Some(ToastState::with_undo("Items removed from list", ui.ctx().input(|i| i.time)));
                    }
                }
            }
        }
    }

    fn render_overlays_page(&mut self, ui: &mut Ui) {
        ui.heading("Overlays, Menus & Modals");
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            let btn_resp = ui.button("Right-click for Menu");
            right_click_menu(&btn_resp).show(|ui| {
                menu_body(ui, 200.0);
                if menu_action(ui, Some(icon::PLAY), "Play Now") {
                    self.toast = Some(ToastState::new("Triggered Play Now", ui.ctx().input(|i| i.time)));
                }
                if menu_action(ui, Some(icon::HEART), "Add to Favorites") {
                    self.toast = Some(ToastState::new("Added to Favorites", ui.ctx().input(|i| i.time)));
                }
                menu_divider(ui);
                menu_choice(ui, "High Fidelity", true);
            });

            if ui.button("Show Confirm Dialog").clicked() {
                self.confirm_open = true;
            }

            if ui.button("Show Destructive Dialog").clicked() {
                self.destructive_open = true;
            }

            if ui.button("Open Split Settings Sheet").clicked() {
                self.split_sheet_open = true;
            }

            if ui.button("Record Shortcut Modal").clicked() {
                self.shortcut_modal_open = true;
            }

            if ui.button("Show Toast with Undo").clicked() {
                self.toast = Some(ToastState::with_undo("Operation succeeded", ui.ctx().input(|i| i.time)));
            }
        });

        if let Some(sc) = &self.last_shortcut {
            ui.add_space(8.0);
            ui.label(format!("Recorded shortcut: {sc}"));
        }

        ui.add_space(20.0);
        ui.label(RichText::new("MiniMarkdown Rich Text Display").font(typography::bold(15.0)));
        let sample_md = "### Welcome to Rusty UI\nThis is **bold text**, *italic emphasis*, and a [clickable link](https://github.com).\n- Fast & responsive\n- Dual-Kawase frosted glass\n- Smooth spring physics";
        let blocks = MiniMarkdown::parse(sample_md);
        MiniMarkdown::show(ui, &blocks, 14.0);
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
