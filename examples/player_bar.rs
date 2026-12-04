// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

//! Dedicated PlaybackBar Studio & Audio Reactive Backdrop (`player_bar.rs`).
//!
//! Demonstrates:
//! - 1-click Preset Switcher (docked, frosted floating pill, spinning vinyl disc, spotlight stage)
//! - Audio-reactive KawarpBackground with simulated beat wave
//! - Play/pause & buffering toggles
//! - A-B loop controls and right-click instructions
//! - Long marquee title scrolling with hover fade
//! - Multiple tracks with procedural cover generation and accent extraction
//! - Live PlaybackBarOutput event stream logging

mod common;

use common::{ShellRects, caption};
use egui::*;
use rusty_ui::prelude::*;
use rusty_ui::theme::typography;

// ------------------------------------------------------------------ Procedural Artwork Generation

fn generate_procedural_image(seed: u32, w: usize, h: usize) -> ColorImage {
    let mut pixels = Vec::with_capacity(w * h);
    let s = seed as f32;
    for y in 0..h {
        let ty = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let tx = x as f32 / w.max(1) as f32;
            let r = (((tx * 3.1415 + s * 1.1).sin() * 0.5 + 0.5) * 235.0 + 20.0) as u8;
            let g = (((ty * 3.1415 + s * 1.7).cos() * 0.5 + 0.5) * 215.0 + 25.0) as u8;
            let b = ((((tx + ty) * 2.718 + s * 0.9).sin() * 0.5 + 0.5) * 240.0 + 15.0) as u8;
            pixels.push(Color32::from_rgb(r, g, b));
        }
    }
    ColorImage {
        size: [w, h],
        source_size: vec2(w as f32, h as f32),
        pixels,
    }
}

// ------------------------------------------------------------------ Demo Tracks

struct DemoTrack {
    title: &'static str,
    artist: &'static str,
    album: &'static str,
    duration: f32,
    badge: Option<char>,
    seed: u32,
}

const DEMO_TRACKS: [DemoTrack; 3] = [
    DemoTrack {
        title: "Celestial Supercluster Symphony — Extended Master Acoustic Mix",
        artist: "Starlight Chamber Orchestra & Synth Collective",
        album: "Galactic Horizons (Deluxe 2026)",
        duration: 384.0,
        badge: Some('E'),
        seed: 77,
    },
    DemoTrack {
        title: "Retro Vinyl Groove",
        artist: "Analog Drift",
        album: "Lo-Fi Afterhours",
        duration: 215.0,
        badge: None,
        seed: 142,
    },
    DemoTrack {
        title: "Neon Pulse Highway",
        artist: "Cyber Synth",
        album: "Gridrunner OST",
        duration: 278.0,
        badge: Some('E'),
        seed: 289,
    },
];

// ------------------------------------------------------------------ Application State

struct PlayerBarDemoApp {
    track_idx: usize,
    playback_state: PlaybackState,
    kawarp_bg: KawarpBackground,
    cover_textures: Vec<TextureHandle>,
    cover_arts: Vec<Art>,
    long_title_mode: bool,
    log_events: Vec<String>,
}

impl PlayerBarDemoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut cover_textures = Vec::new();
        let mut cover_arts = Vec::new();

        for track in &DEMO_TRACKS {
            let img = generate_procedural_image(track.seed, 128, 128);
            let art = Art::from_color_image(&img).unwrap_or_else(Art::idle);
            let tex = cc.egui_ctx.load_texture(
                format!("demo-track-{}", track.seed),
                img,
                TextureOptions::LINEAR,
            );
            cover_textures.push(tex);
            cover_arts.push(art);
        }

        #[cfg(feature = "glow")]
        let kawarp_bg = cc.gl.as_ref()
            .and_then(|gl| KawarpBackground::new(gl).ok())
            .unwrap_or_else(KawarpBackground::new_cpu);

        #[cfg(not(feature = "glow"))]
        let kawarp_bg = KawarpBackground::new_cpu();

        if let Some(first_art) = cover_arts.first() {
            kawarp_bg.set_art(first_art.clone());
        }

        let mut playback_state = PlaybackState::default();
        playback_state.duration = DEMO_TRACKS[0].duration;
        playback_state.position = 48.0;
        playback_state.volume = 0.82;
        playback_state.playing = true;

        Self {
            track_idx: 0,
            playback_state,
            kawarp_bg,
            cover_textures,
            cover_arts,
            long_title_mode: true,
            log_events: vec!["PlaybackBar Studio initialized.".to_string()],
        }
    }

    fn apply_track(&mut self, ctx: &egui::Context, idx: usize) {
        self.track_idx = idx % DEMO_TRACKS.len();
        let track = &DEMO_TRACKS[self.track_idx];
        self.playback_state.duration = track.duration;
        self.playback_state.position = 0.0;
        if let Some(art) = self.cover_arts.get(self.track_idx) {
            self.kawarp_bg.set_art(art.clone());
            ctx.update_theme(|t| t.accent = art.accent);
        }
        self.log(format!("Switched to track {}: {}", self.track_idx + 1, track.title));
    }

    fn log(&mut self, msg: String) {
        if self.log_events.len() >= 12 {
            self.log_events.remove(0);
        }
        self.log_events.push(msg);
    }
}

