// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Generic Desktop Application Reference Template (`desktop_shell.rs`).
//!
//! A clean ~250-line generic desktop application (Design Studio / Workspace Collection Manager)
//! demonstrating that `rusty-ui` powers non-music desktop applications cleanly.
//!
//! Features:
//! - Custom frameless Titlebar with window management (content stays clear of the buttons)
//! - CollapsibleSidebar with Drag-and-Drop to collection folders (`RowDrag` + `DropTargetOver`)
//! - TopBar with instant search and suggestions
//! - ShelfCarousel of active design projects
//! - Virtualized MediaRow list of assets with selection and actions
//! - Toast notifications with interactive Undo

mod common;

use common::{ShellRects, content_card, section_title, sidebar_brand};
use egui::*;
use rusty_ui::prelude::*;
use rusty_ui::theme::typography;
use rusty_ui::utils::icons::icon_at;

// ------------------------------------------------------------------ Procedural Artwork Generation

fn generate_procedural_image(seed: u32, w: usize, h: usize) -> ColorImage {
    let mut pixels = Vec::with_capacity(w * h);
    let s = seed as f32;
    for y in 0..h {
        let ty = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let tx = x as f32 / w.max(1) as f32;
            let r = (((tx * 2.5 + s * 1.3).sin() * 0.5 + 0.5) * 220.0 + 30.0) as u8;
            let g = (((ty * 2.5 + s * 0.8).cos() * 0.5 + 0.5) * 200.0 + 40.0) as u8;
            let b = ((((tx + ty) * 2.0 + s * 2.1).sin() * 0.5 + 0.5) * 230.0 + 20.0) as u8;
            pixels.push(Color32::from_rgb(r, g, b));
        }
    }
    ColorImage {
        size: [w, h],
        source_size: vec2(w as f32, h as f32),
        pixels,
    }
}

// ------------------------------------------------------------------ Data Models

#[derive(Clone, Debug)]
struct Asset {
    id: usize,
    name: String,
    folder: String,
    format: &'static str,
    size_kb: u32,
}

#[derive(Clone, Debug)]
struct Folder {
    name: String,
    count: usize,
}

// ------------------------------------------------------------------ Application State

struct DesktopShellApp {
    sidebar_state: SidebarState,
    active_nav: usize,
    search_query: String,
    folders: Vec<Folder>,
    assets: Vec<Asset>,
    project_textures: Vec<TextureHandle>,
    row_drag: Option<RowDrag<usize>>,
    selection: ListSelection,
    toast: Option<ToastState>,
    deleted_asset: Option<(usize, Asset)>,
}

impl DesktopShellApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut project_textures = Vec::new();
        for i in 0..6 {
            let img = generate_procedural_image(i * 31 + 13, 160, 160);
            project_textures.push(cc.egui_ctx.load_texture(
                format!("project-cover-{i}"),
                img,
                TextureOptions::LINEAR,
            ));
        }

        let folders = vec![
            Folder { name: "Design System".into(), count: 4 },
            Folder { name: "Brand Guidelines".into(), count: 8 },
            Folder { name: "Marketing Assets".into(), count: 12 },
            Folder { name: "Wireframes".into(), count: 6 },
        ];

        let assets = vec![
            Asset { id: 1, name: "App Icon Squircle Master".into(), folder: "Design System".into(), format: "SVG", size_kb: 48 },
            Asset { id: 2, name: "Color Palette Specification".into(), folder: "Design System".into(), format: "JSON", size_kb: 14 },
            Asset { id: 3, name: "Typography Scale Matrix".into(), folder: "Design System".into(), format: "PDF", size_kb: 120 },
            Asset { id: 4, name: "Dual-Kawase Blur Kernel WGSL".into(), folder: "Design System".into(), format: "WGSL", size_kb: 8 },
            Asset { id: 5, name: "Hero Banner Panoramic 4K".into(), folder: "Marketing Assets".into(), format: "PNG", size_kb: 3200 },
            Asset { id: 6, name: "Feature Announcement Deck".into(), folder: "Marketing Assets".into(), format: "PDF", size_kb: 5400 },
            Asset { id: 7, name: "Logo Wordmark Dark & Light".into(), folder: "Brand Guidelines".into(), format: "SVG", size_kb: 64 },
            Asset { id: 8, name: "Mobile App Wireframe Flows".into(), folder: "Wireframes".into(), format: "FIG", size_kb: 840 },
        ];

        Self {
            sidebar_state: SidebarState::default(),
            active_nav: 0,
            search_query: String::new(),
            folders,
            assets,
            project_textures,
            row_drag: None,
            selection: ListSelection::new(),
            toast: None,
            deleted_asset: None,
        }
    }
}

