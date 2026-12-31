//! Projection of a validated lesson into physical confirmation units.

use super::{Confidence, Event, Phase, Session};
use crate::{PositionId, Rejected};
use cube::{
    Cube, Cubie, Rot, Turn,
    method::{Stage, Step},
    move_count,
};

/// The index in the validated plan and the next turn in that step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor {
    pub step: usize,
    pub offset: usize,
}

impl Cursor {
    /// Advance within `step`, moving on to the next one at its end.
    pub(super) fn after(self, step: &Step, turns: usize) -> Self {
        let offset = self.offset + turns;
        if offset == step.turns.len() {
            Self { step: self.step + 1, offset: 0 }
        } else {
            Self { offset, ..self }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Turn,
    /// The remaining face turns of one step, or of a solution that has none.
    /// A regrip is always separate.
    Group,
}

/// Keep this starting point across intermediate twists. The lower layers
/// may look unsolved until the last corner is finished.
#[derive(Clone, Debug)]
pub struct Protection {
    pub start: Cube,
    pub cursor: Cursor,
}

#[derive(Clone, Debug)]
pub struct Checkpoint {
    pub position: PositionId,
    pub cube: Cube,
    /// The position that `next` and the current plan count from.
    pub origin: Cube,
    pub confidence: Confidence,
    /// Empty for an agreement on a new position.
    pub turns: Vec<Turn>,
    /// The objective these turns belonged to.
    pub stage: Option<Stage>,
    pub face_turns: usize,
    pub completed_stages: usize,
    pub next: Cursor,
    pub protected: Option<Protection>,
}

/// A preview can be rewound independently of both endpoints.
pub struct Instruction {
    before: Cube,
    turns: Vec<Turn>,
    expected: Cube,
    demo: Cube,
    targets: Vec<Cubie>,
}

impl Instruction {
    pub(super) fn new(session: &Session, unit: Unit) -> Self {
        let before = session.confirmed().expect("instruction has a starting position");
        let step = session.step();
        let remaining = match (&session.detour, step) {
            (Some(detour), _) => &detour.turns[detour.done..],
            (None, Some(step)) => &step.turns[session.ticket.cursor.offset..],
            (None, None) => unreachable!("an instruction has a validated step"),
        };
        let turns = if unit == Unit::Turn || remaining[0].is_whole_cube() {
            &remaining[..1]
        } else {
            remaining
        };
        let mut expected = before.clone();
        expected.apply_all(turns);
        let targets = expected
            .cubies()
            .iter()
            .filter(|piece| step.is_some_and(|step| step.focus.contains(&piece.home())))
            .copied()
            .collect();
        Self {
            before: before.clone(),
            turns: turns.to_vec(),
            expected,
            demo: before.clone(),
            targets,
        }
    }

    /// The planner uses the current physical frame, including prior regrips.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }
    pub fn grip(&self) -> Rot {
        self.before.orientation()
    }
    pub fn expected(&self) -> &Cube {
        &self.expected
    }
    pub fn demo(&self) -> &Cube {
        &self.demo
    }
    /// Expected locations and sticker directions of the focused pieces.
    pub fn targets(&self) -> &[Cubie] {
        &self.targets
    }

    pub(super) fn seek(&mut self, count: usize) -> Result<(), Rejected> {
        let prefix = self.turns.get(..count).ok_or(Rejected)?;
        self.demo.clone_from(&self.before);
        self.demo.apply_all(prefix);
        Ok(())
    }
}

impl Session {
    pub(super) fn checkpoint(&self, turns: Vec<Turn>, stage: Option<Stage>) -> Checkpoint {
        let cube = self.confirmed().expect("only confirmed positions are saved").clone();
        Checkpoint {
            position: self.ticket.position,
            origin: self.origin.clone().unwrap_or_else(|| cube.clone()),
            cube,
            confidence: self.confidence,
            turns,
            stage,
            face_turns: self.face_turns,
            completed_stages: self.completed,
            next: self.ticket.cursor,
            protected: self.protected.clone(),
        }
    }

    pub(super) fn advance_lesson(&mut self) {
        // Some sequences pass the solved cube before their last turn.
        let solved = self.confirmed().is_some_and(Cube::is_solved);
        if self.detour.is_some() && !solved {
            self.enter(Phase::Instructing);
        } else if let Some(step) = self.step().filter(|_| !solved) {
            let stage = step.stage;
            self.completed = self.completed.max(stage.number() - 1);
            if stage == Stage::TwistCorners && self.protected.is_none() {
                self.protected = Some(Protection {
                    start: self.confirmed().unwrap().clone(),
                    cursor: self.ticket.cursor,
                });
            }
            self.enter(Phase::Instructing);
        } else {
            self.completed = Stage::ALL.len();
            self.protected = None;
            self.enter(Phase::Complete);
        }
    }

    pub(super) fn commit(&mut self) -> Event {
        let pending = self.pending.take().expect("only a shown unit can be confirmed");
        let count = pending.turns.len();
        let stage = if let Some(detour) = &mut self.detour {
            if detour.done == 0 {
                // From here on the lesson does not lead to this cube any more.
                self.origin.clone_from(&self.confirmed);
                self.steps.clear();
                self.protected = None;
            }
            detour.done += count;
            // Not a place in any plan, but never behind the cube either. The
            // next plan starts from the agreed position.
            self.ticket.cursor = Cursor { step: detour.done, offset: 0 };
            None
        } else {
            let step = self.step().expect("a shown unit belongs to a step");
            let stage = step.stage;
            self.ticket.cursor = self.ticket.cursor.after(step, count);
            Some(stage)
        };
        self.face_turns += move_count(&pending.turns);
        self.confirmed = Some(pending.expected);
        if self.confidence != Confidence::Verified {
            self.confidence = Confidence::UserConfirmed;
        }
        self.ticket.position.advance();
        self.advance_lesson();
        Event::Committed(Box::new(self.checkpoint(pending.turns, stage)))
    }
}
