//! A list of turns the computer plays, which the user can pause and step through.

use crate::puzzle::{By, Puzzle, TurnFinished};
use bevy::prelude::*;
use cube::{Cube, Rot, Turn, Vec3i, method, move_count};

/// Turns that belong together, with an explanation if there is one.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub heading: String,
    pub text: String,
    pub focus: Vec<Vec3i>,
    pub turns: Vec<Turn>,
}

#[derive(Resource, Default)]
pub struct Playback {
    pub groups: Vec<Group>,
    /// Next turn to play: index of the group and of the turn in it.
    group: usize,
    turn: usize,
    pub playing: bool,
    /// Turns handed to the puzzle that have not finished yet.
    in_flight: usize,
}

impl Playback {
    pub fn load(&mut self, groups: Vec<Group>, playing: bool) {
        *self = Playback { groups, playing, ..default() };
        self.skip_empty();
    }

    pub fn load_turns(&mut self, turns: Vec<Turn>, playing: bool) {
        self.load(vec![Group { turns, ..default() }], playing);
    }

    pub fn load_plan(&mut self, steps: Vec<method::Step>, playing: bool) {
        let groups = steps
            .into_iter()
            .map(|step| Group {
                heading: format!("{}. {}", step.stage.number(), step.stage.title()),
                text: step.text,
                focus: step.focus,
                turns: step.turns,
            })
            .collect();
        self.load(groups, playing);
    }

    pub fn clear(&mut self) {
        *self = default();
    }

    pub fn is_loaded(&self) -> bool {
        !self.groups.is_empty()
    }

    pub fn is_finished(&self) -> bool {
        self.group >= self.groups.len() && self.in_flight == 0
    }

    pub fn can_step_back(&self) -> bool {
        self.group > 0 || self.turn > 0
    }

    /// The group being played, or the last one once everything has been.
    pub fn current(&self) -> Option<(usize, &Group)> {
        let index = self.shown().0;
        self.groups.get(index).map(|g| (index, g))
    }

    /// Position to show: group, and how many of its turns are done.
    pub fn shown(&self) -> (usize, usize) {
        match self.groups.last() {
            Some(last) if self.group >= self.groups.len() => {
                (self.groups.len() - 1, last.turns.len())
            }
            _ => (self.group, self.turn),
        }
    }

    /// Check a newly loaded solution before it can move the displayed cube.
    pub fn solves(&self, cube: &Cube) -> bool {
        let mut result = cube.clone();
        for &turn in self.all_turns() {
            result.apply(turn);
        }
        result.is_solved()
    }

    pub fn turns_total(&self) -> usize {
        move_count(self.all_turns())
    }

    pub fn turns_done(&self) -> usize {
        let before = self.groups.iter().take(self.group).flat_map(|g| &g.turns);
        let here = self.groups.get(self.group).into_iter().flat_map(|g| &g.turns[..self.turn]);
        move_count(before.chain(here))
    }

    fn all_turns(&self) -> impl Iterator<Item = &Turn> {
        self.groups.iter().flat_map(|g| &g.turns)
    }

    fn skip_empty(&mut self) {
        while self.groups.get(self.group).is_some_and(|g| self.turn >= g.turns.len()) {
            self.group += 1;
            self.turn = 0;
        }
    }

    pub fn step_forward(&mut self, puzzle: &mut Puzzle) {
        let Some(group) = self.groups.get(self.group) else { return };
        puzzle.push(group.turns[self.turn], By::Computer);
        self.in_flight += 1;
        self.turn += 1;
        self.skip_empty();
    }

    pub fn step_back(&mut self, puzzle: &mut Puzzle) {
        if self.turn == 0 {
            // Groups that hold no turns have nothing to take back.
            let Some(previous) =
                self.groups[..self.group].iter().rposition(|g| !g.turns.is_empty())
            else {
                return;
            };
            self.group = previous;
            self.turn = self.groups[previous].turns.len();
        }
        self.turn -= 1;
        puzzle.push(self.groups[self.group].turns[self.turn].inverse(), By::Computer);
        self.in_flight += 1;
    }

    /// Renames the turns after the cube has been picked up differently.
    pub fn rename(&mut self, by: &Rot) {
        for turn in self.groups.iter_mut().flat_map(|g| &mut g.turns) {
            *turn = turn.rotated(by);
        }
    }
}

pub fn count_finished(mut finished: MessageReader<TurnFinished>, mut playback: ResMut<Playback>) {
    for TurnFinished { by, .. } in finished.read() {
        if !playback.is_loaded() {
            continue;
        }
        match by {
            By::Computer => playback.in_flight = playback.in_flight.saturating_sub(1),
            // The user went a different way, so the rest no longer fits.
            By::Player | By::Undo => playback.clear(),
            By::Setup => {}
        }
    }
}

pub fn play(mut playback: ResMut<Playback>, mut puzzle: ResMut<Puzzle>) {
    if playback.playing && playback.in_flight == 0 && puzzle.is_idle() {
        if playback.group < playback.groups.len() {
            playback.step_forward(&mut puzzle);
        } else {
            playback.playing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::parse_sequence;

    #[test]
    fn demo_moves_follow_the_same_metric_in_both_directions() {
        let mut playback = Playback::default();
        let mut puzzle = Puzzle::default();
        playback.load_turns(parse_sequence("R2 x M' Fw y2").unwrap(), false);
        assert_eq!(playback.turns_total(), 3);
        for n in [1, 1, 2, 3, 3] {
            playback.step_forward(&mut puzzle);
            assert_eq!(playback.turns_done(), n);
        }
        for n in [3, 2, 1, 1, 0] {
            playback.step_back(&mut puzzle);
            assert_eq!(playback.turns_done(), n);
        }
    }

    #[test]
    fn stepping_forward_and_back_crosses_groups() {
        let group = |s: &str| Group { turns: parse_sequence(s).unwrap(), ..default() };
        let mut playback = Playback::default();
        let mut puzzle = Puzzle::default();
        playback.load(vec![group(""), group("R y"), group(""), group("U")], false);
        assert_eq!((playback.shown(), playback.turns_total()), ((1, 0), 2));
        assert!(!playback.is_finished());
        for _ in 0..5 {
            playback.step_forward(&mut puzzle);
        }
        assert_eq!((playback.shown(), playback.turns_done()), ((3, 1), 2));
        playback.in_flight = 0;
        assert!(playback.is_finished());
        playback.step_back(&mut puzzle);
        assert_eq!(playback.shown(), (3, 0));
        playback.step_back(&mut puzzle);
        assert_eq!((playback.shown(), playback.turns_done()), ((1, 1), 1));
        playback.step_back(&mut puzzle);
        playback.step_back(&mut puzzle);
        assert_eq!(playback.turns_done(), 0);
    }
}
