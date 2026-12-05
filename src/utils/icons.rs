// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Bundled Lucide codepoints, polymorphic [`Icon`] descriptor, optical glyph centering, zero-dep
//! 4x supersampled SVG path rasterizer, and parametric heart/thumbs-down painters.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use egui::{
    Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::theme::ThemeUiExt;
use crate::theme::colors;
use crate::theme::presets::VectorIcon;
use crate::theme::typography;

/// Bundled Lucide icon font codepoints (ISC) and supplementary 24x24 SVG path outlines.
pub mod icon {
    pub const HOUSE: char = '\u{e0f5}';
    pub const COMPASS: char = '\u{e09b}';
    pub const LIBRARY: char = '\u{e100}';
    pub const SEARCH: char = '\u{e151}';
    pub const CHEVRON_LEFT: char = '\u{e06e}';
    pub const CHEVRON_RIGHT: char = '\u{e06f}';
    pub const CHEVRON_UP: char = '\u{e070}';
    pub const CHEVRON_DOWN: char = '\u{e06d}';
    pub const PLAY: char = '\u{e13c}';
    pub const PAUSE: char = '\u{e12e}';
    pub const SKIP_BACK: char = '\u{e15f}';
    pub const SKIP_FORWARD: char = '\u{e160}';
    pub const SHUFFLE: char = '\u{e15e}';
    pub const REPEAT: char = '\u{e146}';
    pub const REPEAT_1: char = '\u{e1fd}';
    pub const VOLUME_2: char = '\u{e1ab}';
    pub const VOLUME_1: char = '\u{e1aa}';
    pub const VOLUME_X: char = '\u{e1ac}';
    pub const HEART: char = '\u{e0f2}';
    pub const THUMBS_DOWN: char = '\u{e189}';
    pub const THUMBS_UP: char = '\u{e18a}';
    pub const LIST_MUSIC: char = '\u{e2e0}';
    pub const MONITOR_SPEAKER: char = '\u{e210}';
    pub const AIRPLAY: char = '\u{e039}';
    pub const CAST: char = '\u{e06a}';
    pub const MIC_VOCAL: char = '\u{e349}';
    pub const X: char = '\u{e1b2}';
    pub const HISTORY: char = '\u{e1f5}';
    pub const TRASH_2: char = '\u{e18e}';
    pub const ELLIPSIS_VERTICAL: char = '\u{e0b7}';
    pub const LIST_PLUS: char = '\u{e23f}';
    pub const LIST_MINUS: char = '\u{e23e}';
    pub const LIST_CHECKS: char = '\u{e1d0}';
    pub const RADIO: char = '\u{e142}';
    pub const DISC_3: char = '\u{e494}';
    pub const USER: char = '\u{e19f}';
    pub const SETTINGS: char = '\u{e154}';
    pub const LOG_OUT: char = '\u{e10e}';
    pub const MUSIC: char = '\u{e122}';
    pub const SPARKLES: char = '\u{e412}';
    pub const CHECK: char = '\u{e06c}';
    pub const CIRCLE_USER: char = '\u{e461}';
    pub const EXPAND: char = '\u{e21a}';
    pub const SHRINK: char = '\u{e220}';
    pub const UPLOAD: char = '\u{e19e}';
    pub const USERS: char = '\u{e1a4}';
    pub const COPY: char = '\u{e09e}';
    pub const LINK: char = '\u{e102}';
    pub const CROWN: char = '\u{e1d6}';
    pub const HEADPHONES: char = '\u{e0f1}';
    pub const DOWNLOAD: char = '\u{e0b2}';
    pub const FOLDER_OPEN: char = '\u{e247}';
    pub const PIN: char = '\u{e259}';
    pub const PIN_OFF: char = '\u{e2b6}';
    pub const PICTURE_IN_PICTURE: char = '\u{e3af}';
    pub const MAXIMIZE_2: char = '\u{e113}';

    /// Supplementary Lucide 0.460 24x24 SVG path outlines (ISC) for icons outside the subset font.
    pub mod paths {
        pub const PLUS: &str = "M5 12h14M12 5v14";
        pub const PENCIL: &str = "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497zm-6.174-1.812 4 4";
        pub const SLIDERS_HORIZONTAL: &str =
            "M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4";
        pub const SLIDERS: &str = "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4";
        pub const CLAPPERBOARD: &str = "M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3ZM6.2 5.3l3.1 3.9M12.4 3.4l3.1 4M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z";
        pub const SHIELD: &str = "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z";
        pub const PALETTE: &str = "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2zM13 6.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M17 10.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M8 7.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0M6 12.5a.5.5 0 1 0 1 0a.5.5 0 1 0-1 0";
        pub const PAINTBRUSH: &str = "M14.622 17.897l-10.68-2.913M18.376 2.622a1 1 0 1 1 3.002 3.002L17.36 9.643a.5.5 0 0 0 0 .707l.944.944a2.41 2.41 0 0 1 0 3.408l-.944.944a.5.5 0 0 1-.707 0L8.354 7.348a.5.5 0 0 1 0-.707l.944-.944a2.41 2.41 0 0 1 3.408 0l.944.944a.5.5 0 0 0 .707 0zM9 8c-1.804 2.71-3.97 3.46-6.583 3.948a.507.507 0 0 0-.302.819l7.32 8.883a1 1 0 0 0 1.185.204C12.735 20.405 16 16.792 16 15";
        pub const IMAGE: &str = "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM7 9a2 2 0 1 0 4 0a2 2 0 1 0-4 0M21 15l-3.086-3.086a2 2 0 0 0-2.828 0L6 21";
        pub const GAMEPAD: &str = "M6 11h4M8 9v4M15 12h.01M18 10h.01M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z";
        pub const KEYBOARD: &str = "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z";
        pub const WRENCH: &str = "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z";
        pub const INFO: &str = "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0M12 16v-4M12 8h.01";
        pub const DISLIKE_CUFF: &str = "M17 14V2";
        pub const DISLIKE_HAND: &str = "M9 18.12 10 14H4.17a2 2 0 0 1-1.92-2.56l2.33-8A2 2 0 0 1 6.5 2H20a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.76a2 2 0 0 0-1.79 1.11L12 22a3.13 3.13 0 0 1-3-3.88Z";
    }
}

/// Supplementary Lucide outlines (ISC) drawn as vector icons, for glyphs outside the bundled
/// icon-font subset. Each function returns a ready-to-use [`Icon`].
///
/// ```ignore
/// Button::new("Save").icon(lucide::save()).show(ui);
/// ```
pub mod lucide {
    use super::Icon;

