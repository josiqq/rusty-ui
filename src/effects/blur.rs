// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Per-context OpenGL Dual-Kawase frosted glass blur (`Frost`) with automatic unfrosted readability fallback.
//!
//! Each `egui::Context` stores its own `GlassGl` pipeline handle inside `ctx.data` rather than a
//! process-wide `OnceLock`, keeping multi-window and parallel test contexts completely isolated.
//! Whenever `glass_ready(ctx)` is `false` (headless tests, `--no-default-features`, `wgpu`, or
//! `ThemeState::glass_enabled == false`), `Tokens` clamps translucent surface alphas to `>= 0.85`
//! and [`frost`] / [`frost_bright`] safely no-op.

#[cfg(feature = "glow")]
use std::sync::{Arc, Mutex};

use egui::{Context, Painter, Rect};

use super::gradients::is_valid_rect;
use crate::theme::ThemeContextExt;

/// Dual-Kawase frosted glass surface parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frost {
    /// `[blur_px, saturation, contrast]`, matching [`crate::theme::presets::GlassLook`] entries.
    pub look: [f32; 3],
    /// Corner radius in logical points.
    pub radius: f32,
    /// Overall frost opacity (`0.0..=1.0`).
    pub opacity: f32,
    /// Vertical bottom fade distance in logical points (`0.0` disables bottom fade).
    pub fade: f32,
}

impl Default for Frost {
    fn default() -> Self {
        Self {
            look: [16.0, 1.2, 1.0],
            radius: 0.0,
            opacity: 1.0,
            fade: 0.0,
        }
    }
}

impl Frost {
    fn sanitized(self) -> Option<Self> {
        if !self.opacity.is_finite()
            || self.opacity <= 0.0
            || !self.look[0].is_finite()
            || self.look[0] <= 0.0
        {
            return None;
        }
        Some(Self {
            look: [
                self.look[0],
                if self.look[1].is_finite() {
                    self.look[1].max(0.0)
                } else {
                    1.0
                },
                if self.look[2].is_finite() {
                    self.look[2].max(0.0)
                } else {
                    1.0
                },
            ],
            radius: if self.radius.is_finite() {
                self.radius.max(0.0)
            } else {
                0.0
            },
            opacity: self.opacity.clamp(0.0, 1.0),
            fade: if self.fade.is_finite() {
                self.fade.max(0.0)
            } else {
                0.0
            },
        })
    }
}

#[cfg(feature = "glow")]
fn glass_id() -> egui::Id {
    egui::Id::unique("rusty_ui_glass_gl")
}

/// Returns whether a live OpenGL `GlassGl` pipeline is currently installed on `ctx`.
#[inline]
pub(crate) fn pipeline_installed(ctx: &Context) -> bool {
    #[cfg(feature = "glow")]
    {
        ctx.data(|d| d.get_temp::<GlassHandle>(glass_id()))
            .is_some_and(|h| h.lock().unwrap_or_else(|e| e.into_inner()).is_some())
    }
    #[cfg(not(feature = "glow"))]
    {
        let _ = ctx;
        false
    }
}

/// Returns `true` when `ThemeState::glass_enabled` is enabled on `ctx` AND the per-context
/// OpenGL Dual-Kawase pipeline has been installed via [`install_glass`].
#[inline]
pub fn glass_ready(ctx: &Context) -> bool {
    ctx.theme_state().glass_enabled && pipeline_installed(ctx)
}

/// Blurs the framebuffer pixels already drawn behind `rect` according to `f`.
///
/// Degrades cleanly to a no-op when [`glass_ready`] is `false` or `rect` / `f` is degenerate.
pub fn frost(painter: &Painter, rect: Rect, f: Frost) {
    frost_bright(painter, rect, f, 1.0);
}

