use super::*;
use crate::actions::Accepted;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::ui_widgets::Activate;
use gameplay::Command;

fn keyboard(world: &mut World) {
    world.write_message(KeyboardInput {
        key_code: KeyCode::KeyR,
        logical_key: Key::Character("r".into()),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

fn panel(world: &mut World) {
    world.init_resource::<InputFocus>();
    world.add_observer(ui::activate);
    let entity = world.spawn(Action::Turn("R".parse().unwrap())).id();
    world.trigger(Activate { entity });
}

fn pointer(world: &mut World) {
    let mut puzzle = world.resource_mut::<Puzzle>();
    assert!(puzzle.grab(cube::Axis::X, 4));
    puzzle.drag_to(-1.5);
    world.write_message(Action::Release { speed: 0.0, since: Duration::ZERO });
}

const INPUTS: &[fn(&mut World)] = &[
    keyboard,
    panel,
    pointer,
    #[cfg(feature = "script")]
    |world| crate::script::run_line(world, "turns 0 R"),
];

#[test]
fn all_inputs_deliver_one_identical_command_and_settlement() {
    let turn = "R".parse().unwrap();
    for input in INPUTS {
        let mut session = Session::new();
        input(session.0.world_mut());
        session.frame(200);
        let receipts = session.get::<Messages<Accepted>>();
        let mut cursor = receipts.get_cursor();
        assert_eq!(
            cursor.read(receipts).copied().collect::<Vec<_>>(),
            [Accepted(Command::Turn(turn))]
        );
        let finished = session.get::<Messages<TurnFinished>>();
        let mut cursor = finished.get_cursor();
        assert_eq!(
            cursor.read(finished).map(|t| (t.by, t.turn)).collect::<Vec<_>>(),
            [(By::Player, turn)]
        );
        assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&[turn]));
        assert_eq!(session.get::<Game>().session.moves(), 1);
        assert!(session.get::<Puzzle>().can_undo());
    }
}

#[test]
fn all_inputs_are_silent_while_preparing_even_if_a_drag_was_held() {
    for input in INPUTS {
        let mut session = Session::new();
        session.act(pattern("tetris"));
        let mut receipts = session.get::<Messages<Accepted>>().get_cursor_current();
        let mut sounds = session.get::<Messages<Sound>>().get_cursor_current();
        let before = session.get::<Game>().session.clone();
        input(session.0.world_mut());
        for action in [
            Action::Solve(Method::Shortest),
            Action::Undo,
            Action::Hint,
            Action::ShowStep,
            Action::Replan,
            Action::Back,
            Action::Forward,
            Action::PlayPause,
        ] {
            session.send(action);
        }
        session.frame(300);
        assert_eq!(session.get::<Game>().session, before);
        assert!(session.get::<Puzzle>().is_idle());
        assert!(session.get::<Puzzle>().cube.is_solved());
        assert_eq!(receipts.read(session.get::<Messages<Accepted>>()).count(), 0);
        assert_eq!(sounds.read(session.get::<Messages<Sound>>()).count(), 0);
    }
}

#[test]
fn a_demonstration_locks_later_commands_in_the_same_batch() {
    let mut session = Session::new();
    session.act(Action::Chapter(gameplay::ChapterId::at(1).unwrap()));
    let mut receipts = session.get::<Messages<Accepted>>().get_cursor_current();
    let mut sounds = session.get::<Messages<Sound>>().get_cursor_current();
    session.send(Action::ShowStep);
    session.send(Action::ShowStep);
    session.turns("U");
    session.frame(16);
    assert_eq!(
        receipts.read(session.get::<Messages<Accepted>>()).copied().collect::<Vec<_>>(),
        [Accepted(Command::ShowStep)]
    );
    assert_eq!(
        sounds.read(session.get::<Messages<Sound>>()).filter(|s| **s == Sound::Tap).count(),
        1
    );
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&parse_sequence("R").unwrap()));
}

#[test]
fn replacing_a_drag_in_its_release_frame_drops_the_start_event() {
    let mut session = Session::new();
    pointer(session.0.world_mut());
    session.act(Action::Reset);
    let starts = session.get::<Messages<TurnBegan>>();
    assert_eq!(starts.get_cursor().read(starts).count(), 0);
    assert!(session.get::<Puzzle>().is_idle());
    assert!(session.get::<Puzzle>().cube.is_solved());
}
