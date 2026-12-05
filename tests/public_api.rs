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

#[test]
fn charts_render_in_every_preset_and_survive_odd_data() {
    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    let labels = ["Jan", "Feb", "Mar", "Apr"];
    let presets: Vec<String> = rusty_ui::theme::presets::builtin().iter().map(|p| p.id.clone()).collect();
    let mut now = 0.0;
    for id in &presets {
        ctx.set_preset(id);
        for mode in [Appearance::Dark, Appearance::Light] {
            ctx.update_theme(|t| t.appearance = mode);
            // Several frames, with the pointer over the plots, so entrance, glide and hover all run.
            for frame in 0..4 {
                let input = egui::RawInput {
                    time: Some({
                        now += 0.4;
                        now
                    }),
                    events: vec![egui::Event::PointerMoved(egui::pos2(220.0, 120.0))],
                    ..Default::default()
                };
                let k = 1.0 + frame as f32;
                let a = [3.0 * k, 5.0, 4.0, 8.0];
                let b = [-2.0, 1.0, 0.0, 6.0 * k];
                ctx.run_ui(input, |ui| {
                    LineChart::new("line", &labels)
                        .series(Series::new("A", &a).area())
                        .series(Series::new("B", &b).dashed())
                        .points(true)
                        .y_format(|v| format!("${v}k"))
                        .show(ui);
                    BarChart::new("bars", &labels).series(Series::new("A", &a)).series(Series::new("B", &b)).stacked().show(ui);
                    BarChart::new("grouped", &labels).series(Series::new("A", &a)).series(Series::new("B", &b)).show(ui);
                    DonutChart::new("donut", &[("x", 1.0), ("y", 2.0), ("z", 0.0)]).center("3", "Total").show(ui);
                    DonutChart::new("pie", &[("x", 1.0)]).thickness(1.0).legend(false).show(ui);
                    Sparkline::new(&a).area().show(ui);
                    StatCard::new("Revenue", "$1,234").delta("-4%").lower_is_better().sparkline(&a).caption("vs last week").show(ui);
                    // Degenerate input must not panic.
                    LineChart::new("empty", &[]).show(ui);
                    LineChart::new("one", &labels[..1]).series(Series::new("A", &[f32::NAN])).show(ui);
                    BarChart::new("flat", &labels).series(Series::new("Z", &[0.0; 4])).show(ui);
                    DonutChart::new("none", &[]).show(ui);
                    Sparkline::new(&[]).show(ui);
                })
                .textures_delta
                .clear();
            }
        }
    }
}

#[test]
fn pickers_and_layout_components_render_in_every_preset() {
    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    let presets: Vec<String> = rusty_ui::theme::presets::builtin().iter().map(|p| p.id.clone()).collect();
    let options = [(0, "Alpha"), (1, "Beta"), (2, "Gamma")];
    let marks = [ToggleItem::icon(0u8, lucide::bold(), "Bold"), ToggleItem::text(1, "Italic").with_icon(lucide::italic())];
    let today = Date::today();
    let mut now = 0.0;
    for id in &presets {
        ctx.set_preset(id);
        for mode in [Appearance::Dark, Appearance::Light] {
            ctx.update_theme(|t| t.appearance = mode);
            let (mut pick, mut day, mut cal_day) = (Some(1), Some(today), None);
            let mut range = DateRange::new(today, today.add_days(6));
            let mut half = DateRange { start: Some(today), end: None };
            let (mut text, mut on, mut many) = (String::from("Hello"), Some(0u8), vec![1u8]);
            let mut sizes = [0.3, 0.7];
            let mut bad = [f32::NAN, -1.0, 2.0];
            for _ in 0..3 {
                now += 0.3;
                let input = egui::RawInput {
                    time: Some(now),
                    events: vec![egui::Event::PointerMoved(egui::pos2(120.0, 140.0))],
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    let combo = Combobox::new("c", &mut pick, &options).show(ui);
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&combo));
                    Calendar::new("cal", &mut cal_day).min(today.add_days(-3)).max(today.add_days(30)).show(ui);
                    Calendar::range("half", &mut half).months(3).monday_first(true).show(ui);
                    DatePicker::new("d", &mut day).show(ui);
                    let picker = DatePicker::range("r", &mut range).show(ui);
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&picker));
                    Textarea::new(&mut text).rows(2, 4).max_chars(3).show(ui);
                    ToggleGroup::single(&mut on, &marks).outline().show(ui);
                    ToggleGroup::multiple(&mut many, &marks).small().show(ui);
                    let trigger = ui.label("hover me");
                    HoverCard::new(&trigger).open_delay(0.0).show(|ui| ui.label("card"));
                    Resizable::horizontal("h", &mut sizes).height(120.0).with_grip(true).show(ui, |ui, i| {
                        ui.label(format!("pane {i}"));
                    });
                    Resizable::vertical("v", &mut bad).height(200.0).show(ui, |_, _| {});
                })
                .textures_delta
                .clear();
            }
            assert_eq!(text, "Hel", "max_chars truncates");
            assert!((sizes.iter().sum::<f32>() - 1.0).abs() < 1e-4);
            assert!(bad.iter().all(|v| v.is_finite() && *v > 0.0));
        }
    }
}

#[test]
fn chart_palette_starts_at_the_accent_and_avoids_its_hue() {
    let ctx = egui::Context::default();
    rusty_ui::install(&ctx);
    ctx.update_theme(|t| t.appearance = Appearance::Dark);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        assert_eq!(chart_color(ui, 0), ui.tokens().readable_accent());
        let colors: Vec<_> = (1..7).map(|i| chart_color(ui, i)).collect();
        assert!(colors.iter().all(|c| *c != chart_color(ui, 0)));
    })
    .textures_delta
    .clear();
}

#[test]
fn lucide_icons_all_build() {
    for (name, make) in lucide::ALL {
        assert!(!name.is_empty());
        let _ = make();
    }
}