/// Like [`frost`], applying an extra `bright` multiplier (`1.0` = unchanged) in the composite pass.
pub fn frost_bright(painter: &Painter, rect: Rect, f: Frost, bright: f32) {
    if !is_valid_rect(rect) {
        return;
    }
    let Some(f) = f.sanitized() else {
        return;
    };
    let bright = if bright.is_finite() {
        bright.max(0.0)
    } else {
        1.0
    };

    #[cfg(feature = "glow")]
    {
        let ctx = painter.ctx();
        if !ctx.theme_state().glass_enabled {
            return;
        }
        let Some(handle) = ctx.data(|d| d.get_temp::<GlassHandle>(glass_id())) else {
            return;
        };
        if handle.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            return;
        }
        let cb = eframe::egui_glow::CallbackFn::new(move |info, glow_painter| {
            let gl = glow_painter.gl();
            let mut guard = handle.lock().unwrap_or_else(|e| e.into_inner());
            let Some(g) = guard.as_mut() else {
                return;
            };
            // SAFETY: `g` belongs to this `egui::Context`'s GL backend and all FBO/viewport/scissor
            // state is restored to egui's expectations before returning.
            unsafe { draw_frost(gl, g, &info, f, bright) };
        });
        painter.add(egui::PaintCallback {
            rect,
            callback: Arc::new(cb),
        });
    }

    #[cfg(not(feature = "glow"))]
    {
        let _ = (painter, f, bright);
    }
}

// ------------------------------------------------------------------ OpenGL Dual-Kawase implementation

#[cfg(feature = "glow")]
use eframe::glow::{self, HasContext};

#[cfg(feature = "glow")]
type GlassHandle = Arc<Mutex<Option<GlassGl>>>;

#[cfg(feature = "glow")]
const LEVELS: usize = 6;

#[cfg(feature = "glow")]
const GLASS_VERTEX: &str = r#"
OUT vec2 v_uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  v_uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

#[cfg(feature = "glow")]
const GLASS_HEAD: &str = r#"
precision highp float;
IN vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec4 u_src;
uniform vec2 u_step;
vec4 at(vec2 uv) { return texture(u_tex, clamp(uv, u_src.xy, u_src.zw)); }
"#;

#[cfg(feature = "glow")]
const GLASS_DOWN: &str = r#"
void main() {
  vec2 uv = mix(u_src.xy, u_src.zw, v_uv);
  vec4 c = at(uv) * 4.0;
  c += at(uv - u_step) + at(uv + u_step);
  c += at(uv + vec2(u_step.x, -u_step.y)) + at(uv - vec2(u_step.x, -u_step.y));
  frag_color = c / 8.0;
}
"#;

#[cfg(feature = "glow")]
const GLASS_UP: &str = r#"
void main() {
  vec2 uv = mix(u_src.xy, u_src.zw, v_uv);
  vec4 c = at(uv + vec2(-u_step.x * 2.0, 0.0));
  c += at(uv + vec2(-u_step.x, u_step.y)) * 2.0;
  c += at(uv + vec2(0.0, u_step.y * 2.0));
  c += at(uv + vec2(u_step.x, u_step.y)) * 2.0;
  c += at(uv + vec2(u_step.x * 2.0, 0.0));
  c += at(uv + vec2(u_step.x, -u_step.y)) * 2.0;
  c += at(uv + vec2(0.0, -u_step.y * 2.0));
  c += at(uv + vec2(-u_step.x, -u_step.y)) * 2.0;
  frag_color = c / 12.0;
}
"#;

#[cfg(feature = "glow")]
const GLASS_SHOW: &str = r#"
uniform vec2 u_size;
uniform float u_radius;
uniform float u_opacity;
uniform float u_saturate;
uniform float u_contrast;
uniform float u_fade;
uniform float u_bright;
void main() {
  vec3 c = at(mix(u_src.xy, u_src.zw, v_uv)).rgb;
  float gray = dot(c, vec3(0.299, 0.587, 0.114));
  c = mix(vec3(gray), c, u_saturate);
  c = clamp((c - 0.5) * u_contrast + 0.5, 0.0, 1.0);
  c = min(c * u_bright, vec3(1.0));
  vec2 p = (v_uv - 0.5) * u_size;
  vec2 q = abs(p) - u_size * 0.5 + u_radius;
  float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - u_radius;
  float a = clamp(0.5 - d, 0.0, 1.0) * u_opacity;
  if (u_fade > 0.0) { a *= clamp(v_uv.y * u_size.y / u_fade, 0.0, 1.0); }
  frag_color = vec4(c * a, a);
}
"#;

#[cfg(feature = "glow")]
struct GlassProgram {
    program: glow::Program,
    tex: Option<glow::UniformLocation>,
    src: Option<glow::UniformLocation>,
    step: Option<glow::UniformLocation>,
}

#[cfg(feature = "glow")]
struct GlassGl {
    down: GlassProgram,
    up: GlassProgram,
    show: GlassProgram,
    show_loc: [Option<glow::UniformLocation>; 7],
    vao: glow::VertexArray,
    fbo: glow::Framebuffer,
    tex: [glow::Texture; LEVELS],
    size: [i32; 2],
}

