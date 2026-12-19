#![allow(dead_code)]

mod api;
mod app;
mod download;
mod icons;
mod model;
mod store;
mod theme;
mod ui;
mod widgets;

use eframe::egui;

fn window_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
        Ok(decoded) => {
            let rgba = decoded.to_rgba8();
            egui::IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }
        }
        Err(_) => egui::IconData::default(),
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(window_icon())
            .with_title("Bluesky Saver")
            .with_app_id("bluesky-saver")
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([880.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Bluesky Saver",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
