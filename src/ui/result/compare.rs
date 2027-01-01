use super::*;
use domain::{Output, Stockpile};

fn delta(a: f64, b: f64, digits: usize) -> String {
    let d = b - a;
    if d.abs() < 0.5 * 10_f64.powi(-(digits as i32)) {
        return format!("{:.digits$}", 0.);
    }
    format!("{d:+.digits$}")
}

fn row(ui: &mut Ui, label: &str, a: String, b: String, diff: String) {
    ui.label(label);
    for text in [a, b, diff] {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(&text).truncate()).on_hover_text(text);
        });
    }
    ui.end_row();
}

pub(super) fn show(ui: &mut Ui, lang: Language, piles: &[Stockpile], a: &Output, b: &Output) {
    let plans = match (&a.trips, &b.trips) {
        (Some(Ok(x)), Some(Ok(y))) => Some((x, y)),
        _ => None,
    };
    let (x, y) = plans.map_or((&a.blend, &b.blend), |(p, q)| (&p.blend, &q.blend));
    ui.horizontal(|ui| {
        ui.label(bold(
            lang.pick("Perbandingan skenario", "Scenario comparison"),
            28.,
        ));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.weak(if plans.is_some() {
                lang.pick("Daftar muat", "Loading plans")
            } else {
                lang.pick("Optimasi", "Optimization")
            });
        });
    });
    if plans.is_none() && (a.trips.is_some() || b.trips.is_some()) {
        ui.label(lang.pick(
            "Data rit belum lengkap. Kedua kolom memakai hasil optimasi sebelum pembulatan.",
            "Trip data is incomplete. Both columns show optimized values before rounding.",
        ));
    }
    for (code, out) in [("A", a), ("B", b)] {
        match &out.trips {
            Some(Err(e)) => {
                ui.label(format!("⚠  {code} · {}", lang.domain_error(e)));
            }
            Some(Ok(p)) if !p.passed => {
                ui.label(format!(
                    "⚠  {code} · {}",
                    lang.pick(
                        "Mutu setelah rit tidak lolos. Jangan gunakan untuk pemuatan.",
                        "Quality failed after rounding. Do not use for loading."
                    )
                ));
            }
            _ => (),
        }
        if let Some(Ok(p)) = &out.trips
            && let Some(note) = lang.tolerance_note(&out.target, p)
        {
            ui.label(format!("{code} · {note}"));
        }
    }
    card(ui).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let width = (ui.available_width() - 42.) / 4.;
        ui.spacing_mut().interact_size.y = 21.;
        Grid::new("comparison")
            .min_col_width(width)
            .max_col_width(width)
            .spacing([13., 5.])
            .striped(true)
            .show(ui, |ui| {
                ui.label(bold("Parameter", 14.));
                for heading in [
                    if a.maximum {
                        lang.pick("A · Maksimum", "A · Maximum")
                    } else {
                        lang.pick("A · Acuan", "A · Reference")
                    },
                    if b.maximum {
                        lang.pick("B · Maksimum", "B · Maximum")
                    } else {
                        lang.pick("B · Baru", "B · New")
                    },
                    lang.pick("Selisih B − A", "Change B − A"),
                ] {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(bold(heading, 14.));
                    });
                }
                ui.end_row();
                if let Some((pa, pb)) = plans {
                    let method = |p: &domain::TripPlan| {
                        if p.optimized {
                            lang.pick("Optimasi rit", "Optimized trips")
                        } else {
                            lang.pick("Pembulatan", "Rounding")
                        }
                    };
                    row(
                        ui,
                        lang.pick("Metode rit", "Trip method"),
                        method(pa).into(),
                        method(pb).into(),
                        "—".into(),
                    );
                }
                let mut target_metric = |label: &str, l: f64, r: f64| {
                    row(
                        ui,
                        label,
                        format!("{l:.2} {}", a.target.basis.unit()),
                        format!("{r:.2} {}", b.target.basis.unit()),
                        if a.target.basis == b.target.basis {
                            format!("{} {}", delta(l, r, 2), a.target.basis.unit())
                        } else {
                            "—".into()
                        },
                    );
                };
                target_metric("Target", a.target.tonnes, b.target.tonnes);
                if let Some((p, q)) = plans {
                    target_metric(
                        lang.pick("Selisih target", "Target variance"),
                        p.delta_t,
                        q.delta_t,
                    );
                }
                let num = |v: Option<f64>| v.map_or_else(|| "—".into(), |n| format!("{n:.2}"));
                let mut metric = |label: &str, left: Option<f64>, right: Option<f64>| {
                    row(
                        ui,
                        label,
                        num(left),
                        num(right),
                        left.zip(right)
                            .map_or_else(|| "—".into(), |(l, r)| delta(l, r, 2)),
                    );
                };
                if let Some(cost) = x.cost(piles) {
                    metric(
                        lang.pick("Total biaya", "Total cost"),
                        Some(cost),
                        y.cost(piles),
                    );
                }
                metric(
                    lang.pick("Truk (t/rit)", "Truck (t/trip)"),
                    a.capacity,
                    b.capacity,
                );
                metric(
                    lang.pick("Basah (t)", "Wet (t)"),
                    Some(x.wet_t),
                    Some(y.wet_t),
                );
                metric(
                    lang.pick("Kering (t)", "Dry (t)"),
                    Some(x.dry_t),
                    Some(y.dry_t),
                );
                if let Some((p, q)) = plans {
                    let l = p.counts.iter().sum::<u64>();
                    let r = q.counts.iter().sum::<u64>();
                    row(
                        ui,
                        lang.pick("Jumlah rit", "Trips"),
                        l.to_string(),
                        r.to_string(),
                        delta(l as f64, r as f64, 0),
                    );
                }
                let qa = x.quality;
                let qb = y.quality;
                let ga = domain::gaps(&a.target, qa);
                let gb = domain::gaps(&b.target, qb);
                for (param, l, r) in [
                    (Parameter::Al, qa.al, qb.al),
                    (Parameter::Si, qa.si, qb.si),
                    (Parameter::Fe, qa.fe, qb.fe),
                    (Parameter::Water, qa.water, qb.water),
                ] {
                    let digits = ga
                        .iter()
                        .chain(&gb)
                        .filter(|(p, _)| *p == param)
                        .map(|(_, gap)| quality_decimals(*gap))
                        .max()
                        .unwrap_or(2);
                    let grade = |t: &Target, v: f64, gaps: &[(Parameter, f64)]| {
                        let flag = if gaps.iter().any(|(p, _)| *p == param) {
                            "⚠ "
                        } else {
                            ""
                        };
                        let limit = t.limits().find(|(p, _)| *p == param).map_or_else(
                            || "—".into(),
                            |(_, n)| {
                                let op = if param == Parameter::Al { "≥" } else { "≤" };
                                let precision = if (n - (n * 100.).round() / 100.).abs() < 1e-9 {
                                    2
                                } else {
                                    digits
                                };
                                format!("{op}{n:.precision$}")
                            },
                        );
                        format!("{flag}{v:.digits$} / {limit}")
                    };
                    row(
                        ui,
                        name(lang, param),
                        grade(&a.target, l, &ga),
                        grade(&b.target, r, &gb),
                        delta(l, r, digits),
                    );
                }
                let status = |ok| {
                    if ok {
                        lang.pick("✓ Lolos", "✓ Pass")
                    } else {
                        lang.pick("⚠ Tidak lolos", "⚠ Fail")
                    }
                    .to_string()
                };
                row(
                    ui,
                    if plans.is_some() {
                        lang.pick("Mutu setelah rit", "Quality after trips")
                    } else {
                        lang.pick("Mutu optimasi", "Optimized quality")
                    },
                    status(ga.is_empty()),
                    status(gb.is_empty()),
                    "—".into(),
                );
            });
        ui.weak(lang.pick(
            "Kadar / batas efektif dalam %. Selisih kadar dalam poin persen.",
            "Grade / effective limit in %. Grade changes in percentage points.",
        ));
    });
    card(ui).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(12., 4.);
        let width = (ui.available_width() - 48.) / 4.;
        let height =
            (ui.clip_rect().bottom() - ui.next_widget_position().y - 104.).clamp(84., 340.);
        TableBuilder::new(ui)
            .striped(true)
            .min_scrolled_height(0.)
            .max_scroll_height(height)
            .cell_layout(Layout::right_to_left(Align::Center))
            .column(Column::remainder().clip(true))
            .columns(Column::exact(width).clip(true), 3)
            .header(24., |mut header| {
                header.col(|ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(bold("Stockpile", 14.));
                    });
                });
                for label in [
                    lang.pick("A · Basah (t)", "A · Wet (t)"),
                    lang.pick("B · Basah (t)", "B · Wet (t)"),
                    "B − A (t)",
                ] {
                    header.col(|ui| {
                        ui.label(bold(label, 14.));
                    });
                }
            })
            .body(|body| {
                body.rows(24., piles.len(), |mut row| {
                    let i = row.index();
                    let p = &piles[i];
                    row.col(|ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let label = format!("{} · {}", p.id, p.nama);
                            ui.add(Label::new(&label).truncate()).on_hover_text(label);
                        });
                    });
                    let (l, r) = (x.amounts[i], y.amounts[i]);
                    for text in [format!("{l:.2}"), format!("{r:.2}"), delta(l, r, 2)] {
                        row.col(|ui| {
                            ui.add(Label::new(&text).truncate()).on_hover_text(text);
                        });
                    }
                })
            });
    });
}
