#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod hotkey;
mod models;
mod store;
mod ui;
mod wheel;

use app::SoundboardApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let root_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../soundboard_icon.png"))
        .ok();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ajaira FM")
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([820.0, 520.0]);
    if let Some(icon_data) = icon {
        viewport = viewport.with_icon(icon_data);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Ajaira FM",
        native_options,
        Box::new(move |cc| Ok(Box::new(SoundboardApp::new(cc, root_dir)))),
    )
}
