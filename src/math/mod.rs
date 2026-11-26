//! Pure mathematical primitives for discrete dynamical systems.

pub mod map;
pub mod orbit;

pub use map::{make_logistic_map, DynamicalMap, LogisticMap};
pub use orbit::{compose, identity, orbit, power};
