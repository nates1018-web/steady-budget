//! The window: sidebar, affirmation banner and the six pages.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Ui, Vec2};
use egui_plot::{Bar, BarChart, Legend, Line, LineStyle, Plot, PlotPoints};

use crate::model::{self, Asset, AssetKind, Data, Debt, DebtKind, Expense, Frequency, Income, Paid, Strategy};
use crate::notify;
use crate::plan::{self, PlanResult};
use crate::theme::*;

const AFFIRMATIONS: [&str; 24] = [
    "You are more than your balance. Every payment is a step forward.",
    "Progress, not perfection. Small payments still count.",
    "You're facing your finances with courage — that matters.",
    "Debt is a situation, not a definition of who you are.",
    "Breathe in. Breathe out. You have a plan now.",
    "Every dollar you put toward debt is a gift to future you.",
    "It's okay to go slowly. Steady wins.",
    "You've handled hard things before. You can handle this.",
    "Checking in on your money is an act of self-care.",
    "One bill at a time. One month at a time.",
    "You are building a calmer, freer future.",
    "Mistakes with money are lessons, not life sentences.",
    "Your worth is not measured in dollars.",
    "You don't have to fix everything today.",
    "Look how far you've come by just starting.",
    "Peace of mind is being built, payment by payment.",
    "You are allowed to celebrate small wins.",
    "Clarity replaces worry. You can see the whole picture now.",
    "Rest is productive too. Be gentle with yourself.",
    "The finish line gets closer every single month.",
    "You're in charge of your money — it isn't in charge of you.",
    "Asking for help and making a plan are signs of strength.",
    "Today you chose to look. That's brave.",
    "Your future self is already thanking you.",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Debts,
    Plan,
    Income,
    Assets,
    Reminders,
}

impl Page {
    const ALL: [Page; 6] = [Page::Dashboard, Page::Debts, Page::Plan, Page::Income, Page::Assets, Page::Reminders];
    fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Overview",
            Page::Debts => "Debts & bills",
            Page::Plan => "Payment plan",
            Page::Income => "Income & spending",
            Page::Assets => "Assets",
            Page::Reminders => "Reminders",
        }
    }
    fn color(self) -> Color32 {
        match self {
            Page::Dashboard => CALM,
            Page::Debts => DEBT,
            Page::Plan => PLAN,
            Page::Income => INCOME,
            Page::Assets => ASSET,
            Page::Reminders => REMIND,
        }
    }
}

enum Editor {
    Debt(Option<u64>, Debt),
    Income(Option<u64>, Income),
    Expense(Option<u64>, Expense),
    Asset(Option<u64>, Asset),
}

struct Due {
    idx: usize,
    date: NaiveDate,
    days: i64,
    amount: f64,
    paid: bool,
}

pub struct BudgetApp {
    data: Data,
    page: Page,
    editor: Option<Editor>,
    affirmation: usize,
    affirmation_changed_at: f64,
    last_saved: String,
    last_save_time: f64,
    toast: Option<(String, f64)>,
    confirm_fresh: bool,
    // Screenshot mode.
    screenshot: Option<PathBuf>,
    frames: u32,
    shot_requested: bool,
    shot_done: Arc<AtomicBool>,
}

impl BudgetApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> Self {
        apply_style(&cc.egui_ctx);
        let data = if screenshot.is_some() { Data::sample() } else { model::load() };
        let last_saved = serde_json::to_string_pretty(&data).unwrap_or_default();
        let day = Local::now().ordinal() as usize;
        BudgetApp {
            data,
            // STEADY_PAGE lets a check open on a given page (e.g. "plan").
            page: match std::env::var("STEADY_PAGE").unwrap_or_default().as_str() {
                "debts" => Page::Debts,
                "plan" => Page::Plan,
                "income" => Page::Income,
                "assets" => Page::Assets,
                "reminders" => Page::Reminders,
                _ => Page::Dashboard,
            },
            editor: None,
            affirmation: day % AFFIRMATIONS.len(),
            affirmation_changed_at: 0.0,
            last_saved,
            last_save_time: 0.0,
            toast: None,
            confirm_fresh: false,
            screenshot,
            frames: 0,
            shot_requested: false,
            shot_done: Arc::new(AtomicBool::new(false)),
        }
    }

    fn today() -> NaiveDate {
        Local::now().date_naive()
    }

    fn plan(&self) -> PlanResult {
        plan::simulate(&self.data.debts, self.data.settings.strategy, self.data.settings.extra_payment, true)
    }

    fn baseline(&self) -> PlanResult {
        plan::simulate(&self.data.debts, self.data.settings.strategy, 0.0, false)
    }

    /// Payments coming up: this month's (if not paid yet) and next month's within ~5 weeks.
    fn upcoming(&self, plan: &PlanResult) -> Vec<Due> {
        let today = Self::today();
        let mut out = vec![];
        for (i, d) in self.data.debts.iter().enumerate() {
            let planned = plan.months.first().map(|m| m.payments[i]).unwrap_or(0.0);
            for offset in 0..2 {
                let (y, m) = add_months(today.year(), today.month(), offset);
                let date = due_date(y, m, d.due_day);
                let days = (date - today).num_days();
                if offset == 1 && days > 35 {
                    continue;
                }
                let paid = self.data.is_paid(d.id, y, m);
                if !paid && d.balance <= 0.005 {
                    continue;
                }
                let amount = planned.max(d.min_payment.min(d.balance));
                out.push(Due { idx: i, date, days, amount, paid });
            }
        }
        out.sort_by_key(|d| (d.paid, d.date));
        out
    }

    fn mark_paid(&mut self, due: &Due) {
        let d = &mut self.data.debts[due.idx];
        let amount = due.amount.min(d.balance);
        d.balance = (d.balance - amount).max(0.0);
        let p = Paid { debt_id: d.id, year: due.date.year(), month: due.date.month(), amount };
        let name = d.name.clone();
        self.data.paid.push(p);
        self.toast(format!("Nice work! {} marked paid ({}).", name, money(amount)));
    }

    fn undo_paid(&mut self, due: &Due) {
        let id = self.data.debts[due.idx].id;
        if let Some(pos) = self
            .data
            .paid
            .iter()
            .position(|p| p.debt_id == id && p.year == due.date.year() && p.month == due.date.month())
        {
            let p = self.data.paid.remove(pos);
            self.data.debts[due.idx].balance += p.amount;
        }
    }

    fn toast(&mut self, text: String) {
        self.toast = Some((text, 0.0));
    }

    fn send_reminders(&mut self, plan: &PlanResult, force: bool) -> usize {
        let within = self.data.settings.remind_days_before as i64;
        let dues: Vec<Due> = self.upcoming(plan).into_iter().filter(|d| !d.paid && d.days <= within).collect();
        if dues.is_empty() {
            if force {
                notify::send("Steady — no payments due soon", "You're all caught up. Enjoy a calm day.");
            }
            return 0;
        }
        let mut lines = vec![];
        for d in dues.iter().take(4) {
            let name = &self.data.debts[d.idx].name;
            lines.push(format!("{} {} — {}", name, when_text(d.days), money(d.amount)));
        }
        if dues.len() > 4 {
            lines.push(format!("…and {} more", dues.len() - 4));
        }
        let title = if dues.len() == 1 {
            "Payment reminder: 1 payment coming up".to_string()
        } else {
            format!("Payment reminder: {} payments coming up", dues.len())
        };
        notify::send(&title, &lines.join("\n"));
        dues.len()
    }
}

