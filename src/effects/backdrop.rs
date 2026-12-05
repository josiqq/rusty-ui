// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).
// Portions adapted from Kawarp (MIT © 2026 Better Lyrics):
// The domain-warped simplex-noise backdrop shader (`VERTEX`/`FRAGMENT`/`WGSL`) and
// dark-area accent tinting pipeline are adapted from Kawarp (MIT License, Copyright (c)
// 2026 Better Lyrics, used by better-lyrics-shaders).

//! Artwork palette extraction, CPU box-blur softening, `Kawarp` animated backdrop shader,
//! and OS window backdrop materials (`WindowBackdrop`).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Color32, ColorImage, Context, Id, Painter, Rect, TextureHandle, TextureOptions, pos2};

use super::gradients::is_valid_rect;
use crate::theme::colors::DEFAULT_ACCENT;

/// Side length (`64×64`) of processed [`Art`] RGBA backdrop textures.
pub const ART_SIZE: u32 = 64;
/// Alias for [`ART_SIZE`].
pub const SIZE: u32 = ART_SIZE;

const TINT: f32 = 0.45;
const TINT_LUMA: f32 = 110.0;
const VIVID_SCORE: f32 = 0.05;
const VIVID_SHARE: f32 = 0.015;
const HUE_BINS: usize = 12;
const ACCENT_LUMA: f32 = 90.0;
const GREYSCALE: f32 = 0.05;

const READABLE_KNEE: f32 = 0.2;
const READABLE_CAP: f32 = 0.3;

/// Processed `64×64` backdrop texture, extracted UI accent color, and perceived brightness (`0.0..=1.0`).
#[derive(Clone, Debug, PartialEq)]
pub struct Art {
    /// `64×64` RGBA pixels, dark-tinted toward the sleeve's hue and box-blurred.
    pub rgba: Vec<u8>,
    /// Dominant vivid color lifted for dark UI readability (or neutral grey for greyscale images).
    pub accent: Color32,
    /// Mean perceived brightness (`0.0..=1.0`) prior to backdrop dimming.
    pub brightness: f32,
}

impl Art {
    /// Extracts an [`Art`] palette and `64×64` blurred backdrop from an in-memory [`ColorImage`].
    ///
    /// Returns `None` if `image` has zero width or height or fewer pixels than `size[0] * size[1]`.
    pub fn from_color_image(image: &ColorImage) -> Option<Self> {
        let [w, h] = image.size;
        if w == 0 || h == 0 || image.pixels.len() < w.checked_mul(h)? {
            return None;
        }
        let (cx, cy, cw, ch) = square_crop_px(w as u32, h as u32).map_or(
            (0usize, 0usize, w, h),
            |(x, y, side)| (x as usize, y as usize, side as usize, side as usize),
        );
        let n = ART_SIZE as usize;
        let mut small = Vec::with_capacity(n * n);
        for sy in 0..n {
            let y0 = cy + sy * ch / n;
            let y1 = (cy + (sy + 1) * ch / n).max(y0 + 1).min(h);
            for sx in 0..n {
                let x0 = cx + sx * cw / n;
                let x1 = (cx + (sx + 1) * cw / n).max(x0 + 1).min(w);
                let mut acc = [0u32; 3];
                let mut count = 0u32;
                for y in y0..y1 {
                    let row = y * w;
                    for x in x0..x1 {
                        let [r, g, b, a] = image.pixels[row + x].to_srgba_unmultiplied();
                        let alpha = a as u32;
                        acc[0] += r as u32 * alpha / 255;
                        acc[1] += g as u32 * alpha / 255;
                        acc[2] += b as u32 * alpha / 255;
                        count += 1;
                    }
                }
                let count = count.max(1);
                small.push([
                    (acc[0] / count) as u8,
                    (acc[1] / count) as u8,
                    (acc[2] / count) as u8,
                ]);
            }
        }
        Some(process_small_rgb(&small))
    }

    /// Decodes encoded image bytes (PNG, JPEG, or WebP) and extracts an [`Art`] backdrop and accent.
    #[cfg(feature = "art-palette")]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?.to_rgb8();
        let (w, h) = img.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let (x, y, cw, ch) =
            square_crop_px(w, h).map_or((0, 0, w, h), |(x, y, side)| (x, y, side, side));
        let view = image::imageops::crop_imm(&img, x, y, cw, ch);
        let resized = image::imageops::resize(
            &*view,
            ART_SIZE,
            ART_SIZE,
            image::imageops::FilterType::Triangle,
        );
        let small: Vec<[u8; 3]> = resized.pixels().map(|p| p.0).collect();
        Some(process_small_rgb(&small))
    }

    /// Returns a softened copy of `image` blurred with two separable box-blur passes of `radius` pixels.
    ///
    /// Returns `image.clone()` unchanged when `radius == 0` or when `image` has zero area.
    pub fn soften(image: &ColorImage, radius: usize) -> ColorImage {
        let [w, h] = image.size;
        let len = w.saturating_mul(h);
        if w == 0 || h == 0 || len == 0 || image.pixels.len() < len {
            return ColorImage::default();
        }
        if radius == 0 {
            return image.clone();
        }
        let r = radius.min(w.max(h));
        let mut buf: Vec<[f32; 4]> = image.pixels[..len]
            .iter()
            .map(|c| {
                let [r, g, b, a] = c.to_array();
                [r as f32, g as f32, b as f32, a as f32]
            })
            .collect();
        for _ in 0..2 {
            buf = box_blur_rgba(&buf, w, h, r);
        }
        let pixels = buf
            .into_iter()
            .map(|p| {
                Color32::from_rgba_premultiplied(
                    p[0].round().clamp(0.0, 255.0) as u8,
                    p[1].round().clamp(0.0, 255.0) as u8,
                    p[2].round().clamp(0.0, 255.0) as u8,
                    p[3].round().clamp(0.0, 255.0) as u8,
                )
            })
            .collect();
        ColorImage::new([w, h], pixels)
    }

    /// Applies `passes` additional radius-3 box-blur passes to this `64×64` backdrop texture in place.
    pub fn blur_more(&mut self, passes: u32) {
        if passes == 0 || self.rgba.len() < (ART_SIZE * ART_SIZE * 4) as usize {
            return;
        }
        let n = ART_SIZE as usize;
        let mut px: Vec<[f32; 3]> = self
            .rgba
            .chunks_exact(4)
            .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
            .collect();
        for _ in 0..passes.min(6) {
            px = box_blur_rgb(&px, n, 3);
        }
        self.rgba = px
            .into_iter()
            .flat_map(|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255])
            .collect();
    }

    /// Neutral procedural idle backdrop used before any artwork has been loaded.
    pub fn idle() -> Self {
        let n = ART_SIZE as usize;
        let mut rgba = Vec::with_capacity(n * n * 4);
        for y in 0..n {
            for x in 0..n {
                let (fx, fy) = (x as f32 / n as f32, y as f32 / n as f32);
                let r = 40.0 + 70.0 * (1.0 - fy) * fx;
                let g = 18.0 + 10.0 * fy;
                let b = 46.0 + 60.0 * fy * (1.0 - fx);
                rgba.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
            }
        }
        Self {
            rgba,
            accent: DEFAULT_ACCENT,
            brightness: 0.0,
        }
    }
}

/// Computes the middle-square crop `(x, y, side)` for wide (`16:9` or `4:3` letterboxed) thumbnails.
fn square_crop_px(w: u32, h: u32) -> Option<(u32, u32, u32)> {
    let ratio = if h > 0 { w as f32 / h as f32 } else { 1.0 };
    let side = if ratio > 1.6 {
        h
    } else if ratio > 1.2 {
        (h as f32 * 0.75) as u32
    } else {
        return None;
    };
    let side = side.max(1).min(w).min(h);
    Some(((w - side) / 2, (h - side) / 2, side))
}

struct Look {
    accent: Color32,
    colour: f32,
}

fn process_small_rgb(small: &[[u8; 3]]) -> Art {
    let look = analyse(small);
    let px: Vec<[f32; 3]> = small
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    build_backdrop(px, &look)
}