impl DesktopApp for PlayerBarDemoApp {
    fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.stable_dt);

        // Advance playback smoothly
        if self.playback_state.playing && !self.playback_state.buffering {
            self.playback_state.position += dt;
            if let Some(ab) = self.playback_state.ab_loop {
                if let Some(end_pos) = ab.end { if self.playback_state.position >= end_pos {
                    self.playback_state.position = ab.start;
                } }
            } else if self.playback_state.position >= self.playback_state.duration {
                self.playback_state.position = 0.0;
            }
            ctx.request_repaint();
        }

        // Fullscreen audio-reactive Kawarp backdrop (simulated beat every ~0.5s)
        let full = ui.max_rect();
        let beat_pulse = ((now * 4.0).sin().abs() * 0.35 + 0.65) as f32;
        let kawarp_params = KawarpParams {
            time: (now * 0.8) as f32,
            blend: 1.0,
            dim: 0.28,
            intensity: 0.8 * beat_pulse,
            scale: 1.1,
            ..Default::default()
        };
        self.kawarp_bg.paint(ui.painter(), full, kawarp_params);
        ui.painter().rect_filled(full, 0.0, ui.tokens().panel(0.25));

        let shell = ShellRects::new(&ctx, titlebar, full, 84.0);

        // Header: title on the left, kept clear of the window buttons
        ui.scope_builder(UiBuilder::new().max_rect(shell.top.shrink2(vec2(8.0, 0.0))).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.label(RichText::new("PlaybackBar Studio").font(typography::bold(18.0)).color(ui.tokens().text));
            ui.add_space(10.0);
            ui.label(RichText::new("Audio-reactive backdrop · presets · A-B looping").font(typography::regular(12.5)).color(ui.tokens().text_dim));
        });

        let body = shell.body.shrink2(vec2(8.0, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);

            // Controls: preset switcher, playback simulation, track picker
            glass_panel(ui, |ui| {
                ui.set_width(ui.available_width());
                caption(ui, "PRESET");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    let presets = [
                        ("rusty-ui", "Docked"),
                        ("liquid-glass", "Frosted pill"),
                        ("vinyl-studio", "Spinning vinyl"),
                        ("spotlight-stage", "Top transport"),
                    ];
                    for (id, label) in presets {
                        let is_curr = ctx.preset().id == id;
                        if Chip::new(label, is_curr).style(ChipStyle::Filled).show(ui).clicked() {
                            ctx.set_preset(id);
                            self.log(format!("Applied preset '{id}'"));
                        }
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(36.0, 8.0);
                    ui.vertical(|ui| {
                        caption(ui, "PLAYBACK");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            if Pill::new(if self.playback_state.playing { "Pause" } else { "Play" })
                                .primary(true)
                                .show(ui)
                                .clicked()
                            {
                                self.playback_state.playing = !self.playback_state.playing;
                                self.log(format!("Playback toggled: playing={}", self.playback_state.playing));
                            }
                            checkbox(ui, &mut self.playback_state.buffering, "Buffering");
                            checkbox(ui, &mut self.long_title_mode, "Long marquee title");
                        });
                    });
                    ui.vertical(|ui| {
                        caption(ui, "TRACK");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let n = DEMO_TRACKS.len();
                            for (i, t) in DEMO_TRACKS.iter().enumerate() {
                                let seg = match i {
                                    0 => SegmentPos::First,
                                    i if i + 1 == n => SegmentPos::Last,
                                    _ => SegmentPos::Middle,
                                };
                                let label = format!("Track {}", i + 1);
                                let resp = Chip::new(&label, self.track_idx == i).segment(seg).show(ui);
                                if resp.on_hover_text(t.title).clicked() {
                                    self.apply_track(&ctx, i);
                                }
                            }
                        });
                    });
                });
            });

            // Visualizer + event log side by side, filling the remaining height
            let rest = ui.available_rect_before_wrap();
            let split = (rest.width() * 0.6).max(280.0).min(rest.width());
            let viz_rect = rest.with_max_x(rest.left() + split - 7.0);
            let log_rect = rest.with_min_x(rest.left() + split + 7.0);

            ui.scope_builder(UiBuilder::new().max_rect(viz_rect), |ui| {
                glass_panel(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.label(RichText::new("Audio visualizer").font(typography::semibold(14.5)).color(ui.tokens().text));
                    if let Some(ab) = self.playback_state.ab_loop {
                        let end_str = ab.end.map(|e| format!("{e:.1}s")).unwrap_or_else(|| "…".into());
                        ui.label(RichText::new(format!("A-B loop: {:.1}s — {end_str}", ab.start)).color(ui.tokens().accent));
                    } else {
                        ui.label(
                            RichText::new("A-B loop inactive · right-click the timeline to set A, then B")
                                .font(typography::regular(12.0))
                                .color(ui.tokens().text_dim),
                        );
                    }
                    ui.add_space(8.0);

                    let h = ui.available_height().clamp(60.0, 220.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                    let bars = 40;
                    let bar_w = rect.width() / bars as f32;
                    let live = self.playback_state.playing && !self.playback_state.buffering;
                    for i in 0..bars {
                        let phase = (i as f32 * 0.3) + (now as f32 * 5.0);
                        let h_factor = if live { phase.sin().abs() * 0.8 + 0.15 } else { 0.05 };
                        let bh = rect.height() * h_factor;
                        let bar_rect = Rect::from_min_max(
                            pos2(rect.left() + i as f32 * bar_w + 2.0, rect.bottom() - bh),
                            pos2(rect.left() + (i + 1) as f32 * bar_w - 2.0, rect.bottom()),
                        );
                        ui.painter().rect_filled(bar_rect, 3.0, ui.tokens().accent.gamma_multiply(0.85));
                    }
                });
            });

            ui.scope_builder(UiBuilder::new().max_rect(log_rect), |ui| {
                glass_panel(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.label(RichText::new("PlaybackBarOutput events").font(typography::semibold(14.5)).color(ui.tokens().text));
                    ui.add_space(6.0);
                    for (i, ev) in self.log_events.iter().rev().enumerate() {
                        let c = if i == 0 { ui.tokens().text } else { ui.tokens().text_dim };
                        ui.label(RichText::new(ev).font(typography::regular(12.0)).color(c));
                    }
                });
            });
        });

        // Bottom Persistent PlaybackBar
        ui.scope_builder(UiBuilder::new().max_rect(shell.bottom), |ui| {
            let track = &DEMO_TRACKS[self.track_idx];
            let title = if self.long_title_mode { track.title } else { "Short Title" };
            let artists = [TextLink { label: track.artist, clickable: true }];
            let album = TextLink { label: track.album, clickable: true };

            let cover_img = self.cover_textures.get(self.track_idx).map(CardImage::from).unwrap_or(CardImage::None);

            let meta = TrackMeta {
                title,
                badge: track.badge,
                artists: &artists,
                album: Some(album),
                cover: cover_img,
            };

            let out = PlaybackBar::new(&mut self.playback_state)
                .track(Some(meta))
                .backdrop_art(Some(&self.kawarp_bg))
                .show(ui);

            // Log interactions
            if out.toggle_play {
                self.playback_state.playing = !self.playback_state.playing;
                self.log("Event: toggle_play".into());
            }
            if out.prev {
                let prev_idx = if self.track_idx == 0 { DEMO_TRACKS.len() - 1 } else { self.track_idx - 1 };
                self.apply_track(&ctx, prev_idx);
                self.log("Event: prev_track".into());
            }
            if out.next {
                let next_idx = (self.track_idx + 1) % DEMO_TRACKS.len();
                self.apply_track(&ctx, next_idx);
                self.log("Event: next_track".into());
            }
            if let Some(pos) = out.seek_to {
                self.playback_state.position = pos;
                self.log(format!("Event: seek_to({:.1}s)", pos));
            }
            if let Some(vol) = out.volume_changed {
                self.playback_state.volume = vol;
                self.log(format!("Event: volume_changed({:.0}%)", vol * 100.0));
            }
            if out.toggle_shuffle {
                self.playback_state.shuffle = !self.playback_state.shuffle;
                self.log(format!("Event: toggle_shuffle({})", self.playback_state.shuffle));
            }
            if out.cycle_repeat {
                self.playback_state.repeat = match self.playback_state.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                self.log(format!("Event: cycle_repeat({:?})", self.playback_state.repeat));
            }
            if let Some(ab) = out.ab_loop_changed {
                self.playback_state.ab_loop = ab;
                self.log(format!("Event: ab_loop_changed({:?})", ab));
            }
        });
    }
}

/// Translucent rounded panel that lets the animated backdrop glow through.
fn glass_panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(ui.tokens().panel(0.42))
        .stroke(Stroke::new(1.0, ui.tokens().glass(0.10)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
        .show(ui, add)
        .inner
}

fn main() -> eframe::Result {
    let config = DesktopConfig {
        app_id: "rusty-ui-player-bar".into(),
        title: "Rusty UI Dedicated PlaybackBar Studio".into(),
        inner_size: [1100.0, 680.0],
        min_inner_size: [520.0, 400.0],
        titlebar: TitlebarMode::Auto,
        initial_preset: Some("rusty-ui".into()),
        appearance: Appearance::Dark,
        smoke_frames: None,
        ..Default::default()
    };

    rusty_ui::desktop::run(config, |cc| Box::new(PlayerBarDemoApp::new(cc)))
}
