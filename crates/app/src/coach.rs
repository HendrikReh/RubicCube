//! The coach: shows one step at a time, watches the turns the user makes and
//! reacts to them. Hints, tutorial lessons and guided solves all run through it.

use crate::game::{Game, Phase};
use crate::lessons::{self, Goal};
use crate::playback::Playback;
use crate::puzzle::{By, Puzzle, TurnFinished};
use crate::save::Save;
use crate::sound::Sound;
use crate::view::View;
use bevy::prelude::*;
use cube::method::{self, Stage, Step};
use cube::{Axis, Cube, Turn, Vec3i, parse_sequence};
use std::collections::VecDeque;

/// After this many wrong turns in a row a new plan is better than going back.
const MAX_TAKE_BACK: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One step of help during a normal solve.
    Hint,
    /// Step after step until the given stage is done, or the whole cube.
    Solve { until: Option<Stage> },
    /// A scripted lesson: chapter and task.
    Lesson { chapter: usize, task: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finished {
    Stage(Stage),
    Cube,
    Chapter(usize),
}

#[derive(Resource, Default)]
pub struct Coach {
    mode: Option<Mode>,
    pub finished: Option<Finished>,
    pub stage: Option<Stage>,
    pub text: String,
    /// Said once, above the next step.
    pub praise: Option<String>,
    pub focus: Vec<Vec3i>,
    /// What the user has to do, without whole-cube rotations.
    pub turns: Vec<Turn>,
    pub done: usize,
    /// What is left of a half turn made in two parts.
    partial: Option<Turn>,
    /// Turns that undo mistakes, the next one last.
    take_back: Vec<Turn>,
    /// The coach is making the turns of this step itself.
    pub showing: bool,
    needs_step: bool,
    /// The steps after this one. Kept instead of worked out afresh each time,
    /// so that the user sees one consistent way to the end.
    plan: VecDeque<Step>,
    /// Whole-cube rotations the coach has asked for that are still to come.
    rotations: usize,
    looked_from: f32,
}

/// What a turn meant for the current step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Progress,
    StepDone,
    Mistake,
}

impl Coach {
    pub fn is_active(&self) -> bool {
        self.mode.is_some()
    }

    pub fn mode(&self) -> Option<Mode> {
        self.mode
    }

    /// Active in a way that leaves no room for solving against the clock.
    pub fn is_guiding(&self) -> bool {
        matches!(self.mode, Some(Mode::Solve { .. } | Mode::Lesson { .. }))
    }

    pub fn stop(&mut self) {
        *self = Coach::default();
    }

    pub fn start_hint(&mut self) {
        *self = Coach { mode: Some(Mode::Hint), needs_step: true, ..default() };
    }

    pub fn start_solve(&mut self, until: Option<Stage>) {
        *self = Coach { mode: Some(Mode::Solve { until }), needs_step: true, ..default() };
    }

    pub fn start_lesson(&mut self, chapter: usize) {
        *self =
            Coach { mode: Some(Mode::Lesson { chapter, task: 0 }), needs_step: true, ..default() };
    }

    /// Makes a new plan from wherever the cube is now.
    pub fn replan(&mut self) {
        self.take_back.clear();
        self.plan.clear();
        self.partial = None;
        self.needs_step = true;
        self.showing = false;
    }

    /// The turn to undo a mistake with, if there is one to undo.
    pub fn undo_first(&self) -> Option<Turn> {
        self.take_back.last().copied()
    }

    /// The next turn the user should make.
    pub fn expected(&self) -> Option<Turn> {
        self.undo_first().or(self.partial).or_else(|| self.turns.get(self.done).copied())
    }

    /// Looking around and choosing any turn are left to the player.
    pub fn show_step(&mut self) {
        self.showing = !self.needs_step && self.finished.is_none() && self.expected().is_some();
    }

    /// Where to look from: the side on which the turns of this step happen.
    pub fn side(&self) -> Vec2 {
        let turns = |layers| {
            let on_side = |t: &&Turn| t.axis() == Axis::X && t.layers() == layers;
            self.turns.iter().filter(on_side).count()
        };
        let guided = matches!(self.mode, Some(Mode::Solve { .. } | Mode::Hint));
        if guided && turns(cube::Layers::Negative) > turns(cube::Layers::Positive) {
            View::LEFT
        } else {
            View::RIGHT
        }
    }

