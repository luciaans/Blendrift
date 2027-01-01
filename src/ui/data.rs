use super::*;
use blendrift::{
    domain::Stockpile,
    io::{FIELDS, OPTIONAL_FIELDS},
};
use egui_extras::{Column, TableBuilder};
use rfd::FileDialog;
use std::{fs::File, io::Write};

fn template(app: &mut App) {
    let lang = app.lang;
    if let Some(path) = FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name("template-stockpile.csv")
        .save_file()
    {
        app.notice = Some(
            match File::create_new(&path)
                .and_then(|mut f| writeln!(f, "{},{}", FIELDS.join(","), OPTIONAL_FIELDS.join(",")))
            {
                Ok(()) => format!(
                    "✓  {} {}",
                    lang.pick("Template disimpan di", "Template saved to"),
                    path.display()
                ),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => lang
                    .pick(
                        "⚠  Nama file sudah dipakai. Pilih nama baru agar file lama tetap aman.",
                        "⚠  File already exists. Choose a different name.",
                    )
                    .into(),
                Err(e) => format!(
                    "⚠  {} {e}",
                    lang.pick("Gagal menyimpan template:", "Could not save template:")
                ),
            },
        );
    }
}

fn actions(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    ui.horizontal(|ui| {
        if file_button(ui, lang.pick("Impor file", "Import file"), true, true).clicked()
            && let Some(path) = FileDialog::new()
                .add_filter("Stockpile", &["csv", "xlsx"])
                .pick_file()
            && app.confirm_discard()
        {
            app.load(&path);
        }
        if file_button(
            ui,
            lang.pick("Unduh template", "Get template"),
            false,
            false,
        )
        .clicked()
        {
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
    let lang = app.lang;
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
            ui.label(bold(
                lang.pick("Impor data laboratorium", "Import lab data"),
                21.,
            ));
            ui.label(lang.pick(
                "Pilih file CSV atau Excel (.xlsx) berisi tonase, kadar air, dan kadar oksida.",
                "Select a CSV or Excel (.xlsx) file with tonnage, moisture and oxide grades.",
            ));
            ui.add_space(12.);
            actions(ui, app);
        });
    });
    ui.add_space(17.);
    ui.label(bold(
        lang.pick("Contoh data stockpile", "Sample stockpile data"),
        18.,
    ));
    ui.label(
        RichText::new(lang.pick(
            "Gunakan ID unik dan titik untuk desimal. Pertahankan nama kolom pada template.",
            "Use unique IDs and a decimal point. Keep the template column names.",
        ))
        .weak(),
    );
    static EXAMPLE: std::sync::LazyLock<Vec<Stockpile>> = std::sync::LazyLock::new(|| {
        let file = include_bytes!("../../samples/stockpile.csv");
        csv::Reader::from_reader(file.as_slice())
            .deserialize()
            .take(2)
            .flatten()
            .collect()
    });
    stockpile_table(ui, lang, &EXAMPLE, false);
}

fn labels(lang: Language) -> [&'static str; 10] {
    [
        "ID",
        "Stockpile",
        lang.pick("Tonase basah (t)", "Wet tonnage (t)"),
        lang.pick("Kadar air (%)", "Moisture (%)"),
        "Al₂O₃ (%)",
        "R-SiO₂ (%)",
        "Fe₂O₃ (%)",
        lang.pick("Ambil min. (t)", "Min. take (t)"),
        lang.pick("Ambil maks. (t)", "Max. take (t)"),
        lang.pick("Biaya / WMT", "Cost / WMT"),
    ]
}

pub struct Edit {
    row: usize,
    fields: [String; 10],
    error: Option<String>,
}

impl Edit {
    pub fn new(row: usize, p: &Stockpile) -> Self {
        Self {
            row,
            fields: [
                p.id.clone(),
                p.nama.clone(),
                p.tonase_basah_t.to_string(),
                p.kadar_air_pct.to_string(),
                p.al2o3_pct.to_string(),
                p.rsio2_pct.to_string(),
                p.fe2o3_pct.to_string(),
                p.min_take_t.map(|v| v.to_string()).unwrap_or_default(),
                p.max_take_t.map(|v| v.to_string()).unwrap_or_default(),
                p.cost_per_wmt.map(|v| v.to_string()).unwrap_or_default(),
            ],
            error: None,
        }
    }

