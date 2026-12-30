//! Player intent, the turn in motion and the history of the settled position.

use cube::{Rot, Turn};
use std::collections::VecDeque;

/// Who asked for a turn. Only player turns can be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Player,
    /// An inverse requested by Undo, or a turn already scheduled for reversal.
    Undo,
    Setup,
    /// A computer solution, demonstration or coach turn.
    Computer,
}

/// Unique for the lifetime of a history, including across resets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnId(u64);

/// A started turn and the source it counts towards at settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pub id: TurnId,
    pub turn: Turn,
    pub by: By,
    /// The motion may still finish on screen after its session was replaced.
    /// It must not notify the new session or enter its history.
    pub detached: bool,
}

/// The sole owner of buffered moves, reversal reservations and player history.
/// The renderer keeps the active ID and interpolates its angle independently.
#[derive(Default)]
pub struct History {
    waiting: VecDeque<(TurnId, Turn, By)>,
    active: Option<Started>,
    committed: Vec<Turn>,
    sequence: u64,
}

impl History {
    /// Assign identity before the renderer starts. A replacement or Undo can
    /// drop the intent, but its ID is never reused for a different motion.
    pub fn push(&mut self, turn: Turn, by: By) -> TurnId {
        let id = self.reserve();
        self.waiting.push_back((id, turn, by));
        id
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    fn reserve(&mut self) -> TurnId {
        self.sequence = self.sequence.checked_add(1).expect("turn counter exhausted");
        TurnId(self.sequence)
    }

    fn start(&mut self, id: TurnId, turn: Turn, by: By) -> Started {
        let started = Started { id, turn, by, detached: false };
        self.active = Some(started);
        started
    }

    pub fn begin_next(&mut self) -> Option<Started> {
        if self.active.is_some() {
            return None;
        }
        let (id, turn, by) = self.waiting.pop_front()?;
        Some(self.start(id, turn, by))
    }

    /// The pointer already owns the layers when a drag commits. Keys buffered
    /// while the pointer was down must wait for that turn to finish.
    pub fn begin_drag(&mut self, turn: Turn) -> Option<TurnId> {
        self.active.is_none().then(|| {
            let id = self.reserve();
            self.start(id, turn, By::Player).id
        })
    }

    /// Only the current motion can settle, and only once.
    pub fn settle(&mut self, id: TurnId) -> Option<Started> {
        let turn = self.active.filter(|t| t.id == id)?;
        self.active = None;
        if turn.by == By::Player && !turn.detached {
            self.committed.push(turn.turn);
        } else if turn.by == By::Computer && turn.turn.is_whole_cube() && !turn.detached {
            // Coach rotations change which face an earlier player move refers to.
            let by = turn.turn.rotation();
            self.rename(&by);
            // Hiding a hint can reserve a reversal before its rotation settles.
            for (_, queued, source) in &mut self.waiting {
                if *source == By::Undo {
                    *queued = queued.rotated(&by);
                }
            }
        }
        Some(turn)
    }

    fn queued_player(&self) -> Option<usize> {
        self.waiting.iter().rposition(|(_, _, by)| *by == By::Player)
    }

    fn moving_player(&self) -> bool {
        self.active.is_some_and(|t| t.by == By::Player && !t.detached)
    }

    pub fn can_undo(&self) -> bool {
        !self.committed.is_empty() || self.moving_player() || self.queued_player().is_some()
    }

    /// Reserve exactly one reversal. Only a successful request disqualifies.
    pub fn undo(&mut self) -> bool {
        if let Some(index) = self.queued_player() {
            self.waiting.remove(index);
        } else if self.moving_player() {
            let active = self.active.as_mut().expect("moving player");
            active.by = By::Undo;
            let inverse = active.turn.inverse();
            let id = self.reserve();
            self.waiting.push_front((id, inverse, By::Undo));
        } else if let Some(turn) = self.committed.pop() {
            self.push(turn.inverse(), By::Undo);
        } else {
            return false;
        }
        true
    }

    pub fn clear_queue(&mut self) {
        self.waiting.clear();
    }

    /// Stop keeps inverses already taken out of history.
    pub fn stop_queue(&mut self) {
        self.waiting.retain(|(_, _, by)| *by == By::Undo);
    }

    /// Abandon the old attempt without snapping a moving layer back. Stop
    /// keeps accepted reversals, but a former playback turn must not be
    /// reported to the replacement session as a coach turn.
    pub fn forget_history(&mut self) {
        self.committed.clear();
        if let Some(active) = &mut self.active
            && active.by != By::Undo
        {
            active.detached = true;
        }
    }

    /// Discard the old session while letting the current animation finish.
    pub fn new_session(&mut self) {
        self.waiting.clear();
        self.committed.clear();
        if let Some(active) = &mut self.active {
            active.detached = true;
        }
    }

    /// A board replacement discards even the current motion.
    pub fn reset(&mut self) {
        self.active = None;
        self.new_session();
    }

    /// Rename the settled moves when the idle cube changes frame.
    pub fn rename(&mut self, by: &Rot) {
        for turn in &mut self.committed {
            *turn = turn.rotated(by);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{Axis, Cube};

    fn play(queue: &mut History, notation: &str) {
        queue.push(notation.parse().unwrap(), By::Player);
    }

    fn settle_all(queue: &mut History, cube: &mut Cube) -> Vec<By> {
        let mut sources = Vec::new();
        while let Some(turn) = queue.begin_next() {
            let settled = queue.settle(turn.id).unwrap();
            cube.apply(settled.turn);
            sources.push(settled.by);
        }
        sources
    }

    #[test]
    fn undo_reserves_waiting_then_active_then_committed_once() {
        let mut h = History::default();
        let mut cube = Cube::solved();
        play(&mut h, "R");
        settle_all(&mut h, &mut cube);
        play(&mut h, "U");
        let u = h.begin_next().unwrap();
        play(&mut h, "F");
        assert!(h.undo());
        assert_eq!(h.waiting(), 0);
        assert!(h.undo());
        assert!(h.undo());
        assert!(!h.undo());
        assert_eq!(h.waiting(), 2);
        play(&mut h, "L");
        h.stop_queue();
        let settled = h.settle(u.id).unwrap();
        assert_eq!(settled.by, By::Undo);
        cube.apply(settled.turn);
        assert_eq!(settle_all(&mut h, &mut cube), [By::Undo, By::Undo]);
        assert!(cube.is_solved());
        assert!(!h.can_undo());
    }

    #[test]
    fn resetting_rejects_late_and_duplicate_settlement_even_for_identical_turns() {
        let mut h = History::default();
        play(&mut h, "R");
        let old = h.begin_next().unwrap();
        h.reset();
        play(&mut h, "R");
        let current = h.begin_next().unwrap();
        assert_ne!(old.id, current.id);
        assert!(h.settle(old.id).is_none());
        assert!(h.begin_next().is_none());
        assert_eq!(h.settle(current.id), Some(current));
        assert!(h.settle(current.id).is_none());
        assert!(h.undo());
        assert!(!h.undo());
    }

    #[test]
    fn replacing_session_excludes_active_turn_and_discards_waiting_keys() {
        let mut h = History::default();
        play(&mut h, "U");
        let u = h.begin_next().unwrap();
        play(&mut h, "R");
        h.new_session();
        assert_eq!(h.waiting(), 0);
        assert!(!h.can_undo());
        assert!(h.settle(u.id).unwrap().detached);
        assert!(!h.undo());
    }

    #[test]
    fn setup_and_coaching_do_not_become_player_intents() {
        let mut h = History::default();
        h.push("F".parse().unwrap(), By::Setup);
        play(&mut h, "B");
        h.push("U".parse().unwrap(), By::Computer);
        assert!(h.undo());
        assert!(!h.can_undo());
        let mut cube = Cube::solved();
        assert_eq!(settle_all(&mut h, &mut cube), [By::Setup, By::Computer]);
        assert!(!h.undo());
    }

    #[test]
    fn undo_reserved_during_a_coach_rotation_uses_the_new_frame() {
        let mut h = History::default();
        let mut cube = Cube::solved();
        play(&mut h, "F");
        settle_all(&mut h, &mut cube);
        h.push("y".parse().unwrap(), By::Computer);
        let rotation = h.begin_next().unwrap();
        assert!(h.undo());
        cube.apply(h.settle(rotation.id).unwrap().turn);
        settle_all(&mut h, &mut cube);
        assert!(cube.is_solved());
    }

    #[test]
    fn committed_drag_precedes_buffered_keys_and_undo_tracks_frame_changes() {
        let mut h = History::default();
        let mut cube = Cube::solved();
        play(&mut h, "R");
        let drag = h.begin_drag("M".parse().unwrap()).unwrap();
        assert!(h.begin_next().is_none());
        assert!(h.begin_drag("U".parse().unwrap()).is_none());
        cube.apply(h.settle(drag).unwrap().turn);
        settle_all(&mut h, &mut cube);
        for axis in Axis::ALL {
            let rotation = Rot::quarter_turns(axis, 1);
            h.rename(&rotation);
            cube = cube.reoriented(&rotation);
        }
        assert!(h.undo());
        assert!(h.undo());
        settle_all(&mut h, &mut cube);
        assert!(cube.is_solved());
    }
}
