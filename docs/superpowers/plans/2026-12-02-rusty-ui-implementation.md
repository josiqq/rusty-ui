# rusty-ui Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `rusty-ui` at `/home/josiw/Escritorio/rusty-ui` as a standalone `GPL-3.0-only` Rust + `egui` `0.37` desktop component library extracted from `ytm-rs`—preserving its exact visual aesthetics, animations, dark/light themes, shaders, and composite controls—along with `showcase`, `player_bar`, and `desktop_shell` runnable examples.

**Architecture:** Single modular crate (`rusty_ui`) storing all active theme, preset, and animation state per `egui::Context` (`ThemeState` in `ctx.data`, with scoped overrides `ui.with_dark_mode` / `ui.with_accent`) rather than process-global statics. Exposes a dual API (1-line ergonomic functions + fluent `Builder` structs) over `egui = "0.37.0"`, with default `eframe = "0.37"` + `glow` desktop support (Dual-Kawase `frost` blur, `Kawarp` background shader, custom frameless `Titlebar` with curved notch, smooth `SmoothWheel` + `Autoscroll`) and clean fallback under `--no-default-features`.

**Tech Stack:** Rust (`edition = "2024"`), `egui 0.37.0`, `eframe 0.37` (`glow` default, `wgpu 30.0.1` optional), `egui_extras 0.37.0`, `image 0.25`, `skrifa 0.44`, `memmap2 0.9`, `unicode-bidi 0.3`, `unicode-normalization 0.1`, `serde` / `serde_json 1.0`.

**Spec:** `/home/josiw/.gemini/antigravity-cli/brain/97261f2b-ead7-407f-bb12-a3b437bef469/2026-12-02-rusty-ui-design.md` (copied into `/home/josiw/Escritorio/rusty-ui/docs/superpowers/specs/2026-12-02-rusty-ui-design.md` in Task 1; reference audit at `/home/josiw/.gemini/antigravity-cli/brain/97261f2b-ead7-407f-bb12-a3b437bef469/ytm_rs_ui_investigation.md`).

## Global Constraints

- **Original repo untouched:** Never modify, stage, or write any file inside `/home/josiw/Escritorio/ytm-rs`; read from it strictly as source reference. All work happens inside `/home/josiw/Escritorio/rusty-ui`.
- **License & attribution (`GPL-3.0-only`):** `Cargo.toml` sets `license = "GPL-3.0-only"`. Copy `LICENSE` verbatim from `/home/josiw/Escritorio/ytm-rs/LICENSE`, copy all `assets/fonts/LICENSE-*.txt`, include `NOTICE.md` crediting `grapedjuice/ytm-rs`, Kawarp (`MIT © 2026 Better Lyrics`), SIL OFL 1.1 fonts, and ISC/MIT Lucide icons, and place a GPLv3 Section 5a modification notice header (`// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).`) at the top of derived `.rs` modules.
- **Excluded assets:** Never copy `/home/josiw/Escritorio/ytm-rs/assets/themes/covers/*.jpg` or third-party unlicensed preset JSONs; ship only the 8 clean presets defined in Task 1 and procedural previews.
- **Zero YouTube Music coupling & zero `tr!`:** No `App`, `Track`, `Card`, `Target`, `Action`, `Backend`, `SongRating`, Google CDN URL rewriters (`sized`/`ytimg_max`), or `fluent-templates` macros anywhere in `rusty-ui`.
- **Zero process-global mutable theme state:** No `static AtomicBool`/`AtomicUsize`/`AtomicU32` for light/dark mode, active preset, glass scale, or animation speed; all live in `egui::Context`.
- **Zero preset-ID branching:** No code outside `src/theme/presets.rs` tests may branch on `preset.id`.
- **Zero `[patch.crates-io]` & zero mandatory Linux C libs:** Depend on upstream crates.io `egui = "0.37.0"` / `eframe = "0.37"` directly; keep `dbus` behind opt-in `linux-portal`, and never depend on `openssl`, `gtk`, or `alsa`.
- **Verification gates:** Every task must keep `cargo test --locked`, `cargo check --no-default-features`, and `cargo clippy --locked --all-targets -- -D warnings` green. Copy people see uses American English ("color", "center", "canceled") in `Default` `Labels`.

## Review Focus

1. **Zero/negative/NaN geometry & media bounds (`rect.width() <= 0.0`, `radius > rect.width()`, `duration = 0.0` or `f32::NAN`, `lo >= hi`):** Must never divide by zero, panic, or emit non-finite `Pos2` vertices into `egui::Mesh` across `squircle()`, `galley()`, `Slider`, and `PlaybackBar`. *(Pinned by tests in Tasks 3, 4, 6, and 10.)*
2. **Multi-`egui::Context` isolation & scoped override restoration:** Two `egui::Context` instances configured with different presets/modes in parallel threads must never bleed state into each other, and `ui.with_dark_mode` / `ui.with_accent` must restore outer `ThemeState` and `egui::Visuals` immediately on scope exit. *(Pinned by `contexts_isolate_themes_and_restore_scoped_overrides` in Task 2.)*
3. **External `ytm-rs` JSON presets & BOM/partial `theme.conf` files:** `Preset::from_json_str` must accept full `ytm-rs` preset JSONs containing `"lyrics"` blocks while still rejecting misspelled UI fields (`deny_unknown_fields`), and `FileTheme::parse` must handle UTF-8 BOM, UTF-16 LE BOM, partial keys, and guarantee WCAG `>= 3.0:1` contrast via `deepen`/`on_fill`. *(Pinned by tests in Tasks 1 and 2.)*
4. **Degenerate or adversarial SVG path strings in `VectorIcon`:** Empty `d: ""`, `Z` followed by stray numbers (`"M0 0 L10 10 Z 99"`), zero-radius arcs (`"M0 0 A0 0 0 1 1 10 10"`), or `view: [0.0, 0.0]` must terminate cleanly and return finite coverage pixels without infinite loops or panics. *(Pinned by `svg_rasterizer_handles_degenerate_paths_and_z_numbers` in Task 4.)*
5. **Unfrosted transparency readability fallback:** Whenever `effects::blur::glass_ready(ctx)` is `false` (headless tests, `--no-default-features`, `wgpu`, or `glass_enabled == false`), presets with low `menu_look.alpha` or `toast_look.alpha` (e.g. `0.25`) must clamp background alpha to `>= 0.85` so popups, modals, and toasts never turn illegible. *(Pinned by `unfrosted_surfaces_clamp_minimum_readable_alpha` in Tasks 2 and 3.)*

