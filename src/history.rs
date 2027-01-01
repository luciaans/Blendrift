use crate::ui::target::Form;
use blendrift::{
    Language,
    domain::{self, Output, Stockpile},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    date: String,
    source: String,
    piles: Vec<Stockpile>,
    form: Form,
    amounts: Vec<f64>,
    loading: Option<(Vec<u64>, bool)>,
}

fn directory(dir: Option<&Path>) -> io::Result<&Path> {
    dir.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
}

pub fn save(
    dir: Option<&Path>,
    source: &str,
    piles: &[Stockpile],
    form: &Form,
    out: &Output,
) -> io::Result<()> {
    let dir = directory(dir)?;
    fs::create_dir_all(dir)?;
    let now = OffsetDateTime::now_utc();
    let (year, month, day) = now.to_calendar_date();
    let (h, m, s) = now.to_hms();
    let record = Record {
        date: format!(
            "{year}-{:02}-{day:02}  {h:02}:{m:02}:{s:02} UTC",
            month as u8
        ),
        source: source.into(),
        piles: piles.to_vec(),
        form: form.clone(),
        amounts: out.blend.amounts.clone(),
        loading: out
            .trips
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(|p| (p.counts.clone(), p.passed)),
    };
    let bytes = serde_json::to_vec(&record)?;
    let path = dir.join(format!(
        "{}-{}.json",
        now.unix_timestamp_nanos(),
        std::process::id()
    ));
    let mut file = fs::File::create_new(&path)?;
    if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

pub struct Entry {
    pub date: String,
    pub source: String,
    pub piles: Vec<Stockpile>,
    pub output: Output,
    pub expanded: bool,
    pub show_trips: bool,
}

impl Entry {
    fn read(path: &Path) -> Option<Self> {
        let r: Record = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        let (mut target, capacity) = r.form.parse(Language::Id).ok()?;
        // Reuse the saved allocation. Another optimal solution may have different amounts.
        let blend = domain::blend(&r.piles, &r.amounts).ok()?;
        if r.piles.iter().zip(&r.amounts).any(|(p, &x)| !p.allows(x)) {
            return None;
        }
        if r.form.maximum {
            target.tonnes = target.basis.mass(&blend);
        }
        target.validate().ok()?;
        if target.minimize_cost {
            blend.cost(&r.piles)?;
        }
        if (target.basis.mass(&blend) - target.tonnes).abs() > 1e-6
            || !domain::gaps(&target, blend.quality).is_empty()
        {
            return None;
        }
        let trips = if r.form.integer_trips {
            let counts = r.loading.as_ref()?.0.clone();
            Some(Ok(domain::restore_integer_trips(
                &r.piles,
                &target,
                capacity?,
                r.form.maximum,
                counts,
            )
            .ok()?))
        } else {
            capacity.map(|c| domain::trips(&r.piles, &target, &r.amounts, c))
        };
        let plan = trips.as_ref().and_then(|r| r.as_ref().ok());
        if plan.map(|p| (&p.counts, p.passed))
            != r.loading.as_ref().map(|(counts, passed)| (counts, *passed))
        {
            return None;
        }
        Some(Self {
            expanded: false,
            date: r.date,
            source: r.source,
            piles: r.piles,
            show_trips: plan.is_some(),
            output: Output {
                maximum: r.form.maximum,
                target,
                capacity,
                blend,
                trips,
            },
        })
    }
}

const PAGE_SIZE: usize = 10;

#[derive(Default)]
pub struct History {
    paths: Vec<PathBuf>,
    pub entries: Vec<Option<Entry>>,
    pub page: usize,
    pub error: Option<String>,
}

impl History {
    pub fn load(dir: Option<&Path>) -> Self {
        let list = directory(dir).and_then(|dir| {
            fs::create_dir_all(dir)?;
            fs::read_dir(dir)?
                .map(|item| item.map(|f| f.path()))
                .collect::<io::Result<Vec<_>>>()
        });
        let mut history = Self::default();
        match list {
            Ok(mut paths) => {
                paths.retain(|p| p.extension().is_some_and(|ext| ext == "json"));
                paths.sort_unstable_by(|a, b| b.cmp(a));
                history.paths = paths;
                history.open_page(0);
            }
            Err(e) => history.error = Some(e.to_string()),
        }
        history
    }

    pub fn pages(&self) -> usize {
        self.paths.len().div_ceil(PAGE_SIZE)
    }

    pub fn open_page(&mut self, page: usize) {
        self.page = page;
        self.entries = self
            .paths
            .iter()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .map(|p| Entry::read(p))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;

    #[test]
    fn riwayat_sandai_tetap_utuh_setelah_input_berubah() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!(
            "blendrift-history-{}",
            OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        fs::create_dir(&dir)?;
        let mut app = App::default();
        app.open_project(Path::new("samples/Sandai.blendrift"))?;
        app.calculate_and_record(Some(&dir));
        app.form.margins = ["0.05", "0.05", "", "0.05"].map(String::from);
        app.calculate_and_record(Some(&dir));
        app.form.wet = "bad".into();
        app.calculate_and_record(Some(&dir));
        assert!(app.error.is_some());
        app.piles.clear();
        let history = History::load(Some(&dir));
        assert_eq!(history.entries.len(), 2);
        for (entry, expected, passed) in [
            (&history.entries[0], [24, 27, 19], true),
            (&history.entries[1], [25, 13, 32], false),
        ] {
            let entry = entry.as_ref().ok_or("missing record")?;
            assert!(entry.date.ends_with("UTC"));
            assert_eq!(entry.source, "Sandai.blendrift");
            assert_eq!(entry.output.target.tonnes, 2100.);
            assert!(
                matches!(&entry.output.trips, Some(Ok(plan)) if plan.counts == expected && plan.passed == passed)
            );
        }
        let path = &history.paths[0];
        let mut record: Record = serde_json::from_slice(&fs::read(path)?)?;
        record.amounts.clear();
        fs::write(path, serde_json::to_vec(&record)?)?;
        let history = History::load(Some(&dir));
        assert!(history.entries[0].is_none() && history.entries[1].is_some());
        for path in history.paths {
            fs::remove_file(path)?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn gagal_menyimpan_riwayat_tidak_menghapus_hasil() -> Result<(), String> {
        let mut app = App::default();
        app.open_project(Path::new("samples/Sandai.blendrift"))?;
        app.calculate_and_record(None);
        assert!(app.project_notice.is_some() && app.output.is_some() && !app.stale);
        Ok(())
    }
}
