// Part of rusty-ui (GPL-3.0-only), 2026-12.

//! Admin Dashboard (`admin_dashboard.rs`).
//!
//! A store back office built only from `rusty-ui` components:
//! - Sidebar navigation, a top bar with search, a notifications dropdown, and a user menu
//! - Dashboard: `StatCard` KPIs with sparklines, a revenue/orders `LineChart` with a dashed
//!   comparison, a traffic `DonutChart`, a stacked `BarChart`, recent sales, and the latest
//!   orders. The date range menu rescales every figure, and the charts glide to the new values.
//! - Orders: status tabs, search, a sortable paginated table, and an order detail sheet
//! - Customers: a sortable table with avatars and spend badges
//! - Settings: store profile form, currency radio group, and notification switches

mod common;

use common::{Reveal, ShellRects, caption, content_card, page_title, section_title, sidebar_brand};
use egui::*;
use rusty_ui::prelude::*;
// Explicit imports win over the `egui::*` glob for names both crates export.
use rusty_ui::prelude::{Button, ProgressBar};
use rusty_ui::theme::animations::arrive;
use rusty_ui::theme::typography;

// ------------------------------------------------------------------ Data

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Paid,
    Pending,
    Refunded,
    Failed,
}

impl Status {
    const ALL: [Status; 4] = [Status::Paid, Status::Pending, Status::Refunded, Status::Failed];

    fn label(self) -> &'static str {
        match self {
            Status::Paid => "Paid",
            Status::Pending => "Pending",
            Status::Refunded => "Refunded",
            Status::Failed => "Failed",
        }
    }

    fn intent(self) -> Intent {
        match self {
            Status::Paid => Intent::Success,
            Status::Pending => Intent::Warning,
            Status::Refunded => Intent::Info,
            Status::Failed => Intent::Destructive,
        }
    }
}

struct Order {
    id: String,
    customer: usize,
    product: &'static str,
    status: Status,
    amount: f32,
    day: u32,
}

struct Customer {
    name: &'static str,
    email: &'static str,
    city: &'static str,
    orders: u32,
    spent: f32,
}

const CUSTOMERS: [(&str, &str, &str); 12] = [
    ("Olivia Martin", "olivia.martin@email.com", "Lisbon"),
    ("Jackson Lee", "jackson.lee@email.com", "Seoul"),
    ("Isabella Nguyen", "isabella.nguyen@email.com", "Hanoi"),
    ("William Kim", "will@email.com", "Toronto"),
    ("Sofia Davis", "sofia.davis@email.com", "Madrid"),
    ("Liam Johnson", "liam@email.com", "Dublin"),
    ("Emma Brown", "emma.brown@email.com", "Bristol"),
    ("Noah Wilson", "noah.w@email.com", "Austin"),
    ("Mia García", "mia.garcia@email.com", "Bogotá"),
    ("Lucas Silva", "lucas.silva@email.com", "São Paulo"),
    ("Chloé Dubois", "chloe@email.com", "Lyon"),
    ("Hana Sato", "hana.sato@email.com", "Osaka"),
];

const PRODUCTS: [&str; 8] = [
    "Aurora Desk Lamp",
    "Nimbus Headphones",
    "Kestrel Backpack",
    "Orbit Smart Speaker",
    "Fern Ceramic Mug",
    "Atlas Standing Desk",
    "Pulse Fitness Band",
    "Drift Wool Throw",
];

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const REVENUE: [f32; 12] = [18.2, 21.4, 19.8, 24.6, 27.9, 26.1, 31.5, 34.2, 32.8, 38.4, 41.9, 45.2];
const LAST_YEAR: [f32; 12] = [14.1, 15.8, 16.9, 17.2, 19.5, 21.0, 22.4, 23.9, 24.1, 27.6, 29.8, 33.0];
const ORDERS_MONTHLY: [f32; 12] = [182.0, 205.0, 197.0, 238.0, 261.0, 249.0, 296.0, 318.0, 301.0, 352.0, 377.0, 410.0];
const ORDERS_LAST_YEAR: [f32; 12] = [151.0, 160.0, 171.0, 168.0, 189.0, 204.0, 211.0, 226.0, 229.0, 258.0, 270.0, 301.0];
const ORDER_TREND: [f32; 8] = [3.0, 4.0, 3.5, 5.0, 4.8, 6.0, 6.4, 7.1];
const SIGNUP_TREND: [f32; 8] = [2.0, 2.4, 2.1, 3.0, 3.6, 3.2, 4.1, 4.4];
const REFUND_TREND: [f32; 8] = [3.2, 3.0, 2.9, 2.6, 2.4, 2.2, 2.0, 1.8];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAY_ONLINE: [f32; 7] = [142.0, 128.0, 151.0, 163.0, 188.0, 214.0, 176.0];
const WEEKDAY_STORE: [f32; 7] = [64.0, 58.0, 61.0, 72.0, 96.0, 131.0, 88.0];
const TRAFFIC: [(&str, f32); 5] = [("Organic search", 3_650.0), ("Social", 2_350.0), ("Email", 1_560.0), ("Referrals", 780.0), ("Paid ads", 350.0)];
const TIME_ZONES: [&str; 12] = [
    "America/Asuncion",
    "America/Bogota",
    "America/Buenos_Aires",
    "America/Mexico_City",
    "America/New_York",
    "America/São_Paulo",
    "Europe/Berlin",
    "Europe/London",
    "Europe/Madrid",
    "Asia/Singapore",
    "Asia/Tokyo",
    "Australia/Sydney",
];