fn build_backdrop(mut px: Vec<[f32; 3]>, look: &Look) -> Art {
    let brightness = px
        .iter()
        .map(|p| (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) / 255.0)
        .sum::<f32>()
        / px.len().max(1) as f32;

    let mut tint = [
        look.accent.r() as f32,
        look.accent.g() as f32,
        look.accent.b() as f32,
    ];
    let tint_luma = 0.299 * tint[0] + 0.587 * tint[1] + 0.114 * tint[2];
    if tint_luma > TINT_LUMA {
        let k = TINT_LUMA / tint_luma;
        for c in &mut tint {
            *c *= k;
        }
    }
    for p in &mut px {
        let luma = (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) / 255.0;
        let dark = 1.0 - smoothstep(0.0, 0.5, luma);
        let pull = dark * TINT * look.colour;
        for c in 0..3 {
            p[c] += (tint[c] - p[c]) * pull;
        }
    }
    for _ in 0..3 {
        px = box_blur_rgb(&px, ART_SIZE as usize, 6);
    }
    let rgba = px
        .into_iter()
        .flat_map(|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255])
        .collect();
    Art {
        rgba,
        accent: readable_accent_lift(look.accent),
        brightness,
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn box_blur_rgb(src: &[[f32; 3]], n: usize, r: usize) -> Vec<[f32; 3]> {
    let pass = |src: &[[f32; 3]], horizontal: bool| -> Vec<[f32; 3]> {
        let mut out = vec![[0.0; 3]; src.len()];
        let d = (2 * r + 1) as f32;
        for y in 0..n {
            for x in 0..n {
                let mut acc = [0.0; 3];
                for k in 0..=2 * r {
                    let o = k as isize - r as isize;
                    let (sx, sy) = if horizontal {
                        ((x as isize + o).clamp(0, n as isize - 1) as usize, y)
                    } else {
                        (x, (y as isize + o).clamp(0, n as isize - 1) as usize)
                    };
                    let p = src[sy * n + sx];
                    for c in 0..3 {
                        acc[c] += p[c];
                    }
                }
                out[y * n + x] = [acc[0] / d, acc[1] / d, acc[2] / d];
            }
        }
        out
    };
    pass(&pass(src, true), false)
}

fn box_blur_rgba(src: &[[f32; 4]], w: usize, h: usize, r: usize) -> Vec<[f32; 4]> {
    let inv = 1.0 / (2 * r + 1) as f32;
    let mut horiz = vec![[0.0; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0; 4];
            for k in 0..=2 * r {
                let sx = (x as isize + k as isize - r as isize).clamp(0, w as isize - 1) as usize;
                let p = src[row + sx];
                for c in 0..4 {
                    acc[c] += p[c];
                }
            }
            horiz[row + x] = acc.map(|v| v * inv);
        }
    }
    let mut out = vec![[0.0; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0; 4];
            for k in 0..=2 * r {
                let sy = (y as isize + k as isize - r as isize).clamp(0, h as isize - 1) as usize;
                let p = horiz[sy * w + x];
                for c in 0..4 {
                    acc[c] += p[c];
                }
            }
            out[y * w + x] = acc.map(|v| v * inv);
        }
    }
    out
}

fn analyse(pixels: &[[u8; 3]]) -> Look {
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    let (mut chroma, mut bins, mut bucket_n) = (0.0f32, [[0.0f32; 5]; HUE_BINS], 0.0f32);
    for p in pixels {
        let rgb = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        for c in 0..3 {
            sum[c] += rgb[c];
        }
        n += 1.0;
        let (max, min) = (
            rgb[0].max(rgb[1]).max(rgb[2]),
            rgb[0].min(rgb[1]).min(rgb[2]),
        );
        chroma += max - min;
        if max <= 0.45 {
            continue;
        }
        let sat = (max - min) / max;
        let score = sat * sat * (1.0 - (max - 0.75).abs()) * smoothstep(0.45, 0.6, max);
        if score > VIVID_SCORE {
            let bin = &mut bins[hue_bin(rgb, max, min)];
            for c in 0..3 {
                bin[c] += rgb[c] * score;
            }
            bin[3] += score;
            bin[4] += 1.0;
            bucket_n += 1.0;
        }
    }
    let n = n.max(1.0);
    let mean = [sum[0] / n, sum[1] / n, sum[2] / n];
    let raw = (chroma / n + bucket_n / n * 0.35).clamp(0.0, 1.0);
    let colour = smoothstep(GREYSCALE, 0.26, raw);
    let luma = 0.299 * mean[0] + 0.587 * mean[1] + 0.114 * mean[2];
    let neutral = if luma > 0.6 { 140.0 } else { 210.0 };

    let group = |i: usize| {
        let mut g = [0.0f32; 5];
        for d in [HUE_BINS - 1, 0, 1] {
            let bin = bins[(i + d) % HUE_BINS];
            for c in 0..5 {
                g[c] += bin[c];
            }
        }
        g
    };
    let centered = |&i: &usize| bins[i][3] * 4.0 >= group(i)[3];
    let vivid = (0..HUE_BINS)
        .filter(centered)
        .map(group)
        .filter(|g| g[4] / n >= VIVID_SHARE)
        .max_by(|a, b| a[3].total_cmp(&b[3]));

    let accent = if let Some(v) = vivid {
        lift(
            [
                v[0] / v[3] * 255.0,
                v[1] / v[3] * 255.0,
                v[2] / v[3] * 255.0,
            ],
            3.5,
        )
    } else if colour <= 0.0 {
        Color32::from_gray(neutral as u8)
    } else {
        let mut c = lift([mean[0] * 255.0, mean[1] * 255.0, mean[2] * 255.0], 3.0);
        let keep = (colour * 2.0).min(1.0);
        if keep < 1.0 {
            let fade = |v: u8| (neutral + (f32::from(v) - neutral) * keep) as u8;
            c = Color32::from_rgb(fade(c.r()), fade(c.g()), fade(c.b()));
        }
        c
    };
    Look { accent, colour }
}

fn hue_bin(rgb: [f32; 3], max: f32, min: f32) -> usize {
    let d = max - min;
    let h = if max == rgb[0] {
        ((rgb[1] - rgb[2]) / d).rem_euclid(6.0)
    } else if max == rgb[1] {
        (rgb[2] - rgb[0]) / d + 2.0
    } else {
        (rgb[0] - rgb[1]) / d + 4.0
    };
    ((h / 6.0 * HUE_BINS as f32) as usize).min(HUE_BINS - 1)
}

fn lift(c: [f32; 3], gain_cap: f32) -> Color32 {
    let max = c[0].max(c[1]).max(c[2]).max(1.0);
    let k = (220.0 / max).clamp(1.0, gain_cap);
    Color32::from_rgb(
        (c[0] * k).min(255.0) as u8,
        (c[1] * k).min(255.0) as u8,
        (c[2] * k).min(255.0) as u8,
    )
}

fn readable_accent_lift(c: Color32) -> Color32 {
    let ch = [c.r(), c.g(), c.b()].map(f32::from);
    let l = 0.299 * ch[0] + 0.587 * ch[1] + 0.114 * ch[2];
    let t = ((ACCENT_LUMA - l) / (255.0 - l)).clamp(0.0, 1.0);
    let ch = ch.map(|v| (v + (255.0 - v) * t) as u8);
    Color32::from_rgb(ch[0], ch[1], ch[2])
}

/// Computes an exponential dimming multiplier (`0.0..=1.0`) for bright cover backdrops so light text stays legible.
///
/// Brightness values at or below `0.2` (or non-finite inputs) return `1.0` unchanged; brighter values ease
/// asymptotically below `0.3`.
pub fn readable_dim(shown: f32) -> f32 {
    if !shown.is_finite() || shown <= READABLE_KNEE {
        return 1.0;
    }
    let room = READABLE_CAP - READABLE_KNEE;
    let eased = READABLE_KNEE + room * (1.0 - (-(shown - READABLE_KNEE) / room).exp());
    eased / shown
}

// ------------------------------------------------------------------ preset page background

