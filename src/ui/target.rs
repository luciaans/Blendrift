use super::*;
use blendrift::domain::{Quality, Target};

#[derive(Default)]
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
            .desired_width(145.)
            .margin(vec2(10., 8.)),
    )
    .on_hover_text(label)
    .changed()
}

pub fn show(ui: &mut Ui, app: &mut App) {
    title(
        ui,
        "Target campuran",
        "Langkah 2 dari 3   /   Gunakan titik untuk desimal. Kosongkan batas yang tidak berlaku.",
    );
    let f = &mut app.form;
    let mut changed = false;
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label("Tonase basah (t)");
            changed |= field(ui, &mut f.wet, "Wajib", "Tonase basah");
            ui.add_space(18.);
            ui.label("Kapasitas truk (t)");
            changed |= field(
                ui,
                &mut f.truck,
                "Opsional",
                "Kapasitas truk untuk daftar muat",
            );
        });
        ui.add_space(6.);
        ui.separator();
        Grid::new("target")
            .spacing([30., 12.])
            .min_col_width((ui.available_width() - 62.) / 3.)
            .show(ui, |ui| {
                for label in ["Parameter", "Batas (%)", "Margin (poin %)"] {
                    ui.strong(label);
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
    }
    if let Some(message) = &app.error {
        ui.label(format!("⚠  {message}"));
    }
    ui.add_space(10.);
    ui.horizontal(|ui| {
        if ui.button("←   Data").clicked() {
            app.page = Page::Data;
        }
        if ui.add(primary("Hitung campuran   →")).clicked() {
            app.calculate();
        }
    });
}
