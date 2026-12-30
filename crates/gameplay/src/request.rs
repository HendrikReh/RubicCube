//! Identity and lifetime of off-thread work. Only the owner of the current
//! request may publish a result, including an error.

use crate::{Method, Phase, PositionId, Session, Setup};
use cube::Rot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Prepare(Setup),
    Solve(Method),
}

impl Work {
    pub fn pending(session: &Session) -> Option<Self> {
        match session.phase() {
            Phase::Preparing => Some(Self::Prepare(session.setup())),
            Phase::Computing(method) => Some(Self::Solve(method)),
            _ => None,
        }
    }
}

/// A ticket is scoped to one request stream. It travels with the worker's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    serial: u64,
    position: PositionId,
    frame: Rot,
    work: Work,
}

impl Request {
    pub fn work(self) -> Work {
        self.work
    }

    pub fn position(self) -> PositionId {
        self.position
    }

    fn matches(self, session: &Session, frame: Rot) -> bool {
        self.position == session.position()
            && self.frame == frame
            && Some(self.work) == Work::pending(session)
    }
}

/// One stream per puzzle. Keep this across resets, even when dropping a worker.
#[derive(Default)]
pub struct Requests {
    serial: u64,
    pending: Option<Request>,
}

impl Requests {
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn current(&self, session: &Session, frame: Rot) -> bool {
        self.pending.is_some_and(|request| request.matches(session, frame))
    }

    /// Reissue even if the new work has identical inputs.
    pub fn start(&mut self, session: &Session, frame: Rot) -> Option<Request> {
        let work = Work::pending(session)?;
        self.serial = self.serial.checked_add(1).expect("request counter exhausted");
        let request = Request { serial: self.serial, position: session.position(), frame, work };
        self.pending = Some(request);
        Some(request)
    }

    /// Validate before inspecting success or failure. A superseded response
    /// must never consume the replacement request.
    pub fn consume(&mut self, request: Request, session: &Session, frame: Rot) -> bool {
        if self.pending != Some(request) || !request.matches(session, frame) {
            return false;
        }
        self.pending = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{Axis, parse_sequence};
    use std::time::Duration;

    const FRAME: Rot = Rot::IDENTITY;

    #[test]
    fn only_the_latest_request_can_finish_once_even_on_identical_input() {
        let mut session = Session::default();
        let mut requests = Requests::default();
        assert_eq!(requests.start(&session, FRAME), None);
        session.prepare(Setup::Random);
        let first = requests.start(&session, FRAME).unwrap();
        let next = requests.start(&session, FRAME).unwrap();
        assert_ne!(first, next);
        assert!(!requests.consume(first, &session, FRAME));
        assert!(requests.consume(next, &session, FRAME));
        assert!(!requests.consume(next, &session, FRAME));
        let stopped = requests.start(&session, FRAME).unwrap();
        requests.cancel();
        assert!(!requests.consume(stopped, &session, FRAME));
    }

    #[test]
    fn matching_session_requires_matching_revision_frame_and_method() {
        let mut session = Session::default();
        let mut requests = Requests::default();
        session.compute(Method::Shortest, Duration::ZERO).unwrap();
        let request = requests.start(&session, FRAME).unwrap();
        let other = Rot::quarter_turns(Axis::Y, 1);
        assert!(!requests.consume(request, &session, other));
        let mut changed = Session::default();
        changed.compute(Method::LayerByLayer, Duration::ZERO).unwrap();
        assert_eq!(changed.position(), session.position());
        assert!(!requests.consume(request, &changed, FRAME));
        session.player_turn(parse_sequence("R").unwrap()[0]).unwrap();
        assert_eq!(request.position().session(), session.position().session());
        assert!(!requests.consume(request, &session, FRAME));
    }

    #[test]
    fn repeating_the_same_setup_starts_a_new_session() {
        let mut session = Session::default();
        let mut requests = Requests::default();
        session.prepare(Setup::Random);
        let request = requests.start(&session, FRAME).unwrap();
        session.prepare(Setup::Random);
        assert!(!requests.consume(request, &session, FRAME));
    }
}
