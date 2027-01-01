use super::*;
use blendrift::domain::{Basis, Quality, Target};

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Form {
    #[serde(default)]
    pub minimize_cost: bool,
    #[serde(default)]
    pub tolerance: String,
    #[serde(default)]
    pub basis: Basis,
    #[serde(default)]
    pub dry: String,
    #[serde(default)]
    pub maximum: bool,
    #[serde(default)]
    pub integer_trips: bool,
    pub wet: String,
    pub limits: [String; 4],
    pub margins: [String; 4],
    pub truck: String,
}

fn number(lang: Language, text: &str, label: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| {
            format!(
                "{label} {}",
                lang.pick(
                    "harus berupa angka. Gunakan titik untuk desimal.",
                    "must be a number. Use a decimal point."
                )
            )
        })
}

impl Form {
    pub fn parse(&self, lang: Language) -> Result<(Target, Option<f64>), String> {
        let optional = |s: &str, label| {
            (!s.trim().is_empty())
                .then(|| number(lang, s, label))
                .transpose()
        };
        let margin = |i: usize| -> Result<f64, String> {
            let v = optional(&self.margins[i], "Margin")?.unwrap_or_default();
            if v != 0. && self.limits[i].trim().is_empty() {
                return Err(lang
                    .pick(
                        "Isi batas mutu sebelum menambahkan margin.",
                        "Enter a quality limit before adding a margin.",
                    )
                    .into());
            }
            Ok(v)
        };
        let target = Target {
            minimize_cost: self.minimize_cost && !self.maximum,
            tolerance_pct: if self.maximum {
                None
            } else {
                optional(
                    &self.tolerance,
                    lang.pick("Toleransi tonase", "Tonnage tolerance"),
                )?
            },
            // In maximum mode the solver supplies wet tonnage from the allocation.
            basis: self.basis,
            tonnes: if self.maximum {
                0.
            } else if self.basis == Basis::Dry {
                number(lang, &self.dry, lang.pick("Tonase kering", "Dry tonnage"))?
            } else {
                number(lang, &self.wet, lang.pick("Tonase", "Tonnage"))?
            },
            al_min: number(lang, &self.limits[0], "Al₂O₃")?,
            si_max: number(lang, &self.limits[1], "R-SiO₂")?,
            fe_max: optional(&self.limits[2], "Fe₂O₃")?,
            water_max: optional(&self.limits[3], lang.pick("Kadar air", "Moisture"))?,
            margin: Quality {
                al: margin(0)?,
                si: margin(1)?,
                fe: margin(2)?,
                water: margin(3)?,
            },
        };
        let truck = optional(&self.truck, lang.pick("Kapasitas truk", "Truck capacity"))?;
        if self.integer_trips && truck.is_none() {
            return Err(lang
                .pick(
                    "Isi kapasitas truk untuk optimasi rit utuh.",
                    "Enter truck capacity to optimize whole trips.",
                )
                .into());
        }
        if truck.is_some_and(|v| v <= 0.) {
            return Err(lang
                .pick(
                    "Kapasitas truk harus positif.",
                    "Truck capacity must be positive.",
                )
                .into());
        }
        Ok((target, truck))
    }
}

fn field(ui: &mut Ui, value: &mut String, hint: &str, label: &str) -> bool {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(hint)
            .margin(vec2(10., 8.)),
    )
    .on_hover_text(label)
    .changed()
}

