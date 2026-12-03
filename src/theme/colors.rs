// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Semantic color tokens, WCAG 2.1 contrast helpers, premultiplied color math, and `theme.conf` parsing.

use egui::Color32;

use super::presets::{self, Preset};

/// Base window background in dark mode.
pub const BG: Color32 = Color32::from_rgb(12, 10, 14);
/// Primary ink color in dark mode.
pub const TEXT: Color32 = Color32::from_rgb(242, 240, 245);
/// Secondary text color in dark mode.
pub const TEXT_DIM: Color32 = Color32::from_rgb(178, 172, 186);
/// Tertiary / placeholder text color in dark mode.
pub const TEXT_FAINT: Color32 = Color32::from_rgb(130, 124, 140);

/// Base window background in light mode.
pub const BG_LIGHT: Color32 = Color32::from_rgb(246, 244, 248);
/// Primary ink color in light mode.
pub const TEXT_LIGHT: Color32 = Color32::from_rgb(22, 20, 26);
/// Secondary text color in light mode.
pub const TEXT_DIM_LIGHT: Color32 = Color32::from_rgb(86, 82, 94);
/// Tertiary / placeholder text color in light mode.
pub const TEXT_FAINT_LIGHT: Color32 = Color32::from_rgb(124, 118, 132);

/// Default warm crimson accent color when no preset hex or custom accent is active.
pub const DEFAULT_ACCENT: Color32 = Color32::from_rgb(255, 48, 72);
/// Alias for [`DEFAULT_ACCENT`].
pub const RED: Color32 = DEFAULT_ACCENT;

/// Inner margin (in points) inset around popup menu contents.
pub const MENU_INSET: i8 = 6;

/// Minimum alpha enforced on translucent popup, modal, and toast surfaces when real GPU blur is inactive.
pub const MIN_UNFROSTED_ALPHA: f32 = 0.85;

