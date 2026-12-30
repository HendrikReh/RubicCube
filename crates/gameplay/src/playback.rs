//! One playback instruction at a time, acknowledged by the motion that owns it.

use crate::{By, History, TurnId};
use cube::{Cube, Rot, Turn, Vec3i, move_count};

/// A step of a solution, with the pieces identified by their home cells.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub heading: String,
    pub text: String,
    pub focus: Vec<Vec3i>,
    pub turns: Vec<Turn>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Forward,
    Back,
}

impl Direction {
    fn apply(self, turn: Turn) -> Turn {
        match self {
            Self::Forward => turn,
            Self::Back => turn.inverse(),
        }
    }
}

/// One borrowed view for the explanation, highlighted pieces and move strip.
/// The final group remains visible after completion with no selected turn.
#[derive(Clone, Copy, Debug)]
pub struct PlaybackView<'a> {
    pub group: &'a Group,
    pub group_index: usize,
    pub turn_index: usize,
    /// The moving turn, or the next forward turn at rest.
    pub turn: Option<Turn>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Cursor {
    group: usize,
    turn: usize,
}

#[derive(Clone, Copy, Debug)]
struct Step {
    id: TurnId,
    at: Cursor,
    direction: Direction,
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    Scheduled(Step),
    Active(Step),
}

#[derive(Default)]
pub struct Playback {
    groups: Vec<Group>,
    /// Always the next forward turn in the settled position.
    next: Cursor,
    motion: Option<Motion>,
    done: usize,
    total: usize,
}

impl Playback {
    pub fn new(groups: Vec<Group>) -> Self {
        let total = move_count(groups.iter().flat_map(|g| &g.turns));
        let mut plan = Self { groups, total, ..Self::default() };
        plan.skip_empty();
        plan
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn is_loaded(&self) -> bool {
        !self.groups.is_empty()
    }

    pub fn is_finished(&self) -> bool {
        self.next.group == self.groups.len() && self.motion.is_none()
    }

    fn previous(&self) -> Option<Cursor> {
        if self.next.turn > 0 {
            return Some(Cursor { turn: self.next.turn - 1, ..self.next });
        }
        let group = self.groups[..self.next.group].iter().rposition(|g| !g.turns.is_empty())?;
        Some(Cursor { group, turn: self.groups[group].turns.len() - 1 })
    }

    pub fn can_step_back(&self) -> bool {
        self.motion.is_none() && self.previous().is_some()
    }

    fn moving(&self) -> Option<Step> {
        let (Motion::Scheduled(step) | Motion::Active(step)) = self.motion?;
        Some(step)
    }

    pub fn reversing(&self) -> bool {
        self.moving().is_some_and(|step| step.direction == Direction::Back)
    }

    /// The moving instruction stays visible until settlement. When rewinding,
    /// show the inverse in its original group even across empty steps.
    pub fn shown(&self) -> (usize, usize) {
        if let Some(step) = self.moving() {
            (step.at.group, step.at.turn)
        } else if self.is_finished()
            && let Some(last) = self.previous()
        {
            (last.group, last.turn + 1)
        } else {
            (self.next.group, self.next.turn)
        }
    }

    pub fn current(&self) -> Option<PlaybackView<'_>> {
        let (group_index, turn_index) = self.shown();
        let group = self.groups.get(group_index)?;
        let direction = self.moving().map_or(Direction::Forward, |step| step.direction);
        let turn = group.turns.get(turn_index).map(|&turn| direction.apply(turn));
        Some(PlaybackView { group, group_index, turn_index, turn })
    }

    /// Check a newly loaded solution before it can move the displayed cube.
    pub fn solves(&self, cube: &Cube) -> bool {
        let mut result = cube.clone();
        for group in &self.groups {
            result.apply_all(&group.turns);
        }
        result.is_solved()
    }

    pub fn turns_total(&self) -> usize {
        self.total
    }

