//! Legal transitions for one cube. The caller supplies real, monotonic timestamps.
//! No request can publish a result for a different position.

use crate::{Attempt, BoardId, ChapterId, PositionId, Reason, Setup};
use cube::{Cube, Turn};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Method {
    Shortest,
    LayerByLayer,
}

/// A verified completion. Only a completion with a board may be persisted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    pub board: Option<BoardId>,
    pub method: Option<Method>,
    pub elapsed: Duration,
    pub moves: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Preparing,
    Mixing { next: usize },
    Ready,
    Inspecting { deadline: Duration },
    Solving,
    Computing(Method),
    Playing(Method),
    Paused(Method),
    Done(Completion),
    Tutorial(ChapterId),
    Demo { paused: bool },
}

/// The request is invalid in this phase or its evidence does not match.
/// Rejection leaves the session unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rejected;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    position: PositionId,
    setup: Setup,
    phase: Phase,
    scramble: Vec<Turn>,
    attempt: Attempt,
    moves: u32,
    // A drag may start before inspection expires but commit afterwards.
    expired_at: Option<Duration>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            position: PositionId::default(),
            setup: Setup::Free,
            phase: Phase::Idle,
            scramble: Vec::new(),
            attempt: Attempt::default(),
            moves: 0,
            expired_at: None,
        }
    }
}

impl Session {
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn position(&self) -> PositionId {
        self.position
    }
    pub fn setup(&self) -> Setup {
        self.setup
    }
    pub fn scramble(&self) -> &[Turn] {
        &self.scramble
    }
    pub fn moves(&self) -> u32 {
        self.moves
    }
    pub fn elapsed(&self, now: Duration) -> Duration {
        self.attempt.elapsed(now)
    }
    /// Whole seconds remaining, rounded up for both the display and ticks.
    pub fn inspection_seconds(&self, now: Duration) -> Option<u64> {
        let Phase::Inspecting { deadline } = self.phase else { return None };
        let left = deadline.saturating_sub(now);
        Some(left.as_secs().saturating_add(u64::from(left.subsec_nanos() != 0)))
    }

    /// The app has confirmed a significant suspension. It can disqualify an
    /// in-progress board, including inspection, but cannot undo a result.
    pub fn interrupt(&mut self) {
        if self.setup.board().is_some() && !matches!(self.phase, Phase::Done(_)) {
            self.deny(Reason::Interruption);
        }
    }

    pub fn running(&self) -> bool {
        self.attempt.running()
    }
    pub fn denied(&self, reason: Reason) -> bool {
        self.attempt.denied(reason)
    }
    pub fn deny(&mut self, reason: Reason) {
        self.attempt.deny(reason);
    }
    /// Prefer the underlying intervention over consequences such as
    /// pausing to step or taking over after a hint.
    pub fn disqualification(&self) -> Option<Reason> {
        [
            Reason::IncompleteSetup,
            Reason::Interruption,
            Reason::Undo,
            Reason::Hint,
            Reason::Demonstration,
            Reason::Step,
            Reason::Pause,
            Reason::Takeover,
        ]
        .into_iter()
        .find(|&r| self.denied(r))
    }

    pub fn assisted(&self) -> bool {
        !self.attempt.eligible() && self.setup.board().is_some()
    }

    /// Automatic playback is a phase property. A paused motion may still settle.
    pub fn playing(&self) -> bool {
        matches!(self.phase, Phase::Playing(_) | Phase::Demo { paused: false })
    }

    pub fn accepts_turns(&self) -> bool {
        matches!(
            self.phase,
            Phase::Idle
                | Phase::Ready
                | Phase::Inspecting { .. }
                | Phase::Solving
                | Phase::Done(_)
                | Phase::Tutorial(_)
        )
    }

    /// Reset and all forms of replacement invalidate outstanding work.
    pub fn reset(&mut self) {
        self.position.replace();
        *self = Self { position: self.position, ..Self::default() };
    }

    pub fn stop(&mut self) {
        let incomplete = matches!(self.phase, Phase::Preparing | Phase::Mixing { .. });
        self.reset();
        if incomplete {
            self.deny(Reason::IncompleteSetup);
        }
    }