    macro_rules! lucide_icons {
        ($($(#[$doc:meta])* $name:ident => $d:expr;)*) => {
            $(
                $(#[$doc])*
                pub fn $name() -> Icon {
                    Icon::lucide_path($d)
                }
            )*

            /// Every supplementary icon as `(name, constructor)`, for galleries and tests.
            pub const ALL: &[(&str, fn() -> Icon)] = &[$((stringify!($name), $name)),*];
        };
    }

    lucide_icons! {
        /// Circle with an "i".
        info => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M12 16v-4M12 7.5v1";
        /// Circle with a check mark.
        circle_check => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M9 12l2 2l4 -4";
        /// Circle with an exclamation mark.
        circle_alert => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M12 8v4M12 15.5v1";
        /// Circle with a question mark.
        circle_help => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M9.09 9a3 3 0 0 1 5.83 1c0 2 -3 3 -3 3M12 16.5v1";
        /// Warning triangle.
        triangle_alert => "M21.73 18l-8 -14a2 2 0 0 0 -3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73 -3ZM12 9v4M12 16.5v1";
        /// Plus sign.
        plus => "M5 12h14M12 5v14";
        /// Minus sign.
        minus => "M5 12h14";
        /// Pencil (edit).
        pencil => "M21.174 6.812a1 1 0 0 0 -3.986 -3.987L3.842 16.174a2 2 0 0 0 -0.5 0.83l-1.321 4.352a0.5 0.5 0 0 0 0.623 0.622l4.353 -1.32a2 2 0 0 0 0.83 -0.497zM15 5l4 4";
        /// Document page.
        file => "M15 2H6a2 2 0 0 0 -2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V7ZM14 2v4a2 2 0 0 0 2 2h4";
        /// Document page with a plus.
        file_plus => "M15 2H6a2 2 0 0 0 -2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V7ZM14 2v4a2 2 0 0 0 2 2h4M9 15h6M12 12v6";
        /// Closed folder.
        folder => "M20 20a2 2 0 0 0 2 -2V8a2 2 0 0 0 -2 -2h-7.9a2 2 0 0 1 -1.69 -.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0 -2 2v13a2 2 0 0 0 2 2Z";
        /// Folder with a plus.
        folder_plus => "M20 20a2 2 0 0 0 2 -2V8a2 2 0 0 0 -2 -2h-7.9a2 2 0 0 1 -1.69 -.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0 -2 2v13a2 2 0 0 0 2 2ZM12 10v6M9 13h6";
        /// Floppy disk.
        save => "M15.2 3a2 2 0 0 1 1.4 0.6l3.8 3.8a2 2 0 0 1 0.6 1.4V19a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V5a2 2 0 0 1 2 -2zM17 21v-7a1 1 0 0 0 -1 -1H8a1 1 0 0 0 -1 1v7M7 3v4a1 1 0 0 0 1 1h7";
        /// Arrow pointing up.
        arrow_up => "M5 12l7 -7l7 7M12 19V5";
        /// Arrow pointing down.
        arrow_down => "M12 5v14M19 12l-7 7l-7 -7";
        /// Up and down arrows (sort).
        arrow_up_down => "M21 16l-4 4l-4 -4M17 20V4M3 8l4 -4l4 4M7 4v16";
        /// Notification bell.
        bell => "M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 0.74 -1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499 -1.411 5.956 -2.738 7.326";
        /// Inbox tray.
        inbox => "M22 12h-6l-2 3h-4l-2 -3H2M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2 -2v-6l-3.45 -6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0 -1.79 1.11z";
        /// Curved arrow back.
        undo => "M9 14L4 9l5 -5M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1 -5.5 5.5H11";
        /// Curved arrow forward.
        redo => "M15 14l5 -5l-5 -5M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13";
        /// Box with an up arrow.
        share => "M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2v-8M16 6l-4 -4l-4 4M12 2v13";
        /// Window with a left panel.
        panel_left => "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V5a2 2 0 0 1 2 -2zM9 3v18";
        /// Double chevron left.
        chevrons_left => "M11 17l-5 -5l5 -5M18 17l-5 -5l5 -5";
        /// Double chevron right.
        chevrons_right => "M6 17l5 -5l-5 -5M13 17l5 -5l-5 -5";
        /// Three dots in a row.
        ellipsis => "M5 11.5v1M12 11.5v1M19 11.5v1";
        /// Picture frame.
        image => "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V5a2 2 0 0 1 2 -2zM21 15l-3.086 -3.086a2 2 0 0 0 -2.828 0L6 21M7 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0";
        /// Envelope.
        mail => "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2H4a2 2 0 0 1 -2 -2V6a2 2 0 0 1 2 -2zM22 7l-8.97 5.7a1.94 1.94 0 0 1 -2.06 0L2 7";
        /// Sun.
        sun => "M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41";
        /// Crescent moon.
        moon => "M12 3a6 6 0 0 0 9 9a9 9 0 1 1 -9 -9Z";
        /// Four squares.
        layout_grid => "M4 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1H4a1 1 0 0 1 -1 -1V4a1 1 0 0 1 1 -1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1V4a1 1 0 0 1 1 -1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM4 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1H4a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z";
        /// Bulleted list.
        list => "M2.5 12h1M2.5 18h1M2.5 6h1M8 12h13M8 18h13M8 6h13";
        /// Arrow entering a door.
        log_in => "M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-4M10 17l5 -5l-5 -5M15 12H3";
        /// Keyboard.
        keyboard => "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2H4a2 2 0 0 1 -2 -2V6a2 2 0 0 1 2 -2zM5.5 8h1M9.5 8h1M13.5 8h1M17.5 8h1M7.5 12h1M11.5 12h1M15.5 12h1M7 16h10";
        /// Rising trend arrow.
        trending_up => "M22 7l-8.5 8.5l-5 -5L2 17M16 7h6v6";
        /// Falling trend arrow.
        trending_down => "M22 17l-8.5 -8.5l-5 5L2 7M16 17h6v-6";
        /// Clock face.
        clock => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0M12 6v6l4 2";
        /// Line chart on axes.
        chart_line => "M3 3v16a2 2 0 0 0 2 2h16M19 9l-5 5l-4 -4l-3 3";
        /// Horizontal bar chart on axes.
        chart_bar => "M3 3v16a2 2 0 0 0 2 2h16M7 16h8M7 11h12M7 6h3";
        /// Pie chart.
        chart_pie => "M21 12c.552 0 1.005 -.449 .95 -.998a10 10 0 0 0 -8.953 -8.951c-.55 -.055 -.998 .398 -.998 .95v8a1 1 0 0 0 1 1zM21.21 15.89A10 10 0 1 1 8 2.83";
        /// Calendar page.
        calendar => "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2V6a2 2 0 0 1 2 -2z";
        /// Up and down chevrons, the usual combobox affordance.
        chevrons_up_down => "M7 15l5 5l5 -5M7 9l5 -5l5 5";
        /// Bold text.
        bold => "M6 12h9a4 4 0 0 1 0 8H7a1 1 0 0 1 -1 -1V5a1 1 0 0 1 1 -1h7a4 4 0 0 1 0 8";
        /// Italic text.
        italic => "M19 4h-9M14 20H5M15 4L9 20";
        /// Underlined text.
        underline => "M6 4v6a6 6 0 0 0 12 0V4M4 20h16";
        /// Lines aligned left.
        align_left => "M21 5H3M15 12H3M17 19H3";
        /// Lines centered.
        align_center => "M21 5H3M17 12H7M19 19H5";
        /// Lines aligned right.
        align_right => "M21 5H3M21 12H9M21 19H7";
    }
}


/// Polymorphic icon descriptor accepted via `impl Into<Icon>` across components.
#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    /// A bundled Lucide icon font glyph, honoring matching `preset.app.icons` overrides.
    Glyph(char),
    /// A named override key in `preset.app.icons`, with an optional fallback glyph.
    Named {
        key: Cow<'static, str>,
        fallback: Option<char>,
    },
    /// A custom SVG path [`VectorIcon`] rasterized on demand per context.
    Vector(Arc<VectorIcon>),
}

impl Icon {
    /// Creates an [`Icon`] from a Lucide icon font glyph codepoint.
    #[inline]
    pub const fn glyph(c: char) -> Self {
        Self::Glyph(c)
    }

    /// Creates an [`Icon`] looking up `key` in `preset.app.icons`.
    pub fn named(key: impl Into<Cow<'static, str>>) -> Self {
        Self::Named {
            key: key.into(),
            fallback: None,
        }
    }

    /// Creates an [`Icon`] looking up `key` in `preset.app.icons`, falling back to `fallback` when absent.
    pub fn named_or(key: impl Into<Cow<'static, str>>, fallback: char) -> Self {
        Self::Named {
            key: key.into(),
            fallback: Some(fallback),
        }
    }

    /// Creates an [`Icon`] from an explicit [`VectorIcon`] SVG path definition.
    pub fn vector(icon: VectorIcon) -> Self {
        Self::Vector(Arc::new(icon))
    }

    /// Creates a stroked 24x24 Lucide outline [`Icon`] from an SVG path `d` string.
    pub fn lucide_path(d: impl Into<String>) -> Self {
        Self::Vector(Arc::new(VectorIcon {
            view: [24.0, 24.0],
            origin: [0.0, 0.0],
            d: d.into(),
            flip: false,
            stroke: 2.0,
        }))
    }
}

impl From<char> for Icon {
    #[inline]
    fn from(c: char) -> Self {
        Self::Glyph(c)
    }
}

impl From<VectorIcon> for Icon {
    fn from(v: VectorIcon) -> Self {
        Self::Vector(Arc::new(v))
    }
}

impl From<Arc<VectorIcon>> for Icon {
    fn from(v: Arc<VectorIcon>) -> Self {
        Self::Vector(v)
    }
}

impl From<&VectorIcon> for Icon {
    fn from(v: &VectorIcon) -> Self {
        Self::Vector(Arc::new(v.clone()))
    }
}

impl From<&'static str> for Icon {
    fn from(s: &'static str) -> Self {
        Self::named(s)
    }
}

impl From<String> for Icon {
    fn from(s: String) -> Self {
        Self::named(s)
    }
}

/// Maps a standard Lucide glyph to the semantic key used in `preset.app.icons` overrides.
pub fn preset_icon_name(glyph: char) -> Option<&'static str> {
    Some(match glyph {
        icon::HOUSE => "home",
        icon::COMPASS => "explore",
        icon::LIBRARY => "library",
        icon::SKIP_BACK => "previous",
        icon::SKIP_FORWARD => "next",
        icon::LIST_MUSIC => "up_next",
        icon::MIC_VOCAL => "lyrics",
        icon::PLAY => "play",
        icon::PAUSE => "pause",
        icon::SHUFFLE => "shuffle",
        icon::REPEAT => "repeat",
        icon::REPEAT_1 => "repeat_1",
        icon::SEARCH => "search",
        icon::SETTINGS => "settings",
        icon::HEART => "heart",
        icon::THUMBS_DOWN => "thumbs_down",
        icon::VOLUME_2 | icon::VOLUME_1 | icon::VOLUME_X => "volume",
        icon::X => "close",
        _ => return None,
    })
}

