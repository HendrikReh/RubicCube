//! Turns and their notation.

use crate::geometry::{Axis, Face, Rot};
use std::fmt;

/// The six contiguous layer selections with standard notation.
/// The low bit denotes -1, the next bit the middle, and the high bit +1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Layers {
    Negative = 1,
    Middle = 2,
    NegativeWide = 3,
    Positive = 4,
    PositiveWide = 6,
    All = 7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLayers(pub u8);

impl fmt::Display for InvalidLayers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid layer mask {:#b}", self.0)
    }
}
impl std::error::Error for InvalidLayers {}

impl TryFrom<u8> for Layers {
    type Error = InvalidLayers;
    fn try_from(mask: u8) -> Result<Self, Self::Error> {
        match mask {
            1 => Ok(Self::Negative),
            2 => Ok(Self::Middle),
            3 => Ok(Self::NegativeWide),
            4 => Ok(Self::Positive),
            6 => Ok(Self::PositiveWide),
            7 => Ok(Self::All),
            _ => Err(InvalidLayers(mask)),
        }
    }
}

impl Layers {
    pub const ALL: [Self; 6] = [
        Self::Negative,
        Self::Middle,
        Self::NegativeWide,
        Self::Positive,
        Self::PositiveWide,
        Self::All,
    ];

    pub fn contains(self, coordinate: i8) -> bool {
        (-1..=1).contains(&coordinate) && (self as u8) & (1 << (coordinate + 1)) != 0
    }

    fn mirrored(self) -> Self {
        match self {
            Self::Negative => Self::Positive,
            Self::Positive => Self::Negative,
            Self::NegativeWide => Self::PositiveWide,
            Self::PositiveWide => Self::NegativeWide,
            Self::Middle | Self::All => self,
        }
    }
}

/// A non-identity rotation. Both signs of a half turn have the same effect.
///
/// ```
/// use cube::{Axis, Layers, Turn};
/// let layers = Layers::try_from(0b110).unwrap();
/// assert_eq!(Turn::new(Axis::X, layers, -2).unwrap().to_string(), "Rw2");
/// assert_eq!(Turn::new(Axis::X, layers, 4), None);
/// assert!(Layers::try_from(0b101).is_err());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    axis: Axis,
    layers: Layers,
    quarters: i8,
}

/// Symbol, axis, layers, and quarters about +axis of the unprimed turn.
const SYMBOLS: [(&str, Axis, Layers, i8); 18] = [
    ("R", Axis::X, Layers::Positive, -1),
    ("L", Axis::X, Layers::Negative, 1),
    ("M", Axis::X, Layers::Middle, 1),
    ("Rw", Axis::X, Layers::PositiveWide, -1),
    ("Lw", Axis::X, Layers::NegativeWide, 1),
    ("x", Axis::X, Layers::All, -1),
    ("U", Axis::Y, Layers::Positive, -1),
    ("D", Axis::Y, Layers::Negative, 1),
    ("E", Axis::Y, Layers::Middle, 1),
    ("Uw", Axis::Y, Layers::PositiveWide, -1),
    ("Dw", Axis::Y, Layers::NegativeWide, 1),
    ("y", Axis::Y, Layers::All, -1),
    ("F", Axis::Z, Layers::Positive, -1),
    ("B", Axis::Z, Layers::Negative, 1),
    ("S", Axis::Z, Layers::Middle, -1),
    ("Fw", Axis::Z, Layers::PositiveWide, -1),
    ("Bw", Axis::Z, Layers::NegativeWide, 1),
    ("z", Axis::Z, Layers::All, -1),
];

impl Turn {
    /// Count clockwise looking at the face from outside.
    pub fn face(face: Face, clockwise: i8) -> Option<Self> {
        let layers = if face.sign() > 0 { Layers::Positive } else { Layers::Negative };
        Self::new(face.axis(), layers, -face.sign() * clockwise.rem_euclid(4))
    }

    /// Quarter turns about the positive axis by the right-hand rule.
    /// No movement, including a full revolution, gives `None`.
    pub fn new(axis: Axis, layers: Layers, quarters: i8) -> Option<Self> {
        let quarters = match quarters.rem_euclid(4) {
            0 => return None,
            3 => -1,
            q => q,
        };
        Some(Self { axis, layers, quarters })
    }

    pub const fn axis(self) -> Axis {
        self.axis
    }
    pub const fn layers(self) -> Layers {
        self.layers
    }
    pub const fn quarters(self) -> i8 {
        self.quarters
    }

    pub fn inverse(self) -> Self {
        Self { quarters: if self.quarters == 2 { 2 } else { -self.quarters }, ..self }
    }

    /// Whole-cube rotations change the view, not the puzzle.
    pub fn is_whole_cube(self) -> bool {
        self.layers == Layers::All
    }

    /// Both turns move the same layers, so they add up to a single turn.
    pub fn same_layers(self, other: Turn) -> bool {
        self.axis == other.axis && self.layers == other.layers
    }

    /// What is left of `self` after `done`; `None` if nothing is left.
    /// Only meaningful when [`Turn::same_layers`] holds.
    pub fn remaining_after(self, done: Turn) -> Option<Turn> {
        Turn::new(self.axis, self.layers, self.quarters - done.quarters)
    }

    pub fn contains_layer(self, coordinate: i8) -> bool {
        self.layers.contains(coordinate)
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
            Self { axis, ..self }
        } else {
            Self { axis, layers: self.layers.mirrored(), ..self.inverse() }
        }
    }
}

impl fmt::Display for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (symbol, _, _, base) = SYMBOLS
            .iter()
            .find(|(_, axis, layers, _)| *axis == self.axis && *layers == self.layers)
            .copied()
            .expect("every axis and layer selection has a symbol");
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
        Turn::new(axis, layers, quarters).ok_or_else(error)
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

/// RubicCube counts each logical move once, including a half, wide or slice
/// turn. Reorienting the entire cube costs zero.
///
/// ```
/// use cube::{move_count,parse_sequence};
/// let turns = parse_sequence("R2 x M' y2 Fw").unwrap();
/// assert_eq!(move_count(&turns), 3);
/// ```
pub fn move_count<'a>(turns: impl IntoIterator<Item = &'a Turn>) -> usize {
    turns.into_iter().filter(|t| !t.is_whole_cube()).count()
}
