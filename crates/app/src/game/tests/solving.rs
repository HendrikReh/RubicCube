use super::*;
use crate::view::View;

fn tetris() -> Session {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session
}

#[test]
fn orbit_during_search_keeps_both_solutions_in_frame() {
    for method in [Method::Shortest, Method::LayerByLayer] {
        let mut session = tetris();
        session.act(Action::Solve(method));
        session.0.world_mut().resource_mut::<View>().look(View::LEFT);
        session.frame(200);
        assert!(matches!(session.get::<Game>().phase(), Phase::Computing(_)));
        session.settle();
        assert!(session.get::<Puzzle>().cube.is_solved(), "{method:?}");
        assert!(matches!(session.get::<Game>().phase(), Phase::Done(_)));
        assert_eq!(session.get::<Save>().boards["tetris"].computer.len(), 1);
    }
}

#[test]
fn invalid_solution_is_discarded_before_playback() {
    let mut session = tetris();
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    let position = session.get::<Game>().session.position();
    session.0.world_mut().resource_mut::<Jobs>().solution = Some(spawn_job(position, |_| {
        Ok(Found::Turns(parse_sequence("R").unwrap(), Duration::ZERO))
    }));
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn an_unsolved_cube_at_the_end_of_playback_never_scores() {
    let mut session = tetris();
    session.act(Action::Solve(Method::LayerByLayer));
    session.run_jobs();
    session.frame(16);
    assert!(matches!(session.get::<Game>().phase(), Phase::Playing(_)));
    // Simulate a truncated playback after the initial solution check.
    session.0.world_mut().resource_mut::<Playback>().clear();
    session.settle();
    assert!(!session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn hints_stay_disqualifying_until_a_new_setup() {
    for method in [Method::Shortest, Method::LayerByLayer] {
        let mut session = tetris();
        session.act(Action::Hint);
        session.act(Action::Hint);
        session.settle();
        assert_eq!(session.get::<Game>().phase(), Phase::Ready);
        session.act(Action::Solve(method));
        session.settle();
        assert!(session.get::<Puzzle>().cube.is_solved());
        assert!(session.get::<Save>().boards.is_empty(), "{method:?}");

        session.act(pattern("tetris"));
        session.settle();
        session.act(Action::Solve(method));
        session.settle();
        assert_eq!(session.get::<Save>().boards["tetris"].computer.len(), 1);
    }
}

#[test]
fn taking_over_a_queued_player_turn_is_assisted() {
    let mut session = tetris();
    session.turns("U");
    session.act(Action::Solve(Method::LayerByLayer));
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn post_turn_hint_and_playback_pause_each_prevent_a_record() {
    let mut session = tetris();
    session.turns("U");
    session.settle();
    session.act(Action::Hint);
    session.settle();
    session.act(Action::Solve(Method::LayerByLayer));
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());

    session.act(pattern("six-spots"));
    session.settle();
    session.act(Action::Solve(Method::LayerByLayer));
    session.run_jobs();
    session.frame(16);
    session.act(Action::PlayPause);
    session.settle();
    assert!(matches!(session.get::<Game>().phase(), Phase::Paused(_)));
    session.act(Action::PlayPause);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn replacing_jobs_signals_the_workers_and_errors_never_score() {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    let setup = session.get::<Jobs>().position.as_ref().unwrap().cancel.clone();
    session.act(pattern("six-spots"));
    assert!(setup.is_cancelled());
    session.settle();
    for method in [Method::Shortest, Method::LayerByLayer] {
        session.act(Action::Solve(method));
        let token = session.get::<Jobs>().solution.as_ref().unwrap().cancel.clone();
        assert!(!token.is_cancelled());
        session.act(Action::Stop);
        assert!(token.is_cancelled());
    }
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    let position = session.get::<Game>().session.position();
    session.0.world_mut().resource_mut::<Jobs>().solution =
        Some(spawn_job(position, |_| Err(SolveError::Exhausted)));
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn short_solution_uses_the_full_hundred_millisecond_budget() {
    assert_eq!(SHORT_SOLUTION_LIMITS.target, 0);
    assert_eq!(SHORT_SOLUTION_LIMITS.time, std::time::Duration::from_millis(100));
}