// ------------------------------------------------------------------ zero-dep SVG path parser & scanline rasterizer

#[cfg(test)]
fn flatten(d: &str) -> Vec<Vec<[f32; 2]>> {
    flatten_paths(d, false)
}

/// Flattens an SVG path `d` command string into polylines in viewBox coordinates.
/// When `close_ends` is `true`, `Z` appends the subpath start point so strokes wrap all the way around.
fn flatten_paths(d: &str, close_ends: bool) -> Vec<Vec<[f32; 2]>> {
    let mut tokens = SvgTokens {
        s: d.as_bytes(),
        i: 0,
    };
    let mut polys: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    let (mut start_x, mut start_y) = (0.0_f32, 0.0_f32);
    let (mut cx, mut cy) = (0.0_f32, 0.0_f32);
    let mut cmd = b'M';
    let mut last = b' ';

    while let Some(next) = {
        tokens.skip();
        let before = tokens.i;
        let tok = tokens.command_or_number();
        if tok.is_none() {
            None
        } else {
            Some((before, tok.unwrap()))
        }
    } {
        let (iter_start, next) = next;
        if let Some(c) = next {
            cmd = c;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };

        match cmd.to_ascii_uppercase() {
            b'Z' => {
                // `Z` takes no numeric arguments; stray numbers after `Z` terminate parsing cleanly.
                if next.is_none() {
                    break;
                }
                if !cur.is_empty() {
                    if close_ends {
                        cur.push([start_x, start_y]);
                    }
                    polys.push(std::mem::take(&mut cur));
                }
                x = start_x;
                y = start_y;
            }
            b'M' => {
                let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else {
                    break;
                };
                if !cur.is_empty() {
                    polys.push(std::mem::take(&mut cur));
                }
                x = a + ox;
                y = b + oy;
                if !x.is_finite() || !y.is_finite() {
                    break;
                }
                start_x = x;
                start_y = y;
                cur.push([x, y]);
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else {
                    break;
                };
                x = a + ox;
                y = b + oy;
                if !x.is_finite() || !y.is_finite() {
                    break;
                }
                cur.push([x, y]);
            }
            b'H' => {
                let Some(a) = tokens.number() else { break };
                x = a + ox;
                if !x.is_finite() {
                    break;
                }
                cur.push([x, y]);
            }
            b'V' => {
                let Some(a) = tokens.number() else { break };
                y = a + oy;
                if !y.is_finite() {
                    break;
                }
                cur.push([x, y]);
            }
            b'C' | b'S' => {
                let smooth = cmd.eq_ignore_ascii_case(&b'S');
                let (x1, y1) = if smooth {
                    if matches!(last.to_ascii_uppercase(), b'C' | b'S') {
                        (2.0 * x - cx, 2.0 * y - cy)
                    } else {
                        (x, y)
                    }
                } else {
                    let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else {
                        break;
                    };
                    (a + ox, b + oy)
                };
                let (Some(a), Some(b), Some(e), Some(f)) = (
                    tokens.number(),
                    tokens.number(),
                    tokens.number(),
                    tokens.number(),
                ) else {
                    break;
                };
                let (x2, y2, ex, ey) = (a + ox, b + oy, e + ox, f + oy);
                if ![x1, y1, x2, y2, ex, ey].into_iter().all(f32::is_finite) {
                    break;
                }
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let u = 1.0 - t;
                    let px =
                        u * u * u * x + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * ex;
                    let py =
                        u * u * u * y + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * ey;
                    if px.is_finite() && py.is_finite() {
                        cur.push([px, py]);
                    }
                }
                cx = x2;
                cy = y2;
                x = ex;
                y = ey;
            }
            b'Q' | b'T' => {
                let smooth = cmd.eq_ignore_ascii_case(&b'T');
                let (x1, y1) = if smooth {
                    if matches!(last.to_ascii_uppercase(), b'Q' | b'T') {
                        (2.0 * x - cx, 2.0 * y - cy)
                    } else {
                        (x, y)
                    }
                } else {
                    let (Some(a), Some(b)) = (tokens.number(), tokens.number()) else {
                        break;
                    };
                    (a + ox, b + oy)
                };
                let (Some(e), Some(f)) = (tokens.number(), tokens.number()) else {
                    break;
                };
                let (ex, ey) = (e + ox, f + oy);
                if ![x1, y1, ex, ey].into_iter().all(f32::is_finite) {
                    break;
                }
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    let px = u * u * x + 2.0 * u * t * x1 + t * t * ex;
                    let py = u * u * y + 2.0 * u * t * y1 + t * t * ey;
                    if px.is_finite() && py.is_finite() {
                        cur.push([px, py]);
                    }
                }
                cx = x1;
                cy = y1;
                x = ex;
                y = ey;
            }
            b'A' => {
                let (
                    Some(rx),
                    Some(ry),
                    Some(rot),
                    Some(large),
                    Some(sweep),
                    Some(e),
                    Some(f),
                ) = (
                    tokens.number(),
                    tokens.number(),
                    tokens.number(),
                    tokens.flag(),
                    tokens.flag(),
                    tokens.number(),
                    tokens.number(),
                )
                else {
                    break;
                };
                let (ex, ey) = (e + ox, f + oy);
                if !ex.is_finite() || !ey.is_finite() {
                    break;
                }
                arc(&mut cur, [x, y], [ex, ey], rx, ry, rot, large, sweep);
                x = ex;
                y = ey;
            }
            _ => break,
        }
        if tokens.i <= iter_start {
            break;
        }
        last = cmd;
    }
    if !cur.is_empty() {
        polys.push(cur);
    }
    polys
}

