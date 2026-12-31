use crate::domain::{self, Stockpile};
use calamine::{Reader, Xlsx, open_workbook};
use csv::StringRecord;
use std::path::Path;
use thiserror::Error;

pub const FIELDS: [&str; 7] = [
    "id",
    "nama",
    "tonase_basah_t",
    "kadar_air_pct",
    "al2o3_pct",
    "rsio2_pct",
    "fe2o3_pct",
];

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("Format file harus CSV atau XLSX")]
    Format,
    #[error("Gagal membaca CSV: {0}")]
    Read(#[from] std::io::Error),
    #[error("Gagal membaca XLSX: {0}")]
    Excel(#[from] calamine::XlsxError),
    #[error("Tidak ada data stockpile")]
    Empty,
    #[error("Baris {row}, kolom {column}: {reason}")]
    Cell {
        row: usize,
        column: String,
        reason: &'static str,
    },
    #[error(transparent)]
    Domain(#[from] domain::Error),
}

fn cell(row: usize, column: impl Into<String>, reason: &'static str) -> ImportError {
    ImportError::Cell {
        row,
        column: column.into(),
        reason,
    }
}

pub fn import(path: impl AsRef<Path>) -> Result<Vec<Stockpile>, ImportError> {
    let path = path.as_ref();
    match path.extension().and_then(|s| s.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("csv") => read_csv(&std::fs::read(path)?),
        Some(ext) if ext.eq_ignore_ascii_case("xlsx") => {
            let mut workbook: Xlsx<_> = open_workbook(path)?;
            let sheet = workbook.worksheet_range_at(0).ok_or(ImportError::Empty)??;
            let (first, _) = sheet.start().ok_or(ImportError::Empty)?;
            parse(sheet.rows().enumerate().map(|(i, cells)| {
                Ok((
                    first as usize + i + 1,
                    cells.iter().map(ToString::to_string).collect(),
                ))
            }))
        }
        _ => Err(ImportError::Format),
    }
}

fn read_csv(bytes: &[u8]) -> Result<Vec<Stockpile>, ImportError> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes);
    parse(reader.records().map(|record| {
        let position = match &record {
            Ok(r) => r.position(),
            Err(e) => e.position(),
        };
        // Posisi CSV bisa menunjuk sebelum baris kosong atau LF pada CRLF.
        let line = position.map_or(1, |p| {
            let skipped = bytes[p.byte() as usize..]
                .iter()
                .take_while(|&&b| matches!(b, b'\r' | b'\n'))
                .filter(|&&b| b == b'\n')
                .count();
            p.line() as usize + skipped
        });
        record.map(|r| (line, r)).map_err(|e| {
            let col = match e.kind() {
                csv::ErrorKind::Utf8 { err, .. } => (err.field() + 1).to_string(),
                _ => "CSV".into(),
            };
            cell(line, col, "data CSV tidak valid, gunakan UTF-8")
        })
    }))
}

fn parse(
    mut rows: impl Iterator<Item = Result<(usize, StringRecord), ImportError>>,
) -> Result<Vec<Stockpile>, ImportError> {
    let (header_row, headers) = rows.next().ok_or(ImportError::Empty)??;
    for field in FIELDS {
        match headers.iter().filter(|&h| h == field).count() {
            0 => return Err(cell(header_row, field, "kolom wajib tidak ditemukan")),
            1 => (),
            _ => return Err(cell(header_row, field, "kolom wajib berulang")),
        }
    }
    let mut piles = Vec::new();
    let mut lines = Vec::new();
    for row in rows {
        let (line, record) = row?;
        if record.len() != headers.len() {
            let column = headers
                .get(record.len())
                .map_or_else(|| (headers.len() + 1).to_string(), String::from);
            return Err(cell(
                line,
                column,
                "jumlah kolom berbeda dari judul, gunakan titik untuk desimal",
            ));
        }
        if record.iter().all(str::is_empty) {
            continue;
        }
        let pile: Stockpile = record.deserialize(Some(&headers)).map_err(|e| {
            let column = match e.kind() {
                csv::ErrorKind::Deserialize { err, .. } => {
                    err.field().and_then(|i| headers.get(i as usize))
                }
                _ => None,
            };
            cell(
                line,
                column.unwrap_or("data"),
                "angka tidak valid, gunakan titik untuk desimal",
            )
        })?;
        lines.push(line);
        piles.push(pile);
    }
    if piles.is_empty() {
        return Err(ImportError::Empty);
    }
    domain::validate(&piles).map_err(|e| match e {
        domain::Error::Stockpile { row, field, reason } => cell(lines[row - 1], field, reason),
        other => ImportError::Domain(other),
    })?;
    Ok(piles)
}
