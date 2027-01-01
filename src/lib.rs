pub mod domain;
pub mod io;
mod language;
pub use language::Language;

// Selisih yang melanggar toleransi 1e-6 harus tetap terlihat di layar dan Excel.
pub fn quality_decimals(gap: f64) -> usize {
    if gap > 0. && gap < 0.01 { 6 } else { 2 }
}