struct SvgTokens<'a> {
    s: &'a [u8],
    i: usize,
}

impl SvgTokens<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',')
        {
            self.i += 1;
        }
    }

    /// `Some(Some(c))` when an alphabetic command is next, `Some(None)` when another token
    /// repeats the active command, or `None` at end of input.
    fn command_or_number(&mut self) -> Option<Option<u8>> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(Some(c))
        } else {
            Some(None)
        }
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c != b'0' && c != b'1' {
            return None;
        }
        self.i += 1;
        Some(c == b'1')
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let begin = self.i;
        let (mut dot, mut digits, mut exp) = (false, false, false);
        while let Some(&c) = self.s.get(self.i) {
            let at_start = self.i == begin;
            match c {
                b'+' | b'-' if at_start => {}
                b'+' | b'-' if matches!(self.s[self.i - 1], b'e' | b'E') => {}
                b'0'..=b'9' => digits = true,
                b'.' if !dot && !exp => dot = true,
                b'e' | b'E' if digits && !exp => {
                    exp = true;
                    digits = false;
                }
                _ => break,
            }
            self.i += 1;
        }
        if !digits {
            return None;
        }
        std::str::from_utf8(&self.s[begin..self.i])
            .ok()?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    }
}

/// Converts an SVG elliptical arc from endpoint parameterization to line segments.
#[allow(clippy::too_many_arguments)]
fn arc(
    out: &mut Vec<[f32; 2]>,
    from: [f32; 2],
    to: [f32; 2],
    rx: f32,
    ry: f32,
    rot: f32,
    large: bool,
    sweep: bool,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if !rx.is_finite() || !ry.is_finite() || !rot.is_finite() || rx == 0.0 || ry == 0.0 || from == to
    {
        out.push(to);
        return;
    }
    let (sin, cos) = rot.to_radians().sin_cos();
    let (dx, dy) = ((from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0);
    let (x1, y1) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let k = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if !k.is_finite() {
        out.push(to);
        return;
    }
    if k > 1.0 {
        let root = k.sqrt();
        rx *= root;
        ry *= root;
    }
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    if !den.is_finite() || den <= 0.0 {
        out.push(to);
        return;
    }
    let num = (rx * rx * ry * ry - den).max(0.0);
    let co = (num / den).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cxp, cyp) = (co * rx * y1 / ry, -co * ry * x1 / rx);
    let (cx, cy) = (
        cos * cxp - sin * cyp + (from[0] + to[0]) / 2.0,
        sin * cxp + cos * cyp + (from[1] + to[1]) / 2.0,
    );
    let a0 = ((y1 - cyp) / ry).atan2((x1 - cxp) / rx);
    let a1 = ((-y1 - cyp) / ry).atan2((-x1 - cxp) / rx);
    let mut delta = a1 - a0;
    if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    } else if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    }
    if !delta.is_finite() {
        out.push(to);
        return;
    }
    let steps = ((delta.abs() / 0.2).ceil() as usize).clamp(2, 40);
    for i in 1..=steps {
        let a = a0 + delta * i as f32 / steps as f32;
        let (s, c) = a.sin_cos();
        let px = cos * rx * c - sin * ry * s + cx;
        let py = sin * rx * c + cos * ry * s + cy;
        if px.is_finite() && py.is_finite() {
            out.push([px, py]);
        }
    }
}

