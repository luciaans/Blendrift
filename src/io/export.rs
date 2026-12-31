use super::FIELDS;
use crate::domain::{self, BlendResult, Output, Parameter, Stockpile};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, Worksheet, XlsxError};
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

pub fn export(path: &Path, piles: &[Stockpile], out: &Output) -> Result<(), ExportError> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err(ExportError::Extension);
    }
    let plan = out.trips.as_ref().and_then(|result| result.as_ref().ok());
    if piles.is_empty()
        || out.blend.amounts.len() != piles.len()
        || plan
            .is_some_and(|p| p.counts.len() != piles.len() || p.blend.amounts.len() != piles.len())
    {
        return Err(ExportError::Mismatch);
    }
    let mut book = Workbook::new();
    let header = Format::new()
        .set_bold()
        .set_font_color(0xFFFFFF)
        .set_background_color(0x162729);
    let number = Format::new().set_num_format("#,##0.00");

    // Lembar pertama tetap mengikuti format impor agar data bisa dibaca kembali.
    let data = book.add_worksheet();
    data.set_name("Data")?
        .set_freeze_panes(1, 0)?
        .set_column_range_width(0, 6, 19)?
        .set_column_width(1, 32)?;
    data.write_row_with_format(0, 0, FIELDS, &header)?;
    for (row, p) in (1..).zip(piles) {
        data.write_string(row, 0, &p.id)?
            .write_string(row, 1, &p.nama)?;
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
            &number,
        )?;
    }
    data.autofilter(0, 0, piles.len() as u32, 6)?;

    summary(book.add_worksheet(), out, &header, &number)?;
    allocation(
        book.add_worksheet(),
        "Optimasi",
        piles,
        &out.blend,
        None,
        &header,
        &number,
    )?;
    if let Some(p) = plan.filter(|p| p.passed) {
        allocation(
            book.add_worksheet(),
            "Daftar muat",
            piles,
            &p.blend,
            Some(&p.counts),
            &header,
            &number,
        )?;
    }
    for sheet in book.worksheets_mut() {
        sheet.set_landscape().set_print_fit_to_pages(1, 0);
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
    sheet: &mut Worksheet,
    out: &Output,
    header: &Format,
    number: &Format,
) -> Result<(), ExportError> {
    sheet
        .set_name("Ringkasan")?
        .set_active(true)
        .set_tab_color(0xB8672E)
        .set_screen_gridlines(false)
        .set_column_range_width(0, 5, 19)?
        .set_column_width(0, 26)?
        .set_column_width(1, 23)?;
    let title = header.clone().set_font_size(15);
    sheet
        .merge_range(
            0,
            0,
            0,
            5,
            "Blendrift   /   Laporan campuran bauksit",
            &title,
        )?
        .set_row_height(0, 28)?;
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| ExportError::Clock)?
        .as_secs();
    let date = ExcelDateTime::from_timestamp(seconds as i64)?;
    sheet
        .write_string(1, 0, "Waktu ekspor (UTC)")?
        .write_datetime_with_format(
            1,
            1,
            date,
            &Format::new().set_num_format("yyyy-mm-dd hh:mm:ss"),
        )?;
    sheet
        .write_string(1, 2, "Versi aplikasi")?
        .write_string(1, 3, env!("CARGO_PKG_VERSION"))?;
    let t = out.target;
    sheet
        .write_string(3, 0, "Target basah (t)")?
        .write_number_with_format(3, 1, t.wet_t, number)?;
    if let Some(cap) = out.capacity {
        sheet
            .write_string(3, 2, "Kapasitas truk (t)")?
            .write_number_with_format(3, 3, cap, number)?;
    }
    let plan = out.trips.as_ref().and_then(|r| r.as_ref().ok());
    let q = out.blend.quality;
    let m = t.margin;
    sheet.write_row_with_format(
        5,
        0,
        [
            "Parameter (%)",
            "Target",
            "Margin (poin %)",
            "Batas dipakai",
            "Optimasi",
            "Setelah rit",
        ],
        header,
    )?;
    for (row, (param, label, limit, margin, value, actual)) in (6..).zip([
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
            "R-SiO₂ maksimum",
            Some(t.si_max),
            m.si,
            q.si,
            plan.map(|p| p.blend.quality.si),
        ),
        (
            Parameter::Fe,
            "Fe₂O₃ maksimum",
            t.fe_max,
            m.fe,
            q.fe,
            plan.map(|p| p.blend.quality.fe),
        ),
        (
            Parameter::Water,
            "Air maksimum",
            t.water_max,
            m.water,
            q.water,
            plan.map(|p| p.blend.quality.water),
        ),
    ]) {
        sheet.write_string(row, 0, label)?;
        let effective = t.limits().find(|(p, _)| *p == param).map(|(_, v)| v);
        for (col, val) in (1..).zip([limit, Some(margin), effective, Some(value), actual]) {
            if let Some(v) = val {
                sheet.write_number_with_format(row, col, v, number)?;
            }
        }
    }
    sheet.write_row_with_format(
        11,
        0,
        [
            "Hasil",
            "Basah (t)",
            "Kering (t)",
            "Selisih (t)",
            "Jumlah rit",
            "Status mutu",
        ],
        header,
    )?;
    sheet
        .write_string(12, 0, "Optimasi")?
        .write_row_with_format(
            12,
            1,
            [out.blend.wet_t, out.blend.dry_t, out.blend.wet_t - t.wet_t],
            number,
        )?;
    let passed = domain::gaps(&t, q).is_empty();
    sheet.write_string(12, 5, if passed { "Lolos" } else { "Tidak lolos" })?;
    if let Some(p) = plan {
        sheet
            .write_string(13, 0, "Setelah rit")?
            .write_row_with_format(13, 1, [p.blend.wet_t, p.blend.dry_t, p.delta_t], number)?;
        sheet.write_number(13, 4, p.counts.iter().sum::<u64>() as f64)?;
        sheet.write_string(13, 5, if p.passed { "Lolos" } else { "Tidak lolos" })?;
    }
    let note = match &out.trips {
        None => "Kapasitas truk tidak diisi. Hasil hanya mencakup optimasi.".into(),
        Some(Err(e)) => format!("Daftar muat tidak tersedia. {e}"),
        Some(Ok(p)) if !p.passed => {
            "Mutu setelah pembulatan tidak lolos. Jangan gunakan hasil rit untuk pemuatan.".into()
        }
        Some(Ok(_)) => "Periksa selisih tonase terhadap target sebelum pemuatan.".into(),
    };
    sheet
        .merge_range(
            15,
            0,
            15,
            5,
            &note,
            &Format::new()
                .set_bold()
                .set_font_color(0x984716)
                .set_text_wrap(),
        )?
        .set_row_height(15, 36)?;

    Ok(())
}

