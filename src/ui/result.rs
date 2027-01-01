use super::*;
use blendrift::{
    domain::{self, BlendResult, Error, Parameter, Target},
    quality_decimals,
};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, Plot};

fn name(p: Parameter) -> &'static str {
    match p {
        Parameter::Al => "Al₂O₃",
        Parameter::Si => "R-SiO₂",
        Parameter::Fe => "Fe₂O₃",
        Parameter::Water => "Air",
    }
}

fn gap_text(p: Parameter, gap: f64) -> String {
    let direction = if p == Parameter::Al {
        "kurang"
    } else {
        "berlebih"
    };
    let digits = quality_decimals(gap);
    format!("{} {direction} {gap:.digits$} poin persen", name(p))
}

pub fn explain(error: Error) -> String {
    match error {
        Error::Infeasible(gaps) => {
            let details = gaps
                .into_iter()
                .map(|(p, v)| gap_text(p, v))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Target tidak tercapai. Salah satu kompromi terdekat: {details}.")
        }
        _ => error.to_string(),
    }
}

fn quality_bar(ui: &mut Ui, value: f64, limit: Option<f64>, failed: bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(130., 20.), Sense::hover());
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 8.));
    let x = |percent: f64| track.left() + track.width() * (percent / 100.) as f32;
    let color = match (failed, ui.visuals().dark_mode) {
        (true, true) => PEACH,
        (true, false) => COPPER,
        (false, true) => Color32::from_rgb(122, 196, 182),
        (false, false) => Color32::from_rgb(48, 111, 101),
    };
    let painter = ui.painter();
    painter.rect_filled(
        track,
        2,
        ui.visuals().widgets.noninteractive.bg_stroke.color,
    );
    if value > 0. {
        painter.rect_filled(
            Rect::from_min_max(track.min, pos2(x(value), track.bottom())),
            2,
            color,
        );
    }
    if let Some(limit) = limit {
        painter.vline(
            x(limit),
            rect.y_range(),
            Stroke::new(2., ui.visuals().text_color()),
        );
    }
    response.on_hover_text(
        "Batang menunjukkan kadar pada skala 0–100%. Garis menandai batas efektif jika diisi.",
    );
}

fn quality(ui: &mut Ui, t: &Target, b: &BlendResult) {
    let q = b.quality;
    let gaps = domain::gaps(t, q);
    Grid::new("mutu")
        .min_col_width((ui.available_width() - 76.) / 5.)
        .spacing([18., 6.])
        .show(ui, |ui| {
            for heading in [
                "Parameter",
                "Hasil",
                "Kadar (0–100%)",
                "Batas dipakai",
                "Status",
            ] {
                ui.label(bold(heading, 14.));
            }
            ui.end_row();
            for (p, value) in [
                (Parameter::Al, q.al),
                (Parameter::Si, q.si),
                (Parameter::Fe, q.fe),
                (Parameter::Water, q.water),
            ] {
                ui.label(name(p));
                let gap = gaps.iter().find(|(param, _)| *param == p);
                let digits = gap.map_or(2, |(_, v)| quality_decimals(*v));
                ui.label(format!("{value:.digits$}%"));
                let limit = t
                    .limits()
                    .find(|(param, _)| *param == p)
                    .map(|(_, value)| value);
                quality_bar(ui, value, limit, gap.is_some());
                if let Some(limit) = limit {
                    let op = if p == Parameter::Al { "≥" } else { "≤" };
                    ui.label(format!("{op} {limit:.digits$}%"));
                    ui.label(if gap.is_some() {
                        "⚠ Tidak lolos"
                    } else {
                        "✓ Lolos"
                    });
                } else {
                    ui.label("—");
                    ui.weak("Tanpa batas");
                }
                ui.end_row();
            }
        });
    for (p, gap) in gaps {
        ui.label(gap_text(p, gap));
    }
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let Some(out) = &app.output else {
        return;
    };
    if app.stale {
        title(
            ui,
            "⚠  Hasil kedaluwarsa",
            "Data atau target berubah. Hitung ulang untuk melihat hasil terbaru.",
        );
        if primary(ui, "Kembali").clicked() {
            app.page = if app.piles.is_empty() {
                Page::Data
            } else {
                Page::Target
            };
        }
        return;
    }
    ui.horizontal(|ui| {
        ui.label(bold("Hasil campuran", 30.));
        if out.trips.is_some() {
            ui.selectable_value(&mut app.show_trips, false, "Optimasi");
            ui.selectable_value(&mut app.show_trips, true, "Daftar muat");
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if file_button(ui, "Ekspor Excel", false, true).clicked()
                && let Some(mut path) = rfd::FileDialog::new()
                    .add_filter("Excel", &["xlsx"])
                    .set_file_name("Blendrift.xlsx")
                    .save_file()
            {
                if path.extension().is_none() {
                    path.set_extension("xlsx");
                }
                app.export_notice = Some(match blendrift::io::export(&path, &app.piles, out) {
                    Ok(()) => format!("✓  Laporan disimpan di {}", path.display()),
                    Err(e) => format!("⚠  {e}"),
                });
            }
        });
    });
    if let Some(message) = &app.export_notice {
        ui.label(message);
    }
    let plan = match &out.trips {
        Some(Ok(plan)) if app.show_trips => Some(plan),
        Some(Err(e)) if app.show_trips => {
            ui.label(format!("⚠  Daftar muat tidak tersedia. {e}"));
            return;
        }
        _ => None,
    };
    let b = plan.map_or(&out.blend, |p| &p.blend);
    let status = match plan {
        Some(p) if !p.passed => "⚠  TIDAK LOLOS MUTU",
        Some(_) => "✓  LOLOS MUTU",
        None => "✓  LOLOS SEMUA TARGET",
    };
    ui.horizontal(|ui| {
        ui.label(bold(status, 15.));
        ui.separator();
        ui.label(format!(
            "{:.2} t basah    ·    {:.2} t kering",
            b.wet_t, b.dry_t
        ));
    });
    if let Some(p) = plan {
        ui.label(format!(
            "{} rit   ·   Selisih {:+.2} t dari target {:.2} t",
            p.counts.iter().sum::<u64>(),
            p.delta_t,
            out.target.wet_t
        ));
        if !p.passed {
            ui.label("⚠  Jangan gunakan daftar muat ini. Ubah kapasitas atau target.");
        }
    }
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        quality(ui, &out.target, b);
    });
    ui.add_space(4.);
    ui.label(bold("Porsi stockpile (%)", 17.));
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            chart(ui, &app.piles, b);
            ui.vertical(|ui| allocation(ui, &app.piles, b, plan));
        });
    });
}

