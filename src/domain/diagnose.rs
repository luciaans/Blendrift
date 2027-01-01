use super::{EPS, Error, Parameter, Quality, Stockpile, Target, optimize::solve};

pub fn gaps(target: &Target, q: Quality) -> Vec<(Parameter, f64)> {
    target
        .limits()
        .filter_map(|(param, limit)| {
            let gap = param.excess(q, limit);
            (gap > EPS).then_some((param, gap))
        })
        .collect()
}

pub(super) fn diagnose(piles: &[Stockpile], target: &Target) -> Error {
    match solve(piles, target, super::optimize::Goal::Diagnose) {
        Ok(result) => Error::Infeasible(gaps(target, result.quality)),
        Err(err) => err,
    }
}
