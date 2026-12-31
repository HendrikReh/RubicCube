//! The compact permutation/orientation form used by the solver.

use crate::geometry::{Face, Face::*, known_cell as cell_of};
use crate::spatial::Cube;
use crate::turn::Turn;
use std::sync::LazyLock;

/// Faces touched by each corner slot: the U/D face first, then clockwise.
pub(crate) const CORNERS: [[Face; 3]; 8] =
    [[U, R, F], [U, F, L], [U, L, B], [U, B, R], [D, F, R], [D, L, F], [D, B, L], [D, R, B]];

/// Faces touched by each edge slot. The last four form the middle (E) slice.
pub(crate) const EDGES: [[Face; 2]; 12] = [
    [U, R],
    [U, F],
    [U, L],
    [U, B],
    [D, R],
    [D, F],
    [D, L],
    [D, B],
    [F, R],
    [F, L],
    [B, L],
    [B, R],
];

/// Why raw compact coordinates do not describe a reachable cube.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidState {
    Corners,
    Edges,
    Twist,
    Flip,
    Parity,
}
impl std::fmt::Display for InvalidState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Corners => "invalid corner permutation",
            Self::Edges => "invalid edge permutation",
            Self::Twist => "invalid corner twists",
            Self::Flip => "invalid edge flips",
            Self::Parity => "edge and corner permutation parity differ",
        })
    }
}
impl std::error::Error for InvalidState {}

fn permutation<const N: usize>(values: &[u8; N]) -> bool {
    let mut seen = [false; N];
    for &v in values {
        let Some(slot) = seen.get_mut(v as usize) else { return false };
        if std::mem::replace(slot, true) {
            return false;
        }
    }
    true
}

/// Which piece sits in each slot, and how it is twisted there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubieCube {
    pub(crate) corner_perm: [u8; 8],
    pub(crate) corner_twist: [u8; 8],
    pub(crate) edge_perm: [u8; 12],
    pub(crate) edge_flip: [u8; 12],
}

/// The 18 face turns, indexed `face * 3 + (clockwise quarters - 1)`.
pub(crate) static FACE_TURNS: LazyLock<[CubieCube; 18]> = LazyLock::new(|| {
    std::array::from_fn(|m| CubieCube::from_cube(&Cube::from_sequence(&[turn_of(m)])))
});

pub(crate) fn turn_of(index: usize) -> Turn {
    Turn::face(Face::ALL[index / 3], (index % 3) as i8 + 1).expect("one to three quarter turns")
}

impl CubieCube {
    pub const SOLVED: CubieCube = CubieCube {
        corner_perm: [0, 1, 2, 3, 4, 5, 6, 7],
        corner_twist: [0; 8],
        edge_perm: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        edge_flip: [0; 12],
    };

    /// Construct a fixed-centre state in URFDLB slot order.
    /// See the cube model guide for slot names and orientation conventions.
    pub fn try_from_parts(
        corner_perm: [u8; 8],
        corner_twist: [u8; 8],
        edge_perm: [u8; 12],
        edge_flip: [u8; 12],
    ) -> Result<Self, InvalidState> {
        if !permutation(&corner_perm) {
            return Err(InvalidState::Corners);
        }
        if !permutation(&edge_perm) {
            return Err(InvalidState::Edges);
        }
        if corner_twist.iter().any(|&n| n > 2) || !corner_twist.iter().sum::<u8>().is_multiple_of(3)
        {
            return Err(InvalidState::Twist);
        }
        if edge_flip.iter().any(|&n| n > 1) || !edge_flip.iter().sum::<u8>().is_multiple_of(2) {
            return Err(InvalidState::Flip);
        }
        if is_odd(&corner_perm) != is_odd(&edge_perm) {
            return Err(InvalidState::Parity);
        }
        Ok(Self { corner_perm, corner_twist, edge_perm, edge_flip })
    }