/// Calendar date of an order placed `o.day` days ago.
fn order_date(today: Date, o: &Order) -> Date {
    today.add_days(-(o.day as i64))
}

/// Preview of a customer shown while the pointer rests on their name.
fn customer_card(name: &Response, c: &Customer) {
    HoverCard::new(name).width(280.0).show(|ui| {
        let t = ui.tokens();
        ui.horizontal(|ui| {
            Avatar::new().name(c.name).size(40.0).show(ui);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(c.name).font(typography::semibold(14.0)).color(t.text));
                ui.label(RichText::new(c.email).font(typography::regular(12.5)).color(t.text_dim));
                ui.label(RichText::new(c.city).font(typography::regular(12.5)).color(t.text_faint));
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            Badge::new(&format!("{} orders", c.orders)).variant(BadgeVariant::Outline).show(ui);
            Badge::new(&format!("{} spent", money(c.spent))).intent(Intent::Success).variant(BadgeVariant::Soft).show(ui);
        });
    });
}

/// How much each date range ("Last 7 days" … "This year") scales the 30-day figures.
const RANGE_SCALE: [f32; 4] = [0.26, 1.0, 2.85, 11.4];

fn make_orders() -> Vec<Order> {
    let statuses = [Status::Paid, Status::Paid, Status::Pending, Status::Paid, Status::Refunded, Status::Paid, Status::Failed, Status::Pending];
    (0..64u32)
        .map(|i| Order {
            id: format!("#{}", 3210 - i),
            customer: (i as usize * 5 + i as usize / 4) % CUSTOMERS.len(),
            product: PRODUCTS[(i as usize * 5) % PRODUCTS.len()],
            status: statuses[(i as usize * 3) % statuses.len()],
            amount: 19.0 + ((i * 7919) % 480) as f32 + ((i * 37) % 100) as f32 / 100.0,
            day: i / 3,
        })
        .collect()
}

fn money(v: f32) -> String {
    let cents = (v * 100.0).round() as i64;
    let (whole, frac) = (cents / 100, cents % 100);
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("${grouped}.{frac:02}")
}

// ------------------------------------------------------------------ App state

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Orders,
    Customers,
    Settings,
}

impl Page {
    const ALL: [Page; 4] = [Page::Dashboard, Page::Orders, Page::Customers, Page::Settings];

    fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Orders => "Orders",
            Page::Customers => "Customers",
            Page::Settings => "Settings",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Dashboard => lucide::layout_grid(),
            Page::Orders => lucide::inbox(),
            Page::Customers => icon::USERS.into(),
            Page::Settings => icon::SETTINGS.into(),
        }
    }
}

struct AdminApp {
    page: Page,
    page_since: f64,
    sidebar: SidebarState,
    search: String,
    toast: Option<ToastState>,
    orders: Vec<Order>,
    customers: Vec<Customer>,
    unread: usize,

    // Dashboard
    range: usize,
    dash_tab: usize,
    revenue_metric: usize,
    exporting_until: f64,

    // Orders
    order_filter: usize,
    order_sort: Option<TableSort>,
    order_page: usize,
    order_dates: DateRange,
    open_order: Option<usize>,
    sheet_open: bool,

    // Customers
    customer_sort: Option<TableSort>,

    // Settings
    store_name: String,
    support_email: String,
    store_about: String,
    timezone: Option<usize>,
    currency: usize,
    notify_orders: bool,
    notify_low_stock: bool,
    notify_weekly: bool,
    saving_until: f64,
}

