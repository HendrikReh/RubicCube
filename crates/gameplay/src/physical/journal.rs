//! The part of a physical session worth keeping. Previews, pending
//! instructions and jobs never get here, so a restart cannot revive them.

use super::{Checkpoint, Command, Confidence, Cursor, Phase, Protection, Session, Ticket};
use crate::Rejected;
use cube::{Cube, Turn, method::Stage, move_count};

#[derive(Clone, Debug)]
pub enum Operation {
    /// One confirmed unit, including a regrip on its own.
    Turns(Vec<Turn>),
    /// The learner agreed on a different position.
    Corrected(Box<Cube>),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub operation: Operation,
    /// What the unit was teaching. A correction has no objective.
    pub stage: Option<Stage>,
    pub confidence: Confidence,
}

/// Where the current lesson stands. The plan itself is rebuilt on return.
#[derive(Clone, Debug, Default)]
pub struct Lesson {
    /// Number of entries before the position that was planned from.
    pub from: usize,
    /// A correction can be ahead of this or off the plan. The next plan decides.
    pub next: Cursor,
    /// Leading stages, some of which a correction may have undone again.
    pub completed: usize,
    pub protected: Option<Protection>,
}

/// The entries do not lead to the position or lesson they claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHistory;

/// Everything the learner agreed on, in order. The current position is
/// always the replay of the entries, never a separate claim.
#[derive(Clone, Debug)]
pub struct Journal {
    start: Cube,
    entries: Vec<Entry>,
    lesson: Lesson,
    /// The position after `lesson.from` entries.
    origin: Cube,
    position: Cube,
    face_turns: usize,
}

impl Journal {
    /// From the first agreement of a new session.
    pub fn begin(checkpoint: &Checkpoint) -> Result<Self, InvalidHistory> {
        if !checkpoint.turns.is_empty() || checkpoint.face_turns != 0 {
            return Err(InvalidHistory);
        }
        let lesson = Lesson { completed: checkpoint.completed_stages, ..Lesson::default() };
        Self::restore(checkpoint.cube.clone(), Vec::new(), lesson)
    }

    /// Replay untrusted entries. Whether the cursor fits the plan is only
    /// known once a [request](super::Request) has rebuilt it.
    pub fn restore(
        start: Cube,
        entries: Vec<Entry>,
        lesson: Lesson,
    ) -> Result<Self, InvalidHistory> {
        let mut position = start.clone();
        let mut origin = None;
        let mut face_turns = 0;
        let mut performed = Some(0);
        let mut found = lesson.protected.is_none();
        for done in 0..=entries.len() {
            if done == lesson.from {
                origin = Some(position.clone());
            }
            if origin.is_some()
                && let Some(protected) = &lesson.protected
            {
                found |= protected.start.facelets() == position.facelets();
            }
            let Some(entry) = entries.get(done) else { break };
            match &entry.operation {
                Operation::Turns(turns) if !turns.is_empty() => {
                    position.apply_all(turns);
                    face_turns += move_count(turns);
                    if origin.is_some() {
                        performed = performed.map(|count| count + turns.len());
                    }
                }
                Operation::Corrected(cube) if cube.facelets() != position.facelets() => {
                    position.clone_from(cube);
                    if origin.is_some() {
                        // The learner made some of the turns without the app.
                        performed = None;
                    }
                }
                _ => return Err(InvalidHistory),
            }
        }
        let origin = origin.ok_or(InvalidHistory)?;
        // Every finished step took at least one turn.
        let reachable = |c: Cursor| {
            let turns = c.step.checked_add(c.offset);
            turns.is_some_and(|turns| performed.is_none_or(|limit| turns <= limit))
        };
        if !found
            || !reachable(lesson.next)
            || lesson.protected.as_ref().is_some_and(|p| p.cursor > lesson.next)
            || lesson.completed > Stage::ALL.len()
        {
            return Err(InvalidHistory);
        }
        Ok(Self { start, entries, lesson, origin, position, face_turns })
    }

    /// Append the next checkpoint. A repeated, skipped or foreign one does
    /// not continue the recorded position and changes nothing.
    pub fn record(&mut self, checkpoint: &Checkpoint) -> Result<(), InvalidHistory> {
        let same = |a: &Cube, b: &Cube| a.facelets() == b.facelets();
        let turns = &checkpoint.turns;
        let operation = if turns.is_empty() {
            if same(&checkpoint.cube, &self.position) || checkpoint.face_turns != self.face_turns {
                return Err(InvalidHistory);
            }
            Operation::Corrected(Box::new(checkpoint.cube.clone()))
        } else {
            let mut after = self.position.clone();
            after.apply_all(turns);
            if !same(&after, &checkpoint.cube)
                || checkpoint.face_turns != self.face_turns + move_count(turns)
            {
                return Err(InvalidHistory);
            }
            Operation::Turns(turns.clone())
        };
        // A new lesson starts at the last agreed position.
        let from = if same(&checkpoint.origin, &self.origin) {
            self.lesson.from
        } else if same(&checkpoint.origin, &self.position) {
            self.entries.len()
        } else {
            return Err(InvalidHistory);
        };
        self.entries.push(Entry {
            operation,
            stage: checkpoint.stage,
            confidence: checkpoint.confidence,
        });
        self.lesson = Lesson {
            from,
            next: checkpoint.next,
            completed: checkpoint.completed_stages,
            protected: checkpoint.protected.clone(),
        };
        self.origin = checkpoint.origin.clone();
        self.position = checkpoint.cube.clone();
        self.face_turns = checkpoint.face_turns;
        Ok(())
    }

    pub fn start(&self) -> &Cube {
        &self.start
    }
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub fn lesson(&self) -> &Lesson {
        &self.lesson
    }
    pub fn position(&self) -> &Cube {
        &self.position
    }
    pub fn face_turns(&self) -> usize {
        self.face_turns
    }
    /// Earlier achievements outlast a correction, so also look at the cube.
    pub fn is_complete(&self) -> bool {
        self.lesson.completed == Stage::ALL.len() && self.position.is_solved()
    }
}

/// What the learner found on coming back to a cube.
#[derive(Clone, Debug)]
pub enum Return {
    Matches,
    /// Turns made since the position shown for comparison, in the same grip.
    Moved(Vec<Turn>),
    Rescanned(Box<Cube>),
    New(Box<Cube>),
}

impl Session {
    /// Compare before anything else, however the last run ended.
    pub fn resume(journal: &Journal) -> Self {
        let mut session = Self::new(journal.position.clone());
        session.confirmed = session.comparison.take();
        session.origin = Some(journal.origin.clone());
        session.ticket =
            Ticket { position: session.ticket.position, serial: 0, cursor: journal.lesson.next };
        session.protected = journal.lesson.protected.clone();
        session.face_turns = journal.face_turns;
        session.completed = journal.lesson.completed;
        session
    }

    /// Turn the answer into a command. Extra moves and a rescan show the
    /// resulting cube for another comparison instead of trusting it.
    pub fn returning(&self, answer: Return) -> Result<Command, Rejected> {
        let agreed = self.confirmed().filter(|_| self.phase == Phase::Comparing).ok_or(Rejected)?;
        Ok(match answer {
            Return::Matches => Command::Accept,
            Return::Moved(turns) => {
                let mut cube = self.comparison().unwrap_or(agreed).clone();
                cube.apply_all(&turns);
                Command::Correct(Box::new(cube))
            }
            Return::Rescanned(cube) => Command::Correct(cube),
            Return::New(cube) => Command::Replace(cube),
        })
    }
}
