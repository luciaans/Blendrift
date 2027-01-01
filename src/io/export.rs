use super::{FIELDS, OPTIONAL_FIELDS};
use crate::Language;
use crate::domain::{self, BlendResult, Output, Parameter, Stockpile};
use rust_xlsxwriter::{
    ExcelDateTime, Format,
    FormatAlign::{Center, Left, Right, VerticalCenter},
    Workbook, Worksheet, XlsxError,
};
use std::{fs::File, io::Write, path::Path, time::SystemTime};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Pilih nama file dengan ekstensi .xlsx")]
    Extension,
    #[error("File sudah ada. Pilih nama baru agar file lama tetap aman.")]
    Exists,
    #[error("Data dan hasil tidak sesuai. Hitung ulang campuran.")]
    Mismatch,
    #[error("Jam komputer tidak valid")]
    Clock,
    #[error("Gagal membuat laporan Excel: {0}")]
    Excel(#[from] XlsxError),
    #[error("Gagal menyimpan laporan: {0}")]
    Write(#[from] std::io::Error),
}

const INK: u32 = 0x162F32;
const COPPER: u32 = 0xA04D1F;
const PALE: u32 = 0xEDF3F2;
const NUM: &str = "#,##0.00";
const DELTA: &str = "+#,##0.00;-#,##0.00;0.00";

fn cell(bg: u32) -> Format {
    Format::new()
        .set_font_name("Calibri")
        .set_font_size(11)
        .set_font_color(INK)
        .set_background_color(bg)
        .set_align(VerticalCenter)
        .set_align(Left)
        .set_indent(1)
}
fn band(row: u32) -> Format {
    cell(if row.is_multiple_of(2) {
        0xF2F6F5
    } else {
        0xFFFFFF
    })
}
fn numeric(base: &Format) -> Format {
    base.clone().set_align(Right).set_num_format(NUM)
}
fn centered(base: &Format) -> Format {
    base.clone().set_indent(0).set_align(Center)
}
fn header() -> Format {
    cell(0x315254)
        .set_font_color(0xFFFFFF)
        .set_bold()
        .set_font_size(10)
}
fn status(
    lang: Language,
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    passed: bool,
) -> Result<(), XlsxError> {
    let (label, bg, fg) = if passed {
        (lang.pick("Lolos", "Pass"), 0xDFEFE7, 0x175B44)
    } else {
        (lang.pick("Tidak lolos", "Fail"), 0xFBE3DD, 0x9B311F)
    };
    sheet.write_string_with_format(
        row,
        col,
        label,
        &centered(&cell(bg)).set_font_color(fg).set_bold(),
    )?;
    Ok(())
}
fn table(sheet: &mut Worksheet, labels: &[&str]) -> Result<(), XlsxError> {
    sheet
        .set_repeat_rows(0, 0)?
        .set_freeze_panes(1, 2)?
        .set_row_height(0, 30)?;
    sheet.write_row_with_format(0, 0, labels.iter().copied(), &centered(&header()))?;
    Ok(())
}
fn section(sheet: &mut Worksheet, row: u32, title: &str) -> Result<(), XlsxError> {
    let style = cell(0xF9EEE5).set_font_color(COPPER).set_bold();
    sheet
        .set_row_height(row, 25)?
        .merge_range(row, 0, row, 7, title, &style)?;
    Ok(())
}

pub fn export(path: &Path, piles: &[Stockpile], out: &Output) -> Result<(), ExportError> {
    export_in(path, piles, out, Language::Id)
}

pub fn export_in(
    path: &Path,
    piles: &[Stockpile],
    out: &Output,
    lang: Language,
) -> Result<(), ExportError> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err(ExportError::Extension);
    }
    let plan = out.trips.as_ref().and_then(|result| result.as_ref().ok());
    let valid = |b: &BlendResult| {
        b.amounts.len() == piles.len() && piles.iter().zip(&b.amounts).all(|(p, &x)| p.allows(x))
    };
    if piles.is_empty()
        || domain::validate(piles).is_err()
        || out.target.validate().is_err()
        || (out.target.minimize_cost && out.blend.cost(piles).is_none())
        || !valid(&out.blend)
        || plan.is_some_and(|p| p.counts.len() != piles.len() || !valid(&p.blend))
    {
        return Err(ExportError::Mismatch);
    }
    let mut book = Workbook::new();
    // Lembar pertama tetap mengikuti format impor agar data bisa dibaca kembali.
    let data = book.add_worksheet();
    data.set_name("Data")?
        .set_column_range_width(0, 6, 20)?
        .set_column_width(1, 32)?
        .set_column_width(2, 23)?;
    let mut headers = FIELDS.to_vec();
    if piles.iter().any(|p| p.cost_per_wmt.is_some()) {
        headers.extend(OPTIONAL_FIELDS);
        data.set_column_range_width(7, 9, 18)?;
    } else if piles.iter().any(|p| p.has_limits()) {
        headers.extend(super::LIMIT_FIELDS);
        data.set_column_range_width(7, 8, 18)?;
    }
    table(data, &headers)?;
    for (row, p) in (1..).zip(piles) {
        let text = band(row);
        data.write_string_with_format(row, 0, &p.id, &text)?
            .write_string_with_format(row, 1, &p.nama, &text)?;
        data.write_row_with_format(
            row,
            2,
            [
                p.tonase_basah_t,
                p.kadar_air_pct,
                p.al2o3_pct,
                p.rsio2_pct,
                p.fe2o3_pct,
            ],
            &numeric(&text),
        )?;
        for (col, limit) in [(7, p.min_take_t), (8, p.max_take_t), (9, p.cost_per_wmt)] {
            if let Some(value) = limit {
                data.write_number_with_format(row, col, value, &numeric(&text))?;
            }
        }
    }
    data.autofilter(0, 0, piles.len() as u32, headers.len() as u16 - 1)?;

    summary(lang, book.add_worksheet(), piles, out)?;
    allocation(lang, book.add_worksheet(), piles, &out.blend, None, out)?;
    if let Some(p) = plan.filter(|p| out.target.accepts(p)) {
        allocation(
            lang,
            book.add_worksheet(),
            piles,
            &p.blend,
            Some(&p.counts),
            out,
        )?;
    }
    for sheet in book.worksheets_mut() {
        sheet
            .set_landscape()
            .set_paper_size(9)
            .set_print_fit_to_pages(1, 0)
            .set_margins(0.35, 0.35, 0.5, 0.5, 0.22, 0.22)
            .set_print_center_horizontally(true)
            .set_screen_gridlines(false)
            .set_default_row_height(22.)
            .set_header("&L&BBlendrift&R&A")
            .set_footer(lang.pick(
                "&LLaporan campuran bauksit&RHalaman &P dari &N",
                "&LBauxite blend report&RPage &P of &N",
            ));
    }
    let bytes = book.save_to_buffer()?;
    let mut file = match File::create_new(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(ExportError::Exists),
        result => result?,
    };
    if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.into());
    }
    Ok(())
}

