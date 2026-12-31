use super::*;
use blendrift::io::FIELDS;
use egui_extras::{Column, TableBuilder};
use rfd::FileDialog;
use std::{fs::File, io::Write};

fn template(app: &mut App) {
    if let Some(path) = FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("template-stockpile.csv")
        .save_file()
    {
        app.notice = Some(
            match File::create_new(&path).and_then(|mut f| writeln!(f, "{}", FIELDS.join(","))) {
                Ok(()) => format!("✓  Template disimpan di {}", path.display()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    "⚠  Nama file sudah dipakai. Pilih nama baru agar file lama tetap aman.".into()
                }
                Err(e) => format!("⚠  Gagal menyimpan template: {e}"),
            },
        );
    }
}

fn actions(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        if ui.add(primary("↑   Impor file")).clicked()
            && let Some(path) = FileDialog::new()
                .add_filter("Stockpile", &["csv", "xlsx"])
                .pick_file()
        {
            app.load(&path);
        }
        if ui.button("↓   Unduh template").clicked() {
            template(app);
        }
    });
}

fn landscape(ui: &Ui, r: Rect) {
    let p = ui.painter().with_clip_rect(r);
    let pt = |x: f32, y: f32| pos2(r.right() + x, r.bottom() + y);
    p.circle_filled(pt(-116., -158.), 45., Color32::from_rgb(238, 174, 113));
    for (path, color) in [
        (
            &[
                (-410., 0.),
                (-310., -60.),
                (-280., -60.),
                (-205., -143.),
                (-115., -73.),
                (-20., -150.),
                (0., -150.),
            ][..],
            Color32::from_rgb(226, 191, 160),
        ),
        (
            &[
                (-355., 0.),
                (-280., -45.),
                (-210., -45.),
                (-187., -70.),
                (-132., -70.),
                (-110., -96.),
                (-58., -96.),
                (-33., -127.),
                (0., -127.),
            ],
            COPPER,
        ),
        (
            &[
                (-290., 0.),
                (-260., -20.),
                (-162., -20.),
                (-145., -43.),
                (-86., -43.),
                (-65., -70.),
                (0., -70.),
            ],
            Color32::from_rgb(115, 66, 43),
        ),
    ] {
        for pair in path.windows(2) {
            let [(x, y), (a, b)] = [pair[0], pair[1]];
            p.add(Shape::convex_polygon(
                vec![pt(x, y), pt(a, b), pt(a, 0.), pt(x, 0.)],
                color,
                Stroke::NONE,
            ));
        }
    }
    for x in [-218., -182.] {
        p.circle_filled(pt(x, -54.), 9., INK);
        p.circle_filled(pt(x, -54.), 4., Color32::LIGHT_GRAY);
    }
    p.rect_filled(Rect::from_min_max(pt(-230., -76.), pt(-190., -60.)), 2, INK);
    p.rect_filled(Rect::from_min_max(pt(-188., -80.), pt(-171., -60.)), 2, INK);
    p.rect_filled(
        Rect::from_min_max(pt(-185., -77.), pt(-174., -69.)),
        1,
        PALE,
    );
}

pub fn show(ui: &mut Ui, app: &mut App) {
    title(
        ui,
        "Data stockpile",
        "Langkah 1 dari 3   /   Periksa stok dan kadar bahan sebelum menentukan target.",
    );
    if app.piles.is_empty() {
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(235.);
            let r = ui.max_rect();
            landscape(ui, Rect::from_min_size(r.min, vec2(r.width(), 235.)));
            ui.add_space(26.);
            ui.label(RichText::new("Mulai dari data lab").size(23.).strong());
            ui.label("Pilih file CSV atau XLSX berisi data stockpile.");
            ui.label("Gunakan template jika belum punya file.");
            ui.add_space(14.);
            actions(ui, app);
        });
        ui.add_space(10.);
        ui.label(RichText::new("Format data").size(18.).strong());
        ui.label("Satu baris per stockpile. Gunakan ID unik dan titik untuk desimal.");
        ui.label("Tonase dalam ton basah. Kadar air dan oksida dalam persen.");
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for name in FIELDS {
                ui.monospace(name);
            }
        });
    } else {
        actions(ui, app);
        if !app.piles.is_empty() {
            let total: f64 = app.piles.iter().map(|p| p.tonase_basah_t).sum();
            ui.label(format!(
                "{}   /   {} stockpile   /   {total:.2} t basah",
                app.filename,
                app.piles.len()
            ));
            card(ui).show(ui, |ui| {
                TableBuilder::new(ui)
                    .striped(true)
                    .max_scroll_height(340.)
                    .cell_layout(Layout::left_to_right(Align::Center))
                    .column(Column::initial(74.).clip(true))
                    .column(Column::remainder().clip(true))
                    .columns(Column::exact(92.), 5)
                    .header(32., |mut row| {
                        for label in [
                            "ID",
                            "Nama",
                            "Basah (t)",
                            "Air %",
                            "Al₂O₃ %",
                            "R-SiO₂ %",
                            "Fe₂O₃ %",
                        ] {
                            row.col(|ui| {
                                ui.strong(label);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(30., app.piles.len(), |mut row| {
                            let p = &app.piles[row.index()];
                            for text in [&p.id, &p.nama] {
                                row.col(|ui| {
                                    ui.label(text).on_hover_text(text);
                                });
                            }
                            for v in [
                                p.tonase_basah_t,
                                p.kadar_air_pct,
                                p.al2o3_pct,
                                p.rsio2_pct,
                                p.fe2o3_pct,
                            ] {
                                row.col(|ui| {
                                    ui.label(format!("{v:.2}"));
                                });
                            }
                        })
                    });
            });
        }
    }
    if let Some(msg) = &app.notice {
        ui.label(msg);
    }
    ui.add_space(12.);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(!app.piles.is_empty(), primary("Lanjut ke target   →"))
                .clicked()
            {
                app.page = Page::Target;
            }
        })
    });
}
