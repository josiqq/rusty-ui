// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Desktop runner and custom `Titlebar` (`desktop.rs`).

use std::time::{Duration, Instant};

use egui::{
    Color32, CursorIcon, Id, Order, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind,
    Ui, ViewportCommand, pos2, vec2,
};

use crate::effects::backdrop::WindowBackdrop;
use crate::theme::{Appearance, ThemeContextExt, animations, colors};
use crate::utils::input::{Autoscroll, SmoothWheel, named};

/// Who draws the title bar on the desktop window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitlebarMode {
    #[default]
    Auto,
    Custom,
    Native,
}

/// Which side a notch or its buttons anchor to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchSide {
    Start,
    End,
}

/// Configuration options for the desktop runner.
#[derive(Clone, Debug)]
pub struct DesktopConfig {
    pub app_id: String,
    pub title: String,
    pub inner_size: [f32; 2],
    pub min_inner_size: [f32; 2],
    pub titlebar: TitlebarMode,
    pub backdrop: WindowBackdrop,
    pub initial_preset: Option<String>,
    pub appearance: Appearance,
    pub smoke_frames: Option<u32>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            app_id: "rusty-ui-app".into(),
            title: "Rusty UI".into(),
            inner_size: [1280.0, 800.0],
            min_inner_size: [520.0, 420.0],
            titlebar: TitlebarMode::Auto,
            backdrop: WindowBackdrop::None,
            initial_preset: None,
            appearance: Appearance::System,
            smoke_frames: None,
        }
    }
}

/// Trait implemented by desktop applications powered by `rusty-ui`.
pub trait DesktopApp {
    fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar);
    fn top_notch(&mut self, _ui: &mut Ui) {}
    fn on_exit(&mut self) {}
}

/// Frame rate pacer to prevent running wild when vsync is disabled.
#[derive(Debug)]
pub struct FramePacer {
    last: Instant,
    gap: Option<Duration>,
}

impl Default for FramePacer {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            gap: None,
        }
    }
}

impl FramePacer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_fps(hz: f64) -> Self {
        let gap = if hz > 0.0 {
            Some(Duration::from_secs_f64(1.0 / hz))
        } else {
            None
        };
        Self {
            last: Instant::now(),
            gap,
        }
    }

    pub fn frame(&mut self, ctx: &egui::Context) {
        if ctx.current_pass_index() > 0 {
            return;
        }
        let now = Instant::now();
        if let Some(gap) = self.gap {
            let next = self.last + gap;
            if next > now {
                std::thread::sleep(next - now);
            }
        }
        self.last = Instant::now();
    }
}

/// Custom titlebar controller and renderer.
pub struct Titlebar {
    mode: TitlebarMode,
    height: f32,
    custom: bool,
    taken_end: f32,
    taken_start: f32,
}

impl Titlebar {
    pub const HEIGHT: f32 = 56.0;
    pub const NOTCH_H: f32 = 32.0;
    pub const NOTCH_BUTTON: egui::Vec2 = vec2(30.0, 24.0);
    pub const NOTCH_TOP: f32 = 3.0;
    pub const NOTCH_GAP: f32 = 2.0;
    pub const NOTCH_PAD_EDGE: f32 = 3.0;
    pub const NOTCH_PAD_IN: f32 = 8.0;
    pub const NOTCH_FLARE: f32 = 8.0;
    pub const NOTCH_CURVE: f32 = 14.0;
    pub const NOTCH_SEP: f32 = 7.0;
    pub const BUTTONS_W: f32 = 3.0 * Self::NOTCH_BUTTON.x + 2.0 * Self::NOTCH_GAP;
    pub const EDGE: f32 = 5.0;
    pub const CORNER: f32 = 14.0;

