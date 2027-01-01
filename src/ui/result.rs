use super::*;
use blendrift::{
    domain::{self, BlendResult, Error, Parameter, Target},
    quality_decimals,
};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, Plot};
mod compare;

fn name(lang: Language, p: Parameter) -> &'static str {
    match p {
        Parameter::Al => "Al₂O₃",
        Parameter::Si => "R-SiO₂",
        Parameter::Fe => "Fe₂O₃",
        Parameter::Water => lang.pick("Air", "Moisture"),
    }
}

fn gap_text(lang: Language, p: Parameter, gap: f64) -> String {
    let direction = if p == Parameter::Al {
        lang.pick("kurang", "below minimum by")
    } else {
        lang.pick("berlebih", "above maximum by")
    };
    let digits = quality_decimals(gap);
    format!(
        "{} {direction} {gap:.digits$} {}",
        name(lang, p),
        lang.pick("poin persen", "percentage points")
    )
}

pub fn explain(error: Error, lang: Language) -> String {
    match error {
        Error::Infeasible(gaps) => {
            let details = gaps
                .into_iter()
                .map(|(p, v)| gap_text(lang, p, v))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{} {details}.",
                lang.pick(
                    "Target tidak tercapai. Salah satu kompromi terdekat:",
                    "Target not met. One close alternative:"
                )
            )
        }
        _ => lang.domain_error(&error),
    }
}

fn quality_bar(ui: &mut Ui, lang: Language, value: f64, limit: Option<f64>, failed: bool) {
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
    response.on_hover_text(lang.pick(
        "Batang menunjukkan kadar pada skala 0–100%. Garis menandai batas efektif jika diisi.",
        "The bar shows the grade from 0 to 100%. The line marks the effective limit, if set.",
    ));
}

fn quality(ui: &mut Ui, lang: Language, t: &Target, b: &BlendResult) {
    let q = b.quality;
    let gaps = domain::gaps(t, q);
    Grid::new("mutu")
        .min_col_width((ui.available_width() - 76.) / 5.)
        .spacing([18., 6.])
        .show(ui, |ui| {
            for heading in [
                "Parameter",
                lang.pick("Hasil", "Result"),
                lang.pick("Kadar (0–100%)", "Grade (0–100%)"),
                lang.pick("Batas dipakai", "Effective limit"),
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
                ui.label(name(lang, p));
                let gap = gaps.iter().find(|(param, _)| *param == p);
                let digits = gap.map_or(2, |(_, v)| quality_decimals(*v));
                ui.label(format!("{value:.digits$}%"));
                let limit = t
                    .limits()
                    .find(|(param, _)| *param == p)
                    .map(|(_, value)| value);
                quality_bar(ui, lang, value, limit, gap.is_some());
                if let Some(limit) = limit {
                    let op = if p == Parameter::Al { "≥" } else { "≤" };
                    ui.label(format!("{op} {limit:.digits$}%"));
                    ui.label(if gap.is_some() {
                        lang.pick("⚠ Tidak lolos", "⚠ Fail")
                    } else {
                        lang.pick("✓ Lolos", "✓ Pass")
                    });
                } else {
                    ui.label("—");
                    ui.weak(lang.pick("Tanpa batas", "No limit"));
                }
                ui.end_row();
            }
        });
    for (p, gap) in gaps {
        ui.label(gap_text(lang, p, gap));
    }
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    let Some(out) = &app.output else {
        return;
    };
    if app.stale {
        title(
            ui,
            lang.pick("⚠  Hasil kedaluwarsa", "⚠  Outdated results"),
            lang.pick(
                "Data atau target berubah. Hitung ulang untuk melihat hasil terbaru.",
                "Data or targets changed. Recalculate to see updated results.",
            ),
        );
        if primary(ui, lang.pick("Kembali", "Back")).clicked() {
            app.page = if app.piles.is_empty() {
                Page::Data
            } else {
                Page::Target
            };
        }
        return;
    }
    if app.page == Page::Compare
        && let Some((_, a)) = &app.reference
    {
        compare::show(ui, lang, &app.piles, a, out);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 40.;
            if ui.button(lang.pick("Kembali ke A", "Restore A")).clicked() {
                app.restore_reference();
            }
            if ui.button(lang.pick("Ubah B", "Edit B")).clicked() {
                app.page = Page::Target;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, lang.pick("Gunakan B", "Keep B")).clicked() {
                    app.reference = None;
                    app.page = Page::Result;
                }
            });
        });
        return;
    }
    let mut compare_clicked = false;
    ui.horizontal(|ui| {
        ui.label(bold(lang.pick("Hasil campuran", "Blend results"), 30.));
        if out.trips.is_some() {
            ui.selectable_value(
                &mut app.show_trips,
                false,
                lang.pick("Optimasi", "Optimization"),
            );
            ui.selectable_value(
                &mut app.show_trips,
                true,
                lang.pick("Daftar muat", "Loading plan"),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if file_button(ui, lang.pick("Ekspor Excel", "Export Excel"), false, true).clicked()
                && let Some(mut path) = rfd::FileDialog::new()
                    .add_filter("Excel", &["xlsx"])
                    .set_file_name("Blendrift.xlsx")
                    .save_file()
            {
                if path.extension().is_none() {
                    path.set_extension("xlsx");
                }
                app.export_notice = Some(
                    match blendrift::io::export_in(&path, &app.piles, out, lang) {
                        Ok(()) => format!(
                            "✓  {} {}",
                            lang.pick("Laporan disimpan di", "Report saved to"),
                            path.display()
                        ),
                        Err(e) => format!("⚠  {}", lang.export_error(&e)),
                    },
                );
            }
            compare_clicked = ui
                .button(lang.pick("Bandingkan", "Compare"))
                .on_hover_text(lang.pick(
                    "Bandingkan dengan target lain pada stok yang sama.",
                    "Compare another target using the same stock.",
                ))
                .clicked();
        });
    });
    if compare_clicked {
        if app.reference.is_some() {
            app.page = Page::Compare;
        } else {
            app.start_comparison();
        }
        return;
    }
    if let Some(message) = &app.export_notice {
        ui.label(message);
    }
    details(ui, lang, &app.piles, out, app.show_trips);
}