fn chart(ui: &mut Ui, piles: &[domain::Stockpile], b: &BlendResult) {
    let color = if ui.visuals().dark_mode {
        PEACH
    } else {
        COPPER
    };
    let mut bars = Vec::new();
    for (i, (p, &x)) in piles.iter().zip(&b.amounts).enumerate() {
        bars.push(
            Bar::new(i as f64, 100. * x / b.wet_t)
                .name(&p.id)
                .fill(color)
                .width(0.5),
        );
    }
    let width = ui.available_width() * 0.31;
    let labels_fit = piles.iter().all(|p| {
        ui.painter()
            .layout_no_wrap(p.id.clone(), FontId::proportional(13.), color)
            .size()
            .x
            + 8.
            <= (width - 40.) / piles.len() as f32
    });
    Plot::new("porsi")
        .width(width)
        .height(136.)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_boxed_zoom(false)
        .show_background(false)
        .allow_scroll(false)
        .include_y(0.)
        .include_y(1.)
        .show_axes([labels_fit, true])
        .show_grid([false, true])
        .x_axis_formatter(|mark, _| {
            if mark.value.fract() != 0. || mark.value < 0. {
                return String::new();
            }
            piles
                .get(mark.value as usize)
                .map_or_else(String::new, |p| p.id.clone())
        })
        .show(ui, |plot| {
            plot.bar_chart(BarChart::new("Porsi (%)", bars).color(color))
        });
}

fn allocation(
    ui: &mut Ui,
    piles: &[domain::Stockpile],
    b: &BlendResult,
    plan: Option<&domain::TripPlan>,
) {
    ui.spacing_mut().item_spacing = vec2(8., 6.);
    TableBuilder::new(ui)
        .striped(true)
        .cell_layout(Layout::right_to_left(Align::Center))
        .max_scroll_height(265.)
        .column(Column::remainder().clip(true))
        .columns(Column::exact(88.).clip(true), 3)
        .column(Column::exact(56.).clip(true))
        .header(30., |mut row| {
            row.col(|ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(bold("Stockpile", 14.));
                });
            });
            for label in ["Basah (t)", "Kering (t)", "Porsi (%)", "Rit"] {
                row.col(|ui| {
                    ui.label(bold(label, 14.));
                });
            }
        })
        .body(|body| {
            body.rows(30., piles.len(), |mut row| {
                let i = row.index();
                let pile = &piles[i];
                let x = b.amounts[i];
                row.col(|ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let label = format!("{} · {}", pile.id, pile.nama);
                        ui.add(Label::new(&label).truncate()).on_hover_text(label);
                    });
                });
                for text in [
                    format!("{x:.2}"),
                    format!("{:.2}", x * (1. - pile.kadar_air_pct / 100.)),
                    format!("{:.2}", 100. * x / b.wet_t),
                    plan.map_or_else(|| "—".into(), |p| p.counts[i].to_string()),
                ] {
                    row.col(|ui| {
                        ui.add(Label::new(&text).truncate()).on_hover_text(text);
                    });
                }
            })
        });
}
