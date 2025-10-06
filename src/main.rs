use eframe::NativeOptions;
use egui::ViewportBuilder;

use crate::gui::MainApp;

mod gui;
mod job;
mod parameter;

fn main() {
    env_logger::init();
    let _ = eframe::run_native(
        build_info::format!("verzip-{}",$.crate_info.version),
        NativeOptions {
            viewport: ViewportBuilder::default().with_drag_and_drop(true),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(MainApp::new(cc)))),
    );
}
