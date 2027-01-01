use crate::{
    domain::Error,
    io::{ExportError, ImportError},
};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    #[default]
    Id,
    En,
}

impl Language {
    pub fn tolerance_note(
        self,
        target: &crate::domain::Target,
        plan: &crate::domain::TripPlan,
    ) -> Option<String> {
        let (low, high) = target.range()?;
        Some(format!(
            "{}  ·  ±{}%  ({low:.2} – {high:.2} {})  ·  {}",
            self.tonnage(target.tonnage(&plan.blend)?),
            target.tolerance_pct?,
            target.basis.unit(),
            self.loading(target.accepts(plan))
        ))
    }

    fn tonnage(self, status: crate::domain::Tonnage) -> &'static str {
        use crate::domain::Tonnage::*;
        match status {
            Short => self.pick("Tonase kurang", "Below tolerance"),
            Within => self.pick("Tonase lolos", "Within tolerance"),
            Over => self.pick("Tonase berlebih", "Above tolerance"),
        }
    }

    fn loading(self, accepted: bool) -> &'static str {
        if accepted {
            self.pick("Rencana muat lolos", "Loading plan passed")
        } else {
            self.pick("Rencana muat gagal", "Loading plan failed")
        }
    }

    pub fn pick<'a>(self, id: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Id => id,
            Self::En => en,
        }
    }

    pub fn domain_error(self, error: &Error) -> String {
        if self == Self::Id {
            return error.to_string();
        }
        match error {
            Error::Invalid(msg) => english(msg).into(),
            Error::Stockpile { row, field, reason } => {
                format!("Stockpile {row}, {field}: {}", english(reason))
            }
            Error::Shortage(t) => format!("Stock shortfall: {t:.2} t"),
            Error::Solver(e) => format!("Optimization failed: {e}"),
            Error::Infeasible(_) => "No feasible blend meets the target.".into(),
        }
    }

    pub fn import_error(self, error: &ImportError) -> String {
        if self == Self::Id {
            return error.to_string();
        }
        match error {
            ImportError::Format => "Select a CSV or XLSX file.".into(),
            ImportError::Read(e) => format!("Could not read CSV: {e}"),
            ImportError::Excel(e) => format!("Could not read XLSX: {e}"),
            ImportError::Empty => "No stockpile data found.".into(),
            ImportError::Cell {
                row,
                column,
                reason,
            } => format!("Row {row}, column {column}: {}", english(reason)),
            ImportError::Domain(e) => self.domain_error(e),
        }
    }

    pub fn export_error(self, error: &ExportError) -> String {
        if self == Self::Id {
            return error.to_string();
        }
        match error {
            ExportError::Extension => "Choose a file name ending in .xlsx.".into(),
            ExportError::Exists => "File already exists. Choose a different name.".into(),
            ExportError::Mismatch => "Data and results differ. Recalculate the blend.".into(),
            ExportError::Clock => "Invalid system time.".into(),
            ExportError::Excel(e) => format!("Could not create Excel report: {e}"),
            ExportError::Write(e) => format!("Could not save report: {e}"),
        }
    }
}

fn english(reason: &str) -> &str {
    match reason {
        "harus unik dan tidak kosong" => "must be unique and nonempty",
        "harus angka hingga dan tidak negatif" => "must be a finite nonnegative number",
        "total stok di luar rentang hitung" => "total stock is out of range",
        "harus antara nol dan stok basah" => "must be between zero and available wet stock",
        "minimum melebihi maksimum" => "minimum exceeds maximum",
        "Target di bawah jumlah minimum pengambilan" => {
            "Target is below the sum of minimum allocations"
        }
        "Batas pengambilan dan mutu tidak dapat dipenuhi bersamaan" => {
            "Allocation and quality limits cannot be met together"
        }
        "Alokasi di luar batas pengambilan" => "Allocation outside the stockpile limits",
        "Batas pengambilan tidak dapat dipenuhi dengan rit utuh" => {
            "Whole trips cannot meet the stockpile limits"
        }
        "kolom opsional berulang" => "duplicate optional column",
        "harus 0 hingga kurang dari 100" => "must be at least 0 and less than 100",
        "harus 0–100" => "must be between 0 and 100",
        "jumlah melebihi 100" => "sum exceeds 100",
        "perbaiki galat sel Excel" => "fix the Excel cell error",
        "tanggal atau waktu tidak valid untuk kolom ini" => {
            "dates and times are invalid in this column"
        }
        "data CSV tidak valid, gunakan UTF-8" => "invalid CSV data, use UTF-8",
        "gunakan koma sebagai pemisah kolom" => "use commas to separate columns",
        "kolom wajib tidak ditemukan" => "required column missing",
        "kolom wajib berulang" => "duplicate required column",
        "jumlah kolom berbeda dari judul, gunakan titik untuk desimal" => {
            "column count differs from the header, use a decimal point"
        }
        "angka tidak valid, gunakan titik untuk desimal" => "invalid number, use a decimal point",
        "Jumlah alokasi dan stockpile berbeda" => "Allocation count differs from stockpile count",
        "Alokasi di luar rentang stok" => "Allocation outside the available stock range",
        "Tonase campuran nol atau di luar rentang hitung" => {
            "Blend tonnage is zero or out of range"
        }
        "biaya harus hingga dan tidak negatif" => "cost must be finite and nonnegative",
        "isi biaya per WMT untuk setiap stockpile" => "enter a cost per WMT for every stockpile",
        "Toleransi tonase harus 0–100%" => "Tonnage tolerance must be 0–100%",
        "Target tonase harus positif dan hingga" => "Target tonnage must be positive and finite",
        "Target tonase di luar rentang hitung" => "Target tonnage is out of range",
        "Tidak ada kombinasi rit utuh yang memenuhi stok dan batas mutu" => {
            "No whole-trip allocation meets the stock and quality limits"
        }
        "Batas waktu optimasi rit tercapai" => "Trip optimization timed out",
        "Jumlah rit tidak valid" => "Invalid trip count",
        "Tidak ada stok tersedia" => "No stock available",
        "Tidak ada campuran positif yang memenuhi batas mutu dan margin" => {
            "No positive tonnage meets the quality limits and margins"
        }
        "Batas, margin, dan batas setelah margin harus 0–100" => {
            "Limits, margins and adjusted limits must be between 0 and 100"
        }
        "Hasil solver melewati toleransi mutu" => "Solver result exceeds quality tolerance",
        "Hasil solver melewati toleransi tonase" => "Solver result exceeds tonnage tolerance",
        "Hasil solver melewati batas stok" => "Solver result exceeds available stock",
        "Tonase alokasi berbeda dari target" => "Allocated tonnage differs from the target",
        "Kapasitas truk harus positif dan hingga" => "Truck capacity must be positive and finite",
        "Jumlah rit nol atau di luar rentang hitung" => "Trip count is zero or out of range",
        "Stok tidak cukup untuk rit penuh" => "Not enough stock for full truckloads",
        _ => reason,
    }
}
