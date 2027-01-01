use super::{EPS, Error, Stockpile, Target, TripPlan, blend, diagnose};

/// Jumlah rit berdasarkan tonase target saja, sebelum pemeriksaan stok dan mutu.
pub fn trip_count(wet_t: f64, capacity: f64) -> Result<u64, Error> {
    if !capacity.is_finite() || capacity <= 0. {
        return Err(Error::Invalid("Kapasitas truk harus positif dan hingga"));
    }
    let ratio = wet_t / capacity;
    // Pembagian desimal bisa jatuh satu langkah f64 di bawah setengah rit.
    let n = if ratio.fract() > 0. && ratio.next_up().fract() == 0.5 {
        ratio.ceil()
    } else {
        ratio.round()
    };
    if !(1.0..=9_007_199_254_740_991.).contains(&n) {
        return Err(Error::Invalid("Jumlah rit nol atau di luar rentang hitung"));
    }
    Ok(n as u64)
}

pub fn trips(
    piles: &[Stockpile],
    target: &Target,
    amounts: &[f64],
    capacity: f64,
) -> Result<TripPlan, Error> {
    target.validate()?;
    let input = blend(piles, amounts)?;
    if (input.wet_t - target.wet_t).abs() > EPS {
        return Err(Error::Invalid("Tonase alokasi berbeda dari target"));
    }
    let n = trip_count(target.wet_t, capacity)?;
    let mut remaining = n;
    let mut counts = Vec::new();
    let mut order = Vec::new();
    for (i, (&x, p)) in amounts.iter().zip(piles).enumerate() {
        let quota = x / input.wet_t * n as f64;
        let count = (quota.floor() as u64)
            .min((p.tonase_basah_t / capacity).floor() as u64)
            .min(remaining);
        counts.push(count);
        remaining -= count;
        order.push((i, quota - count as f64));
    }
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    while remaining > 0 {
        let before = remaining;
        for &(i, _) in &order {
            let load = (counts[i] + 1) as f64 * capacity;
            if load <= piles[i].tonase_basah_t + load * f64::EPSILON {
                counts[i] += 1;
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
        if remaining == before {
            return Err(Error::Invalid("Stok tidak cukup untuk rit penuh"));
        }
    }
    // Hindari kelebihan stok semu akibat perkalian desimal, misalnya 3 × 0,1.
    let loads: Vec<_> = counts
        .iter()
        .zip(piles)
        .map(|(&c, p)| (c as f64 * capacity).min(p.tonase_basah_t))
        .collect();
    let result = blend(piles, &loads)?;
    Ok(TripPlan {
        counts,
        delta_t: result.wet_t - target.wet_t,
        passed: diagnose::gaps(target, result.quality).is_empty(),
        blend: result,
    })
}
