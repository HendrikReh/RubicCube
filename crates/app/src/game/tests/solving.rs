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
        assert_eq!(session.get::<Game>().phase, Phase::Computing);
        session.settle();
        assert!(session.get::<Puzzle>().cube.is_solved(), "{method:?}");
        assert!(matches!(session.get::<Game>().phase, Phase::Done(_)));
        assert_eq!(session.get::<Save>().boards["tetris"].computer.len(), 1);
    }
}

#[test]
fn invalid_solution_is_discarded_before_playback() {
    let mut session = tetris();
    let before = session.get::<Puzzle>().cube.clone();
    session.act(Action::Solve(Method::Shortest));
    session.0.world_mut().resource_mut::<Jobs>().solution =
        Some(spawn_job(async { Found::Turns(parse_sequence("R").unwrap(), Duration::ZERO) }));
    session.settle();
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert_eq!(session.get::<Game>().phase, Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn an_unsolved_cube_at_the_end_of_playback_never_scores() {
    let mut session = tetris();
    session.act(Action::Solve(Method::LayerByLayer));
    session.run_jobs();
    session.frame(16);
    assert_eq!(session.get::<Game>().phase, Phase::Computer);
    // Simulate a truncated playback after the initial solution check.
    session.0.world_mut().resource_mut::<Playback>().clear();
    session.settle();
    assert!(!session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Game>().phase, Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}
