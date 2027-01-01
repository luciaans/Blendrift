use super::{BlendResult, EPS, Error, Parameter, Stockpile, Target, blend, diagnose, validate};
use good_lp::{Expression, ResolutionError, Solution, SolverModel, microlp, variable, variables};

#[derive(PartialEq)]
pub(super) enum Goal {
    Fixed,
    Maximum,
    Diagnose,
}

/// Maximum mass on the selected basis before trip rounding.
pub fn maximum(piles: &[Stockpile], limits: &Target) -> Result<BlendResult, Error> {
    validate(piles)?;
    let stock = piles
        .iter()
        .map(|p| p.max_take() * limits.basis.factor(p))
        .sum::<f64>();
    if stock == 0. {
        return Err(Error::Invalid("Tidak ada stok tersedia"));
    }
    let target = Target {
        tonnes: stock,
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

pub(super) fn cost_expression(
    piles: &[Stockpile],
    x: &[good_lp::Variable],
) -> Result<Expression, Error> {
    piles
        .iter()
        .zip(x)
        .enumerate()
        .map(|(i, (p, &v))| {
            let rate = p.cost_per_wmt.ok_or(Error::Stockpile {
                row: i + 1,
                field: "cost_per_wmt",
                reason: "isi biaya per WMT untuk setiap stockpile",
            })?;
            Ok(v * rate)
        })
        .sum()
}

pub fn optimize(piles: &[Stockpile], target: &Target) -> Result<BlendResult, Error> {
    validate(piles)?;
    target.validate()?;
    let stock: f64 = piles
        .iter()
        .map(|p| p.max_take() * target.basis.factor(p))
        .sum();
    let minimum: f64 = piles
        .iter()
        .map(|p| p.min_take() * target.basis.factor(p))
        .sum();
    if minimum - target.tonnes > EPS * target.tonnes.min(1.) {
        return Err(Error::Invalid("Target di bawah jumlah minimum pengambilan"));
    }
    if stock == 0. || target.tonnes - stock > EPS {
        return Err(Error::Shortage(target.tonnes - stock));
    }
    // Koefisien kadar pada kendala bisa mencapai 100 persen.
    if !(target.tonnes * 100.).is_finite() {
        return Err(Error::Invalid("Target tonase di luar rentang hitung"));
    }
    // Selisih dalam toleransi tidak boleh memaksa solver mengambil lebih dari stok.
    let feasible_target = Target {
        tonnes: target.tonnes.min(stock).max(minimum),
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
    let unit = target.tonnes.min(1.);
    let demand = target.tonnes / unit;
    let x: Vec<_> = piles
        .iter()
        .map(|p| {
            let upper = p
                .max_take()
                .min(target.tonnes / target.basis.factor(p))
                .max(p.min_take());
            vars.add(variable().bounds(p.min_take() / unit..=upper / unit))
        })
        .collect();
    let total = mass_expression(piles, &x, target.basis);
    let mut constraints = Vec::new();
    let mut objective = if goal == Goal::Maximum {
        -total
    } else {
        constraints.push(total.eq(demand));
        if goal == Goal::Fixed && target.minimize_cost {
            cost_expression(piles, &x)?
        } else {
            Expression::default()
        }
    };
    for (param, limit) in target.limits() {
        let mut violation = grade_expression(piles, &x, param, limit);
        if goal == Goal::Diagnose {
            let slack = vars.add(variable().min(0.));
            // Batas nol memakai satu poin persen sebagai skala.
            let scale = if limit == 0. { 1. } else { limit };
            objective += slack * (1. / (demand * scale));
            violation -= slack;
        } else if goal == Goal::Fixed && !target.minimize_cost && param == Parameter::Al {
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
    if goal != Goal::Maximum && (target.basis.mass(&result) - target.tonnes).abs() > EPS * unit {
        return Err(Error::Invalid("Hasil solver melewati toleransi tonase"));
    }
    Ok(result)
}

pub(super) fn mass_expression(
    piles: &[Stockpile],
    x: &[good_lp::Variable],
    basis: super::Basis,
) -> Expression {
    piles.iter().zip(x).map(|(p, &v)| v * basis.factor(p)).sum()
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
