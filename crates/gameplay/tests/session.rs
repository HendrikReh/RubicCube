use cube::{Cube, patterns};
use gameplay::{ChapterId, Method, Phase, Reason, Session, Setup};
use std::time::Duration;

const ZERO: Duration = Duration::ZERO;

fn mixed() -> (Session, Cube) {
    let mut game = Session::default();
    let pattern = &patterns::PATTERNS[0];
    game.prepare(Setup::Pattern(pattern));
    let turns = pattern.turns();
    game.prepared(game.position(), &Cube::solved(), turns.clone()).unwrap();
    let mut cube = Cube::solved();
    for turn in turns {
        cube.apply(turn);
        game.setup_turn(turn).unwrap();
    }
    (game, cube)
}

#[test]
fn empty_queue_is_not_proof_of_setup_or_board_identity() {
    let mut game = Session::default();
    let pattern = &patterns::PATTERNS[0];
    game.prepare(Setup::Pattern(pattern));
    let prior = game.clone();
    assert!(game.prepared(game.position(), &Cube::solved(), vec![]).is_err());
    assert_eq!(prior, game);
    game.prepared(game.position(), &Cube::solved(), pattern.turns()).unwrap();
    let prior = game.clone();
    assert!(game.mixed(&Cube::from_sequence(&pattern.turns()), ZERO, false).is_err());
    assert!(game.setup_turn("L".parse().unwrap()).is_err());
    assert_eq!(prior, game);
    let (mut game, cube) = mixed();
    assert!(game.mixed(&Cube::solved(), ZERO, false).is_err());
    game.mixed(&cube, ZERO, false).unwrap();
    assert_eq!(game.phase(), Phase::Ready);
}

#[test]
fn inspection_uses_the_deadline_and_only_committed_drags_count() {
    let (mut game, cube) = mixed();
    game.mixed(&cube, ZERO, true).unwrap();
    game.tick(Duration::from_millis(14999), None);
    assert!(!game.running());
    game.tick(Duration::from_millis(15004), None);
    assert_eq!(game.elapsed(Duration::from_millis(15004)), Duration::from_millis(4));
    // The drag crossed the threshold before expiry but committed afterwards.
    game.tick(Duration::from_secs(16), Some(Duration::from_secs(14)));
    assert_eq!(game.elapsed(Duration::from_secs(16)), Duration::from_secs(2));
}

#[test]
fn stale_job_and_invalid_completion_are_side_effect_free() {
    let (mut game, cube) = mixed();
    game.mixed(&cube, ZERO, false).unwrap();
    game.compute(Method::Shortest, ZERO).unwrap();
    let old = game.position();
    game.stop();
    game.compute(Method::LayerByLayer, ZERO).unwrap();
    let before = game.clone();
    assert!(game.loaded(old).is_err());
    assert_eq!(game, before);
    game.loaded(game.position()).unwrap();
    let before = game.clone();
    assert!(game.finish(&cube, ZERO).is_err());
    assert_eq!(game, before);
}

#[test]
fn a_new_attempt_is_the_only_way_to_restore_eligibility() {
    let (mut game, cube) = mixed();
    game.mixed(&cube, ZERO, false).unwrap();
    game.deny(Reason::Hint);
    game.compute(Method::Shortest, ZERO).unwrap();
    game.loaded(game.position()).unwrap();
    game.pause(Duration::from_secs(1)).unwrap();
    game.resume(Duration::from_secs(3)).unwrap();
    let result = game.finish(&Cube::solved(), Duration::from_secs(4)).unwrap();
    assert_eq!(result.elapsed, Duration::from_secs(2));
    assert!(result.board.is_none());
    assert!(game.denied(Reason::Pause) && game.denied(Reason::Hint));
    game.lesson(ChapterId::at(1).unwrap());
    assert!(game.compute(Method::Shortest, ZERO).is_err());
    assert!(game.finish(&Cube::solved(), ZERO).is_err());
}

#[test]
fn setup_interruptions_survive_until_replacement() {
    let (mut game, cube) = mixed();
    game.deny(Reason::Interruption);
    game.mixed(&cube, ZERO, false).unwrap();
    assert!(game.denied(Reason::Interruption));
    game.prepare(Setup::Random);
    assert!(!game.denied(Reason::Interruption));
}

#[test]
fn replay_after_completion_resumes_without_earning_another_score() {
    let (mut game, cube) = mixed();
    game.mixed(&cube, ZERO, false).unwrap();
    game.compute(Method::Shortest, ZERO).unwrap();
    game.loaded(game.position()).unwrap();
    let first = game.finish(&Cube::solved(), Duration::from_secs(2)).unwrap();
    assert!(first.board.is_some());
    game.step(Duration::from_secs(4)).unwrap();
    game.resume(Duration::from_secs(6)).unwrap();
    assert!(game.running());
    let again = game.finish(&Cube::solved(), Duration::from_secs(7)).unwrap();
    assert_eq!(again.elapsed, Duration::from_secs(3));
    assert!(again.board.is_none());
}

#[test]
fn compute_at_inspection_expiry_agrees_with_a_tick_first() {
    for ms in [14999, 15000, 15001] {
        let (mut game, cube) = mixed();
        game.mixed(&cube, ZERO, true).unwrap();
        let now = Duration::from_millis(ms);
        let mut with_tick = game.clone();
        with_tick.tick(now, None);
        for session in [&mut game, &mut with_tick] {
            session.compute(Method::Shortest, now).unwrap();
            assert_eq!(session.denied(Reason::Takeover), ms >= 15000);
        }
    }
}

#[test]
fn scored_board_requires_layer_start_before_player_settlement() {
    for inspection in [false, true] {
        let (mut game, cube) = mixed();
        game.mixed(&cube, ZERO, inspection).unwrap();
        game.player_turn("x".parse().unwrap()).unwrap();
        let before = game.clone();
        assert!(game.player_turn("R".parse().unwrap()).is_err());
        assert_eq!(before, game);
        game.tick(ZERO, Some(ZERO));
        game.player_turn("R".parse().unwrap()).unwrap();
        game.compute(Method::Shortest, ZERO).unwrap();
        assert!(game.denied(Reason::Takeover));
    }
}
