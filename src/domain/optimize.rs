use super::{BlendResult, EPS, Error, Parameter, Stockpile, Target, blend, diagnose, validate};
use good_lp::{Expression, ResolutionError, Solution, SolverModel, microlp, variable, variables};

#[derive(PartialEq)]
pub(super) enum Goal {
    Fixed,
    Maximum,
    Diagnose,
}

/// Maximum wet mass before trip rounding. Only the quality limits and margins are used.
pub fn maximum(piles: &[Stockpile], limits: &Target) -> Result<BlendResult, Error> {
    validate(piles)?;
    let stock = piles.iter().map(Stockpile::max_take).sum::<f64>();
    if stock == 0. {
        return Err(Error::Invalid("Tidak ada stok tersedia"));
    }
    let target = Target {
        wet_t: stock,
        ..*limits
    };
    target.validate()?;
    if !(stock * 100.).is_finite() {
        return Err(Error::Invalid("Target tonase di luar rentang hitung"));
    }
    let result = match solve(piles, &target, Goal::Maximum) {
        Err(Error::Solver(ResolutionError::Infeasible)) => {
            return Err(Error::Invalid(
                "Batas pengambilan dan mutu tidak dapat dipenuhi bersamaan",
            ));
        }
        result => result?,
    };
    if !diagnose::gaps(&target, result.quality).is_empty() {
        return Err(Error::Invalid("Hasil solver melewati toleransi mutu"));
    }
    Ok(result)
}

pub fn optimize(piles: &[Stockpile], target: &Target) -> Result<BlendResult, Error> {
    validate(piles)?;
    target.validate()?;
    let stock: f64 = piles.iter().map(Stockpile::max_take).sum();
    let minimum: f64 = piles.iter().map(Stockpile::min_take).sum();
    if minimum - target.wet_t > EPS * target.wet_t.min(1.) {
        return Err(Error::Invalid("Target di bawah jumlah minimum pengambilan"));
    }
    if stock == 0. || target.wet_t - stock > EPS {
        return Err(Error::Shortage(target.wet_t - stock));
    }
    // Koefisien kadar pada kendala bisa mencapai 100 persen.
    if !(target.wet_t * 100.).is_finite() {
        return Err(Error::Invalid("Target tonase di luar rentang hitung"));
    }
    // Selisih dalam toleransi tidak boleh memaksa solver mengambil lebih dari stok.
    let feasible_target = Target {
        wet_t: target.wet_t.min(stock).max(minimum),
        ..*target
    };
    match solve(piles, &feasible_target, Goal::Fixed) {
        Err(Error::Solver(ResolutionError::Infeasible)) => {
            Err(diagnose::diagnose(piles, &feasible_target))
        }
        Ok(r) if !diagnose::gaps(target, r.quality).is_empty() => {
            Err(Error::Invalid("Hasil solver melewati toleransi mutu"))
        }
        other => other,
    }
}

pub(super) fn solve(
    piles: &[Stockpile],
    target: &Target,
    goal: Goal,
) -> Result<BlendResult, Error> {
    let mut vars = variables!();
    // Di bawah satu ton, gunakan porsi target agar toleransi absolut solver
    // tidak menutupi selisih yang besar dibanding target.
    let unit = target.wet_t.min(1.);
    let demand = target.wet_t / unit;
    let x: Vec<_> = piles
        .iter()
        .map(|p| {
            vars.add(variable().bounds(p.min_take() / unit..=p.max_take().min(target.wet_t) / unit))
        })
        .collect();
    let total = x.iter().copied().sum::<Expression>();
    let mut constraints = Vec::new();
    let mut objective = if goal == Goal::Maximum {
        -total
    } else {
        constraints.push(total.eq(demand));
        Expression::default()
    };
    for (param, limit) in target.limits() {
        let mut violation = grade_expression(piles, &x, param, limit);
        if goal == Goal::Diagnose {
            let slack = vars.add(variable().min(0.));
            // Batas nol memakai satu poin persen sebagai skala.
            let scale = if limit == 0. { 1. } else { limit };
            objective += slack * (1. / (demand * scale));
            violation -= slack;
        } else if goal == Goal::Fixed && param == Parameter::Al {
            objective -= violation.clone();
        }
        constraints.push(violation.leq(0.));
    }
    let solution = vars
        .minimise(objective)
        .using(microlp)
        .with_all(constraints)
        .solve()?;
    let mut amounts = Vec::with_capacity(x.len());
    for (v, p) in x.into_iter().zip(piles) {
        let amount = solution.value(v) * unit;
        if !(p.min_take() - EPS..=p.max_take() + EPS).contains(&amount) {
            return Err(Error::Invalid("Hasil solver melewati batas stok"));
        }
        amounts.push(amount.clamp(p.min_take(), p.max_take()));
    }
    if goal == Goal::Maximum && amounts.iter().all(|&x| x == 0.) {
        return Err(Error::Invalid(
            "Tidak ada campuran positif yang memenuhi batas mutu dan margin",
        ));
    }
    let result = blend(piles, &amounts)?;
    if goal != Goal::Maximum && (result.wet_t - target.wet_t).abs() > EPS * unit {
        return Err(Error::Invalid("Hasil solver melewati toleransi tonase"));
    }
    Ok(result)
}

pub(super) fn grade_expression(
    piles: &[Stockpile],
    x: &[good_lp::Variable],
    param: Parameter,
    limit: f64,
) -> Expression {
    piles
        .iter()
        .zip(x)
        .map(|(p, &amount)| {
            let basis = if param == Parameter::Water {
                1.
            } else {
                1. - p.kadar_air_pct / 100.
            };
            amount * (basis * param.excess(p.quality(), limit))
        })
        .sum()
}
