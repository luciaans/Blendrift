mod data;
pub mod result;
pub mod target;

use crate::app::{App, Page};
use eframe::egui::*;

const COPPER: Color32 = Color32::from_rgb(184, 103, 46);
const INK: Color32 = Color32::from_rgb(31, 36, 38);
const PALE: Color32 = Color32::from_rgb(247, 246, 242);

pub fn configure(ctx: &Context) {
    ctx.set_theme(Theme::Light);
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = vec2(12., 10.);
            s.spacing.button_padding = vec2(16., 10.);
            s.spacing.interact_size.y = 32.;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(15.));
            s.visuals.selection.bg_fill = COPPER;
            s.visuals.selection.stroke = Stroke::new(1., Color32::WHITE);
            s.visuals.panel_fill = if theme == Theme::Light { PALE } else { INK };
            s.visuals.override_text_color = Some(if theme == Theme::Light { INK } else { PALE });
            s.visuals.weak_text_color = Some(Color32::from_gray(if theme == Theme::Light {
                95
            } else {
                195
            }));
        });
    }
}

fn card(ui: &Ui) -> Frame {
    Frame::new()
        .corner_radius(12)
        .inner_margin(22)
        .fill(if ui.visuals().dark_mode {
            Color32::from_gray(46)
        } else {
            Color32::WHITE
        })
        .stroke(Stroke::new(1., ui.visuals().faint_bg_color))
}

fn primary(title: &str) -> Button<'_> {
    Button::new(RichText::new(title).strong().color(Color32::WHITE))
        .fill(COPPER)
        .corner_radius(7)
        .min_size(vec2(140., 40.))
}

fn title(ui: &mut Ui, title: &str, description: &str) {
    ui.label(RichText::new(title).size(30.).strong());
    ui.label(RichText::new(description).weak());
    ui.add_space(12.);
}

fn sidebar(ui: &mut Ui, app: &mut App) {
    ui.visuals_mut().override_text_color = Some(Color32::WHITE);
    ui.add_space(10.);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32., 34.), Sense::hover());
        for i in 0..3 {
            let y = r.top() + 6. + i as f32 * 9.;
            let x = r.left();
            ui.painter().add(Shape::convex_polygon(
                vec![
                    pos2(x, y),
                    pos2(x + 16., y - 6.),
                    pos2(x + 32., y),
                    pos2(x + 16., y + 6.),
                ],
                [
                    Color32::from_rgb(241, 178, 126),
                    COPPER,
                    Color32::from_rgb(135, 74, 39),
                ][i],
                Stroke::NONE,
            ));
        }
        ui.label(RichText::new("Blendrift").size(24.).color(Color32::WHITE));
    });
    ui.add_space(44.);
    ui.label(
        RichText::new("   PERENCANAAN")
            .size(11.)
            .color(Color32::LIGHT_GRAY),
    );
    for (page, label, enabled) in [
        (Page::Data, "  1     Data", true),
        (Page::Target, "  2     Target", !app.piles.is_empty()),
        (Page::Result, "  3     Hasil", app.output.is_some()),
    ] {
        let active = app.page == page;
        let button = Button::new(RichText::new(label).size(16.).color(Color32::WHITE))
            .fill(if active { COPPER } else { Color32::TRANSPARENT })
            .stroke(Stroke::NONE)
            .corner_radius(8)
            .min_size(vec2(ui.available_width(), 46.))
            .right_text("");
        if ui.add_enabled(enabled, button).clicked() {
            app.page = page;
        }
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.label(
            RichText::new(concat!("Blendrift   /   v", env!("CARGO_PKG_VERSION")))
                .small()
                .color(Color32::LIGHT_GRAY),
        );
        let dark = ui.visuals().dark_mode;
        if ui
            .add(
                Button::new(if dark { "Tema terang" } else { "Tema gelap" })
                    .fill(Color32::from_gray(57))
                    .stroke(Stroke::NONE),
            )
            .clicked()
        {
            ui.ctx()
                .set_theme(if dark { Theme::Light } else { Theme::Dark });
        }
    });
}

pub fn draw(ui: &mut Ui, app: &mut App) {
    Panel::left("menu")
        .exact_size(218.)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(Color32::from_rgb(28, 33, 35))
                .inner_margin(20),
        )
        .show(ui, |ui| sidebar(ui, app));
    CentralPanel::default()
        .frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(32))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(app.page as u8)
                .auto_shrink([false, true])
                .show(ui, |ui| match app.page {
                    Page::Data => data::show(ui, app),
                    Page::Target => target::show(ui, app),
                    Page::Result => result::show(ui, app),
                });
        });
}
