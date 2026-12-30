use super::*;

fn demo() -> Session {
    let mut session = Session::new();
    session.act(Action::Demo { sequence: "R U", yellow_up: false });
    assert!(session.get::<Puzzle>().active().is_some());
    assert_eq!(session.get::<Playback>().turns_done(), 0);
    session
}

#[test]
fn pause_and_reverse_wait_for_the_layers_to_rest() {
    let mut session = demo();
    session.act(Action::PlayPause);
    assert_eq!(session.get::<Playback>().shown(), (0, 0));
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Demo { paused: true });
    assert_eq!(session.get::<Playback>().shown(), (0, 1));
    assert_eq!(session.get::<Game>().session.moves(), 1);
    session.act(Action::Back);
    assert!(session.get::<Playback>().reversing());
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    session.settle();
    assert_eq!(session.get::<Game>().session.moves(), 0);
    assert_eq!(session.get::<Playback>().turns_done(), 0);
    session.act(Action::PlayPause);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Playback>().is_finished());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn stop_during_demo_settles_only_the_current_motion_and_unlocks() {
    let mut session = demo();
    let mut expected = session.get::<Puzzle>().cube.clone();
    expected.apply("R".parse().unwrap());
    session.act(Action::Stop);
    let stopped = session.get::<Game>().session.position();
    session.settle();
    assert_eq!(session.get::<Game>().session.position(), stopped);
    assert_eq!(session.get::<Puzzle>().cube, expected);
    assert!(!session.get::<Playback>().is_loaded());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()));
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn duplicate_completion_does_not_consume_the_following_motion() {
    let mut session = demo();
    let id = session.get::<Puzzle>().active_id().unwrap();
    session.frame(1000);
    session.frame(16);
    let position = session.get::<Game>().session.position();
    session.0.world_mut().write_message(TurnFinished {
        id,
        turn: "R".parse().unwrap(),
        by: By::Computer,
    });
    session.frame(16);
    assert_eq!(session.get::<Game>().session.position(), position);
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Playback>().turns_done(), 2);
}

#[test]
fn begin_and_finish_can_arrive_in_the_same_frame() {
    let mut session = Session::new();
    session.send(Action::Demo { sequence: "R U", yellow_up: false });
    session.frame(1000);
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    assert_eq!(session.get::<Game>().session.moves(), 1);
    session.frame(1000);
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Playback>().turns_done(), 2);
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
}

#[test]
fn the_explanation_and_focus_follow_the_same_motion_in_both_directions() {
    let mut session = Session::new();
    let first = [1, 1, 1];
    let second = [-1, -1, -1];
    let step = |name: &str, cell| method::Step {
        stage: Stage::WhiteCorners,
        text: name.into(),
        focus: vec![cell],
        turns: parse_sequence(name).unwrap(),
    };
    let world = session.0.world_mut();
    world.resource_mut::<Game>().session.demo();
    world.resource_mut::<Puzzle>().reset(Cube::from_sequence(&parse_sequence("U' R'").unwrap()));
    world.resource_mut::<Playback>().load_plan(vec![step("R", first), step("U", second)]);

    let check = |session: &Session, name, cell, other| {
        assert_eq!(session.get::<Playback>().current().unwrap().1.text, name);
        let focus = session.get::<scene::Highlight>().0.as_ref().unwrap();
        assert!(focus.contains(&cell));
        assert!(!focus.contains(&other));
    };
    session.frame(16);
    check(&session, "R", first, second);
    session.act(Action::PlayPause);
    check(&session, "R", first, second);
    session.settle();
    check(&session, "U", second, first);
    session.act(Action::Back);
    check(&session, "R", first, second);
    session.settle();
    check(&session, "R", first, second);
}
