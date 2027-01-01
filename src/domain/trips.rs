use super::{EPS, Error, Stockpile, Target, TripPlan, blend, diagnose};
use good_lp::{
    Expression, ResolutionError, Solution, SolutionStatus, SolverModel, WithTimeLimit, microlp,
    variable, variables,
};

const NO_PLAN: &str = "Tidak ada kombinasi rit utuh yang memenuhi stok dan batas mutu";
const TIMEOUT: &str = "Batas waktu optimasi rit tercapai";

fn full_loads(stock: f64, capacity: f64) -> f64 {
    let n = (stock / capacity).floor();
    let next = (n + 1.) * capacity;
    if next.is_finite() && next <= stock + next * f64::EPSILON {
        n + 1.
    } else {
        n
    }
}

/// In maximum mode target.wet_t is the continuous upper bound.
pub fn integer_trips(
    piles: &[Stockpile],
    target: &Target,
    capacity: f64,
    maximum: bool,
) -> Result<TripPlan, Error> {
    super::validate(piles)?;
    target.validate()?;
    let nearest = trip_count(target.wet_t, capacity)? as f64;
    let n = if maximum {
        // Allow for solver noise at an exact multiple without rounding up a partial load.
        full_loads(target.wet_t + EPS.min(capacity * EPS), capacity).min(nearest)
    } else {
        nearest
    };
    if n < 1. {
        return Err(Error::Invalid(NO_PLAN));
    }
    let mut vars = variables!();
    let x: Vec<_> = piles
        .iter()
        .map(|p| {
            vars.add(
                variable()
                    .integer()
                    .min(0.)
                    .max(full_loads(p.tonase_basah_t, capacity).min(n)),
            )
        })
        .collect();
    let total = x.iter().copied().sum::<Expression>();
    let mut constraints = Vec::new();
    let mut objective = if maximum {
        constraints.push(total.clone().leq(n));
        -total
    } else {
        constraints.push(total.eq(n));
        Expression::default()
    };
    for (param, limit) in target.limits() {
        let gap = super::optimize::grade_expression(piles, &x, param, limit);
        if !maximum && param == super::Parameter::Al {
            objective -= gap.clone();
        }
        constraints.push(gap.leq(0.));
    }
    let solution = vars
        .minimise(objective)
        .using(microlp)
        .with_all(constraints)
        .with_time_limit(2.)
        .solve()
        .map_err(|err| match err {
            ResolutionError::Infeasible => Error::Invalid(NO_PLAN),
            ResolutionError::Other(msg) if msg.starts_with("Time limit") => Error::Invalid(TIMEOUT),
            other => Error::Solver(other),
        })?;
    if !matches!(solution.status(), SolutionStatus::Optimal) {
        return Err(Error::Invalid(TIMEOUT));
    }
    let mut counts = Vec::with_capacity(x.len());
    for v in x {
        let count = solution.value(v);
        if !count.is_finite() || count < -EPS || (count - count.round()).abs() > EPS {
            return Err(Error::Invalid("Jumlah rit tidak valid"));
        }
        counts.push(count.round() as u64);
    }
    restore_integer_trips(piles, target, capacity, maximum, counts)
}

pub fn restore_integer_trips(
    piles: &[Stockpile],
    target: &Target,
    capacity: f64,
    maximum: bool,
    counts: Vec<u64>,
) -> Result<TripPlan, Error> {
    target.validate()?;
    let n = trip_count(target.wet_t, capacity)?;
    let total = counts
        .iter()
        .try_fold(0_u64, |sum, &v| sum.checked_add(v))
        .ok_or(Error::Invalid("Jumlah rit tidak valid"))?;
    if total == 0
        || counts.len() != piles.len()
        || (!maximum && total != n)
        || (maximum && (total > n || total as f64 * capacity > target.wet_t + EPS))
        || piles
            .iter()
            .zip(&counts)
            .any(|(p, &c)| c as f64 > full_loads(p.tonase_basah_t, capacity))
    {
        return Err(Error::Invalid(NO_PLAN));
    }
    let plan = plan_from_counts(piles, target, capacity, counts, true)?;
    if !plan.passed {
        return Err(Error::Invalid("Hasil solver melewati toleransi mutu"));
    }
    Ok(plan)
}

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
    plan_from_counts(piles, target, capacity, counts, false)
}

fn plan_from_counts(
    piles: &[Stockpile],
    target: &Target,
    capacity: f64,
    counts: Vec<u64>,
    optimized: bool,
) -> Result<TripPlan, Error> {
    // Hindari kelebihan stok semu akibat perkalian desimal, misalnya 3 × 0,1.
    let loads: Vec<_> = counts
        .iter()
        .zip(piles)
        .map(|(&c, p)| (c as f64 * capacity).min(p.tonase_basah_t))
        .collect();
    let result = blend(piles, &loads)?;
    Ok(TripPlan {
        optimized,
        counts,
        delta_t: result.wet_t - target.wet_t,
        passed: diagnose::gaps(target, result.quality).is_empty(),
        blend: result,
    })
}