    fn apply(&self, app: &mut App) -> Result<(), String> {
        let lang = app.lang;
        let mut piles = app.piles.clone();
        let pile = piles
            .get_mut(self.row)
            .ok_or(lang.pick("Stockpile tidak ditemukan.", "Stockpile not found."))?;
        let number = |i: usize| {
            self.fields[i].trim().parse::<f64>().map_err(|_| {
                format!(
                    "{} {}",
                    labels(lang)[i],
                    lang.pick(
                        "harus berupa angka. Gunakan titik untuk desimal.",
                        "must be a number. Use a decimal point."
                    )
                )
            })
        };
        *pile = Stockpile {
            id: self.fields[0].trim().into(),
            nama: self.fields[1].clone(),
            tonase_basah_t: number(2)?,
            kadar_air_pct: number(3)?,
            al2o3_pct: number(4)?,
            rsio2_pct: number(5)?,
            fe2o3_pct: number(6)?,
            cost_per_wmt: (!self.fields[9].trim().is_empty())
                .then(|| number(9))
                .transpose()?,
            min_take_t: (!self.fields[7].trim().is_empty())
                .then(|| number(7))
                .transpose()?,
            max_take_t: (!self.fields[8].trim().is_empty())
                .then(|| number(8))
                .transpose()?,
        };
        blendrift::domain::validate(&piles).map_err(|e| lang.domain_error(&e))?;
        app.piles = piles;
        app.reference = None;
        app.invalidate();
        app.dirty = true;
        app.notice = Some(
            lang.pick(
                "✓  Data diperbarui. Simpan proyek untuk menyimpan perubahan.",
                "✓  Data updated. Save the project to keep your changes.",
            )
            .into(),
        );
        Ok(())
    }
}

fn editor(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    let Some(mut edit) = app.edit.take() else {
        return;
    };
    let mut close = false;
    let modal = Modal::new(Id::unique(("edit", edit.row)))
        .frame(card(ui))
        .show(ui.ctx(), |ui| {
            ui.set_width(410.);
            ui.label(bold("Edit stockpile", 21.));
            ui.weak(lang.pick(
                "Gunakan titik untuk desimal. File asal tetap utuh.",
                "Use a decimal point. The source file stays unchanged.",
            ));
            ui.separator();
            Grid::new("fields")
                .min_col_width(145.)
                .spacing([14., 8.])
                .show(ui, |ui| {
                    for (i, (label, field)) in
                        labels(lang).into_iter().zip(&mut edit.fields).enumerate()
                    {
                        let hint = match i {
                            7 => "0",
                            8 => lang.pick("Seluruh stok", "All available stock"),
                            9 => lang.pick("Opsional", "Optional"),
                            _ => "",
                        };
                        ui.label(label);
                        if ui
                            .add_sized(
                                [249., 32.],
                                TextEdit::singleline(field)
                                    .hint_text(hint)
                                    .margin(vec2(9., 7.)),
                            )
                            .changed()
                        {
                            edit.error = None;
                        }
                        ui.end_row();
                    }
                });
            if let Some(e) = &edit.error {
                ui.label(format!("⚠  {e}"));
            }
            ui.add_space(6.);
            ui.horizontal(|ui| {
                close = ui
                    .add(Button::new(lang.pick("Batal", "Cancel")).min_size(vec2(84., 40.)))
                    .clicked();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, lang.pick("Terapkan", "Apply")).clicked() {
                        match edit.apply(app) {
                            Ok(()) => close = true,
                            Err(e) => edit.error = Some(e),
                        }
                    }
                });
            });
        });
    if !close && !modal.should_close() {
        app.edit = Some(edit);
    }
}