/// Paints the active preset's page background into `rect`.
///
/// Like ytm-rs, browse pages follow `preset.app.page_bg`: `Same` reuses `background.mode`,
/// `Static` shows the blurred cover without motion, `Accent` fades the accent into
/// `tokens.bg`, and `Solid` is a flat `tokens.bg` fill. Cover modes draw `kawarp` (when given)
/// dimmed by `page_dim` and darkened by `scrim`; without `kawarp` they fall back to the flat
/// fill. In light appearance a translucent wash keeps dark text readable over the artwork.
pub fn paint_page_background(ui: &egui::Ui, rect: Rect, kawarp: Option<&KawarpBackground>) {
    use crate::theme::ThemeUiExt;
    use crate::theme::colors::{lerp_color, with_alpha};
    use crate::theme::presets::{BgMode, PageBg};

    if !is_valid_rect(rect) {
        return;
    }
    let preset = ui.preset();
    let tokens = ui.tokens();
    let bg = &preset.background;
    let mode = match preset.app.page_bg {
        PageBg::Same => bg.mode,
        PageBg::Static => BgMode::CoverStatic,
        PageBg::Accent => BgMode::AccentGradient,
        PageBg::Solid => BgMode::Solid,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, tokens.bg);

    match (mode, kawarp) {
        (BgMode::Kawarp | BgMode::CoverStatic | BgMode::CoverFullbleed, Some(k)) => {
            let animated = mode == BgMode::Kawarp;
            k.paint(
                painter,
                rect,
                KawarpParams {
                    time: ui.input(|i| i.time) as f32 * bg.speed.max(0.0),
                    intensity: if animated { bg.intensity } else { 0.0 },
                    saturation: bg.saturation,
                    scale: bg.scale.max(1.0),
                    dim: bg.page_dim,
                    dither: bg.dither,
                    ..Default::default()
                },
            );
            if bg.scrim > 0.0 {
                painter.rect_filled(rect, 0.0, with_alpha(Color32::BLACK, bg.scrim.clamp(0.0, 1.0)));
            }
            if tokens.light {
                painter.rect_filled(rect, 0.0, with_alpha(tokens.bg, 0.78));
            }
            if animated {
                ui.ctx().request_repaint();
            }
        }
        (BgMode::AccentGradient, _) => {
            let top = lerp_color(tokens.bg, tokens.accent, if tokens.light { 0.10 } else { 0.16 });
            super::gradients::vgradient(painter, rect.with_max_y(rect.center().y), top, tokens.bg);
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ Kawarp animated backdrop

/// Per-frame parameters for [`KawarpBackground::paint`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KawarpParams {
    /// Animation clock in seconds.
    pub time: f32,
    /// Crossfade progress (`0.0..=1.0`) from the previous artwork slot to the current one.
    pub blend: f32,
    /// Simplex domain-warp amplitude (`0.0` renders a static blurred cover without noise cost).
    pub intensity: f32,
    /// Saturation multiplier (`1.0` = original, `0.0` = greyscale).
    pub saturation: f32,
    /// Brightness multiplier (`0.0..=1.0+`).
    pub dim: f32,
    /// Zoom factor (`>= 1.0` keeps warped UV edges inside the texture).
    pub scale: f32,
    /// Contrast multiplier around `0.5` (`1.0` = neutral).
    pub contrast: f32,
    /// Hash dithering amplitude against gradient banding.
    pub dither: f32,
    /// Rotation angle in radians.
    pub rotate: f32,
    /// Overall premultiplied opacity (`0.0..=1.0`).
    pub alpha: f32,
}

impl Default for KawarpParams {
    fn default() -> Self {
        Self {
            time: 0.0,
            blend: 1.0,
            intensity: 1.0,
            saturation: 1.35,
            dim: 0.5,
            scale: 1.2,
            contrast: 1.0,
            dither: 0.006,
            rotate: 0.0,
            alpha: 1.0,
        }
    }
}

impl KawarpParams {
    fn sanitized(self) -> Self {
        let fin = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        Self {
            time: fin(self.time, 0.0),
            blend: fin(self.blend, 1.0).clamp(0.0, 1.0),
            intensity: fin(self.intensity, 0.0).max(0.0),
            saturation: fin(self.saturation, 1.0).max(0.0),
            dim: fin(self.dim, 1.0).max(0.0),
            scale: fin(self.scale, 1.0).max(0.05),
            contrast: fin(self.contrast, 1.0).max(0.0),
            dither: fin(self.dither, 0.0).max(0.0),
            rotate: fin(self.rotate, 0.0),
            alpha: fin(self.alpha, 1.0).clamp(0.0, 1.0),
        }
    }
}

struct CpuSlots {
    slots: [Art; 2],
    cur: usize,
    revision: u64,
}

impl Default for CpuSlots {
    fn default() -> Self {
        let idle = Art::idle();
        Self {
            slots: [idle.clone(), idle],
            cur: 0,
            revision: 1,
        }
    }
}

#[derive(Clone)]
struct CachedCpuTex {
    key: (u64, u32, u32, u32, u32),
    tex: TextureHandle,
}

static NEXT_BG_ID: AtomicU64 = AtomicU64::new(1);

/// Animated `Kawarp` domain-warped backdrop renderer supporting OpenGL (`glow`), WebGPU (`wgpu`),
/// and a pure-`egui` `64×64` CPU-composited texture fallback.
#[derive(Clone)]
pub struct KawarpBackground {
    instance_id: u64,
    #[cfg(feature = "glow")]
    gl: Arc<Mutex<Option<KawarpGl>>>,
    #[cfg(feature = "wgpu")]
    wgpu_active: bool,
    #[cfg(any(feature = "glow", feature = "wgpu"))]
    pending: Arc<Mutex<Option<Art>>>,
    #[cfg(any(feature = "glow", feature = "wgpu"))]
    live: Arc<Mutex<Option<Art>>>,
    cpu: Arc<Mutex<CpuSlots>>,
}

impl Default for KawarpBackground {
    fn default() -> Self {
        Self::new_cpu()
    }
}

impl KawarpBackground {
    /// Creates a CPU-backed [`KawarpBackground`] suitable for `--no-default-features`, headless tests,
    /// or environments without a GPU shader context.
    pub fn new_cpu() -> Self {
        Self {
            instance_id: NEXT_BG_ID.fetch_add(1, Ordering::Relaxed),
            #[cfg(feature = "glow")]
            gl: Arc::new(Mutex::new(None)),
            #[cfg(feature = "wgpu")]
            wgpu_active: false,
            #[cfg(any(feature = "glow", feature = "wgpu"))]
            pending: Arc::new(Mutex::new(None)),
            #[cfg(any(feature = "glow", feature = "wgpu"))]
            live: Arc::new(Mutex::new(None)),
            cpu: Arc::new(Mutex::new(CpuSlots::default())),
        }
    }

    /// Compiles and initializes the OpenGL `Kawarp` shader pipeline on `gl`.
    #[cfg(feature = "glow")]
    pub fn new_glow(gl: &eframe::glow::Context) -> Result<Self, String> {
        let gl_state = make_kawarp_gl(gl)?;
        Ok(Self {
            instance_id: NEXT_BG_ID.fetch_add(1, Ordering::Relaxed),
            gl: Arc::new(Mutex::new(Some(gl_state))),
            #[cfg(feature = "wgpu")]
            wgpu_active: false,
            pending: Arc::new(Mutex::new(None)),
            live: Arc::new(Mutex::new(None)),
            cpu: Arc::new(Mutex::new(CpuSlots::default())),
        })
    }

    /// Alias for [`Self::new_glow`].
    #[cfg(feature = "glow")]
    pub fn new(gl: &eframe::glow::Context) -> Result<Self, String> {
        Self::new_glow(gl)
    }

    /// Compiles and registers the WebGPU `Kawarp` WGSL pipeline in `rs`.
    #[cfg(feature = "wgpu")]
    pub fn new_wgpu(rs: &eframe::egui_wgpu::RenderState) -> Self {
        let instance_id = NEXT_BG_ID.fetch_add(1, Ordering::Relaxed);
        install_kawarp_wgpu(rs, instance_id);
        Self {
            instance_id,
            #[cfg(feature = "glow")]
            gl: Arc::new(Mutex::new(None)),
            wgpu_active: true,
            pending: Arc::new(Mutex::new(None)),
            live: Arc::new(Mutex::new(None)),
            cpu: Arc::new(Mutex::new(CpuSlots::default())),
        }
    }

    /// Releases OpenGL resources owned by this background instance.
    #[cfg(feature = "glow")]
    pub fn destroy(&self, gl: &eframe::glow::Context) {
        if let Some(s) = self.gl.lock().unwrap_or_else(|e| e.into_inner()).take() {
            // SAFETY: `s` resources were created on `gl`.
            unsafe {
                use eframe::glow::HasContext;
                gl.delete_program(s.program);
                gl.delete_vertex_array(s.vao);
                for t in s.tex {
                    gl.delete_texture(t);
                }
            }
        }
    }

    #[cfg(any(feature = "glow", feature = "wgpu"))]
    fn has_gpu_backend(&self) -> bool {
        #[cfg(feature = "wgpu")]
        if self.wgpu_active {
            return true;
        }
        #[cfg(feature = "glow")]
        if self.gl.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            return true;
        }
        false
    }

    /// Queues new [`Art`] into the crossfade slot (animate `KawarpParams::blend` from `0.0` to `1.0`).
    pub fn set_art(&self, art: Art) {
        {
            let mut cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
            cpu.cur ^= 1;
            let cur = cpu.cur;
            cpu.slots[cur] = art.clone();
            cpu.revision = cpu.revision.wrapping_add(1);
        }
        #[cfg(any(feature = "glow", feature = "wgpu"))]
        if self.has_gpu_backend() {
            *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(art);
        }
    }

    /// Replaces the active [`Art`] slot immediately without crossfading (e.g. live video frames).
    pub fn set_live(&self, art: Art) {
        {
            let mut cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
            let cur = cpu.cur;
            cpu.slots[cur] = art.clone();
            cpu.revision = cpu.revision.wrapping_add(1);
        }
        #[cfg(any(feature = "glow", feature = "wgpu"))]
        if self.has_gpu_backend() {
            *self.live.lock().unwrap_or_else(|e| e.into_inner()) = Some(art);
        }
    }

    /// Returns the extracted UI accent color of the current [`Art`] slot.
    pub fn current_accent(&self) -> Color32 {
        let cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
        cpu.slots[cpu.cur].accent
    }

    /// Returns the perceived brightness (`0.0..=1.0`) of the current [`Art`] slot.
    pub fn current_brightness(&self) -> f32 {
        let cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
        cpu.slots[cpu.cur].brightness
    }

    /// Paints the `Kawarp` backdrop over `rect` using the active GPU shader or CPU texture fallback.
    pub fn paint(&self, painter: &Painter, rect: Rect, params: KawarpParams) {
        if !is_valid_rect(rect) {
            return;
        }
        let p = params.sanitized();
        if p.alpha <= 0.0 {
            return;
        }

        #[cfg(feature = "wgpu")]
        if self.wgpu_active {
            painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
                rect,
                KawarpWgpuPaint {
                    instance_id: self.instance_id,
                    pending: self.pending.clone(),
                    live: self.live.clone(),
                    rect,
                    p,
                    draw: Default::default(),
                },
            ));
            return;
        }

        #[cfg(feature = "glow")]
        if self.gl.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            paint_kawarp_glow(
                painter,
                rect,
                p,
                self.gl.clone(),
                self.pending.clone(),
                self.live.clone(),
            );
            return;
        }

        self.paint_cpu_fallback(painter, rect, p);
    }

    fn paint_cpu_fallback(&self, painter: &Painter, rect: Rect, p: KawarpParams) {
        let ctx = painter.ctx();
        let cache_id = Id::unique(("rusty_ui_kawarp_cpu_tex", self.instance_id));
        let quant = |v: f32| (v.clamp(0.0, 4.0) * 100.0).round() as u32;
        let rev_key = {
            let cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
            (
                cpu.revision,
                quant(p.blend),
                quant(p.saturation),
                quant(p.contrast),
                quant(p.dim),
            )
        };

        let tex = match ctx.data(|d| d.get_temp::<CachedCpuTex>(cache_id)) {
            Some(cached) if cached.key == rev_key => cached.tex,
            _ => {
                let img = {
                    let cpu = self.cpu.lock().unwrap_or_else(|e| e.into_inner());
                    compose_cpu_image(&cpu.slots[cpu.cur], &cpu.slots[cpu.cur ^ 1], p)
                };
                let handle = ctx.load_texture("rusty-ui-kawarp-cpu", img, TextureOptions::LINEAR);
                ctx.data_mut(|d| {
                    d.insert_temp(
                        cache_id,
                        CachedCpuTex {
                            key: rev_key,
                            tex: handle.clone(),
                        },
                    );
                });
                handle
            }
        };

        let half = 0.5 / p.scale.max(1.0);
        let uv = Rect::from_min_max(pos2(0.5 - half, 0.5 - half), pos2(0.5 + half, 0.5 + half));
        let tint = Color32::from_white_alpha((p.alpha * 255.0).round() as u8);
        painter.image(tex.id(), rect, uv, tint);
    }
}