    pub fn lesson(&mut self, id: ChapterId) {
        self.reset();
        self.phase = Phase::Tutorial(id);
    }

    pub fn demo(&mut self) {
        self.reset();
        self.phase = Phase::Demo { paused: false };
        self.deny(Reason::Demonstration);
    }

    pub fn prepare(&mut self, setup: Setup) {
        self.reset();
        self.setup = setup;
        self.attempt = Attempt::new(setup.board());
        self.phase = Phase::Preparing;
    }

    pub fn prepared(
        &mut self,
        id: PositionId,
        start: &Cube,
        turns: Vec<Turn>,
    ) -> Result<(), Rejected> {
        if self.phase != Phase::Preparing || self.position != id || !start.is_solved() {
            return Err(Rejected);
        }
        match self.setup {
            Setup::Pattern(p) if cube::patterns::by_id(p.id) != Some(p) || turns != p.turns() => {
                return Err(Rejected);
            }
            Setup::Random if turns.is_empty() => return Err(Rejected),
            Setup::Free if !turns.is_empty() => return Err(Rejected),
            _ => {}
        }
        self.scramble = turns;
        self.phase = Phase::Mixing { next: 0 };
        Ok(())
    }

    /// Each acknowledgement must match the next requested setup turn.
    pub fn setup_turn(&mut self, turn: Turn) -> Result<(), Rejected> {
        let Phase::Mixing { next } = &mut self.phase else { return Err(Rejected) };
        if self.scramble.get(*next) != Some(&turn) {
            return Err(Rejected);
        }
        *next += 1;
        self.position.advance();
        Ok(())
    }

    /// An empty animation queue alone cannot make a board eligible.
    pub fn mixed(&mut self, actual: &Cube, now: Duration, inspect: bool) -> Result<(), Rejected> {
        let Phase::Mixing { next } = self.phase else { return Err(Rejected) };
        if next != self.scramble.len() {
            return Err(Rejected);
        }
        if self.setup.board().is_some()
            && (actual.is_solved() || actual != &Cube::from_sequence(&self.scramble))
        {
            return Err(Rejected);
        }
        self.phase = match self.setup {
            Setup::Free => Phase::Idle,
            Setup::Practice { stage, .. } => Phase::Tutorial(ChapterId::for_stage(stage)),
            _ if inspect => {
                Phase::Inspecting { deadline: now.saturating_add(Duration::from_secs(15)) }
            }
            _ => Phase::Ready,
        };
        Ok(())
    }

    /// A cancelled drag and a whole-cube turn both supply None. Backdate a
    /// committed drag to the threshold crossing, even across a slow frame.
    pub fn tick(&mut self, now: Duration, first: Option<Duration>) {
        let first = first.filter(|&t| t <= now);
        let start = match self.phase {
            Phase::Ready => first,
            Phase::Inspecting { deadline } => match first {
                Some(at) => Some(at.min(deadline)),
                None if now >= deadline => {
                    self.expired_at = Some(deadline);
                    Some(deadline)
                }
                _ => None,
            },
            Phase::Solving if first.is_some() => {
                let deadline = self.expired_at.take();
                first.filter(|&t| deadline.is_some_and(|d| t < d))
            }
            _ => None,
        };
        if let Some(at) = start {
            self.phase = Phase::Solving;
            self.attempt.start(at);
        }
    }

    pub fn compute(&mut self, method: Method, now: Duration) -> Result<(), Rejected> {
        match self.phase {
            Phase::Inspecting { deadline } if now >= deadline => self.deny(Reason::Takeover),
            Phase::Ready | Phase::Inspecting { .. } => {}
            Phase::Idle | Phase::Solving | Phase::Done(_) => self.deny(Reason::Takeover),
            _ => return Err(Rejected),
        }
        self.moves = 0;
        self.phase = Phase::Computing(method);
        self.attempt.start(now);
        Ok(())
    }

