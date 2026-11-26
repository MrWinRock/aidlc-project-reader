#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod navigation;
mod overview;
mod theme;
mod workflow_view;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result {
    let folders = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("aidlc-project-reader")
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([680.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AI-DLC Project Reader",
        options,
        Box::new(|context| Ok(Box::new(app::ReaderApp::new(context, folders)))),
    )
}
