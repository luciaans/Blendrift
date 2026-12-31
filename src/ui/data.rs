use super::*;
use blendrift::{domain::Stockpile, io::FIELDS};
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
        if file_button(ui, "Impor file", true, true).clicked()
            && let Some(path) = FileDialog::new()
                .add_filter("Stockpile", &["csv", "xlsx"])
                .pick_file()
        {
            app.load(&path);
        }
        if file_button(ui, "Unduh template", false, false).clicked() {
            template(app);
        }
    });
}

// Sketsa kontur ilustratif untuk dua stockpile pada contoh file.
fn stockpile_sketch(ui: &Ui, rect: Rect) {
    let painter = ui.painter_at(rect);
    let scale = (rect.width() / 440.).min(rect.height() / 234.);
    let point = |x, y| rect.center() + vec2(x, y) * scale;
    let paper = ui.visuals().window_fill;
    let line = ui.visuals().weak_text_color();
    let accent = if ui.visuals().dark_mode {
        PEACH
    } else {
        COPPER
    };
    // Bidang survei isometrik dengan garis utama setiap empat petak.
    let grid = |u: f32, v: f32| point(13. * (u - v), 22. + 5. * (u + v));
    let front = grid(8., 8.);
    for side in [-1., 1.] {
        let edge = point(side * 208., 22.);
        let depth = vec2(0., 6. * scale);
        painter.add(Shape::convex_polygon(
            vec![edge, front, front + depth, edge + depth],
            paper.blend(line.gamma_multiply(if side > 0. { 0.21 } else { 0.10 })),
            Stroke::new(0.8, line.gamma_multiply(0.45)),
        ));
    }
    for i in -8..=8 {
        let stroke = if i % 4 == 0 {
            Stroke::new(0.9, line.gamma_multiply(0.44))
        } else {
            Stroke::new(0.6, line.gamma_multiply(0.23))
        };
        let k = i as f32;
        painter.line_segment([grid(k, -8.), grid(k, 8.)], stroke);
        painter.line_segment([grid(-8., k), grid(8., k)], stroke);
        let tick = vec2(0., scale * if i % 4 == 0 { 6. } else { 2.5 });
        for edge in [grid(k, 8.), grid(8., k)] {
            painter.line_segment(
                [edge, edge + tick],
                Stroke::new(0.9, line.gamma_multiply(0.6)),
            );
        }
    }

    for (label, x, y, radius, height, color, side) in [
        ("B", 67., 18., 84., 60., line, 1.),
        ("A", -56., 26., 94., 86., accent, -1.),
    ] {
        let levels = (height / 5.) as usize;
        let top = point(x + side * 12., y - height);
        for level in 0..=levels {
            let t = level as f32 / levels as f32;
            let center = point(x + side * 12. * t, y - height * t);
            let mut ring = Vec::with_capacity(72);
            let mut mesh = Mesh::default();
            mesh.colored_vertex(center, paper.blend(color.gamma_multiply(0.08)));
            for i in 0..72 {
                let a = i as f32 * std::f32::consts::TAU / 72.;
                let ridge = (3. * a + side * 1.3 + t).sin();
                let r =
                    radius * (1. - 0.82 * t) * (1. + 0.085 * ridge + 0.045 * (5. * a - t).cos());
                let p = center + vec2(r * a.cos(), r * 0.34 * a.sin()) * scale;
                ring.push(p);
                let shade = (0.27 + 0.19 * a.cos() + 0.065 * ridge - 0.09 * t).max(0.04);
                mesh.colored_vertex(p, paper.blend(color.gamma_multiply(shade)));
                mesh.add_triangle(0, i + 1, (i + 1) % 72 + 1);
            }
            if level == 0 {
                let shadow = ring.iter().map(|p| *p + vec2(7., 4.) * scale).collect();
                painter.add(Shape::convex_polygon(
                    shadow,
                    line.gamma_multiply(0.14),
                    Stroke::NONE,
                ));
            }
            painter.add(Shape::mesh(mesh));
            let major = level % 4 == 0 || level == levels;
            let stroke = if major {
                Stroke::new(1.3, color)
            } else {
                Stroke::new(0.85, color.gamma_multiply(0.78))
            };
            painter.add(Shape::closed_line(ring, stroke));
        }
        let bend = point(x + side * 44., -86.);
        let tag = bend + vec2(side * 34., 0.) * scale;
        painter.add(Shape::line(vec![top, bend, tag], Stroke::new(1., color)));
        painter.circle(top, 5. * scale, paper, Stroke::new(1., color));
        painter.circle_filled(top, 2.4 * scale, color);
        painter.circle_filled(tag, 12. * scale, color);
        let glyph = painter.layout_no_wrap(
            label.into(),
            FontId::new(14. * scale, FontFamily::Name("heading".into())),
            paper,
        );
        painter.galley(tag - glyph.mesh_bounds.center().to_vec2(), glyph, paper);
    }
}

