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
    assert_eq!(session.get::<Game>().moves, 4, "F never started");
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
    assert!(!session.get::<Game>().assisted, "no player history yet");
    session.turns("R");
    session.act(Action::Undo);
    assert!(session.get::<Game>().assisted);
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
    assert!(session.get::<Game>().assisted);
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
