//! Coaching transitions. The caller supplies settled turns, camera travel
//! and the actual board, then executes returned rotations at rest.
use crate::{Achievement, ChapterId, Coaching, Progress, Unit, lessons::Goal};
use cube::method::{self, Stage, Step};
use cube::{Cube, Turn, Vec3i, parse_sequence};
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
    Lesson { chapter: ChapterId, task: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finished {
    Stage(Stage),
    Cube,
    Chapter(ChapterId),
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum StepState {
    #[default]
    Waiting,
    Showing,
    Next,
    Replan,
}

/// One live goal or a completed card. The session owns the enclosing phase.
#[derive(Default)]
pub struct Coach {
    mode: Option<Mode>,
    finished: Option<Finished>,
    stage: Option<Stage>,
    text: String,
    /// Said once, above the next step.
    praise: Option<String>,
    focus: Vec<Vec3i>,
    /// What the user has to do, without whole-cube rotations.
    turns: Vec<Turn>,
    done: usize,
    /// What is left of a half turn made in two parts.
    partial: Option<Turn>,
    /// Turns that undo mistakes, the next one last.
    take_back: Vec<Turn>,
    state: StepState,
    /// The steps after this one. Kept instead of worked out afresh each time,
    /// so that the user sees one consistent way to the end.
    plan: VecDeque<Step>,
    /// Whole-cube rotations the coach has asked for that are still to come.
    rotations: usize,
    looked_from: f32,
    assisted: bool,
    helped_stages: [bool; Stage::ALL.len()],
}

/// What a turn meant for the current step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Progress,
    StepDone,
    Mistake,
}

impl Coach {
    pub fn finished(&self) -> Option<Finished> {
        self.finished
    }
    pub fn stage(&self) -> Option<Stage> {
        self.stage
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn praise(&self) -> Option<&str> {
        self.praise.as_deref()
    }
    pub fn focus(&self) -> &[Vec3i] {
        &self.focus
    }
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }
    pub fn done(&self) -> usize {
        self.done
    }
    pub fn showing(&self) -> bool {
        self.state == StepState::Showing
    }

    pub fn is_active(&self) -> bool {
        self.coaching() != Coaching::Off
    }

    /// Also retained for the final summary after controls have been released.
    pub fn mode(&self) -> Option<Mode> {
        self.mode
    }

    /// Active in a way that leaves no room for solving against the clock.
    pub fn is_guiding(&self) -> bool {
        self.coaching() == Coaching::Guided
    }

    pub fn stop(&mut self) {
        *self = Coach::default();
    }

    pub fn start_hint(&mut self) {
        *self = Coach { mode: Some(Mode::Hint), state: StepState::Next, ..Default::default() };
    }

    pub fn start_solve(&mut self, until: Option<Stage>) {
        *self = Coach {
            mode: Some(Mode::Solve { until }),
            state: StepState::Next,
            ..Default::default()
        };
    }

    /// Called only for introductory chapters accepted by Session::dispatch.
    pub fn start_lesson(&mut self, chapter: ChapterId, progress: &Progress) -> Cube {
        let Some(lesson) = chapter.lesson() else {
            self.stop();
            return Cube::solved();
        };
        let mut cube = Cube::solved();
        let mut task = 0;
        let mut assisted = false;
        if let Achievement::Task { step, assisted: used } = progress.status(Unit::Chapter(chapter))
            && let Some(index) = lesson.tasks.iter().position(|t| t.id == step)
        {
            for earlier in &lesson.tasks[..index] {
                if let Goal::Turns(sequence) = earlier.goal {
                    cube.apply_all(&parse_sequence(sequence).expect("checked lesson"));
                }
            }
            task = index;
            assisted = used;
        }
        *self = Self {
            mode: Some(Mode::Lesson { chapter, task }),
            state: StepState::Next,
            assisted,
            ..Self::default()
        };
        cube
    }

    pub fn pending(&self) -> bool {
        matches!(self.state, StepState::Next | StepState::Replan)
    }

    pub fn show_step(&mut self) {
        if self.can_show() {
            self.state = StepState::Showing;
            self.assisted = true;
            if let Some(stage) = self.stage {
                self.helped_stages[stage.number() - 1] = true;
            }
        }
    }

    pub fn demonstration(&self) -> Option<Turn> {
        if self.showing() { self.expected() } else { None }
    }

    pub fn coaching(&self) -> Coaching {
        match self.mode {
            None => Coaching::Off,
            _ if self.finished.is_some() => Coaching::Off,
            Some(Mode::Hint) => Coaching::Hint,
            _ => Coaching::Guided,
        }
    }

    pub fn replan(&mut self) {
        if self.can_replan() {
            self.plan.clear();
            self.take_back.clear();
            self.partial = None;
            self.state = StepState::Replan;
        }
    }
    /// The turn to undo a mistake with, if there is one to undo.
    pub fn undo_first(&self) -> Option<Turn> {
        self.take_back.last().copied()
    }

    /// The next turn the user should make.
    pub fn expected(&self) -> Option<Turn> {
        if self.pending() || self.finished.is_some() {
            return None;
        }
        self.undo_first().or(self.partial).or_else(|| self.turns.get(self.done).copied())
    }

    pub fn blocks_turns(&self) -> bool {
        self.state != StepState::Waiting || self.rotations > 0
    }

    pub fn can_show(&self) -> bool {
        !self.blocks_turns() && self.finished.is_none() && self.expected().is_some()
    }

    pub fn can_replan(&self) -> bool {
        !self.blocks_turns()
            && self.done < self.turns.len()
            && self.undo_first().is_some()
            && !matches!(self.mode, None | Some(Mode::Lesson { .. }))
            && self.stage != Some(Stage::TwistCorners)
    }

    fn load(&mut self, text: String, focus: Vec<Vec3i>, mut turns: Vec<Turn>) -> Vec<Turn> {
        let rotations = turns.iter().take_while(|t| t.is_whole_cube()).count();
        self.rotations = rotations;
        self.turns = turns.split_off(rotations);
        self.text = text;
        self.focus = focus;
        self.done = 0;
        self.partial = None;
        self.take_back.clear();
        turns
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
    fn goal(&self) -> Option<Goal> {
        let Mode::Lesson { chapter, task } = self.mode? else { return None };
        Some(chapter.lesson()?.tasks.get(task)?.goal)
    }

    fn next_step(&mut self) -> Option<Cue> {
        self.state = StepState::Next;
        if let Some(Mode::Lesson { task, .. }) = &mut self.mode {
            *task += 1;
            self.praise = Some("Well done.".into());
            return Some(Cue::Step);
        }
        None
    }

    pub fn look(&mut self, travelled: f32) -> Option<Cue> {
        if !self.pending()
            && self.finished.is_none()
            && matches!(self.goal(), Some(Goal::LookAround))
            && travelled - self.looked_from > 1.6
        {
            return self.next_step();
        }
        None
    }

    /// Consume each settled turn exactly once, in motion order. A turn
    /// already queued at a boundary must never index the next task.
    pub fn observe(&mut self, turn: Turn, computer: bool) -> Option<Cue> {
        self.mode?;
        if self.finished.is_some() {
            return None;
        }
        if turn.is_whole_cube() {
            if computer {
                self.rotations = self.rotations.saturating_sub(1);
            } else {
                let by = turn.rotation();
                let later = self.plan.iter_mut().flat_map(|step| &mut step.turns);
                let waiting = self.turns.iter_mut().chain(&mut self.take_back);
                waiting.chain(&mut self.partial).chain(later).for_each(|t| *t = t.rotated(&by));
            }
            return None;
        }
        if self.pending() {
            // Moving a layer invalidates any remaining method plan. Return
            // to the boundary before crediting the stage or the next task.
            if !self.turns.is_empty()
                && self.done == self.turns.len()
                && self.state != StepState::Replan
            {
                self.take_back.push(turn.inverse());
                return Some(Cue::Wrong);
            }
            return None;
        }
        if matches!(self.goal(), Some(Goal::AnyTurn)) {
            return self.next_step();
        }
        self.praise = None;
        match self.judge(turn) {
            Verdict::Progress => {
                if self.done == self.turns.len() && self.take_back.is_empty() {
                    self.state = StepState::Next;
                }
                None
            }
            Verdict::StepDone => self.next_step(),
            Verdict::Mistake => {
                if self.take_back.len() > MAX_TAKE_BACK && self.can_replan() {
                    self.replan();
                    self.praise = Some("Here is a new way on from this position.".into());
                }
                Some(Cue::Wrong)
            }
        }
    }

    fn finish(&mut self, finished: Finished) {
        self.finished = Some(finished);
        self.turns.clear();
        self.focus.clear();
        self.praise = None;
        self.state = StepState::Waiting;
    }

    fn achievement(&self) -> Achievement {
        if self.assisted { Achievement::Assisted } else { Achievement::Independent }
    }

    /// Call once motion has drained. Commit the old step before selecting
    /// a new one. The adapter saves only if the progress snapshot changes.
    pub fn prepare(
        &mut self,
        cube: &Cube,
        travelled: f32,
        progress: &mut Progress,
    ) -> Result<Update, cube::SolveError> {
        let mut update = Update::default();
        if !self.pending() {
            return Ok(update);
        }
        let replanning = std::mem::take(&mut self.state) == StepState::Replan;
        if !self.take_back.is_empty() {
            return Ok(update);
        }
        match self.mode {
            None => (),
            Some(Mode::Lesson { chapter, task }) => {
                let tasks = chapter.lesson().expect("scripted chapter").tasks;
                let unit = Unit::Chapter(chapter);
                let Some(task) = tasks.get(task) else {
                    progress.record(unit, self.achievement());
                    self.finish(Finished::Chapter(chapter));
                    return Ok(update);
                };
                let turns = match task.goal {
                    Goal::Turns(sequence) => {
                        let frame = cube.orientation();
                        parse_sequence(sequence)
                            .expect("checked lesson")
                            .into_iter()
                            .map(|turn| turn.rotated(&frame))
                            .collect()
                    }
                    Goal::LookAround | Goal::AnyTurn => Vec::new(),
                };
                progress.record(unit, Achievement::Task { step: task.id, assisted: self.assisted });
                self.looked_from = travelled;
                update.rotations = self.load(task.text.into(), Vec::new(), turns);
            }
            Some(Mode::Hint) if !replanning && !self.text.is_empty() => self.stop(),
            Some(mode) => {
                if self.plan.is_empty() && (self.stage.is_none() || replanning) {
                    self.plan = guided_plan(cube)?.into();
                }
                let step = self.plan.pop_front();
                if let (Some(before), Mode::Solve { until }) = (self.stage, mode)
                    && step.as_ref().is_none_or(|step| step.stage > before)
                {
                    if step.is_none() && !cube.is_solved() {
                        return Err(cube::SolveError::InvalidPlan);
                    }
                    // A repair may put several stages right at once. Practice
                    // ends at its requested target, even when the plan skips it.
                    match until {
                        Some(target) if step.as_ref().is_none_or(|s| s.stage > target) => {
                            progress.record(Unit::Practice(target), self.achievement());
                            self.finish(Finished::Stage(target));
                            update.cue = Some(Cue::Step);
                            return Ok(update);
                        }
                        None => {
                            progress.record(
                                Unit::Chapter(ChapterId::for_stage(before)),
                                self.achievement(),
                            );
                            if step.is_none() {
                                self.finish(Finished::Cube);
                                update.cue = Some(Cue::Solved);
                                return Ok(update);
                            }
                        }
                        Some(_) => (),
                    }
                    update.cue = Some(Cue::Step);
                    self.praise = Some(format!("Stage {} is done.", before.number()));
                }
                let Some(step) = step else {
                    self.stop();
                    return Ok(update);
                };
                if let Mode::Solve { until } = mode {
                    let unit = match until {
                        Some(stage) => Unit::Practice(stage),
                        None => {
                            self.assisted = self.helped_stages[step.stage.number() - 1];
                            Unit::Chapter(ChapterId::for_stage(step.stage))
                        }
                    };
                    progress.record(unit, Achievement::Started);
                }
                self.stage = Some(step.stage);
                update.rotations = self.load(step.text, step.focus, step.turns);
            }
        }
        Ok(update)
    }
}

#[derive(Default)]
pub struct Update {
    pub rotations: Vec<Turn>,
    pub cue: Option<Cue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Wrong,
    Step,
    Solved,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn coach(turns: &str) -> Coach {
        Coach {
            mode: Some(Mode::Solve { until: None }),
            turns: parse_sequence(turns).unwrap(),
            ..Default::default()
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
                        cube::Axis::ALL[rng.usize(0..3)],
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
