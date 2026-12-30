//! Translate settled turns and view travel into coaching events. Gameplay
//! owns the goal, the plan, error recovery and the achievement decision.

use crate::frame::Frame;
use crate::game::{Game, Phase};
use crate::puzzle::{By, Puzzle, TurnFinished};
use crate::save::Save;
use crate::sound::Sound;
use crate::view::View;
use bevy::prelude::*;
use cube::{Axis, Turn};
use gameplay::coaching::Cue;
pub use gameplay::coaching::{Finished, Mode};

pub struct CoachPlugin;

impl Plugin for CoachPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Coach>()
            .add_systems(Update, show.in_set(Frame::Demonstration))
            .add_systems(Update, (watch, plan_step).chain().in_set(Frame::Coaching));
    }
}

#[derive(Resource, Default, Deref, DerefMut)]
pub struct Coach(gameplay::coaching::Coach);

impl Coach {
    /// Where to look from: the side on which the turns of this step happen.
    pub fn side(&self) -> Vec2 {
        let turns = |layers| {
            let on_side = |t: &&Turn| t.axis() == Axis::X && t.layers() == layers;
            self.turns().iter().filter(on_side).count()
        };
        let guided = matches!(self.mode(), Some(Mode::Solve { .. } | Mode::Hint));
        if guided && turns(cube::Layers::Negative) > turns(cube::Layers::Positive) {
            View::LEFT
        } else {
            View::RIGHT
        }
    }
}

fn play(cue: Option<Cue>, sounds: &mut MessageWriter<Sound>) {
    if let Some(cue) = cue {
        sounds.write(match cue {
            Cue::Wrong => Sound::Wrong,
            Cue::Step => Sound::Step,
            Cue::Solved => Sound::Solved,
        });
    }
}

pub fn watch(
    mut finished: MessageReader<TurnFinished>,
    mut coach: ResMut<Coach>,
    view: Res<View>,
    mut sounds: MessageWriter<Sound>,
) {
    if !coach.is_active() {
        finished.clear();
        return;
    }
    for TurnFinished { turn, by, .. } in finished.read() {
        if *by != By::Setup {
            play(coach.observe(*turn, *by == By::Computer), &mut sounds);
        }
    }
    if matches!(coach.mode(), Some(Mode::Lesson { .. })) && view.is_changed() {
        play(coach.look(view.travelled), &mut sounds);
    }
}

pub fn plan_step(
    mut coach: ResMut<Coach>,
    mut puzzle: ResMut<Puzzle>,
    mut save: ResMut<Save>,
    mut game: ResMut<Game>,
    view: Res<View>,
    mut sounds: MessageWriter<Sound>,
) {
    if !coach.pending() || !puzzle.is_idle() || matches!(game.phase(), Phase::Mixing { .. }) {
        return;
    }
    let mut progress = save.progress;
    match coach.prepare(&puzzle.cube, view.travelled, &mut progress) {
        Ok(update) => {
            for turn in update.rotations {
                puzzle.push(turn, By::Computer);
            }
            play(update.cue, &mut sounds);
            if save.progress != progress {
                save.progress = progress;
                save.store();
            }
        }
        Err(error) => {
            warn!("Could not plan this step: {error}");
            coach.stop();
        }
    }
    if matches!(game.phase(), Phase::Tutorial(_)) {
        game.session.sync_tutorial(&coach);
    }
}

pub fn show(coach: Res<Coach>, mut puzzle: ResMut<Puzzle>) {
    if puzzle.is_idle()
        && let Some(turn) = coach.demonstration()
    {
        puzzle.push(turn, By::Computer);
    }
}