---

### Task 1: Repository Bootstrap, Legal Notices, Bundled Fonts & Declarative `Preset` Engine

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/Cargo.toml`
- Create: `/home/josiw/Escritorio/rusty-ui/build.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/.gitignore`
- Create: `/home/josiw/Escritorio/rusty-ui/LICENSE`
- Create: `/home/josiw/Escritorio/rusty-ui/NOTICE.md`
- Create: `/home/josiw/Escritorio/rusty-ui/assets/fonts/` (copied `.ttf` + `LICENSE-*.txt` from `/home/josiw/Escritorio/ytm-rs/assets/fonts/`)
- Create: `/home/josiw/Escritorio/rusty-ui/assets/presets/{rusty-ui,classic,fluent,liquid-glass,vinyl-studio,material-tonal,minimal-ink,spotlight-stage}.json`
- Create: `/home/josiw/Escritorio/rusty-ui/docs/superpowers/specs/2026-12-02-rusty-ui-design.md`
- Create: `/home/josiw/Escritorio/rusty-ui/docs/superpowers/plans/2026-12-02-rusty-ui-implementation.md`
- Create: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/theme/mod.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/theme/presets.rs`

**Interfaces:**
- Consumes: `/home/josiw/Escritorio/ytm-rs/src/preset.rs` (`L18–300`, `L736–2189`), `/home/josiw/Escritorio/ytm-rs/build.rs` (`L60–76`), `/home/josiw/Escritorio/ytm-rs/assets/fonts/*`, `/home/josiw/Escritorio/ytm-rs/assets/themes/presets/{ytm-rs,classic,fluent}.json`.
- Produces (`rusty_ui::theme::presets`):
  - `pub const DEFAULT_ID: &str = "rusty-ui";`
  - `pub const LEGACY_DEFAULT_ID: &str = "ytm-rs";`
  - Declarative `#[derive(Clone, Debug, Deserialize)]` types: `Preset`, `Background`, `BgMode`, `CoverLayer`, `Overlay`, `VideoBackdrop`, `CoverStyle`, `NowPlayingStyle`, `Chrome`, `PlayerBar`, `ProgressAt`, `PlayButton`, `TimeAt`, `BarLayout`, `AppStyle`, `PageBg`, `SidebarStyle`, `NavStyle`, `ChipStyle`, `Weight`, `Controls`, `FocusRing`, `GlassLook`, `NavItem`, `ChipLook`, `CardLook`, `RowLook`, `QueueLook`, `MenuLook`, `SearchLook`, `TopBarLook`, `ToastLook`, `ToggleLook`, `InputLook`, `VectorIcon`. (`Preset` includes `#[serde(default)] pub lyrics: serde::de::IgnoredAny` while keeping `#[serde(default, deny_unknown_fields)]` on UI structs.)
  - `pub fn builtin() -> &'static [Arc<Preset>]`
  - `pub fn get_builtin(id: &str) -> Arc<Preset>` (maps `"ytm-rs"` or unknown IDs to `DEFAULT_ID`)
  - `pub fn from_json_str(json: &str) -> Result<Preset, serde_json::Error>`
  - `pub fn hex(s: &str) -> Option<egui::Color32>`
  - `pub fn paint(name: &str, accent: egui::Color32) -> egui::Color32`
  - `pub fn derived_light(dark: egui::Color32) -> egui::Color32`

- [ ] **Step 1: Initialize `/home/josiw/Escritorio/rusty-ui`, copy legal/font/doc files, and write `Cargo.toml` + `build.rs` + minimal `src/` skeleton**

Initialize `git init` at `/home/josiw/Escritorio/rusty-ui`. Copy `LICENSE` and `assets/fonts/*` from `/home/josiw/Escritorio/ytm-rs`, copy the spec and plan into `docs/superpowers/`, write `NOTICE.md`, configure `Cargo.toml` with the exact feature matrix from Spec §5.2 (`edition = "2024"`, `license = "GPL-3.0-only"`, `egui = "0.37.0"`, optional `eframe = "0.37"`, `egui_extras = "0.37.0"`, `image = "0.25.10"`, `skrifa = "0.44.0"`, `memmap2 = "0.9.11"`, `wgpu = "30.0.1"`, `unicode-bidi = "0.3"`, `unicode-normalization = "0.1.26"`, `serde`, `serde_json`, `log`), and write `build.rs` generating `OUT_DIR/theme_presets.rs` from `assets/presets/*.json`.

- [ ] **Step 2: Write failing unit tests in `src/theme/presets.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_builtin_presets_parse_and_alias_ytm_rs() {
        assert_eq!(builtin().len(), 8);
        assert_eq!(builtin()[0].id, DEFAULT_ID);
        assert_eq!(get_builtin("ytm-rs").id, DEFAULT_ID);
        assert_eq!(get_builtin("nonexistent").id, DEFAULT_ID);
        assert_eq!(get_builtin("liquid-glass").id, "liquid-glass");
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

        let typo = r#"{ "id": "bad", "app": { "squirkle": true } }"#;
        assert!(from_json_str(typo).is_err(), "unknown UI fields must be rejected");
    }

    #[test]
    fn nothing_outside_presets_branches_on_preset_ids() {
        // Scan every .rs file in src/ except presets.rs and assert none contain `id == "<preset>"`
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert_no_preset_id_branches(&src);
    }
}
```

- [ ] **Step 3: Run tests to verify failure**

Run (in `/home/josiw/Escritorio/rusty-ui`): `cargo test --lib theme::presets`
Expected: FAIL (unimplemented functions/types).

- [ ] **Step 4: Author the 8 clean JSON presets in `assets/presets/` and implement `src/theme/presets.rs`**

Adapt the UI schema structs from `/home/josiw/Escritorio/ytm-rs/src/preset.rs` (`L18–240`, `L736–2065`), omitting `LyricStyle` in favor of `#[serde(default, skip_serializing)] pub lyrics: serde::de::IgnoredAny`, removing global `static ACTIVE`, and creating the 8 clean JSON files specified in Spec §3.2 (`rusty-ui`, `classic`, `fluent`, `liquid-glass`, `vinyl-studio`, `material-tonal`, `minimal-ink`, `spotlight-stage`).