#[inline]
fn clamp01(a: f32) -> f32 {
    if a.is_finite() {
        a.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Perceived BT.601 luma (`0.0..=255.0`), used for quick light/dark surface thresholds.
#[inline]
pub fn luma(c: Color32) -> f32 {
    0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32
}

/// Black with `a` opacity (`0.0..=1.0`), sanitized against non-finite inputs.
#[inline]
pub fn shade(a: f32) -> Color32 {
    Color32::from_black_alpha((clamp01(a) * 255.0) as u8)
}

/// Scales `c`'s opacity by `a` (`0.0..=1.0`), preserving premultiplied channels.
#[inline]
pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(clamp01(a))
}

/// Interpolates between `a` and `b` in premultiplied `Color32` space so translucent and opaque
/// colors blend without dark fringes.
#[inline]
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = clamp01(t);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Composites premultiplied `fg` over an opaque `bg`.
#[inline]
pub fn over(fg: Color32, bg: Color32) -> Color32 {
    let k = 1.0 - fg.a() as f32 / 255.0;
    let c = |f: u8, b: u8| (f as f32 + b as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(c(fg.r(), bg.r()), c(fg.g(), bg.g()), c(fg.b(), bg.b()))
}

/// WCAG 2.1 relative luminance (`0.0..=1.0`) for an sRGB color.
pub fn relative_luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG 2.1 contrast ratio (`1.0..=21.0`) between two opaque colors.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// High-contrast foreground (`#0f0f0f` or white) with better WCAG contrast over `fill`.
pub fn on_fill(fill: Color32) -> Color32 {
    let dark = Color32::from_gray(15);
    if contrast_ratio(dark, fill) > contrast_ratio(Color32::WHITE, fill) {
        dark
    } else {
        Color32::WHITE
    }
}

/// Darkens `c` by mixing in only enough black to achieve at least `ratio` WCAG contrast against `bg`.
///
/// If `c` already meets `ratio`, it is returned unchanged.
pub fn deepen(c: Color32, bg: Color32, ratio: f32) -> Color32 {
    if !ratio.is_finite() || contrast_ratio(c, bg) >= ratio {
        return c;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..8 {
        let mid = (lo + hi) / 2.0;
        if contrast_ratio(lerp_color(c, Color32::BLACK, mid), bg) >= ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lerp_color(c, Color32::BLACK, hi)
}

/// Decodes UTF-8 or UTF-16 (LE/BE BOM) text bytes, such as files written by PowerShell `>`.
pub fn decode_text(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xfe, 0xff, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Parses a `#rrggbb` or `rrggbb` color token, stripping surrounding whitespace and UTF-8/UTF-16 BOMs.
pub fn parse_accent(s: &str) -> Option<Color32> {
    let trimmed = s
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .trim_start_matches('#');
    presets::hex(&format!("#{trimmed}"))
}

/// Parses a single accent color from raw UTF-8 / UTF-16 file bytes.
pub fn parse_accent_bytes(bytes: &[u8]) -> Option<Color32> {
    parse_accent(&decode_text(bytes))
}

/// External palette overrides parsed from a `theme.conf` key-value file (compatible with `wallust` / `pywal`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FileTheme {
    pub accent: Option<Color32>,
    pub background: Option<Color32>,
    pub surface: Option<Color32>,
    pub menu: Option<Color32>,
    pub text: Option<Color32>,
    pub text_dim: Option<Color32>,
    pub text_faint: Option<Color32>,
}

impl FileTheme {
    /// Parses `name = #rrggbb` / `name: #rrggbb` pairs from text, ignoring `#`, `//`, and `;` comments.
    pub fn parse(s: &str) -> Self {
        let mut t = Self::default();
        for line in s
            .lines()
            .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}'))
        {
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with("//")
                || line.starts_with(';')
            {
                continue;
            }
            let Some((name, value)) = line.split_once(['=', ':']) else {
                continue;
            };
            let Some(c) = parse_accent(value.trim().trim_matches(['"', '\'', ',', ';'])) else {
                continue;
            };
            let key = name
                .trim()
                .trim_matches(['"', '\''])
                .to_ascii_lowercase()
                .replace('_', "-");
            let slot = match key.as_str() {
                "accent" => &mut t.accent,
                "background" | "bg" => &mut t.background,
                "surface" => &mut t.surface,
                "menu" => &mut t.menu,
                "text" | "foreground" | "fg" => &mut t.text,
                "text-dim" | "aux-foreground" | "secondary" => &mut t.text_dim,
                "text-faint" | "faint" => &mut t.text_faint,
                _ => continue,
            };
            *slot = Some(c);
        }
        t
    }

    /// Parses a `FileTheme` from raw file bytes, handling UTF-8 and UTF-16 BOM encodings.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::parse(&decode_text(bytes))
    }

    /// Reads and parses a `FileTheme` from disk.
    pub fn from_path(path: &std::path::Path) -> std::io::Result<Self> {
        std::fs::read(path).map(|b| Self::from_bytes(&b))
    }

    /// Derives omitted surface, menu, and secondary text shades from `background` and `text`.
    pub fn filled(mut self) -> Self {
        if let Some(bg) = self.background {
            let ink = self
                .text
                .unwrap_or(if luma(bg) > 140.0 { TEXT_LIGHT } else { TEXT });
            self.text = Some(ink);
            self.surface = self.surface.or(Some(lerp_color(bg, ink, 0.06)));
            self.menu = self.menu.or(Some(lerp_color(bg, ink, 0.11)));
            self.text_dim = self.text_dim.or(Some(lerp_color(ink, bg, 0.28)));
            self.text_faint = self.text_faint.or(Some(lerp_color(ink, bg, 0.5)));
        } else if let Some(ink) = self.text {
            let bg = if luma(ink) > 140.0 { BG } else { BG_LIGHT };
            self.text_dim = self.text_dim.or(Some(lerp_color(ink, bg, 0.28)));
            self.text_faint = self.text_faint.or(Some(lerp_color(ink, bg, 0.5)));
        }
        self
    }

    /// Whether `background` is a light surface (`None` when no background is specified).
    pub fn light(&self) -> Option<bool> {
        self.background.map(|bg| luma(bg) > 140.0)
    }

    /// Effective mode (`true` = light, `false` = dark) inferred from `background`, or from `text` when `background` is omitted.
    pub fn mode(&self) -> Option<bool> {
        self.light().or(self.text.map(|t| luma(t) <= 140.0))
    }

    /// Starter `theme.conf` content using the active accent and default dark text palette.
    pub fn template(accent: Color32) -> String {
        let hex = |c: Color32| egui::ecolor::HexColor::Hex6(c).to_string();
        format!(
            "# rusty-ui colors. One \"name = #rrggbb\" entry per line.\n\
             # Lines starting with # are ignored. Remove the # to enable an override.\n\
             \n\
             accent = {}\n\
             \n\
             text = {}\n\
             text-dim = {}\n\
             text-faint = {}\n\
             \n\
             # Uncomment background to use a flat canvas color.\n\
             # Surfaces are dialogs and cards; menus are popups and context menus.\n\
             # background = {}\n\
             # surface = {}\n\
             # menu = {}\n",
            hex(accent),
            hex(TEXT),
            hex(TEXT_DIM),
            hex(TEXT_FAINT),
            hex(BG),
            hex(Color32::from_rgb(28, 24, 32)),
            hex(Color32::from_rgb(38, 34, 42)),
        )
    }
}

#[inline]
fn glass_at(light: bool, a: f32) -> Color32 {
    let alpha = (clamp01(a) * 255.0) as u8;
    if light {
        Color32::from_black_alpha(alpha)
    } else {
        Color32::from_white_alpha(alpha)
    }
}

/// Resolved semantic color tokens for a frame or local UI scope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub light: bool,
    pub glass_scale: f32,
    pub bg: Color32,
    pub surface_fill: Color32,
    pub menu_fill: Color32,
    pub menu_fill_solid: Color32,
    pub dialog_fill: Color32,
    pub toast_fill: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub on_text: Color32,
    pub accent: Color32,
}

impl Tokens {
    /// Computes semantic tokens from a [`Preset`], mode (`light`), `accent`, optional [`FileTheme`],
    /// and whether GPU frosted glass blur is active (`frosted`).
    pub fn resolve(
        preset: &Preset,
        light: bool,
        accent: Color32,
        file_theme: Option<&FileTheme>,
        frosted: bool,
    ) -> Self {
        let filled = file_theme.copied().map(FileTheme::filled);
        // A file theme's surface/text colors apply only to the mode they were designed for, so
        // local dark scopes over a light file theme still get readable dark tokens.
        let active_file = filled.filter(|ft| match ft.mode() {
            None => true,
            Some(ft_light) => ft_light == light,
        });

        let glass_scale = if preset.chrome.glass.is_finite() {
            preset.chrome.glass.clamp(0.0, 2.5)
        } else {
            1.0
        };

        let bg = active_file
            .and_then(|ft| ft.background)
            .unwrap_or(if light { BG_LIGHT } else { BG });

        let surface_fill = active_file.and_then(|ft| ft.surface).unwrap_or(if light {
            Color32::from_rgb(252, 251, 253)
        } else {
            Color32::from_rgb(28, 24, 32)
        });

        let text = if let Some(c) = active_file.and_then(|ft| ft.text) {
            c
        } else if light {
            TEXT_LIGHT
        } else {
            presets::hex(&preset.app.text_color).unwrap_or(TEXT)
        };

        let text_dim = if let Some(c) = active_file.and_then(|ft| ft.text_dim) {
            c
        } else if light {
            TEXT_DIM_LIGHT
        } else {
            presets::hex(&preset.app.text_dim).unwrap_or(TEXT_DIM)
        };

        let text_faint = active_file
            .and_then(|ft| ft.text_faint)
            .unwrap_or(if light { TEXT_FAINT_LIGHT } else { TEXT_FAINT });

        let on_text = match active_file.and_then(|ft| ft.text) {
            Some(t) => {
                if luma(t) > 140.0 {
                    Color32::from_gray(15)
                } else {
                    Color32::WHITE
                }
            }
            None if light => Color32::WHITE,
            None => Color32::from_gray(15),
        };

        let look = &preset.app;
        let default_menu_dark = Color32::from_rgb(38, 34, 42);

        let menu_fill = if let Some(c) = active_file.and_then(|ft| ft.menu) {
            c
        } else if light {
            Color32::WHITE
        } else {
            let frosted_menu = look.glass.menu.is_some() && frosted;
            let alpha = if frosted_menu {
                look.menu_look.alpha
            } else {
                look.menu_look.alpha.max(MIN_UNFROSTED_ALPHA)
            };
            let color = presets::hex(&look.menu_color)
                .filter(|c| {
                    alpha >= look.menu_look.alpha.max(0.6)
                        || c.r() as u32 + c.g() as u32 + c.b() as u32 <= 380
                })
                .unwrap_or(default_menu_dark);
            with_alpha(color, alpha)
        };

        let menu_fill_solid = if let Some(c) = active_file.and_then(|ft| ft.menu) {
            c
        } else if light {
            Color32::WHITE
        } else {
            let color = presets::hex(&look.menu_color).unwrap_or(default_menu_dark);
            with_alpha(color, look.menu_look.alpha.max(MIN_UNFROSTED_ALPHA))
        };

        let dialog_fill = if let Some(c) = active_file.and_then(|ft| ft.surface) {
            c
        } else if light {
            surface_fill
        } else {
            let wanted = look.menu_look.dialog_alpha.unwrap_or(look.menu_look.alpha);
            let alpha = if look.glass.dialog.is_some() && frosted {
                wanted
            } else {
                wanted.max(MIN_UNFROSTED_ALPHA)
            };
            let base = presets::hex(&look.menu_color).unwrap_or(Color32::from_gray(28));
            with_alpha(base, alpha)
        };

        let tl = &look.toast_look;
        let frosted_toast = look.glass.toast.is_some() && frosted;
        let toast_fill = match presets::hex(&tl.color).filter(|_| !light) {
            Some(c)
                if !frosted_toast
                    && tl.alpha < 0.6
                    && tl.text_color.is_empty()
                    && c.r() as u32 + c.g() as u32 + c.b() as u32 > 380 =>
            {
                menu_fill_solid
            }
            Some(c) => with_alpha(
                c,
                if frosted_toast {
                    tl.alpha
                } else {
                    tl.alpha.max(MIN_UNFROSTED_ALPHA)
                },
            ),
            None if frosted_toast => menu_fill,
            None => menu_fill_solid,
        };

        let accent = if light {
            deepen(accent, bg, 3.0)
        } else {
            accent
        };

        Self {
            light,
            glass_scale,
            bg,
            surface_fill,
            menu_fill,
            menu_fill_solid,
            dialog_fill,
            toast_fill,
            text,
            text_dim,
            text_faint,
            on_text,
            accent,
        }
    }

    /// Interactive translucent fill (white in dark mode, black in light mode) at opacity `a`,
    /// scaled up by `preset.chrome.glass` when `> 1.0` so controls never vanish on low-glass themes.
    #[inline]
    pub fn glass(&self, a: f32) -> Color32 {
        glass_at(self.light, a * self.glass_scale.max(1.0))
    }

    /// Decorative translucent fill (panels, dividers, placeholders) scaled by `preset.chrome.glass`.
    #[inline]
    pub fn glass_panel(&self, a: f32) -> Color32 {
        glass_at(self.light, a * self.glass_scale)
    }

    /// Surface overlay tint (black shade in dark mode, translucent white lift in light mode).
    #[inline]
    pub fn panel(&self, a: f32) -> Color32 {
        if self.light {
            Color32::from_white_alpha((clamp01(a) * 255.0) as u8)
        } else {
            shade(a)
        }
    }

    /// High-contrast foreground (`#0f0f0f` or white) over `fill`.
    #[inline]
    pub fn on_fill(&self, fill: Color32) -> Color32 {
        on_fill(fill)
    }

    /// Accent color guaranteed to achieve `>= 3.0:1` WCAG contrast against `self.bg` on light surfaces.
    #[inline]
    pub fn readable_accent(&self) -> Color32 {
        if self.light {
            deepen(self.accent, self.bg, 3.0)
        } else {
            self.accent
        }
    }
}

/// Reads the operating system's accent color in the shade appropriate for `light` surfaces when supported.
pub fn system_accent(light: bool) -> Option<Color32> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    type Shades = Option<[Color32; 2]>;
    static ACCENT: Mutex<Option<(Instant, Shades)>> = Mutex::new(None);
    let mut cached = ACCENT.lock().unwrap_or_else(|e| e.into_inner());
    let shades = match *cached {
        Some((at, c)) if at.elapsed() < Duration::from_secs(2) => c,
        _ => {
            let c = read_system_accent();
            *cached = Some((Instant::now(), c));
            c
        }
    };
    shades.map(|[dark_shade, light_shade]| if light { light_shade } else { dark_shade })
}