fn add_months(y: i32, m: u32, n: u32) -> (i32, u32) {
    let t = y * 12 + (m as i32 - 1) + n as i32;
    (t / 12, (t % 12) as u32 + 1)
}

fn due_date(y: i32, m: u32, day: u32) -> NaiveDate {
    let mut d = day.clamp(1, 31);
    loop {
        if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
            return date;
        }
        d -= 1;
    }
}

fn when_text(days: i64) -> String {
    match days {
        d if d < -1 => format!("was due {} days ago", -d),
        -1 => "was due yesterday".into(),
        0 => "is due today".into(),
        1 => "is due tomorrow".into(),
        d => format!("is due in {d} days"),
    }
}

fn month_label(months_from_now: f64) -> String {
    const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let today = Local::now().date_naive();
    let t = today.year() * 12 + today.month0() as i32 + months_from_now.round().max(0.0) as i32;
    format!("{} {}", NAMES[(t % 12) as usize], t / 12)
}

fn duration_label(months: usize) -> String {
    let (y, m) = (months / 12, months % 12);
    match (y, m) {
        (0, m) => format!("{m} month{}", if m == 1 { "" } else { "s" }),
        (y, 0) => format!("{y} year{}", if y == 1 { "" } else { "s" }),
        (y, m) => format!("{y} yr {m} mo"),
    }
}

fn stat_tile(ui: &mut Ui, width: f32, color: Color32, label: &str, value: &str, note: &str) {
    col(ui, Vec2::new(width, 110.0), |ui| {
        egui::Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(width - 30.0);
                ui.horizontal(|ui| {
                    dot(ui, color);
                    ui.label(RichText::new(label).size(13.5).color(MUTED));
                });
                ui.label(RichText::new(value).size(24.0).strong().color(color.gamma_multiply(0.92)));
                ui.label(RichText::new(note).size(12.5).color(MUTED));
            });
    });
}

/// A fixed-width, top-to-bottom column (children never inherit a sideways layout).
fn col(ui: &mut Ui, size: Vec2, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(size.x, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(size.x);
        add(ui);
    });
}

/// Legend line with fixed columns so names and amounts never overlap.
fn legend_row(ui: &mut Ui, color: Color32, name: &str, value: f64, total: f64) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(3), color);
        ui.allocate_ui_with_layout(Vec2::new(128.0, 18.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(128.0);
            ui.add(egui::Label::new(RichText::new(name).size(13.5)).truncate());
        });
        ui.add_sized([70.0, 18.0], egui::Label::new(RichText::new(money0(value)).strong().size(13.5)));
        let pct = if total > 0.0 { value / total * 100.0 } else { 0.0 };
        ui.label(RichText::new(format!("{pct:.0}%")).color(MUTED).size(12.5));
    });
}

/// A small heart drawn from two circles and a triangle.
fn heart(p: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    let lobe = r * 0.55;
    p.circle_filled(c + Vec2::new(-lobe * 0.95, -lobe * 0.35), lobe, color);
    p.circle_filled(c + Vec2::new(lobe * 0.95, -lobe * 0.35), lobe, color);
    p.add(egui::Shape::convex_polygon(
        vec![c + Vec2::new(-r * 1.02, -lobe * 0.1), c + Vec2::new(r * 1.02, -lobe * 0.1), c + Vec2::new(0.0, r * 1.05)],
        color,
        Stroke::NONE,
    ));
}

fn section_heading(ui: &mut Ui, title: &str, sub: &str, color: Color32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 44.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(3), color);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(24.0).strong());
            ui.label(RichText::new(sub).size(13.5).color(MUTED));
        });
    });
    ui.add_space(6.0);
}

fn money_drag(ui: &mut Ui, v: &mut f64) -> egui::Response {
    ui.add(egui::DragValue::new(v).speed(5.0).range(0.0..=100_000_000.0).prefix("$").fixed_decimals(2))
}

fn primary_button(ui: &mut Ui, text: &str, color: Color32) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(color).corner_radius(CornerRadius::same(8)))
}

fn hint_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(13.5).color(MUTED));
}

impl eframe::App for BudgetApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.screenshot.is_some() {
            // Keep drawing even when the window is covered or unfocused.
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
            if self.shot_done.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        // Daily reminders (once per calendar day, while the app is open or when it starts).
        let today = Self::today().format("%Y-%m-%d").to_string();
        if self.data.settings.desktop_notifications && self.data.settings.last_notified != today {
            let plan = self.plan();
            self.send_reminders(&plan, false);
            self.data.settings.last_notified = today;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(60));
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.frames += 1;

        // Rotate the affirmation every 40 seconds.
        if now - self.affirmation_changed_at > 40.0 {
            if self.affirmation_changed_at > 0.0 {
                self.affirmation = (self.affirmation + 1) % AFFIRMATIONS.len();
            }
            self.affirmation_changed_at = now;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(5));

        let plan = self.plan();

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(220.0)
            .frame(egui::Frame::new().fill(SIDEBAR).inner_margin(Margin::symmetric(14, 18)))
            .show(ui, |ui| self.sidebar(ui, &plan));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 24, right: 24, top: 18, bottom: 10 }))
            .show(ui, |ui| {
                self.affirmation_banner(ui, now);
                ui.add_space(10.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 12.0);
                    match self.page {
                        Page::Dashboard => self.page_dashboard(ui, &plan),
                        Page::Debts => self.page_debts(ui),
                        Page::Plan => self.page_plan(ui, &plan),
                        Page::Income => self.page_income(ui),
                        Page::Assets => self.page_assets(ui),
                        Page::Reminders => self.page_reminders(ui, &plan),
                    }
                    ui.add_space(20.0);
                });
            });

        self.editor_window(&ctx);
        self.fresh_window(&ctx);
        self.toast_overlay(&ctx, now);

        // Save changes (never in screenshot mode).
        if self.screenshot.is_none() && now - self.last_save_time > 1.0 {
            self.last_save_time = now;
            if let Ok(text) = serde_json::to_string_pretty(&self.data) {
                if text != self.last_saved {
                    model::save_text(&text);
                    self.last_saved = text;
                }
            }
        }

        // Screenshot mode: after ~120 frames, save the window picture and quit.
        if let Some(path) = self.screenshot.clone() {
            if self.frames >= 120 && !self.shot_requested {
                self.shot_requested = true;
                let done = self.shot_done.clone();
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.resolution();
                    let mut buf = Vec::with_capacity(w * h * 4);
                    for p in img.pixels() {
                        buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                    }
                    if let Some(dir) = path.parent() {
                        if !dir.as_os_str().is_empty() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                    }
                    if let Some(rgba) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                        if let Err(e) = rgba.save(&path) {
                            eprintln!("could not save screenshot: {e}");
                        }
                    }
                    done.store(true, Ordering::SeqCst);
                });
            }
            ctx.request_repaint();
        }
    }
}

