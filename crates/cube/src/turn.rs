//! Turns and their notation.

use crate::geometry::{Axis, Face, Rot};
use std::fmt;

/// A rotation of one or more parallel layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    pub axis: Axis,
    /// Bit 0 is the layer at -1, bit 1 the middle, bit 2 the layer at +1.
    pub layers: u8,
    /// Quarter turns about +axis by the right-hand rule: -1, 1 or 2.
    pub quarters: i8,
}

/// Symbol, axis, layers, and quarters about +axis of the unprimed turn.
const SYMBOLS: [(&str, Axis, u8, i8); 18] = [
    ("R", Axis::X, 0b100, -1),
    ("L", Axis::X, 0b001, 1),
    ("M", Axis::X, 0b010, 1),
    ("Rw", Axis::X, 0b110, -1),
    ("Lw", Axis::X, 0b011, 1),
    ("x", Axis::X, 0b111, -1),
    ("U", Axis::Y, 0b100, -1),
    ("D", Axis::Y, 0b001, 1),
    ("E", Axis::Y, 0b010, 1),
    ("Uw", Axis::Y, 0b110, -1),
    ("Dw", Axis::Y, 0b011, 1),
    ("y", Axis::Y, 0b111, -1),
    ("F", Axis::Z, 0b100, -1),
    ("B", Axis::Z, 0b001, 1),
    ("S", Axis::Z, 0b010, -1),
    ("Fw", Axis::Z, 0b110, -1),
    ("Bw", Axis::Z, 0b011, 1),
    ("z", Axis::Z, 0b111, -1),
];

impl Turn {
    pub const ALL_LAYERS: u8 = 0b111;

    /// `clockwise` is counted looking at the face from outside: 1, 2 or -1 (or 3).
    pub fn face(face: Face, clockwise: i8) -> Turn {
        let layers = if face.sign() > 0 { 0b100 } else { 0b001 };
        Turn::new(face.axis(), layers, -face.sign() * clockwise)
    }

    pub fn new(axis: Axis, layers: u8, quarters: i8) -> Turn {
        let quarters = match quarters.rem_euclid(4) {
            3 => -1,
            q => q,
        };
        Turn { axis, layers, quarters }
    }

    pub fn inverse(self) -> Turn {
        Turn::new(self.axis, self.layers, -self.quarters)
    }

    /// Whole-cube rotations change the view, not the puzzle.
    pub fn is_whole_cube(self) -> bool {
        self.layers == Self::ALL_LAYERS
    }

    /// Both turns move the same layers, so they add up to a single turn.
    pub fn same_layers(self, other: Turn) -> bool {
        self.axis == other.axis && self.layers == other.layers
    }

    /// What is left of `self` after `done`; `None` if nothing is left.
    /// Only meaningful when [`Turn::same_layers`] holds.
    pub fn remaining_after(self, done: Turn) -> Option<Turn> {
        let left = Turn::new(self.axis, self.layers, self.quarters - done.quarters);
        (left.quarters != 0).then_some(left)
    }

    pub fn contains_layer(self, coordinate: i8) -> bool {
        self.layers & (1 << (coordinate + 1)) != 0
    }

    pub fn rotation(self) -> Rot {
        Rot::quarter_turns(self.axis, self.quarters)
    }

    /// The same physical turn, named in a frame that has been rotated by `by`.
    pub fn rotated(self, by: &Rot) -> Turn {
        let mut v = [0i8; 3];
        v[self.axis.index()] = 1;
        let target = by.apply(v);
        let index = target.iter().position(|&c| c != 0).expect("unit vector");
        let axis = Axis::ALL[index];
        if target[index] > 0 {
            Turn::new(axis, self.layers, self.quarters)
        } else {
            let l = self.layers;
            let mirrored = (l & 0b010) | ((l & 1) << 2) | ((l >> 2) & 1);
            Turn::new(axis, mirrored, -self.quarters)
        }
    }
}

impl fmt::Display for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (symbol, _, _, base) = SYMBOLS
            .iter()
            .find(|(_, axis, layers, _)| *axis == self.axis && *layers == self.layers)
            .copied()
            .unwrap_or(("?", self.axis, self.layers, 1));
        let suffix = match self.quarters {
            2 => "2",
            q if q == base => "",
            _ => "'",
        };
        write!(f, "{symbol}{suffix}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseTurnError(pub String);

impl fmt::Display for ParseTurnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a cube turn: {:?}", self.0)
    }
}

impl std::error::Error for ParseTurnError {}

impl std::str::FromStr for Turn {
    type Err = ParseTurnError;

    /// Accepts `R`, `R'`, `R2`, slices `M E S`, wide turns `Rw` or `r`, and
    /// whole-cube rotations `x y z`.
    fn from_str(s: &str) -> Result<Turn, ParseTurnError> {
        let error = || ParseTurnError(s.to_owned());
        let split = s.find(['\'', '2']).unwrap_or(s.len());
        let (symbol, suffix) = s.split_at(split);
        let symbol = match symbol {
            "r" => "Rw",
            "l" => "Lw",
            "u" => "Uw",
            "d" => "Dw",
            "f" => "Fw",
            "b" => "Bw",
            other => other,
        };
        let &(_, axis, layers, base) =
            SYMBOLS.iter().find(|(name, ..)| *name == symbol).ok_or_else(error)?;
        let quarters = match suffix {
            "" => base,
            "'" => -base,
            "2" | "2'" => 2,
            _ => return Err(error()),
        };
        Ok(Turn::new(axis, layers, quarters))
    }
}

pub fn parse_sequence(s: &str) -> Result<Vec<Turn>, ParseTurnError> {
    s.split_whitespace().map(str::parse).collect()
}

pub fn format_sequence(turns: &[Turn]) -> String {
    turns.iter().map(Turn::to_string).collect::<Vec<_>>().join(" ")
}

pub fn inverse_sequence(turns: &[Turn]) -> Vec<Turn> {
    turns.iter().rev().map(|t| t.inverse()).collect()
}
