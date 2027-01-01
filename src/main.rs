#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod history;
mod ui;

const LOGO: &[u8] = include_bytes!("../assets/blendrift.png");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let icon = eframe::icon_data::from_png_bytes(LOGO)?;
    let logo = eframe::egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_min_inner_size([1100., 700.])
            .with_inner_size([1180., 760.]),
        ..Default::default()
    };
    eframe::run_native(
        "Blendrift",
        options,
        Box::new(|cc| {
            ui::configure(&cc.egui_ctx);
            let logo = cc
                .egui_ctx
                .load_texture("Blendrift", logo, Default::default());
            Ok(Box::new(app::App {
                lang: app::App::preferred_language(),
                logo: Some(logo),
                ..Default::default()
            }))
        }),
    )?;
    Ok(())
}

#[test]
fn logo_windows_sesuai_sidebar() -> Result<(), Box<dyn std::error::Error>> {
    let icon = eframe::icon_data::from_png_bytes(LOGO)?;
    assert_eq!((icon.width, icon.height), (256, 256));
    assert!(include_bytes!("../assets/blendrift.ico").ends_with(LOGO));
    Ok(())
}