/// Expands polylines into consistently wound round-cap / round-join stroke polygons so overlapping
/// strokes union cleanly under the non-zero winding rule.
fn stroke_outline(lines: &[Vec<[f32; 2]>], width: f32) -> Vec<Vec<[f32; 2]>> {
    const ROUND: usize = 16;
    if !width.is_finite() || width <= 0.0 {
        return Vec::new();
    }
    let r = width / 2.0;
    let mut out = Vec::new();
    for line in lines {
        for (i, a) in line.iter().enumerate() {
            out.push(
                (0..ROUND)
                    .map(|k| {
                        let (s, c) =
                            (-(k as f32) / ROUND as f32 * std::f32::consts::TAU).sin_cos();
                        [a[0] + c * r, a[1] + s * r]
                    })
                    .collect(),
            );
            let Some(b) = line.get(i + 1) else { continue };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            if len > 0.0 && len.is_finite() {
                let (nx, ny) = (-dy / len * r, dx / len * r);
                out.push(vec![
                    [a[0] + nx, a[1] + ny],
                    [b[0] + nx, b[1] + ny],
                    [b[0] - nx, b[1] - ny],
                    [a[0] - nx, a[1] - ny],
                ]);
            }
        }
    }
    out
}

/// Computes per-pixel coverage via 4x vertical scanline supersampling and exact horizontal spans
/// under the non-zero winding rule.
fn coverage(polys: &[Vec<[f32; 2]>], w: usize, h: usize) -> Vec<f32> {
    const LINES: usize = 4;
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let mut cover = vec![0.0_f32; w * h];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for row in 0..h * LINES {
        let y = (row as f32 + 0.5) / LINES as f32;
        crossings.clear();
        for poly in polys {
            if poly.len() < 2 {
                continue;
            }
            for (i, a) in poly.iter().enumerate() {
                let b = &poly[(i + 1) % poly.len()];
                if (a[1] <= y) != (b[1] <= y) {
                    let dy = b[1] - a[1];
                    if dy != 0.0 && dy.is_finite() {
                        let x = a[0] + (y - a[1]) / dy * (b[0] - a[0]);
                        if x.is_finite() {
                            crossings.push((x, if b[1] > a[1] { 1 } else { -1 }));
                        }
                    }
                }
            }
        }
        crossings.sort_by(|p, q| p.0.total_cmp(&q.0));
        let line = &mut cover[(row / LINES) * w..(row / LINES + 1) * w];
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding == 0 {
                continue;
            }
            let (from, to) = (pair[0].0.max(0.0), pair[1].0.min(w as f32));
            if to <= from {
                continue;
            }
            let start = (from.floor() as usize).min(w);
            let end = (to.ceil() as usize).min(w);
            for (x, c) in line.iter_mut().enumerate().take(end).skip(start) {
                let span = (x as f32 + 1.0).min(to) - (x as f32).max(from);
                *c += span.max(0.0) / LINES as f32;
            }
        }
    }
    cover
}

/// Rasterizes a [`VectorIcon`] into a `px x px` white-alpha [`ColorImage`] using 4x scanline
/// supersampling. Degenerate paths, `px == 0`, zero viewBoxes, and non-finite fields are handled
/// without panicking or dividing by zero.
pub fn rasterize_svg(icon: &VectorIcon, px: u32) -> ColorImage {
    let px = px as usize;
    if px == 0 {
        return ColorImage {
            size: [0, 0],
            source_size: Vec2::ZERO,
            pixels: Vec::new(),
        };
    }
    let vw = if icon.view[0].is_finite() && icon.view[0] > 0.0 {
        icon.view[0]
    } else {
        0.0
    };
    let vh = if icon.view[1].is_finite() && icon.view[1] > 0.0 {
        icon.view[1]
    } else {
        0.0
    };
    let ox = if icon.origin[0].is_finite() {
        icon.origin[0]
    } else {
        0.0
    };
    let oy = if icon.origin[1].is_finite() {
        icon.origin[1]
    } else {
        0.0
    };
    let stroke = if icon.stroke.is_finite() && icon.stroke > 0.0 {
        icon.stroke
    } else {
        0.0
    };

    let scale = px as f32 / vw.max(vh).max(1.0);
    let (dx, dy) = (
        (px as f32 - vw * scale) / 2.0 - ox * scale,
        (px as f32 - vh * scale) / 2.0 - oy * scale,
    );

    let mut polys = flatten_paths(&icon.d, stroke > 0.0);
    for p in polys.iter_mut().flatten() {
        let x = p[0] * scale + dx;
        let y = p[1] * scale + dy;
        *p = [
            if icon.flip { px as f32 - x } else { x },
            y,
        ];
    }
    if stroke > 0.0 {
        polys = stroke_outline(&polys, stroke * scale);
    }
    let cover = coverage(&polys, px, px);
    let pixels = cover
        .iter()
        .map(|c| Color32::from_white_alpha((c.clamp(0.0, 1.0) * 255.0) as u8))
        .collect();
    ColorImage {
        size: [px, px],
        source_size: Vec2::splat(px as f32),
        pixels,
    }
}

// ------------------------------------------------------------------ context-cached SVG & glyph rendering

#[derive(Clone, Default)]
struct VectorTexCache {
    entries: HashMap<u64, TextureHandle>,
}

fn vector_cache_id() -> Id {
    Id::unique("rusty-ui-vector-tex-cache")
}

fn hash_vector_key(icon: &VectorIcon, px: u32) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    icon.d.hash(&mut h);
    icon.view[0].to_bits().hash(&mut h);
    icon.view[1].to_bits().hash(&mut h);
    icon.origin[0].to_bits().hash(&mut h);
    icon.origin[1].to_bits().hash(&mut h);
    icon.flip.hash(&mut h);
    icon.stroke.to_bits().hash(&mut h);
    px.hash(&mut h);
    h.finish()
}

fn cached_vector_texture(ui: &Ui, name: &str, icon: &VectorIcon, size: f32) -> TextureHandle {
    let ppp = ui.ctx().pixels_per_point().max(0.25);
    let px = ((((size * ppp) as u32).saturating_add(1)) & !1).clamp(8, 256);
    let key = hash_vector_key(icon, px);
    if let Some(tex) = ui
        .ctx()
        .data(|d| d.get_temp::<VectorTexCache>(vector_cache_id()).and_then(|c| c.entries.get(&key).cloned()))
    {
        return tex;
    }
    let tex = ui.ctx().load_texture(
        format!("rusty-ui-icon-{name}-{px}"),
        rasterize_svg(icon, px),
        TextureOptions::LINEAR,
    );
    ui.ctx().data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<VectorTexCache>(vector_cache_id());
        if cache.entries.len() >= 512 {
            cache.entries.clear();
        }
        cache.entries.insert(key, tex.clone());
    });
    tex
}

