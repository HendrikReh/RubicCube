//! Reversible, centre-relative observations of a physical cube.
//!
//! Each `Face` value names a home colour through the current [Scheme].
//! Sticker indices use the outside-view URFDLB order of [cube::Cube::from_facelets].
#![forbid(unsafe_code)]

mod orientation;
mod saved;
mod search;
mod validation;
pub use orientation::{Capture, Overwrite, Sample, View, hold};
pub use saved::{Evidence, InvalidEvidence};
pub use search::Diagnosis;
pub use validation::{Candidate, Confirmed, Conflict};

use cube::{Face, Rot};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

/// Local display names in URFDLB order, independent of the current hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scheme([String; 6]);

impl Default for Scheme {
    fn default() -> Self {
        Self(Face::ALL.map(|face| face.color_name().to_owned()))
    }
}

impl Scheme {
    pub fn new(labels: [String; 6]) -> Result<Self, EditError> {
        let labels = labels.map(|label| label.trim().to_owned());
        for (i, label) in labels.iter().enumerate() {
            if label.is_empty()
                || label.len() > 64
                || label.chars().any(char::is_control)
                || labels[..i].iter().any(|name| name.to_lowercase() == label.to_lowercase())
            {
                return Err(EditError::Scheme);
            }
        }
        Ok(Self(labels))
    }

    pub fn label(&self, face: Face) -> &str {
        &self.0[face.index()]
    }

    pub fn colour(&self, label: &str) -> Option<Face> {
        let key = label.trim().to_lowercase();
        Face::ALL.into_iter().find(|&f| self.label(f).to_lowercase() == key)
    }
}

/// Process-local, opaque identity. Even an undo or an identical new draft
/// must invalidate asynchronous results issued for an earlier revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision(u64);

impl Revision {
    fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(
            NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .expect("draft revision counter exhausted"),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Manual,
    Scramble,
    Photo,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    Unknown,
    Observed,
    Inferred,
    Confirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Unknown,
    Doubtful,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub colour: Option<Face>,
    pub source: Source,
    pub revision: Revision,
    pub provenance: Provenance,
    pub confidence: Confidence,
}

impl Cell {
    fn manual(colour: Option<Face>, revision: Revision) -> Self {
        Self {
            colour,
            source: Source::Manual,
            revision,
            provenance: Provenance::Confirmed,
            confidence: if colour.is_some() { Confidence::High } else { Confidence::Unknown },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    Scheme,
    Index,
    Centre,
    InvalidHold,
    Stale,
    ManualOverride,
    WrongSource,
    NeedsReview,
}

/// Immutable, independently analysable state. Cloning a snapshot for a
/// worker gives it no access to the live draft or the undo history.
#[derive(Clone, Debug)]
pub struct Snapshot {
    revision: Revision,
    faces: [Revision; 6],
    source: Source,
    scheme: Scheme,
    hold: Rot,
    cells: [Cell; 54],
}

impl Snapshot {
    pub fn revision(&self) -> Revision {
        self.revision
    }
    pub fn face_revision(&self, face: Face) -> Revision {
        self.faces[face.index()]
    }
    pub fn source(&self) -> Source {
        self.source
    }
    pub fn scheme(&self) -> &Scheme {
        &self.scheme
    }
    pub fn hold(&self) -> Rot {
        self.hold
    }
    pub fn cells(&self) -> &[Cell; 54] {
        &self.cells
    }

    /// Includes the six locked centres. Counts above nine stay editable.
    pub fn inventory(&self) -> [u8; 6] {
        let mut counts = [0; 6];
        for colour in self.cells.iter().filter_map(|cell| cell.colour) {
            counts[colour.index()] += 1;
        }
        counts
    }
}

pub struct Draft {
    current: Snapshot,
    past: VecDeque<Snapshot>,
    future: Vec<Snapshot>,
}

impl std::ops::Deref for Draft {
    type Target = Snapshot;
    fn deref(&self) -> &Self::Target {
        &self.current
    }
}

impl Draft {
    pub fn new(scheme: Scheme, hold: Rot) -> Self {
        let revision = Revision::fresh();
        let cells = std::array::from_fn(|i| {
            if i % 9 == 4 {
                Cell::manual(Some(hold.inverse().apply_face(Face::ALL[i / 9])), revision)
            } else {
                Cell { provenance: Provenance::Unknown, ..Cell::manual(None, revision) }
            }
        });
        Self {
            current: Snapshot {
                revision,
                faces: [revision; 6],
                scheme,
                source: Source::Manual,
                hold,
                cells,
            },
            past: VecDeque::new(),
            future: Vec::new(),
        }
    }

    /// A scheme change relabels the home colours in every grid.
    pub fn relabel(&mut self, scheme: Scheme) {
        self.edit(|s| s.scheme = scheme);
    }

    pub fn switch(&mut self, source: Source) {
        self.edit(|s| s.source = source);
    }

    pub fn paint(&mut self, index: usize, colour: Option<Face>) -> Result<(), EditError> {
        if index >= 54 {
            return Err(EditError::Index);
        }
        if index % 9 == 4 {
            return Err(EditError::Centre);
        }
        self.edit(|s| s.cells[index] = Cell::manual(colour, s.revision));
        Ok(())
    }

    pub fn clear(&mut self) {
        self.edit(|s| {
            for (i, cell) in s.cells.iter_mut().enumerate() {
                if i % 9 != 4 {
                    *cell =
                        Cell { provenance: Provenance::Unknown, ..Cell::manual(None, s.revision) };
                }
            }
        });
    }

    fn edit(&mut self, apply: impl FnOnce(&mut Snapshot)) {
        const HISTORY: usize = 128;
        if self.past.len() == HISTORY {
            self.past.pop_front();
        }
        self.future.clear();
        let before = self.current.clone();
        self.current.revision = Revision::fresh();
        apply(&mut self.current);
        self.refresh_faces(&before);
        self.past.push_back(before);
    }

    fn refresh_faces(&mut self, before: &Snapshot) {
        for (i, face) in self.current.cells.as_chunks::<9>().0.iter().enumerate() {
            if face != &before.cells[9 * i..9 * i + 9] || self.current.scheme != before.scheme {
                self.current.faces[i] = self.current.revision;
            } else {
                self.current.faces[i] = before.faces[i];
            }
        }
    }

    fn restore(&mut self, mut state: Snapshot) -> Snapshot {
        state.revision = Revision::fresh();
        let old = std::mem::replace(&mut self.current, state);
        self.refresh_faces(&old);
        old
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop_back() else { return false };
        let current = self.restore(previous);
        self.future.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else { return false };
        let current = self.restore(next);
        self.past.push_back(current);
        true
    }
}
