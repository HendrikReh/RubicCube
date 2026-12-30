//! Named starting positions.

use crate::turn::{Turn, parse_sequence};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// Stable key used in saved high scores.
    pub id: &'static str,
    pub name: &'static str,
    sequence: &'static str,
}

impl Pattern {
    /// The built-in notation is read-only so `turns` can rely on its validity.
    ///
    /// ```compile_fail
    /// let mut pattern = cube::patterns::PATTERNS[0];
    /// pattern.sequence = "Q";
    /// ```
    pub const fn sequence(&self) -> &'static str {
        self.sequence
    }

    pub fn turns(&self) -> Vec<Turn> {
        parse_sequence(self.sequence).expect("built-in patterns are valid")
    }
}

const fn pattern(id: &'static str, name: &'static str, sequence: &'static str) -> Pattern {
    Pattern { id, name, sequence }
}

/// Roughly from easiest to hardest to undo.
pub const PATTERNS: [Pattern; 12] = [
    pattern("checkerboard", "Checkerboard", "U2 D2 F2 B2 L2 R2"),
    pattern("six-spots", "Six spots", "U D' R L' F B' U D'"),
    pattern("four-spots", "Four spots", "F2 B2 U D' R2 L2 U D'"),
    pattern("tetris", "Tetris", "L R F B U' D' L' R'"),
    pattern("twister", "Twister", "F R' U L F' L' F U' R U L' U' L F'"),
    pattern("anaconda", "Anaconda", "L U B' U' R L' B R' F B' D R D' F'"),
    pattern("crosses", "Crosses", "R2 L' D F2 R' D' R' L U' D R D B2 R' U D2"),
    pattern("cube-in-cube", "Cube in cube", "F L F U' R U F2 L2 U' L' B D' B' L2 U"),
    pattern("nested-cubes", "Nested cubes", "U' L' U' F' R2 B' R F U B2 U B' L U' F U R F'"),
    pattern("stripes", "Stripes", "F U F R L2 B D' R D2 L D' B R2 L F U F"),
    pattern("wire", "Wire", "R L F B R L F B R L F B R2 B2 L2 R2 B2 L2"),
    pattern("superflip", "Superflip", "U R2 F B R B2 R U2 L B2 R U' D' R2 F R' L B2 U2 F2"),
];

pub fn by_id(id: &str) -> Option<&'static Pattern> {
    PATTERNS.iter().find(|p| p.id == id)
}