fn stockpile_table(
    ui: &mut Ui,
    lang: Language,
    piles: &[Stockpile],
    editable: bool,
) -> Option<Edit> {
    let mut edit = None;
    let bg = if ui.visuals().dark_mode {
        Color32::from_rgb(42, 65, 67)
    } else {
        Color32::from_rgb(229, 237, 235)
    };
    card(ui)
        .inner_margin(Margin::symmetric(14, 6))
        .show(ui, |ui| {
            let header_h = 36.;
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
            let width = (ui.available_width() - if editable { 124. } else { 60. }) / 9.;
            let (id_width, oxide_width) = if piles.iter().any(|p| p.id.chars().nth(6).is_some()) {
                (1.92, 0.96)
            } else {
                (0.76, 1.12)
            };
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .max_scroll_height(240.)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(width * id_width).clip(true))
                .column(Column::remainder().clip(true));
            for factor in [1.56, 1.39, oxide_width, oxide_width, oxide_width] {
                table = table.column(Column::exact(width * factor).clip(true));
            }
            if editable {
                table = table.column(Column::exact(54.));
            }
            let table = table.header(header_h, |mut row| {
                for (i, title) in labels(lang).iter().take(FIELDS.len()).enumerate() {
                    row.col(|ui| {
                        if i < 2 {
                            ui.label(bold(*title, 14.));
                        } else {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(bold(*title, 14.));
                            });
                        }
                    });
                }
                if editable {
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(bold("Edit", 14.));
                        });
                    });
                }
            });
            table.body(|body| {
                let limited = piles
                    .iter()
                    .any(|p| p.has_limits() || p.cost_per_wmt.is_some());
                body.rows(if limited { 50. } else { 36. }, piles.len(), |mut row| {
                    let row_index = row.index();
                    let p = &piles[row_index];
                    row.col(|ui| {
                        ui.label(bold(&p.id, 14.)).on_hover_text(&p.id);
                    });
                    row.col(|ui| {
                        if p.has_limits() || p.cost_per_wmt.is_some() {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.;
                                ui.add_space(8.);
                                ui.add(Label::new(&p.nama).truncate())
                                    .on_hover_text(&p.nama);
                                let mut text = format!(
                                    "{} {}–{} t",
                                    lang.pick("Ambil", "Take"),
                                    p.min_take(),
                                    p.max_take()
                                );
                                if let Some(rate) = p.cost_per_wmt {
                                    text = if p.has_limits() {
                                        format!("{rate}/WMT · {text}")
                                    } else {
                                        format!("{rate}/WMT")
                                    };
                                }
                                ui.add(
                                    Label::new(RichText::new(&text).size(13.).weak()).truncate(),
                                )
                                .on_hover_text(text);
                            });
                        } else {
                            ui.label(&p.nama).on_hover_text(&p.nama);
                        }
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
                    if editable {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        Button::new("\u{e70f}")
                                            .frame(false)
                                            .min_size(vec2(32., 32.)),
                                    )
                                    .on_hover_text(format!("Edit {}", p.id))
                                    .clicked()
                                {
                                    edit = Some(Edit::new(row_index, p));
                                }
                            });
                        });
                    }
                });
            });
        });
    edit
}