#[cfg(all(windows, feature = "os-backdrop"))]
fn read_system_accent() -> Option<[Color32; 2]> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RegGetValueW,
    };
    use windows::core::w;
    // SAFETY: out-buffers match the exact byte lengths passed in `size`, and registry paths are static wide strings.
    unsafe {
        let mut palette = [0u8; 32];
        let mut size = palette.len() as u32;
        let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
        if RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            w!("AccentPalette"),
            RRF_RT_REG_BINARY,
            None,
            Some(palette.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .is_ok()
            && size >= 20
        {
            return Some([
                Color32::from_rgb(palette[4], palette[5], palette[6]),
                Color32::from_rgb(palette[16], palette[17], palette[18]),
            ]);
        }
        let mut abgr = 0u32;
        let mut size = 4u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut abgr as *mut u32 as *mut _),
            Some(&mut size),
        )
        .is_ok()
        .then(|| {
            [Color32::from_rgb(abgr as u8, (abgr >> 8) as u8, (abgr >> 16) as u8); 2]
        })
    }
}

#[cfg(not(all(windows, feature = "os-backdrop")))]
fn read_system_accent() -> Option<[Color32; 2]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_files_parse_aliases_bom_and_derive_missing_shades() {
        let rgb = |v: u32| Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
        let t = FileTheme::parse(
            "# from wallust\n\
             accent = #e0af68\n\
             background: \"#1a1b26\"\n\
             foreground = c0caf5\n\
             aux_foreground = #a9b1d6\n\
             nonsense = #ffffff\n\
             text-faint = nope\n\
             #565f89\n",
        );
        assert_eq!(
            (t.accent, t.background, t.text, t.text_dim),
            (rgb(0xe0af68), rgb(0x1a1b26), rgb(0xc0caf5), rgb(0xa9b1d6))
        );
        assert_eq!((t.text_faint, t.surface, t.menu), (None, None, None));
        assert_eq!(t.light(), Some(false));

        let f = t.filled();
        assert!(f.surface.is_some() && f.menu.is_some() && f.text_faint.is_some());
        assert_eq!(f.text_dim, rgb(0xa9b1d6));

        let l = FileTheme::parse("background = #fafafa").filled();
        assert_eq!((l.light(), l.text), (Some(true), Some(TEXT_LIGHT)));

        let ink = FileTheme::parse("text = #f2f0f5");
        assert_eq!((ink.light(), ink.mode()), (None, Some(false)));

        let start = FileTheme::parse(&FileTheme::template(Color32::from_rgb(0xe0, 0xaf, 0x68)));
        assert_eq!(
            start,
            FileTheme {
                accent: rgb(0xe0af68),
                text: Some(TEXT),
                text_dim: Some(TEXT_DIM),
                text_faint: Some(TEXT_FAINT),
                ..Default::default()
            }
        );

        assert_eq!(
            FileTheme::parse("accent=#ff00aa").filled(),
            FileTheme {
                accent: rgb(0xff00aa),
                ..Default::default()
            }
        );
        assert_eq!(FileTheme::parse(""), FileTheme::default());
    }

    #[test]
    fn accent_files_decode_utf8_and_utf16_boms() {
        let pink = Some(Color32::from_rgb(0xff, 0x00, 0xaa));
        assert_eq!(parse_accent("#ff00aa\n"), pink);
        assert_eq!(parse_accent("  ff00aa "), pink);
        assert_eq!(parse_accent_bytes(b"\xef\xbb\xbf#ff00aa\r\n"), pink);
        let utf16_le: Vec<u8> = [0xfeffu16]
            .into_iter()
            .chain("#ff00aa\r\n".encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(parse_accent_bytes(&utf16_le), pink);
        let utf16_be: Vec<u8> = [0xfeffu16]
            .into_iter()
            .chain("#ff00aa\r\n".encode_utf16())
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(parse_accent_bytes(&utf16_be), pink);
        assert_eq!(parse_accent("#ff00"), None);
        assert_eq!(parse_accent("not a color"), None);
    }

    #[test]
    fn on_fill_and_deepen_enforce_wcag_contrast() {
        let dark = Color32::from_gray(15);
        assert_eq!(on_fill(Color32::from_rgb(0xff, 0xb0, 0x00)), dark);
        assert_eq!(on_fill(Color32::from_rgb(0x1d, 0xb9, 0x54)), dark);
        assert_eq!(on_fill(Color32::from_rgb(0x20, 0x20, 0x60)), Color32::WHITE);

        let cyan = Color32::from_rgb(0x67, 0xd9, 0xff);
        let deep = deepen(cyan, BG_LIGHT, 3.0);
        assert!(contrast_ratio(deep, BG_LIGHT) >= 3.0);
        assert!(contrast_ratio(deep, BG_LIGHT) < 3.3);
        let navy = Color32::from_rgb(0x20, 0x20, 0x60);
        assert_eq!(deepen(navy, BG_LIGHT, 3.0), navy);
    }

    #[test]
    fn non_finite_alphas_never_panic() {
        let c = Color32::from_rgb(100, 150, 200);
        assert_eq!(with_alpha(c, f32::NAN).a(), 0);
        assert_eq!(shade(f32::NAN).a(), 0);
        assert_eq!(lerp_color(c, Color32::WHITE, f32::NAN), c);
    }

    #[test]
    fn tokens_resolve_deepens_pale_accent_in_light_mode_only() {
        let preset = presets::get_builtin(presets::DEFAULT_ID);
        let pale = Color32::from_rgb(0xff, 0xff, 0x99);
        let light_tok = Tokens::resolve(&preset, true, pale, None, false);
        assert!(contrast_ratio(light_tok.accent, light_tok.bg) >= 3.0);
        let dark_tok = Tokens::resolve(&preset, false, pale, None, false);
        assert_eq!(dark_tok.accent, pale);
    }
}