// ---------------------------------------------------------------- layout pieces
impl BudgetApp {
    fn sidebar(&mut self, ui: &mut Ui, plan: &PlanResult) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 17.0, CALM);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "S", egui::FontId::proportional(20.0), Color32::WHITE);
            ui.vertical(|ui| {
                ui.label(RichText::new("Steady").size(21.0).strong().color(Color32::WHITE));
                ui.label(RichText::new("debt & budget planner").size(12.0).color(Color32::from_gray(170)));
            });
        });
        ui.add_space(22.0);
        let dues_soon = self
            .upcoming(plan)
            .iter()
            .filter(|d| !d.paid && d.days <= self.data.settings.remind_days_before as i64)
            .count();
        for p in Page::ALL {
            let selected = self.page == p;
            let fill = if selected { Color32::from_rgb(52, 62, 96) } else { Color32::TRANSPARENT };
            let resp = egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 5.0, p.color());
                        let col = if selected { Color32::WHITE } else { Color32::from_gray(200) };
                        ui.label(RichText::new(p.label()).size(15.0).color(col).strong());
                        if p == Page::Reminders && dues_soon > 0 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                egui::Frame::new()
                                    .fill(REMIND)
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(7, 1))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(dues_soon.to_string()).size(12.0).strong().color(Color32::WHITE));
                                    });
                            });
                        }
                    });
                })
                .response;
            let resp = resp.interact(egui::Sense::click());
            if resp.clicked() {
                self.page = p;
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.add_space(2.0);
        }

        // Push the goal box to the bottom of the sidebar.
        let bottom_block = if self.data.is_sample { 170.0 } else { 100.0 };
        ui.add_space((ui.available_height() - bottom_block).max(12.0));
        {
            let free = if self.data.debts.is_empty() {
                "No debts added yet".to_string()
            } else {
                match plan.months_to_free() {
                    Some(m) => format!("Debt-free by {}", month_label(m as f64)),
                    None => "Plan needs a bigger payment".to_string(),
                }
            };
            let total0: f64 = self.data.debts.iter().map(|d| d.balance).sum::<f64>();
            egui::Frame::new()
                .fill(Color32::from_rgb(44, 53, 86))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("YOUR GOAL").size(11.0).color(Color32::from_gray(160)));
                        ui.label(RichText::new(free).size(14.5).strong().color(Color32::WHITE));
                        ui.label(RichText::new(format!("{} to go", money0(total0))).size(12.5).color(Color32::from_gray(185)));
                    });
                });
            if self.data.is_sample {
                ui.add_space(8.0);
                ui.label(RichText::new("Showing example numbers.").size(12.0).color(Color32::from_gray(170)));
                let b = egui::Button::new(RichText::new("Start with my own").size(13.0).color(Color32::WHITE)).fill(Color32::from_rgb(60, 72, 110));
                if ui.add(b).clicked() {
                    self.confirm_fresh = true;
                }
            }
        }
    }

    fn affirmation_banner(&mut self, ui: &mut Ui, now: f64) {
        let fade = ((now - self.affirmation_changed_at) / 0.6).clamp(0.0, 1.0) as f32;
        egui::Frame::new()
            .fill(Color32::from_rgb(228, 245, 246))
            .stroke(Stroke::new(1.0, Color32::from_rgb(196, 232, 234)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 15.0, CALM);
                    heart(ui.painter(), rect.center(), 7.0, Color32::WHITE);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("A gentle reminder").size(12.0).color(Color32::from_rgb(40, 130, 140)));
                        ui.label(
                            RichText::new(AFFIRMATIONS[self.affirmation])
                                .size(16.5)
                                .italics()
                                .color(Color32::from_rgb(28, 82, 92).gamma_multiply(0.4 + 0.6 * fade)),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Another one").clicked() {
                            self.affirmation = (self.affirmation + 1) % AFFIRMATIONS.len();
                            self.affirmation_changed_at = now;
                        }
                    });
                });
            });
    }

    fn toast_overlay(&mut self, ctx: &egui::Context, now: f64) {
        let mut clear = false;
        if let Some((text, start)) = &mut self.toast {
            if *start == 0.0 {
                *start = now;
            }
            if now - *start > 4.0 {
                clear = true;
            } else {
                #[allow(deprecated)]
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(34, 120, 90))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(18, 10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(text.as_str()).color(Color32::WHITE).size(15.0));
                            });
                    });
                ctx.request_repaint();
            }
        }
        if clear {
            self.toast = None;
        }
    }

    fn fresh_window(&mut self, ctx: &egui::Context) {
        if !self.confirm_fresh {
            return;
        }
        egui::Window::new("Start fresh?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("This clears the example debts, income and assets so you can add your own.");
                ui.horizontal(|ui| {
                    if primary_button(ui, "Clear examples", PLAN).clicked() {
                        let mut d = Data::empty();
                        d.settings.desktop_notifications = self.data.settings.desktop_notifications;
                        self.data = d;
                        self.confirm_fresh = false;
                        self.page = Page::Debts;
                        self.toast("A fresh start. Add your first debt or bill.".into());
                    }
                    if ui.button("Keep them").clicked() {
                        self.confirm_fresh = false;
                    }
                });
            });
    }
}