    pub fn turns_done(&self) -> usize {
        self.done
    }

    fn skip_empty(&mut self) {
        while self.groups.get(self.next.group).is_some_and(|g| self.next.turn == g.turns.len()) {
            self.next.group += 1;
            self.next.turn = 0;
        }
    }

    /// Only one instruction may be outstanding. Queueing never commits a move.
    pub fn schedule(&mut self, history: &mut History, direction: Direction) -> Option<TurnId> {
        if self.motion.is_some() {
            return None;
        }
        let at = match direction {
            Direction::Forward => self.next,
            Direction::Back => self.previous()?,
        };
        let turn = self.groups.get(at.group)?.turns[at.turn];
        let id = history.push(direction.apply(turn), By::Computer);
        self.motion = Some(Motion::Scheduled(Step { id, at, direction }));
        Some(id)
    }

    pub fn begin(&mut self, id: TurnId) -> bool {
        let Some(Motion::Scheduled(step)) = self.motion else { return false };
        if step.id != id {
            return false;
        }
        self.motion = Some(Motion::Active(step));
        true
    }

    /// Ignore stale, duplicate and out-of-order acknowledgements.
    pub fn finish(&mut self, id: TurnId) -> bool {
        let Some(Motion::Active(step)) = self.motion else { return false };
        if step.id != id {
            return false;
        }
        self.motion = None;
        let delta = move_count([&self.groups[step.at.group].turns[step.at.turn]]);
        match step.direction {
            Direction::Forward => {
                self.done += delta;
                self.next.turn += 1;
                self.skip_empty();
            }
            Direction::Back => {
                self.done -= delta;
                self.next = step.at;
            }
        }
        true
    }

