// Derived from ytm-rs (GPL-3.0-only), modified for rusty-ui (2026-12).

use rusty_ui::prelude::*;

#[test]
fn prelude_composes_full_ui_frame_without_internal_imports() {
    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    for id in [
        "rusty-ui",
        "classic",
        "fluent",
        "liquid-glass",
        "vinyl-studio",
        "material-tonal",
        "minimal-ink",
        "spotlight-stage",
    ] {
        ctx.set_preset(id);
        for mode in [Appearance::Dark, Appearance::Light] {
            ctx.update_theme(|t| t.appearance = mode);
            let mut on = true;
            let mut vol = 0.75;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = pill(ui, "Run", true);
                let _ = chip(ui, "All", true);
                let _ = toggle(ui, &mut on, "Active");
                let _ = Slider::new(&mut vol, 0.0..=1.0, "Volume").step(0.05).show(ui);
            })
            .textures_delta
            .clear();
        }
    }
}
