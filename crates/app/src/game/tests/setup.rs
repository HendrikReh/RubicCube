use super::*;

fn assert_free(session: &Session) {
    let game = session.get::<Game>();
    assert_eq!(game.phase, Phase::Idle);
    assert_eq!(game.setup, Setup::Free);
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
        assert_eq!(session.get::<Game>().phase, Phase::Mixing);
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
    assert_eq!(session.get::<Game>().phase, Phase::Mixing);
    session.act(Action::Stop);
    session.settle();
    assert_free(&session);
}

#[test]
fn replacing_a_pending_setup_discards_its_result() {
    for replacement in [
        Action::Reset,
        Action::Chapter(0),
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
                assert_eq!(session.get::<Game>().phase, Phase::Ready);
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
