use super::{Error, Stockpile, Target};
use std::collections::HashSet;

pub fn validate(piles: &[Stockpile]) -> Result<(), Error> {
    let mut ids = HashSet::new();
    let mut total = 0.;
    let mut total_cost = 0.;
    for (i, p) in piles.iter().enumerate() {
        let invalid = |field, reason| Error::Stockpile {
            row: i + 1,
            field,
            reason,
        };
        if p.id.trim().is_empty() || !ids.insert(p.id.trim()) {
            return Err(invalid("id", "harus unik dan tidak kosong"));
        }
        if !p.tonase_basah_t.is_finite() || p.tonase_basah_t < 0. {
            return Err(invalid(
                "tonase_basah_t",
                "harus angka hingga dan tidak negatif",
            ));
        }
        if let Some(rate) = p.cost_per_wmt {
            total_cost += rate * p.tonase_basah_t;
            if rate < 0. || !total_cost.is_finite() {
                return Err(invalid(
                    "cost_per_wmt",
                    "biaya harus hingga dan tidak negatif",
                ));
            }
        }
        for (field, value) in [("min_take_t", p.min_take()), ("max_take_t", p.max_take())] {
            if !(0.0..=p.tonase_basah_t).contains(&value) {
                return Err(invalid(field, "harus antara nol dan stok basah"));
            }
        }
        if p.min_take() > p.max_take() {
            return Err(invalid("min_take_t", "minimum melebihi maksimum"));
        }
        total += p.tonase_basah_t;
        if !total.is_finite() {
            return Err(invalid(
                "tonase_basah_t",
                "total stok di luar rentang hitung",
            ));
        }
        if !(0.0..100.).contains(&p.kadar_air_pct) {
            return Err(invalid("kadar_air_pct", "harus 0 hingga kurang dari 100"));
        }
        for (field, value) in [
            ("al2o3_pct", p.al2o3_pct),
            ("rsio2_pct", p.rsio2_pct),
            ("fe2o3_pct", p.fe2o3_pct),
        ] {
            if !(0.0..=100.).contains(&value) {
                return Err(invalid(field, "harus 0–100"));
            }
        }
        if p.al2o3_pct + p.rsio2_pct + p.fe2o3_pct > 100. {
            return Err(invalid(
                "al2o3_pct + rsio2_pct + fe2o3_pct",
                "jumlah melebihi 100",
            ));
        }
    }
    Ok(())
}

impl Target {
    pub fn validate(&self) -> Result<(), Error> {
        if !self.tonnes.is_finite() || self.tonnes <= 0. {
            return Err(Error::Invalid("Target tonase harus positif dan hingga"));
        }
        if self
            .tolerance_pct
            .is_some_and(|v| !(0.0..=100.).contains(&v))
        {
            return Err(Error::Invalid("Toleransi tonase harus 0–100%"));
        }
        let m = self.margin;
        if [self.al_min, self.si_max, m.al, m.si, m.fe, m.water]
            .into_iter()
            .chain(self.fe_max)
            .chain(self.water_max)
            .chain(self.limits().map(|(_, limit)| limit))
            .any(|v| !(0.0..=100.).contains(&v))
        {
            return Err(Error::Invalid(
                "Batas, margin, dan batas setelah margin harus 0–100",
            ));
        }
        Ok(())
    }
}
