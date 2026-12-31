//! Validate an observed grid before exposing a spatial or compact position.

use super::{Cube, net_axes};
use crate::cubie::{CORNERS, EDGES};
use crate::geometry::{cross, known_cell};
use crate::{CubieCube, Face, InvalidState, Rot};
use std::fmt;

/// A conflict in an outside-view URFDLB scan. Indices are zero-based offsets
/// in the original input. Global constraints report contributing orientations
/// or displaced pieces. The transcription error may be elsewhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaceletError {
    Length { actual: usize },
    Count { colour: Face, actual: usize },
    Centres,
    InvalidPiece { indices: Vec<usize> },
    DuplicatePiece { first: Vec<usize>, second: Vec<usize> },
    Unreachable { reason: InvalidState, indices: Vec<usize> },
    Mismatch { index: usize },
}

impl fmt::Display for FaceletError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { actual } => write!(f, "expected 54 stickers, got {actual}"),
            Self::Count { colour, actual } => {
                write!(f, "expected nine {} stickers, got {actual}", colour.letter())
            }
            Self::Centres => f.write_str("the six centres do not form a proper rotation"),
            Self::InvalidPiece { indices } => write!(f, "impossible piece at {indices:?}"),
            Self::DuplicatePiece { first, second } => {
                write!(f, "same piece at {first:?} and {second:?}")
            }
            Self::Unreachable { reason, indices } => {
                write!(f, "{reason}, contributing offsets {indices:?}")
            }
            Self::Mismatch { index } => write!(f, "reconstructed sticker differs at {index}"),
        }
    }
}

impl std::error::Error for FaceletError {}

impl Cube {
    /// Import exactly 54 home colours, in URFDLB order, each face read
    /// row by row from outside. Preserves the observed centre frame.
    /// A plain centre's spin is invisible, so compare [stickers](Self::facelets)
    /// rather than the rotations of the six individual centre pieces.
    ///
    /// ```
    /// use cube::{Cube, parse_sequence};
    /// let held = Cube::from_sequence(&parse_sequence("M Rw F x").unwrap());
    /// let imported = Cube::from_facelets(&held.facelets()).unwrap();
    /// assert_eq!(imported.facelets(), held.facelets());
    /// ```
    pub fn from_facelets(input: &[Face]) -> Result<Self, FaceletError> {
        let grid: &[Face; 54] =
            input.try_into().map_err(|_| FaceletError::Length { actual: input.len() })?;
        let mut counts = [0; 6];
        for colour in grid {
            counts[colour.index()] += 1;
        }
        for colour in Face::ALL {
            let actual = counts[colour.index()];
            if actual > 9 {
                return Err(FaceletError::Count { colour, actual });
            }
        }

        // Each positive world axis sees one home colour. Those home normals
        // are the rows of the home-to-world rotation. Check the opposites too.
        let centre = |f: Face| grid[9 * f.index() + 4];
        let frame = Rot::try_from([Face::R, Face::U, Face::F].map(|f| centre(f).normal()))
            .map_err(|_| FaceletError::Centres)?;
        if Face::ALL.into_iter().any(|f| centre(frame.apply_face(f)) != f) {
            return Err(FaceletError::Centres);
        }

        let mut cube = Self::solved();
        let mut seen: [Option<&[Face]>; 26] = [None; 26];
        for slot in CORNERS.iter().map(|s| s.as_slice()).chain(EDGES.iter().map(|s| s.as_slice())) {
            // Read in the normalised frame. Each visible sticker fixes one
            // signed row. Two rows determine an edge's remaining axis.
            let mut rows = [[0; 3]; 3];
            for (&face, index) in slot.iter().zip(indices(frame, slot)) {
                rows[face.axis().index()] = grid[index].normal().map(|n| n * face.sign());
            }
            if let Some(i) = rows.iter().position(|row| *row == [0; 3]) {
                rows[i] = cross(rows[(i + 1) % 3], rows[(i + 2) % 3]);
            }
            let rot = Rot::try_from(rows).map_err(|_| FaceletError::InvalidPiece {
                indices: indices(frame, slot).collect(),
            })?;
            let home = rot.inverse().apply(known_cell(slot));
            let (id, piece) = cube
                .cubies
                .iter_mut()
                .enumerate()
                .find(|(_, p)| p.home == home)
                .expect("a rotation of a non-core cell is a non-core cell");
            if let Some(first) = seen[id].replace(slot) {
                return Err(FaceletError::DuplicatePiece {
                    first: indices(frame, first).collect(),
                    second: indices(frame, slot).collect(),
                });
            }
            piece.rot = rot;
        }

        // All 20 pieces are distinct rigid rotations. Compact conversion is
        // now defined even for an impossible twist, flip or parity combination.
        let c = CubieCube::from_normalized(&cube);
        CubieCube::try_from_parts(c.corner_perm, c.corner_twist, c.edge_perm, c.edge_flip)
            .map_err(|reason| FaceletError::Unreachable {
                reason,
                indices: contributors(frame, &c, reason),
            })?;
        let held = cube.reoriented(&frame);
        if let Some(index) = held.facelets().iter().zip(grid).position(|(a, b)| a != b) {
            return Err(FaceletError::Mismatch { index });
        }
        Ok(held)
    }
}

/// Project a fixed-centre slot onto the user's original six grids.
fn indices(frame: Rot, slot: &[Face]) -> impl Iterator<Item = usize> + '_ {
    let cell = frame.apply(known_cell(slot));
    let offset = move |axis: Face| (1 + axis.sign() * cell[axis.axis().index()]) as usize;
    slot.iter().map(move |&f| {
        let face = frame.apply_face(f);
        let (right, down) = net_axes(face);
        9 * face.index() + 3 * offset(down) + offset(right)
    })
}

fn contributors(frame: Rot, c: &CubieCube, reason: InvalidState) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, slot) in CORNERS.iter().enumerate() {
        if match reason {
            InvalidState::Twist => c.corner_twist[i] != 0,
            InvalidState::Parity | InvalidState::Corners => c.corner_perm[i] as usize != i,
            _ => false,
        } {
            out.extend(indices(frame, slot));
        }
    }
    for (i, slot) in EDGES.iter().enumerate() {
        if match reason {
            InvalidState::Flip => c.edge_flip[i] != 0,
            InvalidState::Parity | InvalidState::Edges => c.edge_perm[i] as usize != i,
            _ => false,
        } {
            out.extend(indices(frame, slot));
        }
    }
    out
}
