// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! `rusty-ui` — standalone desktop UI component, theme, shader, and shell library for `egui`.

// Silence Rust 2024 `unused_crate_dependencies` for crates wired in upcoming modules.
use unicode_bidi as _;
use unicode_normalization as _;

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

pub mod effects;
pub mod theme;

pub use theme::{ThemeContextExt, ThemeUiExt, install};