pub(super) fn details(
    ui: &mut Ui,
    lang: Language,
    piles: &[domain::Stockpile],
    out: &domain::Output,
    show_trips: bool,
) {
    let basis = out.target.basis;
    let unit = basis.unit();
    if out.maximum {
        let stock: f64 = piles.iter().map(|p| p.tonase_basah_t).sum();
        let remaining = stock - out.blend.wet_t;
        ui.label(bold(
            format!(
                "{}   {:.2} {unit}    ·    {}   {remaining:.2} WMT",
                lang.pick("Maksimum sebelum rit", "Continuous maximum"),
                out.target.tonnes,
                lang.pick("Sisa stok sebelum rit", "Stock left before trips")
            ),
            16.,
        ));
    } else if !show_trips && let Some((low, high)) = out.target.range() {
        ui.label(bold(
            format!(
                "Target   {:.2} {unit}   ·   {low:.2} – {high:.2} {unit}",
                out.target.tonnes
            ),
            16.,
        ));
    } else if basis == domain::Basis::Dry {
        ui.label(bold(format!("Target   {:.2} DMT", out.target.tonnes), 16.));
    }
    let plan = match &out.trips {
        Some(Ok(plan)) if show_trips => Some(plan),
        Some(Err(e)) if show_trips || out.maximum => {
            ui.label(format!(
                "⚠  {} {}",
                lang.pick("Daftar muat tidak tersedia.", "Loading plan unavailable."),
                lang.domain_error(e)
            ));
            if !out.maximum {
                return;
            }
            ui.weak(lang.pick("Hasil optimasi sebelum rit", "Optimization before rounding"));
            None
        }
        _ => None,
    };
    let b = plan.map_or(&out.blend, |p| &p.blend);
    if let Some(cost) = b.cost(piles) {
        let label = if out.target.minimize_cost && plan.is_none_or(|p| p.optimized) {
            lang.pick("Biaya minimum", "Minimum cost")
        } else {
            lang.pick("Total biaya", "Total cost")
        };
        ui.label(bold(
            format!(
                "{label}   {cost:.2}    ·    {:.2} / WMT    ·    {:.2} / DMT",
                cost / b.wet_t,
                cost / b.dry_t
            ),
            16.,
        ));
    }
    let status = match plan {
        Some(p) if !p.passed => lang.pick("⚠  TIDAK LOLOS MUTU", "⚠  QUALITY CHECK FAILED"),
        Some(p) if p.optimized => lang.pick(
            "✓  RIT OPTIMAL · LOLOS MUTU",
            "✓  OPTIMAL TRIPS · QUALITY PASSED",
        ),
        Some(_) => lang.pick("✓  LOLOS MUTU", "✓  QUALITY CHECK PASSED"),
        None => lang.pick("✓  LOLOS SEMUA TARGET", "✓  ALL TARGETS MET"),
    };
    ui.horizontal(|ui| {
        ui.label(bold(status, 15.));
        ui.separator();
        ui.label(format!(
            "{:.2} t {}    ·    {:.2} t {}",
            b.wet_t,
            lang.pick("basah", "wet"),
            b.dry_t,
            lang.pick("kering", "dry")
        ));
    });
    if let Some(p) = plan {
        let trips = p.counts.iter().sum::<u64>();
        ui.label(format!(
            "{trips} {}   ·   {} {:+.2} {unit} {} {:.2} {unit}",
            lang.pick("rit", if trips == 1 { "trip" } else { "trips" }),
            lang.pick("Selisih", "Difference"),
            p.delta_t,
            lang.pick("dari target", "from target"),
            out.target.tonnes
        ));
        if let Some(note) = lang.tolerance_note(&out.target, p) {
            let icon = if out.target.accepts(p) { "✓" } else { "⚠" };
            ui.label(bold(format!("{icon}  {note}"), 15.));
        }
        if !out.target.accepts(p) {
            ui.label(lang.pick(
                "⚠  Jangan gunakan daftar muat ini. Ubah kapasitas atau target.",
                "⚠  Do not use this loading plan. Change the truck capacity or target.",
            ));
        }
    }
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        quality(ui, lang, &out.target, b);
    });
    ui.add_space(4.);
    ui.label(bold(
        lang.pick("Porsi stockpile (%)", "Stockpile share (%)"),
        17.,
    ));
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            chart(ui, lang, piles, b);
            ui.vertical(|ui| allocation(ui, lang, piles, b, plan));
        });
    });
}

fn chart(ui: &mut Ui, lang: Language, piles: &[domain::Stockpile], b: &BlendResult) {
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
            plot.bar_chart(BarChart::new(lang.pick("Porsi (%)", "Share (%)"), bars).color(color))
        });
}

fn allocation(
    ui: &mut Ui,
    lang: Language,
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
            for label in [
                lang.pick("Basah (t)", "Wet (t)"),
                lang.pick("Kering (t)", "Dry (t)"),
                lang.pick("Porsi (%)", "Share (%)"),
                lang.pick("Rit", "Trips"),
            ] {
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