// ---------------------------------------------------------------- overview & debts
impl BudgetApp {
    fn page_dashboard(&mut self, ui: &mut Ui, plan: &PlanResult) {
        section_heading(ui, "Your money at a glance", "Everything in one calm place. Colors stay the same on every page.", CALM);

        let w = ui.available_width();
        let gap = 12.0;
        let tile = ((w - gap * 4.0) / 5.0).max(150.0);
        {
            let d = &self.data;
            let free_text = if d.debts.is_empty() {
                ("—".to_string(), "add a debt to see".to_string())
            } else {
                match plan.months_to_free() {
                    Some(m) => (month_label(m as f64), format!("in {}", duration_label(m))),
                    None => ("Not yet".into(), "raise your payment".into()),
                }
            };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_tile(ui, tile, DEBT, "Total debt", &money0(d.total_debt()), &format!("{} debts & bills", d.debts.len()));
                stat_tile(ui, tile, INCOME, "Monthly income", &money0(d.monthly_income()), &format!("{} sources", d.incomes.len()));
                stat_tile(ui, tile, ASSET, "Assets", &money0(d.total_assets()), &format!("net worth {}", money0(d.net_worth())));
                stat_tile(ui, tile, PLAN, "Debt-free by", &free_text.0, &free_text.1);
                let left = d.left_over();
                let (c, note) = if left >= 0.0 { (CALM, "after bills & plan") } else { (DEBT, "plan is over budget") };
                stat_tile(ui, tile, c, "Left each month", &money0(left), note);
            });
        }
        ui.add_space(12.0);

        let half = (w - gap) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            col(ui, Vec2::new(half, 320.0), |ui| {
                card(ui, "Where your debt is", |ui| {
                    let total = self.data.total_debt();
                    let slices: Vec<(f64, Color32)> =
                        self.data.debts.iter().enumerate().map(|(i, d)| (d.balance, palette(i))).collect();
                    ui.horizontal_top(|ui| {
                        donut(ui, 200.0, &slices, &money0(total), "total owed");
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            for (i, d) in self.data.debts.iter().enumerate() {
                                legend_row(ui, palette(i), &d.name, d.balance, total);
                            }
                        });
                    });
                });
            });
            col(ui, Vec2::new(half, 320.0), |ui| {
                card(ui, "Your monthly money flow", |ui| {
                    let d = &self.data;
                    let items = [
                        ("Income", d.monthly_income(), INCOME),
                        ("Living", d.monthly_expenses(), LIVING),
                        ("Minimums", d.total_min_payments(), DEBT),
                        ("Extra", d.settings.extra_payment, PLAN),
                        ("Left over", d.left_over().max(0.0), CALM),
                    ];
                    let names: Vec<String> = items.iter().map(|i| i.0.to_string()).collect();
                    Plot::new("flow")
                        .show_x(false)
                        .show_y(false)
                        .height(170.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .allow_scroll(false)
                        .show_grid([false, true])
                        .y_axis_formatter(|m, _| money0(m.value))
                        .x_axis_formatter(move |m, _| index_label(&names, m.value))
                        .include_y(0.0)
                        .show(ui, move |pui| {
                            for (i, (name, v, c)) in items.iter().enumerate() {
                                let bar = Bar::new(i as f64, *v).width(0.6).fill(*c).name(*name);
                                pui.bar_chart(BarChart::new(*name, vec![bar]).color(*c));
                            }
                        });
                    ui.horizontal_wrapped(|ui| {
                        for (name, v, c) in items {
                            dot(ui, c);
                            ui.label(RichText::new(format!("{name} {}", money0(v))).size(13.0));
                        }
                    });
                });
            });
        });
        ui.add_space(12.0);

        let base = self.baseline();
        card(ui, "Your path to debt-free", |ui| {
            let start = self.data.total_debt();
            ui.horizontal(|ui| {
                let pay = money0(self.data.total_min_payments() + self.data.settings.extra_payment);
                hint_text(ui, &format!("Focus: {}  ·  paying {} a month", self.data.settings.strategy.title(), pay));
                if let Some(a) = plan.months_to_free() {
                    let saved = base.total_interest - plan.total_interest;
                    if saved > 1.0 {
                        badge(ui, &format!("Saves {} in interest", money0(saved)), INCOME);
                    }
                    if let Some(b) = base.months_to_free() {
                        if b > a {
                            badge(ui, &format!("{} sooner than minimums", duration_label(b - a)), PLAN);
                        }
                    }
                }
            });
            balance_chart(ui, "path", plan, &base, start, 230.0);
        });
        ui.add_space(12.0);

        let dues: Vec<Due> = self.upcoming(plan).into_iter().filter(|d| !d.paid).take(4).collect();
        let mut paid_click: Option<usize> = None;
        card(ui, "Coming up next", |ui| {
            if dues.is_empty() {
                hint_text(ui, "Nothing due soon. You're all caught up.");
            }
            for (k, due) in dues.iter().enumerate() {
                if self.due_row(ui, due) {
                    paid_click = Some(k);
                }
            }
        });
        if let Some(k) = paid_click {
            self.mark_paid(&dues[k]);
        }
    }

    /// One reminder row. Returns true if "Mark paid" was clicked.
    fn due_row(&self, ui: &mut Ui, due: &Due) -> bool {
        let d = &self.data.debts[due.idx];
        let color = if due.paid {
            INCOME
        } else if due.days < 0 {
            DEBT
        } else if due.days <= self.data.settings.remind_days_before as i64 {
            REMIND
        } else {
            ASSET
        };
        let mut clicked = false;
        egui::Frame::new()
            .fill(soft(color, 0.08))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    dot(ui, palette(due.idx));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&d.name).strong());
                        let sub = format!("{} · {}", due.date.format("%a, %b %-d"), d.kind.label());
                        ui.label(RichText::new(sub).size(12.5).color(MUTED));
                    });
                    ui.add_space(12.0);
                    let status = if due.paid { "Paid".to_string() } else { when_text(due.days).replacen("is ", "", 1) };
                    badge(ui, &status, color);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !due.paid && primary_button(ui, "Mark paid", INCOME).clicked() {
                            clicked = true;
                        }
                        ui.label(RichText::new(money(due.amount)).size(16.0).strong());
                    });
                });
            });
        ui.add_space(2.0);
        clicked
    }

    fn page_debts(&mut self, ui: &mut Ui) {
        section_heading(ui, "Debts & bills", "Names, amounts and interest rates. Rate colors: green is low, red is very high.", DEBT);
        let mut add = false;
        ui.horizontal(|ui| {
            if primary_button(ui, "+ Add a debt or bill", DEBT).clicked() {
                add = true;
            }
            ui.add_space(8.0);
            for (label, apr) in [("Low < 7%", 0.0), ("Medium 7–15%", 10.0), ("High 15–22%", 18.0), ("Very high 22%+", 30.0)] {
                badge(ui, label, apr_band(apr).1);
            }
        });
        if add {
            let n = self.data.debts.len() as u32;
            let d = Debt { id: 0, name: String::new(), kind: DebtKind::CreditCard, balance: 0.0, apr: 0.0, min_payment: 0.0, due_day: 1, priority: n };
            self.editor = Some(Editor::Debt(None, d));
        }
        ui.add_space(8.0);

        let mut edit: Option<usize> = None;
        card(ui, "", |ui| {
            if self.data.debts.is_empty() {
                hint_text(ui, "No debts yet. Add your first one above — you've got this.");
                return;
            }
            egui::Grid::new("debts").num_columns(9).striped(true).spacing([18.0, 10.0]).show(ui, |ui| {
                for h in ["", "Name", "Type", "Balance", "Interest rate", "Minimum", "Due", "Interest / month", ""] {
                    ui.label(RichText::new(h).size(13.0).color(MUTED).strong());
                }
                ui.end_row();
                for (i, d) in self.data.debts.iter().enumerate() {
                    dot(ui, palette(i));
                    ui.label(RichText::new(&d.name).strong());
                    ui.label(RichText::new(d.kind.label()).color(MUTED));
                    ui.label(RichText::new(money(d.balance)).strong().color(DEBT.gamma_multiply(0.9)));
                    let (band, c) = apr_band(d.apr);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:.2}%", d.apr)).strong());
                        badge(ui, band, c);
                    });
                    ui.label(money(d.min_payment));
                    ui.label(format!("Day {}", d.due_day));
                    ui.label(RichText::new(money(d.monthly_interest())).color(MUTED));
                    if ui.button("Edit").clicked() {
                        edit = Some(i);
                    }
                    ui.end_row();
                }
                let tb = self.data.total_debt();
                let avg = if tb > 0.0 { self.data.debts.iter().map(|d| d.apr * d.balance).sum::<f64>() / tb } else { 0.0 };
                ui.label("");
                ui.label(RichText::new("Total").strong());
                ui.label("");
                ui.label(RichText::new(money(tb)).strong());
                ui.label(RichText::new(format!("avg {avg:.2}%")).color(MUTED));
                ui.label(RichText::new(money(self.data.total_min_payments())).strong());
                ui.label("");
                ui.label(RichText::new(money(self.data.debts.iter().map(|d| d.monthly_interest()).sum())).strong());
                ui.label("");
                ui.end_row();
            });
        });
        if let Some(i) = edit {
            let d = self.data.debts[i].clone();
            self.editor = Some(Editor::Debt(Some(d.id), d));
        }
        ui.add_space(12.0);

        if self.data.debts.is_empty() {
            return;
        }
        let w = ui.available_width();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            col(ui, Vec2::new((w - 12.0) / 2.0, 300.0), |ui| {
                card(ui, "Interest rates compared", |ui| {
                    let names: Vec<String> = self.data.debts.iter().map(|d| d.name.clone()).collect();
                    let bars: Vec<Bar> = self
                        .data
                        .debts
                        .iter()
                        .enumerate()
                        .map(|(i, d)| Bar::new(i as f64, d.apr).width(0.6).fill(apr_band(d.apr).1).name(&d.name))
                        .collect();
                    Plot::new("rates")
                        .height(230.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .allow_scroll(false)
                        .include_y(0.0)
                        .y_axis_formatter(|m, _| format!("{:.0}%", m.value))
                        .x_axis_formatter(move |m, _| index_label(&names, m.value))
                        .show(ui, move |pui| pui.bar_chart(BarChart::new("Interest rate", bars)));
                });
            });
            col(ui, Vec2::new((w - 12.0) / 2.0, 300.0), |ui| {
                card(ui, "Interest you pay each month", |ui| {
                    let total: f64 = self.data.debts.iter().map(|d| d.monthly_interest()).sum();
                    let slices: Vec<(f64, Color32)> =
                        self.data.debts.iter().enumerate().map(|(i, d)| (d.monthly_interest(), palette(i))).collect();
                    ui.horizontal_top(|ui| {
                        donut(ui, 190.0, &slices, &money0(total), "interest / mo");
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            for (i, d) in self.data.debts.iter().enumerate() {
                                legend_row(ui, palette(i), &d.name, d.monthly_interest(), total);
                            }
                        });
                    });
                });
            });
        });
    }
}

