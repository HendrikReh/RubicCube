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
        assert_eq!(session.get::<Save>().boards["tetris"].computer().len(), 1);
    }
}

#[test]
fn invalid_solution_is_discarded_before_playback() {
    let mut session = tetris();
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    inject(&mut session, Ok(Found::Turns(parse_sequence("R").unwrap(), Duration::ZERO)));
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
        assert_eq!(session.get::<Save>().boards["tetris"].computer().len(), 1);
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
    let setup = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
    session.act(pattern("six-spots"));
    assert!(setup.is_cancelled());
    session.settle();
    for method in [Method::Shortest, Method::LayerByLayer] {
        session.act(Action::Solve(method));
        let token = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
        assert!(!token.is_cancelled());
        session.act(Action::Stop);
        assert!(token.is_cancelled());
    }
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    inject(&mut session, Err(SolveError::Exhausted));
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

pub(super) fn inject(session: &mut Session, result: Result<Found, SolveError>) {
    let domain = session.get::<Game>().session.clone();
    let frame = session.get::<Puzzle>().cube.orientation();
    let mut jobs = session.0.world_mut().resource_mut::<Jobs>();
    let request = jobs.requests.start(&domain, frame).unwrap();
    jobs.active = Some(spawn_job(request, move |_| result));
}

#[test]
fn same_session_revision_invalidates_both_success_and_late_error() {
    for late_error in [false, true] {
        let mut session = tetris();
        session.act(Action::Solve(Method::LayerByLayer));
        let position = session.get::<Game>().session.position();
        if late_error {
            inject(&mut session, Err(SolveError::Exhausted));
        }
        let token = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
        session.run_jobs();

        // Simulate a queued player turn settling after the worker took its snapshot.
        let turn = parse_sequence("R").unwrap()[0];
        let world = session.0.world_mut();
        world.resource_mut::<Puzzle>().cube.apply(turn);
        world.resource_mut::<Game>().session.player_turn(turn).unwrap();
        let latest = session.get::<Game>().session.position();
        assert_eq!(position.session(), latest.session());
        assert_ne!(position.revision(), latest.revision());
        session.frame(16);
        assert!(token.is_cancelled());
        assert_eq!(session.get::<Game>().session.position(), latest);
        assert_eq!(session.get::<Game>().phase(), Phase::Computing(Method::LayerByLayer));
        assert!(!session.get::<Playback>().is_loaded());
        assert!(session.get::<Jobs>().is_busy());
        session.settle();
        assert!(session.get::<Puzzle>().cube.is_solved());
        assert!(session.get::<Save>().boards.is_empty());
    }
}

#[test]
fn orientation_drift_restarts_work_before_the_old_worker_runs() {
    let mut session = tetris();
    session.act(Action::Solve(Method::Shortest));
    let token = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
    let position = session.get::<Game>().session.position();
    // Force a renaming behind the normal freeze, without advancing the revision.
    let rotation = cube::Rot::quarter_turns(cube::Axis::Y, 1);
    session.0.world_mut().resource_mut::<Puzzle>().rename(&rotation);
    session.frame(16);
    assert!(token.is_cancelled());
    assert_eq!(session.get::<Game>().session.position(), position);
    assert_eq!(session.get::<Game>().phase(), Phase::Computing(Method::Shortest));
    assert!(session.get::<Jobs>().is_busy());
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Save>().boards["tetris"].computer().len(), 1);
}

#[test]
fn resetting_a_finished_search_before_collection_discards_its_error() {
    let mut session = tetris();
    session.act(Action::Solve(Method::Shortest));
    inject(&mut session, Err(SolveError::Exhausted));
    let token = session.get::<Jobs>().active.as_ref().unwrap().cancel.clone();
    session.run_jobs();
    session.send(Action::Reset);
    session.act(pattern("six-spots"));
    assert!(token.is_cancelled());
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Ready);
    assert_eq!(session.get::<Game>().session.setup().board().unwrap().key(), "six-spots");
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn a_solving_sequence_with_invalid_instruction_data_never_loads() {
    let mut session = tetris();
    let before = session.get::<Puzzle>().cube.clone();
    let mut steps = method::plan(&before, &Cancellation::default()).unwrap();
    steps[0].text.clear();
    session.act(Action::Solve(Method::LayerByLayer));
    inject(&mut session, Ok(Found::Steps(steps, Duration::ZERO)));
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert!(!session.get::<Playback>().is_loaded());
    assert!(session.get::<Save>().boards.is_empty());
}
