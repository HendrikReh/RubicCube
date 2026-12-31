use crate::{
    Candidate, Conflict, Revision, Snapshot,
    orientation::rotate,
    validation::{Grid, check_partial},
};
use cube::{Cancellation, Cube, Face};

/// No proposal is returned if search was interrupted, incomplete or ambiguous.
#[derive(Clone, Debug)]
pub enum Diagnosis {
    Unique(Candidate),
    Ambiguous { indices: Vec<usize> },
    Incomplete { indices: Vec<usize> },
    NeedsReview { indices: Vec<usize> },
    Impossible(Conflict),
    Limit,
    Cancelled,
}

impl Snapshot {
    /// Search only the requested faces for rotation errors. Empty `faces`
    /// checks the entered orientation. Bound recursion to six missing cells
    /// and 65,536 nodes, including branches rejected by partial checks.
    pub fn diagnose(&self, faces: &[Face], budget: usize, cancel: &Cancellation) -> Diagnosis {
        if cancel.is_cancelled() {
            return Diagnosis::Cancelled;
        }
        let conflict = self.validate().err();
        match conflict {
            Some(error @ Conflict::Overfilled { .. }) => return Diagnosis::Impossible(error),
            Some(Conflict::Doubtful { indices }) => return Diagnosis::NeedsReview { indices },
            _ => {}
        }
        let grid = self.cells.map(|c| c.colour);
        let missing: Vec<_> = (0..54).filter(|&i| grid[i].is_none()).collect();
        if missing.len() > 6 {
            if faces.is_empty()
                && let Some(
                    error @ (Conflict::InvalidPiece { .. } | Conflict::DuplicatePiece { .. }),
                ) = conflict
            {
                return Diagnosis::Impossible(error);
            }
            return Diagnosis::Incomplete { indices: missing };
        }
        let mut search =
            Search { revision: self.revision, cancel, remaining: budget.min(65_536), first: None };
        let faces: Vec<_> = Face::ALL.into_iter().filter(|f| faces.contains(f)).collect();
        let available = self.inventory().map(|n| 9 - n);
        if let Err(outcome) = search.orient(grid, &faces, [0; 6], available) {
            return outcome;
        }
        if cancel.is_cancelled() {
            return Diagnosis::Cancelled;
        }
        if let Some(candidate) = search.first {
            return Diagnosis::Unique(candidate);
        }
        match conflict {
            Some(Conflict::Incomplete { indices }) => {
                Diagnosis::Impossible(Conflict::NoCompletion { indices })
            }
            Some(error) => Diagnosis::Impossible(error),
            None => unreachable!("a validated input is itself a solution"),
        }
    }
}

struct Search<'a> {
    revision: Revision,
    cancel: &'a Cancellation,
    remaining: usize,
    first: Option<Candidate>,
}

impl Search<'_> {
    fn charge(&mut self) -> Result<(), Diagnosis> {
        if self.cancel.is_cancelled() {
            return Err(Diagnosis::Cancelled);
        }
        self.remaining = self.remaining.checked_sub(1).ok_or(Diagnosis::Limit)?;
        Ok(())
    }

    fn orient(
        &mut self,
        mut grid: Grid,
        faces: &[Face],
        mut rotations: [u8; 6],
        available: [u8; 6],
    ) -> Result<(), Diagnosis> {
        if let Some((&face, rest)) = faces.split_first() {
            self.charge()?;
            let original = grid;
            for turns in 0..4 {
                rotations[face.index()] = turns;
                self.orient(grid, rest, rotations, available)?;
                rotate(&mut grid, face, 1);
                if grid == original {
                    break;
                }
            }
            return Ok(());
        }
        self.fill(grid, available, rotations)
    }

    fn fill(
        &mut self,
        mut grid: Grid,
        available: [u8; 6],
        rotations: [u8; 6],
    ) -> Result<(), Diagnosis> {
        self.charge()?;
        if let Some(index) = grid.iter().position(Option::is_none) {
            if check_partial(&grid).is_err() {
                return Ok(());
            }
            for colour in Face::ALL {
                if available[colour.index()] > 0 {
                    let mut next = available;
                    next[colour.index()] -= 1;
                    grid[index] = Some(colour);
                    self.fill(grid, next, rotations)?;
                }
            }
            return Ok(());
        }
        let grid = grid.map(Option::unwrap);
        if Cube::from_facelets(&grid).is_err() {
            return Ok(());
        }
        if let Some(first) = &self.first {
            if first.grid != grid {
                let indices = (0..54).filter(|&i| first.grid[i] != grid[i]).collect();
                return Err(Diagnosis::Ambiguous { indices });
            }
        } else {
            self.first = Some(Candidate { revision: self.revision, grid, rotations });
        }
        Ok(())
    }
}