    pub fn corner_perm(&self) -> &[u8; 8] {
        &self.corner_perm
    }
    pub fn corner_twist(&self) -> &[u8; 8] {
        &self.corner_twist
    }
    pub fn edge_perm(&self) -> &[u8; 12] {
        &self.edge_perm
    }
    pub fn edge_flip(&self) -> &[u8; 12] {
        &self.edge_flip
    }

    /// Read a position in the frame defined by the six centre colours.
    pub fn from_cube(cube: &Cube) -> Self {
        Self::from_normalized(&cube.normalized())
    }

    pub(crate) fn from_normalized(cube: &Cube) -> Self {
        let mut out = CubieCube::SOLVED;
        for (slot, faces) in CORNERS.iter().enumerate() {
            let cubie = cube.at(cell_of(faces));
            let colors = faces.map(|f| cubie.color_towards(f));
            let twist = colors
                .iter()
                .position(|c| matches!(c, U | D))
                .expect("every corner has a U or D colour");
            let piece = [colors[twist], colors[(twist + 1) % 3], colors[(twist + 2) % 3]];
            let piece = CORNERS.iter().position(|c| *c == piece);
            out.corner_perm[slot] = piece.expect("corner exists") as u8;
            out.corner_twist[slot] = twist as u8;
        }
        for (slot, faces) in EDGES.iter().enumerate() {
            let cubie = cube.at(cell_of(faces));
            let [a, b] = faces.map(|f| cubie.color_towards(f));
            let find = |colors| EDGES.iter().position(|e| *e == colors);
            let (piece, flip) = match find([a, b]) {
                Some(piece) => (piece, 0),
                None => (find([b, a]).expect("edge exists"), 1),
            };
            out.edge_perm[slot] = piece as u8;
            out.edge_flip[slot] = flip;
        }
        out
    }

    /// `self` followed by `next`.
    #[inline]
    pub fn then(&self, next: &CubieCube) -> CubieCube {
        let mut out = CubieCube::SOLVED;
        for i in 0..8 {
            let from = next.corner_perm[i] as usize;
            out.corner_perm[i] = self.corner_perm[from];
            out.corner_twist[i] = (self.corner_twist[from] + next.corner_twist[i]) % 3;
        }
        for i in 0..12 {
            let from = next.edge_perm[i] as usize;
            out.edge_perm[i] = self.edge_perm[from];
            out.edge_flip[i] = self.edge_flip[from] ^ next.edge_flip[i];
        }
        out
    }

    pub fn inverse(&self) -> CubieCube {
        let mut out = CubieCube::SOLVED;
        for i in 0..8 {
            let piece = self.corner_perm[i] as usize;
            out.corner_perm[piece] = i as u8;
            out.corner_twist[piece] = (3 - self.corner_twist[i]) % 3;
        }
        for i in 0..12 {
            let piece = self.edge_perm[i] as usize;
            out.edge_perm[piece] = i as u8;
            out.edge_flip[piece] = self.edge_flip[i];
        }
        out
    }

    /// Uniformly random among the 43 quintillion reachable positions.
    pub fn random(rng: &mut fastrand::Rng) -> CubieCube {
        let mut cube = CubieCube::SOLVED;
        rng.shuffle(&mut cube.corner_perm);
        rng.shuffle(&mut cube.edge_perm);
        if is_odd(&cube.corner_perm) != is_odd(&cube.edge_perm) {
            cube.edge_perm.swap(0, 1);
        }
        let mut sum = 0;
        for twist in &mut cube.corner_twist[..7] {
            *twist = rng.u8(0..3);
            sum += *twist;
        }
        cube.corner_twist[7] = (3 - sum % 3) % 3;
        let mut sum = 0;
        for flip in &mut cube.edge_flip[..11] {
            *flip = rng.u8(0..2);
            sum ^= *flip;
        }
        cube.edge_flip[11] = sum;
        cube
    }
}

fn is_odd(perm: &[u8]) -> bool {
    let inversions: usize =
        (0..perm.len()).map(|i| perm[i + 1..].iter().filter(|&&p| p < perm[i]).count()).sum();
    inversions % 2 == 1
}
