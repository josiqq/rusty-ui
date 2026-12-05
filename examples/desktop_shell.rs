// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Generic Desktop Application Reference Template (`desktop_shell.rs`).
//!
//! A generic desktop application (Design Studio / Workspace Collection Manager) demonstrating
//! that `rusty-ui` powers non-music desktop applications cleanly.
//!
//! Features:
//! - Custom frameless Titlebar with window management (content stays clear of the buttons)
//! - Desktop MenuBar (File / Edit / View / Help) next to a TopBar with live search suggestions
//! - CollapsibleSidebar with drag-and-drop of assets onto collection folders
//! - All Projects: ShelfCarousel of projects and a draggable MediaRow asset list
//! - Collections: an accordion per folder with badges and empty states
//! - Asset Library: breadcrumb, filter dropdown, sortable DataTable and pagination
//! - Settings: tabs, validated fields, radio groups, alerts and a loading save button
//! - "New Project" side Sheet with a form, and toasts with Undo

mod common;

use common::{Reveal, ShellRects, caption, content_card, page_title, section_title, sidebar_brand};
use egui::*;
use rusty_ui::prelude::*;
// Explicit imports win over the `egui::*` glob for names both crates export.
use rusty_ui::prelude::{Button, MenuBar};
use rusty_ui::theme::animations::arrive;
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
}

// ------------------------------------------------------------------ Application State

struct DesktopShellApp {
    sidebar_state: SidebarState,
    active_nav: usize,
    nav_since: f64,
    search_query: String,
    folders: Vec<Folder>,
    assets: Vec<Asset>,
    project_textures: Vec<TextureHandle>,
    row_drag: Option<RowDrag<usize>>,
    selection: ListSelection,
    toast: Option<ToastState>,
    deleted_asset: Option<(usize, Asset)>,

    // Menu bar
    compact_rows: bool,
    show_folders: bool,
    // New project sheet
    sheet_open: bool,
    new_name: String,
    new_template: usize,
    new_brief: String,
    new_due: Option<Date>,
    new_owner: Option<usize>,
    new_submitted: bool,
    // Collections
    open_folder: Option<usize>,
    // Asset library
    lib_sort: Option<TableSort>,
    lib_page: usize,
    lib_format: usize,
    lib_selected: Option<usize>,
    // Settings
    settings_tab: usize,
    workspace_name: String,
    default_view: usize,
    appearance: usize,
    notify_mentions: bool,
    notify_digest: bool,
    save_until: f64,
}