fn compose_cpu_image(cur: &Art, prev: &Art, p: KawarpParams) -> ColorImage {
    let n = ART_SIZE as usize;
    let total = n * n;
    let mut pixels = Vec::with_capacity(total);
    for i in 0..total {
        let base = i * 4;
        let a = if base + 3 < cur.rgba.len() {
            [
                cur.rgba[base] as f32 / 255.0,
                cur.rgba[base + 1] as f32 / 255.0,
                cur.rgba[base + 2] as f32 / 255.0,
            ]
        } else {
            [0.0; 3]
        };
        let b = if base + 3 < prev.rgba.len() {
            [
                prev.rgba[base] as f32 / 255.0,
                prev.rgba[base + 1] as f32 / 255.0,
                prev.rgba[base + 2] as f32 / 255.0,
            ]
        } else {
            a
        };
        let mut c = [
            b[0] + (a[0] - b[0]) * p.blend,
            b[1] + (a[1] - b[1]) * p.blend,
            b[2] + (a[2] - b[2]) * p.blend,
        ];
        let ux = (i % n) as f32 / n as f32 - 0.5;
        let uy = (i / n) as f32 / n as f32 - 0.5;
        let vig = 1.0 - (ux * ux + uy * uy) * 0.3;
        for ch in &mut c {
            *ch *= vig;
        }
        let gray = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for ch in &mut c {
            *ch = gray + (*ch - gray) * p.saturation;
            *ch = (*ch - 0.5) * p.contrast + 0.5;
            *ch = (*ch * p.dim).clamp(0.0, 1.0);
        }
        pixels.push(Color32::from_rgb(
            (c[0] * 255.0).round() as u8,
            (c[1] * 255.0).round() as u8,
            (c[2] * 255.0).round() as u8,
        ));
    }
    ColorImage::new([n, n], pixels)
}

// ------------------------------------------------------------------ Kawarp OpenGL (`glow`) backend

#[cfg(feature = "glow")]
const KAWARP_FRAGMENT: &str = r#"
precision highp float;
uniform sampler2D u_a;
uniform sampler2D u_b;
uniform float u_blend;
uniform float u_time;
uniform float u_intensity;
uniform float u_scale;
uniform float u_saturation;
uniform float u_dim;
uniform float u_contrast;
uniform float u_dither;
uniform float u_rotate;
uniform float u_alpha;
uniform vec2 u_resolution;
IN vec2 v_uv;
#if NEW_SHADER_INTERFACE
out vec4 frag_color;
#define FRAG frag_color
#define TEX texture
#else
#define FRAG gl_FragColor
#define TEX texture2D
#endif

