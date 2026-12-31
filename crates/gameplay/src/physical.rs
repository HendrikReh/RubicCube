//! Offline coaching for a real cube. Only an explicit agreement changes the
//! recorded position. This session has no score board, clock or virtual history.

use crate::{PositionId, Rejected, SessionId};
use cube::{
    Cancellation, Cube, SolveError, Turn,
    method::{self, Step},
};
use std::sync::atomic::{AtomicU64, Ordering};

mod journal;
mod lesson;
pub use journal::{Entry, InvalidHistory, Journal, Lesson, Operation, Return};
pub use lesson::{Checkpoint, Cursor, Instruction, Protection, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Comparing,
    Planning,
    Instructing,
    Waiting,
    Recovering,
    Paused,
    Complete,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    UserConfirmed,
    Verified,
    PartiallyVerified,
    Uncertain,
    Desynchronized,
}

/// A matching observation alone never acknowledges a physical move.
#[derive(Debug)]
pub enum Evidence {
    Partial,
    Uncertain,
    Full(Box<Cube>),
    Contradiction,
}

#[derive(Debug)]
pub enum Command {
    /// Agree that the cube shown for comparison matches the real one.
    Accept,
    /// The next unit, also in place of the one on display.
    Show(Unit),
    /// Leave the lesson for a solution that explains nothing. It has to solve
    /// the confirmed position.
    Follow(Vec<Turn>),
    /// Back to the lesson, from wherever the cube is by now.
    Teach,
    /// Seek within a demonstration, including zero to rewind it.
    Preview(usize),
    Observe(Evidence),
    Confirm,
    Help,
    /// Stage a new legal position for explicit comparison, retaining progress.
    Correct(Box<Cube>),
    Pause,
    Resume,
    /// Start a distinct session, discarding the old lesson.
    Replace(Box<Cube>),
    Exit,
}

#[derive(Debug)]
pub enum Event {
    Comparing,
    /// Initial agreement or explicit correction. Resume without a change
    /// produces Resumed instead of a duplicate checkpoint.
    Agreed(Box<Checkpoint>),
    Resumed,
    Planned,
    PlanFailed(SolveError),
    /// Another way to go on. The confirmed position is the same.
    Rerouted,
    Shown,
    Previewed,
    Observed(Confidence),
    Recovering,
    /// The sole write request for a confirmed turn, regrip or group.
    Committed(Box<Checkpoint>),
    Paused,
    Closed,
}

/// Capture this with input or work at its origin. Re-reading it on delivery
/// would accidentally let an old confirmation authorise a new instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    position: PositionId,
    serial: u64,
    cursor: Cursor,
}

impl Ticket {
    pub fn position(self) -> PositionId {
        self.position
    }
    pub fn cursor(self) -> Cursor {
        self.cursor
    }
}

/// Owned snapshot suitable for running away from the session thread.
#[derive(Clone, Debug)]
pub struct Request {
    ticket: Ticket,
    start: Cube,
    /// Where the lesson began. Differs from `start` after a restart or a correction.
    origin: Cube,
    protected: Option<Protection>,
    cancel: Cancellation,
}

struct Plan {
    steps: Vec<Step>,
    /// Where the lesson goes on, or `None` if it begins again at the current position.
    next: Option<Cursor>,
}

pub struct Response {
    ticket: Ticket,
    result: Result<Plan, SolveError>,
}

impl Request {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// The planner validates its complete replay in the supplied hold. After
    /// a restart the same plan has to lead back to the saved cursor.
    pub fn run(&self) -> Response {
        let plan = || {
            match method::plan(&self.origin, &self.cancel) {
                Err(SolveError::Cancelled) => return Err(SolveError::Cancelled),
                // A later version of the planner can fail there. The agreed
                // position still has a chance.
                Err(_) => {}
                Ok(steps) => {
                    let next = self.find(&steps);
                    if next.is_some() {
                        return Ok(Plan { steps, next });
                    }
                }
            }
            let steps = method::plan(&self.start, &self.cancel)?;
            Ok(Plan { steps, next: None })
        };
        Response { ticket: self.ticket, result: plan() }
    }

    /// The place of the agreed position in the plan. It can be ahead of the
    /// cursor, since a learner coming back has often made the turns that were
    /// asked for. Beyond the current step it would only be a coincidence.
    fn find(&self, steps: &[Step]) -> Option<Cursor> {
        let mut cube = self.origin.clone();
        let mut at = Cursor::default();
        let mut found = self.protected.is_none();
        loop {
            if let Some(protected) = &self.protected
                && protected.cursor == at
            {
                found = protected.start.facelets() == cube.facelets();
            }
            if at >= self.ticket.cursor && found && cube.facelets() == self.start.facelets() {
                return Some(at);
            }
            if at.step > self.ticket.cursor.step {
                return None;
            }
            let step = steps.get(at.step)?;
            cube.apply(step.turns[at.offset]);
            at = at.after(step, 1);
        }
    }
}

