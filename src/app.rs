use crate::ui::{self, target::Form};
use blendrift::{
    domain::{self, Output, Stockpile},
    io,
};
use eframe::egui;
use std::path::Path;

#[derive(serde::Serialize, serde::Deserialize)]
struct Project {
    version: u32,
    piles: Vec<Stockpile>,
    form: Form,
}

#[derive(Default, PartialEq, Copy, Clone)]
pub enum Page {
    #[default]
    Data,
    Target,
    Result,
}

#[derive(Default)]
pub struct App {
    pub logo: Option<egui::TextureHandle>,
    pub page: Page,
    pub piles: Vec<Stockpile>,
    pub filename: String,
    pub form: Form,
    pub output: Option<Output>,
    pub stale: bool,
    pub show_trips: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub export_notice: Option<String>,
    pub project_notice: Option<String>,
    pub dirty: bool,
    pub edit: Option<ui::data::Edit>,
}

impl App {
    pub fn invalidate(&mut self) {
        self.project_notice = None;
        self.stale = self.output.is_some();
        self.error = None;
        self.export_notice = None;
    }

    pub fn load(&mut self, path: &Path) {
        let filename = path
            .file_name()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        match io::import(path) {
            Ok(piles) => {
                self.invalidate();
                self.notice = None;
                self.filename = filename;
                self.piles = piles;
            }
            Err(e) => {
                if !self.dirty {
                    self.invalidate();
                    self.piles.clear();
                }
                self.notice = Some(format!("⚠  {filename} · {e}"));
            }
        }
    }

