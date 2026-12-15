#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod orientation;
mod script;
mod scroller;
#[cfg(test)]
mod ui_tests;

use eframe::egui;

fn main() -> eframe::Result {
    // Optional: `teleprompter my-script.txt`
    let file = std::env::args_os().nth(1).map(Into::into);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([480.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Teleprompter",
        options,
        Box::new(|cc| Ok(Box::new(app::TeleprompterApp::new(cc, file)))),
    )
}
