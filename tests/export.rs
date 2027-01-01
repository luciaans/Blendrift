use blendrift::{
    domain::{self, Output, Quality, Stockpile, Target},
    io::{ExportError, export, import},
};
use calamine::{Data, Reader, Xlsx, open_workbook};
use std::{fs, path::PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Report(PathBuf);

impl Report {
    fn new(
        piles: &[Stockpile],
        capacity: Option<f64>,
        margin: f64,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::localized(piles, capacity, margin, blendrift::Language::Id)
    }

    fn localized(
        piles: &[Stockpile],
        capacity: Option<f64>,
        margin: f64,
        lang: blendrift::Language,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let target = Target {
            minimize_cost: false,
            tolerance_pct: None,
            basis: domain::Basis::Wet,
            tonnes: 1000.,
            al_min: 47.,
            si_max: 6.,
            fe_max: None,
            water_max: None,
            margin: Quality {
                al: margin,
                ..Default::default()
            },
        };
        let blend = domain::optimize(piles, &target)?;
        let trips = capacity.map(|c| domain::trips(piles, &target, &blend.amounts, c));
        let out = Output {
            maximum: false,
            target,
            blend,
            capacity,
            trips,
        };
        let path = std::env::temp_dir().join(format!(
            "blendrift-export-{}-{:?}.xlsx",
            std::process::id(),
            std::thread::current().id()
        ));
        blendrift::io::export_in(&path, piles, &out, lang)?;
        Ok(Self(path))
    }
}
impl Drop for Report {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn laporan_maksimum_sebelum_rit() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    let mut target = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: domain::Basis::Wet,
        tonnes: 0.,
        al_min: 48.,
        si_max: 6.,
        fe_max: None,
        water_max: None,
        margin: Quality::default(),
    };
    let blend = domain::maximum(&piles, &target)?;
    target.tonnes = blend.wet_t;
    let out = Output {
        maximum: true,
        target,
        trips: Some(domain::trips(&piles, &target, &blend.amounts, 30.)),
        capacity: Some(30.),
        blend,
    };
    let report =
        Report(std::env::temp_dir().join(format!("blendrift-max-{}.xlsx", std::process::id())));
    blendrift::io::export_in(&report.0, &piles, &out, blendrift::Language::En)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(book.sheet_names(), ["Data", "Summary", "Optimization"]);
    let sheet = book.worksheet_range("Summary")?;
    assert_eq!(sheet[(3, 0)], "Wet maximum (t)");
    assert_eq!(sheet[(3, 1)], 1562.5);
    assert_eq!(sheet[(3, 5)], 1560.);
    assert_eq!(sheet[(21, 0)], "Maximum tonnage");
    let optimal = Output {
        trips: Some(domain::integer_trips(&piles, &target, 30., true)),
        ..out
    };
    let optimized = Report(report.0.with_extension("integer.xlsx"));
    blendrift::io::export_in(&optimized.0, &piles, &optimal, blendrift::Language::En)?;
    let mut book: Xlsx<_> = open_workbook(&optimized.0)?;
    let summary = book.worksheet_range("Summary")?;
    assert_eq!(summary[(13, 0)], "Optimal trips");
    assert_eq!(summary[(13, 1)], 1530.);
    assert_eq!(book.worksheet_range("Loading plan")?[(2, 5)], 18.);
    Ok(())
}

#[test]
fn excel_batas_ambil_tetap_saat_impor_ulang() -> TestResult {
    let piles = import("samples/limits.csv")?;
    let report = Report::new(&piles, Some(30.), 0.)?;
    let restored = import(&report.0)?;
    assert_eq!(restored[0].min_take_t, Some(500.));
    assert_eq!(restored[0].max_take_t, Some(700.));
    assert_eq!(restored[1].min_take_t, None);
    assert_eq!(restored[1].max_take_t, Some(600.));
    assert_eq!(restored[1].tonase_basah_t, 1000.);
    Ok(())
}