fn allocation(
    sheet: &mut Worksheet,
    name: &str,
    piles: &[Stockpile],
    blend: &BlendResult,
    counts: Option<&[u64]>,
    header: &Format,
    number: &Format,
) -> Result<(), XlsxError> {
    sheet
        .set_name(name)?
        .set_freeze_panes(1, 0)?
        .set_column_range_width(0, 5, 16)?
        .set_column_width(1, 32)?;
    sheet.write_row_with_format(
        0,
        0,
        ["ID", "Stockpile", "Basah (t)", "Kering (t)", "Porsi (%)"],
        header,
    )?;
    if counts.is_some() {
        sheet.write_string_with_format(0, 5, "Rit", header)?;
    }
    for (i, (p, &x)) in piles.iter().zip(&blend.amounts).enumerate() {
        let row = i as u32 + 1;
        sheet
            .write_string(row, 0, &p.id)?
            .write_string(row, 1, &p.nama)?;
        sheet.write_row_with_format(
            row,
            2,
            [x, x * (1. - p.kadar_air_pct / 100.), x / blend.wet_t * 100.],
            number,
        )?;
        if let Some(rit) = counts {
            sheet.write_number(row, 5, rit[i] as f64)?;
        }
    }
    let total = piles.len() as u32 + 1;
    sheet.write_string_with_format(total, 1, "Total", header)?;
    sheet.write_row_with_format(
        total,
        2,
        [blend.wet_t, blend.dry_t, 100.],
        &header.clone().set_num_format("#,##0.00"),
    )?;
    if let Some(rit) = counts {
        sheet.write_number_with_format(total, 5, rit.iter().sum::<u64>() as f64, header)?;
    }
    Ok(())
}