/// A solution followed instead of the lesson. Nothing of the lesson is lost
/// until its first turn has been confirmed.
struct Detour {
    turns: Vec<Turn>,
    done: usize,
}

pub struct Session {
    ticket: Ticket,
    phase: Phase,
    comparison: Option<Cube>,
    confirmed: Option<Cube>,
    /// The position the current plan and its cursor start from.
    origin: Option<Cube>,
    confidence: Confidence,
    job: Option<Request>,
    steps: Vec<Step>,
    detour: Option<Detour>,
    pending: Option<Instruction>,
    protected: Option<Protection>,
    face_turns: usize,
    completed: usize,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Session {
    pub fn new(cube: Cube) -> Self {
        // Independent instances can coexist, including two identical starts.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("physical session counter exhausted");
        let position = PositionId { session: SessionId(id), ..PositionId::default() };
        Self {
            ticket: Ticket { position, serial: 0, cursor: Cursor::default() },
            phase: Phase::Comparing,
            comparison: Some(cube),
            confirmed: None,
            origin: None,
            confidence: Confidence::Uncertain,
            job: None,
            steps: Vec::new(),
            detour: None,
            pending: None,
            protected: None,
            face_turns: 0,
            completed: 0,
        }
    }

    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn confidence(&self) -> Confidence {
        self.confidence
    }
    pub fn confirmed(&self) -> Option<&Cube> {
        self.confirmed.as_ref()
    }
    pub fn comparison(&self) -> Option<&Cube> {
        if self.phase == Phase::Comparing {
            self.comparison.as_ref().or(self.confirmed())
        } else {
            None
        }
    }
    pub fn expected(&self) -> Option<&Cube> {
        self.pending.as_ref().map(Instruction::expected)
    }
    pub fn demonstration(&self) -> Option<&Cube> {
        self.pending.as_ref().map(Instruction::demo)
    }
    pub fn instruction(&self) -> Option<&Instruction> {
        self.pending.as_ref()
    }
    /// What is being taught. Following a solution teaches nothing.
    pub fn step(&self) -> Option<&Step> {
        self.steps.get(self.ticket.cursor.step).filter(|_| self.detour.is_none())
    }
    /// The learner follows other turns than those of the lesson. A break does
    /// not end that, but another cube does.
    pub fn is_rerouted(&self) -> bool {
        self.detour.is_some()
    }
    /// The rest of the lesson, beginning with the next turn.
    pub fn ahead(&self) -> Vec<Step> {
        let Cursor { step, offset } = self.ticket.cursor;
        let mut steps = self.steps.get(step..).unwrap_or_default().to_vec();
        if let Some(first) = steps.first_mut() {
            first.turns.drain(..offset);
        }
        steps
    }
    /// Every turn from here to the solved cube, on the way being followed.
    pub fn remaining(&self) -> Vec<Turn> {
        match &self.detour {
            Some(detour) => detour.turns[detour.done..].to_vec(),
            None => self.ahead().into_iter().flat_map(|step| step.turns).collect(),
        }
    }
    pub fn protection(&self) -> Option<&Protection> {
        self.protected.as_ref()
    }
    /// During a final twist the planner needs its exact working grip, even
    /// after a rescan. A different legal position still permits recovery.
    pub fn requires_original_grip(&self, observed: &Cube) -> bool {
        self.protected.is_some()
            && self.confirmed().is_some_and(|held| {
                held.orientation() != observed.orientation()
                    && held.normalized().facelets() == observed.normalized().facelets()
            })
    }

    pub fn completed_stages(&self) -> usize {
        self.completed
    }
    pub fn face_turns(&self) -> usize {
        self.face_turns
    }
    pub fn request(&self) -> Option<Request> {
        self.job.clone()
    }

    fn cancel(&mut self) {
        if let Some(request) = self.job.take() {
            request.cancel.cancel();
        }
    }

    fn enter(&mut self, phase: Phase) {
        self.cancel();
        self.pending = None;
        if matches!(phase, Phase::Planning | Phase::Complete | Phase::Closed) {
            self.detour = None;
        }
        self.ticket.serial = self.ticket.serial.checked_add(1).expect("physical ticket exhausted");
        self.phase = phase;
    }

    /// Validate ownership before inspecting success or failure.
    pub fn deliver(&mut self, response: Response) -> Result<Event, Rejected> {
        if self.phase != Phase::Planning || response.ticket != self.ticket {
            return Err(Rejected);
        }
        match response.result {
            Ok(plan) => {
                self.steps = plan.steps;
                if let Some(next) = plan.next {
                    self.ticket.cursor = next;
                } else {
                    self.origin.clone_from(&self.confirmed);
                    self.ticket.cursor = Cursor::default();
                    self.protected = None;
                }
                self.advance_lesson();
                Ok(Event::Planned)
            }
            Err(error) => {
                self.enter(Phase::Recovering);
                Ok(Event::PlanFailed(error))
            }
        }
    }

    fn agree(&mut self) -> Event {
        let changed = self.comparison.take().is_some_and(|cube| {
            if self.confirmed().is_some_and(|old| old.facelets() == cube.facelets()) {
                return false;
            }
            self.confirmed = Some(cube);
            true
        });
        if changed {
            // Whether the lesson can go on from here shows in the next plan.
            self.ticket.position.advance();
            self.steps.clear();
            self.detour = None;
        }
        self.confidence = Confidence::UserConfirmed;
        let cube = self.confirmed().expect("a comparison has a position");
        if cube.is_solved() || self.step().is_some() || self.detour.is_some() {
            // Resume the exact suffix, including a partially performed twist.
            self.advance_lesson();
        } else {
            self.plan();
        }
        if changed {
            Event::Agreed(Box::new(self.checkpoint(Vec::new(), None)))
        } else {
            Event::Resumed
        }
    }

    fn plan(&mut self) {
        let start = self.confirmed().expect("only agreed positions are planned").clone();
        let origin = self.origin.get_or_insert_with(|| start.clone()).clone();
        let protected = self.protected.clone();
        self.enter(Phase::Planning);
        let cancel = Cancellation::default();
        self.job = Some(Request { ticket: self.ticket, start, origin, protected, cancel });
    }

    fn is_solved_by(&self, turns: &[Turn]) -> bool {
        self.confirmed().is_some_and(|cube| {
            let mut trial = cube.clone();
            trial.apply_all(turns);
            !turns.is_empty() && trial.is_solved()
        })
    }

    pub fn dispatch(&mut self, ticket: Ticket, command: Command) -> Result<Event, Rejected> {
        use Command::*;
        use Phase::*;
        if ticket != self.ticket || self.phase == Closed {
            return Err(Rejected);
        }
        Ok(match (self.phase, command) {
            (Comparing, Accept) => self.agree(),
            (Instructing | Waiting, Follow(turns)) if self.is_solved_by(&turns) => {
                self.enter(Instructing);
                self.detour = Some(Detour { turns, done: 0 });
                Event::Rerouted
            }
            (Instructing | Waiting, Teach) if self.detour.is_some() => {
                self.detour = None;
                if self.step().is_some() {
                    self.enter(Instructing);
                } else {
                    self.plan();
                }
                Event::Rerouted
            }
            (Instructing | Waiting, Show(unit)) => {
                let instruction = Instruction::new(self, unit);
                self.enter(Waiting);
                self.pending = Some(instruction);
                self.confidence = Confidence::Uncertain;
                Event::Shown
            }
            (Waiting, Preview(count)) => {
                let pending = self.pending.as_mut().expect("waiting for an instruction");
                pending.seek(count)?;
                Event::Previewed
            }
            (Waiting, Observe(evidence)) => {
                self.confidence = match evidence {
                    Evidence::Partial => Confidence::PartiallyVerified,
                    Evidence::Uncertain => Confidence::Uncertain,
                    Evidence::Full(seen)
                        if seen.facelets() == self.expected().unwrap().facelets() =>
                    {
                        Confidence::Verified
                    }
                    Evidence::Full(_) | Evidence::Contradiction => {
                        self.enter(Recovering);
                        self.confidence = Confidence::Desynchronized;
                        return Ok(Event::Recovering);
                    }
                };
                Event::Observed(self.confidence)
            }
            (Waiting, Help) => {
                self.enter(Recovering);
                self.confidence = Confidence::Uncertain;
                Event::Recovering
            }
            (Waiting, Confirm) => self.commit(),
            (Comparing | Planning | Recovering, Correct(cube))
                if !self.requires_original_grip(&cube) =>
            {
                self.enter(Comparing);
                self.comparison = Some(*cube);
                self.confidence = Confidence::Uncertain;
                Event::Comparing
            }
            (Comparing | Planning | Instructing | Waiting | Recovering, Pause) => {
                self.enter(Paused);
                Event::Paused
            }
            (Paused, Resume) => {
                self.enter(Comparing);
                self.confidence = Confidence::Uncertain;
                Event::Comparing
            }
            (_, Replace(cube)) => {
                *self = Self::new(*cube);
                Event::Comparing
            }
            (_, Exit) => {
                self.enter(Closed);
                Event::Closed
            }
            _ => return Err(Rejected),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_planning_failure_preserves_the_checkpoint_and_requests_recovery() {
        let start = Cube::from_sequence(&cube::parse_sequence("U R").unwrap());
        let mut session = Session::new(start.clone());
        session.dispatch(session.ticket(), Command::Accept).unwrap();
        let ticket = session.ticket();
        let failed = Response { ticket, result: Err(SolveError::Exhausted) };
        assert!(matches!(session.deliver(failed), Ok(Event::PlanFailed(SolveError::Exhausted))));
        assert_eq!(session.phase(), Phase::Recovering);
        assert!(session.request().is_none());
        assert_eq!(session.confirmed(), Some(&start));
        assert_eq!(session.ticket().position(), ticket.position());
        assert!(session.dispatch(ticket, Command::Confirm).is_err());
    }
}