impl AdminApp {
    fn new() -> Self {
        let orders = make_orders();
        let customers = CUSTOMERS
            .iter()
            .enumerate()
            .map(|(i, (name, email, city))| {
                let mine = orders.iter().filter(|o| o.customer == i && o.status == Status::Paid);
                let (count, spent) = mine.fold((0, 0.0), |(c, s), o| (c + 1, s + o.amount));
                Customer { name, email, city, orders: count, spent }
            })
            .collect();
        Self {
            page: Page::Dashboard,
            page_since: 0.0,
            sidebar: SidebarState::default(),
            search: String::new(),
            toast: None,
            orders,
            customers,
            unread: 3,
            range: 1,
            dash_tab: 0,
            revenue_metric: 0,
            exporting_until: 0.0,
            order_filter: 0,
            order_sort: None,
            order_page: 0,
            order_dates: DateRange::default(),
            open_order: None,
            sheet_open: false,
            customer_sort: Some(TableSort { column: 3, ascending: false }),
            store_name: "Acme Goods".into(),
            support_email: "help@acme.store".into(),
            store_about: "Handmade home goods, shipped from Asunción since 2019.".into(),
            timezone: Some(0),
            currency: 0,
            notify_orders: true,
            notify_low_stock: true,
            notify_weekly: false,
            saving_until: 0.0,
        }
    }

    fn go(&mut self, page: Page, now: f64) {
        if self.page != page {
            self.page = page;
            self.page_since = now;
        }
    }
}

impl DesktopApp for AdminApp {
    fn ui(&mut self, ui: &mut Ui, titlebar: &mut Titlebar) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let full = ui.max_rect();
        paint_page_background(ui, full, None);
        let shell = ShellRects::new(&ctx, titlebar, full, 0.0);

        // ---- Top bar: search, notifications, user menu
        let mut open_page = None;
        ui.scope_builder(UiBuilder::new().max_rect(shell.top), |ui| {
            TopBar::new(&mut self.search)
                .search_placeholder("Search orders, customers, products…")
                .right_slot(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // Right-to-left: the avatar ends up rightmost.
                    let avatar = Avatar::new().name("Ada Admin").size(32.0).show(ui);
                    let trigger = ui
                        .interact(avatar.rect, avatar.id.with("menu"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    dropdown(&trigger, 230.0, |ui| {
                        menu_label(ui, "ada@acme.store");
                        if MenuItem::new("Profile").icon(icon::USER).shortcut("Ctrl+P").show(ui) {
                            self.toast = Some(ToastState::new("Profile", now));
                        }
                        if MenuItem::new("Settings").icon(icon::SETTINGS).shortcut("Ctrl+,").show(ui) {
                            open_page = Some(Page::Settings);
                        }
                        menu_submenu(ui, Some(lucide::sun()), "Theme", 170.0, |ui| {
                            let mut mode = match ctx.theme_state().appearance {
                                Appearance::System => 0,
                                Appearance::Light => 1,
                                Appearance::Dark => 2,
                            };
                            if menu_radio(ui, &mut mode, 0, "System") | menu_radio(ui, &mut mode, 1, "Light") | menu_radio(ui, &mut mode, 2, "Dark") {
                                let m = [Appearance::System, Appearance::Light, Appearance::Dark][mode];
                                ctx.update_theme(|t| t.appearance = m);
                            }
                        });
                        menu_divider(ui);
                        MenuItem::new("Log out").icon(icon::LOG_OUT).shortcut("Shift+Ctrl+Q").show(ui);
                    });

                    let bell = Button::icon_only(lucide::bell(), "Notifications").show(ui);
                    if self.unread > 0 {
                        let c = bell.rect.right_top() + vec2(-9.0, 9.0);
                        ui.painter().circle_filled(c, 4.5, Intent::Destructive.solid(ui));
                    }
                    if dropdown(&bell, 380.0, |ui| {
                        menu_label(ui, "Notifications");
                        for (title, when, icon) in [
                            ("New order #3210 from Olivia Martin", "2 min ago", lucide::inbox()),
                            ("Nimbus Headphones is low on stock", "1 h ago", lucide::triangle_alert()),
                            ("Payout of $12,480.00 sent", "Yesterday", lucide::circle_check()),
                        ] {
                            MenuItem::new(title).icon(icon).shortcut(when).show(ui);
                        }
                        menu_divider(ui);
                        if MenuItem::new("View all orders").show(ui) {
                            open_page = Some(Page::Orders);
                        }
                    })
                    .is_some()
                    {
                        self.unread = 0;
                    }
                })
                .show(ui);
        });
        if let Some(p) = open_page {
            self.go(p, now);
        }

        // ---- Sidebar
        let pending = self.orders.iter().filter(|o| o.status == Status::Pending).count().to_string();
        let entries: Vec<_> = Page::ALL
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let e = NavEntry::new(i, p.icon(), p.label()).selected(self.page == *p);
                if *p == Page::Orders { e.badge(pending.as_str()) } else { e }
            })
            .collect();
        let side = ui
            .scope_builder(UiBuilder::new().max_rect(shell.side), |ui| {
                CollapsibleSidebar::new(&mut self.sidebar, &entries)
                    .max_width(240.0)
                    .resize_handle(false)
                    .header(|ui, collapsed| {
                        if !collapsed {
                            sidebar_brand(ui, "Acme Admin", "Store back office");
                        }
                    })
                    .footer(|ui, collapsed| {
                        if collapsed {
                            return;
                        }
                        // The footer stacks bottom-up, so allocate the card as one block.
                        ui.add_space(10.0);
                        let w = ui.available_width() - 20.0;
                        let (slot, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                        let card = Rect::from_center_size(slot.center(), vec2(w, 84.0));
                        ui.painter().rect_filled(card, 12.0, ui.tokens().glass(0.05));
                        let mut inner = ui.new_child(UiBuilder::new().max_rect(card.shrink(14.0)).layout(Layout::top_down(Align::Min)));
                        inner.label(RichText::new("Storage").font(typography::semibold(13.0)).color(inner.tokens().text));
                        inner.add_space(6.0);
                        ProgressBar::new(0.72).height(5.0).show(&mut inner);
                        inner.add_space(4.0);
                        caption(&mut inner, "7.2 GB OF 10 GB USED");
                        ui.add_space(10.0);
                    })
                    .show(ui)
            })
            .inner;
        if let Some(i) = side.clicked {
            self.go(Page::ALL[i], now);
        }

        // ---- Page content
        arrive::page(&ctx, self.page_since);
        content_card(ui, shell.content(side.width), self.page.label(), |ui| {
            let r = &mut Reveal::new(ui, ("page", self.page.label()));
            match self.page {
                Page::Dashboard => self.dashboard(ui, r),
                Page::Orders => self.orders_page(ui, r),
                Page::Customers => self.customers_page(ui, r),
                Page::Settings => self.settings_page(ui, r),
            }
        });

        self.order_sheet(&ctx);
        show_toast(&ctx, &mut self.toast);
    }
}

