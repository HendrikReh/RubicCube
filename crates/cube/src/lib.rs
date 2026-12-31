//! Rubik's Cube logic with no rendering dependencies.
//!
//! * [`Cube`] is the spatial model: 26 cubies, each with a home cell and a
//!   rotation. Face turns, slices, wide turns and whole-cube rotations are all
//!   the same operation on it, which is what the renderer wants.
//! * [`Solver`] finds short solutions with a parallel two-phase search.
//! * [`method`] solves layer by layer like a person and explains each step.
//! * [`patterns`] holds the named starting positions.

#![forbid(unsafe_code)]

mod contract;
mod cubie;
mod geometry;
pub mod method;
pub mod patterns;
mod solver;
mod spatial;
mod turn;

pub use contract::{Cancellation, SolveError};
pub use cubie::{CubieCube, InvalidState};
pub use geometry::{Axis, Face, InvalidRotation, Rot, Vec3i, cell_of};
pub use patterns::Pattern;
pub use solver::{Limits, Solution, Solver};
pub use spatial::{Cube, Cubie, FaceletError};
pub use turn::{
    InvalidLayers, Layers, ParseTurnError, Turn, format_sequence, inverse_sequence, move_count,
    parse_sequence,
};

/// Opt-in measurements and bounded worker experiments for the local benchmark.
#[cfg(feature = "profiling")]
pub mod profiling {
    pub use crate::solver::{Search, Stats};
}