vec3 mod289(vec3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec2 mod289(vec2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec3 permute(vec3 x) { return mod289(((x * 34.0) + 1.0) * x); }
float snoise(vec2 v) {
  const vec4 C = vec4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  vec2 i = floor(v + dot(v, C.yy));
  vec2 x0 = v - i + dot(i, C.xx);
  vec2 i1 = (x0.x > x0.y) ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
  vec4 x12 = x0.xyxy + C.xxzz;
  x12.xy -= i1;
  i = mod289(i);
  vec3 p = permute(permute(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0));
  vec3 m = max(0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
  m = m * m; m = m * m;
  vec3 x = 2.0 * fract(p * C.www) - 1.0;
  vec3 h = abs(x) - 0.5;
  vec3 ox = floor(x + 0.5);
  vec3 a0 = x - ox;
  m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
  vec3 g;
  g.x = a0.x * x0.x + h.x * x0.y;
  g.yz = a0.yz * x12.xz + h.yz * x12.yw;
  return 130.0 * dot(m, g);
}
float hash(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}

void main() {
  vec2 uv = (v_uv - 0.5) / u_scale + 0.5;
  if (u_rotate != 0.0) {
    float s = sin(u_rotate), k = cos(u_rotate);
    uv = mat2(k, s, -s, k) * (uv - 0.5) + 0.5;
  }
  vec2 w = clamp(uv, 0.0, 1.0);
  if (u_intensity != 0.0) {
    float t = u_time * 0.05;
    float centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    float n1 = snoise(uv * 0.35 + vec2(t, t * 0.7));
    float n2 = snoise(uv * 0.35 + vec2(-t * 0.8, t * 0.5) + vec2(50.0, 50.0));
    float n3 = snoise(uv * 0.9 + vec2(t * 1.2, -t) + vec2(100.0, 0.0));
    float n4 = snoise(uv * 0.9 + vec2(-t, t * 1.1) + vec2(0.0, 100.0));
    vec2 warp = vec2(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight;
    w = clamp(uv + warp * u_intensity, 0.0, 1.0);
  }

  vec3 color = mix(TEX(u_b, w).rgb, TEX(u_a, w).rgb, u_blend);

  vec2 c = v_uv - 0.5;
  color *= 1.0 - dot(c, c) * 0.3;
  float gray = dot(color, vec3(0.299, 0.587, 0.114));
  color = mix(vec3(gray), color, u_saturation);
  color = (color - 0.5) * u_contrast + 0.5;
  color *= u_dim;
  color += (hash(vec3(floor(v_uv * u_resolution), floor(u_time * 30.0))) - 0.5) * u_dither;
  FRAG = vec4(color * u_alpha, u_alpha);
}
"#;

#[cfg(feature = "glow")]
const KAWARP_VERTEX: &str = r#"
OUT vec2 v_uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  v_uv = vec2(p.x, 1.0 - p.y);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

#[cfg(feature = "glow")]
const KAWARP_UNIFORMS: [&str; 13] = [
    "u_a",
    "u_b",
    "u_blend",
    "u_time",
    "u_intensity",
    "u_scale",
    "u_saturation",
    "u_dim",
    "u_resolution",
    "u_contrast",
    "u_dither",
    "u_rotate",
    "u_alpha",
];

#[cfg(feature = "glow")]
struct KawarpGl {
    program: eframe::glow::Program,
    vao: eframe::glow::VertexArray,
    tex: [eframe::glow::Texture; 2],
    cur: usize,
    loc: [Option<eframe::glow::UniformLocation>; 13],
}

#[cfg(feature = "glow")]
fn make_kawarp_gl(gl: &eframe::glow::Context) -> Result<KawarpGl, String> {
    use eframe::glow::{self, HasContext};

    let version = eframe::egui_glow::ShaderVersion::get(gl);
    let header = format!(
        "{}\n#define NEW_SHADER_INTERFACE {}\n{}\n",
        version.version_declaration(),
        version.is_new_shader_interface() as i32,
        if version.is_new_shader_interface() {
            "#define IN in\n#define OUT out"
        } else {
            "#define IN varying\n#define OUT varying"
        }
    );
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::with_capacity(2);
        for (kind, src) in [
            (glow::VERTEX_SHADER, KAWARP_VERTEX),
            (glow::FRAGMENT_SHADER, KAWARP_FRAGMENT),
        ] {
            let s = match gl.create_shader(kind) {
                Ok(s) => s,
                Err(e) => {
                    for old in shaders {
                        gl.detach_shader(program, old);
                        gl.delete_shader(old);
                    }
                    gl.delete_program(program);
                    return Err(e);
                }
            };
            gl.shader_source(s, &format!("{header}{src}"));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                let info = gl.get_shader_info_log(s);
                gl.delete_shader(s);
                for old in shaders {
                    gl.detach_shader(program, old);
                    gl.delete_shader(old);
                }
                gl.delete_program(program);
                return Err(format!("kawarp shader: {info}"));
            }
            gl.attach_shader(program, s);
            shaders.push(s);
        }
        gl.link_program(program);
        for s in shaders {
            gl.detach_shader(program, s);
            gl.delete_shader(s);
        }
        if !gl.get_program_link_status(program) {
            let info = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(format!("kawarp link: {info}"));
        }

        let vao = gl.create_vertex_array()?;
        let mk_tex = || -> Result<glow::Texture, String> {
            let t = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (p, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                ART_SIZE as i32,
                ART_SIZE as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            Ok(t)
        };
        let tex = [mk_tex()?, mk_tex()?];
        let loc = KAWARP_UNIFORMS.map(|n| gl.get_uniform_location(program, n));
        let idle = Art::idle();
        for t in tex {
            upload_glow(gl, t, &idle);
        }
        Ok(KawarpGl {
            program,
            vao,
            tex,
            cur: 0,
            loc,
        })
    }
}

#[cfg(feature = "glow")]
unsafe fn upload_glow(gl: &eframe::glow::Context, tex: eframe::glow::Texture, art: &Art) {
    use eframe::glow::{self, HasContext};
    if art.rgba.len() < (ART_SIZE * ART_SIZE * 4) as usize {
        return;
    }
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            ART_SIZE as i32,
            ART_SIZE as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&art.rgba)),
        );
    }
}

#[cfg(feature = "glow")]
fn paint_kawarp_glow(
    painter: &Painter,
    rect: Rect,
    p: KawarpParams,
    gl_state: Arc<Mutex<Option<KawarpGl>>>,
    pending: Arc<Mutex<Option<Art>>>,
    live: Arc<Mutex<Option<Art>>>,
) {
    use eframe::glow::{self, HasContext};

    let cb = eframe::egui_glow::CallbackFn::new(move |info, glow_painter| {
        let gl = glow_painter.gl();
        let mut guard = gl_state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = guard.as_mut() else {
            return;
        };
        // SAFETY: `s` belongs to `gl` and uses standard egui paint callback state.
        unsafe {
            if let Some(art) = pending.lock().unwrap_or_else(|e| e.into_inner()).take() {
                s.cur ^= 1;
                upload_glow(gl, s.tex[s.cur], &art);
            }
            if let Some(art) = live.lock().unwrap_or_else(|e| e.into_inner()).take() {
                upload_glow(gl, s.tex[s.cur], &art);
            }
            gl.use_program(Some(s.program));
            gl.bind_vertex_array(Some(s.vao));
            let [
                a,
                b,
                blend,
                time,
                intensity,
                scale,
                saturation,
                dim,
                resolution,
                contrast,
                dither,
                rotate,
                alpha,
            ] = s.loc.each_ref();
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(s.tex[s.cur]));
            gl.uniform_1_i32(a.as_ref(), 0);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(s.tex[s.cur ^ 1]));
            gl.uniform_1_i32(b.as_ref(), 1);
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_f32(blend.as_ref(), p.blend);
            gl.uniform_1_f32(time.as_ref(), p.time);
            gl.uniform_1_f32(intensity.as_ref(), p.intensity);
            gl.uniform_1_f32(scale.as_ref(), p.scale);
            gl.uniform_1_f32(saturation.as_ref(), p.saturation);
            gl.uniform_1_f32(dim.as_ref(), p.dim);
            gl.uniform_1_f32(contrast.as_ref(), p.contrast);
            gl.uniform_1_f32(dither.as_ref(), p.dither);
            gl.uniform_1_f32(rotate.as_ref(), p.rotate);
            gl.uniform_1_f32(alpha.as_ref(), p.alpha);
            let vp = info.viewport_in_pixels();
            gl.uniform_2_f32(resolution.as_ref(), vp.width_px as f32, vp.height_px as f32);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    });
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    });
}

