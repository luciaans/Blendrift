#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_min_inner_size([1100., 700.])
            .with_inner_size([1180., 760.]),
        ..Default::default()
    };
    eframe::run_native(
        "Blendrift",
        options,
        Box::new(|cc| {
            ui::configure(&cc.egui_ctx);
            Ok(Box::new(app::App::default()))
        }),
    )
}
