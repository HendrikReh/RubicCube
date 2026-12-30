use super::*;
use crate::input::Hand;
use bevy::window::WindowFocused;
use gameplay::Reason;

fn board(inspection: bool) -> Session {
    let mut session = Session::new();
    if inspection {
        session.act(Action::ToggleInspection);
    }
    session.act(pattern("six-spots"));
    session.settle();
    session
}

#[test]
fn all_moves_in_one_frame_still_time_the_first_layer() {
    let mut session = board(false);
    session.turns("D U' B F' L R' D U'");
    session.frame(500);
    let Phase::Done(result) = session.get::<Game>().phase() else { panic!("solve did not finish") };
    assert_eq!(result.elapsed, Duration::from_millis(500));
    assert_eq!(session.get::<Save>().boards["six-spots"].human()[0].elapsed, result.elapsed);
    assert!(result.board.is_some());
}

#[test]
fn rotation_in_the_same_frame_as_a_layer_does_not_count_toward_the_start() {
    let mut session = board(false);
    session.turns("x R");
    session.frame(200);
    assert!(!session.get::<Game>().clock_runs());
    session.frame(80);
    // The rotation takes 220 ms. Only the remaining 60 ms belongs to R.
    assert!(
        session.get::<Game>().reading().abs_diff(Duration::from_millis(60))
            < Duration::from_micros(1)
    );
}

#[test]
fn inspection_ticks_once_on_each_final_second_and_expires_at_fifteen() {
    let mut session = board(true);
    let start = session.get::<Time<Real>>().elapsed();
    let mut sounds = session.get::<Messages<Sound>>().get_cursor_current();
    for (ms, count) in [(11999, 0), (1, 1), (999, 0), (1, 1), (1, 0), (999, 1), (999, 0), (1, 0)] {
        session.frame(ms);
        let ticks =
            sounds.read(session.get::<Messages<Sound>>()).filter(|s| **s == Sound::Tick).count();
        assert_eq!(ticks, count);
        let elapsed = session.get::<Time<Real>>().elapsed() - start;
        assert_eq!(session.get::<Game>().clock_runs(), elapsed >= Duration::from_secs(15));
    }
    assert_eq!(session.get::<Game>().reading(), Duration::ZERO);
    session.frame(12);
    assert_eq!(session.get::<Game>().reading(), Duration::from_millis(12));
}

#[test]
fn crossing_expiry_keeps_the_drag_start_only_if_committed() {
    for committed in [false, true] {
        let mut session = board(true);
        session.frame(14900);
        let since = session.get::<Time<Real>>().elapsed();
        let mut puzzle = session.0.world_mut().resource_mut::<Puzzle>();
        assert!(puzzle.grab(cube::Axis::X, 4));
        if committed {
            puzzle.drag_to(-1.5);
        }
        session.frame(150);
        session.send(Action::Release { speed: 0.0, since });
        session.frame(100);
        let elapsed = if committed { 250 } else { 150 };
        assert_eq!(session.get::<Game>().reading(), Duration::from_millis(elapsed));
    }
}

fn blur(session: &mut Session) {
    session
        .0
        .world_mut()
        .write_message(WindowFocused { window: Entity::PLACEHOLDER, focused: false });
}

#[test]
fn losing_focus_cancels_a_held_drag_and_leaves_the_solve_clock_running() {
    let mut session = board(false);
    let mut puzzle = session.0.world_mut().resource_mut::<Puzzle>();
    assert!(puzzle.grab(cube::Axis::X, 4));
    puzzle.drag_to(-1.5);
    *session.0.world_mut().resource_mut::<Hand>() = Hand::Turning {
        since: Duration::ZERO,
        start: Vec2::ZERO,
        along: Vec2::X,
        radians_per_pixel: 1.0,
        speed: 0.0,
        angle: -1.5,
    };
    blur(&mut session);
    session.frame(500);
    assert!(matches!(session.get::<Hand>(), Hand::Free));
    assert!(session.get::<Puzzle>().is_idle());
    assert!(!session.get::<Game>().clock_runs());
    session.turns("R");
    session.settle();
    let before = session.get::<Game>().reading();
    blur(&mut session);
    session.frame(30_000);
    let game = session.get::<Game>();
    assert_eq!(game.reading(), before + Duration::from_secs(30));
    assert!(!game.session.denied(Reason::Interruption));
}

