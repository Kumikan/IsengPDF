#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod desktop;
mod gui;
mod office;
mod pdf;
mod state;
mod theme;
mod utils;

use app::IsengPdfApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon = image::load_from_memory(include_bytes!("../assets/IsengPDF.png"))
        .expect("IsengPDF.png")
        .thumbnail(128, 128)
        .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.as_raw().clone(),
            })
            .with_title("Iseng PDF")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Iseng PDF",
        options,
        Box::new(move |cc| Ok(Box::new(IsengPdfApp::new(cc, &icon)))),
    )
}