fn summary(
    lang: Language,
    s: &mut Worksheet,
    piles: &[Stockpile],
    out: &Output,
) -> Result<(), ExportError> {
    let t = out.target;
    let plan = out.trips.as_ref().and_then(|r| r.as_ref().ok());
    let stock: f64 = piles.iter().map(|p| p.tonase_basah_t).sum();
    let stage = if plan.is_some_and(|p| p.optimized) {
        lang.pick("Rit optimal", "Optimal trips")
    } else {
        lang.pick("Setelah rit", "After rounding")
    };
    let final_blend = plan.map_or(&out.blend, |p| &p.blend);
    let dry = t.basis == domain::Basis::Dry;
    let delta = t.basis.mass(final_blend) - t.tonnes;
    s.set_name(lang.pick("Ringkasan", "Summary"))?
        .set_active(true)
        .set_zoom(85)
        .set_tab_color(COPPER);
    for (col, width) in (0..).zip([23, 24, 18, 17, 17, 17, 19, 17]) {
        s.set_column_width(col, width)?;
    }
    let title = cell(INK).set_font_color(0xFFFFFF).set_bold();
    s.set_row_height(0, 38)?
        .merge_range(
            0,
            0,
            0,
            5,
            lang.pick("Laporan campuran bauksit", "Bauxite blend report"),
            &title.clone().set_font_size(18),
        )?
        .merge_range(
            0,
            6,
            0,
            7,
            "BLENDRIFT",
            &title
                .set_align(Right)
                .set_font_size(14)
                .set_font_color(0xFFC590),
        )?;
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| ExportError::Clock)?
        .as_secs();
    let date = ExcelDateTime::from_timestamp(seconds as i64)?;
    let meta = cell(PALE).set_font_size(10).set_font_color(0x435F61);
    s.set_row_height(1, 23)?
        .set_row_height(2, 8)?
        .set_row_height(3, 32)?;
    for (col, label) in [
        (0, lang.pick("Ekspor (UTC)", "Exported (UTC)")),
        (2, lang.pick("Versi aplikasi", "App version")),
        (4, "Stockpile"),
        (6, lang.pick("Stok awal (t)", "Initial stock (t)")),
    ] {
        s.write_string_with_format(1, col, label, &meta)?;
    }
    s.write_datetime_with_format(
        1,
        1,
        date,
        &meta.clone().set_num_format("dd mmm yyyy  hh:mm"),
    )?
    .write_string_with_format(1, 3, env!("CARGO_PKG_VERSION"), &meta)?
    .write_number_with_format(1, 5, piles.len() as f64, &meta)?
    .write_number_with_format(1, 7, stock, &numeric(&meta))?;
    for (col, label, val) in [
        (
            0,
            if dry && out.maximum {
                lang.pick("Maksimum (DMT)", "Maximum (DMT)")
            } else if dry {
                "Target (DMT)"
            } else if out.maximum {
                lang.pick("Maks. basah (t)", "Wet maximum (t)")
            } else {
                lang.pick("Target basah (t)", "Wet target (t)")
            },
            Some(t.tonnes),
        ),
        (2, lang.pick("Truk (WMT)", "Truck (WMT)"), out.capacity),
        (
            4,
            if dry && plan.is_some() {
                lang.pick("Rit (DMT)", "Loads (DMT)")
            } else if dry {
                lang.pick("Hasil (DMT)", "Blend (DMT)")
            } else if plan.is_some() {
                lang.pick("Setelah rit (t)", "Truckloads (t)")
            } else {
                lang.pick("Optimasi (t)", "Optimized (t)")
            },
            Some(t.basis.mass(final_blend)),
        ),
        (6, lang.pick("Selisih (t)", "Difference (t)"), Some(delta)),
    ] {
        let bg = if col == 6
            && t.tonnage(final_blend)
                .map_or(delta.abs() > 1e-6, |s| s != domain::Tonnage::Within)
        {
            0xFFE2C8
        } else if col % 4 == 0 {
            0xE3ECEA
        } else {
            0xF3F6F5
        };
        let label_style = cell(bg).set_bold();
        s.write_string_with_format(3, col, label, &label_style)?;
        if let Some(v) = val {
            let fmt = numeric(&label_style)
                .set_font_size(14)
                .set_num_format(if col == 6 { DELTA } else { NUM });
            s.write_number_with_format(3, col + 1, v, &fmt)?;
        } else {
            s.write_string_with_format(3, col + 1, "—", &centered(&label_style))?;
        }
    }

    section(
        s,
        4,
        lang.pick("01    Kendali mutu   /   Kadar dalam persen, margin dan jarak dalam poin persen", "01    Quality control   /   Grades in percent, margins and differences in percentage points"),
    )?;
    s.write_row_with_format(
        5,
        0,
        [
            "Parameter",
            "Target",
            "Margin",
            lang.pick("Batas efektif", "Effective limit"),
            lang.pick("Optimasi", "Optimization"),
            stage,
            lang.pick("Jarak ke batas", "Limit difference"),
            lang.pick("Status akhir", "Final status"),
        ],
        &centered(&header()),
    )?;
    let q = out.blend.quality;
    let m = t.margin;
    let gaps = domain::gaps(&t, final_blend.quality);
    for (row, (param, label, limit, margin, value, rit)) in (6..).zip([
        (
            Parameter::Al,
            "Al₂O₃ minimum",
            Some(t.al_min),
            m.al,
            q.al,
            plan.map(|p| p.blend.quality.al),
        ),
        (
            Parameter::Si,
            lang.pick("R-SiO₂ maksimum", "R-SiO₂ maximum"),
            Some(t.si_max),
            m.si,
            q.si,
            plan.map(|p| p.blend.quality.si),
        ),
        (
            Parameter::Fe,
            lang.pick("Fe₂O₃ maksimum", "Fe₂O₃ maximum"),
            t.fe_max,
            m.fe,
            q.fe,
            plan.map(|p| p.blend.quality.fe),
        ),
        (
            Parameter::Water,
            lang.pick("Air maksimum", "Max. moisture"),
            t.water_max,
            m.water,
            q.water,
            plan.map(|p| p.blend.quality.water),
        ),
    ]) {
        let text = band(row);
        let number = numeric(&text);
        s.write_string_with_format(row, 0, label, &text)?;
        let effective = t.limits().find(|(p, _)| *p == param).map(|(_, v)| v);
        let distance = effective.map(|v| -param.excess(final_blend.quality, v));
        let gap = gaps.iter().find(|(p, _)| *p == param);
        let precise = gap.is_some_and(|(_, v)| crate::quality_decimals(*v) == 6);
        for (col, val) in (1..).zip([limit, Some(margin), effective, Some(value), rit, distance]) {
            if let Some(v) = val {
                let fmt = match (precise, col) {
                    (true, 6) => number
                        .clone()
                        .set_num_format("+0.000000;-0.000000;0.000000"),
                    (true, _) => number.clone().set_num_format("0.000000"),
                    (false, 6) => number.clone().set_num_format(DELTA),
                    (false, _) => number.clone(),
                };
                s.write_number_with_format(row, col, v, &fmt)?;
            } else {
                s.write_blank(row, col, &text)?;
            }
        }
        if limit.is_some() {
            status(lang, s, row, 7, gap.is_none())?;
        } else {
            s.write_string_with_format(
                row,
                7,
                lang.pick("Tanpa batas", "No limit"),
                &centered(&text).set_font_color(0x577072),
            )?;
        }
    }
    section(
        s,
        10,
        if dry {
            lang.pick(
                "02    Neraca tonase   /   Perbandingan terhadap target kering (DMT)",
                "02    Tonnage balance   /   Comparison with dry target (DMT)",
            )
        } else {
            lang.pick(
                "02    Neraca tonase   /   Perbandingan terhadap target basah",
                "02    Tonnage balance   /   Comparison with wet target",
            )
        },
    )?;
    s.write_row_with_format(
        11,
        0,
        [
            lang.pick("Tahap", "Stage"),
            lang.pick("Basah (t)", "Wet (t)"),
            lang.pick("Kering (t)", "Dry (t)"),
            lang.pick("Selisih (t)", "Difference (t)"),
            lang.pick("Jumlah rit", "Trips"),
            lang.pick("Status mutu", "Quality status"),
            lang.pick("Sisa stok (t)", "Stock left (t)"),
            lang.pick("Capaian", "Target met (%)"),
        ],
        &centered(&header()),
    )?;
    for (row, label, b, rit) in [
        (12, lang.pick("Optimasi", "Optimization"), &out.blend, None),
        (13, stage, final_blend, plan),
    ] {
        if row == 13 && rit.is_none() {
            s.set_row_height(row, 5)?;
            continue;
        }
        let text = band(row);
        let num = numeric(&text);
        s.write_string_with_format(row, 0, label, &text)?
            .write_row_with_format(row, 1, [b.wet_t, b.dry_t], &num)?
            .write_number_with_format(
                row,
                3,
                t.basis.mass(b) - t.tonnes,
                &num.clone().set_num_format(DELTA),
            )?
            .write_number_with_format(row, 6, stock - b.wet_t, &num)?
            .write_number_with_format(
                row,
                7,
                t.basis.mass(b) / t.tonnes,
                &num.set_num_format("0.00%"),
            )?;
        if let Some(p) = rit {
            s.write_number_with_format(
                row,
                4,
                p.counts.iter().sum::<u64>() as f64,
                &centered(&text),
            )?;
        } else {
            s.write_string_with_format(row, 4, "—", &centered(&text))?;
        }
        status(lang, s, row, 5, domain::gaps(&t, b.quality).is_empty())?;
    }
    s.set_row_height(14, 7)?;
    let note = match &out.trips {
        None => lang
            .pick(
                "Kapasitas truk belum diisi. Laporan ini hanya memuat hasil optimasi.",
                "No truck capacity specified. This report contains optimization results only.",
            )
            .into(),
        Some(Err(e)) => format!(
            "{} {}",
            lang.pick("Daftar muat tidak tersedia.", "Loading plan unavailable."),
            lang.domain_error(e)
        ),
        Some(Ok(p)) if t.tolerance_pct.is_some() => lang.tolerance_note(&t, p).unwrap_or_default(),
        Some(Ok(p)) if !p.passed => lang
            .pick(
                "Mutu setelah pembulatan tidak lolos. Jangan gunakan hasil rit untuk pemuatan.",
                "Quality failed after rounding. Do not use these trips for loading.",
            )
            .into(),
        Some(Ok(_)) if delta.abs() <= 1e-6 => lang
            .pick(
                "Mutu dan tonase setelah alokasi rit memenuhi target.",
                "Quality and tonnage meet the target after trip allocation.",
            )
            .into(),
        Some(Ok(_)) if lang == Language::En => format!(
            "Quality passed. Loading plan tonnage is {:.2} {} {} target. Check shipping tolerance before loading.",
            delta.abs(),
            t.basis.unit(),
            if delta < 0. { "below" } else { "above" }
        ),
        Some(Ok(_)) => format!(
            "Mutu lolos. Tonase daftar muat {} {} {} dari target. Periksa toleransi pengiriman sebelum memuat.",
            if delta < 0. { "kurang" } else { "lebih" },
            format!("{:.2}", delta.abs()).replace('.', ","),
            t.basis.unit()
        ),
    };
    s.set_row_height(15, 30)?.merge_range(
        15,
        0,
        15,
        7,
        &note,
        &cell(0xFFF4E8)
            .set_font_color(COPPER)
            .set_bold()
            .set_text_wrap(),
    )?;
    s.set_row_height(16, 8)?;
    section(
        s,
        17,
        lang.pick("03    Dasar perhitungan", "03    Calculation basis"),
    )?;
    if let Some(cost) = final_blend.cost(piles) {
        let label = if t.minimize_cost && plan.is_none_or(|p| p.optimized) {
            lang.pick("Biaya minimum", "Minimum cost")
        } else {
            lang.pick("Total biaya", "Total cost")
        };
        let style = band(22).set_bold();
        for (col, title, amount) in [
            (0, label, cost),
            (
                2,
                lang.pick("Biaya / WMT", "Cost / WMT"),
                cost / final_blend.wet_t,
            ),
            (
                4,
                lang.pick("Biaya / DMT", "Cost / DMT"),
                cost / final_blend.dry_t,
            ),
        ] {
            s.write_string_with_format(22, col, title, &style)?
                .write_number_with_format(22, col + 1, amount, &numeric(&style))?;
        }
    }
    if let Some(pct) = t.tolerance_pct {
        s.write_string_with_format(
            21,
            0,
            lang.pick("Toleransi tonase", "Tonnage tolerance"),
            &band(21).set_bold(),
        )?
        .write_number_with_format(
            21,
            1,
            pct / 100.,
            &band(21).set_num_format("0.00####%"),
        )?;
    } else if out.maximum {
        s.write_string_with_format(21, 0, lang.pick("Tonase maksimum", "Maximum tonnage"), &band(21).set_bold())?
            .merge_range(21, 1, 21, 7, lang.pick(
                "Maksimum dihitung sebelum alokasi rit. Periksa kembali mutu dan tonase daftar muat.",
                "The maximum is calculated before trip allocation. Check loading plan quality and tonnage separately."
            ), &band(21).set_font_size(10).set_text_wrap())?
            .set_row_height(21, 24)?;
    }
    for (row, label, detail) in [
        (
            18,
            lang.pick("Basis kadar", "Grade basis"),
            lang.pick("Kadar oksida dihitung berdasarkan tonase kering. Kadar air dihitung berdasarkan tonase basah.", "Oxide grades use dry tonnage. Moisture uses wet tonnage."),
        ),
        (
            19,
            lang.pick("Jarak ke batas", "Limit difference"),
            lang.pick("Nilai positif berarti masih ada ruang hingga batas efektif. Nilai negatif menunjukkan pelanggaran batas.", "Positive values indicate room to the effective limit. Negative values indicate a violation."),
        ),
        (
            20,
            lang.pick("Status akhir", "Final status"),
            lang.pick("Penilaian memakai kadar setelah rit jika tersedia, atau hasil optimasi. Angka dinilai sebelum pembulatan tampilan.", "Status uses grades after trip allocation when available, otherwise optimized grades. Checks use unrounded values."),
        ),
    ] {
        s.write_string_with_format(row, 0, label, &band(row).set_bold())?
            .merge_range(
                row,
                1,
                row,
                7,
                detail,
                &band(row).set_font_size(10).set_text_wrap(),
            )?
            .set_row_height(row, 24)?;
    }
    Ok(())
}
fn allocation(
    lang: Language,
    sheet: &mut Worksheet,
    piles: &[Stockpile],
    blend: &BlendResult,
    counts: Option<&[u64]>,
    out: &Output,
) -> Result<(), XlsxError> {
    let name = if counts.is_some() {
        lang.pick("Daftar muat", "Loading plan")
    } else {
        lang.pick("Optimasi", "Optimization")
    };
    sheet
        .set_name(name)?
        .set_column_range_width(0, 8, 16)?
        .set_column_width(1, 30)?
        .set_tab_color(if counts.is_some() { 0xB8672E } else { INK });
    let sixth = if counts.is_some() {
        lang.pick("Rit", "Trips")
    } else {
        lang.pick("Air (%)", "Moisture (%)")
    };
    table(
        sheet,
        &[
            "ID",
            "Stockpile",
            lang.pick("Basah (t)", "Wet (t)"),
            lang.pick("Kering (t)", "Dry (t)"),
            lang.pick("Porsi (%)", "Share (%)"),
            sixth,
            lang.pick("Stok awal (t)", "Initial stock (t)"),
            lang.pick("Sisa stok (t)", "Stock left (t)"),
            lang.pick("Terpakai", "Used"),
        ],
    )?;
    let cost = blend.cost(piles);
    if cost.is_some() {
        sheet
            .set_column_range_width(9, 10, 22)?
            .write_row_with_format(
                0,
                9,
                [
                    lang.pick("Biaya / WMT", "Cost / WMT"),
                    lang.pick("Biaya", "Cost"),
                ],
                &centered(&header()),
            )?;
    }
    let stock: f64 = piles.iter().map(|p| p.tonase_basah_t).sum();
    for (i, (p, &x)) in piles.iter().zip(&blend.amounts).enumerate() {
        let row = i as u32 + 1;
        let text = band(row);
        let num = numeric(&text);
        sheet
            .write_string_with_format(row, 0, &p.id, &text)?
            .write_string_with_format(row, 1, &p.nama, &text)?;
        sheet.write_row_with_format(
            row,
            2,
            [x, x * (1. - p.kadar_air_pct / 100.), x / blend.wet_t * 100.],
            &num,
        )?;
        if let Some(rit) = counts {
            sheet.write_number_with_format(
                row,
                5,
                rit[i] as f64,
                &centered(&text).set_bold().set_font_color(COPPER),
            )?;
        } else {
            sheet.write_number_with_format(row, 5, p.kadar_air_pct, &num)?;
        }
        sheet.write_row_with_format(row, 6, [p.tonase_basah_t, p.tonase_basah_t - x], &num)?;
        if cost.is_some()
            && let Some(rate) = p.cost_per_wmt
        {
            sheet.write_row_with_format(row, 9, [rate, rate * x], &num)?;
        }
        if p.tonase_basah_t > 0. {
            sheet.write_number_with_format(
                row,
                8,
                x / p.tonase_basah_t,
                &num.set_num_format("0.00%"),
            )?;
        } else {
            sheet.write_string_with_format(row, 8, "—", &centered(&text))?;
        }
    }
    let total = piles.len() as u32 + 1;
    let total_style = cell(INK).set_font_color(0xFFFFFF).set_bold();
    let num = numeric(&total_style);
    sheet
        .set_row_height(total, 28)?
        .write_blank(total, 0, &total_style)?
        .write_string_with_format(total, 1, "Total", &total_style)?
        .write_row_with_format(total, 2, [blend.wet_t, blend.dry_t, 100.], &num)?;
    if let Some(rit) = counts {
        sheet.write_number_with_format(
            total,
            5,
            rit.iter().sum::<u64>() as f64,
            &centered(&total_style),
        )?;
    } else {
        sheet.write_number_with_format(total, 5, blend.quality.water, &num)?;
    }
    sheet
        .write_row_with_format(total, 6, [stock, stock - blend.wet_t], &num)?
        .write_number_with_format(total, 8, blend.wet_t / stock, &num.set_num_format("0.00%"))?;
    if let Some(cost) = cost {
        sheet.write_row_with_format(
            total,
            9,
            [cost / blend.wet_t, cost],
            &numeric(&total_style),
        )?;
    }
    let info = cell(PALE).set_bold();
    let row = total + 2;
    sheet
        .set_row_height(total + 1, 8)?
        .write_string_with_format(
            row,
            0,
            format!("Target ({})", out.target.basis.unit()),
            &info,
        )?
        .write_number_with_format(row, 1, out.target.tonnes, &numeric(&info))?
        .write_string_with_format(row, 2, lang.pick("Selisih (t)", "Difference (t)"), &info)?
        .write_number_with_format(
            row,
            3,
            out.target.basis.mass(blend) - out.target.tonnes,
            &numeric(&info).set_num_format(DELTA),
        )?
        .write_string_with_format(row, 4, lang.pick("Capaian", "Target met (%)"), &info)?
        .write_number_with_format(
            row,
            5,
            out.target.basis.mass(blend) / out.target.tonnes,
            &numeric(&info).set_num_format("0.00%"),
        )?;
    if let (Some(_), Some(cap)) = (counts, out.capacity) {
        sheet
            .merge_range(
                row,
                6,
                row,
                7,
                lang.pick("Kapasitas truk (t/rit)", "Truck capacity (t/trip)"),
                &info,
            )?
            .write_number_with_format(row, 8, cap, &numeric(&info))?;
    } else {
        sheet.merge_range(
            row,
            6,
            row,
            8,
            lang.pick("Alokasi sebelum rit", "Continuous allocation"),
            &info,
        )?;
    }
    let q = blend.quality;
    sheet.write_string_with_format(row + 1, 0, lang.pick("Mutu (%)", "Quality (%)"), &info)?;
    for (col, (name, value)) in [1, 3, 5, 7].into_iter().zip([
        ("Al₂O₃", q.al),
        ("R-SiO₂", q.si),
        ("Fe₂O₃", q.fe),
        (lang.pick("Air", "Moisture"), q.water),
    ]) {
        sheet
            .write_string_with_format(row + 1, col, name, &info)?
            .write_number_with_format(row + 1, col + 1, value, &numeric(&info))?;
    }
    Ok(())
}
