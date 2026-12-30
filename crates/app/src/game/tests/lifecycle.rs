use super::*;
use crate::{coach::Finished, view::View};

fn check_rest(session: &Session) {
    let game = session.get::<Game>();
    assert!(session.get::<Puzzle>().is_idle());
    assert!(!session.get::<Jobs>().is_busy());
    assert!(Work::pending(&game.session).is_none());
    assert!(!game.session.playing());
    assert!(!game.clock_runs());
    assert!(game.accepts_turns(session.get::<Coach>()));
}

/// Run without rebuilding the app. A stale worker, plan, lock or score must
/// not leak from one activity into the next.
#[test]
fn human_computer_demo_and_lesson_share_one_lifecycle() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Ready);
    session.turns("D U' B F' L R' D U'");
    session.frame(16);
    assert_eq!(session.get::<Game>().phase(), Phase::Solving);
    session.settle();
    check_rest(&session);
    assert!(matches!(session.get::<Game>().phase(), Phase::Done(Completion { method: None, .. })));

    session.act(pattern("tetris"));
    session.settle();
    let method = Method::LayerByLayer;
    session.act(Action::Solve(method));
    assert_eq!(session.get::<Game>().phase(), Phase::Computing(method));
    session.run_jobs();
    session.frame(16);
    assert_eq!(session.get::<Game>().phase(), Phase::Playing(method));
    session.settle();
    check_rest(&session);
    assert!(
        matches!(session.get::<Game>().phase(), Phase::Done(Completion { method: Some(m), .. }) if m == method)
    );

    session.act(Action::Demo { sequence: "F R", yellow_up: true });
    assert_eq!(session.get::<Game>().phase(), Phase::Demo { paused: false });
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    check_rest(&session);

    let first = gameplay::ChapterId::at(0).unwrap();
    session.act(Action::Chapter(first));
    assert_eq!(session.get::<Game>().phase(), Phase::Tutorial(first));
    assert!(!session.get::<Playback>().is_loaded());
    session.0.world_mut().resource_mut::<View>().travelled += 2.0;
    session.frame(16);
    session.turns("R");
    session.settle();
    assert_eq!(
        session.get::<Coach>().finished(),
        Some(Finished::Chapter(gameplay::ChapterId::HandleTheCube))
    );
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    check_rest(&session);
    let save = session.get::<Save>();
    assert_eq!(
        save.progress.status(gameplay::Unit::Chapter(gameplay::ChapterId::HandleTheCube)),
        gameplay::Achievement::Independent
    );
    assert_eq!(save.boards.len(), 2);
    assert_eq!(save.boards["six-spots"].human().len(), 1);
    assert_eq!(save.boards["tetris"].computer().len(), 1);
}

#[test]
#[ignore = "stress 1,000 setup replacements on the controlled executor"]
fn thousand_setup_cancellations() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    for index in 0..1_000 {
        let token = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
        // Alternate cancellation before worker startup and after result production.
        if index % 2 == 0 {
            session.run_jobs();
        }
        session.act(pattern(if index % 2 == 0 { "tetris" } else { "six-spots" }));
        assert!(token.is_cancelled(), "replacement {index}");
        assert_eq!(session.get::<Game>().phase(), Phase::Preparing);
        assert!(session.get::<Puzzle>().cube.is_solved());
    }
    session.settle();
    check_rest(&session);
    assert_eq!(session.get::<Game>().phase(), Phase::Ready);
    let turns = cube::patterns::by_id("six-spots").unwrap().turns();
    assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&turns));
    assert!(session.get::<Save>().boards.is_empty());
}