- [ ] **Step 5: Verify tests, `--no-default-features`, and clippy, then commit**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS with 0 warnings.
Commit: `git add . && git commit -m "feat(presets): bootstrap rusty-ui repo, legal notices, fonts, and declarative preset engine"`

---

### Task 2: Context-Scoped Theme State, Colors, WCAG Contrast, Typography & Motion

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/theme/colors.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/theme/typography.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/theme/animations.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/theme/mod.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`

**Interfaces:**
- Consumes: `theme::presets::*`; adapts `/home/josiw/Escritorio/ytm-rs/src/theme.rs` (`L9–465`, `L702–1800`) and `/home/josiw/Escritorio/ytm-rs/src/ui/arrive.rs` (`L1–189`).
- Produces (`rusty_ui::theme`):
  - `colors`: `FileTheme` (`parse`, `from_bytes`, `filled`, `light`, `mode`, `template`), `Tokens` (`bg`, `surface_fill`, `menu_fill`, `menu_fill_solid`, `text`, `text_dim`, `text_faint`, `on_text`, `accent`, `glass(a)`, `glass_panel(a)`, `panel(a)`), `shade`, `with_alpha`, `lerp_color`, `over`, `on_fill`, `deepen`, `contrast_ratio`.
  - `typography`: `BUNDLED_FONTS`, `regular`, `semibold`, `bold`, `weighted`, `icon_font`, `install_fonts`, and `#[cfg(feature = "system-fonts")]` `SysFamily` / `installed_fonts` / `warm_fonts`.
  - `animations`: `SPEED`, `ANIM_SPEED_RANGE`, `ANIM_OFF`, `ease_out`, `ease_in_out`, `ease_back`, `anim`, `anim_bool`, `anim_bool_linear`, `anim_bool_soft`, `secs`, `anim_off`, `speed`, `motion`, plus `pub mod arrive { page, group, item }`.
  - `mod`: `Appearance`, `AccentSource`, `ThemeState`, `Theme`, `install(ctx: &egui::Context)`, `ThemeContextExt`, `ThemeUiExt` (`ui.theme()`, `ui.tokens()`, `ui.with_dark_mode(...)`, `ui.with_accent(...)`).

- [ ] **Step 1: Write failing tests for multi-context isolation, scoped overrides, `FileTheme` BOM/WCAG contrast, animations, and unfrosted alpha fallback**

```rust
#[test]
fn contexts_isolate_themes_and_restore_scoped_overrides() {
    let ctx_a = egui::Context::default();
    let ctx_b = egui::Context::default();
    install(&ctx_a);
    install(&ctx_b);
    ctx_a.update_theme(|t| { t.appearance = Appearance::Light; t.preset = presets::get_builtin("minimal-ink"); });
    ctx_b.update_theme(|t| { t.appearance = Appearance::Dark; t.preset = presets::get_builtin("liquid-glass"); });

    assert!(ctx_a.theme().tokens.light);
    assert!(!ctx_b.theme().tokens.light);
    assert_eq!(ctx_a.theme().preset.id, "minimal-ink");
    assert_eq!(ctx_b.theme().preset.id, "liquid-glass");

    ctx_a.run_ui(egui::RawInput::default(), |ui| {
        assert!(ui.tokens().light);
        let inner_light = ui.with_dark_mode(|ui| ui.tokens().light);
        assert!(!inner_light);
        assert!(ui.tokens().light, "outer light mode must be restored after with_dark_mode");
    }).textures_delta.clear();
}

#[test]
fn file_theme_handles_utf16_bom_and_wcag_contrast_and_unfrosted_alpha() {
    let utf16: Vec<u8> = [0xfeffu16].into_iter().chain("accent = #ffff99\nbackground = #fafafa\n".encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let ft = colors::FileTheme::from_bytes(&utf16).filled();
    assert_eq!(ft.light(), Some(true));
    let pale_accent = ft.accent.unwrap();
    let readable = colors::deepen(pale_accent, ft.background.unwrap(), 3.0);
    assert!(colors::contrast_ratio(readable, ft.background.unwrap()) >= 3.0);

    // Review Focus #5: unfrosted glass clamps translucent menu alpha >= 0.85
    let ctx = egui::Context::default();
    install(&ctx);
    ctx.update_theme(|t| { t.preset = presets::get_builtin("liquid-glass"); t.glass_enabled = false; });
    assert!(ctx.theme().tokens.menu_fill.a() >= (0.85 * 255.0) as u8);
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib theme`
Expected: FAIL.

- [ ] **Step 3: Implement `colors.rs`, `typography.rs`, `animations.rs` (including `arrive`), and `theme/mod.rs`**

Port color math and `FileTheme` from `/home/josiw/Escritorio/ytm-rs/src/theme.rs` (`L136–378`, `L731–792`), typography/font chains from `src/theme.rs` (`L910–1658`, gating `skrifa` + `memmap2` scanning and `em_metrics` CJK shift on `#[cfg(feature = "system-fonts")]`), motion & `arrive` from `src/theme.rs` (`L795–906`) and `src/ui/arrive.rs` (`L1–122`), and store `Arc<ThemeState>` + scoped override stack inside `ctx.data_mut` so `visuals()` updates automatically without process-global statics.

- [ ] **Step 4: Run tests, feature check, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(theme): add context-scoped ThemeState, WCAG colors, typography, and animations"`

---

### Task 3: Visual Effects — Gradients, Squircles, Shadows, Dual-Kawase `Frost` Blur & `Kawarp` Backdrop

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/effects/mod.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/effects/gradients.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/effects/shadows.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/effects/blur.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/effects/backdrop.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/theme/mod.rs` (wire `effects::blur::glass_ready(ctx)` into `Tokens::menu_fill`)

**Interfaces:**
- Consumes: `theme::*`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/shell.rs` (`L19–78`, `L240–263`), `src/ui/widgets.rs` (`L471–497`, `L1368–1403`, `L2192–2218`), `src/shader.rs` (`L1–877`), `src/art.rs` (`L17–340`), `src/backdrop.rs` (`L9–185`).
- Produces (`rusty_ui::effects`):
  - `gradients`: `vgradient`, `hgradient`, `multi_hgradient`, `picture_wash`, `overlay_light`, `squircle`, `fill_rounded`, `paint_squircle_image`.
  - `shadows`: `soft_shadow`, `soft_shadow_placed`, `disc_shadow`.
  - `blur`: `Frost`, `glass_ready(ctx: &egui::Context) -> bool`, `frost`, `frost_bright`, and `#[cfg(feature = "glow")]` `install_glass` / `destroy_glass`.
  - `backdrop`: `Art` (`from_color_image`, `#[cfg(feature = "art-palette")] from_bytes`, `soften`), `readable_dim`, `KawarpParams`, `KawarpBackground`, `WindowBackdrop`.