#[test]
fn biaya_excel() -> TestResult {
    let piles = import("samples/costs.csv")?;
    let target = Target {
        minimize_cost: true,
        tolerance_pct: None,
        basis: domain::Basis::Wet,
        tonnes: 1000.,
        al_min: 47.,
        si_max: 6.,
        fe_max: None,
        water_max: None,
        margin: Quality::default(),
    };
    let out = Output {
        maximum: false,
        target,
        blend: domain::optimize(&piles, &target)?,
        capacity: Some(30.),
        trips: Some(domain::integer_trips(&piles, &target, 30., false)),
    };
    let report =
        Report(std::env::temp_dir().join(format!("blendrift-cost-{}.xlsx", std::process::id())));
    export(&report.0, &piles, &out)?;
    assert_eq!(import(&report.0)?[1].cost_per_wmt, Some(20.));
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(book.worksheet_range("Ringkasan")?[(22, 1)], 12900.);
    assert_eq!(book.worksheet_range("Optimasi")?[(3, 10)], 13000.);
    let sheet = book.worksheet_range("Daftar muat")?;
    assert_eq!(sheet[(1, 10)], 6900.);
    assert_eq!(sheet[(2, 10)], 6000.);
    assert_eq!(sheet[(3, 10)], 12900.);
    Ok(())
}

#[test]
fn toleransi_menyaring_daftar_muat() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    for (pct, accepted) in [(0.5, false), (1., true)] {
        let target = Target {
            minimize_cost: false,
            tolerance_pct: Some(pct),
            basis: domain::Basis::Wet,
            tonnes: 1000.,
            al_min: 47.,
            si_max: 6.,
            fe_max: None,
            water_max: None,
            margin: Quality::default(),
        };
        let blend = domain::optimize(&piles, &target)?;
        let out = Output {
            maximum: false,
            target,
            capacity: Some(30.),
            trips: Some(domain::trips(&piles, &target, &blend.amounts, 30.)),
            blend,
        };
        let report = Report(std::env::temp_dir().join(format!(
            "blendrift-tolerance-{}-{pct}.xlsx",
            std::process::id()
        )));
        export(&report.0, &piles, &out)?;
        let mut book: Xlsx<_> = open_workbook(&report.0)?;
        assert_eq!(
            book.sheet_names().iter().any(|s| s == "Daftar muat"),
            accepted
        );
        let summary = book.worksheet_range("Ringkasan")?;
        assert_eq!(summary[(21, 1)], pct / 100.);
        assert!(summary[(15, 0)].to_string().contains(if accepted {
            "Tonase lolos"
        } else {
            "Tonase kurang"
        }));
    }
    Ok(())
}

#[test]
fn laporan_dmt_pakai_selisih_kering() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    let target = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: domain::Basis::Dry,
        tonnes: 850.,
        al_min: 47.,
        si_max: 6.,
        fe_max: None,
        water_max: None,
        margin: Quality::default(),
    };
    let blend = domain::optimize(&piles, &target)?;
    let out = Output {
        maximum: false,
        target,
        capacity: Some(30.),
        trips: Some(domain::trips(&piles, &target, &blend.amounts, 30.)),
        blend,
    };
    let report =
        Report(std::env::temp_dir().join(format!("blendrift-dmt-{}.xlsx", std::process::id())));
    blendrift::io::export_in(&report.0, &piles, &out, blendrift::Language::En)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    let s = book.worksheet_range("Summary")?;
    assert_eq!(s[(3, 0)], "Target (DMT)");
    assert_eq!(s[(3, 1)], 850.);
    assert_eq!(s[(3, 5)], 840.);
    assert_eq!(s[(3, 7)], -10.);
    assert_eq!(s[(13, 1)], 990.);
    assert_eq!(s[(13, 2)], 840.);
    assert_eq!(s[(13, 3)], -10.);
    assert_eq!(s[(13, 7)], 840. / 850.);
    let plan = book.worksheet_range("Loading plan")?;
    assert_eq!(plan[(5, 0)], "Target (DMT)");
    assert_eq!(plan[(5, 3)], -10.);
    Ok(())
}

#[test]
fn english_report_round_trip() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    let report = Report::localized(&piles, Some(30.), 0., blendrift::Language::En)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(
        book.sheet_names(),
        ["Data", "Summary", "Optimization", "Loading plan"]
    );
    let sheet = book.worksheet_range("Summary")?;
    assert_eq!(sheet[(13, 5)], "Pass");
    assert_eq!(sheet[(13, 1)], 990.);
    assert_eq!(book.worksheet_range("Loading plan")?[(2, 5)], 17.);
    assert_eq!(import(&report.0)?[0].nama, piles[0].nama);
    Ok(())
}

