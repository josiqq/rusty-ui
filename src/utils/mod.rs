// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Foundational UI utilities: Lucide & zero-dep SVG icons, BiDi/elided/tabular text layout, and
//! pointer/wheel/touch input and gesture engines.

pub mod icons;
pub mod input;
pub mod text;

pub use icons::{
    Icon, icon, icon_at, icon_turned, paint_dislike, paint_heart, paint_preset_icon,
    paint_vector_icon, preset_icon_name, rasterize_svg,
};
pub use input::{
    Autoscroll, FocusRingStyle, HoldGesture, HoldOutcome, SeekWheel, SmoothWheel, SwipeDirection,
    TouchSwipe, focus_ring, hold_to_confirm, hold_to_confirm_ex, named, named_role,
    paint_focus_ring, paint_hold_hint, pointer_on,
};
pub use text::{
    bidi, digits_at, faded_text_at, fold_diacritics, galley, galley_based, galley_tipped,
    galley_wrapped, galley_wrapped_based, has_words, is_elided, text_at, text_at_elided, time_at,
    time_galley, tip_if_elided,
};