    pub fn loaded(&mut self, position: PositionId) -> Result<(), Rejected> {
        let Phase::Computing(method) = self.phase else { return Err(Rejected) };
        if position != self.position {
            return Err(Rejected);
        }
        self.phase = Phase::Playing(method);
        Ok(())
    }

    pub fn pause(&mut self, now: Duration) -> Result<(), Rejected> {
        self.phase = match self.phase {
            Phase::Playing(method) => {
                self.attempt.pause(now);
                Phase::Paused(method)
            }
            Phase::Demo { paused: false } => Phase::Demo { paused: true },
            _ => return Err(Rejected),
        };
        Ok(())
    }

    pub fn resume(&mut self, now: Duration) -> Result<(), Rejected> {
        self.phase = match self.phase {
            Phase::Paused(method) => {
                self.attempt.resume(now);
                Phase::Playing(method)
            }
            Phase::Demo { paused: true } => Phase::Demo { paused: false },
            _ => return Err(Rejected),
        };
        Ok(())
    }

    pub fn step(&mut self, now: Duration) -> Result<(), Rejected> {
        match self.phase {
            Phase::Playing(_) | Phase::Demo { paused: false } => self.pause(now)?,
            Phase::Done(Completion { method: Some(m), .. }) => {
                self.attempt.reopen();
                self.phase = Phase::Paused(m);
            }
            Phase::Paused(_) | Phase::Demo { paused: true } => {}
            _ => return Err(Rejected),
        }
        self.deny(Reason::Step);
        Ok(())
    }

    /// A turn accepted just before Solve may arrive while waiting to launch the job.
    pub fn player_turn(&mut self, turn: Turn) -> Result<(), Rejected> {
        // A timed layer needs a start timestamp before its settlement. Otherwise
        // a caller could present a changed board as an untouched computer solve.
        if !turn.is_whole_cube() && matches!(self.phase, Phase::Ready | Phase::Inspecting { .. }) {
            return Err(Rejected);
        }
        if matches!(self.phase, Phase::Computing(_)) {
            if !turn.is_whole_cube() {
                self.deny(Reason::Takeover);
            }
        } else if !self.accepts_turns() {
            return Err(Rejected);
        }
        if matches!(self.phase, Phase::Done(_)) {
            self.reset();
        }
        self.position.advance();
        self.moves = self.moves.saturating_add(cube::move_count([&turn]) as u32);
        Ok(())
    }

    /// Reorientation and coach moves change the position without adding a player move.
    pub fn uncounted_turn(&mut self) -> Result<(), Rejected> {
        if matches!(self.phase, Phase::Preparing | Phase::Mixing { .. } | Phase::Computing(_)) {
            return Err(Rejected);
        }
        self.position.advance();
        Ok(())
    }

    pub fn playback_turn(&mut self, moves: u32) -> Result<(), Rejected> {
        if !matches!(self.phase, Phase::Playing(_) | Phase::Paused(_) | Phase::Demo { .. }) {
            return Err(Rejected);
        }
        self.position.advance();
        self.moves = moves;
        Ok(())
    }

    pub fn finish(&mut self, actual: &Cube, now: Duration) -> Result<Completion, Rejected> {
        if !actual.is_solved() {
            return Err(Rejected);
        }
        let method = match self.phase {
            Phase::Solving => None,
            Phase::Playing(m) | Phase::Paused(m) => Some(m),
            _ => return Err(Rejected),
        };
        let result = Completion {
            board: self.setup.board().filter(|_| self.attempt.eligible()),
            method,
            elapsed: self.attempt.finish(now),
            moves: self.moves,
        };
        self.phase = Phase::Done(result);
        Ok(result)
    }

    /// Tutorial is a session phase. Only the live goal can advance it.
    pub fn sync_tutorial(&mut self, coach: &crate::coaching::Coach) {
        if !matches!(self.phase(), Phase::Tutorial(_)) {
            return;
        }
        if coach.coaching() != crate::Coaching::Guided {
            self.stop();
        } else if let Some(stage) = coach.stage() {
            self.phase = Phase::Tutorial(ChapterId::for_stage(stage));
        }
    }
}