- [ ] **Step 1: Write failing tests for degenerate/oversized squircles, `Art` greyscale vs vivid palette extraction, and `glass_ready` fallback**

```rust
#[test]
fn squircle_produces_only_finite_points_for_zero_and_oversized_radii() {
    for (size, r) in [(egui::vec2(100.0, 100.0), 20.0), (egui::vec2(10.0, 10.0), 500.0), (egui::vec2(0.0, 0.0), 12.0), (egui::vec2(-5.0, 10.0), 8.0)] {
        let pts = gradients::squircle(egui::Rect::from_min_size(egui::Pos2::ZERO, size), r);
        assert!(pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}

#[test]
fn art_palette_keeps_greyscale_neutral_and_lifts_dark_vivid_covers() {
    let grey = egui::ColorImage::filled([64, 64], egui::Color32::from_rgb(30, 30, 32));
    let g_art = backdrop::Art::from_color_image(&grey).unwrap();
    assert!((g_art.accent.r() as i16 - g_art.accent.b() as i16).abs() <= 4);

    let blue = egui::ColorImage::filled([64, 64], egui::Color32::from_rgb(10, 25, 210));
    let b_art = backdrop::Art::from_color_image(&blue).unwrap();
    assert!(b_art.accent.b() > b_art.accent.r() && b_art.rgba.len() == 64 * 64 * 4);
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib effects`
Expected: FAIL.

- [ ] **Step 3: Implement `gradients.rs`, `shadows.rs`, `blur.rs`, and `backdrop.rs`**

Guard `squircle` and `paint_squircle_image` when `!rect.is_positive()` (returning empty `Vec` / early return). Store `GlassGl` per-context (in `ctx.data_mut` wrapped in `Arc<Mutex<Option<GlassGl>>>`) rather than a process-wide `OnceLock` so `glass_ready(ctx)` is context-accurate and safe under `--no-default-features`. Gate OpenGL shaders on `#[cfg(feature = "glow")]`, WGSL `Kawarp` on `#[cfg(feature = "wgpu")]`, `image` decoding on `#[cfg(feature = "art-palette")]`, and Win32 DWM calls on `#[cfg(all(windows, feature = "os-backdrop"))]`. Include the `MIT © 2026 Better Lyrics` notice in `backdrop.rs`.

- [ ] **Step 4: Run tests across feature combinations and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo check --no-default-features --features wgpu && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(effects): add gradients, squircles, shadows, Dual-Kawase frost blur, and Kawarp backdrop"`

---

### Task 4: Icons, Zero-Dep SVG Rasterizer, BiDi/Elided Text & Input/Gesture Engines

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/utils/mod.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/utils/icons.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/utils/text.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/utils/input.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/vector.rs` (`L1–529`), `src/bidi.rs` (`L1–180`), `src/ui/widgets.rs` (`L14–265`, `L401–470`, `L1814–1884`), `src/ui/find.rs` (`L273–294`), `src/ui/ratings.rs` (`L75–239`), `src/ui/wheel.rs` (`L35–288`), `src/ui/autoscroll.rs` (`L28–393`), `src/ui/seek_wheel.rs` (`L32–185`), `src/ui/bar_swipe.rs` (`L20–65`).
- Produces (`rusty_ui::utils`):
  - `icons`: `pub mod icon`, `Icon`, `icon_at`, `icon_turned`, `rasterize_svg`, `paint_heart`, `paint_dislike`.
  - `text`: `pub mod bidi`, `galley`, `galley_based`, `galley_wrapped`, `galley_wrapped_based`, `is_elided`, `faded_text_at`, `time_galley`, `time_at`, `digits_at`, `fold_diacritics`, `has_words`.
  - `input`: `pointer_on`, `named`, `focus_ring`, `HoldGesture`, `hold_to_confirm`, `SmoothWheel`, `Autoscroll`, `SeekWheel`, `TouchSwipe`.

- [ ] **Step 1: Write failing tests for degenerate SVG paths, RTL word order & truncation, tabular `time_galley`, `pointer_on` layering, and `HoldGesture` / `SeekWheel`**

```rust
#[test]
fn svg_rasterizer_handles_degenerate_paths_and_z_numbers() {
    for d in ["", "M0 0 L10 10 Z 42", "M0 0 A0 0 0 1 1 10 10", "M-5 -5 C 0 0 10 10 20 20"] {
        let icon = crate::theme::presets::VectorIcon { view: [0.0, 0.0], origin: [0.0, 0.0], d: d.into(), flip: false, stroke: 2.0 };
        let img = icons::rasterize_svg(&icon, 24);
        assert_eq!(img.size, [24, 24]);
    }
}

#[test]
fn rtl_bidi_truncation_and_tabular_digits_preserve_layout() {
    assert_eq!(text::bidi::visual("مرحبا بالعالم"), "بالعالم مرحبا");
    assert!(text::has_words("Été Indien", "indien ete"));
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let f = egui::FontId::proportional(13.0);
        let w1 = text::time_galley(ui, "1:11", f.clone(), egui::Color32::WHITE).rows[0].row.size.x;
        let w0 = text::time_galley(ui, "0:00", f.clone(), egui::Color32::WHITE).rows[0].row.size.x;
        assert!((w1 - w0).abs() < 0.02);
        // Review Focus #1: zero/negative width clamps safely without panicking
        let g = text::galley(ui, "Long title", f, egui::Color32::WHITE, 0.0);
        assert!(!g.rows.is_empty());
    }).textures_delta.clear();
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib utils`
Expected: FAIL.

- [ ] **Step 3: Implement `icons.rs`, `text.rs`, and `input.rs` (porting `vector`, `bidi`, `pointer_on`, `HoldGesture`, `SmoothWheel`, `Autoscroll`, `SeekWheel`, `TouchSwipe`)**

Preserve the `Z`-followed-by-number guard (`if next.is_none() { break; }` from `vector.rs:31`), `PLAY` optical centroid shift (`+0.083 * size`), `width.max(10.0)` clamp in `galley_based`/`galley_wrapped_based`, and port existing `ytm-rs` tests for `pointer_on`, `wrap_rows`, `SeekWheel` debounce, and `SmoothWheel` coasting.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(utils): add Lucide/SVG icons, BiDi and tabular text layout, and input gesture engines"`

