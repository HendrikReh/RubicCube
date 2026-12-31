//! Evidence without its process-local identity, for keeping a draft.

use crate::{Cell, Confidence, Draft, Provenance, Revision, Scheme, Snapshot, Source};
use cube::{Face, Rot};
use std::collections::VecDeque;

/// One cell as it can be written down. A restored draft issues new revisions,
/// so work started before a restart can never apply to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub colour: Option<Face>,
    pub source: Source,
    pub provenance: Provenance,
    pub confidence: Confidence,
}

/// The cells do not describe a draft that editing could have produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidEvidence {
    pub index: usize,
}

impl Cell {
    pub fn evidence(&self) -> Evidence {
        Evidence {
            colour: self.colour,
            source: self.source,
            provenance: self.provenance,
            confidence: self.confidence,
        }
    }
}

impl Evidence {
    fn is_consistent(&self) -> bool {
        use {Confidence as C, Provenance as P};
        matches!(
            (self.colour.is_some(), self.provenance, self.confidence),
            // Nothing there yet, or erased by hand.
            (false, P::Unknown | P::Confirmed, C::Unknown)
                | (true, P::Observed, C::High | C::Doubtful)
                | (true, P::Confirmed, C::High)
                // An accepted proposal was never seen on the cube.
                | (true, P::Inferred, C::Unknown)
        )
    }
}

impl Snapshot {
    /// Check untrusted evidence. The stickers may still be incomplete or
    /// contradictory, which is for [validate](Self::validate) to say.
    pub fn restore(
        scheme: Scheme,
        hold: Rot,
        source: Source,
        evidence: &[Evidence; 54],
    ) -> Result<Self, InvalidEvidence> {
        let to_home = hold.inverse();
        for (index, cell) in evidence.iter().enumerate() {
            let centre = index % 9 == 4;
            if !cell.is_consistent()
                || centre && cell.colour != Some(to_home.apply_face(Face::ALL[index / 9]))
            {
                return Err(InvalidEvidence { index });
            }
        }
        let revision = Revision::fresh();
        let cells = evidence.map(|e| Cell {
            colour: e.colour,
            source: e.source,
            revision,
            provenance: e.provenance,
            confidence: e.confidence,
        });
        Ok(Self { revision, faces: [revision; 6], source, scheme, hold, cells })
    }
}

/// Continue from a snapshot with an empty undo history.
impl From<Snapshot> for Draft {
    fn from(mut current: Snapshot) -> Self {
        current.revision = Revision::fresh();
        Self { current, past: VecDeque::new(), future: Vec::new() }
    }
}