// ------------------------------------------------------------------ Kawarp WebGPU (`wgpu`) backend

#[cfg(feature = "wgpu")]
const KAWARP_WGSL: &str = r#"
struct U {
  blend: f32,
  time: f32,
  intensity: f32,
  scale: f32,
  saturation: f32,
  dim: f32,
  resolution: vec2<f32>,
  contrast: f32,
  dither: f32,
  rotate: f32,
  alpha: f32,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VOut {
  let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
  var o: VOut;
  o.uv = vec2<f32>(p.x, 1.0 - p.y);
  o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
  return o;
}

fn mod289_3(x: vec3<f32>) -> vec3<f32> { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn mod289_2(x: vec2<f32>) -> vec2<f32> { return x - floor(x * (1.0 / 289.0)) * 289.0; }
fn permute(x: vec3<f32>) -> vec3<f32> { return mod289_3(((x * 34.0) + 1.0) * x); }
fn snoise(v: vec2<f32>) -> f32 {
  let C = vec4<f32>(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  var i = floor(v + dot(v, C.yy));
  let x0 = v - i + dot(i, C.xx);
  var i1 = vec2<f32>(0.0, 1.0);
  if (x0.x > x0.y) { i1 = vec2<f32>(1.0, 0.0); }
  var x12 = x0.xyxy + C.xxzz;
  x12 = vec4<f32>(x12.xy - i1, x12.zw);
  i = mod289_2(i);
  let p = permute(permute(i.y + vec3<f32>(0.0, i1.y, 1.0)) + i.x + vec3<f32>(0.0, i1.x, 1.0));
  var m = max(0.5 - vec3<f32>(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), vec3<f32>(0.0));
  m = m * m;
  m = m * m;
  let x = 2.0 * fract(p * C.www) - 1.0;
  let h = abs(x) - 0.5;
  let ox = floor(x + 0.5);
  let a0 = x - ox;
  m = m * (1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h));
  let g = vec3<f32>(a0.x * x0.x + h.x * x0.y, a0.yz * x12.xz + h.yz * x12.yw);
  return 130.0 * dot(m, g);
}
fn hash(q: vec3<f32>) -> f32 {
  var p = fract(q * 0.1031);
  p = p + dot(p, p.zyx + 31.32);
  return fract((p.x + p.y) * p.z);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
  var uv = (in.uv - 0.5) / u.scale + 0.5;
  if (u.rotate != 0.0) {
    let s = sin(u.rotate);
    let k = cos(u.rotate);
    uv = mat2x2<f32>(k, s, -s, k) * (uv - 0.5) + 0.5;
  }
  var w = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
  if (u.intensity != 0.0) {
    let t = u.time * 0.05;
    let centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    let n1 = snoise(uv * 0.35 + vec2<f32>(t, t * 0.7));
    let n2 = snoise(uv * 0.35 + vec2<f32>(-t * 0.8, t * 0.5) + vec2<f32>(50.0, 50.0));
    let n3 = snoise(uv * 0.9 + vec2<f32>(t * 1.2, -t) + vec2<f32>(100.0, 0.0));
    let n4 = snoise(uv * 0.9 + vec2<f32>(-t, t * 1.1) + vec2<f32>(0.0, 100.0));
    let warp = vec2<f32>(n1 * 0.65 + n3 * 0.35, n2 * 0.65 + n4 * 0.35) * centerWeight;
    w = clamp(uv + warp * u.intensity, vec2<f32>(0.0), vec2<f32>(1.0));
  }

  var color = mix(textureSample(tex_b, samp, w).rgb, textureSample(tex_a, samp, w).rgb, u.blend);

  let c = in.uv - 0.5;
  color = color * (1.0 - dot(c, c) * 0.3);
  let gray = dot(color, vec3<f32>(0.299, 0.587, 0.114));
  color = mix(vec3<f32>(gray), color, u.saturation);
  color = (color - 0.5) * u.contrast + 0.5;
  color = color * u.dim;
  color = color + (hash(vec3<f32>(floor(in.uv * u.resolution), floor(u.time * 30.0))) - 0.5) * u.dither;
  return vec4<f32>(color * u.alpha, u.alpha);
}
"#;

#[cfg(feature = "wgpu")]
const WGPU_DRAWS: usize = 8;

#[cfg(feature = "wgpu")]
struct KawarpWgpuRegistry {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    instances: std::collections::HashMap<u64, KawarpWgpuInstance>,
}

#[cfg(feature = "wgpu")]
struct KawarpWgpuInstance {
    tex: [wgpu::Texture; 2],
    draws: Vec<KawarpWgpuDraw>,
    next: usize,
    cur: usize,
}

#[cfg(feature = "wgpu")]
struct KawarpWgpuDraw {
    uniforms: wgpu::Buffer,
    groups: [wgpu::BindGroup; 2],
}

#[cfg(feature = "wgpu")]
fn create_kawarp_instance(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
) -> KawarpWgpuInstance {
    let tex = [0, 1].map(|_| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rusty-ui-kawarp-art"),
            size: wgpu::Extent3d {
                width: ART_SIZE,
                height: ART_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    });
    let views = tex.each_ref().map(|t| t.create_view(&Default::default()));
    let draws = (0..WGPU_DRAWS)
        .map(|_| {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rusty-ui-kawarp-uniforms"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let groups = [0, 1].map(|i| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rusty-ui-kawarp"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniforms.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&views[i]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&views[i ^ 1]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                    ],
                })
            });
            KawarpWgpuDraw { uniforms, groups }
        })
        .collect();

    let idle = Art::idle();
    for t in &tex {
        upload_wgpu(queue, t, &idle);
    }
    KawarpWgpuInstance {
        tex,
        draws,
        next: 0,
        cur: 0,
    }
}

#[cfg(feature = "wgpu")]
fn install_kawarp_wgpu(rs: &eframe::egui_wgpu::RenderState, instance_id: u64) {
    let mut renderer = rs.renderer.write();
    if renderer.callback_resources.get::<KawarpWgpuRegistry>().is_none() {
        let device = &rs.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rusty-ui-kawarp"),
            source: wgpu::ShaderSource::Wgsl(KAWARP_WGSL.into()),
        });
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rusty-ui-kawarp"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rusty-ui-kawarp"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rusty-ui-kawarp"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: rs.target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rusty-ui-kawarp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        renderer.callback_resources.insert(KawarpWgpuRegistry {
            pipeline,
            layout,
            sampler,
            instances: std::collections::HashMap::new(),
        });
    }

    let registry = renderer.callback_resources.get_mut::<KawarpWgpuRegistry>().unwrap();
    let instance = create_kawarp_instance(&rs.device, &rs.queue, &registry.layout, &registry.sampler);
    registry.instances.insert(instance_id, instance);
}

#[cfg(feature = "wgpu")]
fn upload_wgpu(queue: &wgpu::Queue, tex: &wgpu::Texture, art: &Art) {
    if art.rgba.len() < (ART_SIZE * ART_SIZE * 4) as usize {
        return;
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &art.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * ART_SIZE),
            rows_per_image: Some(ART_SIZE),
        },
        wgpu::Extent3d {
            width: ART_SIZE,
            height: ART_SIZE,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(feature = "wgpu")]
struct KawarpWgpuPaint {
    instance_id: u64,
    pending: Arc<Mutex<Option<Art>>>,
    live: Arc<Mutex<Option<Art>>>,
    rect: Rect,
    p: KawarpParams,
    draw: std::sync::atomic::AtomicUsize,
}

