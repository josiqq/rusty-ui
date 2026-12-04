// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Visual effects: gradients, squircle geometry, shadows, Dual-Kawase frosted glass, and `Kawarp` backdrops.

pub mod backdrop;
pub mod blur;
pub mod gradients;
pub mod shadows;

pub use backdrop::{
    Art, KawarpBackground, KawarpParams, WindowBackdrop, paint_page_background, readable_dim,
};
pub use blur::{Frost, frost, frost_bright, glass_ready};
#[cfg(feature = "glow")]
pub use blur::{destroy_glass, install_glass};
pub use gradients::{
    fill_rounded, hgradient, multi_hgradient, multi_hgradient_clipped, overlay_light,
    paint_squircle_image, picture_wash, squircle, vgradient,
};
pub use shadows::{disc_shadow, soft_shadow, soft_shadow_placed};