---

### Task 5: Atomic Action & Status Components — Buttons, Badges, Chips, Avatars, Tooltips & Menus

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/buttons.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/badges.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/tooltips.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/menus.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/widgets.rs` (`L220–400`, `L500–695`, `L812–846`, `L960–968`, `L1051–1215`, `L1443–1501`, `L1858–1875`, `L2150–2190`), `src/ui/pages.rs` (`L4920–4929`), `src/ui/notes.rs` (`L11–227`).
- Produces (`rusty_ui::components`):
  - `buttons`: `IconButton<'a>` + `icon_button`, `Pill<'a>` + `pill` (with `.hold_to_confirm(secs, hint)` returning `PillResponse { response, activated }`), `MoreButton<'a>` + `more_pill` / `more_button`, `PlayPauseButton` + `play_pause_glyph` / `play_triangle` / `pause_bars`.
  - `badges`: `Chip<'a>` + `chip` / `chip_at_least`, `CutoutBadge` (`paint_cutout_badge`, `title_with_badge`), `Keycap` + `keycap` / `shortcut_keys`, `StatusBadge` (`paint_status_dot`), `PlayingEqualizer` (`paint_equalizer`), `Avatar<'a>`, `SpinningDisc<'a>` (`paint_disc`).
  - `tooltips`: `tip_if_elided`, `galley_tipped`, `text_at`, `TextLink<'a> { pub label: &'a str, pub clickable: bool }`, `linked_text(...) -> (Rect, Option<usize>)`, `floating_hint_above`, `time_toggle`, `paint_seek_tooltip`, `MiniMarkdown` (`parse_markdown`, `show_markdown`).
  - `menus`: `menu_popup`, `right_click_menu`, `context_popup`, `menu_body`, `menu_divider`, `menu_action`, `menu_choice`, `MenuIconItem<'a>`, `menu_icon_strip`.

- [ ] **Step 1: Write failing headless `egui::Context` tests for `Pill` (click & hold-to-confirm), `Chip` styles, `linked_text` hit index, and `MiniMarkdown` parsing**

```rust
#[test]
fn pill_and_chip_and_linked_text_respond_in_headless_ui() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let r = buttons::Pill::new("Deploy").icon(crate::utils::icons::icon::SPARKLES).primary(true).radius(12.0).show(ui);
        assert!(!r.activated && r.response.rect.height() >= 38.0);
        let c = badges::chip(ui, "Filter", true);
        assert!(c.rect.width() > 40.0);
        let links = [tooltips::TextLink { label: "Ada", clickable: true }, tooltips::TextLink { label: "Grace", clickable: false }];
        let (bounds, clicked) = tooltips::linked_text(ui, egui::pos2(10.0, 80.0), "Ada, Grace", &links, egui::FontId::proportional(13.0), egui::Color32::WHITE, 200.0);
        assert!(bounds.width() > 10.0 && clicked.is_none());
    }).textures_delta.clear();

    let blocks = tooltips::parse_markdown("# New\n- **Fast** `render` at [site](https://example.com)");
    assert_eq!(blocks.len(), 2);
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib components`
Expected: FAIL.

- [ ] **Step 3: Implement `buttons.rs`, `badges.rs`, `tooltips.rs`, and `menus.rs`**

Ensure every builder supports per-instance `.accent(Color32)`, `.radius(f32)`, and `.height(f32)` overrides falling back to `ui.theme()`, generalize `badge_mask` to rasterize an `8×8` supersampled cutout mask for `'E'` or any single ASCII uppercase glyph cached in `ctx.data`, and wire `effects::blur::frost` into `menus::popup_extras`.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(components): add buttons, badges, chips, avatars, rich tooltips, and frosted menus"`

---

### Task 6: Form Controls, Audio/Graphic Inputs & Color Picker (`components/inputs.rs`)

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/inputs.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`, `components::{buttons, badges, menus, tooltips}`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/dialogs.rs` (`L519–588`), `src/ui/find.rs` (`L180–231`), `src/ui/pages.rs` (`L2335–2378`, `L2980–3006`, `L4301–4332`, `L4473–4545`, `L4603–4656`, `L4807–4917`), `src/ui/shell.rs` (`L2473–2504`), `src/ui/colorpick.rs` (`L1–144`).
- Produces (`rusty_ui::components::inputs`):
  - `TextField<'a>` + `text_field` (singleline & multiline with animated glass focus ring)
  - `SearchInput<'a>` + `search_field` / `inline_filter_box` (supports leading icon, optional `count_text`, optional idle shortcut keycap `'/'`, animated `X` clear button)
  - `Toggle<'a>` + `toggle`, `SwitchRow<'a>` + `switch_row`, `Checkbox` + `checkbox`
  - `SegmentedControl<'a, T: PartialEq + Copy>` + `segmented_control`
  - `Slider<'a>` + `slider` (quantized `step`, optional bipolar `fill_from: Option<f32>`, double-click `home: Option<f32>`, optional bounds & formatter)
  - `VolumeSlider<'a>` + `volume_slider` (wheel nudge + floating `%` tooltip)
  - `Stepper<'a>` + `stepper` (with optional `off_sentinel: Option<(f32, &'a str)>`)
  - `Select<'a, T: PartialEq + Clone>` + `dropdown_button` / `dropdown_list` / `option_row`
  - `ColorPicker<'a>` + `color_picker_button` (`to_hsv` / `from_hsv` + hex input)
  - `EqualizerBands<'a>` + `eq_bands` (`bands: &mut [f32]`, `labels: &[&str]`, `max_db: f32`, `curve: Option<&dyn Fn(f32) -> f32>`)

- [ ] **Step 1: Write failing tests for HSV round-trip & black-drag hue preservation, `Slider` bipolar/degenerate-range safety, `Toggle` state flip, and `Stepper` bounds**