pub fn show(ui: &mut Ui, app: &mut App) {
    let lang = app.lang;
    if app.reference.is_some() {
        title(ui,lang.pick("Target skenario B","Scenario B target"),lang.pick(
            "Acuan A tersimpan sementara. Ubah isian lalu hitung B. Mengubah stok akan menghapus A.",
            "A is kept for this session. Change the inputs and calculate B. Editing stock clears A."
        ));
    } else {
        title(
            ui,
            lang.pick("Target campuran", "Blend target"),
            lang.pick(
                "Pilih cara menghitung tonase dan isi batas mutu. Gunakan titik untuk desimal.",
                "Choose a tonnage mode and enter quality limits. Use a decimal point.",
            ),
        );
    }
    let f = &mut app.form;
    let mut changed = false;
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if app.piles.iter().any(|p| p.has_limits()) {
            let min: f64 = app
                .piles
                .iter()
                .map(|p| p.min_take() * f.basis.factor(p))
                .sum();
            let max: f64 = app
                .piles
                .iter()
                .map(|p| p.max_take() * f.basis.factor(p))
                .sum();
            ui.label(bold(
                format!(
                    "{}   {min:.2} – {max:.2} {}",
                    lang.pick("Batas pengambilan total", "Total allocation limits"),
                    f.basis.unit()
                ),
                15.,
            ));
        }
        ui.horizontal(|ui| {
            changed |= ui
                .selectable_value(
                    &mut f.maximum,
                    false,
                    lang.pick("Target tetap", "Fixed target"),
                )
                .changed();
            changed |= ui
                .selectable_value(
                    &mut f.maximum,
                    true,
                    lang.pick("Tonase maksimum", "Maximum tonnage"),
                )
                .changed();
            ui.separator();
            changed |= ui
                .selectable_value(
                    &mut f.basis,
                    Basis::Wet,
                    lang.pick("WMT · Basah", "WMT · Wet"),
                )
                .changed();
            changed |= ui
                .selectable_value(
                    &mut f.basis,
                    Basis::Dry,
                    lang.pick("DMT · Kering", "DMT · Dry"),
                )
                .changed();
        });
        let dry = f.basis == Basis::Dry;
        let columns = if f.maximum { 2 } else { 3 };
        ui.spacing_mut().text_edit_width = (ui.available_width() + 12.) / columns as f32 - 32.;
        ui.columns(columns, |cols| {
            if f.maximum {
                let stock: f64 = app
                    .piles
                    .iter()
                    .map(|p| p.tonase_basah_t * f.basis.factor(p))
                    .sum();
                cols[0].label(bold(
                    format!(
                        "{}   {stock:.2} {}",
                        lang.pick("Total stok", "Total stock"),
                        f.basis.unit()
                    ),
                    15.,
                ));
                cols[0].weak(lang.pick(
                    "Maksimum awal dihitung sebelum alokasi rit.",
                    "The initial maximum is calculated before trip allocation.",
                ));
            } else {
                let label = if dry {
                    lang.pick("Tonase kering (DMT)", "Dry tonnage (DMT)")
                } else {
                    lang.pick("Tonase basah (WMT)", "Wet tonnage (WMT)")
                };
                cols[0].label(bold(label, 15.));
                changed |= field(
                    &mut cols[0],
                    if dry { &mut f.dry } else { &mut f.wet },
                    lang.pick("Wajib", "Required"),
                    label,
                );
                let tolerance = lang.pick("Toleransi tonase (±%)", "Tonnage tolerance (±%)");
                cols[2].label(bold(tolerance, 15.));
                changed |= field(
                    &mut cols[2],
                    &mut f.tolerance,
                    lang.pick("Opsional", "Optional"),
                    tolerance,
                );
            }
            cols[1].label(bold(
                lang.pick("Kapasitas truk (WMT)", "Truck capacity (WMT)"),
                15.,
            ));
            changed |= field(
                &mut cols[1],
                &mut f.truck,
                if f.integer_trips {
                    lang.pick("Wajib", "Required")
                } else {
                    lang.pick("Opsional", "Optional")
                },
                lang.pick(
                    "Kapasitas truk untuk daftar muat",
                    "Truck capacity for the loading plan",
                ),
            );
        });
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(
                    &mut f.integer_trips,
                    lang.pick("Optimasi rit utuh", "Optimize whole trips"),
                )
                .on_hover_text(if dry && f.maximum {
                    lang.pick(
                        "Cari tonase kering terbesar yang lolos mutu.",
                        "Maximize dry tonnes within grade limits.",
                    )
                } else if dry {
                    lang.pick(
                        "Cari tonase kering terdekat yang lolos mutu.",
                        "Find the closest dry tonnage within grade limits.",
                    )
                } else if f.maximum {
                    lang.pick(
                        "Cari rit terbanyak yang lolos mutu.",
                        "Maximize full trips within grade limits.",
                    )
                } else {
                    lang.pick(
                        "Gunakan jumlah rit terdekat dengan target.",
                        "Use the nearest whole trip count.",
                    )
                })
                .changed();
            if !f.maximum {
                ui.separator();
                changed |= ui
                    .checkbox(
                        &mut f.minimize_cost,
                        lang.pick("Biaya minimum", "Minimize cost"),
                    )
                    .changed();
                let priced = app
                    .piles
                    .iter()
                    .filter(|p| p.cost_per_wmt.is_some())
                    .count();
                ui.weak(format!(
                    "{priced}/{} {}",
                    app.piles.len(),
                    lang.pick(
                        "tarif per WMT terisi · Edit di Data",
                        "rates per WMT entered · Edit in Data"
                    )
                ));
            }
        });
        ui.add_space(6.);
        ui.separator();
        let width = (ui.available_width() - 24.) / 3.;
        ui.spacing_mut().text_edit_width = width - 20.;
        Grid::new("target")
            .spacing([12., 10.])
            .min_col_width(width)
            .show(ui, |ui| {
                for label in [
                    "Parameter",
                    lang.pick("Batas (%)", "Limit (%)"),
                    lang.pick("Margin (poin %)", "Margin (percentage points)"),
                ] {
                    ui.label(bold(label, 15.));
                }
                ui.end_row();
                for (i, label) in [
                    "Al₂O₃ minimum",
                    lang.pick("R-SiO₂ maksimum", "R-SiO₂ maximum"),
                    lang.pick("Fe₂O₃ maksimum", "Fe₂O₃ maximum"),
                    lang.pick("Air maksimum", "Maximum moisture"),
                ]
                .iter()
                .enumerate()
                {
                    ui.label(*label);
                    changed |= field(
                        ui,
                        &mut f.limits[i],
                        if i < 2 {
                            lang.pick("Wajib", "Required")
                        } else {
                            lang.pick("Opsional", "Optional")
                        },
                        label,
                    );
                    changed |= field(ui, &mut f.margins[i], "0", &format!("Margin {label}"));
                    ui.end_row();
                }
            });
        ui.add_space(5.);
        ui.weak(lang.pick(
            "Margin menaikkan batas minimum dan menurunkan batas maksimum.",
            "Margins raise minimum limits and lower maximum limits.",
        ));
    });
    if changed {
        app.invalidate();
        app.dirty = true;
    }
    if let Some(message) = &app.error {
        ui.label(format!("⚠  {message}"));
    }
    ui.add_space(10.);
    ui.horizontal(|ui| {
        let back = if app.reference.is_some() {
            lang.pick("Kembali ke A", "Restore A")
        } else {
            "←   Data"
        };
        if ui
            .add(Button::new(bold(back, 15.)).min_size(vec2(0., 40.)))
            .clicked()
        {
            if app.reference.is_some() {
                app.restore_reference();
            } else {
                app.page = Page::Data;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let action = if app.reference.is_some() {
                lang.pick("Bandingkan A dan B", "Compare A and B")
            } else if app.form.maximum {
                lang.pick("Hitung maksimum   →", "Calculate maximum   →")
            } else {
                lang.pick("Hitung campuran   →", "Calculate blend   →")
            };
            if primary(ui, action).clicked() {
                app.calculate_and_record(App::history_dir().as_deref());
            }
        });
    });
}