    fn load(&mut self, puzzle: &mut Puzzle, text: String, focus: Vec<Vec3i>, turns: Vec<Turn>) {
        let rotations = turns.iter().take_while(|t| t.is_whole_cube()).count();
        for &turn in &turns[..rotations] {
            puzzle.push(turn, By::Computer);
        }
        self.rotations = rotations;
        self.turns = turns[rotations..].to_vec();
        self.text = text;
        self.focus = focus;
        self.done = 0;
        self.partial = None;
        self.take_back.clear();
    }

    fn judge(&mut self, turn: Turn) -> Verdict {
        if let Some(back) = self.take_back.last_mut() {
            if !back.same_layers(turn) {
                self.take_back.push(turn.inverse());
                return Verdict::Mistake;
            }
            match back.remaining_after(turn) {
                Some(left) => *back = left,
                None => {
                    self.take_back.pop();
                }
            }
            return Verdict::Progress;
        }
        let Some(expected) = self.expected() else { return Verdict::Mistake };
        if !expected.same_layers(turn) {
            self.take_back.push(turn.inverse());
            return Verdict::Mistake;
        }
        match expected.remaining_after(turn) {
            None => {
                self.partial = None;
                self.done += 1;
                if self.done == self.turns.len() { Verdict::StepDone } else { Verdict::Progress }
            }
            // The first half was taken back, so the whole turn is due again.
            Some(left) if self.partial.is_some() && left == self.turns[self.done] => {
                self.partial = None;
                Verdict::Progress
            }
            // A half turn can be made one quarter at a time, either way round.
            Some(left) if expected.quarters() == 2 => {
                self.partial = Some(left);
                Verdict::Progress
            }
            Some(_) => {
                self.take_back.push(turn.inverse());
                Verdict::Mistake
            }
        }
    }
}

/// Compares finished turns with what was expected.
pub fn watch(
    mut finished: MessageReader<TurnFinished>,
    mut coach: ResMut<Coach>,
    view: Res<View>,
    mut sounds: MessageWriter<Sound>,
) {
    let Some(mode) = coach.mode else {
        finished.clear();
        return;
    };
    for TurnFinished { turn, by } in finished.read() {
        if *by == By::Setup || coach.finished.is_some() {
            continue;
        }
        if turn.is_whole_cube() {
            if *by == By::Computer {
                coach.rotations = coach.rotations.saturating_sub(1);
            } else {
                // The cube is held differently now, so the turns have new names.
                let coach = &mut *coach;
                let by = turn.rotation();
                let later = coach.plan.iter_mut().flat_map(|step| &mut step.turns);
                let waiting = coach.turns.iter_mut().chain(&mut coach.take_back);
                waiting.chain(&mut coach.partial).chain(later).for_each(|t| *t = t.rotated(&by));
            }
            continue;
        }
        // A previous turn may have finished the last task. Planning waits
        // for the whole queue to settle before it can finish the chapter.
        if coach.needs_step {
            continue;
        }
        if let Mode::Lesson { chapter, task } = mode
            && matches!(lessons::CHAPTERS[chapter].tasks[task].goal, Goal::AnyTurn)
        {
            next_step(&mut coach, &mut sounds);
            continue;
        }
        coach.praise = None;
        match coach.judge(*turn) {
            Verdict::Progress => {}
            Verdict::StepDone => next_step(&mut coach, &mut sounds),
            Verdict::Mistake => {
                sounds.write(Sound::Wrong);
                // Lessons have a fixed goal, and in the last stage a new plan
                // would mean starting the cube over.
                let may_replan = !matches!(mode, Mode::Lesson { .. })
                    && coach.stage != Some(Stage::TwistCorners);
                if may_replan && coach.take_back.len() > MAX_TAKE_BACK {
                    coach.replan();
                    coach.praise = Some("Here is a new way on from this position.".into());
                }
            }
        }
    }

    if let Mode::Lesson { chapter, task } = mode
        && !coach.needs_step
        && coach.finished.is_none()
        && matches!(lessons::CHAPTERS[chapter].tasks[task].goal, Goal::LookAround)
        && view.travelled - coach.looked_from > 1.6
    {
        next_step(&mut coach, &mut sounds);
    }
}