```rust
#[test]
fn hsv_round_trips_and_slider_handles_degenerate_or_nan_inputs() {
    for c in [egui::Color32::from_rgb(78, 165, 220), egui::Color32::from_rgb(255, 48, 72), egui::Color32::BLACK, egui::Color32::WHITE] {
        assert_eq!(inputs::from_hsv(inputs::to_hsv(c)), c);
    }
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut val = f32::NAN;
    let mut on = false;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        // Review Focus #1: lo >= hi, step <= 0.0, and NaN value must not panic or produce NaN
        let _ = inputs::Slider::new(&mut val, 10.0..=10.0, "Broken").step(0.0).fill_from(0.0).home(0.0).show(ui);
        assert!(val.is_finite());
        let _ = inputs::toggle(ui, &mut on, "Enable feature");
    }).textures_delta.clear();
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib components::inputs`
Expected: FAIL.

- [ ] **Step 3: Implement `src/components/inputs.rs`**

Clamp non-finite `*v` to `lo`, guard `(hi - lo).abs() < f32::EPSILON` and `step <= 0.0` in `Slider`, provide both LTR and RTL-parent-compatible layout in `Slider`, and preserve pale-accent dark-knob legibility (`r + g + b > 620` -> `Color32::from_gray(24)`) in `Toggle`.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(inputs): add text/search fields, toggles, segmented control, bipolar sliders, steppers, select, color picker, and EQ"`

---

### Task 7: Cards, Settings Containers (Live Speculative Filter), Headers & Skeletons (`components/cards.rs`)

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/cards.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`, `components::{buttons, badges, menus, tooltips}`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/widgets.rs` (`L431–454`, `L723–810`, `L848–1002`, `L2139–2265`) and `src/ui/pages.rs` (`L709–727`, `L1086–1128`, `L1163–1226`, `L1371–1399`, `L1434–1466`, `L1921–2001`, `L4031–4049`, `L4672–4804`, `L4954–5003`).
- Produces (`rusty_ui::components::cards`):
  - `CardImage<'a>` (`#[derive(Default)]`: `Source(egui::ImageSource<'a>) | Custom(&'a dyn Fn(&Ui, Rect, f32)) | #[default] None`), `paint_cover_image` (shimmer while pending, `0.22s` fade-in, squircle support, fallback glyph)
  - `MediaCard<'a>` -> `CardResponse { pub response: Response, pub clicked: bool, pub play_clicked: bool, pub link_clicked: Option<usize> }`
  - `SurfaceCard` (`surface_card`), `SettingsFilterScope` (`with_settings_filter`), `settings_section`, `setting_row`, `setting_row_wide`, `section_label`, `divider`
  - `GalleryCard<'a>` (`theme_preview_card` with built-in procedural preset preview painter), `SelectableTile<'a>`
  - `StripeTile<'a>` (`stripe_tile`), `ProgressCard<'a>` (`progress_card`), `FeaturedCard<'a>`, `HeroHeader<'a>`, `BannerHeader<'a>`
  - `shimmer_band`, `skeleton_shelves`, `skeleton_rows`, `loader` (spinner or `morph_loader`)

- [ ] **Step 1: Write failing tests for `SettingsFilterScope` zero-height speculative hiding and `MediaCard` / `GalleryCard` rendering**

```rust
#[test]
fn settings_section_collapses_to_zero_height_when_no_rows_match_filter() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut matched_h = 0.0;
    let mut unmatched_h = 0.0;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        cards::with_settings_filter(ui, "equalizer", |ui| {
            let t0 = ui.cursor().top();
            cards::settings_section(ui, "Audio", None, None, |ui| {
                cards::setting_row(ui, "Equalizer bands", Some("10-band graphic EQ"), |ui| { ui.label("On"); });
            });
            matched_h = ui.cursor().top() - t0;

            let t1 = ui.cursor().top();
            cards::settings_section(ui, "Network", None, None, |ui| {
                cards::setting_row(ui, "Proxy URL", Some("SOCKS5 or HTTP"), |ui| { ui.label("Off"); });
            });
            unmatched_h = ui.cursor().top() - t1;
        });
    }).textures_delta.clear();
    assert!(matched_h > 50.0);
    assert_eq!(unmatched_h, 0.0, "unmatched section must take zero vertical space");
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib components::cards`
Expected: FAIL.

- [ ] **Step 3: Implement `src/components/cards.rs`**

Store `SettingsFilter` state inside `ctx.data_mut` (never `thread_local!`) keyed by scope, preserve `pointer_on` hover retention on `MediaCard` so hovering the Play FAB keeps the card elevated, and implement the procedural preset preview in `GalleryCard` using each `Preset`'s actual `solid`, `accent`, `player_bar`, `sidebar`, and `chip` settings (zero `.jpg` assets required).

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(cards): add MediaCard, speculative-filtering SettingsSection, GalleryCard, headers, and skeletons"`

---

### Task 8: Modals, Command Palette (`Ctrl+K`), Shortcut Recorder, Toasts & Floating Action Bar (`components/dialogs.rs`)

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/dialogs.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`, `components::{buttons, badges, inputs, tooltips}`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/dialogs.rs` (`L160–188`, `L601–624`, `L740–775`, `L807–843`), `src/ui/notes.rs` (`L239–250`), `src/ui/palette.rs` (`L16–451`), `src/ui/hotkeys.rs` (`L100–253`), `src/ui/shell.rs` (`L2701–2775`), `src/ui/pages.rs` (`L449–528`).
- Produces (`rusty_ui::components::dialogs`):
  - `modal_surface(ui_ctx: &egui::Context) -> egui::Frame`, `modal_extras(ctx: &egui::Context, id: egui::Id)`
  - `ModalDialog<'a>`, `dialog_buttons`, `ConfirmDialog<'a>` (`confirm_dialog` & `confirm_destructive` -> `Option<bool>`), `dialog_check_row`
  - `fuzzy_score(query: &str, text: &str) -> Option<i32>`, `PaletteItem<'a, Id, Group>`, `CommandPalette<Id, Group>` (`new`, `open`, `is_open`, `intercept_shortcut`, `show`)
  - `ShortcutRecorderModal` (`show(ctx, heading, validator) -> ShortcutRecordResult`), `shortcut_binding_row`
  - `ToastState` + `show_toast(ctx: &egui::Context, toast: &mut Option<ToastState>) -> bool` (returns `true` if optional `Undo`/action link clicked)
  - `BatchAction<'a>`, `FloatingActionBar<'a>` (`show(ctx, area, bottom_inset) -> FloatingBarOutput`)

- [ ] **Step 1: Write failing tests for `fuzzy_score` + MRU ranking, `CommandPalette` keyboard wrap-around, and `FloatingActionBar` narrow-width collapse**

