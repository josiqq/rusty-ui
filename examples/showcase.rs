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

mod common;

use common::{ShellRects, caption, content_card, demo_panel, page_title, sidebar_brand};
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
    const ALL: [Self; 6] = [Self::Overview, Self::Buttons, Self::Inputs, Self::Cards, Self::Lists, Self::Overlays];

    fn key(&self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Buttons => "buttons",
            Self::Inputs => "inputs",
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
            Self::Cards => "Cards & Skeletons",
            Self::Lists => "Lists & Drag-and-Drop",
            Self::Overlays => "Overlays & Modals",
        }
    }

    fn icon(&self) -> Icon {
        Icon::glyph(match self {
            Self::Overview => icon::SPARKLES,
            Self::Buttons => icon::PLAY,
            Self::Inputs => icon::SETTINGS,
            Self::Cards => icon::LIBRARY,
            Self::Lists => icon::LIST_MUSIC,
            Self::Overlays => icon::PICTURE_IN_PICTURE,
        })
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
            self.page = pages[idx];
        }

        content_card(ui, shell.content(sidebar_resp.width), |ui| match self.page {
            CatalogPage::Overview => self.render_overview_page(ui),
            CatalogPage::Buttons => self.render_buttons_page(ui),
            CatalogPage::Inputs => self.render_inputs_page(ui),
            CatalogPage::Cards => self.render_cards_page(ui),
            CatalogPage::Lists => self.render_lists_page(ui),
            CatalogPage::Overlays => self.render_overlays_page(ui),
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
                    self.page = page;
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
                let options: Vec<(String, &str)> = builtin_presets.iter().map(|p| (p.id.clone(), p.name.as_str())).collect();
                let mut selected_id = ctx.preset().id.clone();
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

    fn render_overview_page(&mut self, ui: &mut Ui) {
        page_title(ui, "Overview & Themes", "Switch presets, appearance and accent at runtime. Every component follows along.");

        demo_panel(ui, "Theme controls", "", |ui| self.render_theme_controls(ui));

        demo_panel(ui, "Built-in presets", "Click a card to activate that preset globally.", |ui| {
            let current_id = ui.ctx().preset().id.clone();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                for preset in rusty_ui::theme::presets::builtin() {
                    let resp = GalleryCard::new(preset).width(176.0).selected(preset.id == current_id).show(ui);
                    if resp.clicked() {
                        ui.ctx().set_preset(&preset.id);
                    }
                }
            });
        });

        demo_panel(ui, "Kawarp backdrop", "Domain-warped, blurred artwork rendered on the GPU.", |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
            let params = KawarpParams {
                time: ui.ctx().input(|i| i.time) as f32,
                blend: 1.0,
                dim: 0.7,
                ..Default::default()
            };
            self.kawarp_bg.paint(ui.painter(), rect, params);
            ui.ctx().request_repaint();
        });

        demo_panel(ui, "Tokens & WCAG contrast", "Contrast ratio of each token against the page background.", |ui| {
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
        });
    }

    fn render_buttons_page(&mut self, ui: &mut Ui) {
        page_title(ui, "Buttons & Badges", "Pills, icon buttons, chips and small status elements.");
        let now = ui.ctx().input(|i| i.time);

        demo_panel(ui, "Pill buttons", "Default, primary and hold-to-confirm.", |ui| {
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
        });

        demo_panel(ui, "Icon buttons & play/pause morph", "", |ui| {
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
        });

        demo_panel(ui, "Chips", "All five styles, plus a segmented group.", |ui| {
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
        });

        demo_panel(ui, "Badges, avatars & equalizers", "", |ui| {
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
        });
    }

    fn render_inputs_page(&mut self, ui: &mut Ui) {
        page_title(ui, "Inputs & Audio Controls", "Text entry, toggles, selectors, sliders and a graphic EQ.");

        demo_panel(ui, "Text fields & search", "", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                TextField::new(&mut self.text_single).hint("Single-line text...").width(260.0).show(ui);
                SearchInput::new(&mut self.search_inline).mode(SearchMode::Inline).width(220.0).show(ui);
                SearchInput::new(&mut self.search_command).mode(SearchMode::Command).width(220.0).show(ui);
            });
            ui.add_space(10.0);
            TextField::new(&mut self.text_multi).multiline(true).width(ui.available_width().min(720.0)).show(ui);
        });

        demo_panel(ui, "Toggles & checkboxes", "", |ui| {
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
        });

        demo_panel(ui, "Selectors & steppers", "", |ui| {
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
        });

        demo_panel(ui, "Sliders", "Unipolar, bipolar with a center detent, and volume.", |ui| {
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
        });

        demo_panel(ui, "10-band graphic equalizer", "", |ui| {
            let labels = ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
            ui.scope(|ui| {
                ui.set_max_width(720.0);
                EqualizerBands::new(&mut self.eq_bands).labels(&labels).max_db(12.0).height(160.0).show(ui);
            });
        });
    }

    fn render_cards_page(&mut self, ui: &mut Ui) {
        page_title(ui, "Cards & Skeletons", "Carousels, feature tiles, headers and loading states.");

        let arrows = shelf_arrows(ui, "featured-carousel", false);
        let (left, right) = shelf_header(ui, "Featured Releases", Some("Weekly selection"), None, Some(arrows));
        let names = ["Midnight Static", "Glass Gardens", "Copper Skies", "Low Orbit", "Paper Moons", "Signal Fire", "Northbound", "Soft Machines"];
        let textures = &self.card_textures;
        ShelfCarousel::new("featured-carousel", textures.len(), 176.0, |ui| {
            for (i, tex) in textures.iter().enumerate() {
                let links = [TextLink { label: "Artist Band", clickable: true }];
                MediaCard::new(names[i % names.len()], "Album · 2026").image(tex).links(&links).width(176.0).show(ui);
            }
        })
        .nudge(right as i32 - left as i32)
        .gap(16.0)
        .show(ui);
        ui.add_space(24.0);

        demo_panel(ui, "Featured, stripe & progress cards", "", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                if let Some(tex) = self.card_textures.first() {
                    FeaturedCard::new("Spotlight Premiere", "Full spectrum audio architecture").image(tex).width(360.0).show(ui);
                }
                StripeTile::new("Heavy Metal & Rock", Color32::from_rgb(255, 60, 90)).width(180.0).show(ui);
                StripeTile::new("Ambient & Chill", Color32::from_rgb(60, 140, 255)).width(180.0).show(ui);
                ProgressCard::new("Downloading Studio FLAC", "42 / 100 MB", 0.42).width(280.0).show(ui);
            });
        });

        if let Some(tex) = self.card_textures.get(3) {
            HeroHeader::new("PLAYLIST", "Deep Focus & Flow", "Curated by Rusty UI Team")
                .cover(tex)
                .description(Some("High performance generative waveforms designed for focus and productivity."))
                .show(ui, |ui| {
                    if Pill::new("Play").primary(true).show(ui).clicked() {
                        self.toast = Some(ToastState::new("Playing playlist", ui.ctx().input(|i| i.time)));
                    }
                });
            ui.add_space(20.0);
        }

        demo_panel(ui, "Skeletons & morph loader", "", |ui| {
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
        });
    }

    fn render_lists_page(&mut self, ui: &mut Ui) {
        page_title(
            ui,
            "Lists & Drag-and-Drop",
            "5,000 virtualized rows, accent-insensitive filtering ('ete' finds 'Été') and Shift/Ctrl multi-select.",
        );

        inline_filter_box(ui, &mut self.list_filter, Some(&format!("{} items", self.list_items.len())));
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
                visible_rows(ui, filtered_indices.len(), row_h, |ui, display_idx| {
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
                });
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

    fn render_overlays_page(&mut self, ui: &mut Ui) {
        page_title(ui, "Overlays & Modals", "Menus, dialogs, sheets, shortcut recording and toasts.");
        let now = ui.ctx().input(|i| i.time);

        demo_panel(ui, "Triggers", "Each button opens a different overlay.", |ui| {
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
            if let Some(sc) = &self.last_shortcut {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Recorded shortcut:").color(ui.tokens().text_dim));
                    let (r, _) = ui.allocate_exact_size(vec2(120.0, 28.0), Sense::hover());
                    Keycap::new(sc).show(ui, r.right_center());
                });
            }
        });

        demo_panel(ui, "MiniMarkdown", "Lightweight rich text rendering.", |ui| {
            let sample_md = "### Welcome to Rusty UI\nThis is **bold text**, `inline code`, and a [clickable link](https://github.com).\n- Fast & responsive\n- Dual-Kawase frosted glass\n- Smooth spring physics";
            let blocks = MiniMarkdown::parse(sample_md);
            MiniMarkdown::show(ui, &blocks, 14.0);
        });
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
