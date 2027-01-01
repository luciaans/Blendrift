use blendrift::Language;
pub mod data;
pub mod result;
pub mod target;

use crate::app::{App, Page};
use eframe::egui::*;

const COPPER: Color32 = Color32::from_rgb(184, 103, 46);
const INK: Color32 = Color32::from_rgb(22, 39, 41);
const PALE: Color32 = Color32::from_rgb(246, 246, 242);
const PEACH: Color32 = Color32::from_rgb(255, 179, 116);

fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name("heading".into())))
}

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let windows =
        std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    for (family, file) in [
        (FontFamily::Proportional, "segoeui.ttf"),
        (FontFamily::Name("heading".into()), "seguisb.ttf"),
    ] {
        let mut list = fallback.clone();
        for name in [file, "segmdl2.ttf"] {
            if let Ok(bytes) = std::fs::read(windows.join(name)) {
                let mut data = FontData::from_owned(bytes);
                if name == file {
                    // Sejajarkan huruf Segoe UI dengan garis tengah ikon Windows.
                    data = data.tweak(FontTweak {
                        y_offset_factor: -0.13,
                        ..Default::default()
                    });
                }
                fonts.font_data.insert(name.into(), data.into());
                list.insert(0, name.into());
            }
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |s| {
            let dark = theme == Theme::Dark;
            s.spacing.item_spacing = vec2(12., 9.);
            s.spacing.button_padding = vec2(16., 9.);
            s.spacing.interact_size.y = 32.;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles.insert(
                TextStyle::Button,
                FontId::new(15., FontFamily::Name("heading".into())),
            );
            let v = &mut s.visuals;
            v.panel_fill = if dark {
                Color32::from_rgb(16, 28, 30)
            } else {
                PALE
            };
            v.window_fill = if dark {
                Color32::from_rgb(29, 45, 47)
            } else {
                Color32::WHITE
            };
            v.extreme_bg_color = if dark {
                INK
            } else {
                Color32::from_rgb(249, 250, 249)
            };
            v.faint_bg_color = if dark {
                Color32::from_white_alpha(10)
            } else {
                Color32::from_black_alpha(8)
            };
            v.override_text_color = Some(if dark { PALE } else { INK });
            v.weak_text_color = Some(if dark {
                Color32::from_rgb(183, 200, 200)
            } else {
                Color32::from_rgb(81, 100, 101)
            });
            v.selection.bg_fill = if dark {
                Color32::from_rgb(108, 62, 34)
            } else {
                Color32::from_rgb(250, 225, 204)
            };
            v.selection.stroke = Stroke::new(1., COPPER);
            let edge = if dark {
                Color32::from_rgb(61, 81, 82)
            } else {
                Color32::from_rgb(213, 221, 218)
            };
            v.widgets.noninteractive.bg_stroke = Stroke::new(1., edge);
            for (w, fill, line) in [
                (&mut v.widgets.inactive, v.window_fill, edge),
                (&mut v.widgets.hovered, v.extreme_bg_color, COPPER),
                (&mut v.widgets.active, v.selection.bg_fill, COPPER),
            ] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.bg_stroke = Stroke::new(1., line);
                w.corner_radius = 6.into();
                w.expansion = 0.;
            }
        });
    }
}

fn card(ui: &Ui) -> Frame {
    Frame::new()
        .corner_radius(10)
        .inner_margin(20)
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
}

fn primary_style(ui: &mut Ui) {
    let v = ui.visuals_mut();
    for (w, fill) in [
        (&mut v.widgets.inactive, Color32::from_rgb(163, 76, 24)),
        (&mut v.widgets.hovered, Color32::from_rgb(186, 88, 27)),
        (&mut v.widgets.active, Color32::from_rgb(128, 57, 17)),
    ] {
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
    }
}

fn file_button(ui: &mut Ui, title: &str, upload: bool, filled: bool) -> Response {
    ui.scope(|ui| {
        if filled {
            primary_style(ui);
        }
        let color = if filled {
            Color32::WHITE
        } else {
            ui.visuals().text_color()
        };
        let id = IdSalt::new("transfer");
        let button = Button::new((
            Atom::custom(id, Vec2::splat(18.)),
            bold(title, 15.).color(color),
        ))
        .gap(9.)
        .min_size(vec2(0., 40.))
        .atom_ui(ui);
        if let Some(rect) = button.rect(id) {
            let at = |x, y| rect.center() + vec2(x, y);
            let stroke = Stroke::new(1.6, color);
            let dir = if upload { -1. } else { 1. };
            let tip = if upload { -7. } else { 3. };
            let wing = tip - dir * 4.5;
            ui.painter().line_segment([at(0., -7.), at(0., 3.)], stroke);
            ui.painter().add(Shape::line(
                vec![at(-4.5, wing), at(0., tip), at(4.5, wing)],
                stroke,
            ));
            ui.painter().add(Shape::line(
                vec![at(-7., 3.5), at(-7., 7.), at(7., 7.), at(7., 3.5)],
                stroke,
            ));
        }
        button.response
    })
    .inner
}

fn primary(ui: &mut Ui, title: &str) -> Response {
    ui.scope(|ui| {
        primary_style(ui);
        ui.add(Button::new(bold(title, 15.).color(Color32::WHITE)).min_size(vec2(128., 40.)))
    })
    .inner
}

fn title(ui: &mut Ui, title: &str, description: &str) {
    ui.label(bold(title, 30.));
    ui.label(RichText::new(description).weak());
    ui.add_space(14.);
}