```rust
#[test]
fn fuzzy_score_ranks_word_boundaries_and_palette_navigates_circularly() {
    let boundary = dialogs::fuzzy_score("tg", "Theme Gallery").unwrap();
    let mid_word = dialogs::fuzzy_score("tg", "Category").unwrap();
    assert!(boundary > mid_word);
    assert!(dialogs::fuzzy_score("xyz", "Theme Gallery").is_none());

    let mut pal = dialogs::CommandPalette::<u8, &'static str>::new();
    pal.open();
    assert!(pal.is_open());
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib components::dialogs`
Expected: FAIL.

- [ ] **Step 3: Implement `src/components/dialogs.rs`**

Preserve IME-safe focus retention in `CommandPalette`, stationary-pointer hover guard (`if resp.hovered() && pointer_moved`), `ctx.accesskit_node_builder` `set_active_descendant`, `zoom_with_keyboard = false` guard while `ShortcutRecorderModal` is open, lazy `request_repaint_after` while `Toast` rests, and `<= 820.0` pill-to-icon collapse in `FloatingActionBar`.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(dialogs): add modals, fuzzy CommandPalette, ShortcutRecorder, Toasts, and FloatingActionBar"`

---

### Task 9: Navigation, Collapsible Sidebar/Rail, Shelves & Virtualized Drag-and-Drop Lists (`components/navigation.rs`, `components/lists.rs`)

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/navigation.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/lists.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`, `components::{buttons, badges, cards, inputs, menus, tooltips}`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/shell.rs` (`L267–1420`, `L2508–2545`), `src/ui/widgets.rs` (`L1515–2136`), `src/ui/pages.rs` (`L2004–2333`), `src/ui/row_drag.rs` (`L1–299`), `src/ui/find.rs` (`L281–287`).
- Produces:
  - `navigation`: `SidebarState` (`collapsed: bool`, `dragged_width: Option<f32>`), `NavEntry<'a, Id>`, `CollapsibleSidebar<'a, Id>` (5 `NavStyle`s, smooth `0.28s` rail transition, optional `EdgeResizeHandle` with `(200.0, 300.0)` range and double-click reset), `TopBar<'a>` + `SearchSuggestion<'a>` + `SearchSuggestionsPopup`, `ShelfHeader<'a>` + `shelf_arrows` + `ShelfCarousel` (`h_scroll`), `SplitModalSheet<'a, Tab>` (`< 860px` stack nav + `settle_room`).
  - `lists`: `visible_rows`, `visible_rows_gap`, `RatingState` (`None | Indifferent | Liked | Disliked`), `MediaRowProps<'a>`, `MediaRowResponse`, `media_row`, `ListSelection` (`selection_run` in visual order), `RowDrag<T: Clone>`, `RowsGeometry`, `DroppedRow`, `DropTargetOver<T>`.

- [ ] **Step 1: Write failing tests for `ShelfCarousel` page alignment & touch axis-lock, `SidebarState` width fitting, and `RowDrag<T>` virtualized insertion gaps**

```rust
#[test]
fn shelf_carousel_pages_align_and_touch_vertical_swipe_scrolls_page_not_shelf() {
    assert_eq!(navigation::shelf_page_starts(14, 5), vec![0, 5, 9]);
    assert_eq!(navigation::shelf_page_starts(4, 3), vec![0, 1]);
    assert_eq!(navigation::fitted_sidebar_w(Some(290.0), 236.0, 250.0), 250.0);
    assert_eq!(lists::selection_run(Some(&[4, 1, 3, 0]), 1, 0), vec![1, 3, 0]);
}
```

*(Also port the touch/mouse `Page` harness tests from `/home/josiw/Escritorio/ytm-rs/src/ui/widgets.rs:2300–2633` to verify axis locking, wobbly clicks, and coasting.)*

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib components`
Expected: FAIL.

- [ ] **Step 3: Implement `src/components/navigation.rs` and `src/components/lists.rs`**

Keep `SidebarState` inside caller state (not `static DRAGGED_W`), preserve virtual-scroll safety in `RowDrag<T>` (computing insertion gaps mathematically from `RowsGeometry` + `56px` edge auto-scroll + touch-disable guard `note_pointer`), and accept `paint_ghost: impl FnOnce(&mut Ui, &T)` for the `320×56` drag card.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(navigation,lists): add CollapsibleSidebar, TopBar, ShelfCarousel, SplitModalSheet, MediaRow, and RowDrag"`

---

### Task 10: Parameterized `PlaybackBar` & Desktop `eframe` Runner / Custom `Titlebar` (`components/player_bar.rs`, `desktop.rs`)

**Files:**
- Create: `/home/josiw/Escritorio/rusty-ui/src/components/player_bar.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/src/desktop.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/components/mod.rs`
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`

**Interfaces:**
- Consumes: `theme::*`, `effects::*`, `utils::*`, `components::*`; adapts `/home/josiw/Escritorio/ytm-rs/src/ui/shell.rs` (`L1708–2504`), `src/ui/ab_loop.rs` (`L18–199`), `src/ui/titlebar.rs` (`L1–650`), `src/ui/pace.rs` (`L1–76`), `src/main.rs` (`L144–220`).
- Produces:
  - `components::player_bar`: `RepeatMode` (`Off | All | One`), `AbRange { pub start: f32, pub end: Option<f32> }`, `PlaybackState` (`#[derive(Default)]`: `playing`, `buffering`, `position`, `duration`, `seek_drag`, `volume`, `muted_restore`, `shuffle`, `repeat`, `rating`, `ab_loop`, `show_remaining`, `expanded`, `seek_knob_always`, `seek_wheel: SeekWheel`), `TrackMeta<'a>` (`#[derive(Default)]`: `title`, `badge: Option<char>`, `artists: &[TextLink<'a>]`, `album: Option<TextLink<'a>>`, `cover: CardImage<'a>`), `PlaybackBarOutput`, `PlaybackBar<'a>`.
  - `desktop` (`#[cfg(feature = "desktop")]`): `TitlebarMode` (`Auto | Custom | Native`), `NotchSide` (`Start | End`), `Titlebar` (`viewport_builder`, `notch_ui`, `right_gap`, `left_gap`, `edge_inset`, `paint_and_interact`), `DesktopConfig`, `DesktopApp` trait, `run_desktop(config: DesktopConfig, build: impl FnOnce(&eframe::CreationContext<'_>) -> Box<dyn DesktopApp> + 'static) -> eframe::Result`.