fn index_label(names: &[String], v: f64) -> String {
    let i = v.round();
    if (v - i).abs() < 0.01 && i >= 0.0 && (i as usize) < names.len() { names[i as usize].clone() } else { String::new() }
}

// ---------------------------------------------------------------- payment plan
impl BudgetApp {
    fn page_plan(&mut self, ui: &mut Ui, plan: &PlanResult) {
        section_heading(ui, "Payment plan", "Choose a focus and how much extra you can add. Freed-up payments roll into the next debt.", PLAN);

        let w = ui.available_width();
        card(ui, "1. Pick your focus", |ui| {
            let n = Strategy::ALL.len() as f32;
            let cw = ((w - 32.0 - 10.0 * (n - 1.0)) / n).max(140.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for s in Strategy::ALL {
                    let sel = self.data.settings.strategy == s;
                    let resp = egui::Frame::new()
                        .fill(if sel { soft(PLAN, 0.14) } else { Color32::from_rgb(248, 249, 253) })
                        .stroke(Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { PLAN } else { BORDER }))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(cw - 26.0);
                            ui.set_min_height(96.0);
                            ui.vertical(|ui| {
                                ui.set_width(cw - 26.0);
                                ui.label(RichText::new(s.title()).strong().size(15.0).color(if sel { PLAN } else { TEXT }));
                                ui.add(egui::Label::new(RichText::new(s.blurb()).size(12.5).color(MUTED)).wrap());
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.data.settings.strategy = s;
                    }
                }
            });
        });
        ui.add_space(10.0);

        card(ui, "2. Monthly payment", |ui| {
            let mins = self.data.total_min_payments();
            ui.horizontal(|ui| {
                ui.label("Minimum payments:");
                ui.label(RichText::new(money(mins)).strong());
                ui.add_space(16.0);
                ui.label("Extra each month:");
                ui.add(egui::Slider::new(&mut self.data.settings.extra_payment, 0.0..=3000.0).step_by(5.0).prefix("$").fixed_decimals(0));
                ui.add_space(16.0);
                ui.label("Total:");
                ui.label(RichText::new(money(mins + self.data.settings.extra_payment)).strong().color(PLAN));
            });
            let spare = self.data.monthly_income() - self.data.monthly_expenses() - mins;
            ui.horizontal(|ui| {
                if spare > 0.0 {
                    let half = (spare / 2.0 / 5.0).floor() * 5.0;
                    hint_text(ui, &format!("After living costs and minimums you have about {} a month free.", money0(spare)));
                    if ui.button(format!("Use half ({})", money0(half))).clicked() {
                        self.data.settings.extra_payment = half;
                    }
                } else if self.data.incomes.is_empty() {
                    hint_text(ui, "Add your income to see how much extra you can comfortably pay.");
                } else {
                    hint_text(ui, "Money is tight right now — that's okay. Minimums keep you on track.");
                }
            });
        });
        ui.add_space(10.0);

        if self.data.debts.is_empty() {
            card(ui, "", |ui| hint_text(ui, "Add debts on the Debts & bills page to build a plan."));
            return;
        }