/// Compiles and installs the Dual-Kawase frosted glass OpenGL pipeline onto `ctx`.
///
/// Accepts both `&eframe::glow::Context` and `&Arc<eframe::glow::Context>` (via `Deref`).
/// If compilation fails or `RUSTY_UI_NO_GLASS` is set, logs a warning and leaves surfaces
/// on their readable high-opacity tint fallback.
#[cfg(feature = "glow")]
pub fn install_glass(ctx: &Context, gl: &eframe::glow::Context) {
    if std::env::var_os("RUSTY_UI_NO_GLASS").is_some() {
        return;
    }
    match make_glass(gl) {
        Ok(next_gl) => {
            if let Some(prev_handle) = ctx.data(|d| d.get_temp::<GlassHandle>(glass_id()))
                && let Some(prev) = prev_handle.lock().unwrap_or_else(|e| e.into_inner()).take()
            {
                // SAFETY: `prev` resources were created on `gl`.
                unsafe { delete_glass_gl(gl, prev) };
            }
            let handle: GlassHandle = Arc::new(Mutex::new(Some(next_gl)));
            ctx.data_mut(|d| d.insert_temp(glass_id(), handle));
            crate::theme::refresh_glass_state(ctx);
        }
        Err(err) => log::warn!("frosted glass unavailable: {err}"),
    }
}

/// Releases all OpenGL programs, framebuffers, vertex arrays, and textures owned by `ctx`'s frosted glass pipeline.
#[cfg(feature = "glow")]
pub fn destroy_glass(ctx: &Context, gl: &eframe::glow::Context) {
    let taken = ctx
        .data(|d| d.get_temp::<GlassHandle>(glass_id()))
        .and_then(|h| h.lock().unwrap_or_else(|e| e.into_inner()).take());
    if let Some(g) = taken {
        // SAFETY: `g` was allocated on `gl` via `install_glass`.
        unsafe { delete_glass_gl(gl, g) };
        crate::theme::refresh_glass_state(ctx);
    }
}

#[cfg(feature = "glow")]
unsafe fn delete_glass_gl(gl: &glow::Context, g: GlassGl) {
    unsafe {
        gl.delete_program(g.down.program);
        gl.delete_program(g.up.program);
        gl.delete_program(g.show.program);
        gl.delete_vertex_array(g.vao);
        gl.delete_framebuffer(g.fbo);
        for t in g.tex {
            gl.delete_texture(t);
        }
    }
}

#[cfg(feature = "glow")]
fn make_glass(gl: &glow::Context) -> Result<GlassGl, String> {
    let version = eframe::egui_glow::ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("requires OpenGL 3.2+ / GLSL 140+ or ES 3.0+".into());
    }
    let header = format!("{}\n#define IN in\n#define OUT out\n", version.version_declaration());
    unsafe {
        let build_program = |frag: &str| -> Result<GlassProgram, String> {
            let p = gl.create_program()?;
            let mut shaders = Vec::with_capacity(2);
            for (kind, src) in [
                (glow::VERTEX_SHADER, format!("{header}{GLASS_VERTEX}")),
                (glow::FRAGMENT_SHADER, format!("{header}{GLASS_HEAD}{frag}")),
            ] {
                let s = match gl.create_shader(kind) {
                    Ok(s) => s,
                    Err(e) => {
                        for old in shaders {
                            gl.detach_shader(p, old);
                            gl.delete_shader(old);
                        }
                        gl.delete_program(p);
                        return Err(e);
                    }
                };
                gl.shader_source(s, &src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    let info = gl.get_shader_info_log(s);
                    gl.delete_shader(s);
                    for old in shaders {
                        gl.detach_shader(p, old);
                        gl.delete_shader(old);
                    }
                    gl.delete_program(p);
                    return Err(format!("glass shader: {info}"));
                }
                gl.attach_shader(p, s);
                shaders.push(s);
            }
            gl.link_program(p);
            for s in shaders {
                gl.detach_shader(p, s);
                gl.delete_shader(s);
            }
            if !gl.get_program_link_status(p) {
                let info = gl.get_program_info_log(p);
                gl.delete_program(p);
                return Err(format!("glass link: {info}"));
            }
            Ok(GlassProgram {
                program: p,
                tex: gl.get_uniform_location(p, "u_tex"),
                src: gl.get_uniform_location(p, "u_src"),
                step: gl.get_uniform_location(p, "u_step"),
            })
        };

        let down = build_program(GLASS_DOWN)?;
        let up = match build_program(GLASS_UP) {
            Ok(p) => p,
            Err(e) => {
                gl.delete_program(down.program);
                return Err(e);
            }
        };
        let show = match build_program(GLASS_SHOW) {
            Ok(p) => p,
            Err(e) => {
                gl.delete_program(down.program);
                gl.delete_program(up.program);
                return Err(e);
            }
        };
        let show_loc = [
            "u_size",
            "u_radius",
            "u_opacity",
            "u_saturate",
            "u_contrast",
            "u_fade",
            "u_bright",
        ]
        .map(|n| gl.get_uniform_location(show.program, n));
        let vao = gl.create_vertex_array()?;
        let fbo = gl.create_framebuffer()?;
        let mut tex = Vec::with_capacity(LEVELS);
        for _ in 0..LEVELS {
            let t = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (param, val) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, param, val as i32);
            }
            tex.push(t);
        }
        let tex: [glow::Texture; LEVELS] = tex
            .try_into()
            .map_err(|_| String::from("glass mipchain allocation failed"))?;
        Ok(GlassGl {
            down,
            up,
            show,
            show_loc,
            vao,
            fbo,
            tex,
            size: [0, 0],
        })
    }
}

