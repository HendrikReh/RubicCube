//! Rubik's Cube logic with no rendering dependencies.
//!
//! * [`Cube`] is the spatial model: 26 cubies, each with a home cell and a
//!   rotation. Face turns, slices, wide turns and whole-cube rotations are all
//!   the same operation on it, which is what the renderer wants.
//! * [`Solver`] finds short solutions with a parallel two-phase search.
//! * [`method`] solves layer by layer like a person and explains each step.
//! * [`patterns`] holds the named starting positions.

mod cubie;
mod geometry;
pub mod method;
pub mod patterns;
mod solver;
mod spatial;
mod turn;

pub use cubie::CubieCube;
pub use geometry::{Axis, Face, Rot, Vec3i, cell_of};
pub use patterns::Pattern;
pub use solver::{Limits, Solution, Solver};
pub use spatial::{Cube, Cubie};
pub use turn::{ParseTurnError, Turn, format_sequence, inverse_sequence, parse_sequence};