- [ ] **Step 1: Write failing tests for `PlaybackBar` across `Docked`/`Floating` presets, narrow-width folding, and zero/`NaN` duration safety (Review Focus #1)**

```rust
#[test]
fn playback_bar_handles_zero_and_nan_durations_and_narrow_widths_across_presets() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    for preset_id in ["rusty-ui", "liquid-glass", "vinyl-studio", "spotlight-stage"] {
        ctx.set_preset(preset_id);
        for (w, dur) in [(1200.0, 215.0), (520.0, 215.0), (800.0, 0.0), (800.0, f32::NAN)] {
            let mut state = player_bar::PlaybackState { duration: dur, position: 42.0, playing: true, ..Default::default() };
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 600.0))), ..Default::default() };
            ctx.run_ui(raw, |ui| {
                egui::Panel::bottom("bar").exact_size(ctx.theme().preset.chrome.bar_height).show_inside(ui, |ui| {
                    let meta = player_bar::TrackMeta { title: "Midnight Drive", badge: Some('E'), ..Default::default() };
                    let out = player_bar::PlaybackBar::new(&mut state).track(Some(meta)).show(ui);
                    assert!(out.seek_to.is_none());
                });
            }).textures_delta.clear();
        }
    }
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --lib player_bar`
Expected: FAIL.

- [ ] **Step 3: Implement `src/components/player_bar.rs` and `src/desktop.rs`**

Sanitize `duration` (`if duration.is_finite() && duration > 0.0 { duration } else { 0.0 }`) and `position` (`clamp(0.0, duration)`). Port docked & floating pill rendering (with `frost` behind floating bars), `Top`/`Bottom`/`AboveTransport` progress bar, `SEEK_LIP` (`6.0px`), thumb/pill knob, multi-stop `progress_gradient`, `AbRange` ticks & right-click loop menu, peeking/spinning vinyl disc (`disc_secs` / `thumb_disc_secs`), hover marquee with edge fade, and narrow-window folding. In `desktop.rs`, wire `install(&cc.egui_ctx)`, `install_glass` (when `cc.gl` is `Some`), `SmoothWheel`, `Autoscroll`, and `Titlebar` curved notch + resize edges.

- [ ] **Step 4: Run tests, `--no-default-features`, and clippy**

Run: `cargo test --locked && cargo check --no-default-features && cargo clippy --locked --all-targets -- -D warnings`
Expected: PASS.

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(player_bar,desktop): add parameterized PlaybackBar and eframe desktop runner with custom Titlebar"`

---

### Task 11: Public Facade (`prelude`), Documentation & Runnable Showcase / Examples

**Files:**
- Modify: `/home/josiw/Escritorio/rusty-ui/src/lib.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/README.md`
- Create: `/home/josiw/Escritorio/rusty-ui/examples/showcase.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/examples/player_bar.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/examples/desktop_shell.rs`
- Create: `/home/josiw/Escritorio/rusty-ui/tests/public_api.rs`

**Interfaces:**
- Consumes: All `rusty_ui::{theme, effects, utils, components, desktop}` modules.
- Produces:
  - `rusty_ui::prelude::*` (ergonomic 1-import access to `ThemeContextExt`, `ThemeUiExt`, `Appearance`, `Icon`, `icon`, and all primary component functions/builders).
  - Runnable binaries: `cargo run --example showcase`, `cargo run --example player_bar`, `cargo run --example desktop_shell` (each also supporting `-- --smoke` or `RUSTY_UI_SMOKE=1` to render 5 frames headlessly/off-screen and exit `0` for automated verification!).

- [ ] **Step 1: Write failing integration test `tests/public_api.rs` exercising `rusty_ui::prelude::*` end-to-end**

```rust
use rusty_ui::prelude::*;

#[test]
fn prelude_composes_full_ui_frame_without_internal_imports() {
    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    for id in ["rusty-ui", "classic", "fluent", "liquid-glass", "vinyl-studio", "material-tonal", "minimal-ink", "spotlight-stage"] {
        ctx.set_preset(id);
        for mode in [Appearance::Dark, Appearance::Light] {
            ctx.update_theme(|t| t.appearance = mode);
            let mut on = true;
            let mut vol = 0.75;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = pill(ui, "Run", true);
                let _ = chip(ui, "All", true);
                let _ = toggle(ui, &mut on, "Active");
                let _ = Slider::new(&mut vol, 0.0..=1.0, "Volume").step(0.05).show(ui);
            }).textures_delta.clear();
        }
    }
}
```

- [ ] **Step 2: Run integration test to verify failure**

Run: `cargo test --test public_api`
Expected: FAIL.

- [ ] **Step 3: Finalize `src/lib.rs` (`prelude`), write `README.md`, and implement `examples/player_bar.rs`, `examples/desktop_shell.rs`, and `examples/showcase.rs`**

Generate procedural vibrant `ColorImage` artworks in memory (zero external binary image files) fed into `Art::from_color_image` to drive `KawarpBackground` and cover accent extraction. Build all 6 Showcase catalog pages from Spec §7, the standalone `player_bar` studio (preset switcher, A-B loop, vinyl spin, simulated waveform), and the `desktop_shell` project-manager reference template. Include a `RUSTY_UI_SMOKE=1` 3-frame auto-exit hook in each example so CI/terminal verification can execute the real binaries cleanly.

- [ ] **Step 4: Run full verification suite (`test`, `--no-default-features`, `clippy -D warnings`, `doc`, and smoke-run all 3 examples) + verify `ytm-rs` is untouched**

Run in `/home/josiw/Escritorio/rusty-ui`:
- `cargo test --locked`
- `cargo check --locked --no-default-features`
- `cargo check --locked --no-default-features --features wgpu`
- `cargo clippy --locked --all-targets -- -D warnings`
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
- `RUSTY_UI_SMOKE=1 cargo run --example showcase`
- `RUSTY_UI_SMOKE=1 cargo run --example player_bar`
- `RUSTY_UI_SMOKE=1 cargo run --example desktop_shell`
And in `/home/josiw/Escritorio/ytm-rs`:
- `git status -s` (Expected: empty output).

- [ ] **Step 5: Commit**

`git add . && git commit -m "feat(examples,docs): add prelude, README, showcase studio, player_bar demo, and desktop_shell template"`
