use super::{Basis, EPS, Error, Stockpile, Target, TripPlan, blend, diagnose};
use good_lp::{
    Expression, ResolutionError, Solution, SolutionStatus, SolverModel, WithTimeLimit, microlp,
    variable, variables,
};

const NO_PLAN: &str = "Tidak ada kombinasi rit utuh yang memenuhi stok dan batas mutu";
const TIMEOUT: &str = "Batas waktu optimasi rit tercapai";
const LIMITS: &str = "Batas pengambilan tidak dapat dipenuhi dengan rit utuh";

fn full_loads(stock: f64, capacity: f64) -> f64 {
    let n = (stock / capacity).floor();
    let next = (n + 1.) * capacity;
    if next.is_finite() && next <= stock + next * f64::EPSILON {
        n + 1.
    } else {
        n
    }
}

fn trip_bounds(p: &Stockpile, capacity: f64, n: u64) -> Result<(u64, u64), Error> {
    let min = p.min_take();
    let floor = (min / capacity).floor();
    let low = if min > 0. && (floor == 0. || floor * capacity + min * f64::EPSILON < min) {
        floor + 1.
    } else {
        floor
    };
    let high = full_loads(p.max_take(), capacity).min(n as f64);
    if low > high {
        return Err(Error::Invalid(LIMITS));
    }
    Ok((low as u64, high as u64))
}

/// In maximum mode target.tonnes is the continuous upper bound.
pub fn integer_trips(
    piles: &[Stockpile],
    target: &Target,
    capacity: f64,
    maximum: bool,
) -> Result<TripPlan, Error> {
    super::validate(piles)?;
    target.validate()?;
    let dry = target.basis == Basis::Dry;
    let wet_bound = if dry {
        piles.iter().map(Stockpile::max_take).sum()
    } else {
        target.tonnes
    };
    let nearest = trip_count(wet_bound, capacity)? as f64;
    let n = if maximum && !dry {
        // Allow for solver noise at an exact multiple without rounding up a partial load.
        full_loads(target.tonnes + EPS.min(capacity * EPS), capacity).min(nearest)
    } else {
        nearest
    };
    if n < 1. {
        return Err(Error::Invalid(NO_PLAN));
    }
    let mut vars = variables!();
    let mut x = Vec::with_capacity(piles.len());
    for p in piles {
        let (low, high) = trip_bounds(p, capacity, n as u64)?;
        x.push(vars.add(variable().integer().min(low as f64).max(high as f64)));
    }
    let total = super::optimize::mass_expression(piles, &x, target.basis);
    let mut constraints = Vec::new();
    let mut objective = if dry {
        // Each full truck carries a different dry mass, depending on its source.
        let demand = target.tonnes / capacity;
        constraints.push(x.iter().copied().sum::<Expression>().geq(1.));
        if maximum {
            constraints.push(total.clone().leq(demand + EPS.min(EPS / capacity)));
            -total
        } else {
            let deviation = vars.add(variable().min(0.));
            constraints.push((total.clone() - deviation).leq(demand));
            constraints.push((total + deviation).geq(demand));
            Expression::from(deviation)
        }
    } else if maximum {
        constraints.push(total.clone().leq(n));
        -total
    } else {
        constraints.push(total.eq(n));
        Expression::default()
    };
    if !maximum && target.minimize_cost {
        let cost = super::optimize::cost_expression(piles, &x)?;
        if dry {
            // Keep the closest feasible dry mass before minimizing cost.
            let nearest = integer_trips(
                piles,
                &Target {
                    minimize_cost: false,
                    ..*target
                },
                capacity,
                false,
            )?;
            constraints.push(objective.leq(nearest.delta_t.abs() / capacity));
        }
        objective = cost;
    }
    for (param, limit) in target.limits() {
        let gap = super::optimize::grade_expression(piles, &x, param, limit);
        if !maximum && !target.minimize_cost && !dry && param == super::Parameter::Al {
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
    super::validate(piles)?;
    target.validate()?;
    let dry = target.basis == Basis::Dry;
    let n = trip_count(
        if dry {
            piles.iter().map(Stockpile::max_take).sum()
        } else {
            target.tonnes
        },
        capacity,
    )?;
    let total = counts
        .iter()
        .try_fold(0_u64, |sum, &v| sum.checked_add(v))
        .ok_or(Error::Invalid("Jumlah rit tidak valid"))?;
    if total == 0 || counts.len() != piles.len() || total > n || (!dry && !maximum && total != n) {
        return Err(Error::Invalid(NO_PLAN));
    }
    let plan = plan_from_counts(piles, target, capacity, counts, true)?;
    if maximum && plan.delta_t > EPS {
        return Err(Error::Invalid(NO_PLAN));
    }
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
    if piles.iter().zip(amounts).any(|(p, &x)| !p.allows(x)) {
        return Err(Error::Invalid("Alokasi di luar batas pengambilan"));
    }
    if (target.basis.mass(&input) - target.tonnes).abs() > EPS {
        return Err(Error::Invalid("Tonase alokasi berbeda dari target"));
    }
    let n = trip_count(
        if target.basis == Basis::Dry {
            input.wet_t
        } else {
            target.tonnes
        },
        capacity,
    )?;
    let mut remaining = n;
    let mut counts = Vec::with_capacity(piles.len());
    let mut upper = Vec::with_capacity(piles.len());
    // Reserve mandatory loads before distributing the remaining quota.
    for p in piles {
        let (low, high) = trip_bounds(p, capacity, n)?;
        remaining = remaining.checked_sub(low).ok_or(Error::Invalid(LIMITS))?;
        counts.push(low);
        upper.push(high);
    }
    let mut order = Vec::new();
    for (i, &x) in amounts.iter().enumerate() {
        let quota = x / input.wet_t * n as f64;
        let extra = (quota.floor() as u64)
            .min(upper[i])
            .saturating_sub(counts[i])
            .min(remaining);
        counts[i] += extra;
        remaining -= extra;
        order.push((i, quota - counts[i] as f64));
    }
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    while remaining > 0 {
        let before = remaining;
        for &(i, _) in &order {
            if counts[i] < upper[i] {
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
    let mut loads = Vec::with_capacity(piles.len());
    for (&count, p) in counts.iter().zip(piles) {
        let wet = count as f64 * capacity;
        let tol = wet * f64::EPSILON;
        if !wet.is_finite() || wet + tol < p.min_take() || wet > p.max_take() + tol {
            return Err(Error::Invalid(LIMITS));
        }
        loads.push(wet.clamp(p.min_take(), p.max_take()));
    }
    let result = blend(piles, &loads)?;
    Ok(TripPlan {
        optimized,
        counts,
        delta_t: target.basis.mass(&result) - target.tonnes,
        passed: diagnose::gaps(target, result.quality).is_empty(),
        blend: result,
    })
}
