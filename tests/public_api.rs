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
        "ad-nextgen",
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

#[test]
fn shadcn_style_components_render_in_every_preset() {
    use rusty_ui::prelude::{Button, MenuBar, ProgressBar, Spinner};

    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    let presets: Vec<String> = rusty_ui::theme::presets::builtin().iter().map(|p| p.id.clone()).collect();
    for id in &presets {
        ctx.set_preset(id);
        for mode in [Appearance::Dark, Appearance::Light] {
            ctx.update_theme(|t| t.appearance = mode);
            let (mut tab, mut radio, mut page, mut open, mut faq) = (0usize, 1usize, 3usize, true, Some(0usize));
            let (mut check, mut density, mut sheet) = (true, 0usize, true);
            let mut sort = Some(TableSort { column: 0, ascending: false });
            let mut name = String::from("Ada");
            ctx.run_ui(egui::RawInput::default(), |ui| {
                for v in [
                    ButtonVariant::Default,
                    ButtonVariant::Secondary,
                    ButtonVariant::Outline,
                    ButtonVariant::Ghost,
                    ButtonVariant::Destructive,
                    ButtonVariant::Link,
                ] {
                    Button::new("Go").variant(v).icon(lucide::plus()).show(ui);
                }
                Button::icon_only(icon::X, "Close").show(ui);
                Button::new("Saving").loading(true).show(ui);
                Button::new("Off").disabled(true).show(ui);

                DropdownMenu::new("Options").show(ui, |ui| {
                    menu_label(ui, "Account");
                    MenuItem::new("Profile").shortcut("Ctrl+P").show(ui);
                    menu_checkbox(ui, &mut check, "Status bar");
                    menu_radio(ui, &mut density, 1, "Comfortable");
                });
                MenuBar::new("test-bar").show(ui, |bar| {
                    bar.menu("File", 200.0, |ui| MenuItem::new("New").show(ui));
                });

                Alert::new("Heads up").description("Text").intent(Intent::Warning).dismissible(true).show(ui);
                Badge::new("New").intent(Intent::Success).variant(BadgeVariant::Soft).show(ui);
                ProgressBar::new(0.4).show_percentage(true).show(ui);
                ProgressBar::indeterminate().show(ui);
                Spinner::new().show(ui);
                EmptyState::new(lucide::inbox(), "Empty").description("Nothing yet").show(ui, |_| {});
                separator_label(ui, "or");

                Tabs::new(&mut tab, &[(0, "One"), (1, "Two")]).pills().show(ui);
                Collapsible::new("Section", &mut open).subtitle("Sub").show(ui, |ui| ui.label("Body"));
                accordion_item(ui, &mut faq, 1, "Question", |ui| ui.label("Answer"));
                Breadcrumb::new(&["Home", "Docs"]).show(ui);
                Pagination::new(&mut page, 12).show(ui);
                RadioGroup::new(&mut radio, &[(0, "A"), (1, "B")]).descriptions(&["a", "b"]).show(ui);
                Field::new("Name").required(true).error(Some("Required")).show(ui, |ui| {
                    TextField::new(&mut name).show(ui);
                });

                let cols = [Column::new("Name").sortable(true), Column::new("Size").fixed(80.0).numeric(true)];
                DataTable::new("t", &cols, 3).sort(&mut sort).selected(Some(1)).show(ui, |ui, r, c| {
                    cell_text(ui, &format!("{r}:{c}"), c == 0);
                });

                let trigger = Button::new("Pop").show(ui);
                Popover::new(&trigger).show(|ui| ui.label("Inside"));
                let ctx = ui.ctx().clone();
                Sheet::new("s", "Sheet", &mut sheet).show(&ctx, |ui| ui.label("Body"));
            })
            .textures_delta
            .clear();
        }
    }

    for (name, make) in lucide::ALL {
        assert!(!name.is_empty());
        let _ = make();
    }
}
