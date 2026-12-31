use super::{BlendResult, Error, Quality, Stockpile, validate};

pub fn blend(piles: &[Stockpile], amounts: &[f64]) -> Result<BlendResult, Error> {
    validate(piles)?;
    if piles.len() != amounts.len() {
        return Err(Error::Invalid("Jumlah alokasi dan stockpile berbeda"));
    }
    let mut wet = 0.;
    let mut dry = 0.;
    let mut q = Quality::default();
    for (p, &x) in piles.iter().zip(amounts) {
        if !(0.0..=p.tonase_basah_t).contains(&x) {
            return Err(Error::Invalid("Alokasi di luar rentang stok"));
        }
        let d = x * (1. - p.kadar_air_pct / 100.);
        wet += x;
        dry += d;
        q.al += d * p.al2o3_pct;
        q.si += d * p.rsio2_pct;
        q.fe += d * p.fe2o3_pct;
        q.water += x * p.kadar_air_pct;
    }
    if dry <= 0.
        || ![wet, dry, q.al, q.si, q.fe, q.water]
            .iter()
            .all(|v| v.is_finite())
    {
        return Err(Error::Invalid(
            "Tonase campuran nol atau di luar rentang hitung",
        ));
    }
    q.al /= dry;
    q.si /= dry;
    q.fe /= dry;
    q.water /= wet;
    Ok(BlendResult {
        amounts: amounts.to_vec(),
        wet_t: wet,
        dry_t: dry,
        quality: q,
    })
}