#[cfg(feature = "glow")]
unsafe fn draw_frost(
    gl: &glow::Context,
    g: &mut GlassGl,
    info: &egui::PaintCallbackInfo,
    f: Frost,
    bright: f32,
) {
    unsafe {
        let [sw, sh] = info.screen_size_px.map(|v| v as i32);
        if sw <= 0 || sh <= 0 {
            return;
        }
        if g.size != [sw, sh] {
            g.size = [sw, sh];
            for (i, t) in g.tex.iter().enumerate() {
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    (sw >> (i + 1)).max(1),
                    (sh >> (i + 1)).max(1),
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
            }
        }
        let vp = info.viewport_in_pixels();
        if vp.width_px <= 0 || vp.height_px <= 0 {
            return;
        }
        let sigma = (f.look[0] * info.pixels_per_point).max(1.0);
        let n = ((sigma / 1.5).log2().ceil() as i32).clamp(1, LEVELS as i32 - 1) as usize;
        let offset = (sigma / (1.5 * (1u32 << (n - 1)) as f32)).clamp(0.6, 2.0);
        let pad = (sigma * 2.5) as i32 + (2 << n);

        let snap = 1 << n;
        let x0 = ((vp.left_px - pad).max(0) / snap) * snap;
        let y0 = ((vp.from_bottom_px - pad).max(0) / snap) * snap;
        let x1 = (((vp.left_px + vp.width_px + pad).min(sw) + snap - 1) / snap * snap).min(sw);
        let y1 = (((vp.from_bottom_px + vp.height_px + pad).min(sh) + snap - 1) / snap * snap)
            .min(sh);
        if x1 <= x0 || y1 <= y0 {
            return;
        }

        let lv = |i: usize| {
            (
                x0 >> (i + 1),
                y0 >> (i + 1),
                (x1 >> (i + 1)).max((x0 >> (i + 1)) + 1),
                (y1 >> (i + 1)).max((y0 >> (i + 1)) + 1),
            )
        };
        let tex_size =
            |i: usize| ((sw >> (i + 1)).max(1) as f32, (sh >> (i + 1)).max(1) as f32);
        let src_box = |i: usize| {
            let (a, b, c, d) = lv(i);
            let (w, h) = tex_size(i);
            [a as f32 / w, b as f32 / h, c as f32 / w, d as f32 / h]
        };

        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::BLEND);
        gl.bind_vertex_array(Some(g.vao));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(g.fbo));
        gl.framebuffer_texture_2d(
            glow::DRAW_FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(g.tex[0]),
            0,
        );
        let (a, b, c, d) = lv(0);
        gl.blit_framebuffer(
            x0,
            y0,
            x1,
            y1,
            a,
            b,
            c,
            d,
            glow::COLOR_BUFFER_BIT,
            glow::LINEAR,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));

        let set = |p: &GlassProgram, src: [f32; 4], step: [f32; 2]| {
            gl.use_program(Some(p.program));
            gl.uniform_1_i32(p.tex.as_ref(), 0);
            gl.uniform_4_f32(p.src.as_ref(), src[0], src[1], src[2], src[3]);
            gl.uniform_2_f32(p.step.as_ref(), step[0], step[1]);
        };

        for i in 1..n {
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(g.tex[i]),
                0,
            );
            let (a, b, c, d) = lv(i);
            gl.viewport(a, b, c - a, d - b);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[i - 1]));
            let (w, h) = tex_size(i - 1);
            set(&g.down, src_box(i - 1), [offset / w, offset / h]);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }

        for i in (0..n.saturating_sub(1)).rev() {
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(g.tex[i]),
                0,
            );
            let (a, b, c, d) = lv(i);
            gl.viewport(a, b, c - a, d - b);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[i + 1]));
            let (w, h) = tex_size(i + 1);
            set(&g.up, src_box(i + 1), [offset * 0.5 / w, offset * 0.5 / h]);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }

        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.enable(glow::BLEND);
        gl.enable(glow::SCISSOR_TEST);
        let clip = info.clip_rect_in_pixels();
        gl.scissor(
            clip.left_px,
            clip.from_bottom_px,
            clip.width_px,
            clip.height_px,
        );
        gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
        gl.bind_texture(glow::TEXTURE_2D, Some(g.tex[0]));

        let (w, h) = tex_size(0);
        let src = [
            vp.left_px as f32 * 0.5 / w,
            vp.from_bottom_px as f32 * 0.5 / h,
            (vp.left_px + vp.width_px) as f32 * 0.5 / w,
            (vp.from_bottom_px + vp.height_px) as f32 * 0.5 / h,
        ];
        set(&g.show, src, [0.0, 0.0]);
        let ppp = info.pixels_per_point;
        let [size, radius, opacity, saturate, contrast, fade, brightness] = g.show_loc.each_ref();
        gl.uniform_2_f32(size.as_ref(), vp.width_px as f32, vp.height_px as f32);
        gl.uniform_1_f32(
            radius.as_ref(),
            (f.radius * ppp).min(vp.width_px.min(vp.height_px) as f32 / 2.0),
        );
        gl.uniform_1_f32(opacity.as_ref(), f.opacity.clamp(0.0, 1.0));
        gl.uniform_1_f32(saturate.as_ref(), f.look[1]);
        gl.uniform_1_f32(contrast.as_ref(), f.look[2]);
        gl.uniform_1_f32(fade.as_ref(), f.fade * ppp);
        gl.uniform_1_f32(brightness.as_ref(), bright);
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ThemeContextExt, install};

    #[test]
    fn unfrosted_surfaces_clamp_minimum_readable_alpha() {
        let ctx = Context::default();
        install(&ctx);
        ctx.set_preset("liquid-glass");

        // Without an installed OpenGL GlassGl pipeline on `ctx`, `glass_ready(&ctx)` must be false
        // even when `ThemeState::glass_enabled` is true.
        assert!(ctx.theme_state().glass_enabled);
        assert!(!glass_ready(&ctx));
        assert!(!ctx.ui_theme().glass_ready);

        let min_alpha = (0.85 * 255.0) as u8;
        let tok = ctx.tokens();
        assert!(
            tok.menu_fill.a() >= min_alpha,
            "menu_fill alpha {} fell below minimum readable alpha {min_alpha}",
            tok.menu_fill.a()
        );
        assert!(
            tok.dialog_fill.a() >= min_alpha,
            "dialog_fill alpha {} fell below minimum readable alpha {min_alpha}",
            tok.dialog_fill.a()
        );
        assert!(
            tok.toast_fill.a() >= min_alpha,
            "toast_fill alpha {} fell below minimum readable alpha {min_alpha}",
            tok.toast_fill.a()
        );

        // Calling frost / frost_bright without GL or with non-finite parameters must never panic.
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 60.0));
            frost(ui.painter(), rect, Frost::default());
            frost_bright(
                ui.painter(),
                rect,
                Frost {
                    look: [24.0, 1.4, 1.05],
                    radius: 14.0,
                    opacity: 0.9,
                    fade: 12.0,
                },
                1.1,
            );
            frost_bright(
                ui.painter(),
                Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::ZERO),
                Frost {
                    look: [f32::NAN, 1.0, 1.0],
                    radius: -5.0,
                    opacity: f32::NAN,
                    fade: f32::NAN,
                },
                f32::NAN,
            );
        })
        .textures_delta
        .clear();
    }
}
