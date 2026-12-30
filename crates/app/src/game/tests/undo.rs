use super::*;

fn after_r() -> Session {
    let mut session = Session::new();
    session.turns("R");
    session.settle();
    session
}

#[test]
fn undo_during_motion_reverses_the_active_turn_only_once() {
    let mut session = after_r();
    let before = session.get::<Puzzle>().cube.clone();
    session.turns("U");
    session.frame(16);
    session.act(Action::Undo);
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    session.act(Action::Undo);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
}

#[test]
fn repeated_undo_reserves_queued_active_and_committed_turns_in_order() {
    let mut session = after_r();
    session.turns("U F");
    session.frame(16);
    session.act(Action::Undo);
    session.act(Action::Undo);
    session.act(Action::Undo);
    session.act(Action::Undo);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Game>().session.moves(), 4, "F never started");
    session.act(Action::Undo);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
}

#[test]
fn cancelling_a_queued_turn_disqualifies_without_starting_the_clock() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    session.settle();
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Undo);
    assert!(!session.get::<Game>().session.assisted(), "no player history yet");
    session.turns("R");
    session.act(Action::Undo);
    assert!(session.get::<Game>().session.assisted());
    assert!(!session.get::<Game>().clock_runs());
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    session.turns("D U' B F' L R' D U'");
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn a_committed_turn_can_be_undone_but_the_attempt_cannot_score() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    session.settle();
    let before = session.get::<Puzzle>().cube.clone();
    session.turns("F");
    session.settle();
    session.act(Action::Undo);
    assert!(session.get::<Game>().session.assisted());
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    session.turns("D U' B F' L R' D U'");
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn undo_cannot_reverse_a_coach_demonstration() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session.act(Action::Hint);
    session.act(Action::ShowStep);
    session.settle();
    let after_step = session.get::<Puzzle>().cube.clone();
    session.act(Action::Undo);
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, after_step);
}

#[test]
fn stop_preserves_already_accepted_reversals() {
    let mut session = after_r();
    session.turns("U");
    session.frame(16);
    session.act(Action::Undo);
    session.act(Action::Undo);
    session.act(Action::Stop);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
}

#[test]
fn keyboard_undo_and_turns_keep_their_order_within_one_frame() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    let mut session = after_r();
    for (key_code, logical_key) in
        [(KeyCode::Backspace, Key::Backspace), (KeyCode::KeyU, Key::Character("u".into()))]
    {
        session.0.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    }
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&parse_sequence("U").unwrap()));
}

#[test]
fn an_unreleased_drag_cannot_reverse_an_earlier_turn() {
    let mut session = after_r();
    let before = session.get::<Puzzle>().cube.clone();
    let mut puzzle = session.0.world_mut().resource_mut::<Puzzle>();
    assert!(puzzle.grab(cube::Axis::Y, 0b100));
    session.act(Action::Undo);
    session.0.world_mut().resource_mut::<Puzzle>().release(0.0);
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert!(!session.get::<Game>().session.assisted());
}