        let base = self.baseline();
        let gap = 12.0;
        let tile = (w - gap * 3.0) / 4.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            match plan.months_to_free() {
                Some(m) => stat_tile(ui, tile, PLAN, "Debt-free by", &month_label(m as f64), &format!("in {}", duration_label(m))),
                None => stat_tile(ui, tile, DEBT, "Debt-free by", "Over 50 years", "payments don't cover interest"),
            }
            stat_tile(ui, tile, DEBT, "Total interest", &money0(plan.total_interest), "over the whole plan");
            let saved = (base.total_interest - plan.total_interest).max(0.0);
            stat_tile(ui, tile, INCOME, "Interest saved", &money0(saved), "vs. paying only minimums");
            let sooner = match (plan.months_to_free(), base.months_to_free()) {
                (Some(a), Some(b)) if b > a => duration_label(b - a),
                (Some(_), None) => "Years".into(),
                _ => "—".into(),
            };
            stat_tile(ui, tile, CALM, "Time saved", &sooner, "vs. paying only minimums");
        });
        ui.add_space(10.0);

        let mut swap: Option<(usize, usize)> = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let lw = (w - gap) * 0.42;
            col(ui, Vec2::new(lw, 360.0), |ui| {
                card(ui, "Payoff order", |ui| {
                    let custom = self.data.settings.strategy == Strategy::Custom;
                    if custom {
                        hint_text(ui, "Use the arrows to set your own order.");
                    }
                    for (rank, &i) in plan.order.iter().enumerate() {
                        let d = &self.data.debts[i];
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{}.", rank + 1)).strong().color(MUTED));
                            dot(ui, palette(i));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&d.name).strong());
                                let when = match plan.payoff_month[i] {
                                    Some(0) => "Already paid off".to_string(),
                                    Some(m) => format!("Paid off {} ({})", month_label(m as f64), duration_label(m)),
                                    None => "Not paid off within 50 years".to_string(),
                                };
                                ui.label(RichText::new(when).size(12.5).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if custom {
                                    if rank + 1 < plan.order.len() && ui.small_button("▼").clicked() {
                                        swap = Some((rank, rank + 1));
                                    }
                                    if rank > 0 && ui.small_button("▲").clicked() {
                                        swap = Some((rank, rank - 1));
                                    }
                                }
                                let (band, c) = apr_band(d.apr);
                                badge(ui, &format!("{:.1}% {}", d.apr, band.to_lowercase()), c);
                                ui.label(money0(d.balance));
                            });
                        });
                        let frac = match plan.payoff_month[i] {
                            Some(m) => 1.0 - m as f32 / plan.months.len().max(1) as f32,
                            None => 0.0,
                        };
                        let pw = ui.available_width();
                        progress(ui, frac.max(0.03), palette(i), pw);
                        ui.add_space(4.0);
                    }
                });
            });
            col(ui, Vec2::new(w - gap - lw, 360.0), |ui| {
                card(ui, "Balances over time", |ui| {
                    let names: Vec<String> = self.data.debts.iter().map(|d| d.name.clone()).collect();
                    let series: Vec<Vec<[f64; 2]>> = self
                        .data
                        .debts
                        .iter()
                        .enumerate()
                        .map(|(i, d)| {
                            let mut v = vec![[0.0, d.balance]];
                            for (m, mo) in plan.months.iter().enumerate() {
                                v.push([(m + 1) as f64, mo.balances[i]]);
                            }
                            v
                        })
                        .collect();
                    Plot::new("per_debt")
                        .height(300.0)
                        .legend(Legend::default())
                        .allow_scroll(false)
                        .include_y(0.0)
                        .y_axis_formatter(|m, _| money0(m.value))
                        .x_axis_formatter(|m, _| month_label(m.value))
                        .show(ui, move |pui| {
                            for (i, pts) in series.into_iter().enumerate() {
                                pui.line(Line::new(names[i].clone(), PlotPoints::from(pts)).color(palette(i)).width(2.5));
                            }
                        });
                });
            });
        });
        if let Some((a, b)) = swap {
            let mut order = plan.order.clone();
            order.swap(a, b);
            for (rank, &i) in order.iter().enumerate() {
                self.data.debts[i].priority = rank as u32;
            }
        }
        ui.add_space(10.0);

        card(ui, "Month-by-month schedule (first 12 months)", |ui| {
            egui::ScrollArea::horizontal().id_salt("sched").show(ui, |ui| {
                egui::Grid::new("schedule").striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new("Month").strong().color(MUTED));
                    for (i, d) in self.data.debts.iter().enumerate() {
                        ui.horizontal(|ui| {
                            dot(ui, palette(i));
                            ui.label(RichText::new(&d.name).strong().color(MUTED));
                        });
                    }
                    ui.label(RichText::new("Total paid").strong().color(MUTED));
                    ui.label(RichText::new("Still owed").strong().color(MUTED));
                    ui.end_row();
                    for (m, mo) in plan.months.iter().take(12).enumerate() {
                        ui.label(month_label(m as f64));
                        for (i, p) in mo.payments.iter().enumerate() {
                            let extra = *p > self.data.debts[i].min_payment + 0.01;
                            if *p <= 0.0 {
                                ui.label(RichText::new("—").color(MUTED));
                            } else if extra {
                                ui.label(RichText::new(money(*p)).strong().color(PLAN));
                            } else {
                                ui.label(money(*p));
                            }
                        }
                        ui.label(RichText::new(money(mo.payments.iter().sum())).strong());
                        ui.label(money0(mo.balances.iter().sum()));
                        ui.end_row();
                    }
                });
            });
            hint_text(ui, "Purple = the debt getting your extra money that month.");
        });
    }
}

