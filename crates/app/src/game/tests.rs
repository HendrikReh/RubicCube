//! Test the same frame plugins as the windowed app, one controlled frame at a time.

mod computer;
mod frame;
mod input;
mod keeping;
mod layout;
mod lifecycle;
mod my_cube;
mod playback;
mod setup;
mod solving;
mod timing;
mod transitions;
mod tutorial;
mod undo;

use super::*;
use crate::actions::Action;
use crate::{scene, ui};
use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings, SingleThreadedExecutor};
use cube::parse_sequence;

struct Session(App);

impl Session {
    fn new() -> Self {
        AsyncComputeTaskPool::get_or_init(Default::default);
        // For the layout, which would find it only after some other test.
        bevy::tasks::ComputeTaskPool::get_or_init(Default::default);
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .init_resource::<Clipboard>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<bevy::input::keyboard::KeyboardInput>()
            .add_message::<bevy::window::WindowFocused>()
            .init_resource::<ui::Facts>()
            .insert_resource(Save::default())
            .add_plugins(crate::frame::FramePlugin);
        app.world_mut().spawn((Camera::default(), scene::MainCamera));
        app.edit_schedule(Update, |schedule| {
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..default()
            });
            schedule.set_executor(SingleThreadedExecutor::new());
        });
        // The other executor would run background jobs whenever it waits.
        app.edit_schedule(Startup, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
        app.edit_schedule(PostStartup, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });
        Self(app)
    }

    fn get<R: Resource>(&self) -> &R {
        self.0.world().resource::<R>()
    }

    fn send(&mut self, action: Action) {
        self.0.world_mut().write_message(action);
    }

    fn frame(&mut self, millis: u64) {
        let dt = Duration::from_millis(millis);
        let world = self.0.world_mut();
        world.resource_mut::<Time>().advance_by(dt);
        world.resource_mut::<Time<Real>>().advance_by(dt);
        self.0.update();
    }

    fn act(&mut self, action: Action) {
        self.send(action);
        self.frame(16);
    }

    fn turns(&mut self, sequence: &str) {
        for turn in parse_sequence(sequence).unwrap() {
            self.send(Action::Turn(turn));
        }
    }

    fn run_jobs(&mut self) {
        AsyncComputeTaskPool::get().with_local_executor(|executor| while executor.try_tick() {});
    }

    fn settle(&mut self) {
        // A slow layer-by-layer solution can exceed 80 seconds.
        for _ in 0..15_000 {
            self.run_jobs();
            self.frame(16);
            if self.get::<Game>().settled(
                self.get::<Puzzle>(),
                self.get::<Jobs>(),
                self.get::<Coach>(),
            ) {
                return;
            }
        }
        panic!("session did not settle in {:?}", self.get::<Game>().phase());
    }
}

fn pattern(id: &str) -> Action {
    Action::Setup(Setup::Pattern(cube::patterns::by_id(id).unwrap()))
}

#[test]
fn setup_and_buffered_turns_follow_the_frame_clock() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    session.frame(16);
    assert_eq!(session.get::<Game>().phase(), Phase::Preparing);
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Ready);
    session.turns("D U'");
    session.frame(64);
    assert_eq!(session.get::<Game>().session.moves(), 1);
    session.settle();
    assert_eq!(session.get::<Game>().session.moves(), 2);
    session.turns("B F' L R' D U'");
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Save>().boards["six-spots"].human()[0].moves, 8);
}

#[test]
fn stop_cancels_a_pending_computer_solve() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    assert!(matches!(session.get::<Game>().phase(), Phase::Computing(_)));
    session.act(Action::Stop);
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert!(session.get::<Save>().boards.is_empty());
}
