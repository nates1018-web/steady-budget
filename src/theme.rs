//! Colours, number formatting and small drawing helpers.

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, RichText, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(244, 246, 251);
pub const CARD: Color32 = Color32::WHITE;
pub const BORDER: Color32 = Color32::from_rgb(226, 230, 240);
pub const TEXT: Color32 = Color32::from_rgb(38, 44, 66);
pub const MUTED: Color32 = Color32::from_rgb(110, 118, 140);
pub const SIDEBAR: Color32 = Color32::from_rgb(33, 40, 66);

pub const DEBT: Color32 = Color32::from_rgb(230, 92, 116);
pub const INCOME: Color32 = Color32::from_rgb(38, 166, 116);
pub const ASSET: Color32 = Color32::from_rgb(64, 132, 240);
pub const PLAN: Color32 = Color32::from_rgb(128, 92, 220);
pub const REMIND: Color32 = Color32::from_rgb(236, 152, 40);
pub const LIVING: Color32 = Color32::from_rgb(120, 134, 160);
pub const CALM: Color32 = Color32::from_rgb(52, 176, 186);

/// Distinct colours for individual debts (charts and dots match).
pub const PALETTE: [Color32; 10] = [
    Color32::from_rgb(230, 92, 116),
    Color32::from_rgb(64, 132, 240),
    Color32::from_rgb(244, 160, 48),
    Color32::from_rgb(128, 92, 220),
    Color32::from_rgb(38, 166, 116),
    Color32::from_rgb(52, 176, 186),
    Color32::from_rgb(220, 110, 200),
    Color32::from_rgb(150, 120, 80),
    Color32::from_rgb(100, 110, 140),
    Color32::from_rgb(190, 200, 60),
];

pub fn palette(i: usize) -> Color32 {
    PALETTE[i % PALETTE.len()]
}

/// Interest-rate colour bands: (label, colour).
pub fn apr_band(apr: f64) -> (&'static str, Color32) {
    if apr < 7.0 {
        ("Low", Color32::from_rgb(38, 166, 116))
    } else if apr < 15.0 {
        ("Medium", Color32::from_rgb(214, 170, 30))
    } else if apr < 22.0 {
        ("High", Color32::from_rgb(240, 128, 40))
    } else {
        ("Very high", Color32::from_rgb(220, 60, 80))
    }
}

pub fn soft(c: Color32, amount: f32) -> Color32 {
    let mix = |a: u8| (a as f32 + (255.0 - a as f32) * (1.0 - amount)) as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// "$1,234.56"
pub fn money(x: f64) -> String {
    let neg = x < -0.004;
    let cents = (x.abs() * 100.0).round() as u64;
    format!("{}${}.{:02}", if neg { "-" } else { "" }, group_thousands(cents / 100), cents % 100)
}

/// "$1,235"
pub fn money0(x: f64) -> String {
    let neg = x < -0.5;
    format!("{}${}", if neg { "-" } else { "" }, group_thousands(x.abs().round() as u64))
}

pub fn apply_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = Color32::from_rgb(248, 249, 253);
    v.faint_bg_color = Color32::from_rgb(246, 247, 252);
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.selection.bg_fill = soft(PLAN, 0.35);
    v.selection.stroke = Stroke::new(1.0, PLAN);
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = Color32::from_rgb(236, 239, 247);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(236, 239, 247);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(224, 229, 244);
    v.widgets.hovered.bg_fill = Color32::from_rgb(224, 229, 244);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.window_corner_radius = CornerRadius::same(14);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(12.5, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace));
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
    });
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}

/// A white rounded card with a title.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).size(17.0).strong());
                ui.add_space(4.0);
            }
            add(ui)
        })
        .inner
}

/// A coloured pill/badge.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(soft(color, 0.18))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color.gamma_multiply(0.9)).size(13.0).strong());
        });
}

pub fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 6.0, color);
}

/// A donut chart. `slices` are (value, colour); `center` is drawn in the middle.
pub fn donut(ui: &mut egui::Ui, diameter: f32, slices: &[(f64, Color32)], center_top: &str, center_bottom: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let r_out = diameter / 2.0 - 2.0;
    let r_in = r_out * 0.62;
    let total: f64 = slices.iter().map(|s| s.0.max(0.0)).sum();
    if total <= 0.0 {
        painter.circle_stroke(c, (r_out + r_in) / 2.0, Stroke::new(r_out - r_in, BORDER));
    } else {
        let mut mesh = egui::Mesh::default();
        let mut start = -std::f32::consts::FRAC_PI_2;
        for (value, color) in slices {
            let frac = (value.max(0.0) / total) as f32;
            if frac <= 0.0 {
                continue;
            }
            let sweep = frac * std::f32::consts::TAU;
            let steps = ((sweep / 0.05).ceil() as usize).max(2);
            let gap = if slices.len() > 1 { 0.012 } else { 0.0 };
            let a0 = start + gap;
            let a1 = start + sweep - gap;
            for k in 0..steps {
                let t0 = a0 + (a1 - a0) * k as f32 / steps as f32;
                let t1 = a0 + (a1 - a0) * (k + 1) as f32 / steps as f32;
                let p = |r: f32, t: f32| Pos2::new(c.x + r * t.cos(), c.y + r * t.sin());
                let base = mesh.vertices.len() as u32;
                mesh.colored_vertex(p(r_in, t0), *color);
                mesh.colored_vertex(p(r_out, t0), *color);
                mesh.colored_vertex(p(r_out, t1), *color);
                mesh.colored_vertex(p(r_in, t1), *color);
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base, base + 2, base + 3);
            }
            start += sweep;
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    painter.text(
        c - Vec2::new(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        center_top,
        egui::FontId::proportional(18.0),
        TEXT,
    );
    painter.text(
        c + Vec2::new(0.0, 12.0),
        egui::Align2::CENTER_CENTER,
        center_bottom,
        egui::FontId::proportional(12.5),
        MUTED,
    );
}

/// Legend row: colour square, name, amount, percent.
pub fn legend_row(ui: &mut egui::Ui, color: Color32, name: &str, value: f64, total: f64) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(3), color);
        ui.label(name);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let pct = if total > 0.0 { value / total * 100.0 } else { 0.0 };
            ui.label(RichText::new(format!("{pct:.0}%")).color(MUTED).size(13.0));
            ui.label(RichText::new(money0(value)).strong());
        });
    });
}

/// A thin progress bar.
pub fn progress(ui: &mut egui::Ui, frac: f32, color: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 8.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(4), soft(color, 0.15));
    let mut r = rect;
    r.set_width(rect.width() * frac.clamp(0.0, 1.0));
    ui.painter().rect_filled(r, CornerRadius::same(4), color);
}
