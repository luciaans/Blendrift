mod blend;
mod diagnose;
mod model;
mod optimize;
mod trips;
mod validate;

pub use blend::blend;
pub use diagnose::gaps;
pub use model::*;
pub use optimize::{maximum, optimize};
pub use trips::{integer_trips, restore_integer_trips, trip_count, trips};
pub use validate::validate;

const EPS: f64 = 1e-6;
