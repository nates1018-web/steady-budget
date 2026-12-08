#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod notify;
mod plan;
mod theme;

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    real_main()
}

#[inline(never)]
fn real_main() -> eframe::Result<()> {
    let mut screenshot: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            screenshot = args.next().map(PathBuf::from);
        } else if let Some(p) = a.strip_prefix("--screenshot=") {
            screenshot = Some(PathBuf::from(p));
        }
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Steady — Debt & Budget Planner")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([960.0, 640.0]);

    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(eframe::egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };

    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Steady Budget",
        options,
        Box::new(move |cc| Ok(Box::new(app::BudgetApp::new(cc, screenshot)))),
    )
}
