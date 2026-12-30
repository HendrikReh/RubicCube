//! Timing and score qualification for one starting position.

use crate::BoardId;
use std::time::Duration;

/// An event that permanently disqualifies this attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Undo,
    Hint,
    Demonstration,
    Takeover,
    Pause,
    Step,
    Interruption,
    IncompleteSetup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Clock {
    #[default]
    Stopped,
    Running {
        since: Duration,
    },
    Paused,
}

/// Exact elapsed time and eligibility. Supply monotonic timestamps from a
/// single source. Create a fresh attempt only for a new starting position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attempt {
    board: Option<BoardId>,
    reasons: u16,
    clock: Clock,
    accumulated: Duration,
}

impl Attempt {
    pub fn new(board: Option<BoardId>) -> Self {
        Self { board, ..Self::default() }
    }

    pub fn deny(&mut self, reason: Reason) {
        self.reasons |= 1 << reason as u8;
    }

    pub fn denied(&self, reason: Reason) -> bool {
        self.reasons & (1 << reason as u8) != 0
    }

    /// The session must additionally verify setup and final settlement.
    pub fn eligible(&self) -> bool {
        self.board.is_some() && self.reasons == 0
    }

    /// A computer takeover has its own start time but inherits all denials.
    pub fn start(&mut self, at: Duration) {
        self.accumulated = Duration::ZERO;
        self.clock = Clock::Running { since: at };
    }

    pub fn running(&self) -> bool {
        matches!(self.clock, Clock::Running { .. })
    }

    pub fn elapsed(&self, now: Duration) -> Duration {
        match self.clock {
            Clock::Running { since } => self.accumulated.saturating_add(now.saturating_sub(since)),
            Clock::Paused | Clock::Stopped => self.accumulated,
        }
    }

    pub fn pause(&mut self, at: Duration) {
        if self.running() {
            self.deny(Reason::Pause);
            self.accumulated = self.elapsed(at);
            self.clock = Clock::Paused;
        }
    }

    /// Stepping back after completion preserves the finished interval.
    pub(crate) fn reopen(&mut self) {
        self.clock = Clock::Paused;
    }

    pub fn resume(&mut self, at: Duration) {
        if self.clock == Clock::Paused {
            self.clock = Clock::Running { since: at };
        }
    }

    pub fn finish(&mut self, at: Duration) -> Duration {
        self.accumulated = self.elapsed(at);
        self.clock = Clock::Stopped;
        self.accumulated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration as D;

    fn ranked() -> Attempt {
        Attempt::new(Some(BoardId::RANDOM))
    }

    #[test]
    fn ranking_retains_exact_ties_and_sub_hundredth_differences() {
        let measure = |offset, elapsed| {
            let mut attempt = ranked();
            attempt.start(offset);
            attempt.finish(offset + elapsed)
        };
        let duration = D::from_secs(3);
        let first = measure(D::from_secs(1), duration);
        let tied = measure(D::from_secs(10_000_000), duration);
        let slower = measure(D::from_secs(10_000_000), duration + D::from_nanos(1));
        assert_eq!(first, tied);
        assert!(tied < slower);
    }

    #[test]
    fn only_running_intervals_count_and_finish_is_final() {
        let mut a = ranked();
        let s = D::from_secs;
        a.resume(s(1));
        assert!(!a.running());
        a.start(s(3));
        assert!(a.running());
        assert_eq!(a.elapsed(s(4)), s(1));
        a.pause(s(5));
        assert!(a.denied(Reason::Pause));
        assert!(!a.running());
        a.pause(s(7));
        assert_eq!(a.elapsed(s(8)), s(2));
        a.resume(s(9));
        a.resume(s(10));
        assert_eq!(a.finish(s(12)), s(5));
        a.resume(s(13));
        assert!(!a.running());
        assert_eq!(a.finish(s(15)), s(5));
    }

    #[test]
    fn finishing_a_paused_step_excludes_time_spent_reading() {
        let mut a = ranked();
        a.start(D::ZERO);
        a.pause(D::from_millis(85));
        assert_eq!(a.finish(D::from_secs(60)), D::from_millis(85));
        assert!(!a.eligible());
    }

    #[test]
    fn only_a_fresh_scoring_board_can_restore_eligibility() {
        assert!(!Attempt::default().eligible());
        let reasons = [
            Reason::Undo,
            Reason::Hint,
            Reason::Demonstration,
            Reason::Takeover,
            Reason::Pause,
            Reason::Step,
            Reason::Interruption,
            Reason::IncompleteSetup,
        ];
        for reason in reasons {
            let mut a = ranked();
            assert!(a.eligible());
            a.deny(reason);
            a.deny(reason);
            assert!(!a.eligible());
            for candidate in reasons {
                assert_eq!(a.denied(candidate), candidate == reason);
            }
            a.start(D::ZERO);
            a.deny(Reason::Takeover);
            a.start(D::from_secs(7));
            assert_eq!(a.finish(D::from_secs(8)), D::from_secs(1));
            assert!(a.denied(reason) && a.denied(Reason::Takeover));
            assert!(!a.eligible());
        }
    }
}