fn sidebar(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    ui.visuals_mut().override_text_color = Some(PALE);
    ui.add_space(10.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.;
        if let Some(logo) = &app.logo {
            ui.image((logo.id(), vec2(48., 48.)));
        }
        ui.label(bold("Blendrift", 25.).color(PALE));
    });
    ui.add_space(44.);
    ui.label(
        bold(lang.pick("  PERENCANAAN", "  PLANNING"), 11.)
            .extra_letter_spacing(1.3)
            .color(Color32::from_rgb(160, 181, 181)),
    );
    ui.add_space(2.);
    let v = ui.visuals_mut();
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(21);
    v.widgets.active.weak_bg_fill = Color32::from_white_alpha(36);
    for (page, icon, label, enabled) in [
        (Page::Data, "\u{e80a}", "Data", true),
        (Page::Target, "\u{e9d2}", "Target", !app.piles.is_empty()),
        (
            Page::Result,
            "\u{e9d9}",
            lang.pick("Hasil", "Results"),
            app.output.is_some(),
        ),
    ] {
        let active = app.page == page || (page == Page::Result && app.page == Page::Compare);
        let color = if active { PEACH } else { PALE };
        let mut button = Button::new((
            RichText::new(icon).size(16.).color(color),
            bold(label, 16.).color(color),
            Atom::grow(),
        ))
        .gap(13.)
        .stroke(Stroke::NONE)
        .min_size(vec2(ui.available_width(), 46.));
        if active {
            button = button.fill(Color32::from_rgb(46, 65, 65));
        }
        let response = ui.add_enabled(enabled, button);
        if active {
            ui.painter().rect_filled(
                Rect::from_center_size(response.rect.left_center() + vec2(2., 0.), vec2(3., 24.)),
                2,
                PEACH,
            );
        }
        if response.clicked() {
            app.page = page;
        }
    }
    ui.add_space(18.);
    ui.label(
        bold(lang.pick("  PROYEK", "  PROJECT"), 11.)
            .extra_letter_spacing(1.3)
            .color(Color32::from_rgb(160, 181, 181)),
    );
    let width = ui.available_width();
    let project_button = |icon: &str, label: &str| {
        Button::new((
            RichText::new(icon.to_owned()).size(16.).color(PALE),
            bold(label, 15.).color(PALE),
            Atom::grow(),
        ))
        .gap(13.)
        .stroke(Stroke::NONE)
        .min_size(vec2(width, 40.))
    };
    if ui
        .add(project_button(
            "\u{e8e5}",
            lang.pick("Buka proyek", "Open project"),
        ))
        .clicked()
        && let Some(path) = rfd::FileDialog::new()
            .add_filter("Blendrift", &["blendrift"])
            .pick_file()
        && app.confirm_discard()
    {
        app.project_notice = Some(match app.open_project(&path) {
            Ok(()) => lang
                .pick(
                    "✓  Proyek dibuka. Periksa target dan hitung ulang campuran.",
                    "✓  Project opened. Review the target and recalculate the blend.",
                )
                .into(),
            Err(e) => format!("⚠  {e}"),
        });
    }
    if ui
        .add_enabled(
            !app.piles.is_empty(),
            project_button("\u{e74e}", lang.pick("Simpan proyek", "Save project")),
        )
        .clicked()
        && let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Blendrift", &["blendrift"])
            .set_file_name(lang.pick("Campuran.blendrift", "Blend.blendrift"))
            .save_file()
    {
        if path.extension().is_none() {
            path.set_extension("blendrift");
        }
        app.project_notice = Some(match app.save_project(&path) {
            Ok(()) => format!(
                "✓  {} {}",
                lang.pick("Proyek disimpan di", "Project saved to"),
                path.display()
            ),
            Err(e) => format!("⚠  {e}"),
        });
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.label(
            RichText::new(concat!("   Blendrift    v", env!("CARGO_PKG_VERSION")))
                .small()
                .color(Color32::LIGHT_GRAY),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.label(bold(lang.pick("Bahasa", "Language"), 14.).color(PALE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (choice, code, hint) in [
                    (Language::En, "EN", "English"),
                    (Language::Id, "ID", "Bahasa Indonesia"),
                ] {
                    let active = lang == choice;
                    let button =
                        Button::new(bold(code, 14.).color(if active { INK } else { PALE }))
                            .fill(if active { PEACH } else { Color32::TRANSPARENT })
                            .stroke(Stroke::new(1., Color32::from_white_alpha(45)))
                            .min_size(vec2(43., 32.));
                    ui.spacing_mut().button_padding = vec2(8., 5.);
                    if ui.add(button).on_hover_text(hint).clicked() && !active {
                        app.change_language(choice);
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
        let dark = ui.visuals().dark_mode;
        let text = if dark {
            lang.pick("\u{e706}   Tema terang", "\u{e706}   Light mode")
        } else {
            lang.pick("\u{e708}   Tema gelap", "\u{e708}   Dark mode")
        };
        if ui
            .add(
                Button::new(text)
                    .stroke(Stroke::new(1., Color32::from_white_alpha(45)))
                    .min_size(vec2(ui.available_width(), 40.)),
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
        .frame(Frame::new().fill(INK).inner_margin(16))
        .show(ui, |ui| sidebar(ui, app));
    CentralPanel::default()
        .frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(32))
        .show(ui, |ui| {
            if let Some(msg) = &app.project_notice {
                ui.label(msg);
            }
            ScrollArea::vertical()
                .id_salt(app.page as u8)
                .auto_shrink([false, true])
                .show(ui, |ui| match app.page {
                    Page::Data => data::show(ui, app),
                    Page::Target => target::show(ui, app),
                    Page::Result | Page::Compare => result::show(ui, app),
                });
        });
}
