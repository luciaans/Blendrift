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
    Compare,
    History,
}

#[derive(Default)]
pub struct App {
    pub history: crate::history::History,
    pub lang: blendrift::Language,
    pub logo: Option<egui::TextureHandle>,
    pub page: Page,
    pub piles: Vec<Stockpile>,
    pub filename: String,
    pub form: Form,
    pub output: Option<Output>,
    pub reference: Option<(Form, Output)>,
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
    pub fn history_dir() -> Option<std::path::PathBuf> {
        Self::preference_dir().map(|dir| dir.join("history"))
    }

    fn preference_dir() -> Option<std::path::PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(|root| Path::new(&root).join("Blendrift"))
    }

    pub fn preferred_language() -> blendrift::Language {
        match Self::preference_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join("language.txt")).ok())
            .as_deref()
        {
            Some("en") => blendrift::Language::En,
            _ => blendrift::Language::Id,
        }
    }

    pub fn change_language(&mut self, lang: blendrift::Language) {
        self.lang = lang;
        self.notice = None;
        self.project_notice = None;
        self.export_notice = None;
        if self.error.is_some() {
            self.error = self.solve().err();
        }
    }

    pub fn invalidate(&mut self) {
        self.project_notice = None;
        self.stale = self.output.is_some();
        self.error = None;
        self.export_notice = None;
    }

    pub fn start_comparison(&mut self) {
        if !self.stale
            && self.reference.is_none()
            && let Some(out) = self.output.take()
        {
            self.reference = Some((self.form.clone(), out));
            self.export_notice = None;
            self.page = Page::Target;
        }
    }

    pub fn restore_reference(&mut self) {
        if let Some((form, out)) = self.reference.take() {
            self.invalidate();
            self.dirty |= self.form != form;
            self.form = form;
            self.show_trips = out.trips.is_some();
            self.output = Some(out);
            self.stale = false;
            self.page = Page::Result;
        }
    }

    pub fn load(&mut self, path: &Path) {
        let filename = path
            .file_name()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        match io::import(path) {
            Ok(piles) => {
                self.invalidate();
                self.reference = None;
                self.notice = None;
                self.filename = filename;
                self.piles = piles;
            }
            Err(e) => {
                if !self.dirty {
                    self.invalidate();
                    self.piles.clear();
                    self.reference = None;
                }
                self.notice = Some(format!("⚠  {filename} · {}", self.lang.import_error(&e)));
            }
        }
    }

    pub fn confirm_discard(&self) -> bool {
        !self.dirty
            || rfd::MessageDialog::new()
                .set_title(
                    self.lang
                        .pick("Perubahan belum disimpan", "Unsaved changes"),
                )
                .set_description(self.lang.pick(
                    "Lanjutkan dan buang perubahan yang belum disimpan?",
                    "Discard unsaved changes and continue?",
                ))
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
            return Err(self
                .lang
                .pick(
                    "Gunakan ekstensi .blendrift",
                    "Use the .blendrift extension.",
                )
                .into());
        }
        if self.piles.is_empty() {
            return Err(self
                .lang
                .pick("Impor data terlebih dahulu.", "Import data first.")
                .into());
        }
        domain::validate(&self.piles).map_err(|e| self.lang.domain_error(&e))?;
        let bytes = serde_json::to_vec_pretty(&Project {
            // Older builds must not silently ignore mandatory take limits.
            version: if self.form.minimize_cost
                || self.piles.iter().any(|p| p.cost_per_wmt.is_some())
            {
                5
            } else if !self.form.tolerance.trim().is_empty() {
                4
            } else if self.form.basis == domain::Basis::Dry {
                3
            } else if self.piles.iter().any(Stockpile::has_limits) {
                2
            } else {
                1
            },
            piles: self.piles.clone(),
            form: self.form.clone(),
        })
        .map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create_new(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                self.lang
                    .pick(
                        "Nama proyek sudah dipakai. Pilih nama baru.",
                        "Project already exists. Choose another name.",
                    )
                    .to_string()
            } else {
                format!(
                    "{} {e}",
                    self.lang
                        .pick("Gagal membuat proyek.", "Could not create project.")
                )
            }
        })?;
        if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(format!(
                "{} {e}",
                self.lang
                    .pick("Gagal menyimpan proyek.", "Could not save project.")
            ));
        }
        self.dirty = false;
        self.notice = None;
        Ok(())
    }

    pub fn open_project(&mut self, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| {
            format!(
                "{} {e}",
                self.lang
                    .pick("Gagal membaca proyek.", "Could not read project.")
            )
        })?;
        let project: Project = serde_json::from_slice(&bytes).map_err(|_| {
            self.lang.pick(
                "Berkas proyek tidak valid atau rusak.",
                "Invalid or damaged project file.",
            )
        })?;
        let supported = if project.form.minimize_cost
            || project.piles.iter().any(|p| p.cost_per_wmt.is_some())
        {
            project.version == 5
        } else if !project.form.tolerance.trim().is_empty() {
            project.version == 4
        } else if project.form.basis == domain::Basis::Dry {
            project.version == 3
        } else {
            project.version == 1
                || (project.version == 2 && project.piles.iter().any(Stockpile::has_limits))
        };
        if !supported || project.piles.is_empty() {
            return Err(self
                .lang
                .pick(
                    "Versi proyek tidak didukung atau data kosong.",
                    "Unsupported project version or empty data.",
                )
                .into());
        }
        domain::validate(&project.piles).map_err(|e| self.lang.domain_error(&e))?;
        *self = Self {
            lang: self.lang,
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

    pub fn calculate_and_record(&mut self, dir: Option<&Path>) {
        self.calculate();
        if !self.stale
            && let Some(out) = &self.output
        {
            self.history = Default::default();
            if let Err(e) = crate::history::save(dir, &self.filename, &self.piles, &self.form, out)
            {
                self.project_notice = Some(format!(
                    "⚠  {} {e}",
                    self.lang.pick(
                        "Hasil tersedia, tetapi gagal disimpan ke riwayat.",
                        "Result available, but history could not be saved."
                    )
                ));
            }
        }
    }

    pub fn calculate(&mut self) {
        self.invalidate();
        match self.solve() {
            Ok(output) => {
                self.show_trips = output.trips.is_some();
                self.output = Some(output);
                self.stale = false;
                self.page = if self.reference.is_some() {
                    Page::Compare
                } else {
                    Page::Result
                };
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn solve(&self) -> Result<Output, String> {
        let (mut target, capacity) = self.form.parse(self.lang)?;
        let maximum = self.form.maximum;
        let blend = if maximum {
            domain::maximum(&self.piles, &target)
        } else {
            domain::optimize(&self.piles, &target)
        }
        .map_err(|e| match e {
            domain::Error::Shortage(d) => format!(
                "{} {d:.2} {}",
                self.lang.pick("Stok kurang", "Stock shortfall"),
                target.basis.unit()
            ),
            other => ui::result::explain(other, self.lang),
        })?;
        if maximum {
            target.tonnes = target.basis.mass(&blend);
        }
        let trips = match capacity {
            Some(c) if self.form.integer_trips => {
                let plan = domain::integer_trips(&self.piles, &target, c, maximum)
                    .map_err(|e| self.lang.domain_error(&e))?;
                Some(Ok(plan))
            }
            _ => capacity.map(|c| domain::trips(&self.piles, &target, &blend.amounts, c)),
        };
        Ok(Output {
            maximum,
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
        let previous = self.lang;
        ui::draw(ui, self);
        if previous != self.lang
            && let Some(dir) = Self::preference_dir()
        {
            let saved = std::fs::create_dir_all(&dir)
                .and_then(|_| std::fs::write(dir.join("language.txt"), self.lang.pick("id", "en")));
            if saved.is_err() {
                self.project_notice = Some(
                    self.lang
                        .pick(
                            "⚠  Bahasa hanya berlaku untuk sesi ini.",
                            "⚠  Language preference applies to this session only.",
                        )
                        .into(),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> App {
        let mut app = App::default();
        app.load(Path::new("samples/stockpile.csv"));
        app.form.wet = "1000".into();
        app.form.limits[0] = "47".into();
        app.form.limits[1] = "6".into();
        app
    }

    #[test]
    fn biaya_proyek_dan_riwayat() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "blendrift-cost-{}",
            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        std::fs::create_dir(&dir)?;
        let file = dir.join("test.blendrift");
        let mut app = example();
        app.piles = blendrift::io::import("samples/costs.csv")?;
        app.form.minimize_cost = true;
        app.save_project(&file)?;
        app.open_project(&file)?;
        assert!(app.form.minimize_cost);
        app.calculate_and_record(Some(&dir));
        let history = crate::history::History::load(Some(&dir));
        let entry = history
            .entries
            .first()
            .and_then(Option::as_ref)
            .ok_or("missing cost history")?;
        assert!(entry.output.target.minimize_cost);
        assert_eq!(entry.output.blend.cost(&entry.piles), Some(13000.));
        app.form.maximum = true;
        assert!(!app.solve()?.target.minimize_cost);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn toleransi_proyek_dan_riwayat() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "blendrift-tolerance-{}",
            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        std::fs::create_dir(&dir)?;
        let file = dir.join("tolerance.blendrift");
        let mut app = example();
        app.form.truck = "30".into();
        app.form.tolerance = "0.5".into();
        app.save_project(&file)?;
        app.open_project(&file)?;
        app.calculate_and_record(Some(&dir));
        let history = crate::history::History::load(Some(&dir));
        let out = &history
            .entries
            .first()
            .and_then(Option::as_ref)
            .ok_or("missing history")?
            .output;
        assert_eq!(out.target.tolerance_pct, Some(0.5));
        assert!(matches!(&out.trips, Some(Ok(p)) if p.passed && !out.target.accepts(p)));
        app.form.maximum = true;
        assert_eq!(app.solve()?.target.tolerance_pct, None);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn dmt_proyek_dan_riwayat() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "blendrift-dry-{}",
            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        std::fs::create_dir(&dir)?;
        let mut app = App::default();
        app.open_project(Path::new("samples/Dry.blendrift"))?;
        let file = dir.join("dry.blendrift");
        app.save_project(&file)?;
        app.open_project(&file)?;
        assert_eq!(app.form.basis, domain::Basis::Dry);
        app.calculate_and_record(Some(&dir));
        let history = crate::history::History::load(Some(&dir));
        let out = &history
            .entries
            .first()
            .and_then(Option::as_ref)
            .ok_or("missing DMT result")?
            .output;
        assert_eq!(out.target.basis, domain::Basis::Dry);
        assert_eq!(out.target.tonnes, 850.);
        assert!(matches!(&out.trips,Some(Ok(plan)) if plan.delta_t == -1.));
        app.start_comparison();
        app.form.basis = domain::Basis::Wet;
        app.calculate();
        assert!(
            app.page == Page::Compare
                && app
                    .output
                    .as_ref()
                    .is_some_and(|o| o.target.tonnes == 1000.)
        );
        app.restore_reference();
        app.form.maximum = true;
        app.calculate();
        assert!(
            app.output
                .as_ref()
                .is_some_and(|o| o.target.tonnes == 1700. && o.blend.wet_t == 2000.)
        );
        for file in std::fs::read_dir(&dir)? {
            std::fs::remove_file(file?.path())?;
        }
        std::fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn maksimum_proyek_riwayat_dan_perbandingan() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "blendrift-max-{}",
            time::OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        std::fs::create_dir(&dir)?;
        let path = dir.join("max.blendrift");
        let mut app = App::default();
        app.open_project(Path::new("samples/Maximum.blendrift"))?;
        app.save_project(&path)?;
        app.open_project(&path)?;
        assert!(app.form.maximum);
        app.calculate_and_record(Some(&dir));
        let history = crate::history::History::load(Some(&dir));
        let entry = history
            .entries
            .first()
            .and_then(Option::as_ref)
            .ok_or("missing maximum")?;
        assert!(entry.output.maximum);
        assert_eq!(entry.output.target.tonnes, 1562.5);
        assert!(
            matches!(&entry.output.trips, Some(Ok(plan)) if plan.counts == [33,19] && !plan.passed)
        );
        app.start_comparison();
        app.form.maximum = false;
        app.form.wet = "1000".into();
        app.calculate();
        assert!(app.page == Page::Compare && app.output.as_ref().is_some_and(|b| !b.maximum));
        app.restore_reference();
        assert!(app.form.maximum && app.output.as_ref().is_some_and(|a| a.maximum));
        app.form.integer_trips = true;
        let integer_path = dir.join("integer.blendrift");
        app.save_project(&integer_path)?;
        app.open_project(&integer_path)?;
        app.calculate_and_record(Some(&dir));
        let history = crate::history::History::load(Some(&dir));
        assert!(
            history
                .entries
                .iter()
                .flatten()
                .any(|e| matches!(&e.output.trips,
            Some(Ok(p)) if p.optimized && p.passed && p.counts == [33,18]))
        );
        app.form.truck.clear();
        app.calculate();
        assert!(app.error.is_some() && app.stale);
        for file in std::fs::read_dir(&dir)? {
            std::fs::remove_file(file?.path())?;
        }
        std::fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn proyek_dengan_batas_ambil() -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("blendrift-limits-{}.blendrift", std::process::id()));
        let mut app = example();
        app.load(Path::new("samples/limits.csv"));
        app.save_project(&path)?;
        app.open_project(&path)?;
        std::fs::remove_file(path)?;
        assert_eq!(app.piles[0].min_take(), 500.);
        assert_eq!(app.piles[1].max_take(), 600.);
        app.calculate();
        assert!(app.output.is_some_and(|o| o.blend.amounts == [500., 500.]));
        Ok(())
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
        app.load(Path::new("samples/stockpile.csv"));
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
    fn bandingkan_sandai_dan_pulihkan_acuan() -> Result<(), String> {
        let mut app = App::default();
        app.open_project(Path::new("samples/Sandai.blendrift"))?;
        app.calculate();
        app.start_comparison();
        assert!(app.reference.is_some() && app.page == Page::Target);
        app.form.margins[0] = "10".into();
        app.calculate();
        assert!(app.error.is_some() && app.output.is_none());
        app.form.margins = ["0.05", "0.05", "", "0.05"].map(String::from);
        app.calculate();
        assert!(app.page == Page::Compare);
        assert!(
            matches!(&app.output, Some(Output {trips: Some(Ok(plan)), ..}) if plan.passed && plan.counts == [24,27,19])
        );
        let ctx = egui::Context::default();
        ui::configure(&ctx);
        let render = |app: &mut App| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| ui::draw(ui, app));
            out.textures_delta.clear();
            out.shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let summary = render(&mut app);
        for expected in [
            "15.001429",
            "14.946714",
            "-0.054714",
            "+420.00",
            "Tidak lolos",
            "Lolos",
        ] {
            assert!(summary.contains(expected), "{expected}");
        }
        app.form.truck.clear();
        app.calculate();
        app.change_language(blendrift::Language::En);
        let mixed = render(&mut app);
        assert!(mixed.contains("Trip data is incomplete") && mixed.contains("742.90"));
        app.restore_reference();
        assert!(app.reference.is_none() && app.page == Page::Result);
        assert_eq!(app.form.truck, "30");
        assert!(
            matches!(&app.output,Some(Output{trips:Some(Ok(plan)),..}) if !plan.passed && plan.counts == [25,13,32])
        );
        app.start_comparison();
        app.load(Path::new("samples/stockpile.csv"));
        assert!(app.reference.is_none());
        Ok(())
    }

    #[test]
    fn bahasa_proyek_dan_validasi() -> Result<(), String> {
        let mut app = App::default();
        app.change_language(blendrift::Language::En);
        app.open_project(Path::new("samples/Sandai.blendrift"))?;
        assert_eq!(app.lang, blendrift::Language::En);
        app.form.wet = "bad".into();
        app.calculate();
        assert!(
            app.error
                .as_deref()
                .is_some_and(|e| e.contains("Tonnage must be a number"))
        );
        app.change_language(blendrift::Language::Id);
        assert!(
            app.error
                .as_deref()
                .is_some_and(|e| e.contains("Tonase harus berupa angka"))
        );
        assert_eq!(app.form.wet, "bad");
        Ok(())
    }

    #[test]
    fn switch_bahasa_mempertahankan_hasil() {
        use blendrift::Language;
        use egui::{Event, Modifiers, PointerButton, Shape};
        let mut app = example();
        app.form.truck = "30".into();
        app.calculate();
        let ctx = egui::Context::default();
        ui::configure(&ctx);
        let render = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1100., 700.),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| ui::draw(ui, app),
            );
            out.textures_delta.clear();
            out.shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + egui::vec2(5., 5.)))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        for (code, lang, heading, dark) in [
            ("English", Language::En, "Blend results", false),
            ("theme", Language::En, "Blend results", true),
            ("Bahasa Indonesia", Language::Id, "Hasil campuran", true),
            ("theme", Language::Id, "Hasil campuran", false),
        ] {
            render(&mut app, vec![]);
            let Some(button) = ctx.read_response(egui::Id::unique(code)) else {
                panic!("Missing {code}")
            };
            let pos = button.rect.center();
            for pressed in [true, false] {
                render(
                    &mut app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            assert_eq!(app.lang, lang);
            assert!(render(&mut app, vec![]).iter().any(|(s, _)| s == heading));
            assert_eq!(ctx.theme() == egui::Theme::Dark, dark);
            assert!(app.page == Page::Result && !app.stale && app.show_trips);
            assert!(
                matches!(&app.output, Some(Output {trips: Some(Ok(plan)),..}) if plan.counts == [16,17])
            );
        }
    }

    #[test]
    fn sandai_selisih_air_tetap_terlihat() {
        let mut app = App::default();
        app.load(Path::new("samples/sandai.csv"));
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
            assert!(app.form.parse(app.lang).is_err());
        }
        app.form.truck.clear();
        app.form.margins[2] = "0.5".into();
        assert!(app.form.parse(app.lang).is_err());
        app.form.limits[2] = "12".into();
        assert!(app.form.parse(app.lang).is_ok());
    }
}
