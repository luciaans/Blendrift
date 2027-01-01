use serde::Deserialize;
use thiserror::Error;

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct Stockpile {
    pub id: String,
    pub nama: String,
    pub tonase_basah_t: f64,
    pub kadar_air_pct: f64,
    pub al2o3_pct: f64,
    pub rsio2_pct: f64,
    pub fe2o3_pct: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_take_t: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_take_t: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_per_wmt: Option<f64>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Quality {
    pub al: f64,
    pub si: f64,
    pub fe: f64,
    pub water: f64,
}

impl Stockpile {
    pub fn has_limits(&self) -> bool {
        self.min_take_t.is_some() || self.max_take_t.is_some()
    }

    pub fn min_take(&self) -> f64 {
        self.min_take_t.unwrap_or(0.)
    }

    pub fn max_take(&self) -> f64 {
        self.max_take_t.unwrap_or(self.tonase_basah_t)
    }

    pub fn allows(&self, wet: f64) -> bool {
        (self.min_take()..=self.max_take()).contains(&wet)
    }

    pub fn quality(&self) -> Quality {
        Quality {
            al: self.al2o3_pct,
            si: self.rsio2_pct,
            fe: self.fe2o3_pct,
            water: self.kadar_air_pct,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
pub enum Basis {
    #[default]
    Wet,
    Dry,
}

impl Basis {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Wet => "WMT",
            Self::Dry => "DMT",
        }
    }

    pub fn factor(self, pile: &Stockpile) -> f64 {
        match self {
            Self::Wet => 1.,
            Self::Dry => 1. - pile.kadar_air_pct / 100.,
        }
    }

    pub fn mass(self, blend: &BlendResult) -> f64 {
        match self {
            Self::Wet => blend.wet_t,
            Self::Dry => blend.dry_t,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub minimize_cost: bool,
    pub tolerance_pct: Option<f64>,
    pub basis: Basis,
    pub tonnes: f64,
    pub al_min: f64,
    pub si_max: f64,
    pub fe_max: Option<f64>,
    pub water_max: Option<f64>,
    pub margin: Quality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    Al,
    Si,
    Fe,
    Water,
}

impl Parameter {
    pub(crate) fn excess(self, q: Quality, limit: f64) -> f64 {
        match self {
            Self::Al => limit - q.al,
            Self::Si => q.si - limit,
            Self::Fe => q.fe - limit,
            Self::Water => q.water - limit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tonnage {
    Short,
    Within,
    Over,
}

impl Target {
    pub fn range(&self) -> Option<(f64, f64)> {
        let allowance = self.tonnes * (self.tolerance_pct? / 100.);
        Some((self.tonnes - allowance, self.tonnes + allowance))
    }

    pub fn tonnage(&self, blend: &BlendResult) -> Option<Tonnage> {
        let (low, high) = self.range()?;
        let mass = self.basis.mass(blend);
        Some(if mass < low - super::EPS {
            Tonnage::Short
        } else if mass > high + super::EPS {
            Tonnage::Over
        } else {
            Tonnage::Within
        })
    }

    pub fn accepts(&self, plan: &TripPlan) -> bool {
        plan.passed
            && self
                .tonnage(&plan.blend)
                .is_none_or(|s| s == Tonnage::Within)
    }

    pub fn limits(&self) -> impl Iterator<Item = (Parameter, f64)> {
        use Parameter::*;
        [
            Some((Al, self.al_min + self.margin.al)),
            Some((Si, self.si_max - self.margin.si)),
            self.fe_max.map(|v| (Fe, v - self.margin.fe)),
            self.water_max.map(|v| (Water, v - self.margin.water)),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Debug)]
pub struct BlendResult {
    /// Tonase basah sesuai urutan stockpile masukan.
    pub amounts: Vec<f64>,
    pub wet_t: f64,
    pub dry_t: f64,
    pub quality: Quality,
}

impl BlendResult {
    pub fn cost(&self, piles: &[Stockpile]) -> Option<f64> {
        if piles.len() != self.amounts.len() {
            return None;
        }
        piles
            .iter()
            .zip(&self.amounts)
            .map(|(p, wet)| Some(p.cost_per_wmt? * wet))
            .sum()
    }
}

#[derive(Debug)]
pub struct TripPlan {
    pub optimized: bool,
    pub counts: Vec<u64>,
    pub blend: BlendResult,
    pub delta_t: f64,
    pub passed: bool,
}

#[derive(Debug)]
pub struct Output {
    pub maximum: bool,
    pub target: Target,
    pub blend: BlendResult,
    pub capacity: Option<f64>,
    pub trips: Option<Result<TripPlan, Error>>,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Stockpile ke-{row}, {field}: {reason}")]
    Stockpile {
        row: usize,
        field: &'static str,
        reason: &'static str,
    },
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Stok kurang {0:.2} t")]
    Shortage(f64),
    #[error("Salah satu kompromi terdekat (selisih poin persen): {0:?}")]
    Infeasible(Vec<(Parameter, f64)>),
    #[error("Optimasi gagal: {0}")]
    Solver(#[from] good_lp::ResolutionError),
}
