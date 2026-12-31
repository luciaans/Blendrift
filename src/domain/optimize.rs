use super::{BlendResult, EPS, Error, Parameter, Stockpile, Target, blend, diagnose, validate};
use good_lp::{Expression, ResolutionError, Solution, SolverModel, microlp, variable, variables};

pub fn optimize(piles: &[Stockpile], target: &Target) -> Result<BlendResult, Error> {
    validate(piles)?;
    target.validate()?;
    let stock: f64 = piles.iter().map(|p| p.tonase_basah_t).sum();
    if stock == 0. || target.wet_t - stock > EPS {
        return Err(Error::Shortage(target.wet_t - stock));
    }
    // Selisih dalam toleransi tidak boleh memaksa solver mengambil lebih dari stok.
    let feasible_target = Target {
        wet_t: target.wet_t.min(stock),
        ..*target
    };
    match solve(piles, &feasible_target, false) {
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
    elastic: bool,
) -> Result<BlendResult, Error> {
    let mut vars = variables!();
    let x: Vec<_> = piles
        .iter()
        .map(|p| vars.add(variable().bounds(0.0..=p.tonase_basah_t)))
        .collect();
    let mut constraints = vec![x.iter().copied().sum::<Expression>().eq(target.wet_t)];
    let mut objective = Expression::default();
    for (param, limit) in target.limits() {
        let mut violation: Expression = piles
            .iter()
            .zip(&x)
            .map(|(p, &amount)| {
                let basis = if param == Parameter::Water {
                    1.
                } else {
                    1. - p.kadar_air_pct / 100.
                };
                amount * (basis * param.excess(p.quality(), limit))
            })
            .sum();
        if elastic {
            let slack = vars.add(variable().min(0.));
            // Batas nol memakai satu poin persen sebagai skala.
            let scale = if limit == 0. { 1. } else { limit };
            objective += slack * (1. / (target.wet_t * scale));
            violation -= slack;
        } else if param == Parameter::Al {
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
        let amount = solution.value(v);
        if !(-EPS..=p.tonase_basah_t + EPS).contains(&amount) {
            return Err(Error::Invalid("Hasil solver melewati batas stok"));
        }
        amounts.push(amount.clamp(0., p.tonase_basah_t));
    }
    let result = blend(piles, &amounts)?;
    if (result.wet_t - target.wet_t).abs() > EPS {
        return Err(Error::Invalid("Hasil solver melewati toleransi tonase"));
    }
    Ok(result)
}
