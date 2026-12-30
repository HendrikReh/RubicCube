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
    |world| assert!(crate::script::run_line(world, "turns 0 R")),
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

#[test]
fn about_blocks_every_input_including_the_frame_it_opens() {
    for already_open in [false, true] {
        for input in INPUTS {
            let mut session = Session::new();
            session.send(Action::About(true));
            if already_open {
                session.frame(16);
            }
            input(session.0.world_mut());
            session.frame(300);
            let accepted = session.get::<Messages<Accepted>>();
            assert_eq!(accepted.get_cursor().read(accepted).count(), 0);
            assert!(session.get::<Puzzle>().cube.is_solved());
            assert!(session.get::<Puzzle>().is_idle());
            session.send(Action::About(false));
            session.turns("R");
            session.settle();
            assert_eq!(session.get::<Game>().session.moves(), 1);
        }
    }
}

#[test]
fn the_strip_stays_on_the_first_turn_during_motion() {
    let mut session = Session::new();
    session.act(Action::Demo { sequence: "R U", yellow_up: false });
    assert!(session.get::<Puzzle>().active().is_some());
    assert_eq!(session.get::<Playback>().shown(), (0, 0));
    assert_eq!(session.get::<Playback>().turns_done(), 0);
}

#[test]
fn h_and_show_me_match_but_a_disabled_hint_cannot_demonstrate() {
    for source in ["key", "show", "disabled"] {
        let mut session = Session::new();
        session.act(Action::Chapter(gameplay::ChapterId::at(1).unwrap()));
        let mut receipts = session.get::<Messages<Accepted>>().get_cursor_current();
        match source {
            "key" => {
                session.0.world_mut().write_message(KeyboardInput {
                    key_code: KeyCode::KeyH,
                    logical_key: Key::Character("h".into()),
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
            }
            "show" => session.send(Action::ShowStep),
            _ => session.send(Action::Hint),
        }
        session.frame(16);
        let trace: Vec<_> = receipts.read(session.get::<Messages<Accepted>>()).copied().collect();
        if source == "disabled" {
            assert!(trace.is_empty());
            assert!(!session.get::<Coach>().showing());
        } else {
            assert_eq!(trace, [Accepted(Command::ShowStep)]);
            assert!(session.get::<Coach>().showing());
        }
    }
}

#[test]
fn a_truncated_demo_stops_without_offering_review_of_an_invalid_plan() {
    let mut session = Session::new();
    session.act(Action::Demo { sequence: "R U", yellow_up: false });
    session.0.world_mut().resource_mut::<Puzzle>().cube.apply("F".parse().unwrap());
    session.settle();
    assert!(!session.get::<Puzzle>().cube.is_solved());
    assert!(!session.get::<Playback>().is_loaded());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[cfg(feature = "script")]
#[test]
fn until_idle_waits_between_last_settlement_and_first_worker_poll() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session.turns("R");
    session.send(Action::Solve(Method::LayerByLayer));
    session.frame(200);
    assert!(session.get::<Puzzle>().is_idle());
    assert!(!session.get::<Jobs>().is_busy());
    assert!(matches!(session.get::<Game>().phase(), Phase::Computing(_)));
    assert!(!crate::script::run_line(session.0.world_mut(), "until idle"));
    session.settle();
    assert!(crate::script::run_line(session.0.world_mut(), "until idle"));
    assert!(session.get::<Puzzle>().cube.is_solved());
}
