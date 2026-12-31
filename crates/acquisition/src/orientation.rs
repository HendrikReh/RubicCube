use crate::{Cell, Confidence, Draft, EditError, Provenance, Revision, Scheme, Snapshot, Source};
use cube::{Cube, Face, ParseTurnError, Rot, parse_sequence};

/// Home colours facing up and forward determine one of 24 right-handed holds.
pub fn hold(top: Face, front: Face) -> Result<Rot, EditError> {
    Face::ALL
        .into_iter()
        .find_map(|right| Rot::try_from([right.normal(), top.normal(), front.normal()]).ok())
        .ok_or(EditError::InvalidHold)
}

/// A viewpoint for one grid, relative to the draft's return grip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    face: Face,
    clockwise: u8,
    to_view: Rot,
}

impl View {
    /// Face in the original draft, independent of how it is photographed.
    pub fn face(self) -> Face {
        self.face
    }

    /// Quarter turns to apply to the observed grid to put it in draft order.
    pub fn clockwise(self) -> u8 {
        self.clockwise
    }

    /// Whole-cube rotation from the return grip to this viewpoint.
    /// The inverse takes the learner back to the original grip.
    pub fn to_view(self) -> Rot {
        self.to_view
    }
}

impl Snapshot {
    /// `top` and `front` are the centre colours at the observed viewpoint.
    pub fn view(&self, top: Face, front: Face) -> Result<View, EditError> {
        use Face::*;
        let to_view = hold(top, front)?.after(&self.hold.inverse());
        let face = self.hold.apply_face(front);
        let mut upper = match face {
            U => B,
            D => F,
            _ => U,
        };
        let turn = Rot::quarter_turns(face.axis(), -face.sign());
        for clockwise in 0..4 {
            if upper == self.hold.apply_face(top) {
                return Ok(View { face, clockwise, to_view });
            }
            upper = turn.apply_face(upper);
        }
        Err(EditError::InvalidHold)
    }
}

/// A single acquisition request. Bind each sample to this exact request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    view: View,
    revision: Revision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    capture: Capture,
    colour: Option<Face>,
    confidence: Confidence,
}

impl Capture {
    pub fn view(self) -> View {
        self.view
    }

    pub fn sample(self, colour: Option<Face>, confidence: Confidence) -> Sample {
        Sample { capture: self, colour, confidence }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overwrite {
    Preserve,
    Replace,
}

pub(crate) fn rotate<T: Copy>(cells: &mut [T; 54], face: Face, quarters: u8) {
    let grid = &mut cells.as_chunks_mut::<9>().0[face.index()];
    for _ in 0..quarters % 4 {
        *grid = [6, 3, 0, 7, 4, 1, 8, 5, 2].map(|i| grid[i]);
    }
}

impl Draft {
    /// Interpret notation from the specified initial hold, including any
    /// subsequent regrips, slices or wide turns. Parsing is all-or-nothing.
    pub fn from_scramble(
        scheme: Scheme,
        initial: Rot,
        notation: &str,
    ) -> Result<Self, ParseTurnError> {
        let turns = parse_sequence(notation)?;
        let mut cube = Cube::solved().reoriented(&initial);
        cube.apply_all(&turns);
        let mut draft = Self::new(scheme, cube.orientation());
        draft.current.source = Source::Scramble;
        draft.current.cells = cube.facelets().map(|colour| Cell {
            colour: Some(colour),
            source: Source::Scramble,
            revision: draft.revision,
            provenance: Provenance::Observed,
            confidence: Confidence::High,
        });
        Ok(draft)
    }

    /// Rotate evidence with its provenance. Centres remain locked.
    pub fn rotate(&mut self, face: Face, clockwise: u8) {
        self.edit(|s| rotate(&mut s.cells, face, clockwise));
    }

    /// At most one outstanding request. Reissuing, switching sources,
    /// editing or undoing supersedes any previous request.
    pub fn capture(&mut self, top: Face, front: Face) -> Result<Capture, EditError> {
        if !matches!(self.source, Source::Photo | Source::Camera) {
            return Err(EditError::WrongSource);
        }
        let view = self.view(top, front)?;
        self.current.revision = Revision::fresh();
        Ok(Capture { view, revision: self.revision })
    }

    /// Replace the selected evidence as one undoable edit. A missing or
    /// uncertain centre requires a retake. Unknown cells remain empty.
    pub fn observe(&mut self, samples: [Sample; 9], overwrite: Overwrite) -> Result<(), EditError> {
        let capture = samples[0].capture;
        if self.revision != capture.revision || samples.iter().any(|s| s.capture != capture) {
            return Err(EditError::Stale);
        }
        let view = capture.view;
        let start = 9 * view.face.index();
        if samples[4].colour != self.cells[start + 4].colour
            || samples[4].confidence != Confidence::High
        {
            return Err(EditError::Centre);
        }
        if overwrite == Overwrite::Preserve
            && self.cells[start..start + 9]
                .iter()
                .enumerate()
                .any(|(i, c)| i != 4 && c.provenance == Provenance::Confirmed)
        {
            return Err(EditError::ManualOverride);
        }
        self.edit(|s| {
            for (i, sample) in samples.into_iter().enumerate() {
                if i == 4 {
                    continue;
                }
                let known = sample.colour.is_some() && sample.confidence != Confidence::Unknown;
                s.cells[start + i] = Cell {
                    colour: if known { sample.colour } else { None },
                    confidence: if known { sample.confidence } else { Confidence::Unknown },
                    source: s.source,
                    revision: capture.revision,
                    provenance: if known { Provenance::Observed } else { Provenance::Unknown },
                };
            }
            rotate(&mut s.cells, view.face, view.clockwise);
        });
        Ok(())
    }
}