fn stock_summary(ui: &mut Ui, app: &App) {
    let lang = app.lang;
    let amounts: Vec<_> = app.piles.iter().map(|p| p.tonase_basah_t).collect();
    card(ui).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(bold(
                lang.pick("Ringkasan seluruh stok", "Stock overview"),
                17.,
            ));
            ui.separator();
            ui.weak(format!(
                "{} {}",
                app.piles.len(),
                lang.pick(
                    "stockpile",
                    if app.piles.len() == 1 {
                        "stockpile"
                    } else {
                        "stockpiles"
                    }
                )
            ));
            ui.separator();
            ui.add(Label::new(RichText::new(&app.filename).weak()).truncate())
                .on_hover_text(&app.filename);
        });
        if amounts.iter().all(|&x| x == 0.) {
            ui.label(lang.pick(
                "Stok 0.00 t. Isi tonase untuk melihat kadar gabungan.",
                "Stock: 0.00 t. Enter tonnage to see combined grades.",
            ));
            return;
        }
        let stock = match blendrift::domain::blend(&app.piles, &amounts) {
            Ok(stock) => stock,
            Err(e) => {
                ui.label(lang.domain_error(&e));
                return;
            }
        };
        let q = stock.quality;
        ui.separator();
        let metrics = [
            (lang.pick("Basah (t)", "Wet (t)"), stock.wet_t),
            (lang.pick("Kering (t)", "Dry (t)"), stock.dry_t),
            (lang.pick("Kadar air (%)", "Moisture (%)"), q.water),
            ("Al₂O₃ (%)", q.al),
            ("R-SiO₂ (%)", q.si),
            ("Fe₂O₃ (%)", q.fe),
        ];
        ui.columns(metrics.len(), |cols| {
            for (col, (label, value)) in cols.iter_mut().zip(metrics) {
                col.spacing_mut().item_spacing.y = 4.;
                col.weak(label);
                let number = format!("{value:.2}");
                col.add(Label::new(bold(&number, 19.)).truncate())
                    .on_hover_text(number);
            }
        });
    });
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    title(
        ui,
        lang.pick("Data stockpile", "Stockpile data"),
        lang.pick(
            "Periksa stok dan kadar bahan sebelum menentukan target campuran.",
            "Check stock and grades before setting the blend target.",
        ),
    );
    if app.piles.is_empty() {
        empty(ui, app);
    } else {
        actions(ui, app);
        if !app.piles.is_empty() {
            stock_summary(ui, app);
            if let Some(edit) = stockpile_table(ui, lang, &app.piles, true) {
                app.edit = Some(edit);
            }
            editor(ui, app);
        }
    }
    if let Some(msg) = &app.notice {
        ui.label(msg);
    }
    if !app.piles.is_empty() {
        ui.add_space(10.);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, lang.pick("Lanjut ke target   →", "Set target   →")).clicked() {
                    app.page = Page::Target;
                }
            if !app.form.maximum && app.form.basis == blendrift::domain::Basis::Wet && let (Ok(wet), Ok(capacity)) = (app.form.wet.trim().parse::<f64>(), app.form.truck.trim().parse::<f64>())
                && let Ok(count) = blendrift::domain::trip_count(wet, capacity)
            {
                let trips = lang.pick("rit", if count == 1 { "trip" } else { "trips" });
                let estimate = format!("Target {wet} t   ·   {} {count} {trips} × {capacity} t",lang.pick("Estimasi","Estimated"));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(&estimate).truncate())
                    .on_hover_text(lang.pick("Estimasi berdasarkan target dan kapasitas truk. Periksa stok dan mutu di Hasil.","Based on target tonnage and truck capacity. Check stock and quality in Results."));
                });
            }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn ringkasan_stok_dan_estimasi_rit() {
        let ctx = Context::default();
        crate::ui::configure(&ctx);
        let render = |app: &mut App| {
            let mut output = ctx.run_ui(RawInput::default(), |ui| show(ui, app));
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut app = App::default();
        app.load(Path::new("samples/stockpile.csv"));
        app.form.wet = "1000".into();
        app.form.truck = "30".into();
        let summary = render(&mut app);
        for text in [
            "2000.00",
            "1700.00",
            "15.00",
            "47.18",
            "5.41",
            "10.94",
            "Estimasi 33 rit",
        ] {
            assert!(summary.contains(text), "{text}");
        }
        app.lang = Language::En;
        app.form.truck.clear();
        for p in &mut app.piles {
            p.tonase_basah_t = 0.;
        }
        let empty = render(&mut app);
        assert!(empty.contains("Stock: 0.00 t") && !empty.contains("Estimated"));
    }

    #[test]
    fn edit_validasi_dan_hitung_ulang() -> Result<(), String> {
        let mut app = App::default();
        app.load(Path::new("samples/stockpile.csv"));
        app.form.wet = "1000".into();
        app.form.limits = ["47", "6", "", ""].map(String::from);
        app.calculate();
        app.start_comparison();
        app.calculate();
        assert!(app.reference.is_some());
        let mut edit = Edit::new(0, &app.piles[0]);
        for (i, bad) in [
            (0, "B"),
            (2, "-1"),
            (3, "100"),
            (4, "95"),
            (5, "1,2"),
            (6, "NaN"),
            (7, "-1"),
            (8, "1001"),
            (9, "-1"),
        ] {
            let old = std::mem::replace(&mut edit.fields[i], bad.into());
            assert!(edit.apply(&mut app).is_err());
            edit.fields[i] = old;
            assert!(!app.dirty && !app.stale && app.piles[0].id == "A");
        }
        edit.fields[3] = "12.5".into();
        edit.fields[7] = "500".into();
        edit.fields[8] = "700".into();
        edit.fields[9] = "12.75".into();
        edit.apply(&mut app)?;
        assert_eq!(app.piles[0].min_take_t, Some(500.));
        assert_eq!(app.piles[0].max_take_t, Some(700.));
        assert_eq!(app.piles[0].cost_per_wmt, Some(12.75));
        assert!(app.reference.is_none());
        assert!(app.dirty && app.stale);
        app.load(Path::new("rusak.xls"));
        assert_eq!(app.piles[0].kadar_air_pct, 12.5);
        app.calculate();
        assert!(app.output.is_some() && !app.stale);
        Ok(())
    }
}