    /// The idle cube changed frame. Home cells used for focus stay fixed.
    pub fn rename(&mut self, by: &Rot) {
        debug_assert!(self.motion.is_none());
        for turn in self.groups.iter_mut().flat_map(|g| &mut g.turns) {
            *turn = turn.rotated(by);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::*;
    use cube::{Axis, parse_sequence};

    fn plan(groups: &[&str]) -> Playback {
        Playback::new(
            groups
                .iter()
                .map(|s| Group {
                    text: s.to_string(),
                    turns: parse_sequence(s).unwrap(),
                    ..Group::default()
                })
                .collect(),
        )
    }

    fn settle(playback: &mut Playback, history: &mut History, direction: Direction) {
        let before = playback.turns_done();
        let id = playback.schedule(history, direction).unwrap();
        assert_eq!(playback.turns_done(), before);
        assert!(playback.schedule(history, direction).is_none());
        assert!(!playback.finish(id));
        let turn = history.begin_next().unwrap();
        assert_eq!(turn.id, id);
        assert!(playback.begin(id));
        assert!(!playback.begin(id));
        assert_eq!(playback.turns_done(), before);
        assert!(history.settle(id).is_some());
        assert!(playback.finish(id));
        assert!(!playback.finish(id));
    }

    #[test]
    fn demo_moves_follow_the_same_metric_in_both_directions() {
        let mut playback = plan(&["R2 x M' Fw y2"]);
        let mut history = History::default();
        assert_eq!(playback.turns_total(), 3);
        for n in [1, 1, 2, 3, 3] {
            settle(&mut playback, &mut history, Forward);
            assert_eq!(playback.turns_done(), n);
        }
        assert!(playback.is_finished());
        for n in [3, 2, 1, 1, 0] {
            settle(&mut playback, &mut history, Back);
            assert_eq!(playback.turns_done(), n);
        }
        assert!(!playback.can_step_back());
    }

    #[test]
    fn empty_groups_have_no_motion_in_either_direction() {
        let mut playback = plan(&["", ""]);
        let mut history = History::default();
        assert!(playback.is_finished());
        assert!(playback.current().is_none());
        for direction in [Forward, Back] {
            assert_eq!(playback.schedule(&mut history, direction), None);
        }
        assert_eq!(history.waiting(), 0);
    }

    #[test]
    fn forward_and_reverse_keep_the_moving_group_until_settlement() {
        let mut playback = plan(&["", "R y", "", "U", ""]);
        let mut history = History::default();
        assert_eq!(playback.shown(), (1, 0));
        assert!(!playback.can_step_back());
        settle(&mut playback, &mut history, Forward);
        let id = playback.schedule(&mut history, Forward).unwrap();
        assert_eq!(playback.shown(), (1, 1));
        assert_eq!(history.begin_next().unwrap().id, id);
        assert!(playback.begin(id));
        assert_eq!(playback.current().unwrap().group.text, "R y");
        assert!(history.settle(id).is_some());
        assert!(playback.finish(id));
        assert_eq!(playback.shown(), (3, 0));
        settle(&mut playback, &mut history, Forward);
        assert_eq!(playback.shown(), (3, 1));
        assert_eq!(playback.current().unwrap().turn, None);
        assert!(playback.is_finished());
        settle(&mut playback, &mut history, Back);
        let id = playback.schedule(&mut history, Back).unwrap();
        assert_eq!(playback.shown(), (1, 1));
        assert_eq!(history.begin_next().unwrap().turn, "y'".parse().unwrap());
        assert!(playback.begin(id));
        assert!(playback.reversing());
        assert_eq!(playback.current().unwrap().group.text, "R y");
        assert!(history.settle(id).is_some());
        assert!(playback.finish(id));
        assert_eq!(playback.shown(), (1, 1));
        assert!(!playback.reversing());
    }

    #[test]
    fn two_group_solution_exposes_the_turn_that_was_sent_to_history() {
        let start = Cube::from_sequence(&parse_sequence("D").unwrap());
        let steps = cube::method::plan(&start, &cube::Cancellation::default()).unwrap();
        let [first, last] = &steps[..] else { panic!("expected two instructional steps") };
        assert_eq!(first.turns, parse_sequence("z2").unwrap());
        assert_eq!(last.turns, parse_sequence("U'").unwrap());
        let mut playback = plan(&["z2", "U'"]);
        let mut history = History::default();
        for (dir, group) in [(Forward, 0), (Forward, 1), (Back, 1), (Back, 0)] {
            let id = playback.schedule(&mut history, dir).unwrap();
            let turn = history.begin_next().unwrap().turn;
            assert!(playback.begin(id));
            let current = playback.current().unwrap();
            assert_eq!(current.group_index, group);
            assert_eq!(current.turn, Some(turn));
            assert!(history.settle(id).is_some());
            assert!(playback.finish(id));
        }
    }

    #[test]
    fn identical_turns_across_a_reset_do_not_share_acknowledgements() {
        let mut history = History::default();
        let mut playback = plan(&["R"]);
        let old = playback.schedule(&mut history, Forward).unwrap();
        assert!(playback.begin(history.begin_next().unwrap().id));
        history.reset();
        playback = plan(&["R"]);
        let id = playback.schedule(&mut history, Forward).unwrap();
        assert!(!playback.begin(old));
        assert!(playback.begin(history.begin_next().unwrap().id));
        assert!(!playback.finish(old));
        assert_eq!(playback.turns_done(), 0);
        assert!(history.settle(id).is_some());
        assert!(playback.finish(id));
        assert!(playback.is_finished());
    }

    #[test]
    fn reorienting_a_paused_plan_also_renames_reverse_moves() {
        let mut history = History::default();
        let mut playback = plan(&["R", "F"]);
        settle(&mut playback, &mut history, Forward);
        let by = Rot::quarter_turns(Axis::Y, 1);
        playback.rename(&by);
        playback.schedule(&mut history, Back).unwrap();
        let old: Turn = "R".parse().unwrap();
        assert_eq!(history.begin_next().unwrap().turn, old.rotated(&by).inverse());
    }
}
