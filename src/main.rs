#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod library;
mod media_controls;
mod models;
mod queue;
mod storage;
mod ui;

use eframe::egui;
use ui::MusicPlayerApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pulso — Reproductor de Música")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([840.0, 560.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "Pulso",
        options,
        Box::new(|cc| Ok(Box::new(MusicPlayerApp::new(cc)))),
    )
}
