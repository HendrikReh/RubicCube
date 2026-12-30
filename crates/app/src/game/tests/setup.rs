use super::*;

fn assert_free(session: &Session) {
    let game = session.get::<Game>();
    assert_eq!(game.session.phase(), Phase::Idle);
    assert_eq!(game.session.setup(), Setup::Free);
    assert!(!game.clock_runs());
    assert!(!session.get::<Coach>().is_active());
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn interrupted_mix_never_qualifies_for_the_board() {
    // All eight turns of Six spots take 55 ms each.
    for elapsed in [16, 400] {
        let mut session = Session::new();
        session.act(pattern("six-spots"));
        session.run_jobs();
        session.frame(elapsed);
        assert!(matches!(session.get::<Game>().phase(), Phase::Mixing { .. }));
        session.act(Action::Stop);
        session.settle();
        if elapsed == 16 {
            session.turns("U'");
            session.settle();
            assert!(session.get::<Puzzle>().cube.is_solved());
        }
        assert_free(&session);
    }
}

#[test]
fn stopped_practice_does_not_start_the_coach() {
    let mut session = Session::new();
    session.act(Action::Setup(Setup::Practice { stage: Stage::WhiteCross, only: true }));
    session.run_jobs();
    session.frame(16);
    assert!(matches!(session.get::<Game>().phase(), Phase::Mixing { .. }));
    session.act(Action::Stop);
    session.settle();
    assert_free(&session);
}

#[test]
fn replacing_a_pending_setup_discards_its_result() {
    for replacement in [
        Action::Reset,
        Action::Chapter(gameplay::ChapterId::at(0).expect("known chapter")),
        Action::Demo { sequence: "R U", yellow_up: false },
        Action::Stop,
        pattern("six-spots"),
    ] {
        let mut session = Session::new();
        session.act(pattern("tetris"));
        // The worker has finished but the result has not been collected.
        session.run_jobs();
        session.act(replacement);
        session.settle();
        let cube = &session.get::<Puzzle>().cube;
        match replacement {
            Action::Setup(Setup::Pattern(next)) => {
                assert_eq!(*cube, Cube::from_sequence(&next.turns()));
                assert_eq!(session.get::<Game>().phase(), Phase::Ready);
            }
            Action::Chapter(_) => {
                assert!(cube.is_solved());
                assert!(session.get::<Coach>().is_guiding());
            }
            _ => {
                assert!(cube.is_solved(), "{replacement:?}");
                assert_free(&session);
            }
        }
        assert!(session.get::<Save>().boards.is_empty());
    }
}

#[test]
fn stop_before_work_starts_also_discards_the_setup() {
    let mut session = Session::new();
    session.act(Action::Setup(Setup::Random));
    session.act(Action::Stop);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_free(&session);
}

#[test]
fn replacement_does_not_inherit_a_finishing_player_turn() {
    let mut session = Session::new();
    session.turns("R");
    session.frame(16);
    session.act(pattern("six-spots"));
    session.frame(150);
    session.settle();
    assert_eq!(session.get::<Game>().session.moves(), 0);
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Undo);
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
}

#[test]
fn replacement_search_cannot_adopt_the_stopped_solution() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session.act(Action::Solve(Method::Shortest));
    session.run_jobs();
    session.send(Action::Stop);
    session.act(Action::Solve(Method::LayerByLayer));
    assert!(matches!(session.get::<Game>().phase(), Phase::Computing(_)));
    session.run_jobs();
    session.frame(16);
    assert!(!session.get::<Playback>().groups()[0].text.is_empty());
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
}

#[test]
fn malformed_setup_is_rejected_before_it_replaces_the_displayed_cube() {
    for setup in [Setup::Random, Setup::Practice { stage: Stage::WhiteCross, only: true }] {
        let mut session = Session::new();
        session.act(pattern("tetris"));
        session.settle();
        let before = session.get::<Puzzle>().cube.clone();
        session.act(Action::Setup(setup));
        solving::inject(
            &mut session,
            Ok(Found::Setup(cube::Rot::IDENTITY, parse_sequence("R R'").unwrap())),
        );
        session.settle();
        assert_eq!(session.get::<Puzzle>().cube, before);
        assert_free(&session);
    }
}
