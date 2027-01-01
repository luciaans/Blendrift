use blendrift::io::{ImportError, import};
use rust_xlsxwriter::{Format, Formula, Workbook};
use std::{fs, io::Write, path::PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const HEADER: &str = "id,nama,tonase_basah_t,kadar_air_pct,al2o3_pct,rsio2_pct,fe2o3_pct";

struct Fixture(PathBuf);

impl Fixture {
    fn new(ext: &str, bytes: &[u8]) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "blendrift-{}-{:?}.{ext}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut file = fs::File::create_new(&path)?;
        let fixture = Self(path);
        file.write_all(bytes)?;
        Ok(fixture)
    }

    fn check_error(&self, row: usize, column: &str) {
        let result = import(&self.0);
        assert!(
            matches!(&result,Err(ImportError::Cell{row:r,column:c,reason}) if *r==row && c==column && !reason.is_empty()),
            "{result:?}"
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn csv_kolom_acak_dan_input_utuh() -> TestResult {
    let bytes="\u{feff}nama,id,tonase_basah_t,kadar_air_pct,al2o3_pct,rsio2_pct,fe2o3_pct\r\n\"A, satu\",01,12.5,0,45,5,9\r\n".as_bytes();
    let f = Fixture::new("CSV", bytes)?;
    let data = import(&f.0)?;
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].id, "01");
    assert_eq!(data[0].nama, "A, satu");
    assert_eq!(data[0].tonase_basah_t, 12.5);
    assert_eq!(fs::read(&f.0)?, bytes);
    Ok(())
}

#[test]
fn csv_biaya() -> TestResult {
    for bad in ["-1", "inf", "NaN", "abc"] {
        let s = format!("{HEADER},cost_per_wmt\nA,A,10,10,50,4,10,{bad}");
        Fixture::new("csv", s.as_bytes())?.check_error(2, "cost_per_wmt");
    }
    Ok(())
}

#[test]
fn csv_batas_ambil_opsional() -> TestResult {
    for (min, max, field) in [
        ("-1", "", "min_take_t"),
        ("1", "0", "min_take_t"),
        ("", "11", "max_take_t"),
        ("", "NaN", "max_take_t"),
        ("abc", "", "min_take_t"),
    ] {
        let input = format!("{HEADER},min_take_t,max_take_t\nA,A,10,10,50,4,10,{min},{max}");
        Fixture::new("csv", input.as_bytes())?.check_error(2, field);
    }
    let input = format!("{HEADER},max_take_t\nA,A,10,10,50,4,10,0");
    let file = Fixture::new("csv", input.as_bytes())?;
    let p = import(&file.0)?;
    assert_eq!(p[0].min_take_t, None);
    assert_eq!(p[0].max_take_t, Some(0.));
    Ok(())
}

#[test]
fn csv_total_stok_melampaui_rentang() -> TestResult {
    let input = format!("{HEADER}\nA,A,1e308,10,50,4,10\nB,B,1e308,20,44,7,12");
    Fixture::new("csv", input.as_bytes())?.check_error(3, "tonase_basah_t");
    Ok(())
}

#[test]
fn csv_nomor_baris_fisik() -> TestResult {
    for (row, col) in [
        ("A,B,1,0,40,4,10", "id"),
        (",B,1,0,40,4,10", "id"),
        ("B,B,-1,0,40,4,10", "tonase_basah_t"),
        ("B,B,1,100,40,4,10", "kadar_air_pct"),
        ("B,B,1,0,\"12,5\",4,10", "al2o3_pct"),
        ("B,B,1,0,12,5,4,10", "8"),
        ("B,B,1,0,40,4", "fe2o3_pct"),
        ("B,B,1,0,40,NaN,10", "rsio2_pct"),
        ("B,B,1,0,90,4,10", "al2o3_pct + rsio2_pct + fe2o3_pct"),
    ] {
        let input = format!("{HEADER}\r\nA,\"Nama\r\npanjang\",1,0,45,5,9\r\n\r\n{row}");
        Fixture::new("csv", input.as_bytes())?.check_error(5, col);
    }
    Ok(())
}

#[test]
fn csv_judul_dan_data_wajib() -> TestResult {
    for header in [HEADER.replace("nama", "Nama"), format!("{HEADER},nama")] {
        Fixture::new("csv", header.as_bytes())?.check_error(1, "nama");
    }
    for input in ["", HEADER] {
        let f = Fixture::new("csv", input.as_bytes())?;
        assert!(matches!(import(&f.0), Err(ImportError::Empty)));
    }
    Ok(())
}

#[test]
fn xlsx_angka_dan_baris_kosong() -> TestResult {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_row(2, 1, HEADER.split(','))?;
    sheet.write_row(4, 1, ["A", "Stockpile A"])?;
    sheet.write_row(4, 3, [1000., 10.5, 50., 4., 10.])?;
    let bytes = book.save_to_buffer()?;
    let f = Fixture::new("xlsx", &bytes)?;
    let data = import(&f.0)?;
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].kadar_air_pct, 10.5);
    assert_eq!(fs::read(&f.0)?, bytes);
    Ok(())
}

#[test]
fn xlsx_validasi_baris_asli() -> TestResult {
    for water in ["100", "12,5"] {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet();
        sheet.write_row(2, 0, HEADER.split(','))?;
        sheet.write_row(5, 0, ["A", "A", "1000", water, "50", "4", "10"])?;
        Fixture::new("xlsx", &book.save_to_buffer()?)?.check_error(6, "kadar_air_pct");
    }
    Ok(())
}

#[test]
fn csv_utf8_rusak_dan_pemisah_salah() -> TestResult {
    let mut input = format!("{HEADER}\r\n\r\nA,").into_bytes();
    input.extend_from_slice(b"\xff,100,10,45,5,9");
    Fixture::new("csv", &input)?.check_error(3, "2");
    let input = HEADER.replace(',', ";");
    let f = Fixture::new("csv", input.as_bytes())?;
    assert!(
        matches!(import(&f.0), Err(ImportError::Cell {row:1, reason, ..}) if reason.contains("koma"))
    );
    Ok(())
}

#[test]
fn xlsx_tanggal_bukan_tonase() -> TestResult {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_row(2, 1, HEADER.split(','))?;
    sheet.write_row(5, 1, ["A", "A", "1000", "10", "50", "4", "10"])?;
    sheet.write_number_with_format(5, 3, 46000., &Format::new().set_num_format("yyyy-mm-dd"))?;
    Fixture::new("xlsx", &book.save_to_buffer()?)?.check_error(6, "tonase_basah_t");
    Ok(())
}

#[test]
fn xlsx_galat_rumus_bukan_id() -> TestResult {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_row(0, 0, HEADER.split(','))?;
    sheet.write_formula(1, 0, Formula::new("=1/0").set_result("#DIV/0!"))?;
    sheet.write_row(1, 1, ["A", "1000", "10", "50", "4", "10"])?;
    Fixture::new("xlsx", &book.save_to_buffer()?)?.check_error(2, "id");
    Ok(())
}

#[test]
fn format_salah_dan_file_rusak() -> TestResult {
    assert!(matches!(import("data.xls"), Err(ImportError::Format)));
    let f = Fixture::new("xlsx", b"rusak")?;
    assert!(matches!(import(&f.0), Err(ImportError::Excel(_))));
    Ok(())
}