    pub fn confirm_discard(&self) -> bool {
        !self.dirty
            || rfd::MessageDialog::new()
                .set_title("Perubahan belum disimpan")
                .set_description("Lanjutkan dan buang perubahan yang belum disimpan?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    pub fn save_project(&mut self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("blendrift"))
        {
            return Err("Gunakan ekstensi .blendrift".into());
        }
        if self.piles.is_empty() {
            return Err("Impor data terlebih dahulu.".into());
        }
        domain::validate(&self.piles).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(&Project {
            version: 1,
            piles: self.piles.clone(),
            form: self.form.clone(),
        })
        .map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create_new(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Nama proyek sudah dipakai. Pilih nama baru.".to_string()
            } else {
                format!("Gagal membuat proyek. {e}")
            }
        })?;
        if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(format!("Gagal menyimpan proyek. {e}"));
        }
        self.dirty = false;
        self.notice = None;
        Ok(())
    }

    pub fn open_project(&mut self, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Gagal membaca proyek. {e}"))?;
        let project: Project =
            serde_json::from_slice(&bytes).map_err(|_| "Berkas proyek tidak valid atau rusak.")?;
        if project.version != 1 || project.piles.is_empty() {
            return Err("Versi proyek tidak didukung atau data kosong.".into());
        }
        domain::validate(&project.piles).map_err(|e| e.to_string())?;
        *self = Self {
            logo: self.logo.take(),
            filename: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            piles: project.piles,
            form: project.form,
            ..Default::default()
        };
        Ok(())
    }

    pub fn calculate(&mut self) {
        self.invalidate();
        match self.solve() {
            Ok(output) => {
                self.show_trips = output.trips.is_some();
                self.output = Some(output);
                self.stale = false;
                self.page = Page::Result;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn solve(&self) -> Result<Output, String> {
        let (target, capacity) = self.form.parse()?;
        let blend = domain::optimize(&self.piles, &target).map_err(ui::result::explain)?;
        let trips = capacity.map(|c| domain::trips(&self.piles, &target, &blend.amounts, c));
        Ok(Output {
            target,
            blend,
            capacity,
            trips,
        })
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.input(|i| i.viewport().close_requested()) && !self.confirm_discard() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        ui::draw(ui, self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> App {
        let mut app = App::default();
        app.load(Path::new("contoh/stockpile.csv"));
        app.form.wet = "1000".into();
        app.form.limits[0] = "47".into();
        app.form.limits[1] = "6".into();
        app
    }

    #[test]
    fn proyek_putar_balik_dan_gagal_buka() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("blendrift-{}.blendrift", std::process::id()));
        let mut app = example();
        app.form.margins[0] = "0.5".into();
        app.form.truck = "30".into();
        app.piles[0].nama = "Uji • A".into();
        app.dirty = true;
        app.save_project(&path)?;
        assert!(!app.dirty);
        app.form.wet.clear();
        assert!(app.save_project(&path).is_err());
        app.open_project(&path)?;
        assert_eq!(app.piles[0].nama, "Uji • A");
        assert_eq!(app.form.wet, "1000");
        assert_eq!(app.form.truck, "30");
        assert_eq!(app.form.margins[0], "0.5");
        assert!(app.output.is_none());
        app.calculate();
        assert!(app.output.is_some());
        let valid = std::fs::read_to_string(&path)?;
        for bad in [
            "{".into(),
            valid.replace("\"version\": 1", "\"version\": 2"),
            valid.replace("\"id\": \"B\"", "\"id\": \"A\""),
        ] {
            std::fs::write(&path, bad)?;
            assert!(app.open_project(&path).is_err());
            assert!(app.output.is_some() && app.piles[1].id == "B");
        }
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn alur_layar_dan_hasil_kedaluwarsa() {
        let ctx = egui::Context::default();
        ui::configure(&ctx);
        let render = |app: &mut App| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100., 700.),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| ui::draw(ui, app));
            // Tes tanpa GPU tidak mengunggah tekstur ke renderer.
            output.textures_delta.clear();
            assert!(!output.shapes.is_empty());
        };
        render(&mut App::default());
        let mut app = example();
        render(&mut app);
        app.page = Page::Target;
        app.form.truck = "30".into();
        render(&mut app);
        app.calculate();
        assert!(app.page == Page::Result && app.show_trips && !app.stale);
        assert!(
            matches!(&app.output, Some(Output { trips: Some(Ok(plan)), .. }) if plan.counts == [16,17])
        );
        render(&mut app);
        ctx.set_theme(egui::Theme::Dark);
        app.show_trips = false;
        render(&mut app);
        app.load(Path::new("salah.xls"));
        assert!(app.stale && app.piles.is_empty() && app.notice.is_some());
        render(&mut app);
        app.load(Path::new("contoh/stockpile.csv"));
        app.form.wet = "1e308".into();
        app.calculate();
        assert!(app.stale && app.error.is_some());
        app.form.wet = "1000".into();
        app.calculate();
        assert!(!app.stale && app.error.is_none() && app.notice.is_none());
        assert!(
            matches!(&app.output, Some(Output { trips: Some(Ok(plan)), .. }) if plan.counts == [16,17])
        );
    }

    #[test]
    fn sandai_selisih_air_tetap_terlihat() {
        let mut app = App::default();
        app.load(Path::new("contoh/sandai.csv"));
        app.form.wet = "2100".into();
        app.form.limits = ["50", "5.5", "", "15"].map(String::from);
        app.form.truck = "30".into();
        app.calculate();
        let ctx = egui::Context::default();
        ui::configure(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| ui::draw(ui, &mut app));
        output.textures_delta.clear();
        for expected in [
            "15.001429%",
            "≤ 15.000000%",
            "Air berlebih 0.001429 poin persen",
        ] {
            assert!(
                output.shapes.iter().any(
                    |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == expected)
                ),
                "{expected}"
            );
        }
    }

    #[test]
    fn target_tanpa_truk_dan_diagnosis() {
        let mut app = example();
        app.calculate();
        assert!(app.output.as_ref().is_some_and(|out| out.trips.is_none()));
        app.page = Page::Target;
        app.form.limits[0] = "51".into();
        app.calculate();
        assert!(app.stale && app.page == Page::Target);
        assert!(
            app.error
                .as_ref()
                .is_some_and(|e| e.contains("Al₂O₃ kurang 1.00"))
        );
    }

    #[test]
    fn input_tidak_valid_ditolak() {
        let mut app = example();
        for bad in ["0", "-1", "NaN", "12,5", "inf"] {
            app.form.truck = bad.into();
            assert!(app.form.parse().is_err());
        }
        app.form.truck.clear();
        app.form.margins[2] = "0.5".into();
        assert!(app.form.parse().is_err());
        app.form.limits[2] = "12".into();
        assert!(app.form.parse().is_ok());
    }
}