impl DesktopApp for DesktopShellApp {
    fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        paint_page_background(ui, full, None);

        let shell = ShellRects::new(&ctx, titlebar, full, 0.0);

        // ---- Top bar: search with live suggestions, kept clear of the window buttons
        let suggestions = [
            SearchSuggestion::new("Design System Tokens"),
            SearchSuggestion::new("Brand Guidelines PDF"),
            SearchSuggestion::new("SVG Export"),
        ];
        let has_query = !self.search_query.is_empty();
        let top_resp = ui
            .scope_builder(UiBuilder::new().max_rect(shell.top), |ui| {
                TopBar::new(&mut self.search_query)
                    .search_placeholder("Search design assets, components...")
                    .suggestions(&suggestions)
                    .show_suggestions(has_query)
                    .right_slot(|ui| {
                        if Pill::new("New Project").primary(true).show(ui).clicked() {
                            self.toast = Some(ToastState::new("New project created", ui.ctx().input(|i| i.time)));
                        }
                    })
                    .show(ui)
            })
            .inner;
        if let Some(idx) = top_resp.suggestion_clicked {
            self.search_query = suggestions[idx].text.to_string();
        }

        // ---- Sidebar: navigation + drag-and-drop folder targets
        let nav_entries = [
            NavEntry::new(0, icon::HOUSE, "All Projects").selected(self.active_nav == 0),
            NavEntry::new(1, icon::FOLDER_OPEN, "Collections").selected(self.active_nav == 1),
            NavEntry::new(2, icon::LIBRARY, "Asset Library").selected(self.active_nav == 2),
            NavEntry::new(3, icon::SETTINGS, "Settings").selected(self.active_nav == 3),
        ];
        let folders = &mut self.folders;
        let row_drag = &mut self.row_drag;
        let assets = &mut self.assets;
        let toast = &mut self.toast;
        let sidebar_resp = ui
            .scope_builder(UiBuilder::new().max_rect(shell.side), |ui| {
                CollapsibleSidebar::new(&mut self.sidebar_state, &nav_entries)
                    .max_width(248.0)
                    .resize_handle(false)
                    .header(|ui, collapsed| {
                        if !collapsed {
                            sidebar_brand(ui, "Design Studio", "v1.0 · Standalone");
                        }
                    })
                    .middle(|ui, collapsed| {
                        if collapsed {
                            return;
                        }
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new("FOLDERS")
                                    .font(typography::semibold(11.0))
                                    .color(ui.tokens().text_faint),
                            );
                        });
                        ui.add_space(4.0);
                        for folder in folders.iter_mut() {
                            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                            let rect = row.shrink2(vec2(8.0, 1.0));
                            let target_status = drop_target(ui, row_drag, rect);
                            if target_status.is_some() {
                                ui.painter().rect_filled(rect, 8.0, ui.tokens().accent.gamma_multiply(0.22));
                                ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, ui.tokens().accent), StrokeKind::Inside);
                            }
                            let c = ui.tokens().text_dim;
                            icon_at(ui, pos2(rect.left() + 18.0, rect.center().y), icon::FOLDER_OPEN, 15.0, c);
                            ui.painter().text(
                                pos2(rect.left() + 36.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                &folder.name,
                                typography::regular(13.0),
                                ui.tokens().text,
                            );
                            ui.painter().text(
                                pos2(rect.right() - 10.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                folder.count.to_string(),
                                typography::semibold(12.0),
                                ui.tokens().text_faint,
                            );

                            if let Some(DropTargetOver::Dropped(asset_id)) = target_status {
                                if let Some(asset) = assets.iter_mut().find(|a| a.id == asset_id) {
                                    asset.folder = folder.name.clone();
                                    folder.count += 1;
                                    *toast = Some(ToastState::new(
                                        format!("Moved '{}' into '{}'", asset.name, folder.name),
                                        ui.ctx().input(|i| i.time),
                                    ));
                                }
                            }
                        }
                    })
                    .show(ui)
            })
            .inner;
        if let Some(idx) = sidebar_resp.clicked {
            self.active_nav = idx;
        }

        // ---- Main content card
        let content = shell.content(sidebar_resp.width);
        content_card(ui, content, |ui| {
            // Recent projects carousel
            let arrows = shelf_arrows(ui, "project-shelf", false);
            let (left, right) = shelf_header(ui, "Recent Projects", Some("Workspace overview"), None, Some(arrows));
            let project_names = [
                "Design Tokens V2",
                "App Onboarding Redesign",
                "Iconography Master Set",
                "Frosted Glass Shaders",
                "Dark Mode Contrast Audit",
                "Release 2026 Marketing Kit",
            ];
            let textures = &self.project_textures;
            ShelfCarousel::new("project-shelf", textures.len(), 168.0, |ui| {
                for (idx, tex) in textures.iter().enumerate() {
                    let links = [TextLink { label: "Design Team", clickable: true }];
                    MediaCard::new(project_names.get(idx).copied().unwrap_or("Project"), "Edited 2h ago")
                        .image(tex)
                        .links(&links)
                        .width(168.0)
                        .show(ui);
                }
            })
            .nudge(right as i32 - left as i32)
            .gap(16.0)
            .show(ui);

            ui.add_space(28.0);
            section_title(ui, "Workspace Assets", "Grab the handle on any row and drop it onto a folder in the sidebar.");
            ui.add_space(10.0);

            // Asset list with drag-and-drop (rows are exactly one preset row tall)
            let row_h = ui.preset().app.row_look.height.max(40.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let list_id = Id::unique("assets-dnd-list");
            let query = self.search_query.to_lowercase();
            let filtered: Vec<usize> = self
                .assets
                .iter()
                .enumerate()
                .filter(|(_, a)| query.is_empty() || a.name.to_lowercase().contains(&query))
                .map(|(i, _)| i)
                .collect();

            if filtered.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No assets match your search").color(ui.tokens().text_dim));
                });
            }

            visible_rows(ui, filtered.len(), row_h, |ui, display_idx| {
                let Some(&original_idx) = filtered.get(display_idx) else { return };
                let asset = &self.assets[original_idx];
                let is_sel = self.selection.is_selected(original_idx);
                let size = format!("{} KB", asset.size_kb);
                grip(ui, &mut self.row_drag, list_id, original_idx, &asset.id, row_h);
                let resp = MediaRow::new(&asset.name)
                    .index(original_idx + 1)
                    .current(is_sel)
                    .secondary(&[&asset.folder, asset.format, &size])
                    .show(ui);
                if resp.clicked {
                    self.selection.clear();
                    self.selection.toggle(original_idx);
                }
            });

            carry(ui, &mut self.row_drag, list_id, |ui, asset_id| {
                if let Some(a) = self.assets.iter().find(|x| x.id == *asset_id) {
                    ui.label(RichText::new(format!("Moving: {}", a.name)).color(ui.tokens().accent));
                }
            });
        });

        // ---- Toast with Undo handling
        if show_toast(&ctx, &mut self.toast) {
            if let Some((idx, asset)) = self.deleted_asset.take() {
                self.assets.insert(idx.min(self.assets.len()), asset);
                self.toast = None;
            }
        }
    }
}

// ------------------------------------------------------------------ Main Entry Point

fn main() -> eframe::Result {
    let config = DesktopConfig {
        app_id: "rusty-ui-desktop-shell".into(),
        title: "Workspace Collection Manager — Generic Desktop App".into(),
        inner_size: [1180.0, 740.0],
        min_inner_size: [600.0, 440.0],
        titlebar: TitlebarMode::Auto,
        initial_preset: Some("fluent".into()),
        appearance: Appearance::Dark,
        smoke_frames: None,
        ..Default::default()
    };

    rusty_ui::desktop::run(config, |cc| Box::new(DesktopShellApp::new(cc)))
}
