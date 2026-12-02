// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! `rusty-ui` — standalone desktop UI component, theme, shader, and shell library for `egui`.

// Silence Rust 2024 `unused_crate_dependencies` for crates wired in upcoming modules.
use log as _;
use unicode_bidi as _;
use unicode_normalization as _;

#[cfg(any(feature = "glow", feature = "wgpu", feature = "desktop"))]
use eframe as _;
#[cfg(feature = "images")]
use egui_extras as _;
#[cfg(feature = "art-palette")]
use image as _;
#[cfg(feature = "system-fonts")]
use memmap2 as _;
#[cfg(feature = "system-fonts")]
use skrifa as _;
#[cfg(feature = "wgpu")]
use wgpu as _;

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
use dbus as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2 as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2_app_kit as _;
#[cfg(all(target_os = "macos", feature = "os-backdrop"))]
use objc2_foundation as _;
#[cfg(all(target_os = "windows", feature = "os-backdrop"))]
use windows as _;

pub mod theme;