fn next_step(coach: &mut Coach, sounds: &mut MessageWriter<Sound>) {
    coach.showing = false;
    coach.needs_step = true;
    if let Some(Mode::Lesson { task, .. }) = &mut coach.mode {
        *task += 1;
        sounds.write(Sound::Step);
        coach.praise = Some("Well done.".into());
    }
}

/// Works out what comes next once the cube is at rest.
pub fn plan_step(
    mut coach: ResMut<Coach>,
    mut puzzle: ResMut<Puzzle>,
    mut save: ResMut<Save>,
    game: Res<Game>,
    view: Res<View>,
    mut sounds: MessageWriter<Sound>,
) {
    if !coach.needs_step || !puzzle.is_idle() || matches!(game.phase(), Phase::Mixing { .. }) {
        return;
    }
    let Some(mode) = coach.mode else { return };
    let coach = &mut *coach;
    coach.needs_step = false;

    match mode {
        Mode::Lesson { chapter, task } => {
            let tasks = lessons::CHAPTERS[chapter].tasks;
            let Some(task) = tasks.get(task) else {
                finish_chapter(chapter, coach, &mut save);
                return;
            };
            let turns = match task.goal {
                Goal::Turns(sequence) => parse_sequence(sequence).expect("lessons are valid"),
                Goal::LookAround | Goal::AnyTurn => Vec::new(),
            };
            coach.looked_from = view.travelled;
            coach.load(&mut puzzle, task.text.into(), Vec::new(), turns);
        }
        Mode::Hint if !coach.text.is_empty() => coach.stop(),
        Mode::Hint | Mode::Solve { .. } => {
            if coach.plan.is_empty() {
                match guided_plan(&puzzle.cube) {
                    Ok(steps) => coach.plan = steps.into(),
                    Err(error) => {
                        warn!("Could not plan this step: {error}");
                        coach.stop();
                        return;
                    }
                }
            }
            let step = coach.plan.pop_front();
            if let (Some(before), Mode::Solve { until }) = (coach.stage, mode)
                && step.as_ref().is_none_or(|step| step.stage > before)
            {
                let chapter = lessons::chapter_of(before);
                if save.chapters < chapter + 1 {
                    save.chapters = chapter + 1;
                    save.store();
                }
                if until == Some(before) || step.is_none() {
                    coach.finished = Some(match until {
                        Some(stage) => Finished::Stage(stage),
                        None => Finished::Cube,
                    });
                    sounds.write(if until.is_none() { Sound::Solved } else { Sound::Step });
                    coach.turns.clear();
                    coach.focus.clear();
                    coach.praise = None;
                    return;
                }
                sounds.write(Sound::Step);
                coach.praise = Some(format!("Stage {} is done.", before.number()));
            }
            let Some(step) = step else {
                coach.stop();
                return;
            };
            coach.stage = Some(step.stage);
            coach.load(&mut puzzle, step.text, step.focus, step.turns);
        }
    }
}

fn finish_chapter(chapter: usize, coach: &mut Coach, save: &mut Save) {
    coach.finished = Some(Finished::Chapter(chapter));
    coach.turns.clear();
    if save.chapters < chapter + 1 {
        save.chapters = chapter + 1;
        save.store();
    }
}

/// The plan with every step asking for actual turns. Steps that only pick the
/// cube up differently are joined with the one that follows.
fn guided_plan(cube: &Cube) -> Result<Vec<Step>, cube::SolveError> {
    let mut plan: Vec<Step> = Vec::new();
    for step in method::plan(cube, &cube::Cancellation::default())? {
        match plan.last_mut() {
            Some(last) if last.turns.iter().all(|t| t.is_whole_cube()) => {
                *last = Step {
                    stage: step.stage,
                    text: format!("{} {}", last.text, step.text),
                    focus: step.focus,
                    turns: [&last.turns[..], &step.turns].concat(),
                };
            }
            _ => plan.push(step),
        }
    }
    Ok(plan)
}