#[test]
fn laporan_rit_dan_impor_ulang() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    let report = Report::new(&piles, Some(30.), 0.)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(
        book.sheet_names(),
        ["Data", "Ringkasan", "Optimasi", "Daftar muat"]
    );
    let sheet = book.worksheet_range("Ringkasan")?;
    assert!(matches!(sheet[(1, 1)], Data::DateTime(_)));
    assert_eq!(sheet[(1, 3)], env!("CARGO_PKG_VERSION"));
    assert_eq!(sheet[(3, 1)], 1000.);
    assert_eq!(sheet[(3, 3)], 30.);
    assert_eq!(sheet[(13, 1)], 990.);
    assert_eq!(sheet[(13, 3)], -10.);
    assert_eq!(sheet[(13, 5)], "Lolos");
    assert_eq!(sheet[(13, 6)], 1010.);
    assert_eq!(sheet[(13, 7)], 0.99);
    assert_eq!(sheet[(6, 7)], "Lolos");
    assert_eq!(sheet[(8, 7)], "Tanpa batas");
    assert_eq!(sheet[(8, 6)], Data::Empty);
    for (row, expected) in [(6, "0.09"), (7, "0.54")] {
        let Data::Float(distance) = sheet[(row, 6)] else {
            panic!("Jarak harus numerik")
        };
        assert_eq!(format!("{distance:.2}"), expected);
    }
    let loads = book.worksheet_range("Daftar muat")?;
    assert_eq!(loads[(1, 5)], 16.);
    assert_eq!(loads[(2, 5)], 17.);
    assert_eq!(loads[(3, 2)], 990.);
    assert_eq!(loads[(1, 7)], 520.);
    assert_eq!(loads[(2, 7)], 490.);
    assert_eq!(loads[(3, 8)], 0.495);
    assert_eq!(loads[(5, 8)], 30.);
    let opt = book.worksheet_range("Optimasi")?;
    let Data::Float(a) = opt[(1, 2)] else {
        panic!("Tonase harus numerik")
    };
    assert_eq!(format!("{a:.2}"), "470.59");
    assert!((a - 8000. / 17.).abs() < 1e-6);
    let data = import(&report.0)?;
    assert_eq!(data.len(), 2);
    assert_eq!(data[1].id, "B");
    assert_eq!(data[1].kadar_air_pct, 20.);
    Ok(())
}

#[test]
fn margin_tanpa_truk_dan_teks_literal() -> TestResult {
    let mut piles = import("samples/stockpile.csv")?;
    piles[0].nama = "=1+2".into();
    let report = Report::new(&piles, None, 0.5)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(book.sheet_names().len(), 3);
    let sheet = book.worksheet_range("Ringkasan")?;
    assert_eq!(sheet[(6, 1)], 47.);
    assert_eq!(sheet[(6, 2)], 0.5);
    assert_eq!(sheet[(6, 3)], 47.5);
    assert_eq!(sheet[(8, 1)], Data::Empty);
    assert_eq!(book.worksheet_range("Optimasi")?[(1, 1)], "=1+2");
    assert_eq!(import(&report.0)?[0].nama, "=1+2");
    Ok(())
}

#[test]
fn daftar_gagal_tidak_diterbitkan() -> TestResult {
    let mut piles = import("samples/stockpile.csv")?;
    piles[0].tonase_basah_t = 480.;
    let report = Report::new(&piles, Some(250.), 0.)?;
    let mut book: Xlsx<_> = open_workbook(&report.0)?;
    assert_eq!(book.sheet_names().len(), 3);
    let sheet = book.worksheet_range("Ringkasan")?;
    assert_eq!(sheet[(13, 5)], "Tidak lolos");
    assert_eq!(sheet[(6, 7)], "Tidak lolos");
    assert!(matches!(sheet[(6,6)],Data::Float(v) if v<0.));
    Ok(())
}

#[test]
fn file_tidak_ditimpa() -> TestResult {
    let piles = import("samples/stockpile.csv")?;
    let report = Report::new(&piles, None, 0.)?;
    let before = fs::read(&report.0)?;
    let target = Target {
        minimize_cost: false,
        tolerance_pct: None,
        basis: domain::Basis::Wet,
        tonnes: 500.,
        al_min: 47.,
        si_max: 6.,
        fe_max: None,
        water_max: None,
        margin: Quality::default(),
    };
    let out = Output {
        maximum: false,
        target,
        blend: domain::optimize(&piles, &target)?,
        capacity: None,
        trips: None,
    };
    assert!(matches!(
        export(&report.0, &piles, &out),
        Err(ExportError::Exists)
    ));
    assert_eq!(before, fs::read(&report.0)?);
    assert!(matches!(
        export(&report.0.with_extension("csv"), &piles, &out),
        Err(ExportError::Extension)
    ));
    Ok(())
}