fn paint_rotated_texture(
    ui: &Ui,
    tex_id: egui::TextureId,
    center: Pos2,
    size: Vec2,
    color: Color32,
    degrees: f32,
) {
    let half = size * 0.5;
    if degrees == 0.0 {
        let rect = Rect::from_center_size(center, size);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(tex_id, rect, uv, color);
        return;
    }
    let rot = egui::emath::Rot2::from_angle(degrees.to_radians());
    let corners = [
        (vec2(-half.x, -half.y), pos2(0.0, 0.0)),
        (vec2(half.x, -half.y), pos2(1.0, 0.0)),
        (vec2(half.x, half.y), pos2(1.0, 1.0)),
        (vec2(-half.x, half.y), pos2(0.0, 1.0)),
    ];
    let mut mesh = egui::Mesh::with_texture(tex_id);
    for (offset, uv) in corners {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: center + rot * offset,
            uv,
            color,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Paints a [`VectorIcon`] centered on `center` at `size` points, caching the rasterized texture
/// inside `ui.ctx()`.
pub fn paint_vector_icon(
    ui: &Ui,
    name: &str,
    icon: &VectorIcon,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    if !size.is_finite() || size <= 0.0 || !center.x.is_finite() || !center.y.is_finite() {
        return;
    }
    let tex = cached_vector_texture(ui, name, icon, size);
    paint_rotated_texture(ui, tex.id(), center, vec2(size, size), color, 0.0);
}

/// Paints the active preset's custom SVG icon named `name` if defined in `preset.app.icons`,
/// returning `true` when painted.
pub fn paint_preset_icon(ui: &Ui, name: &str, center: Pos2, size: f32, color: Color32) -> bool {
    let preset = ui.preset();
    let Some(icon) = preset.app.icons.get(name) else {
        return false;
    };
    paint_vector_icon(ui, name, icon, center, size, color);
    true
}

#[derive(Clone, Default)]
struct GlyphCenterCache {
    ppp_bits: u32,
    offsets: HashMap<(char, u32), Vec2>,
}

fn glyph_cache_id() -> Id {
    Id::unique("rusty-ui-glyph-center-cache")
}

fn layout_centered_glyph(ui: &Ui, glyph: char, size: f32) -> (Arc<egui::Galley>, Vec2) {
    let g = ui
        .painter()
        .layout_no_wrap(glyph.to_string(), typography::icon_font(size), Color32::PLACEHOLDER);
    let ppp_bits = ui.ctx().pixels_per_point().to_bits();
    let key = (glyph, size.to_bits());
    if let Some(ink_center) = ui.ctx().data(|d| {
        d.get_temp::<GlyphCenterCache>(glyph_cache_id())
            .filter(|c| c.ppp_bits == ppp_bits)
            .and_then(|c| c.offsets.get(&key).copied())
    }) {
        return (g, ink_center);
    }
    let ink = g.mesh_bounds;
    let center_offset = if ink.is_positive() {
        ink.center().to_vec2()
    } else {
        g.size() * 0.5
    };
    if ink.is_positive() {
        ui.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<GlyphCenterCache>(glyph_cache_id());
            if cache.ppp_bits != ppp_bits || cache.offsets.len() >= 512 {
                cache.ppp_bits = ppp_bits;
                cache.offsets.clear();
            }
            cache.offsets.insert(key, center_offset);
        });
    }
    (g, center_offset)
}

/// Paints `icon` optically centered at `center` at `size` points.
///
/// - When `icon` resolves to a Lucide glyph with a matching entry in `preset.app.icons`, the
///   preset's custom SVG override is rendered instead.
/// - [`icon::HEART`] renders with the crisp supersampled parametric heart outline.
/// - [`icon::PLAY`], when rendered from the Lucide glyph rather than a custom SVG override, shifts
///   `+0.083 * size` horizontally so its visual triangle centroid aligns with `center`.
pub fn icon_at(ui: &Ui, center: Pos2, icon: impl Into<Icon>, size: f32, color: Color32) {
    icon_turned(ui, center, icon, size, color, 0.0);
}

/// Paints `icon` optically centered at `center` and rotated clockwise by `degrees`.
pub fn icon_turned(
    ui: &Ui,
    center: Pos2,
    icon: impl Into<Icon>,
    size: f32,
    color: Color32,
    degrees: f32,
) {
    if !size.is_finite() || size <= 0.0 || !center.x.is_finite() || !center.y.is_finite() {
        return;
    }
    let degrees = if degrees.is_finite() { degrees } else { 0.0 };

    match icon.into() {
        Icon::Glyph(glyph) => {
            let preset = ui.preset();
            if !preset.app.icons.is_empty()
                && let Some(name) = preset_icon_name(glyph)
                && let Some(svg) = preset.app.icons.get(name)
            {
                let scaled = size * 1.1;
                let tex = cached_vector_texture(ui, name, svg, scaled);
                paint_rotated_texture(ui, tex.id(), center, vec2(scaled, scaled), color, degrees);
                return;
            }
            if glyph == icon::HEART {
                if degrees == 0.0 {
                    paint_heart(ui, center, size, 0.0, color, color);
                } else {
                    let (tex, side_pt) = cached_heart_texture(ui, size, false);
                    paint_rotated_texture(
                        ui,
                        tex.id(),
                        center,
                        Vec2::splat(side_pt),
                        color,
                        degrees,
                    );
                }
                return;
            }
            let (g, ink_center) = layout_centered_glyph(ui, glyph, size);
            let centroid = if glyph == icon::PLAY {
                ink_center - vec2(0.083 * size, 0.0)
            } else {
                ink_center
            };
            if degrees == 0.0 {
                ui.painter().galley(center - centroid, g, color);
            } else {
                let angle = degrees.to_radians();
                let pos = center - egui::emath::Rot2::from_angle(angle) * centroid;
                ui.painter()
                    .add(egui::epaint::TextShape::new(pos, g, color).with_angle(angle));
            }
        }
        Icon::Named { key, fallback } => {
            let preset = ui.preset();
            if let Some(svg) = preset.app.icons.get(key.as_ref()) {
                let tex = cached_vector_texture(ui, &key, svg, size);
                paint_rotated_texture(ui, tex.id(), center, vec2(size, size), color, degrees);
            } else if let Some(g) = fallback {
                icon_turned(ui, center, Icon::Glyph(g), size, color, degrees);
            }
        }
        Icon::Vector(svg) => {
            let tex = cached_vector_texture(ui, "vector", &svg, size);
            paint_rotated_texture(ui, tex.id(), center, vec2(size, size), color, degrees);
        }
    }
}

