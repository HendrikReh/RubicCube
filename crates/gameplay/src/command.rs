//! Commands are independent of input devices. The caller applies each returned
//! event synchronously before taking the next snapshot, even within a frame.
use crate::{ChapterId, Method, Phase, Reason, Rejected, Session, Setup};
use cube::{Turn, parse_sequence};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demo {
    pub sequence: &'static str,
    pub yellow_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Turn(Turn),
    Undo,
    Setup(Setup),
    Lesson(ChapterId),
    Demo(Demo),
    Solve(Method),
    Hint,
    ShowStep,
    Replan,
    Reset,
    Stop,
    PlayPause,
    Forward,
    Back,
}

/// Facts owned by the motion, playback and teaching adapters. Never cached.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub locked: bool,
    pub solved: bool,
    pub idle: bool,
    pub undoable: bool,
    pub coaching: Coaching,
    pub can_show: bool,
    pub can_replan: bool,
    pub loaded: bool,
    pub finished: bool,
    pub can_reverse: bool,
    pub demo: Option<Demo>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coaching {
    #[default]
    Off,
    Hint,
    Guided,
}

/// Effects for the app. A rejected request has no event and no tap sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Queue(Turn),
    Undo,
    Prepare(Setup),
    Lesson(ChapterId),
    Demonstrate(Demo, Vec<Turn>),
    Compute,
    Hint,
    ShowStep,
    Replan,
    Reset,
    Stop { abandoned: bool },
    Paused,
    Resumed,
    StepForward,
    StepBack,
}

impl Session {
    fn accepts_coaching_action(&self, c: &Controls) -> bool {
        self.accepts_turns() && c.coaching != Coaching::Off && c.idle && !c.locked
    }

    pub fn can_show_step(&self, c: &Controls) -> bool {
        self.accepts_coaching_action(c) && c.can_show
    }

    pub fn can_replan(&self, c: &Controls) -> bool {
        self.accepts_coaching_action(c) && c.can_replan
    }

    pub fn can_undo(&self, c: &Controls) -> bool {
        self.accepts_turns() && !c.locked && c.undoable
    }

    pub fn can_hint(&self, c: &Controls) -> bool {
        self.accepts_turns() && !c.locked && !c.solved && c.coaching == Coaching::Off
    }

    pub fn can_solve(&self, c: &Controls) -> bool {
        self.accepts_turns()
            && !matches!(self.phase(), Phase::Tutorial(_))
            && !c.locked
            && !c.solved
            && c.coaching != Coaching::Guided
    }

    fn demonstrate(&mut self, demo: Demo) -> Result<Event, Rejected> {
        let turns = parse_sequence(demo.sequence).map_err(|_| Rejected)?;
        if turns.is_empty() {
            return Err(Rejected);
        }
        self.demo();
        Ok(Event::Demonstrate(demo, turns))
    }

    /// Reject before mutating. The session owns eligibility and phase changes,
    /// including pause, step and the distinction between Stop and Hide hint.
    pub fn dispatch(
        &mut self,
        command: Command,
        c: &Controls,
        now: Duration,
    ) -> Result<Event, Rejected> {
        Ok(match command {
            Command::Turn(turn) if self.accepts_turns() && !c.locked => Event::Queue(turn),
            Command::Undo if self.can_undo(c) => {
                self.deny(Reason::Undo);
                Event::Undo
            }
            Command::Setup(setup) => {
                self.prepare(setup);
                Event::Prepare(setup)
            }
            Command::Lesson(id) => {
                if let Some(stage) = id.stage() {
                    let setup = Setup::Practice { stage, only: false };
                    self.prepare(setup);
                    Event::Prepare(setup)
                } else {
                    self.lesson(id);
                    Event::Lesson(id)
                }
            }
            Command::Demo(demo) => return self.demonstrate(demo),
            Command::Solve(method) if self.can_solve(c) => {
                self.compute(method, now)?;
                Event::Compute
            }
            Command::Hint if self.can_hint(c) => {
                self.deny(Reason::Hint);
                Event::Hint
            }
            Command::ShowStep if self.can_show_step(c) => {
                self.deny(Reason::Demonstration);
                Event::ShowStep
            }
            Command::Replan if self.can_replan(c) => Event::Replan,
            Command::Reset => {
                self.reset();
                Event::Reset
            }
            Command::Stop => {
                let abandoned = c.coaching != Coaching::Hint && self.phase() != Phase::Idle;
                if abandoned {
                    self.stop();
                }
                Event::Stop { abandoned }
            }
            Command::PlayPause
                if c.loaded && c.finished && c.idle && self.phase() == Phase::Idle =>
            {
                return self.demonstrate(c.demo.ok_or(Rejected)?);
            }
            Command::PlayPause if c.loaded && !c.finished => {
                if self.playing() {
                    self.pause(now)?;
                    Event::Paused
                } else {
                    self.resume(now)?;
                    Event::Resumed
                }
            }
            Command::Forward | Command::Back if c.loaded && c.idle => {
                let forward = command == Command::Forward;
                if (forward && c.finished) || (!forward && !c.can_reverse) {
                    return Err(Rejected);
                }
                if self.phase() == Phase::Idle && c.demo.is_some() {
                    self.demo();
                }
                self.step(now)?;
                if forward { Event::StepForward } else { Event::StepBack }
            }
            _ => return Err(Rejected),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_commands_leave_a_live_attempt_untouched() {
        let mut session = Session::default();
        session.prepare(Setup::Random);
        let before = session.clone();
        let controls = Controls { idle: true, undoable: true, ..Controls::default() };
        for command in [
            Command::Turn("R".parse().unwrap()),
            Command::Solve(Method::Shortest),
            Command::Hint,
            Command::ShowStep,
            Command::Replan,
            Command::Undo,
            Command::PlayPause,
            Command::Forward,
            Command::Back,
            Command::Demo(Demo { sequence: "?", yellow_up: false }),
            Command::Demo(Demo { sequence: "", yellow_up: true }),
        ] {
            assert_eq!(session.dispatch(command, &controls, Duration::ZERO), Err(Rejected));
            assert_eq!(session, before);
        }
    }

    #[test]
    fn only_a_valid_demo_can_replace_a_live_session_and_replay_its_orientation() {
        let mut session = Session::default();
        let demo = Demo { sequence: "F R", yellow_up: true };
        let mut controls = Controls::default();
        let launch = session.dispatch(Command::Demo(demo), &controls, Duration::ZERO).unwrap();
        assert_eq!(launch, Event::Demonstrate(demo, parse_sequence("F R").unwrap()));
        session.stop();
        controls.loaded = true;
        controls.finished = true;
        controls.idle = true;
        controls.demo = Some(demo);
        assert_eq!(session.dispatch(Command::PlayPause, &controls, Duration::ZERO), Ok(launch));
    }
}