#[cfg(feature = "wgpu")]
impl eframe::egui_wgpu::CallbackTrait for KawarpWgpuPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &eframe::egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut eframe::egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(registry) = resources.get_mut::<KawarpWgpuRegistry>() else {
            return Vec::new();
        };
        let Some(s) = registry.instances.get_mut(&self.instance_id) else {
            return Vec::new();
        };
        if let Some(art) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).take() {
            s.cur ^= 1;
            upload_wgpu(queue, &s.tex[s.cur], &art);
        }
        if let Some(art) = self.live.lock().unwrap_or_else(|e| e.into_inner()).take() {
            upload_wgpu(queue, &s.tex[s.cur], &art);
        }
        let p = &self.p;
        let px = self.rect.size() * screen.pixels_per_point;
        let u = [
            p.blend,
            p.time,
            p.intensity,
            p.scale,
            p.saturation,
            p.dim,
            px.x,
            px.y,
            p.contrast,
            p.dither,
            p.rotate,
            p.alpha,
        ];
        let draw = s.next;
        s.next = (s.next + 1) % s.draws.len();
        self.draw.store(draw, Ordering::Relaxed);
        let bytes: Vec<u8> = u.iter().flat_map(|f| f.to_ne_bytes()).collect();
        queue.write_buffer(&s.draws[draw].uniforms, 0, &bytes);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &eframe::egui_wgpu::CallbackResources,
    ) {
        let Some(registry) = resources.get::<KawarpWgpuRegistry>() else {
            return;
        };
        let Some(s) = registry.instances.get(&self.instance_id) else {
            return;
        };
        pass.set_pipeline(&registry.pipeline);
        let draw = &s.draws[self.draw.load(Ordering::Relaxed)];
        pass.set_bind_group(0, &draw.groups[s.cur], &[]);
        pass.draw(0..3, 0..1);
    }
}

// ------------------------------------------------------------------ Native OS Window Backdrop

/// Native desktop window backdrop material (Windows 11 DWM Mica / Mica Alt / Acrylic).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum WindowBackdrop {
    /// Disabled: the application paints an opaque canvas.
    #[default]
    None,
    /// Automatically selects [`Self::Mica`] when supported by the OS, otherwise [`Self::None`].
    Auto,
    /// Windows 11 `DWMSBT_MAINWINDOW` (Mica).
    Mica,
    /// Windows 11 `DWMSBT_TABBEDWINDOW` (Mica Alt / Tabbed).
    MicaAlt,
    /// Windows 11 `DWMSBT_TRANSIENTWINDOW` (Acrylic).
    Acrylic,
}

const DWMSBT_NONE_VAL: i32 = 1;
const DWMSBT_MAINWINDOW_VAL: i32 = 2;
const DWMSBT_TRANSIENTWINDOW_VAL: i32 = 3;
const DWMSBT_TABBEDWINDOW_VAL: i32 = 4;

impl WindowBackdrop {
    /// Alias for [`Self::MicaAlt`] matching Win32's `DWMSBT_TABBEDWINDOW` terminology.
    pub const TABBED: Self = Self::MicaAlt;

    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Auto,
        Self::Mica,
        Self::MicaAlt,
        Self::Acrylic,
    ];

    /// Display label in American English.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Auto => "Auto",
            Self::Mica => "Mica",
            Self::MicaAlt => "Mica Alt",
            Self::Acrylic => "Acrylic",
        }
    }

    /// Stable serialized key (`"none"`, `"auto"`, `"mica"`, `"mica_alt"`, `"acrylic"`).
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Auto => "auto",
            Self::Mica => "mica",
            Self::MicaAlt => "mica_alt",
            Self::Acrylic => "acrylic",
        }
    }

    /// Parses a backdrop variant from its serialized key, defaulting to [`Self::None`].
    pub fn from_key(key: &str) -> Self {
        let k = key.trim();
        if k.eq_ignore_ascii_case("tabbed") {
            return Self::MicaAlt;
        }
        Self::ALL
            .into_iter()
            .find(|b| b.key().eq_ignore_ascii_case(k))
            .unwrap_or_default()
    }

    /// Loads a persisted `backdrop` setting from `data_dir`.
    pub fn load(data_dir: &Path) -> Self {
        let saved = std::fs::read_to_string(data_dir.join("backdrop")).unwrap_or_default();
        Self::from_key(&saved)
    }

    /// Saves this `WindowBackdrop` choice into `data_dir/backdrop`.
    pub fn save(self, data_dir: &Path) -> std::io::Result<()> {
        std::fs::write(data_dir.join("backdrop"), self.key())
    }

    /// Returns `true` when the current OS and build support native DWM system backdrops.
    pub fn supported() -> bool {
        #[cfg(all(target_os = "windows", feature = "os-backdrop"))]
        {
            windows_build().is_some_and(|build| build >= 22621)
        }
        #[cfg(not(all(target_os = "windows", feature = "os-backdrop")))]
        {
            false
        }
    }

    /// Resolves [`Self::Auto`] to [`Self::Mica`] on supported systems and collapses unsupported
    /// systems to [`Self::None`].
    pub fn resolve(self) -> Self {
        if !Self::supported() {
            return Self::None;
        }
        match self {
            Self::Auto => Self::Mica,
            other => other,
        }
    }

    /// Whether the native window must be created with transparency enabled for this backdrop to show.
    pub fn requires_transparent_viewport(self) -> bool {
        self.resolve() != Self::None
    }

    /// Reads the active [`WindowBackdrop`] stored on `ctx` (defaults to [`Self::None`]).
    pub fn active_in(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp::<Self>(window_backdrop_id()))
            .unwrap_or_default()
    }

    /// Stores the active [`WindowBackdrop`] on `ctx`.
    pub fn set_active_in(ctx: &Context, backdrop: Self) {
        ctx.data_mut(|d| d.insert_temp(window_backdrop_id(), backdrop));
    }

    /// Maps `(self, supported, show)` to the Win32 `DWM_SYSTEMBACKDROP_TYPE` integer value:
    /// - `None` when `!supported` (e.g. Windows 10 `< 22621` or non-Windows, avoiding `E_INVALIDARG`),
    /// - `Some(1)` (`DWMSBT_NONE`) when `self == Self::None` or `!show` so switching back to `None`
    ///   at runtime clears any previously applied Mica/Acrylic material on `hwnd`,
    /// - `Some(2)` (`DWMSBT_MAINWINDOW`), `Some(3)` (`DWMSBT_TRANSIENTWINDOW`), or `Some(4)` (`DWMSBT_TABBEDWINDOW`)
    ///   for active materials.
    fn dwm_backdrop_type(self, supported: bool, show: bool) -> Option<i32> {
        if !supported {
            return None;
        }
        if !show {
            return Some(DWMSBT_NONE_VAL);
        }
        Some(match self {
            Self::None => DWMSBT_NONE_VAL,
            Self::Mica | Self::Auto => DWMSBT_MAINWINDOW_VAL,
            Self::Acrylic => DWMSBT_TRANSIENTWINDOW_VAL,
            Self::MicaAlt => DWMSBT_TABBEDWINDOW_VAL,
        })
    }

    /// Applies this backdrop material and light/dark immersive frame flag to a Win32 `HWND`.
    ///
    /// Safe no-op on non-Windows targets, unsupported Windows builds, when `os-backdrop` is disabled,
    /// or when `hwnd` is null.
    pub fn apply_to_hwnd(self, hwnd: *mut std::ffi::c_void, show: bool, light: bool) {
        if hwnd.is_null() {
            return;
        }
        let Some(dwm_kind) = self.dwm_backdrop_type(Self::supported(), show) else {
            let _ = light;
            return;
        };
        #[cfg(all(target_os = "windows", feature = "os-backdrop"))]
        {
            apply_windows_backdrop(hwnd, dwm_kind, light);
        }
        #[cfg(not(all(target_os = "windows", feature = "os-backdrop")))]
        {
            let _ = (dwm_kind, light);
        }
    }
}

fn window_backdrop_id() -> Id {
    Id::unique("rusty_ui_window_backdrop")
}

