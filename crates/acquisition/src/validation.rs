use crate::{
    Cell, Confidence, Draft, EditError, Provenance, Revision, Scheme, Snapshot, orientation::rotate,
};
use cube::{Cube, Face, FaceletError};

pub(crate) type Grid = [Option<Face>; 54];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Conflict {
    Incomplete { indices: Vec<usize> },
    Doubtful { indices: Vec<usize> },
    Overfilled { colour: Face, indices: Vec<usize> },
    InvalidPiece { indices: Vec<usize> },
    DuplicatePiece { first: Vec<usize>, second: Vec<usize> },
    Mechanical(FaceletError),
    NoCompletion { indices: Vec<usize> },
}

/// A legal grid to compare with the real cube. A correction first goes
/// through [Draft::accept]. Only [Draft::confirm] hands off a position.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub(crate) revision: Revision,
    pub(crate) grid: [Face; 54],
    pub(crate) rotations: [u8; 6],
}

impl Candidate {
    pub fn facelets(&self) -> &[Face; 54] {
        &self.grid
    }
    pub fn rotations(&self) -> &[u8; 6] {
        &self.rotations
    }
}

/// Immutable handoff preserving the actual hold and centre labels.
#[derive(Clone, Debug)]
pub struct Confirmed {
    cube: Cube,
    scheme: Scheme,
    revision: Revision,
}

impl Confirmed {
    pub fn cube(&self) -> &Cube {
        &self.cube
    }
    pub fn scheme(&self) -> &Scheme {
        &self.scheme
    }
    pub fn revision(&self) -> Revision {
        self.revision
    }
}

impl Snapshot {
    /// Check evidence in place. Incomplete grids can still reveal excess
    /// colours, opposite colours on one piece or duplicate pieces.
    pub fn validate(&self) -> Result<Candidate, Conflict> {
        let doubtful: Vec<_> =
            (0..54).filter(|&i| self.cells[i].confidence == Confidence::Doubtful).collect();
        if !doubtful.is_empty() {
            return Err(Conflict::Doubtful { indices: doubtful });
        }
        let grid = self.cells.map(|cell| cell.colour);
        for (colour, count) in Face::ALL.into_iter().zip(self.inventory()) {
            if count > 9 {
                let indices = (0..54).filter(|&i| grid[i] == Some(colour)).collect();
                return Err(Conflict::Overfilled { colour, indices });
            }
        }
        let missing: Vec<_> = (0..54).filter(|&i| grid[i].is_none()).collect();
        if !missing.is_empty() {
            check_partial(&grid)?;
            return Err(Conflict::Incomplete { indices: missing });
        }
        let grid = grid.map(Option::unwrap);
        Cube::from_facelets(&grid).map_err(Conflict::Mechanical)?;
        Ok(Candidate { revision: self.revision, grid, rotations: [0; 6] })
    }
}

impl Draft {
    /// Apply a reviewed correction as one undoable edit. Preserve all
    /// original sample metadata, moving it with a rotated face.
    pub fn accept(&mut self, suggestion: &Candidate) -> Result<(), EditError> {
        if self.revision != suggestion.revision {
            return Err(EditError::Stale);
        }
        self.edit(|s| {
            for face in Face::ALL {
                rotate(&mut s.cells, face, suggestion.rotations[face.index()]);
            }
            for (cell, colour) in s.cells.iter_mut().zip(suggestion.grid) {
                if cell.colour.is_none() {
                    *cell = Cell {
                        colour: Some(colour),
                        provenance: Provenance::Inferred,
                        revision: s.revision,
                        ..*cell
                    };
                }
            }
        });
        Ok(())
    }

    /// The caller has explicitly compared the current preview with the
    /// learner's cube. Reject old results and any unapplied changes.
    pub fn confirm(&mut self, candidate: Candidate) -> Result<Confirmed, EditError> {
        if self.revision != candidate.revision {
            return Err(EditError::Stale);
        }
        if self.cells.map(|c| c.colour) != candidate.grid.map(Some) {
            return Err(EditError::NeedsReview);
        }
        let cube = Cube::from_facelets(&candidate.grid).map_err(|_| EditError::NeedsReview)?;
        self.current.revision = Revision::fresh();
        Ok(Confirmed { cube, scheme: self.scheme.clone(), revision: self.revision })
    }
}

// URFDLB offsets in the engine's cyclic slot order. Comparing all cyclic
// placements rules out mirror images and works in any proper centre frame.
const CORNERS: [[usize; 3]; 8] = [
    [8, 9, 20],
    [6, 18, 38],
    [0, 36, 47],
    [2, 45, 11],
    [29, 26, 15],
    [27, 44, 24],
    [33, 53, 42],
    [35, 17, 51],
];
const EDGES: [[usize; 2]; 12] = [
    [5, 10],
    [7, 19],
    [3, 37],
    [1, 46],
    [32, 16],
    [28, 25],
    [30, 43],
    [34, 52],
    [23, 12],
    [21, 41],
    [50, 39],
    [48, 14],
];

pub(crate) fn check_partial(grid: &Grid) -> Result<(), Conflict> {
    pieces(grid, &CORNERS)?;
    pieces(grid, &EDGES)
}

fn pieces<const N: usize, const M: usize>(
    grid: &Grid,
    slots: &[[usize; N]; M],
) -> Result<(), Conflict> {
    let mut seen = [None; M];
    for slot in slots {
        let known = slot.map(|i| grid[i]);
        if known.iter().flatten().count() < 2 {
            continue;
        }
        let mut matches = slots.iter().enumerate().filter(|(_, home)| {
            (0..N).any(|offset| {
                (0..N).all(|i| {
                    known[i].is_none_or(|colour| colour.index() == home[(i + offset) % N] / 9)
                })
            })
        });
        let Some((id, _)) = matches.next() else {
            return Err(Conflict::InvalidPiece { indices: slot.to_vec() });
        };
        if matches.next().is_none()
            && let Some(first) = seen[id].replace(*slot)
        {
            return Err(Conflict::DuplicatePiece { first: first.to_vec(), second: slot.to_vec() });
        }
    }
    Ok(())
}