/// Format filters offered in the Asset Library dropdown (index 0 = all).
const FORMATS: [&str; 7] = ["All formats", "SVG", "PNG", "PDF", "JSON", "FIG", "WGSL"];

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
            Folder { name: "Design System".into() },
            Folder { name: "Brand Guidelines".into() },
            Folder { name: "Marketing Assets".into() },
            Folder { name: "Wireframes".into() },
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
            nav_since: 0.0,
            search_query: String::new(),
            folders,
            assets,
            project_textures,
            row_drag: None,
            selection: ListSelection::new(),
            toast: None,
            deleted_asset: None,
            compact_rows: false,
            show_folders: true,
            sheet_open: false,
            new_name: String::new(),
            new_template: 0,
            new_brief: String::new(),
            new_due: None,
            new_owner: None,
            new_submitted: false,
            open_folder: Some(0),
            lib_sort: Some(TableSort { column: 0, ascending: true }),
            lib_page: 0,
            lib_format: 0,
            lib_selected: None,
            settings_tab: 0,
            workspace_name: "Design Studio".into(),
            default_view: 0,
            appearance: 2,
            notify_mentions: true,
            notify_digest: false,
            save_until: 0.0,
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
        let menu_w = 230.0;
        let menu_rect = shell.top.with_max_x(shell.top.left() + menu_w);
        ui.scope_builder(UiBuilder::new().max_rect(menu_rect).layout(Layout::left_to_right(Align::Center)), |ui| {
            self.menu_bar(ui);
        });
        let top_resp = ui
            .scope_builder(UiBuilder::new().max_rect(shell.top.with_min_x(menu_rect.right() + 8.0)), |ui| {
                TopBar::new(&mut self.search_query)
                    .search_placeholder("Search design assets, components...")
                    .suggestions(&suggestions)
                    .show_suggestions(has_query)
                    .right_slot(|ui| {
                        if Button::new("New Project").icon(lucide::plus()).show(ui).clicked() {
                            self.sheet_open = true;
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
        let show_folders = self.show_folders;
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
                        if collapsed || !show_folders {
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
                            let count = assets.iter().filter(|a| a.folder == folder.name).count();
                            ui.painter().text(
                                pos2(rect.right() - 10.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                count.to_string(),
                                typography::semibold(12.0),
                                ui.tokens().text_faint,
                            );

                            if let Some(DropTargetOver::Dropped(asset_id)) = target_status {
                                if let Some(asset) = assets.iter_mut().find(|a| a.id == asset_id) {
                                    asset.folder = folder.name.clone();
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
            if self.active_nav != idx {
                self.active_nav = idx;
                self.nav_since = ctx.input(|i| i.time);
            }
        }
        arrive::page(&ctx, self.nav_since);

        // ---- Main content card
        let content = shell.content(sidebar_resp.width);
        content_card(ui, content, self.active_nav, |ui| {
            let r = &mut Reveal::new(ui, ("nav", self.active_nav));
            match self.active_nav {
                0 => self.projects_page(ui, r),
                1 => self.collections_page(ui, r),
                2 => self.library_page(ui, r),
                _ => self.settings_page(ui, r),
            }
        });

        self.new_project_sheet(&ctx);

        // ---- Toast with Undo handling
        if show_toast(&ctx, &mut self.toast) {
            if let Some((idx, asset)) = self.deleted_asset.take() {
                self.assets.insert(idx.min(self.assets.len()), asset);
                self.toast = None;
            }
        }
    }
}

// ------------------------------------------------------------------ Pages

impl DesktopShellApp {
    fn menu_bar(&mut self, ui: &mut Ui) {
        let now = ui.ctx().input(|i| i.time);
        let mut picked: Option<&str> = None;
        let mut go: Option<usize> = None;
        MenuBar::new("shell-menubar").show(ui, |bar| {
            bar.menu("File", 240.0, |ui| {
                if MenuItem::new("New project…").icon(lucide::file_plus()).shortcut("Ctrl+N").show(ui) {
                    self.sheet_open = true;
                }
                if MenuItem::new("New collection").icon(lucide::folder_plus()).shortcut("Shift+Ctrl+N").show(ui) {
                    picked = Some("New collection");
                }
                menu_divider(ui);
                if MenuItem::new("Export assets…").icon(icon::DOWNLOAD).shortcut("Ctrl+E").show(ui) {
                    picked = Some("Export started");
                }
                menu_divider(ui);
                if MenuItem::new("Settings").icon(icon::SETTINGS).shortcut("Ctrl+,").show(ui) {
                    go = Some(3);
                }
                if MenuItem::new("Quit").shortcut("Ctrl+Q").show(ui) {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            });
            bar.menu("Edit", 220.0, |ui| {
                if MenuItem::new("Undo").icon(lucide::undo()).shortcut("Ctrl+Z").show(ui) {
                    picked = Some("Undo");
                }
                if MenuItem::new("Redo").icon(lucide::redo()).shortcut("Ctrl+Y").show(ui) {
                    picked = Some("Redo");
                }
                menu_divider(ui);
                if MenuItem::new("Find").icon(icon::SEARCH).shortcut("Ctrl+F").show(ui) {
                    picked = Some("Use the search bar");
                }
            });
            bar.menu("View", 230.0, |ui| {
                for (i, label) in ["All Projects", "Collections", "Asset Library", "Settings"].iter().enumerate() {
                    let mut nav = self.active_nav;
                    if menu_radio(ui, &mut nav, i, label) {
                        go = Some(i);
                    }
                }
                menu_divider(ui);
                menu_checkbox(ui, &mut self.show_folders, "Sidebar folders");
                menu_checkbox(ui, &mut self.compact_rows, "Compact table rows");
                menu_submenu(ui, Some(lucide::sun()), "Appearance", 160.0, |ui| {
                    let mut a = self.appearance;
                    if menu_radio(ui, &mut a, 0, "System")
                        | menu_radio(ui, &mut a, 1, "Light")
                        | menu_radio(ui, &mut a, 2, "Dark")
                    {
                        self.set_appearance(ui.ctx(), a);
                    }
                });
            });
            bar.menu("Help", 220.0, |ui| {
                if MenuItem::new("Documentation").icon(lucide::circle_help()).shortcut("F1").show(ui) {
                    picked = Some("Documentation");
                }
                if MenuItem::new("About Design Studio").icon(lucide::info()).show(ui) {
                    picked = Some("Design Studio v1.0, built with rusty-ui");
                }
            });
        });
        if let Some(p) = picked {
            self.toast = Some(ToastState::new(p, now));
        }
        if let Some(i) = go {
            if self.active_nav != i {
                self.active_nav = i;
                self.nav_since = now;
            }
        }
    }

    fn set_appearance(&mut self, ctx: &Context, choice: usize) {
        self.appearance = choice;
        let mode = match choice {
            0 => Appearance::System,
            1 => Appearance::Light,
            _ => Appearance::Dark,
        };
        ctx.update_theme(|t| t.appearance = mode);
    }

    fn projects_page(&mut self, ui: &mut Ui, r: &mut Reveal) {

        // Recent projects carousel
        let arrows = shelf_arrows(ui, "project-shelf", false);
        let (left, right) = r.next(ui, |ui| shelf_header(ui, "Recent Projects", Some("Workspace overview"), None, Some(arrows)));
        let cards = Reveal::new(ui, ("project-cards", self.active_nav));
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
                cards.at(ui, idx, |ui| {
                    MediaCard::new(project_names.get(idx).copied().unwrap_or("Project"), "Edited 2h ago")
                        .image(tex)
                        .links(&links)
                        .width(168.0)
                        .show(ui)
                });
            }
        })
        .nudge(right as i32 - left as i32)
        .gap(16.0)
        .show(ui);

        ui.add_space(28.0);
        r.next(ui, |ui| section_title(ui, "Workspace Assets", "Grab the handle on any row and drop it onto a folder in the sidebar."));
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

        let rows = Reveal::new(ui, ("asset-rows", self.active_nav));
        visible_rows(ui, filtered.len(), row_h, |ui, display_idx| rows.at(ui, display_idx + 2, |ui| {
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
        }));

        carry(ui, &mut self.row_drag, list_id, |ui, asset_id| {
            if let Some(a) = self.assets.iter().find(|x| x.id == *asset_id) {
                ui.label(RichText::new(format!("Moving: {}", a.name)).color(ui.tokens().accent));
            }
        });
    }

    fn collections_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Collections", "Folders group related assets. Drag rows from All Projects onto a folder in the sidebar."));
        let now = ui.ctx().input(|i| i.time);
        for (i, folder) in self.folders.iter().enumerate() {
            let items: Vec<&Asset> = self.assets.iter().filter(|a| a.folder == folder.name).collect();
            let total_kb: u32 = items.iter().map(|a| a.size_kb).sum();
            let subtitle = format!("{} asset{} · {}", items.len(), if items.len() == 1 { "" } else { "s" }, human_size(total_kb));
            let mut is_open = self.open_folder == Some(i);
            let out = r.next(ui, |ui| {
                Collapsible::new(&folder.name, &mut is_open)
                    .icon(lucide::folder())
                    .subtitle(&subtitle)
                    .show(ui, |ui| {
                        if items.is_empty() {
                            EmptyState::new(lucide::folder(), "This collection is empty")
                                .description("Drag assets onto it from the All Projects list.")
                                .show(ui, |ui| {
                                    if Button::new("Browse assets").outline().small().show(ui).clicked() {
                                        ui.ctx().data_mut(|d| d.insert_temp(Id::unique("shell-go-projects"), true));
                                    }
                                });
                            return;
                        }
                        for a in &items {
                            ui.horizontal(|ui| {
                                ui.set_min_height(34.0);
                                let (ir, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                                icon_at(ui, ir.center(), lucide::file(), 15.0, ui.tokens().text_dim);
                                cell_text(ui, &a.name, true);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    cell_text(ui, &human_size(a.size_kb), false);
                                    ui.add_space(12.0);
                                    Badge::new(a.format).neutral().variant(BadgeVariant::Outline).show(ui);
                                });
                            });
                        }
                    })
            });
            if out.toggled {
                self.open_folder = is_open.then_some(i);
            }
        }
        if ui.ctx().data_mut(|d| d.remove_temp::<bool>(Id::unique("shell-go-projects"))).unwrap_or(false) {
            self.active_nav = 0;
            self.nav_since = now;
        }
    }

    fn library_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        if let Some(i) = r.next(ui, |ui| Breadcrumb::new(&["Workspace", "Design Studio", "Asset Library"]).show(ui)) {
            if i < 2 {
                self.active_nav = 0;
                self.nav_since = ui.ctx().input(|t| t.time);
            }
        }
        ui.add_space(6.0);
        r.next(ui, |ui| page_title(ui, "Asset Library", "Every file in the workspace. Sort by clicking a column header."));

        let now = ui.ctx().input(|i| i.time);
        r.next(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let label = FORMATS[self.lib_format];
                let mut fmt = self.lib_format;
                DropdownMenu::from_button(Button::new(label).outline().icon(lucide::layout_grid()).trailing_icon(icon::CHEVRON_DOWN))
                    .width(200.0)
                    .show(ui, |ui| {
                        menu_label(ui, "Format");
                        for (i, f) in FORMATS.iter().enumerate() {
                            menu_radio(ui, &mut fmt, i, f);
                        }
                    });
                if fmt != self.lib_format {
                    self.lib_format = fmt;
                    self.lib_page = 0;
                }
                if Button::new("Upload").secondary().icon(icon::UPLOAD).show(ui).clicked() {
                    self.toast = Some(ToastState::new("Upload dialog would open here", now));
                }
                if let Some(sel) = self.lib_selected.and_then(|id| self.assets.iter().position(|a| a.id == id)) {
                    if Button::new("Delete").destructive().small().icon(icon::TRASH_2).show(ui).clicked() {
                        let removed = self.assets.remove(sel);
                        self.toast = Some(ToastState::with_undo(format!("Deleted '{}'", removed.name), now));
                        self.deleted_asset = Some((sel, removed));
                        self.lib_selected = None;
                    }
                }
            });
        });
        ui.add_space(12.0);

        const PER_PAGE: usize = 5;
        let query = self.search_query.to_lowercase();
        let mut order: Vec<usize> = (0..self.assets.len())
            .filter(|&i| {
                let a = &self.assets[i];
                (self.lib_format == 0 || a.format == FORMATS[self.lib_format])
                    && (query.is_empty() || a.name.to_lowercase().contains(&query))
            })
            .collect();
        if let Some(s) = self.lib_sort {
            let assets = &self.assets;
            order.sort_by(|&a, &b| {
                let (a, b) = (&assets[a], &assets[b]);
                let o = match s.column {
                    0 => a.name.cmp(&b.name),
                    1 => a.folder.cmp(&b.folder),
                    2 => a.format.cmp(b.format),
                    _ => a.size_kb.cmp(&b.size_kb),
                };
                if s.ascending { o } else { o.reverse() }
            });
        }

        if order.is_empty() {
            r.next(ui, |ui| {
                EmptyState::new(icon::SEARCH, "No assets found")
                    .description("Try another format or clear the search.")
                    .show(ui, |ui| {
                        if Button::new("Clear filters").outline().show(ui).clicked() {
                            self.lib_format = 0;
                            self.search_query.clear();
                        }
                    })
            });
            return;
        }

        let pages = order.len().div_ceil(PER_PAGE);
        self.lib_page = self.lib_page.min(pages - 1);
        let shown: Vec<usize> = order.iter().copied().skip(self.lib_page * PER_PAGE).take(PER_PAGE).collect();
        let columns = [
            Column::new("Name").fill(2.0).sortable(true),
            Column::new("Folder").fill(1.2).sortable(true),
            Column::new("Format").fixed(110.0).sortable(true),
            Column::new("Size").fixed(110.0).sortable(true).numeric(true),
        ];
        let selected = self.lib_selected.and_then(|id| shown.iter().position(|&i| self.assets[i].id == id));
        let assets = &self.assets;
        let row_h = if self.compact_rows { 36.0 } else { 48.0 };
        let out = r.next(ui, |ui| {
            DataTable::new("asset-library", &columns, shown.len())
                .row_height(row_h)
                .sort(&mut self.lib_sort)
                .selected(selected)
                .show(ui, |ui, row, col| {
                    let a = &assets[shown[row]];
                    match col {
                        0 => {
                            let (ir, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                            icon_at(ui, ir.center(), lucide::file(), 15.0, ui.tokens().text_dim);
                            cell_text(ui, &a.name, true);
                        }
                        1 => { cell_text(ui, &a.folder, false); }
                        2 => { Badge::new(a.format).neutral().variant(BadgeVariant::Outline).show(ui); }
                        _ => { cell_text(ui, &human_size(a.size_kb), false); }
                    }
                })
        });
        if let Some(row) = out.clicked_row {
            self.lib_selected = Some(self.assets[shown[row]].id);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let start = self.lib_page * PER_PAGE;
            caption(ui, &format!("{}–{} OF {} ASSETS", start + 1, start + shown.len(), order.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    Pagination::new(&mut self.lib_page, pages).show(ui);
                });
            });
        });
    }

    fn settings_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Settings", "Workspace preferences, appearance and notifications."));
        let now = ui.ctx().input(|i| i.time);
        let tabs = [(0, "General"), (1, "Appearance"), (2, "Notifications")];
        r.next(ui, |ui| Tabs::new(&mut self.settings_tab, &tabs).show(ui));
        ui.add_space(20.0);

        r.next(ui, |ui| {
            ui.scope(|ui| {
                ui.set_max_width(560.0);
                ui.spacing_mut().item_spacing.y = 18.0;
                match self.settings_tab {
                    0 => {
                        let err = self.workspace_name.trim().is_empty().then_some("The workspace needs a name.");
                        Field::new("Workspace name").required(true).description("Shown in the sidebar and window title.").error(err).show(ui, |ui| {
                            TextField::new(&mut self.workspace_name).width(ui.available_width()).show(ui);
                        });
                        Field::new("Open on start").show(ui, |ui| {
                            let views = [(0, "All Projects"), (1, "Collections"), (2, "Asset Library")];
                            RadioGroup::new(&mut self.default_view, &views)
                                .descriptions(&["Recent projects and every asset.", "Folders and what's inside them.", "The sortable file table."])
                                .show(ui);
                        });
                    }
                    1 => {
                        Field::new("Theme").description("System follows your desktop's light or dark setting.").show(ui, |ui| {
                            let modes = [(0, "System"), (1, "Light"), (2, "Dark")];
                            let mut a = self.appearance;
                            if RadioGroup::new(&mut a, &modes).horizontal(true).show(ui).changed() {
                                self.set_appearance(ui.ctx(), a);
                            }
                        });
                        Field::new("Table density").show(ui, |ui| {
                            SwitchRow::new(&mut self.compact_rows, "Compact rows").hint(Some("Fit more assets on screen")).show(ui);
                        });
                    }
                    _ => {
                        Alert::new("Desktop notifications are off")
                            .description("Your system blocks notifications from Design Studio. Enable them in system settings to get alerts.")
                            .intent(Intent::Warning)
                            .show(ui);
                        SwitchRow::new(&mut self.notify_mentions, "Mentions").hint(Some("When someone mentions you in a comment")).show(ui);
                        SwitchRow::new(&mut self.notify_digest, "Weekly digest").hint(Some("A summary of workspace activity every Monday")).show(ui);
                    }
                }
                separator(ui);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let saving = now < self.save_until;
                    let valid = !self.workspace_name.trim().is_empty();
                    if Button::new(if saving { "Saving…" } else { "Save changes" })
                        .icon(lucide::save())
                        .loading(saving)
                        .disabled(!valid)
                        .show(ui)
                        .clicked()
                    {
                        self.save_until = now + 1.2;
                        self.toast = Some(ToastState::new("Settings saved", now));
                    }
                    if Button::new("Discard").ghost().show(ui).clicked() {
                        self.workspace_name = "Design Studio".into();
                        self.default_view = 0;
                    }
                });
            });
        });
    }

    fn new_project_sheet(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        let mut create = false;
        let mut cancel = false;
        let name_err = (self.new_submitted && self.new_name.trim().is_empty()).then_some("Give the project a name.");
        let name = &mut self.new_name;
        let template = &mut self.new_template;
        let (brief, due, owner) = (&mut self.new_brief, &mut self.new_due, &mut self.new_owner);
        Sheet::new("new-project", "New project", &mut self.sheet_open)
            .description("Start from a template. You can change everything later.")
            .width(420.0)
            .show_with_footer(
                ctx,
                |ui| {
                    ui.spacing_mut().item_spacing.y = 18.0;
                    Field::new("Project name").required(true).error(name_err).show(ui, |ui| {
                        TextField::new(name).hint("Spring campaign").width(ui.available_width()).show(ui);
                    });
                    Field::new("Template").show(ui, |ui| {
                        let opts = [(0, "Blank canvas"), (1, "Brand kit"), (2, "App mockups")];
                        RadioGroup::new(template, &opts)
                            .descriptions(&["An empty project.", "Logo, colors and type styles.", "Phone and desktop frames."])
                            .show(ui);
                    });
                    Field::new("Brief").description("What should this project deliver?").show(ui, |ui| {
                        Textarea::new(brief).hint("Goals, audience, deliverables…").rows(2, 6).max_chars(240).show(ui);
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let half = (ui.available_width() - 12.0) / 2.0;
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            Field::new("Owner").show(ui, |ui| {
                                const PEOPLE: [(usize, &str); 6] =
                                    [(0, "Ada Lovelace"), (1, "Grace Hopper"), (2, "Linus Torvalds"), (3, "Margaret Hamilton"), (4, "Ken Thompson"), (5, "Barbara Liskov")];
                                Combobox::new("owner", owner, &PEOPLE).placeholder("Assign…").search_hint("Search people…").width(half).show(ui);
                            });
                        });
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            Field::new("Due date").show(ui, |ui| {
                                DatePicker::new("due", due).placeholder("No due date").min(Date::today()).width(half).show(ui);
                            });
                        });
                    });
                    Alert::new("Projects sync automatically").description("Collaborators see changes as soon as you save.").intent(Intent::Info).show(ui);
                },
                Some(|ui: &mut Ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::new("Create project").show(ui).clicked() {
                        create = true;
                    }
                    if Button::new("Cancel").ghost().show(ui).clicked() {
                        cancel = true;
                    }
                }),
            );
        if create {
            self.new_submitted = true;
            if !self.new_name.trim().is_empty() {
                self.toast = Some(ToastState::new(format!("Created '{}'", self.new_name.trim()), now));
                self.new_name.clear();
                self.new_brief.clear();
                self.new_due = None;
                self.new_owner = None;
                self.new_submitted = false;
                self.sheet_open = false;
            }
        }
        if cancel {
            self.new_submitted = false;
            self.sheet_open = false;
        }
    }
}

fn human_size(kb: u32) -> String {
    if kb >= 1024 {
        format!("{:.1} MB", kb as f32 / 1024.0)
    } else {
        format!("{kb} KB")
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