#[cfg(all(target_os = "windows", feature = "os-backdrop"))]
fn windows_build() -> Option<u32> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;

    let mut buf = [0u16; 16];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` matches the byte length passed in `size` and registry paths are static wide literals.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).parse().ok()
}

#[cfg(all(target_os = "windows", feature = "os-backdrop"))]
fn apply_windows_backdrop(raw_hwnd: *mut std::ffi::c_void, dwm_kind: i32, light: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DWM_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW,
        DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };

    const _: () = {
        assert!(DWMSBT_NONE.0 == DWMSBT_NONE_VAL);
        assert!(DWMSBT_MAINWINDOW.0 == DWMSBT_MAINWINDOW_VAL);
        assert!(DWMSBT_TRANSIENTWINDOW.0 == DWMSBT_TRANSIENTWINDOW_VAL);
        assert!(DWMSBT_TABBEDWINDOW.0 == DWMSBT_TABBEDWINDOW_VAL);
    };

    if raw_hwnd.is_null() {
        return;
    }
    let kind = DWM_SYSTEMBACKDROP_TYPE(dwm_kind);
    let hwnd = HWND(raw_hwnd);
    let dark = windows::core::BOOL::from(!light);
    // SAFETY: `hwnd` is a valid non-null window handle supplied by the caller and attribute sizes match their types.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of_val(&dark) as u32,
        );
        if let Err(e) = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &kind as *const _ as *const _,
            std::mem::size_of_val(&kind) as u32,
        ) {
            log::warn!("backdrop: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_palette_keeps_greyscale_neutral_and_lifts_dark_vivid_covers() {
        let grey = ColorImage::filled([64, 64], Color32::from_rgb(30, 30, 32));
        let g_art = Art::from_color_image(&grey).unwrap();
        assert!((g_art.accent.r() as i16 - g_art.accent.b() as i16).abs() <= 4);
        assert!((g_art.accent.r() as i16 - g_art.accent.g() as i16).abs() <= 4);

        let pale_grey = ColorImage::filled([64, 64], Color32::from_rgb(242, 240, 238));
        let pg_art = Art::from_color_image(&pale_grey).unwrap();
        assert!((pg_art.accent.r() as i16 - pg_art.accent.b() as i16).abs() <= 4);

        let blue = ColorImage::filled([64, 64], Color32::from_rgb(10, 25, 210));
        let b_art = Art::from_color_image(&blue).unwrap();
        assert!(b_art.accent.b() > b_art.accent.r() && b_art.rgba.len() == 64 * 64 * 4);
        let luma = 0.299 * b_art.accent.r() as f32
            + 0.587 * b_art.accent.g() as f32
            + 0.114 * b_art.accent.b() as f32;
        assert!(luma >= ACCENT_LUMA - 1.0, "lifted blue accent luma {luma} too dark");

        // Empty ColorImage returns None rather than panicking.
        assert!(Art::from_color_image(&ColorImage::default()).is_none());

        // 16:9 image crops its middle square, ignoring letterboxed side bars.
        let mut wide = ColorImage::filled([160, 90], Color32::from_rgb(240, 20, 20));
        for y in 0..90 {
            for x in 35..125 {
                wide.pixels[y * 160 + x] = Color32::from_rgb(50, 80, 210);
            }
        }
        let w_art = Art::from_color_image(&wide).unwrap();
        assert!(w_art.accent.b() > w_art.accent.r() + 40);
    }

    #[test]
    fn art_soften_and_readable_dim_handle_edges_and_nan() {
        let mut sharp = ColorImage::filled([16, 16], Color32::BLACK);
        for y in 0..16 {
            for x in 8..16 {
                sharp.pixels[y * 16 + x] = Color32::WHITE;
            }
        }
        assert_eq!(Art::soften(&sharp, 0).pixels, sharp.pixels);
        let soft = Art::soften(&sharp, 3);
        assert_eq!(soft.size, [16, 16]);
        let mid = soft.pixels[8 * 16 + 7].r();
        assert!(mid > 20 && mid < 235, "expected softened seam pixel, got {mid}");
        assert!(Art::soften(&ColorImage::default(), 4).pixels.is_empty());

        let mut idle = Art::idle();
        idle.blur_more(2);
        assert_eq!(idle.rgba.len(), 64 * 64 * 4);

        for shown in [0.0, 0.1, 0.2, READABLE_KNEE] {
            assert_eq!(readable_dim(shown), 1.0);
        }
        assert_eq!(readable_dim(f32::NAN), 1.0);

        let mut last = READABLE_KNEE;
        for i in 1..=72 {
            let shown = READABLE_KNEE + i as f32 * 0.01;
            let after = shown * readable_dim(shown);
            assert!(after > last && after < READABLE_CAP, "{shown} -> {after}");
            last = after;
        }
    }

    #[cfg(feature = "art-palette")]
    #[test]
    fn art_from_bytes_decodes_png_and_rejects_invalid_bytes() {
        let img = image::RgbImage::from_pixel(48, 48, image::Rgb([15, 180, 120]));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let art = Art::from_bytes(&png).expect("valid PNG should decode");
        assert!(art.accent.g() > art.accent.r());
        assert_eq!(art.rgba.len(), 64 * 64 * 4);
        assert!(Art::from_bytes(b"corrupt").is_none());
    }

    #[test]
    fn kawarp_cpu_fallback_and_window_backdrop_roundtrip() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let bg = KawarpBackground::new_cpu();
        let art = Art::from_color_image(&ColorImage::filled(
            [32, 32],
            Color32::from_rgb(200, 50, 90),
        ))
        .unwrap();
        bg.set_art(art.clone());
        bg.set_live(art.clone());
        assert_eq!(bg.current_accent(), art.accent);

        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let r = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 180.0));
            bg.paint(ui.painter(), r, KawarpParams::default());
            bg.paint(
                ui.painter(),
                r,
                KawarpParams {
                    scale: 0.0,
                    blend: f32::NAN,
                    ..Default::default()
                },
            );
            bg.paint(
                ui.painter(),
                Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::ZERO),
                KawarpParams::default(),
            );
        });
        out.textures_delta.clear();

        let dir = std::env::temp_dir().join(format!(
            "rusty-ui-backdrop-{}-{}",
            std::process::id(),
            NEXT_BG_ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for b in WindowBackdrop::ALL {
            assert_eq!(WindowBackdrop::from_key(b.key()), b);
            assert!(!b.label().is_empty());
            b.save(&dir).unwrap();
            assert_eq!(WindowBackdrop::load(&dir), b);
        }
        std::fs::write(dir.join("backdrop"), "sparkles").unwrap();
        assert_eq!(WindowBackdrop::load(&dir), WindowBackdrop::None);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(WindowBackdrop::from_key("tabbed"), WindowBackdrop::MicaAlt);
        assert_eq!(WindowBackdrop::from_key("unknown"), WindowBackdrop::None);

        WindowBackdrop::set_active_in(&ctx, WindowBackdrop::Mica);
        assert_eq!(WindowBackdrop::active_in(&ctx), WindowBackdrop::Mica);
        WindowBackdrop::Mica.apply_to_hwnd(std::ptr::null_mut(), true, false);
    }

    #[test]
    fn window_backdrop_dwm_mapping_clears_to_dwmsbt_none_and_guards_unsupported_os() {
        // Unsupported OS / Windows 10 (< 22621) must never emit a DWM backdrop attribute call.
        for b in WindowBackdrop::ALL {
            assert_eq!(b.dwm_backdrop_type(false, true), None);
            assert_eq!(b.dwm_backdrop_type(false, false), None);
        }

        // Supported Windows 11 22H2+: switching to `WindowBackdrop::None` at runtime MUST map
        // to `DWMSBT_NONE` (`1`) rather than `None`, clearing any previously applied Mica/Acrylic.
        assert_eq!(WindowBackdrop::None.dwm_backdrop_type(true, true), Some(1));
        assert_eq!(WindowBackdrop::None.dwm_backdrop_type(true, false), Some(1));

        // Active materials map to their Win32 `DWM_SYSTEMBACKDROP_TYPE` constants when `show == true`
        // and collapse to `DWMSBT_NONE` (`1`) when `show == false`.
        assert_eq!(WindowBackdrop::Auto.dwm_backdrop_type(true, true), Some(2));
        assert_eq!(WindowBackdrop::Mica.dwm_backdrop_type(true, true), Some(2));
        assert_eq!(WindowBackdrop::Acrylic.dwm_backdrop_type(true, true), Some(3));
        assert_eq!(WindowBackdrop::MicaAlt.dwm_backdrop_type(true, true), Some(4));
        for b in [
            WindowBackdrop::Auto,
            WindowBackdrop::Mica,
            WindowBackdrop::Acrylic,
            WindowBackdrop::MicaAlt,
        ] {
            assert_eq!(b.dwm_backdrop_type(true, false), Some(1));
        }
    }
}