    pub fn new(mode: TitlebarMode) -> Self {
        let custom = match mode {
            TitlebarMode::Custom => true,
            TitlebarMode::Native => false,
            TitlebarMode::Auto => {
                if cfg!(windows) {
                    true
                } else if cfg!(target_os = "macos") {
                    false
                } else {
                    // Linux: Auto uses custom when frameless or GNOME Wayland
                    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
                    let gnome = std::env::var("XDG_CURRENT_DESKTOP")
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .contains("gnome");
                    wayland && gnome
                }
            }
        };
        Self {
            mode,
            height: Self::HEIGHT,
            custom,
            taken_end: 0.0,
            taken_start: 0.0,
        }
    }

    pub fn mode(&self) -> TitlebarMode {
        self.mode
    }

    pub fn is_custom(&self) -> bool {
        self.custom
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn edge_inset(&self) -> f32 {
        if self.custom { Self::EDGE } else { 0.0 }
    }

    /// Configures an `egui::ViewportBuilder` with appropriate decoration and titlebar settings
    /// based on this titlebar's active mode.
    pub fn viewport_builder(&self, mut builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        if self.custom {
            builder = builder.with_decorations(false);
        } else if cfg!(target_os = "macos") {
            builder = builder
                .with_fullsize_content_view(true)
                .with_titlebar_shown(false)
                .with_title_shown(false);
        }
        builder
    }

    fn notch_body(&self, ctx: &egui::Context, side: NotchSide) -> Option<Rect> {
        if !self.custom {
            return None;
        }
        let s = ctx.content_rect();
        let px = 1.0 / ctx.pixels_per_point();
        let snap = |x: f32| (x / px).round() * px;
        match side {
            NotchSide::End => {
                let items = (self.taken_end - Self::NOTCH_GAP).max(0.0);
                let w = Self::NOTCH_PAD_EDGE
                    + Self::BUTTONS_W
                    + if items > 0.0 { Self::NOTCH_SEP + items } else { 0.0 }
                    + Self::NOTCH_PAD_IN;
                Some(Rect::from_min_max(
                    pos2(snap(s.right() - w), s.top()),
                    pos2(s.right(), snap(s.top() + Self::NOTCH_H)),
                ))
            }
            NotchSide::Start => {
                let items = (self.taken_start - Self::NOTCH_GAP).max(0.0);
                (items > 0.0).then(|| {
                    Rect::from_min_max(
                        s.min,
                        pos2(snap(s.left() + Self::NOTCH_PAD_EDGE + items + Self::NOTCH_PAD_IN), snap(s.top() + Self::NOTCH_H)),
                    )
                })
            }
        }
    }

    pub fn buttons_rect(&self, ctx: &egui::Context) -> Option<Rect> {
        self.notch_body(ctx, NotchSide::End)
            .map(|b| b.with_min_x(b.left() - Self::NOTCH_FLARE))
    }

    pub fn right_gap(&self, ctx: &egui::Context, row: Rect, normal: f32) -> f32 {
        let overlap = self.buttons_rect(ctx).map_or(0.0, |b| (row.right() - b.left()).max(0.0));
        if overlap > 0.0 {
            overlap + 10.0
        } else {
            normal
        }
    }

    pub fn left_gap(&self, _ctx: &egui::Context, _row: Rect, normal: f32) -> f32 {
        normal
    }

    pub fn notch_ui(&mut self, ui: &mut Ui, side: NotchSide, width: f32) -> Option<Ui> {
        if !self.custom {
            return None;
        }
        let ctx = ui.ctx();
        let s = ctx.content_rect();
        let (x0, x1, layout) = match side {
            NotchSide::End => {
                let right = s.right() - Self::NOTCH_PAD_EDGE - Self::BUTTONS_W - Self::NOTCH_SEP - self.taken_end;
                self.taken_end += width + Self::NOTCH_GAP;
                (right - width, right, egui::Layout::right_to_left(egui::Align::Center))
            }
            NotchSide::Start => {
                let left = s.left() + Self::NOTCH_PAD_EDGE + self.taken_start;
                self.taken_start += width + Self::NOTCH_GAP;
                (left, left + width, egui::Layout::left_to_right(egui::Align::Center))
            }
        };

        let items_layer = egui::LayerId::new(Order::Foreground, Id::unique("notch-items"));
        let rect = Rect::from_x_y_ranges(x0..=x1, s.top() + Self::NOTCH_TOP..=s.top() + Self::NOTCH_TOP + Self::NOTCH_BUTTON.y);
        let mut child = ui.new_child(egui::UiBuilder::new().layer_id(items_layer).max_rect(rect).layout(layout));
        child.set_clip_rect(s);
        child.set_opacity(1.0);
        child.spacing_mut().item_spacing.x = 0.0;
        Some(child)
    }

    /// Clears per-frame notch reservations. The desktop runner calls this at the start of
    /// every frame; call it yourself when driving a `Titlebar` outside the runner.
    pub fn begin_frame(&mut self) {
        self.taken_end = 0.0;
        self.taken_start = 0.0;
    }

    /// Registers the window-drag strip across the top `height` points. Call it before laying
    /// out the app (the runner does) so widgets placed in that strip, such as a top bar's
    /// buttons, sit above it and keep their clicks; only empty space drags the window.
    pub fn drag_strip(&self, ui: &Ui) {
        if !self.custom {
            return;
        }
        let screen = ui.ctx().content_rect();
        let strip = Rect::from_min_size(screen.min, vec2(screen.width(), self.height));
        self.drag_area(ui, strip, "top-strip");
    }

    /// Lays out `add` inside the leading (start) notch, sizing the notch to its contents.
    /// Does nothing when the titlebar is native, since the OS already draws the title there.
    pub fn start_notch_contents(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        if !self.custom {
            return;
        }
        let s = ui.ctx().content_rect();
        let left = s.left() + Self::NOTCH_PAD_EDGE + Self::NOTCH_PAD_IN + self.taken_start;
        let max_w = (s.width() * 0.4).max(0.0);
        let rect = Rect::from_x_y_ranges(
            left..=left + max_w,
            s.top() + Self::NOTCH_TOP..=s.top() + Self::NOTCH_TOP + Self::NOTCH_BUTTON.y,
        );
        let items_layer = egui::LayerId::new(Order::Foreground, Id::unique("notch-start-items"));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .layer_id(items_layer)
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.set_clip_rect(s);
        add(&mut child);
        let used = child.min_rect().width();
        if used > 0.5 {
            self.taken_start += Self::NOTCH_PAD_IN + used + Self::NOTCH_GAP;
        }
    }

    pub fn drag_area(&self, ui: &Ui, rect: Rect, id: &str) {
        if !self.custom {
            return;
        }
        let resp = ui.interact(rect, Id::unique(("titlebar-drag", id)), Sense::click());
        let pressed_here = resp.id.with("pressed");
        let (pressed, down, dragging) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.is_decidedly_dragging(),
            )
        });
        if pressed {
            let here = resp.is_pointer_button_down_on();
            ui.ctx().data_mut(|d| d.insert_temp(pressed_here, here));
        } else if !down {
            ui.ctx().data_mut(|d| d.remove::<bool>(pressed_here));
        }
        if !resp.double_clicked()
            && down
            && dragging
            && ui.ctx().data_mut(|d| d.remove_temp::<bool>(pressed_here)).unwrap_or(false)
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if resp.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
    }

    fn paint_notch(&self, painter: &egui::Painter, body: Rect, side: NotchSide, fill: Color32) {
        let corner = match side {
            NotchSide::End => egui::CornerRadius { sw: Self::NOTCH_CURVE as u8, ..Default::default() },
            NotchSide::Start => egui::CornerRadius { se: Self::NOTCH_CURVE as u8, ..Default::default() },
        };
        painter.rect_filled(body, corner, fill);

        let px = 1.0 / painter.ctx().pixels_per_point();
        let (k, c, from, to) = match side {
            NotchSide::End => (
                body.left_top(),
                pos2(body.left() - Self::NOTCH_FLARE, body.top() + Self::NOTCH_FLARE),
                -std::f32::consts::FRAC_PI_2,
                0.0,
            ),
            NotchSide::Start => (
                body.right_top(),
                pos2(body.right() + Self::NOTCH_FLARE, body.top() + Self::NOTCH_FLARE),
                -std::f32::consts::FRAC_PI_2,
                -std::f32::consts::PI,
            ),
        };
        let clear = colors::with_alpha(fill, 0.0);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(k, fill);
        const N: u32 = 12;
        for i in 0..=N {
            let a = from + (to - from) * i as f32 / N as f32;
            let dir = vec2(a.cos(), a.sin());
            mesh.colored_vertex(c + dir * (Self::NOTCH_FLARE + px / 2.0), fill);
            mesh.colored_vertex(c + dir * (Self::NOTCH_FLARE - px / 2.0), clear);
        }
        for i in 0..N {
            let (s0, t0, s1, t1) = (1 + 2 * i, 2 + 2 * i, 3 + 2 * i, 4 + 2 * i);
            mesh.add_triangle(0, s0, s1);
            mesh.add_triangle(s0, t0, s1);
            mesh.add_triangle(t0, t1, s1);
        }
        painter.add(mesh);
    }

    pub fn paint_and_interact(&mut self, ui: &mut Ui) {
        if !self.custom {
            return;
        }
        let ctx = ui.ctx();
        let screen = ctx.content_rect();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));


        // Paint notch body and window buttons
        let body_end = self.notch_body(ctx, NotchSide::End);
        let body_start = self.notch_body(ctx, NotchSide::Start);
        let fill = if ui.tokens().light {
            colors::with_alpha(Color32::WHITE, 0.65)
        } else {
            colors::with_alpha(Color32::BLACK, 0.48)
        };

        if let Some(body) = body_end {
            self.paint_notch(ui.painter(), body, NotchSide::End, fill);
            self.drag_area(ui, body, "notch-end");

            let items = (self.taken_end - Self::NOTCH_GAP).max(0.0);
            if items > 0.0 {
                let x = screen.right() - Self::NOTCH_PAD_EDGE - Self::BUTTONS_W - Self::NOTCH_SEP / 2.0;
                let mid = screen.top() + Self::NOTCH_TOP + Self::NOTCH_BUTTON.y / 2.0;
                ui.painter().vline(x, mid - 7.0..=mid + 7.0, Stroke::new(1.0, ui.tokens().glass(0.18)));
            }

            let left = screen.right() - Self::NOTCH_PAD_EDGE - Self::BUTTONS_W;
            let kinds = [
                (0, "Minimize", ViewportCommand::Minimized(true)),
                (
                    1,
                    if max { "Restore" } else { "Maximize" },
                    if max { ViewportCommand::Maximized(false) } else { ViewportCommand::Maximized(true) },
                ),
                (2, "Close", ViewportCommand::Close),
            ];

            for (i, name, cmd) in kinds {
                let r = Rect::from_min_size(
                    pos2(left + i as f32 * (Self::NOTCH_BUTTON.x + Self::NOTCH_GAP), screen.top() + Self::NOTCH_TOP),
                    Self::NOTCH_BUTTON,
                );
                let hit = if i == 2 {
                    Rect::from_min_max(pos2(r.left(), screen.top()), pos2(screen.right(), body.bottom()))
                } else {
                    Rect::from_min_max(pos2(r.left(), screen.top()), pos2(r.right(), body.bottom()))
                };

                let resp = named(ui.interact(hit, Id::unique(("win-btn", i)), Sense::click()), name)
                    .on_hover_cursor(CursorIcon::PointingHand);
                let h = animations::anim_bool(ctx, resp.id.with("h"), resp.hovered(), 0.12);
                let down = resp.is_pointer_button_down_on();

                let (btn_fill, fg) = if i == 2 {
                    let red = if down { Color32::from_rgb(0xB8, 0x0F, 0x1D) } else { Color32::from_rgb(0xE8, 0x11, 0x23) };
                    (colors::with_alpha(red, h), colors::lerp_color(ui.tokens().text_dim, Color32::WHITE, h))
                } else {
                    (ui.tokens().glass(if down { 0.20 } else { 0.14 } * h), colors::lerp_color(ui.tokens().text_dim, ui.tokens().text, h))
                };

                if h > 0.0 {
                    ui.painter().rect_filled(r, 7.0, btn_fill);
                }

                let px = 1.0 / ctx.pixels_per_point();
                let c = pos2((r.center().x / px).round() * px + px / 2.0, (r.center().y / px).round() * px + px / 2.0);
                let s = Stroke::new(1.0, fg);
                match i {
                    0 => {
                        ui.painter().line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
                    }
                    1 => {
                        if max {
                            ui.painter().rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), 1.5, s, StrokeKind::Middle);
                            let b = Rect::from_center_size(c + vec2(1.0, -1.0), vec2(8.0, 8.0));
                            ui.painter().line_segment([pos2(b.left() + 2.0, b.top()), b.right_top()], s);
                            ui.painter().line_segment([b.right_top(), pos2(b.right(), b.bottom() - 2.0)], s);
                        } else {
                            ui.painter().rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 2.0, s, StrokeKind::Middle);
                        }
                    }
                    2 => {
                        ui.painter().line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                        ui.painter().line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s);
                    }
                    _ => {}
                }

                if resp.clicked() {
                    ctx.send_viewport_cmd(cmd);
                }
            }
        }

        if let Some(body) = body_start {
            self.paint_notch(ui.painter(), body, NotchSide::Start, fill);
            self.drag_area(ui, body, "notch-start");
        }

        // 8-way window resize edges (active when custom and not maximized)
        if !max {
            let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
            let edges = [
                (Rect::from_min_max(pos2(l + Self::CORNER, t), pos2(r - Self::CORNER, t + Self::EDGE)), ResizeDirection::North, CursorIcon::ResizeNorth),
                (Rect::from_min_max(pos2(l + Self::CORNER, b - Self::EDGE), pos2(r - Self::CORNER, b)), ResizeDirection::South, CursorIcon::ResizeSouth),
                (Rect::from_min_max(pos2(l, t + Self::CORNER), pos2(l + Self::EDGE, b - Self::CORNER)), ResizeDirection::West, CursorIcon::ResizeWest),
                (Rect::from_min_max(pos2(r - Self::EDGE, t + Self::CORNER), pos2(r, b - Self::CORNER)), ResizeDirection::East, CursorIcon::ResizeEast),
                (Rect::from_min_max(pos2(l, t), pos2(l + Self::CORNER, t + Self::EDGE)), ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
                (Rect::from_min_max(pos2(l, t), pos2(l + Self::EDGE, t + Self::CORNER)), ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
                (Rect::from_min_max(pos2(r - Self::CORNER, t), pos2(r, t + Self::EDGE)), ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
                (Rect::from_min_max(pos2(r - Self::EDGE, t), pos2(r, t + Self::CORNER)), ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
                (Rect::from_min_max(pos2(l, b - Self::EDGE), pos2(l + Self::CORNER, b)), ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
                (Rect::from_min_max(pos2(l, b - Self::CORNER), pos2(l + Self::EDGE, b)), ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
                (Rect::from_min_max(pos2(r - Self::CORNER, b - Self::EDGE), pos2(r, b)), ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
                (Rect::from_min_max(pos2(r - Self::EDGE, b - Self::CORNER), pos2(r, b)), ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
            ];

            let pressed = ui.input(|inp| inp.pointer.primary_pressed());
            let resize_layer = egui::LayerId::new(Order::Tooltip, Id::unique("resize-edges"));
            let mut r_ui = ui.new_child(egui::UiBuilder::new().layer_id(resize_layer).max_rect(screen));
            r_ui.set_clip_rect(screen);
            for (i, (rect, dir, cursor)) in edges.into_iter().enumerate() {
                let resp = r_ui.interact(rect, Id::unique(("resize-edge", i)), Sense::CLICK | Sense::DRAG)
                    .on_hover_cursor(cursor);
                if resp.is_pointer_button_down_on() && pressed {
                    r_ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        }
    }
}

/// Internal wrapper adapting [`DesktopApp`] to [`eframe::App`].
struct DesktopAppRunner {
    app: Box<dyn DesktopApp>,
    titlebar: Titlebar,
    pacer: FramePacer,
    smooth_wheel: SmoothWheel,
    autoscroll: Autoscroll,
    frames_rendered: u32,
    smoke_limit: Option<u32>,
    backdrop: WindowBackdrop,
    ctx: egui::Context,
}

impl eframe::App for DesktopAppRunner {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.backdrop != WindowBackdrop::None {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let [r, g, b, _] = Color32::from_gray(18).to_normalized_gamma_f32();
            [r, g, b, 1.0]
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pacer.frame(ctx);
    }

    /// Smooth scrolling and middle-click autoscroll rewrite the window's events here,
    /// before egui sees them (as ytm-rs does): wheel notches become eased pixel glides and
    /// touchpad flicks coast after lift-off.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.smooth_wheel.filter_raw_input(raw) {
            ctx.request_repaint();
        }
        if self.autoscroll.filter(&mut raw.events, raw.time, raw.predicted_dt) {
            ctx.request_repaint();
        }
        if self.autoscroll.active() {
            self.smooth_wheel.stop();
        }
        self.autoscroll.tell(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        self.titlebar.begin_frame();
        self.titlebar.drag_strip(ui);
        let app = &mut self.app;
        self.titlebar.start_notch_contents(ui, |ui| app.top_notch(ui));
        self.app.ui(ui, &mut self.titlebar);
        self.titlebar.paint_and_interact(ui);

        self.frames_rendered += 1;
        if let Some(limit) = self.smoke_limit {
            if self.frames_rendered >= limit {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    #[cfg(feature = "glow")]
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.app.on_exit();
        if let Some(gl) = gl {
            // Clean up per-context frosted glass resources
            crate::effects::blur::destroy_glass(&self.ctx, gl);
        }
    }

    #[cfg(not(feature = "glow"))]
    fn on_exit(&mut self) {
        self.app.on_exit();
    }
}

/// Runs a desktop application with `DesktopConfig` and builder closure.
pub fn run_desktop(
    config: DesktopConfig,
    build: impl FnOnce(&eframe::CreationContext<'_>) -> Box<dyn DesktopApp> + 'static,
) -> eframe::Result {
    // Check smoke mode triggers
    let env_smoke = std::env::var_os("RUSTY_UI_SMOKE").is_some();
    let cli_smoke = std::env::args().any(|a| a == "--smoke");
    let smoke_requested = config.smoke_frames.is_some() || env_smoke || cli_smoke;
    let smoke_frames = config.smoke_frames.unwrap_or(5);

    // Detect display server availability on Linux (verifying socket presence when env var is set)
    let has_display = if cfg!(target_os = "linux") {
        let wayland_ok = if let Some(wayland_disp) = std::env::var_os("WAYLAND_DISPLAY") {
            if let Some(xdg) = std::env::var_os("XDG_RUNTIME_DIR") {
                std::path::Path::new(&xdg).join(wayland_disp).exists()
            } else {
                false
            }
        } else {
            false
        };

        let x11_ok = if let Ok(display) = std::env::var("DISPLAY") {
            if let Some(colon) = display.find(':') {
                let rest = &display[colon + 1..];
                let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !num.is_empty() {
                    let sock = format!("/tmp/.X11-unix/X{}", num);
                    std::path::Path::new(&sock).exists()
                } else {
                    true
                }
            } else {
                false
            }
        } else {
            false
        };

        wayland_ok || x11_ok
    } else {
        true
    };

    // Headless smoke test fallback
    if smoke_requested && !has_display {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        if let Some(p) = &config.initial_preset {
            ctx.set_preset(p);
        }
        ctx.update_theme(|t| t.appearance = config.appearance);

        let mut app = build(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let mut titlebar = Titlebar::new(config.titlebar);

        for (w, h) in [(1280.0, 800.0), (640.0, 520.0)] {
            for f in 0..smoke_frames {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    time: Some(f as f64 * 0.016),
                    ..Default::default()
                };
                ctx.run_ui(raw, |ui| {
                    titlebar.begin_frame();
                    titlebar.drag_strip(ui);
                    titlebar.start_notch_contents(ui, |ui| app.top_notch(ui));
                    app.ui(ui, &mut titlebar);
                    titlebar.paint_and_interact(ui);
                })
                .textures_delta
                .clear();
            }
        }
        app.on_exit();
        return Ok(());
    }

    let titlebar_mode = config.titlebar;
    let initial_preset = config.initial_preset.clone();
    let appearance = config.appearance;
    let backdrop = config.backdrop;
    let smoke_limit = if smoke_requested { Some(smoke_frames) } else { None };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&config.title)
        .with_app_id(&config.app_id)
        .with_inner_size(config.inner_size)
        .with_min_inner_size(config.min_inner_size);

    let tb_helper = Titlebar::new(titlebar_mode);
    viewport = tb_helper.viewport_builder(viewport);
    if backdrop != WindowBackdrop::None {
        viewport = viewport.with_transparent(true);
    }

    let options = eframe::NativeOptions {
        viewport,
        #[cfg(feature = "glow")]
        renderer: eframe::Renderer::Glow,
        #[cfg(not(feature = "glow"))]
        renderer: eframe::Renderer::default(),
        ..Default::default()
    };

    eframe::run_native(
        &config.title,
        options,
        Box::new(move |cc| {
            crate::theme::install(&cc.egui_ctx);
            if let Some(p) = &initial_preset {
                cc.egui_ctx.set_preset(p);
            }
            cc.egui_ctx.update_theme(|t| t.appearance = appearance);

            #[cfg(feature = "images")]
            egui_extras::install_image_loaders(&cc.egui_ctx);

            #[cfg(feature = "glow")]
            if let Some(gl) = cc.gl.as_ref() {
                crate::effects::blur::install_glass(&cc.egui_ctx, gl);
            }

            let app = build(cc);
            let ctx = cc.egui_ctx.clone();
            Ok(Box::new(DesktopAppRunner {
                app,
                titlebar: Titlebar::new(titlebar_mode),
                pacer: FramePacer::new(),
                smooth_wheel: SmoothWheel::new(),
                autoscroll: Autoscroll::new(),
                frames_rendered: 0,
                smoke_limit,
                backdrop,
                ctx,
            }))
        }),
    )
}

pub use run_desktop as run;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titlebar_modes_and_edge_insets() {
        let tb_custom = Titlebar::new(TitlebarMode::Custom);
        assert!(tb_custom.is_custom());
        assert_eq!(tb_custom.edge_inset(), Titlebar::EDGE);

        let vb = tb_custom.viewport_builder(egui::ViewportBuilder::default());
        assert_eq!(vb.decorations, Some(false));

        let tb_native = Titlebar::new(TitlebarMode::Native);
        assert!(!tb_native.is_custom());
        assert_eq!(tb_native.edge_inset(), 0.0);

        let vb_nat = tb_native.viewport_builder(egui::ViewportBuilder::default());
        if !cfg!(target_os = "macos") {
            assert_ne!(vb_nat.decorations, Some(false));
        }
    }

    struct TestApp {
        frames: u32,
    }

    impl DesktopApp for TestApp {
        fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar) {
            self.frames += 1;
            titlebar.paint_and_interact(ui);
        }
    }

    #[test]
    fn smoke_runner_executes_headless_frames() {
        let config = DesktopConfig {
            smoke_frames: Some(5),
            ..Default::default()
        };
        let result = run_desktop(config, |_cc| Box::new(TestApp { frames: 0 }));
        assert!(result.is_ok());
    }

    #[test]
    fn frame_pacer_pacing_without_panic() {
        let mut pacer = FramePacer::with_fps(60.0);
        let ctx = egui::Context::default();
        pacer.frame(&ctx);
    }
}
