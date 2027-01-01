use super::*;
use blendrift::domain::{Quality, Target};

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Form {
    pub wet: String,
    pub limits: [String; 4],
    pub margins: [String; 4],
    pub truck: String,
}

fn number(text: &str, label: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("{label} harus berupa angka. Gunakan titik untuk desimal."))
}

impl Form {
    pub fn parse(&self) -> Result<(Target, Option<f64>), String> {
        let optional =
            |s: &str, label| (!s.trim().is_empty()).then(|| number(s, label)).transpose();
        let margin = |i: usize| -> Result<f64, String> {
            let v = optional(&self.margins[i], "Margin")?.unwrap_or_default();
            if v != 0. && self.limits[i].trim().is_empty() {
                return Err("Isi batas mutu sebelum menambahkan margin.".into());
            }
            Ok(v)
        };
        let target = Target {
            wet_t: number(&self.wet, "Tonase")?,
            al_min: number(&self.limits[0], "Al₂O₃")?,
            si_max: number(&self.limits[1], "R-SiO₂")?,
            fe_max: optional(&self.limits[2], "Fe₂O₃")?,
            water_max: optional(&self.limits[3], "Kadar air")?,
            margin: Quality {
                al: margin(0)?,
                si: margin(1)?,
                fe: margin(2)?,
                water: margin(3)?,
            },
        };
        let truck = optional(&self.truck, "Kapasitas truk")?;
        if truck.is_some_and(|v| v <= 0.) {
            return Err("Kapasitas truk harus positif.".into());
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
    title(
        ui,
        "Target campuran",
        "Isi tonase dan batas mutu. Gunakan titik untuk desimal.",
    );
    let f = &mut app.form;
    let mut changed = false;
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().text_edit_width = (ui.available_width() - 12.) / 2. - 20.;
        ui.columns(2, |cols| {
            cols[0].label(bold("Tonase basah (t)", 15.));
            changed |= field(&mut cols[0], &mut f.wet, "Wajib", "Tonase basah");
            cols[1].label(bold("Kapasitas truk (t)", 15.));
            changed |= field(
                &mut cols[1],
                &mut f.truck,
                "Opsional",
                "Kapasitas truk untuk daftar muat",
            );
        });
        ui.add_space(6.);
        ui.separator();
        let width = (ui.available_width() - 24.) / 3.;
        ui.spacing_mut().text_edit_width = width - 20.;
        Grid::new("target")
            .spacing([12., 12.])
            .min_col_width(width)
            .show(ui, |ui| {
                for label in ["Parameter", "Batas (%)", "Margin (poin %)"] {
                    ui.label(bold(label, 15.));
                }
                ui.end_row();
                for (i, label) in [
                    "Al₂O₃ minimum",
                    "R-SiO₂ maksimum",
                    "Fe₂O₃ maksimum",
                    "Air maksimum",
                ]
                .iter()
                .enumerate()
                {
                    ui.label(*label);
                    changed |= field(
                        ui,
                        &mut f.limits[i],
                        if i < 2 { "Wajib" } else { "Opsional" },
                        label,
                    );
                    changed |= field(ui, &mut f.margins[i], "0", &format!("Margin {label}"));
                    ui.end_row();
                }
            });
        ui.add_space(5.);
        ui.weak("Margin menaikkan batas minimum dan menurunkan batas maksimum.");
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
        if ui
            .add(Button::new(bold("←   Data", 15.)).min_size(vec2(0., 40.)))
            .clicked()
        {
            app.page = Page::Data;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if primary(ui, "Hitung campuran   →").clicked() {
                app.calculate();
            }
        });
    });
}