// ---------------------------------------------------------------- income, assets, reminders
impl BudgetApp {
    fn page_income(&mut self, ui: &mut Ui) {
        section_heading(ui, "Income & spending", "What comes in, what goes out, and what's left for your plan.", INCOME);
        let w = ui.available_width();
        let gap = 12.0;
        let tile = (w - gap * 3.0) / 4.0;
        {
            let d = &self.data;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let yearly = format!("{} per year", money0(d.monthly_income() * 12.0));
                stat_tile(ui, tile, INCOME, "Income per month", &money0(d.monthly_income()), &yearly);
                stat_tile(ui, tile, LIVING, "Living costs", &money0(d.monthly_expenses()), &format!("{} items", d.expenses.len()));
                let pay = d.total_min_payments() + d.settings.extra_payment;
                stat_tile(ui, tile, DEBT, "Debt payments", &money0(pay), "minimums + extra");
                let left = d.left_over();
                let (c, note) = if left >= 0.0 { (CALM, "breathing room") } else { (DEBT, "try a smaller extra payment") };
                stat_tile(ui, tile, c, "Left over", &money0(left), note);
            });
        }
        ui.add_space(10.0);

        let mut edit_income: Option<usize> = None;
        let mut edit_exp: Option<usize> = None;
        let mut new_editor: Option<Editor> = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let cw = (w - gap * 2.0) / 3.0;
            col(ui, Vec2::new(cw, 340.0), |ui| {
                card(ui, "Income sources", |ui| {
                    if primary_button(ui, "+ Add income", INCOME).clicked() {
                        let x = Income { id: 0, name: String::new(), amount: 0.0, frequency: Frequency::Monthly };
                        new_editor = Some(Editor::Income(None, x));
                    }
                    ui.add_space(4.0);
                    for (i, inc) in self.data.incomes.iter().enumerate() {
                        ui.horizontal(|ui| {
                            dot(ui, INCOME);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&inc.name).strong());
                                let sub = format!("{} {}", money(inc.amount), inc.frequency.label().to_lowercase());
                                ui.label(RichText::new(sub).size(12.5).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Edit").clicked() {
                                    edit_income = Some(i);
                                }
                                ui.label(RichText::new(format!("{}/mo", money0(inc.monthly()))).strong().color(INCOME));
                            });
                        });
                    }
                    if self.data.incomes.is_empty() {
                        hint_text(ui, "Add a paycheck or other income.");
                    }
                });
            });
            col(ui, Vec2::new(cw, 340.0), |ui| {
                card(ui, "Living costs (monthly)", |ui| {
                    if primary_button(ui, "+ Add a cost", LIVING).clicked() {
                        new_editor = Some(Editor::Expense(None, Expense { id: 0, name: String::new(), amount: 0.0 }));
                    }
                    ui.add_space(4.0);
                    for (i, e) in self.data.expenses.iter().enumerate() {
                        ui.horizontal(|ui| {
                            dot(ui, LIVING);
                            ui.label(RichText::new(&e.name).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Edit").clicked() {
                                    edit_exp = Some(i);
                                }
                                ui.label(RichText::new(money0(e.amount)).strong());
                            });
                        });
                    }
                    if self.data.expenses.is_empty() {
                        hint_text(ui, "Add rent, groceries, phone…");
                    }
                });
            });
            col(ui, Vec2::new(cw, 340.0), |ui| {
                card(ui, "Where each paycheck goes", |ui| {
                    let d = &self.data;
                    let parts = [
                        ("Living costs", d.monthly_expenses(), LIVING),
                        ("Minimum payments", d.total_min_payments(), DEBT),
                        ("Extra toward debt", d.settings.extra_payment, PLAN),
                        ("Left over", d.left_over().max(0.0), CALM),
                    ];
                    let total: f64 = parts.iter().map(|p| p.1).sum();
                    let slices: Vec<(f64, Color32)> = parts.iter().map(|p| (p.1, p.2)).collect();
                    ui.vertical_centered(|ui| donut(ui, 170.0, &slices, &money0(d.monthly_income()), "per month"));
                    for (n, v, c) in parts {
                        legend_row(ui, c, n, v, total);
                    }
                });
            });
        });
        if let Some(e) = new_editor {
            self.editor = Some(e);
        }
        if let Some(i) = edit_income {
            let x = self.data.incomes[i].clone();
            self.editor = Some(Editor::Income(Some(x.id), x));
        }
        if let Some(i) = edit_exp {
            let x = self.data.expenses[i].clone();
            self.editor = Some(Editor::Expense(Some(x.id), x));
        }
    }

    fn page_assets(&mut self, ui: &mut Ui) {
        section_heading(ui, "Assets", "What you own. A reminder that you have more than debt.", ASSET);
        let w = ui.available_width();
        let gap = 12.0;
        let tile = (w - gap * 2.0) / 3.0;
        {
            let d = &self.data;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_tile(ui, tile, ASSET, "Total assets", &money0(d.total_assets()), &format!("{} items", d.assets.len()));
                stat_tile(ui, tile, DEBT, "Total debt", &money0(d.total_debt()), "from your debts page");
                let nw = d.net_worth();
                stat_tile(ui, tile, if nw >= 0.0 { INCOME } else { REMIND }, "Net worth", &money0(nw), "assets minus debts");
            });
        }
        ui.add_space(10.0);

        let color_of = |k: AssetKind| palette(AssetKind::ALL.iter().position(|x| *x == k).unwrap_or(0) + 1);
        let mut edit: Option<usize> = None;
        let mut add = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let lw = (w - gap) * 0.5;
            col(ui, Vec2::new(lw, 360.0), |ui| {
                card(ui, "Your assets", |ui| {
                    if primary_button(ui, "+ Add an asset", ASSET).clicked() {
                        add = true;
                    }
                    ui.add_space(4.0);
                    let mut sorted: Vec<usize> = (0..self.data.assets.len()).collect();
                    sorted.sort_by_key(|&i| AssetKind::ALL.iter().position(|k| *k == self.data.assets[i].kind));
                    for i in sorted {
                        let a = &self.data.assets[i];
                        ui.horizontal(|ui| {
                            dot(ui, color_of(a.kind));
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&a.name).strong());
                                ui.label(RichText::new(a.kind.label()).size(12.5).color(MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Edit").clicked() {
                                    edit = Some(i);
                                }
                                ui.label(RichText::new(money0(a.value)).strong().color(ASSET));
                            });
                        });
                    }
                    if self.data.assets.is_empty() {
                        hint_text(ui, "Add savings, a car, retirement accounts…");
                    }
                });
            });
            col(ui, Vec2::new(w - gap - lw, 360.0), |ui| {
                card(ui, "Assets by type", |ui| {
                    let total = self.data.total_assets();
                    let groups: Vec<(AssetKind, f64)> = AssetKind::ALL
                        .iter()
                        .map(|k| (*k, self.data.assets.iter().filter(|a| a.kind == *k).map(|a| a.value).sum::<f64>()))
                        .filter(|g| g.1 > 0.0)
                        .collect();
                    let slices: Vec<(f64, Color32)> = groups.iter().map(|g| (g.1, color_of(g.0))).collect();
                    ui.horizontal_top(|ui| {
                        donut(ui, 190.0, &slices, &money0(total), "you own");
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            for (k, v) in &groups {
                                legend_row(ui, color_of(*k), k.label(), *v, total);
                            }
                        });
                    });
                    ui.add_space(8.0);
                    let (a, dbt) = (self.data.total_assets(), self.data.total_debt());
                    let max = a.max(dbt).max(1.0);
                    ui.label(RichText::new("Own vs. owe").strong());
                    for (label, v, c) in [("Assets", a, ASSET), ("Debts", dbt, DEBT)] {
                        ui.horizontal(|ui| {
                            ui.add_sized([60.0, 18.0], egui::Label::new(label));
                            let pw = (ui.available_width() - 90.0).max(40.0);
                            progress(ui, (v / max) as f32, c, pw);
                            ui.label(money0(v));
                        });
                    }
                });
            });
        });
        if add {
            self.editor = Some(Editor::Asset(None, Asset { id: 0, name: String::new(), kind: AssetKind::Savings, value: 0.0 }));
        }
        if let Some(i) = edit {
            let x = self.data.assets[i].clone();
            self.editor = Some(Editor::Asset(Some(x.id), x));
        }
    }

    fn page_reminders(&mut self, ui: &mut Ui, plan: &PlanResult) {
        section_heading(ui, "Reminders", "Payments from your plan, so nothing sneaks up on you.", REMIND);
        let mut send_now = false;
        card(ui, "Reminder settings", |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.data.settings.desktop_notifications, "Send desktop notifications");
                ui.add_space(16.0);
                ui.label("Remind me");
                ui.add(egui::DragValue::new(&mut self.data.settings.remind_days_before).range(0..=14).suffix(" days"));
                ui.label("before a payment is due");
                ui.add_space(16.0);
                if ui.button("Send reminders now").clicked() {
                    send_now = true;
                }
            });
            hint_text(ui, "Reminders come once a day while Steady is open, and when you start it. Amounts follow your payment plan.");
        });
        if send_now {
            let n = self.send_reminders(plan, true);
            let msg = if n == 0 { "Nothing due soon — sent an all-clear notification.".to_string() } else { format!("Sent a reminder for {n} payment(s).") };
            self.toast(msg);
        }
        ui.add_space(10.0);

        let dues = self.upcoming(plan);
        let mut clicked: Option<usize> = None;
        let mut undo: Option<usize> = None;
        card(ui, "Upcoming payments", |ui| {
            if dues.iter().all(|d| d.paid) {
                hint_text(ui, "No payments to remind you about right now.");
            }
            for (k, due) in dues.iter().enumerate() {
                if !due.paid && self.due_row(ui, due) {
                    clicked = Some(k);
                }
            }
        });
        ui.add_space(10.0);
        card(ui, "Paid recently", |ui| {
            let mut any = false;
            for (k, due) in dues.iter().enumerate() {
                if !due.paid {
                    continue;
                }
                any = true;
                ui.horizontal(|ui| {
                    badge(ui, "Paid", INCOME);
                    dot(ui, palette(due.idx));
                    ui.label(RichText::new(&self.data.debts[due.idx].name).strong());
                    ui.label(RichText::new(due.date.format("%b %-d").to_string()).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Undo").clicked() {
                            undo = Some(k);
                        }
                    });
                });
            }
            if !any {
                hint_text(ui, "When you mark a payment paid, it shows up here and comes off your balance.");
            }
        });
        if let Some(k) = clicked {
            self.mark_paid(&dues[k]);
        }
        if let Some(k) = undo {
            self.undo_paid(&dues[k]);
        }
    }
}

