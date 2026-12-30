//! Adapt solver plans to gameplay and deliver animation acknowledgements.

use crate::puzzle::{By, Puzzle, TurnBegan};
use bevy::prelude::*;
use cube::{Turn, method};
use gameplay::{Direction, Group};

#[derive(Resource, Default, Deref, DerefMut)]
pub struct Playback {
    #[deref]
    plan: gameplay::Playback,
}

impl Playback {
    fn load(&mut self, groups: Vec<Group>) {
        self.plan = gameplay::Playback::new(groups);
    }

    pub fn load_turns(&mut self, turns: Vec<Turn>) {
        self.load(vec![Group { turns, ..default() }]);
    }

    pub fn load_plan(&mut self, steps: Vec<method::Step>) {
        let groups = steps
            .into_iter()
            .map(|step| Group {
                heading: format!("{}. {}", step.stage.number(), step.stage.title()),
                text: step.text,
                focus: step.focus,
                turns: step.turns,
            })
            .collect();
        self.load(groups);
    }

    pub fn clear(&mut self) {
        *self = default();
    }

    pub fn step_forward(&mut self, puzzle: &mut Puzzle) {
        puzzle.schedule(&mut self.plan, Direction::Forward);
    }

    pub fn step_back(&mut self, puzzle: &mut Puzzle) {
        puzzle.schedule(&mut self.plan, Direction::Back);
    }
}

pub fn track_starts(mut began: MessageReader<TurnBegan>, mut playback: ResMut<Playback>) {
    for turn in began.read() {
        if turn.by == By::Computer && playback.is_loaded() {
            playback.begin(turn.id);
        }
    }
}

pub fn play(
    game: Res<crate::game::Game>,
    mut playback: ResMut<Playback>,
    mut puzzle: ResMut<Puzzle>,
) {
    if game.session.playing() && puzzle.is_idle() {
        playback.step_forward(&mut puzzle);
    }
}