/// Makes the turns of the step while the coach is showing it.
pub fn show(coach: Res<Coach>, mut puzzle: ResMut<Puzzle>) {
    if coach.showing
        && !coach.needs_step
        && coach.finished.is_none()
        && puzzle.is_idle()
        && let Some(turn) = coach.expected()
    {
        puzzle.push(turn, By::Computer);
    }
}

/// The user must not turn while the computer does.
pub fn lock(
    coach: Res<Coach>,
    playback: Res<Playback>,
    puzzle: Res<Puzzle>,
    mut game: ResMut<Game>,
) {
    let locked = coach.showing || coach.rotations > 0 || playback.playing || {
        // A step of a paused playback is still under way.
        playback.is_loaded() && !puzzle.is_idle()
    };
    if matches!(game.phase(), Phase::Tutorial(_))
        && (!coach.is_guiding() || coach.finished.is_some())
    {
        game.abandon();
    }
    if game.locked != locked {
        game.locked = locked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coach(turns: &str) -> Coach {
        Coach {
            mode: Some(Mode::Solve { until: None }),
            turns: parse_sequence(turns).unwrap(),
            ..default()
        }
    }

    fn turn(s: &str) -> Turn {
        s.parse().unwrap()
    }

    #[test]
    fn follows_the_expected_turns() {
        let mut c = coach("R U2 F'");
        assert_eq!(c.judge(turn("R")), Verdict::Progress);
        assert_eq!(c.judge(turn("U'")), Verdict::Progress, "half a half turn");
        assert_eq!(c.expected(), Some(turn("U'")));
        assert_eq!(c.judge(turn("U'")), Verdict::Progress);
        assert_eq!(c.judge(turn("F'")), Verdict::StepDone);
    }

    #[test]
    fn half_a_half_turn_can_be_taken_back() {
        let mut c = coach("U2 R");
        c.judge(turn("U"));
        assert_eq!(c.judge(turn("U'")), Verdict::Progress);
        assert_eq!(c.expected(), Some(turn("U2")));
        assert_eq!(c.judge(turn("U2")), Verdict::Progress);
        assert_eq!(c.expected(), Some(turn("R")));
    }

    #[test]
    fn mistakes_are_taken_back_in_reverse_order() {
        let mut c = coach("R U");
        assert_eq!(c.judge(turn("R'")), Verdict::Mistake);
        assert_eq!(c.expected(), Some(turn("R")));
        assert_eq!(c.judge(turn("F2")), Verdict::Mistake);
        assert_eq!(c.expected(), Some(turn("F2")));
        assert_eq!(c.judge(turn("F")), Verdict::Progress);
        assert_eq!(c.judge(turn("F")), Verdict::Progress);
        assert_eq!(c.judge(turn("R")), Verdict::Progress);
        assert_eq!(c.undo_first(), None);
        assert_eq!(c.expected(), Some(turn("R")), "the step goes on where it was");
    }

    #[test]
    fn every_guided_step_asks_for_turns() {
        let mut rng = fastrand::Rng::with_seed(9);
        for _ in 0..100 {
            let turns: Vec<Turn> = (0..30)
                .map(|_| {
                    Turn::new(
                        Axis::ALL[rng.usize(0..3)],
                        [cube::Layers::Negative, cube::Layers::Positive][rng.usize(0..2)],
                        1,
                    )
                    .unwrap()
                })
                .collect();
            let mut cube = Cube::from_sequence(&turns);
            for step in guided_plan(&cube).unwrap() {
                assert!(step.turns.iter().any(|t| !t.is_whole_cube()));
                let rotations = step.turns.iter().take_while(|t| t.is_whole_cube()).count();
                assert!(step.turns[rotations..].iter().all(|t| !t.is_whole_cube()));
                cube.apply_all(&step.turns);
            }
            assert!(cube.is_solved());
        }
    }
}