// ------------------------------------------------------------------ Pages

impl AdminApp {
    fn dashboard(&mut self, ui: &mut Ui, r: &mut Reveal) {
        let now = ui.ctx().input(|i| i.time);

        r.next(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| page_title(ui, "Dashboard", "Sales, orders and traffic for Acme Goods."));
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(4.0);
                    let exporting = now < self.exporting_until;
                    if Button::new(if exporting { "Exporting…" } else { "Download report" })
                        .icon(icon::DOWNLOAD)
                        .loading(exporting)
                        .show(ui)
                        .clicked()
                    {
                        self.exporting_until = now + 1.5;
                        self.toast = Some(ToastState::new("Report exported as CSV", now + 1.5));
                    }
                    let ranges = ["Last 7 days", "Last 30 days", "Last 90 days", "This year"];
                    let mut range = self.range;
                    DropdownMenu::from_button(
                        Button::new(ranges[self.range]).outline().icon(lucide::layout_grid()).trailing_icon(icon::CHEVRON_DOWN),
                    )
                    .width(190.0)
                    .show(ui, |ui| {
                        menu_label(ui, "Date range");
                        for (i, label) in ranges.iter().enumerate() {
                            menu_radio(ui, &mut range, i, label);
                        }
                    });
                    self.range = range;
                });
            });
        });

        r.next(ui, |ui| Tabs::new(&mut self.dash_tab, &[(0, "Overview"), (1, "Analytics"), (2, "Reports")]).pills().show(ui));
        ui.add_space(18.0);

        if self.dash_tab != 0 {
            r.next(ui, |ui| {
                EmptyState::new(if self.dash_tab == 1 { lucide::layout_grid() } else { lucide::file() }, "Nothing here yet")
                    .description("This tab is a placeholder in the example. The Overview tab shows the full dashboard.")
                    .show(ui, |ui| {
                        if Button::new("Back to overview").outline().show(ui).clicked() {
                            self.dash_tab = 0;
                        }
                    })
            });
            return;
        }

        // The date range scales every figure, so switching it morphs the charts in place.
        let k = RANGE_SCALE[self.range];
        let paid: f32 = self.orders.iter().filter(|o| o.status == Status::Paid).map(|o| o.amount).sum();
        let revenue = money((45_231.89 + paid) * k);
        let orders = format!("{:.0}", (2_350 + self.orders.len()) as f32 * k);
        let customers = format!("+{:.0}", 573.0 * k);
        let w = ui.available_width();
        let cols = if w > 1000.0 { 4 } else if w > 520.0 { 2 } else { 1 };
        let gap = 14.0;
        let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let kpis = [
            StatCard::new("Total revenue", &revenue).icon(icon::DOWNLOAD).delta("+20.1%").sparkline(&REVENUE),
            StatCard::new("Orders", &orders).icon(icon::LIST_CHECKS).delta("+12.4%").sparkline(&ORDER_TREND),
            StatCard::new("New customers", &customers).icon(icon::USERS).delta("+8.2%").sparkline(&SIGNUP_TREND),
            StatCard::new("Refund rate", "1.8%").icon(lucide::undo()).delta("-0.4%").lower_is_better().sparkline(&REFUND_TREND),
        ];
        let kpi_reveal = Reveal::new(ui, ("kpis", self.page_since.to_bits()));
        let mut kpis = kpis.into_iter().enumerate().peekable();
        while kpis.peek().is_some() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (i, card) in kpis.by_ref().take(cols) {
                    kpi_reveal.at(ui, i, |ui| card.caption("vs last period").width(card_w).show(ui));
                }
            });
            ui.add_space(gap);
        }

        // Revenue chart + recent sales
        let wide = w > 900.0;
        let chart_w = if wide { (w - gap) * 0.62 } else { w };
        let side_w = if wide { w - gap - chart_w } else { w };
        let panel_h = 400.0;
        r.next(ui, |ui| {
            let layout = if wide { Layout::left_to_right(Align::Min) } else { Layout::top_down(Align::Min) };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                panel(ui, chart_w, panel_h, |ui| {
                    ui.horizontal(|ui| {
                        let (title, sub) = if self.revenue_metric == 0 {
                            ("Revenue", "Monthly, in thousands of dollars.")
                        } else {
                            ("Orders", "Orders placed per month.")
                        };
                        ui.vertical(|ui| section_title(ui, title, sub));
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                            SegmentedControl::new(&mut self.revenue_metric, &[(0, "Revenue"), (1, "Orders")])
                                .width(176.0)
                                .height(32.0)
                                .show(ui);
                        });
                    });
                    ui.add_space(12.0);
                    let scaled = |v: &[f32; 12], m: f32| v.map(|x| x * k * m);
                    let (this, last) = if self.revenue_metric == 0 {
                        (scaled(&REVENUE, 1.0), scaled(&LAST_YEAR, 1.0))
                    } else {
                        (scaled(&ORDERS_MONTHLY, 1.0), scaled(&ORDERS_LAST_YEAR, 1.0))
                    };
                    let money_axis = self.revenue_metric == 0;
                    LineChart::new("revenue", &MONTHS)
                        .series(Series::new("This year", &this).area())
                        .series(Series::new("Last year", &last).dashed())
                        .height(ui.available_height())
                        .y_format(move |v| if money_axis { format!("${}k", compact_number(v)) } else { compact_number(v) })
                        .value_format(move |v| if money_axis { format!("${v:.1}k") } else { format!("{v:.0}") })
                        .show(ui);
                });
                panel(ui, side_w, panel_h, |ui| {
                    section_title(ui, "Recent sales", "You made 265 sales this month.");
                    ui.add_space(10.0);
                    for o in self.orders.iter().filter(|o| o.status == Status::Paid).take(5) {
                        let (name, email, _) = CUSTOMERS[o.customer];
                        ui.horizontal(|ui| {
                            ui.set_min_height(46.0);
                            Avatar::new().name(name).size(34.0).show(ui);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(6.0);
                                ui.label(RichText::new(name).font(typography::semibold(13.5)).color(ui.tokens().text));
                                ui.label(RichText::new(email).font(typography::regular(12.0)).color(ui.tokens().text_dim));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("+{}", money(o.amount))).font(typography::semibold(13.5)).color(ui.tokens().text));
                            });
                        });
                    }
                });
            });
        });
        ui.add_space(gap);

        // Traffic sources + orders by weekday
        r.next(ui, |ui| {
            let layout = if wide { Layout::left_to_right(Align::Min) } else { Layout::top_down(Align::Min) };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing = vec2(gap, gap);
                panel(ui, side_w, 330.0, |ui| {
                    section_title(ui, "Traffic sources", "Sessions in the selected range.");
                    ui.add_space(16.0);
                    let traffic: Vec<(&str, f32)> = TRAFFIC.iter().map(|(l, v)| (*l, v * k)).collect();
                    let total = compact_number(traffic.iter().map(|t| t.1).sum());
                    DonutChart::new("traffic", &traffic).size(176.0).center(&total, "Sessions").show(ui);
                });
                panel(ui, chart_w, 330.0, |ui| {
                    section_title(ui, "Orders by weekday", "Online and in-store, in the selected range.");
                    ui.add_space(12.0);
                    let online = WEEKDAY_ONLINE.map(|v| (v * k).round());
                    let store = WEEKDAY_STORE.map(|v| (v * k).round());
                    BarChart::new("weekday", &WEEKDAYS)
                        .series(Series::new("Online", &online))
                        .series(Series::new("In store", &store))
                        .stacked()
                        .height(ui.available_height())
                        .show(ui);
                });
            });
        });
        ui.add_space(gap);

        // Latest orders
        r.next(ui, |ui| {
            panel(ui, w, 380.0, |ui| {
                ui.horizontal(|ui| {
                    section_title(ui, "Latest orders", "");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if Button::new("View all").link().small().trailing_icon(icon::CHEVRON_RIGHT).show(ui).clicked() {
                            self.page = Page::Orders;
                            self.page_since = now;
                        }
                    });
                });
                ui.add_space(8.0);
                let cols = [
                    Column::new("Order").fixed(90.0),
                    Column::new("Customer").fill(1.3),
                    Column::new("Product").fill(1.3),
                    Column::new("Status").fixed(110.0),
                    Column::new("Amount").fixed(110.0).numeric(true),
                ];
                let orders = &self.orders;
                let out = DataTable::new("latest", &cols, 5).row_height(44.0).show(ui, |ui, row, col| {
                    let o = &orders[row];
                    match col {
                        0 => { cell_text(ui, &o.id, true); }
                        1 => { cell_text(ui, CUSTOMERS[o.customer].0, false); }
                        2 => { cell_text(ui, o.product, false); }
                        3 => { Badge::new(o.status.label()).intent(o.status.intent()).variant(BadgeVariant::Soft).show(ui); }
                        _ => { cell_text(ui, &money(o.amount), true); }
                    }
                });
                if let Some(row) = out.clicked_row {
                    self.open_order = Some(row);
                    self.sheet_open = true;
                }
            });
        });
    }


    fn orders_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Orders", "Every order in the store. Click a row for details."));
        let filters = [(0, "All"), (1, "Paid"), (2, "Pending"), (3, "Refunded"), (4, "Failed")];
        let before = (self.order_filter, self.order_dates);
        let today = Date::today();
        r.next(ui, |ui| {
            ui.horizontal(|ui| {
                Tabs::new(&mut self.order_filter, &filters).show(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if self.order_dates.start.is_some() && Button::new("Clear").ghost().small().show(ui).clicked() {
                        self.order_dates = DateRange::default();
                    }
                    DatePicker::range("order-dates", &mut self.order_dates)
                        .placeholder("Any date")
                        .max(today)
                        .width(260.0)
                        .show(ui);
                });
            });
        });
        if before != (self.order_filter, self.order_dates) {
            self.order_page = 0;
        }
        ui.add_space(14.0);

        let query = self.search.to_lowercase();
        let mut rows: Vec<usize> = (0..self.orders.len())
            .filter(|&i| {
                let o = &self.orders[i];
                (self.order_filter == 0 || o.status == Status::ALL[self.order_filter - 1])
                    && (!self.order_dates.is_complete() || self.order_dates.contains(order_date(today, o)))
                    && (query.is_empty()
                        || o.id.contains(&query)
                        || CUSTOMERS[o.customer].0.to_lowercase().contains(&query)
                        || o.product.to_lowercase().contains(&query))
            })
            .collect();
        if let Some(s) = self.order_sort {
            let orders = &self.orders;
            rows.sort_by(|&a, &b| {
                let (a, b) = (&orders[a], &orders[b]);
                let o = match s.column {
                    0 => b.id.cmp(&a.id),
                    1 => CUSTOMERS[a.customer].0.cmp(CUSTOMERS[b.customer].0),
                    2 => a.product.cmp(b.product),
                    3 => a.status.label().cmp(b.status.label()),
                    4 => a.day.cmp(&b.day),
                    _ => a.amount.total_cmp(&b.amount),
                };
                if s.ascending { o } else { o.reverse() }
            });
        }

        if rows.is_empty() {
            r.next(ui, |ui| {
                EmptyState::new(icon::SEARCH, "No orders found")
                    .description("Try another status tab or date range, or clear the search.")
                    .show(ui, |ui| {
                        if Button::new("Clear filters").outline().show(ui).clicked() {
                            self.order_filter = 0;
                            self.order_dates = DateRange::default();
                            self.search.clear();
                        }
                    })
            });
            return;
        }

        const PER_PAGE: usize = 10;
        let pages = rows.len().div_ceil(PER_PAGE);
        self.order_page = self.order_page.min(pages - 1);
        let shown: Vec<usize> = rows.iter().copied().skip(self.order_page * PER_PAGE).take(PER_PAGE).collect();
        let cols = [
            Column::new("Order").fixed(100.0).sortable(true),
            Column::new("Customer").fill(1.3).sortable(true),
            Column::new("Product").fill(1.3).sortable(true),
            Column::new("Status").fixed(120.0).sortable(true),
            Column::new("Date").fixed(110.0).sortable(true),
            Column::new("Amount").fixed(120.0).sortable(true).numeric(true),
        ];
        let selected = self.open_order.and_then(|i| shown.iter().position(|&s| s == i));
        let orders = &self.orders;
        let out = r.next(ui, |ui| {
            DataTable::new("orders", &cols, shown.len())
                .sort(&mut self.order_sort)
                .selected(selected)
                .show(ui, |ui, row, col| {
                    let o = &orders[shown[row]];
                    match col {
                        0 => { cell_text(ui, &o.id, true); }
                        1 => {
                            Avatar::new().name(CUSTOMERS[o.customer].0).size(24.0).show(ui);
                            cell_text(ui, CUSTOMERS[o.customer].0, false);
                        }
                        2 => { cell_text(ui, o.product, false); }
                        3 => { Badge::new(o.status.label()).intent(o.status.intent()).variant(BadgeVariant::Soft).show(ui); }
                        4 => {
                            let d = order_date(today, o);
                            cell_text(ui, &format!("{} {}", &d.month_name()[..3], d.day), false);
                        }
                        _ => { cell_text(ui, &money(o.amount), true); }
                    }
                })
        });
        if let Some(row) = out.clicked_row {
            self.open_order = Some(shown[row]);
            self.sheet_open = true;
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let start = self.order_page * PER_PAGE;
            caption(ui, &format!("{}–{} OF {} ORDERS", start + 1, start + shown.len(), rows.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    Pagination::new(&mut self.order_page, pages).show(ui);
                });
            });
        });
    }

    fn customers_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Customers", "Lifetime value from paid orders."));
        let mut rows: Vec<usize> = (0..self.customers.len()).collect();
        if let Some(s) = self.customer_sort {
            let cs = &self.customers;
            rows.sort_by(|&a, &b| {
                let (a, b) = (&cs[a], &cs[b]);
                let o = match s.column {
                    0 => a.name.cmp(b.name),
                    1 => a.city.cmp(b.city),
                    2 => a.orders.cmp(&b.orders),
                    _ => a.spent.total_cmp(&b.spent),
                };
                if s.ascending { o } else { o.reverse() }
            });
        }
        let cols = [
            Column::new("Customer").fill(2.0).sortable(true),
            Column::new("City").fill(1.0).sortable(true),
            Column::new("Orders").fixed(100.0).sortable(true).numeric(true),
            Column::new("Total spent").fixed(150.0).sortable(true).numeric(true),
        ];
        let customers = &self.customers;
        let top = customers.iter().map(|c| c.spent).fold(0.0, f32::max);
        r.next(ui, |ui| {
            DataTable::new("customers", &cols, rows.len())
                .row_height(56.0)
                .sort(&mut self.customer_sort)
                .show(ui, |ui, row, col| {
                    let c = &customers[rows[row]];
                    match col {
                        0 => {
                            Avatar::new().name(c.name).size(32.0).show(ui);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(9.0);
                                let name = cell_text(ui, c.name, true);
                                cell_text(ui, c.email, false);
                                customer_card(&name, c);
                            });
                        }
                        1 => { cell_text(ui, c.city, false); }
                        2 => { cell_text(ui, &c.orders.to_string(), false); }
                        _ => {
                            cell_text(ui, &money(c.spent), true);
                            if c.spent >= top * 0.8 {
                                Badge::new("Top").intent(Intent::Accent).variant(BadgeVariant::Soft).show(ui);
                            }
                        }
                    }
                })
        });
    }

    fn settings_page(&mut self, ui: &mut Ui, r: &mut Reveal) {
        r.next(ui, |ui| page_title(ui, "Settings", "Store profile, currency and notifications."));
        let now = ui.ctx().input(|i| i.time);
        r.next(ui, |ui| {
            ui.scope(|ui| {
                ui.set_max_width(600.0);
                ui.spacing_mut().item_spacing.y = 18.0;
                let name_err = self.store_name.trim().is_empty().then_some("The store needs a name.");
                let email_err = (!self.support_email.contains('@')).then_some("Enter a valid email address.");
                Field::new("Store name").required(true).error(name_err).show(ui, |ui| {
                    TextField::new(&mut self.store_name).width(ui.available_width()).show(ui);
                });
                Field::new("Support email").required(true).description("Shown on receipts and invoices.").error(email_err).show(ui, |ui| {
                    TextField::new(&mut self.support_email).width(ui.available_width()).show(ui);
                });
                Field::new("About the store").description("Appears on the storefront's about page.").show(ui, |ui| {
                    Textarea::new(&mut self.store_about).hint("What do you sell, and why?").rows(2, 5).max_chars(200).show(ui);
                });
                Field::new("Time zone").description("Used for order dates and the weekly summary.").show(ui, |ui| {
                    let zones: Vec<(usize, &str)> = TIME_ZONES.iter().copied().enumerate().collect();
                    Combobox::new("timezone", &mut self.timezone, &zones)
                        .placeholder("Select a time zone")
                        .search_hint("Search time zones…")
                        .icon(icon::COMPASS)
                        .deselectable(false)
                        .width(ui.available_width())
                        .show(ui);
                });
                Field::new("Currency").show(ui, |ui| {
                    RadioGroup::new(&mut self.currency, &[(0, "USD $"), (1, "EUR €"), (2, "GBP £")]).horizontal(true).show(ui);
                });
                separator_label(ui, "Notifications");
                SwitchRow::new(&mut self.notify_orders, "New orders").hint(Some("A notification for every order")).show(ui);
                SwitchRow::new(&mut self.notify_low_stock, "Low stock").hint(Some("When a product drops below 10 units")).show(ui);
                SwitchRow::new(&mut self.notify_weekly, "Weekly summary").hint(Some("Every Monday at 9:00")).show(ui);
                if !self.notify_orders && !self.notify_low_stock {
                    Alert::new("You'll miss important events")
                        .description("With order and stock alerts off, you'll only hear about them in the weekly summary.")
                        .intent(Intent::Warning)
                        .show(ui);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let saving = now < self.saving_until;
                    if Button::new(if saving { "Saving…" } else { "Save changes" })
                        .icon(lucide::save())
                        .loading(saving)
                        .disabled(name_err.is_some() || email_err.is_some())
                        .show(ui)
                        .clicked()
                    {
                        self.saving_until = now + 1.0;
                        self.toast = Some(ToastState::new("Settings saved", now + 1.0));
                    }
                    if Button::new("Reset").ghost().show(ui).clicked() {
                        self.store_name = "Acme Goods".into();
                        self.support_email = "help@acme.store".into();
                    }
                });
            });
        });
    }

    fn order_sheet(&mut self, ctx: &Context) {
        let Some(idx) = self.open_order else { return };
        let now = ctx.input(|i| i.time);
        let o = &self.orders[idx];
        let (name, email, city) = CUSTOMERS[o.customer];
        let title = format!("Order {}", o.id);
        let (status, amount, product) = (o.status, o.amount, o.product);
        let mut action = None;
        Sheet::new("order-detail", &title, &mut self.sheet_open)
            .description("Placed on Dec 28 via the online store.")
            .width(420.0)
            .show_with_footer(
                ctx,
                |ui| {
                    ui.spacing_mut().item_spacing.y = 14.0;
                    ui.horizontal(|ui| {
                        Badge::new(status.label()).intent(status.intent()).variant(BadgeVariant::Soft).show(ui);
                        Badge::new("Standard shipping").neutral().variant(BadgeVariant::Outline).show(ui);
                    });
                    separator_label(ui, "Customer");
                    ui.horizontal(|ui| {
                        Avatar::new().name(name).size(40.0).show(ui);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new(name).font(typography::semibold(14.0)).color(ui.tokens().text));
                            ui.label(RichText::new(format!("{email} · {city}")).font(typography::regular(12.5)).color(ui.tokens().text_dim));
                        });
                    });
                    separator_label(ui, "Items");
                    let shipping = 6.0;
                    let tax = amount * 0.08;
                    for (label, value, strong) in [
                        (format!("1 × {product}"), money(amount), false),
                        ("Shipping".to_string(), money(shipping), false),
                        ("Tax".to_string(), money(tax), false),
                        ("Total".to_string(), money(amount + shipping + tax), true),
                    ] {
                        ui.horizontal(|ui| {
                            cell_text(ui, &label, strong);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                cell_text(ui, &value, strong);
                            });
                        });
                    }
                    if status == Status::Failed {
                        Alert::new("Payment failed").description("The card was declined. Ask the customer to update their payment method.").intent(Intent::Destructive).show(ui);
                    }
                },
                Some(|ui: &mut Ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::new("Mark as shipped").icon(icon::CHECK).disabled(status != Status::Paid).show(ui).clicked() {
                        action = Some("Marked as shipped");
                    }
                    if Button::new("Refund").destructive().disabled(status != Status::Paid).show(ui).clicked() {
                        action = Some("Refund issued");
                    }
                }),
            );
        if let Some(a) = action {
            if a == "Refund issued" {
                self.orders[idx].status = Status::Refunded;
            }
            self.toast = Some(ToastState::new(format!("{} · {a}", self.orders[idx].id), now));
            self.sheet_open = false;
        }
    }
}

// ------------------------------------------------------------------ Dashboard widgets

/// Rounded panel of a fixed size; `add` fills it with an inner margin.
fn panel(ui: &mut Ui, w: f32, h: f32, add: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let t = ui.tokens();
    ui.painter().rect_filled(rect, 14.0, t.glass(0.035));
    ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0, t.glass(0.08)), StrokeKind::Inside);
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink(20.0)).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child);
}

// ------------------------------------------------------------------ Main Entry Point

fn main() -> eframe::Result {
    let config = DesktopConfig {
        app_id: "rusty-ui-admin-dashboard".into(),
        title: "Acme Admin".into(),
        inner_size: [1360.0, 860.0],
        min_inner_size: [720.0, 520.0],
        titlebar: TitlebarMode::Auto,
        initial_preset: Some("classic".into()),
        appearance: Appearance::Dark,
        smoke_frames: None,
        ..Default::default()
    };
    rusty_ui::desktop::run(config, |_cc| Box::new(AdminApp::new()))
}