fn empty(ui: &mut Ui, app: &mut App) {
    let width = ui.available_width();
    let h = (width * 0.28).clamp(228., 300.);
    card(ui).inner_margin(0).show(ui, |ui| {
        ui.set_width(width - 2.);
        ui.set_min_height(h);
        let rect = ui.min_rect();
        let split = rect.left() + rect.width() * 0.48;
        let image = Rect::from_min_max(pos2(split, rect.top()), rect.max);
        stockpile_sketch(ui, image);
        let content = Rect::from_min_max(
            rect.min + vec2(24., (h - 124.) / 2.),
            image.left_bottom() - vec2(12., 0.),
        );
        ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
            ui.label(bold("Impor data laboratorium", 21.));
            ui.label(
                "Pilih file CSV atau Excel (.xlsx) berisi tonase, kadar air, dan kadar oksida.",
            );
            ui.add_space(12.);
            actions(ui, app);
        });
    });
    ui.add_space(17.);
    ui.label(bold("Contoh format file", 18.));
    ui.label(
        RichText::new("Gunakan ID unik untuk setiap stockpile dan titik sebagai tanda desimal.")
            .weak(),
    );
    ui.add_space(4.);
    static EXAMPLE: std::sync::LazyLock<Vec<Stockpile>> = std::sync::LazyLock::new(|| {
        let file = include_bytes!("../../contoh/stockpile.csv");
        csv::Reader::from_reader(file.as_slice())
            .deserialize()
            .take(2)
            .flatten()
            .collect()
    });
    stockpile_table(ui, &EXAMPLE, true);
}

fn stockpile_table(ui: &mut Ui, piles: &[Stockpile], example: bool) {
    let bg = if ui.visuals().dark_mode {
        Color32::from_rgb(42, 65, 67)
    } else {
        Color32::from_rgb(229, 237, 235)
    };
    card(ui)
        .inner_margin(Margin::symmetric(14, 6))
        .show(ui, |ui| {
            let header_h = if example { 56. } else { 36. };
            let pos = ui.next_widget_position();
            ui.painter().rect_filled(
                Rect::from_min_size(
                    pos - vec2(14., 6.),
                    vec2(ui.available_width() + 28., header_h + 10.),
                ),
                CornerRadius {
                    nw: 10,
                    ne: 10,
                    ..Default::default()
                },
                bg,
            );
            ui.spacing_mut().item_spacing = vec2(10., 6.);
            let width = (ui.available_width() - 60.) / 9.;
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .vscroll(!example)
                .max_scroll_height(340.)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(width * 0.76).clip(true))
                .column(Column::remainder().clip(true));
            for factor in [1.56, 1.39, 1.12, 1.12, 1.12] {
                table = table.column(Column::exact(width * factor).clip(true));
            }
            let table = table.header(header_h, |mut row| {
                for (i, title) in [
                    "ID",
                    "Stockpile",
                    "Tonase basah (t)",
                    "Kadar air (%)",
                    "Al₂O₃ (%)",
                    "R-SiO₂ (%)",
                    "Fe₂O₃ (%)",
                ]
                .iter()
                .enumerate()
                {
                    row.col(|ui| {
                        ui.vertical_centered(|ui| {
                            let align = if i >= 2 { Align::Max } else { Align::Min };
                            ui.with_layout(Layout::top_down(align), |ui| {
                                ui.spacing_mut().item_spacing.y = 3.;
                                ui.add_space(if example { 7. } else { 6. });
                                ui.label(bold(*title, 14.));
                                if example {
                                    ui.label(RichText::new(FIELDS[i]).size(12.).weak());
                                }
                            });
                        });
                    });
                }
            });
            table.body(|body| {
                body.rows(36., piles.len(), |mut row| {
                    let p = &piles[row.index()];
                    row.col(|ui| {
                        ui.label(bold(&p.id, 14.)).on_hover_text(&p.id);
                    });
                    row.col(|ui| {
                        ui.label(&p.nama).on_hover_text(&p.nama);
                    });
                    for value in [
                        p.tonase_basah_t,
                        p.kadar_air_pct,
                        p.al2o3_pct,
                        p.rsio2_pct,
                        p.fe2o3_pct,
                    ] {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(format!("{value:.2}"))
                                    .on_hover_text(value.to_string());
                            });
                        });
                    }
                });
            });
        });
}

pub fn show(ui: &mut Ui, app: &mut App) {
    title(
        ui,
        "Data stockpile",
        "Periksa stok dan kadar bahan sebelum menentukan target campuran.",
    );
    if app.piles.is_empty() {
        empty(ui, app);
    } else {
        actions(ui, app);
        if !app.piles.is_empty() {
            let total: f64 = app.piles.iter().map(|p| p.tonase_basah_t).sum();
            ui.label(format!(
                "{}   /   {} stockpile   /   {total:.2} t basah",
                app.filename,
                app.piles.len()
            ));
            stockpile_table(ui, &app.piles, false);
        }
    }
    if let Some(msg) = &app.notice {
        ui.label(msg);
    }
    if !app.piles.is_empty() {
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "Lanjut ke target   →").clicked() {
                    app.page = Page::Target;
                }
            })
        });
    }
}