fn sleep(session: &mut Session, duration: Duration) {
    session.0.world_mut().write_message(crate::timing::Slept(duration));
}

#[test]
fn sleep_before_settlement_denies_the_score_and_does_not_affect_a_fresh_attempt() {
    let mut session = board(false);
    sleep(&mut session, Duration::from_secs(1) - Duration::from_nanos(1));
    session.turns("D U' B F' L R' D U'");
    session.frame(16);
    assert!(!session.get::<Game>().session.denied(Reason::Interruption));
    sleep(&mut session, Duration::from_secs(1));
    session.frame(500);
    let game = session.get::<Game>();
    assert!(matches!(game.phase(), Phase::Done(_)));
    assert!(game.session.denied(Reason::Interruption));
    assert!(session.get::<Save>().boards.is_empty());
    sleep(&mut session, Duration::from_secs(60));
    session.act(pattern("six-spots"));
    session.settle();
    assert!(!session.get::<Game>().session.denied(Reason::Interruption));
    session.turns("D U' B F' L R' D U'");
    session.settle();
    assert!(matches!(
        session.get::<Game>().phase(),
        Phase::Done(Completion { board: Some(_), .. })
    ));
    sleep(&mut session, Duration::from_secs(60));
    session.frame(16);
    assert!(!session.get::<Game>().session.denied(Reason::Interruption));
}

#[test]
fn sleep_during_inspection_or_search_blocks_both_computer_methods() {
    for method in [Method::Shortest, Method::LayerByLayer] {
        for during_search in [false, true] {
            let mut session = board(true);
            if during_search {
                session.act(Action::Solve(method));
            }
            sleep(&mut session, Duration::from_secs(60));
            session.frame(16);
            assert!(session.get::<Game>().session.denied(Reason::Interruption));
            if !during_search {
                session.act(Action::Solve(method));
            }
            session.settle();
            assert!(session.get::<Puzzle>().cube.is_solved());
            assert!(session.get::<Save>().boards.is_empty());
        }
    }
}

#[test]
fn a_trailing_rotation_preserves_the_solving_frame_but_a_layer_prevents_completion() {
    for tail in ["x", "R"] {
        let mut session = board(false);
        session.turns("D U' B F' L R' D U'");
        session.turns(tail);
        session.frame(210);
        assert!(session.get::<Puzzle>().cube.is_solved());
        assert!(!session.get::<Puzzle>().is_idle());
        assert!(session.get::<Save>().boards.is_empty());
        session.frame(250);
        if tail == "x" {
            let Phase::Done(result) = session.get::<Game>().phase() else {
                panic!("expected completion")
            };
            assert_eq!(result.elapsed, Duration::from_millis(210));
            assert_eq!(
                session.get::<Save>().boards["six-spots"].human()[0].elapsed,
                result.elapsed
            );
        } else {
            assert_eq!(session.get::<Game>().phase(), Phase::Solving);
            assert!(session.get::<Save>().boards.is_empty());
        }
    }
}

#[test]
fn the_visible_reason_survives_hiding_a_hint_and_is_cleared_on_replacement() {
    let mut session = board(false);
    session.act(Action::Hint);
    session.settle();
    session.act(Action::Stop);
    session.act(Action::Solve(Method::Shortest));
    session.settle();
    let game = session.get::<Game>();
    let Phase::Done(result) = game.phase() else { panic!("expected completion") };
    assert!(game.outcome(result).exclusion.unwrap().contains("hint"));
    assert!(session.get::<Save>().boards.is_empty());
    session.act(pattern("six-spots"));
    session.settle();
    assert_eq!(session.get::<Game>().exclusion(), None);
}
