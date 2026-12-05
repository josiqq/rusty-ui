# `rusty-ui`

[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-blue.svg)](LICENSE)

A standalone desktop UI component studio, theme engine, shader backdrop, and shell library built on top of [egui](https://github.com/emilk/egui) and [eframe](https://github.com/emilk/egui/tree/master/crates/eframe).

Derived from the battle-tested, high-fidelity UI layer of **[ytm-rs](https://github.com/grapedjuice/ytm-rs)**, `rusty-ui` decouples all visual widgets, multi-stop spring physics, GPU Dual-Kawase frosted glass blur, animated `Kawarp` domain-warped backdrops, context-scoped theme management, and frameless window controls into an ergonomic, domain-independent Rust UI crate.

---

## Visual Highlights & Core Capabilities

- **Zero Mutable Global State:** Complete contextual theme isolation across multiple contexts and windows (`ctx.theme_state()`, `ctx.ui_theme()`, `ctx.set_preset()`).
- **Dual-Kawase Frosted Glass (`frost`):** True GPU-accelerated frosted glass blur for menus, modals, toasts, sidebars, and floating player bars under OpenGL (`glow`), with translucent solid fallbacks on WebGPU and CPU.
- **`Kawarp` Animated Backdrop:** Multi-color animated domain-warped simplex noise backdrop driven by artwork covers and audio waveforms.
- **Rich Component Catalog:**
  - **Buttons & Badges:** `Pill` (with `hold_to_confirm`), `IconButton` (with angle rotation), `PlayPauseButton` (morph animation and buffering spinner), `Chip` (all 5 styles + segmented positions), `CutoutBadge`, `Keycap`, `StatusBadge`, `Avatar`, `PlayingEqualizer`, and `SpinningDisc`.
  - **Inputs & Controls:** `TextField` (single & multiline), `SearchInput` (top bar, inline, command modes), `Toggle`, `SwitchRow`, `Checkbox`, `SegmentedControl`, `Slider` (unipolar and bipolar with center detent), `VolumeSlider`, `Stepper`, `Select` dropdown, `ColorPicker`, and 10-band `EqualizerBands`.
  - **Cards & Headers:** `ShelfCarousel` (smooth mouse & touch horizontal swipe with paged arrows), `MediaCard` (square, round, clickable `TextLink`s), `FeaturedCard`, `StripeTile`, `ProgressCard`, `HeroHeader`, `BannerHeader`, `Skeleton`, and `MorphLoader`.
  - **Lists & Selection:** Virtualized 5,000+ item list rendering (`visible_rows`), diacritic-insensitive filtering (`inline_filter_box` matching accented text), `Shift`/`Ctrl` multi-selection (`ListSelection`), `FloatingActionBar`, and drag-and-drop reordering (`RowDrag` / `carry` / `grip`).
  - **Overlays & Modals:** Responsive `<860px` `SplitModalSheet` with live speculative settings search, `CommandPalette` (`Ctrl+K`), `ConfirmDialog`, `ShortcutRecorderModal`, `MiniMarkdown`, right-click context menus (`right_click_menu`), and `Toast` with `Undo`.
  - **Playback Bar:** Full-featured desktop transport bar supporting docked and floating pill modes, peeking spinning vinyl disc, A-B looping, seek lip scrubbing, and marquee scrolling titles.
  - **shadcn-style building blocks:**
    - **Actions:** `Button` with `Default` / `Secondary` / `Outline` / `Ghost` / `Destructive` / `Link` variants, `Sm` / `Md` / `Lg` / `Icon` sizes, leading and trailing icons, `loading` and `disabled` states.
    - **Menus:** `DropdownMenu` (or `dropdown` on any response) with `MenuItem` (icon, shortcut hint, destructive, disabled), `menu_label`, `menu_checkbox`, `menu_radio`, and nested `menu_submenu`; a desktop `MenuBar` that switches menus on hover once one is open.
    - **Navigation & disclosure:** `Tabs` (underline or pills, gliding indicator), `Collapsible` and `accordion_item`, `Breadcrumb`, and `Pagination` with elided page runs.
    - **Forms:** `Field` (label, required marker, help or error text) and `RadioGroup` with per-option descriptions.
    - **Feedback:** `Alert` (info / success / warning / destructive, dismissible), `Badge` (solid / soft / outline), `ProgressBar` (determinate or indeterminate), `Spinner`, `EmptyState`, and `separator_label`.
    - **Overlays & data:** `Popover` anchored to a trigger, side `Sheet` with a pinned footer, and a sortable, selectable `DataTable` with `Column` widths and numeric alignment.
    - **Pickers:** `Combobox` (fuzzy, accent-insensitive search with keyboard navigation), `Calendar` (single date or range, 1–3 months, min/max, Monday or Sunday first, sliding month changes), and `DatePicker` / `DatePicker::range` in a popover. Dates use the built-in `Date` and `DateRange` types, so no date crate is required.
    - **More inputs & layout:** `Textarea` that grows with its content and shows a character counter, `ToggleGroup` (single or multiple, optionally joined in an outline), `HoverCard` previews that open after a delay and stay while you move onto them, and `Resizable` panel groups (horizontal or vertical, nestable, with optional grips; double-click a divider to even it out).
    - **Charts:** `LineChart` (line, `area()` and `dashed()` `Series`, monotone curves, hover guide and tooltip), `BarChart` (grouped or `stacked()`), `DonutChart` (donut or pie, center label, legend with shares), `Sparkline`, and `StatCard` KPIs with trend badges. Charts draw in when they first appear and glide to new values when the data changes; axes use `nice_scale` and `compact_number`, and colors come from `chart_color`, which starts at the theme accent.
    - **Icons:** `lucide::*` adds vector Lucide icons (`info`, `save`, `pencil`, `folder_plus`, `arrow_up_down`, …) beyond the bundled icon-font subset.
  - **Entrance animations:** `theme::animations::arrive` cascades page blocks in, as in ytm-rs; the examples wrap it in a small `Reveal` helper.

---

## Built-in Presets

`rusty-ui` includes 9 distinct built-in visual presets with zero hardcoded preset-ID branching:

| Preset ID | Design Aesthetic & Layout Characteristics |
|:---|:---|
| `rusty-ui` | The flagship preset (derived from `ytm-rs`): Kawarp animated backdrop, glass sidebar, docked bottom player bar. |
| `classic` | Sober dark desktop music client aesthetic with clean lines and subtle contrast. |
| `fluent` | Windows 11 WinUI 3 inspired look: gentle rounded corners, subtle translucent surfaces, and clean borders. |
| `liquid-glass` | High-frost floating pill player bar, intense frosted glass on navigation and popups, squircle surfaces. |
| `vinyl-studio` | Warm retro studio ambiance, spinning vinyl disc peeking behind album artwork, tabular typography. |
| `material-tonal` | Tonal chips, accent-tinted controls, responsive spring physics, and animated morphing loaders. |
| `minimal-ink` | High-contrast monochrome ink style, solid neutral backgrounds, fine 1px separators, outline chips. |
| `spotlight-stage` | Vibrant accent gradients, centered transport layout, and progress bar positioned above playback controls. |
| `ad-nextgen` | **AppleTify** by a-dogann: minimal dark skin mixing Apple Music and Spotify, solid black pages, red `#fa243c` accent, bold type, and a floating pill player bar with the song in the middle. Rebuilt in ytm-rs from the Better Lyrics theme. |

Presets written for ytm-rs load as they are with `Preset::from_json_str` (all 30 that ytm-rs ships parse). Sections for views rusty-ui does not have (`lyrics`, `now_playing`, full-screen `cover`) are read and ignored, and fonts that are not installed fall back to Inter.

---

## Cargo Dependency & Feature Matrix

Add `rusty-ui` to your `Cargo.toml`:

```toml
[dependencies]
rusty-ui = "0.1.0"
```

### Feature Flags

| Feature | Description | Default |
|:---|:---|:---:|
| `desktop` | Enables full `eframe` desktop runner (`rusty_ui::desktop::run`), custom `Titlebar`, and input pacers. | **Yes** |
| `glow` | Enables OpenGL Dual-Kawase frosted glass blur (`frost`) and GPU `Kawarp` shader. | **Yes** |
| `art-palette` | Automatic vivid accent extraction and blurred 64x64 texture generation from images. | **Yes** |
| `system-fonts` | Scans host system font directories with baseline-aligned CJK and variable font fallbacks. | **Yes** |
| `os-backdrop` | Native OS window material blur (Mica/Acrylic on Windows, NSVisualEffectView on macOS). | **Yes** |
| `wgpu` | Enables WebGPU / Vulkan / Metal backend for the `Kawarp` shader. | No |
| `images` | Image decoding support via `egui_extras` and `image`. | Enabled by `desktop` |
| `linux-portal` | Follows system dark/light color scheme changes via Freedesktop XDG Desktop Portal. | No |

---

## Quickstart Guide

### 1. Standalone Desktop Application (`rusty_ui::desktop::run`)

When using the `desktop` feature, `rusty-ui` provides an end-to-end runner managing window borders, frameless titlebars, and vsync pacing:

```rust
use egui::*;
use rusty_ui::prelude::*;

struct MyApp;

impl DesktopApp for MyApp {
    fn ui(&mut self, ui: &mut Ui, _titlebar: &mut Titlebar) {
        ui.heading("Hello from Rusty UI!");
        if Pill::new("Click Me").primary(true).show(ui).clicked() {
            println!("Pill clicked!");
        }
    }
}

fn main() -> eframe::Result {
    let config = DesktopConfig {
        title: "My Desktop App".into(),
        initial_preset: Some("rusty-ui".into()),
        ..Default::default()
    };

    rusty_ui::desktop::run(config, |_cc| Box::new(MyApp))
}
```

> **Name clashes with `egui`:** `Button`, `MenuBar`, `ProgressBar`, `Spinner`, and `Slider` exist in both crates. If you glob-import both (`use egui::*; use rusty_ui::prelude::*;`), import the ones you use explicitly, e.g. `use rusty_ui::prelude::{Button, MenuBar};`. Explicit imports take precedence over globs.

### 2. Pure `egui` Integration (`rusty_ui::install`)

If you manage your own `egui` context, integrate `rusty-ui` directly using `rusty_ui::install(&ctx)` and `use rusty_ui::prelude::*;`:

```rust
use egui::Context;
use rusty_ui::prelude::*;

fn setup(ctx: &Context) {
    // Installs bundled fonts, Lucide icons, and default theme state
    rusty_ui::install(ctx);
    ctx.set_preset("liquid-glass");
    ctx.update_theme(|t| t.appearance = Appearance::Dark);
}

fn draw(ui: &mut egui::Ui, active: &mut bool) {
    toggle(ui, active, "Active Setting");
    chip(ui, "Filter Chip", true);
}
```

---

## Runnable Showcase & Example Binaries

All examples support a headless 5-frame verification run by setting `RUSTY_UI_SMOKE=1` or passing `--smoke`:

### 1. Interactive Component Studio (`examples/showcase.rs`)

The full 11-page interactive catalog and live theme editor:

```bash
cargo run --example showcase
```

- **Global Inspector:** Switch between all 9 presets, load custom JSON themes, toggle System/Dark/Light appearance, pick colors or extract accents from procedural artwork, toggle frosted glass, adjust animation speed (`1.0..=4.0` or `Off`), and launch the `Ctrl+K` `CommandPalette`.
- **Overview & Themes:** `GalleryCard` grid of presets, live `KawarpBackground`, and WCAG contrast swatches.
- **Buttons & Badges:** `Button` variants and sizes, `Badge`, `Pill`, `IconButton`, `PlayPauseButton`, `Chip`, `Keycap`, `Avatar`, `PlayingEqualizer`, and `SpinningDisc`.
- **Inputs & Audio Controls:** `TextField`, `SearchInput`, `Toggle`, `SwitchRow`, `Checkbox`, `Slider` (normal & bipolar), `VolumeSlider`, `Stepper`, `Select`, and 10-band `EqualizerBands`.
- **Menus & Navigation:** `DropdownMenu` with shortcuts, checkboxes, radios and submenus, a `MenuBar`, `Tabs`, `Breadcrumb`, and `Pagination`.
- **Feedback:** `Alert`, `ProgressBar`, `Spinner`, loading `Button`, `EmptyState`, and `separator_label`.
- **Data & Forms:** validated `Field`s, `RadioGroup`, an accordion, and a sortable, paginated `DataTable`.
- **Charts:** `StatCard`s, a `LineChart` with area, dashed target and point toggles, a grouped/stacked `BarChart`, a donut/pie `DonutChart`, and `Sparkline` rows. "Shuffle data" shows the charts gliding to new values.
- **Pickers & Layout:** `Combobox`, `DatePicker` (single and range), an inline `Calendar`, `Textarea` with a counter, `ToggleGroup`s, a `HoverCard`, and nested `Resizable` panels.
- **Cards, Carousels & Skeletons:** `ShelfCarousel`, `MediaCard`, `FeaturedCard`, `StripeTile`, `ProgressCard`, `HeroHeader`, `Skeleton`, and `MorphLoader`.
- **Lists & Drag-and-Drop:** 5,000-row virtualized list (`visible_rows`) with diacritic-insensitive filter (`inline_filter_box`), multi-selection (`ListSelection`) + `FloatingActionBar`, and drag-reordering (`RowDrag`).
- **Overlays & Modals:** `Popover`, side `Sheet`, `right_click_menu`, `ConfirmDialog`, `SplitModalSheet`, `ShortcutRecorderModal`, `MiniMarkdown`, and `Toast` with `Undo`.

### 2. Dedicated PlaybackBar Studio (`examples/player_bar.rs`)

A focused studio for the audio playback bar over an audio-reactive `KawarpBackground` canvas:

```bash
cargo run --example player_bar
```

- 1-click preset switching: docked (`rusty-ui`), frosted floating pill (`liquid-glass`), spinning vinyl (`vinyl-studio`), top transport (`spotlight-stage`).
- A-B loop timeline controls (right-click on progress track).
- Long marquee title scrolling with edge fade.
- Procedural cover artwork and real-time palette extraction.
- Live event stream logging of `PlaybackBarOutput`.

### 3. Generic Desktop App Template (`examples/desktop_shell.rs`)

A clean, non-music reference template for general-purpose desktop productivity applications:

```bash
cargo run --example desktop_shell
```

- Design Studio / Workspace Collection Manager with a desktop `MenuBar` (File / Edit / View / Help).
- **All Projects:** project shelf carousel and drag-and-drop of assets into sidebar folders (`RowDrag` + `DropTargetOver`).
- **Collections:** one `Collapsible` per folder, with format badges and an `EmptyState` for empty folders.
- **Asset Library:** `Breadcrumb`, a format filter `DropdownMenu`, a sortable `DataTable`, `Pagination`, and delete with Undo.
- **Settings:** `Tabs`, validated `Field`s, `RadioGroup`, `Alert`, and a loading save `Button`.
- **New Project:** a side `Sheet` with a form (`Textarea` brief, `Combobox` owner, `DatePicker` due date) and pinned footer actions.

### 4. Admin Dashboard (`examples/admin_dashboard.rs`)

A store back office built only from `rusty-ui` components:

```bash
cargo run --example admin_dashboard
```

- **Dashboard:** `StatCard` KPIs with sparklines, a revenue/orders `LineChart` with a dashed last-year comparison, a traffic `DonutChart`, a stacked weekday `BarChart`, recent sales, and the latest orders in a `DataTable`. The date-range menu rescales every figure and the charts glide to the new values.
- **Orders:** status `Tabs`, a `DatePicker::range` date filter, search, a sortable and paginated `DataTable`, and an order detail `Sheet` with refund and ship actions.
- **Customers:** sortable table with `Avatar`s, "Top" badges, and a `HoverCard` preview on each name.
- **Settings:** validated `Field`s, a store `Textarea`, a time zone `Combobox`, a currency `RadioGroup`, notification `SwitchRow`s, and a warning `Alert`.
- **Shell:** sidebar with a pending-orders count, notifications and user `dropdown`s (with a theme submenu), date-range `DropdownMenu`, and a loading "Download report" `Button`.

---

## Architectural Layout

```
rusty-ui/
├── src/
│   ├── lib.rs              # Public prelude facade and crate root
│   ├── desktop.rs          # eframe DesktopApp runner, Titlebar, FramePacer, resize insets
│   ├── theme/              # Presets, WCAG contrast tokens, colors, animations, typography
│   ├── effects/            # Dual-Kawase blur, Kawarp backdrop shaders, squircle meshes, shadows
│   ├── components/         # Buttons, badges, cards, dialogs, inputs, lists, menus, navigation, player_bar, tooltips
│   └── utils/              # SVG rasterization, Lucide icons, diacritic folding, BiDi layout, wheel physics
└── examples/
    ├── showcase.rs         # 6-page interactive component studio & theme editor
    ├── player_bar.rs       # Dedicated PlaybackBar studio & audio visualizer
    └── desktop_shell.rs    # Generic desktop application reference template
```

---

## License & Legal Attributions

`rusty-ui` is licensed under the **GNU General Public License v3.0 only** (`GPL-3.0-only`). See [LICENSE](LICENSE) for the complete license text.

For full third-party attributions and license details, see [NOTICE.md](NOTICE.md):
- **ytm-rs:** Upstream UI, shader, and theme engine source code (GPL-3.0-only).
- **Kawarp Shaders:** Domain-warped backdrop algorithm (MIT License © 2026 Better Lyrics).
- **Bundled Fonts:** Inter, DM Sans, Figtree, Google Sans Flex, Instrument Sans (SIL Open Font License 1.1).
- **Icon Assets:** Lucide Icons (ISC and MIT Licenses).