// ------------------------------------------------------------------ parametric heart & thumbs-down

fn heart_curve() -> &'static [[f32; 2]] {
    static CURVE: OnceLock<Vec<[f32; 2]>> = OnceLock::new();
    CURVE.get_or_init(|| {
        (0..64)
            .map(|i| {
                let t = i as f32 / 64.0 * std::f32::consts::TAU;
                let y = 13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos();
                [16.0 * t.sin().powi(3), -y - 2.5]
            })
            .collect()
    })
}

const HEART_ROOM: f32 = 1.25;

fn heart_image(px: usize, filled: bool, line: f32) -> ColorImage {
    if px == 0 {
        return ColorImage {
            size: [0, 0],
            source_size: Vec2::ZERO,
            pixels: Vec::new(),
        };
    }
    let s = px as f32 / HEART_ROOM / 34.0;
    let mut pts: Vec<[f32; 2]> = heart_curve()
        .iter()
        .map(|p| [p[0] * s + px as f32 / 2.0, p[1] * s + px as f32 / 2.0])
        .collect();
    let polys = if filled {
        vec![pts]
    } else {
        pts.push(pts[0]);
        stroke_outline(&[pts], line)
    };
    let pixels = coverage(&polys, px, px)
        .iter()
        .map(|c| Color32::from_white_alpha((c.clamp(0.0, 1.0) * 255.0) as u8))
        .collect();
    ColorImage {
        size: [px, px],
        source_size: Vec2::splat(px as f32),
        pixels,
    }
}

fn cached_heart_texture(ui: &Ui, size: f32, filled: bool) -> (TextureHandle, f32) {
    let ppp = ui.ctx().pixels_per_point().max(0.25);
    let side = size * HEART_ROOM;
    let px = (((side * ppp) as usize + 1) & !1).clamp(8, 320);
    let key = Id::unique(("rusty-ui-heart", filled, px, (ppp * 100.0) as u32));
    let tex = ui
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let tex = ui.ctx().load_texture(
                format!("icon-heart-{px}-{filled}"),
                heart_image(px, filled, 1.7 * ppp),
                TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, tex.clone()));
            tex
        });
    (tex, px as f32 / ppp)
}

fn paint_heart_layer(ui: &Ui, center: Pos2, size: f32, filled: bool, color: Color32) {
    let ppp = ui.ctx().pixels_per_point().max(0.25);
    let (tex, side_pt) = cached_heart_texture(ui, size, filled);
    let px = side_pt * ppp;
    let min = ((center.to_vec2() * ppp - Vec2::splat(px * 0.5)).round() / ppp).to_pos2();
    let rect = Rect::from_min_size(min, Vec2::splat(side_pt));
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}

