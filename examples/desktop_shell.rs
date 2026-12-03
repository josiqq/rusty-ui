// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Generic Desktop Application Reference Template (`desktop_shell.rs`).
//!
//! A clean ~250-line generic desktop application (Design Studio / Workspace Collection Manager)
//! demonstrating that `rusty-ui` powers non-music desktop applications cleanly.
//!
//! Features:
//! - Custom frameless Titlebar with window management
//! - CollapsibleSidebar with Drag-and-Drop to collection folders (`RowDrag` + `DropTargetOver`)
//! - TopBar with instant search and suggestions
//! - ShelfCarousel of active design projects
//! - Virtualized MediaRow list of assets with selection and actions
//! - Toast notifications with interactive Undo

use egui::*;
use rusty_ui::prelude::*;
use rusty_ui::theme::typography;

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
    hovered_folder: Option<usize>,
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
            hovered_folder: None,
            selection: ListSelection::new(),
            toast: None,
            deleted_asset: None,
        }
    }
}

impl DesktopApp for DesktopShellApp {
    fn top_notch(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Workspace Collection Manager").font(typography::bold(12.0)));
        });
    }

    fn ui(&mut self, ui: &mut Ui, _titlebar: &mut Titlebar) {
        let ctx = ui.ctx().clone();

        // Top navigation bar with instant search
        let suggestions = [
            SearchSuggestion::new("Design System Tokens"),
            SearchSuggestion::new("Brand Guidelines PDF"),
            SearchSuggestion::new("SVG Export"),
        ];

        let has_query = !self.search_query.is_empty();
        let top_resp = TopBar::new(&mut self.search_query)
            .search_placeholder("Search design assets, components...")
            .suggestions(&suggestions)
            .show_suggestions(has_query)
            .right_slot(|ui| {
                if Pill::new("New Project").primary(true).show(ui).clicked() {
                    self.toast = Some(ToastState::new("New Project Created", ui.ctx().input(|i| i.time)));
                }
            })
            .show(ui);

        if let Some(idx) = top_resp.suggestion_clicked {
            self.search_query = suggestions[idx].text.to_string();
        }

        // Main Horizontal Area: Collapsible Sidebar + Workspace Content
        ui.horizontal(|ui| {
            let nav_entries = vec![
                NavEntry::new(0, Icon::named("home"), "All Projects").selected(self.active_nav == 0),
                NavEntry::new(1, Icon::named("folder"), "Collections").selected(self.active_nav == 1),
                NavEntry::new(2, Icon::named("image"), "Asset Library").selected(self.active_nav == 2),
                NavEntry::new(3, Icon::named("settings"), "Settings").selected(self.active_nav == 3),
            ];

            let sidebar_resp = CollapsibleSidebar::new(&mut self.sidebar_state, &nav_entries)
                .header(|ui, collapsed| {
                    if !collapsed {
                        ui.label(RichText::new("Design Studio").font(typography::bold(16.0)));
                        ui.label(RichText::new("v1.0 • Standalone").font(typography::regular(11.0)).color(ui.tokens().text_dim));
                        ui.add_space(6.0);
                    }
                })
                .middle(|ui, collapsed| {
                    if !collapsed {
                        ui.add_space(10.0);
                        ui.label(RichText::new("FOLDERS (DRAG TARGETS)").font(typography::semibold(11.0)).color(ui.tokens().text_dim));

                        // Drag-to-folder drop targets
                        for (idx, folder) in self.folders.iter().enumerate() {
                            let (rect, _resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                            let target_status = drop_target(ui, &mut self.row_drag, rect);
                            let is_hovered = self.hovered_folder == Some(idx) || target_status.is_some();

                            let fill_col = if is_hovered {
                                ui.tokens().accent.gamma_multiply(0.2)
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, 6.0, fill_col);
                            ui.painter().text(
                                pos2(rect.left() + 8.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                format!("📁 {} ({})", folder.name, folder.count),
                                typography::regular(13.0),
                                ui.tokens().text,
                            );

                            if let Some(DropTargetOver::Dropped(asset_id)) = target_status {
                                if let Some(asset) = self.assets.iter_mut().find(|a| a.id == asset_id) {
                                    asset.folder = folder.name.clone();
                                    self.toast = Some(ToastState::new(
                                        format!("Moved '{}' into '{}'", asset.name, folder.name),
                                        ui.ctx().input(|i| i.time),
                                    ));
                                }
                            }
                        }
                    }
                })
                .show(ui);

            if let Some(idx) = sidebar_resp.clicked {
                self.active_nav = idx;
            }

            ui.separator();

            // Right Main Content Panel
            ui.vertical(|ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Active Projects ShelfCarousel
                    shelf_header(ui, "Recent Projects", Some("Workspace Overview"), None, Some((true, true)));
                    ShelfCarousel::new("project-shelf", self.project_textures.len(), 170.0, |ui| {
                        let project_names = [
                            "Design Tokens V2",
                            "App Onboarding Redesign",
                            "Iconography Master Set",
                            "Frosted Glass Shaders",
                            "Dark Mode Contrast Audit",
                            "Release 2026 Marketing Kit",
                        ];
                        for (idx, tex) in self.project_textures.iter().enumerate() {
                            let links = [TextLink { label: "Design Team", clickable: true }];
                            let title = project_names.get(idx).unwrap_or(&"Project");
                            MediaCard::new(title, "Edited 2h ago")
                                .image(tex)
                                .links(&links)
                                .width(170.0)
                                .show(ui);
                            ui.add_space(12.0);
                        }
                    }).show(ui);

                    ui.add_space(20.0);
                    ui.heading("Workspace Assets (Drag to Move Folders)");
                    ui.label("Grip any asset row to drag and drop it into a sidebar folder.");
                    ui.add_space(8.0);

                    // Virtualized Asset List with Drag-and-Drop
                    let row_h = 44.0;
                    let list_id = Id::unique("assets-dnd-list");
                    let filtered: Vec<usize> = self.assets
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| {
                            if self.search_query.is_empty() {
                                true
                            } else {
                                a.name.to_lowercase().contains(&self.search_query.to_lowercase())
                            }
                        })
                        .map(|(i, _)| i)
                        .collect();

                    let count = filtered.len();
                    visible_rows(ui, count, row_h, |ui, display_idx| {
                        if let Some(&original_idx) = filtered.get(display_idx) {
                            let asset = &self.assets[original_idx];
                            let is_sel = self.selection.is_selected(original_idx);

                            grip(ui, &mut self.row_drag, list_id, original_idx, &asset.id, row_h);

                            let resp = MediaRow::new(&asset.name)
                                .index(original_idx + 1)
                                .selected(Some(is_sel))
                                .secondary(&[&asset.folder, asset.format, &format!("{} KB", asset.size_kb)])
                                
                                .show(ui);

                            if resp.clicked {
                                self.selection.clear();
                                self.selection.toggle(original_idx);
                            }
                        }
                    });

                    carry(ui, &mut self.row_drag, list_id, |ui, asset_id| {
                        if let Some(a) = self.assets.iter().find(|x| x.id == *asset_id) {
                            ui.label(RichText::new(format!("Moving Asset: {}", a.name)).color(ui.tokens().accent));
                        }
                    });
                });
            });
        });

        // Toast with Undo handling
        if show_toast(&ctx, &mut self.toast) {
            // User clicked Undo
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
