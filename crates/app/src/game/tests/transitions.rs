use super::*;
use crate::view::Hand;
use gameplay::Reason;

fn ready() -> Session {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session
}

#[test]
fn replacing_a_board_forgets_an_uncommitted_sticker_press() {
    for action in [Action::Reset, pattern("six-spots"), Action::Stop] {
        let mut session = ready();
        *session.0.world_mut().resource_mut::<Hand>() =
            Hand::OnSticker { start: Vec2::ZERO, point: Vec3::X, normal: Vec3::X, cell: [1, 0, 0] };
        session.act(action);
        assert!(matches!(session.get::<Hand>(), Hand::Free));
    }
}

#[test]
fn only_a_committed_drag_starts_the_clock_at_the_threshold_crossing() {
    let mut session = ready();
    session.0.world_mut().resource_mut::<Puzzle>().grab(cube::Axis::X, 4);
    session.frame(100);
    assert!(session.0.world_mut().resource_mut::<Puzzle>().release(0.0).is_none());
    session.settle();
    assert!(!session.get::<Game>().clock_runs());

    let start = session.get::<Time<Real>>().elapsed();
    session.0.world_mut().resource_mut::<Puzzle>().grab(cube::Axis::X, 4);
    session.frame(127);
    let mut puzzle = session.0.world_mut().resource_mut::<Puzzle>();
    puzzle.drag_to(1.5);
    let turn = puzzle.release(0.0).unwrap();
    session.0.world_mut().write_message(TurnBegan {
        turn,
        by: By::Player,
        drag_start: Some(start),
    });
    session.frame(16);
    assert_eq!(session.get::<Game>().reading(), Duration::from_millis(143));
}

#[test]
fn empty_mix_cannot_qualify_after_an_interrupted_queue() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.run_jobs();
    session.frame(16);
    session.0.world_mut().resource_mut::<Puzzle>().stop_queue();
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Game>().session.denied(Reason::IncompleteSetup));
}

#[test]
fn illegal_playback_commands_are_side_effect_free() {
    let mut session = ready();
    let before = session.get::<Game>().session.clone();
    for action in [Action::Forward, Action::Back, Action::PlayPause] {
        session.act(action);
        assert_eq!(session.get::<Game>().session, before);
    }
}

#[test]
fn undo_tracks_the_frame_used_by_the_coach() {
    let mut session = ready();
    let before = session.get::<Puzzle>().cube.clone();
    session.turns("F");
    session.settle();
    session.act(Action::Hint);
    session.settle();
    let by = session.get::<Puzzle>().cube.orientation();
    assert_ne!(by, cube::Rot::IDENTITY);
    session.act(Action::Stop);
    session.act(Action::Undo);
    session.settle();
    // The camera is also allowed to rename the cube on return to free play.
    assert_eq!(session.get::<Puzzle>().cube.normalized(), before.normalized());
}

#[test]
fn hiding_a_hint_mid_rotation_still_reverses_the_player_turn() {
    let mut session = ready();
    let before = session.get::<Puzzle>().cube.clone();
    session.turns("F");
    session.settle();
    session.act(Action::Hint);
    session.frame(16);
    assert!(!session.get::<Puzzle>().is_idle());
    session.act(Action::Stop);
    session.act(Action::Undo);
    session.settle();
    assert!(session.get::<Puzzle>().cube.normalized() == before.normalized());
}