/// Paints a crisp supersampled parametric heart centered at `center`, blending its interior fill
/// by `fill` (`0.0..=1.0`) beneath a `1.7pt` outline.
pub fn paint_heart(
    ui: &Ui,
    center: Pos2,
    size: f32,
    fill: f32,
    outline: Color32,
    fill_color: Color32,
) {
    if !size.is_finite() || size <= 0.0 || !center.x.is_finite() || !center.y.is_finite() {
        return;
    }
    let fill = if fill.is_finite() {
        fill.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if fill > 0.0 {
        paint_heart_layer(
            ui,
            center,
            size,
            true,
            colors::with_alpha(fill_color, fill * f32::from(fill_color.a()) / 255.0),
        );
    }
    paint_heart_layer(ui, center, size, false, outline);
}

/// Paints a crisp supersampled thumbs-down icon centered at `center`, filling the hand silhouette
/// when `filled` is `true`.
pub fn paint_dislike(ui: &Ui, center: Pos2, size: f32, filled: bool, color: Color32) {
    static OUTLINE: OnceLock<VectorIcon> = OnceLock::new();
    static FILL: OnceLock<VectorIcon> = OnceLock::new();

    if !size.is_finite() || size <= 0.0 || !center.x.is_finite() || !center.y.is_finite() {
        return;
    }
    if filled {
        let fill = FILL.get_or_init(|| VectorIcon {
            view: [24.0, 24.0],
            origin: [0.0, 0.0],
            d: icon::paths::DISLIKE_HAND.to_owned(),
            flip: false,
            stroke: 0.0,
        });
        paint_vector_icon(ui, "thumbs-down-fill", fill, center, size, color);
    }
    let outline = OUTLINE.get_or_init(|| VectorIcon {
        view: [24.0, 24.0],
        origin: [0.0, 0.0],
        d: format!(
            "{}{}",
            icon::paths::DISLIKE_CUFF,
            icon::paths::DISLIKE_HAND
        ),
        flip: false,
        stroke: 2.0,
    });
    paint_vector_icon(ui, "thumbs-down", outline, center, size, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeContextExt;

    #[test]
    fn svg_rasterizer_handles_degenerate_paths_and_z_numbers() {
        for d in [
            "",
            "M0 0 L10 10 Z 42",
            "M0 0 A0 0 0 1 1 10 10",
            "M-5 -5 C 0 0 10 10 20 20",
            "Z 99 -3",
            "@#$%",
            "M 1e50 1e50 L -1e50 -1e50",
            "M0 0 A10 10 0 0 1 0 0",
        ] {
            let icon = crate::theme::presets::VectorIcon {
                view: [0.0, 0.0],
                origin: [0.0, 0.0],
                d: d.into(),
                flip: false,
                stroke: 2.0,
            };
            let img = rasterize_svg(&icon, 24);
            assert_eq!(img.size, [24, 24], "failed for path {d:?}");
            assert_eq!(img.pixels.len(), 24 * 24);
        }

        // px == 0 and non-finite view/origin/stroke never panic or divide by zero
        let weird = VectorIcon {
            view: [f32::NAN, f32::INFINITY],
            origin: [f32::NEG_INFINITY, f32::NAN],
            d: "M0 0 L10 10 Z".into(),
            flip: true,
            stroke: f32::NAN,
        };
        assert_eq!(rasterize_svg(&weird, 0).size, [0, 0]);
        assert_eq!(rasterize_svg(&weird, 16).size, [16, 16]);
    }

    #[test]
    fn pencil_and_compact_svg_paths_flatten_inside_viewbox() {
        let polys = flatten(icon::paths::PENCIL);
        assert_eq!(polys.len(), 2, "{polys:?}");
        assert!(polys
            .iter()
            .flatten()
            .all(|p| (0.0..=24.0).contains(&p[0]) && (0.0..=24.0).contains(&p[1])));
        let line = &polys[1];
        assert!((line[0][0] - 15.0).abs() < 0.01 && (line[0][1] - 5.0).abs() < 0.01);
        assert!(
            (line[line.len() - 1][0] - 19.0).abs() < 0.01
                && (line[line.len() - 1][1] - 9.0).abs() < 0.01
        );

        let compact = flatten("M1-1.5.5 2zm1 1h1v1z");
        assert_eq!(compact.len(), 2);
        assert_eq!(compact[0], vec![[1.0, -1.5], [0.5, 2.0]]);
    }

    #[test]
    fn filled_holes_strokes_and_arcs_rasterize_accurately() {
        let box10 = |d: &str, stroke: f32| VectorIcon {
            view: [10.0, 10.0],
            origin: [0.0, 0.0],
            d: d.into(),
            flip: false,
            stroke,
        };
        let sq = rasterize_svg(&box10("M0 0H5V10H0Z", 0.0), 10);
        assert_eq!(sq.pixels[0].a(), 255);
        assert_eq!(sq.pixels[4].a(), 255);
        assert_eq!(sq.pixels[5].a(), 0);

        let same = rasterize_svg(&box10("M0 0H10V10H0ZM3 3H7V7H3Z", 0.0), 10);
        let hole = rasterize_svg(&box10("M0 0H10V10H0ZM3 3V7H7V3Z", 0.0), 10);
        assert_eq!(same.pixels[55].a(), 255);
        assert_eq!(hole.pixels[55].a(), 0);

        let cross = rasterize_svg(&box10("M2 5H8M5 2V8", 2.0), 10);
        assert_eq!(cross.pixels[5 * 10 + 3].a(), 255);
        assert_eq!(cross.pixels[3 * 10 + 5].a(), 255);
        assert_eq!(cross.pixels[5 * 10 + 5].a(), 255);
        assert!(cross.pixels[5 * 10 + 1].a() > 100);
        assert_eq!(cross.pixels[0].a(), 0);

        let closed = rasterize_svg(&box10("M2 2H8V8H2Z", 1.0), 10);
        assert!(closed.pixels[5 * 10 + 2].a() > 100);
        assert_eq!(closed.pixels[5 * 10 + 5].a(), 0);

        let arc_polys = flatten("M0 5A5 5 0 0 1 10 5Z");
        let last = arc_polys[0].last().unwrap();
        assert!((last[0] - 10.0).abs() < 0.01 && (last[1] - 5.0).abs() < 0.01);
        assert!(arc_polys[0].iter().any(|p| p[1] < 0.5));
    }

    #[test]
    fn parametric_heart_and_dislike_fit_their_bounds() {
        for px in [18, 24, 48] {
            let img = heart_image(px, false, 1.7);
            let a = |x: usize, y: usize| img.pixels[y * px + x].a();
            assert!(
                (0..px).all(|i| a(i, 0) == 0
                    && a(i, px - 1) == 0
                    && a(0, i) == 0
                    && a(px - 1, i) == 0),
                "touches the edge at {px} px"
            );
            assert!(
                img.pixels.iter().any(|p| p.a() == 255),
                "no solid pixel at {px} px"
            );
            assert_eq!(a(px / 2, px / 2), 0);
            assert_eq!(heart_image(px, true, 1.7).pixels[px / 2 * px + px / 2].a(), 255);
        }

        let cover: f32 = rasterize_svg(
            &VectorIcon {
                view: [24.0, 24.0],
                origin: [0.0, 0.0],
                d: icon::paths::DISLIKE_HAND.into(),
                flip: false,
                stroke: 0.0,
            },
            24,
        )
        .pixels
        .iter()
        .map(|p| f32::from(p.a()) / 255.0)
        .sum();
        assert!((150.0..300.0).contains(&cover), "covers {cover} of 576 px");
    }

    #[test]
    fn icon_at_shifts_play_glyph_optically_unless_preset_overrides_svg() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();

        let center = egui::pos2(100.0, 100.0);
        let size = 24.0;
        let mut glyph_center_x = 0.0;
        let mut out0 = ctx.run_ui(egui::RawInput::default(), |ui| {
            icon_at(ui, center, icon::PLAY, size, Color32::WHITE);
        });
        out0.textures_delta.clear();
        for s in &out0.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                let bounds = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                glyph_center_x = bounds.center().x;
            }
        }
        assert!(
            ((glyph_center_x - center.x) - 0.083 * size).abs() < 0.25,
            "expected PLAY glyph optical shift +{}, got {}",
            0.083 * size,
            glyph_center_x - center.x
        );

        // Register a preset that overrides `"play"` with a custom SVG VectorIcon:
        // it should render centered at `center.x` as an image mesh without the +0.083 shift.
        let mut custom = (*ctx.preset()).clone();
        custom.id = "svg-override".into();
        custom.app.icons.insert(
            "play".into(),
            VectorIcon {
                view: [24.0, 24.0],
                origin: [0.0, 0.0],
                d: "M4 4H20V20H4Z".into(),
                flip: false,
                stroke: 0.0,
            },
        );
        ctx.update_theme(|t| {
            t.preset = t.register_preset(custom);
        });
        let mut mesh_center_x = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            icon_at(ui, center, icon::PLAY, size, Color32::WHITE);
            icon_turned(
                ui,
                egui::pos2(160.0, 100.0),
                icon::SPARKLES,
                20.0,
                Color32::WHITE,
                45.0,
            );
            icon_at(
                ui,
                egui::pos2(180.0, 100.0),
                Icon::lucide_path(icon::paths::SLIDERS_HORIZONTAL),
                18.0,
                Color32::WHITE,
            );
            paint_heart(
                ui,
                egui::pos2(200.0, 100.0),
                20.0,
                0.5,
                Color32::WHITE,
                Color32::RED,
            );
            paint_dislike(ui, egui::pos2(240.0, 100.0), 20.0, true, Color32::WHITE);
        });
        out.textures_delta.clear();
        for s in &out.shapes {
            if let egui::Shape::Mesh(m) = &s.shape
                && (m.calc_bounds().center().y - center.y).abs() < 1.0
                && (m.calc_bounds().center().x - center.x).abs() < 2.0
            {
                mesh_center_x = Some(m.calc_bounds().center().x);
            }
        }
        assert_eq!(mesh_center_x, Some(center.x));
    }
}