// ---------------------------------------------------------------- add / edit dialog
impl BudgetApp {
    fn editor_window(&mut self, ctx: &egui::Context) {
        let Some(editor) = &mut self.editor else { return };
        let existing = matches!(
            editor,
            Editor::Debt(Some(_), _) | Editor::Income(Some(_), _) | Editor::Expense(Some(_), _) | Editor::Asset(Some(_), _)
        );
        let title = match editor {
            Editor::Debt(..) => if existing { "Edit debt or bill" } else { "Add a debt or bill" },
            Editor::Income(..) => if existing { "Edit income" } else { "Add income" },
            Editor::Expense(..) => if existing { "Edit living cost" } else { "Add a living cost" },
            Editor::Asset(..) => if existing { "Edit asset" } else { "Add an asset" },
        };
        let mut action: Option<&'static str> = None;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(380.0)
            .show(ctx, |ui| {
                egui::Grid::new("editor_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| match editor {
                    Editor::Debt(_, d) => {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut d.name).hint_text("e.g. Rewards Visa").desired_width(220.0));
                        ui.end_row();
                        ui.label("Type");
                        egui::ComboBox::from_id_salt("dkind").selected_text(d.kind.label()).show_ui(ui, |ui| {
                            for k in DebtKind::ALL {
                                ui.selectable_value(&mut d.kind, k, k.label());
                            }
                        });
                        ui.end_row();
                        ui.label("Amount owed");
                        money_drag(ui, &mut d.balance);
                        ui.end_row();
                        ui.label("Interest rate (APR)");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut d.apr).speed(0.05).range(0.0..=99.0).suffix(" %").fixed_decimals(2));
                            let (b, c) = apr_band(d.apr);
                            badge(ui, b, c);
                        });
                        ui.end_row();
                        ui.label("Minimum payment");
                        money_drag(ui, &mut d.min_payment);
                        ui.end_row();
                        ui.label("Due day of month");
                        ui.add(egui::DragValue::new(&mut d.due_day).range(1..=31));
                        ui.end_row();
                        if d.balance > 0.0 && d.min_payment <= d.monthly_interest() {
                            ui.label("");
                            ui.label(RichText::new("This minimum doesn't cover the monthly interest.").color(DEBT).size(13.0));
                            ui.end_row();
                        }
                    }
                    Editor::Income(_, x) => {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut x.name).hint_text("e.g. Paycheck").desired_width(220.0));
                        ui.end_row();
                        ui.label("Amount");
                        money_drag(ui, &mut x.amount);
                        ui.end_row();
                        ui.label("How often");
                        egui::ComboBox::from_id_salt("freq").selected_text(x.frequency.label()).show_ui(ui, |ui| {
                            for f in Frequency::ALL {
                                ui.selectable_value(&mut x.frequency, f, f.label());
                            }
                        });
                        ui.end_row();
                        ui.label("Per month");
                        ui.label(RichText::new(money(x.monthly())).strong().color(INCOME));
                        ui.end_row();
                    }
                    Editor::Expense(_, x) => {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut x.name).hint_text("e.g. Rent").desired_width(220.0));
                        ui.end_row();
                        ui.label("Per month");
                        money_drag(ui, &mut x.amount);
                        ui.end_row();
                    }
                    Editor::Asset(_, x) => {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut x.name).hint_text("e.g. Savings account").desired_width(220.0));
                        ui.end_row();
                        ui.label("Type");
                        egui::ComboBox::from_id_salt("akind").selected_text(x.kind.label()).show_ui(ui, |ui| {
                            for k in AssetKind::ALL {
                                ui.selectable_value(&mut x.kind, k, k.label());
                            }
                        });
                        ui.end_row();
                        ui.label("Value");
                        money_drag(ui, &mut x.value);
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Save", PLAN).clicked() {
                        action = Some("save");
                    }
                    if ui.button("Cancel").clicked() {
                        action = Some("cancel");
                    }
                    if existing && ui.add(egui::Button::new(RichText::new("Delete").color(DEBT))).clicked() {
                        action = Some("delete");
                    }
                });
            });

        match action {
            Some("cancel") => self.editor = None,
            Some("save") => {
                if let Some(editor) = self.editor.take() {
                    let msg = self.apply_save(editor);
                    self.toast(msg);
                }
            }
            Some("delete") => {
                match self.editor.take() {
                    Some(Editor::Debt(Some(id), _)) => self.data.debts.retain(|x| x.id != id),
                    Some(Editor::Income(Some(id), _)) => self.data.incomes.retain(|x| x.id != id),
                    Some(Editor::Expense(Some(id), _)) => self.data.expenses.retain(|x| x.id != id),
                    Some(Editor::Asset(Some(id), _)) => self.data.assets.retain(|x| x.id != id),
                    _ => {}
                }
                self.toast("Removed.".into());
            }
            _ => {}
        }
    }

    fn apply_save(&mut self, editor: Editor) -> String {
        fn name_or(s: &str, fallback: &str) -> String {
            if s.trim().is_empty() { fallback.to_string() } else { s.trim().to_string() }
        }
        match editor {
            Editor::Debt(id, mut d) => {
                d.name = name_or(&d.name, "Unnamed debt");
                if let Some(id) = id {
                    if let Some(x) = self.data.debts.iter_mut().find(|x| x.id == id) {
                        *x = d;
                    }
                    "Saved.".into()
                } else {
                    d.id = self.data.new_id();
                    let name = d.name.clone();
                    self.data.debts.push(d);
                    format!("Added {name}. Naming it is the first step to beating it.")
                }
            }
            Editor::Income(id, mut x) => {
                x.name = name_or(&x.name, "Income");
                if let Some(id) = id {
                    if let Some(t) = self.data.incomes.iter_mut().find(|t| t.id == id) {
                        *t = x;
                    }
                } else {
                    x.id = self.data.new_id();
                    self.data.incomes.push(x);
                }
                "Income saved.".into()
            }
            Editor::Expense(id, mut x) => {
                x.name = name_or(&x.name, "Cost");
                if let Some(id) = id {
                    if let Some(t) = self.data.expenses.iter_mut().find(|t| t.id == id) {
                        *t = x;
                    }
                } else {
                    x.id = self.data.new_id();
                    self.data.expenses.push(x);
                }
                "Saved.".into()
            }
            Editor::Asset(id, mut x) => {
                x.name = name_or(&x.name, "Asset");
                if let Some(id) = id {
                    if let Some(t) = self.data.assets.iter_mut().find(|t| t.id == id) {
                        *t = x;
                    }
                } else {
                    x.id = self.data.new_id();
                    self.data.assets.push(x);
                }
                "Asset saved.".into()
            }
        }
    }
}

/// Total balance with the plan vs. paying only minimums.
fn balance_chart(ui: &mut Ui, id: &str, plan: &PlanResult, base: &PlanResult, start: f64, height: f32) {
    let p = plan.total_balance_series(start);
    let b = base.total_balance_series(start);
    let b = if b.len() > p.len() * 3 { b[..p.len() * 3].to_vec() } else { b };
    Plot::new(id)
        .height(height)
        .legend(Legend::default())
        .allow_scroll(false)
        .include_y(0.0)
        .y_axis_formatter(|m, _| money0(m.value))
        .x_axis_formatter(|m, _| month_label(m.value))
        .show(ui, move |pui| {
            pui.line(Line::new("Minimums only", PlotPoints::from(b)).color(Color32::from_gray(160)).style(LineStyle::dashed_loose()).width(2.0));
            pui.line(Line::new("Your plan", PlotPoints::from(p)).color(PLAN).width(3.0).fill(0.0).fill_alpha(0.15));
        });
}
