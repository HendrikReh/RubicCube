#![cfg(feature = "profiling")]

use cube::profiling::Search;
use cube::{Cancellation, Cube, Limits, SolveError, Solver, parse_sequence};
use std::sync::{LazyLock, mpsc};
use std::time::Duration;

static SOLVER: LazyLock<Solver> = LazyLock::new(Solver::new);

#[test]
fn paired_requests_count_all_starts_and_preserve_the_position() {
    let mut random = fastrand::Rng::with_seed(42);
    let cancel = Cancellation::default();
    let mut full = Search::new(&SOLVER);
    let mut reduced = Search::new(&SOLVER).forward_only();
    let left = Cube::from_sequence(&full.random_scramble(&mut random.clone(), &cancel).unwrap());
    let right = Cube::from_sequence(&reduced.random_scramble(&mut random, &cancel).unwrap());
    assert_eq!(left.facelets(), right.facelets());
    for (mut search, workers) in [(full, 6), (reduced, 3)] {
        let before = search.stats;
        assert_eq!(before.searches, 1);
        assert_eq!(before.workers, workers / 3);
        assert!(before.nodes > 0);
        let limits = Limits { target: 0, time: Duration::ZERO };
        let solution = search.solve(&left, limits, &cancel).unwrap();
        solution.validate(&left).unwrap();
        let after = search.stats;
        assert_eq!(after.searches, 2);
        assert_eq!(after.workers, before.workers + workers);
        assert!(after.nodes > before.nodes);
        assert!(after.first.unwrap() <= after.search);
        assert!(after.overruns > before.overruns);
        assert!(after.dispatch + after.join <= after.search);
        assert!(after.drain <= after.search);
    }
}

#[test]
fn cancelled_and_surviving_searches_have_independent_counts() {
    let cube = Cube::from_sequence(&parse_sequence("U R F").unwrap());
    // A three-move search can exhaust all shorter depths before the replacement starts.
    let old_cube = Cube::from_sequence(&cube::patterns::by_id("superflip").unwrap().turns());
    let limits = Limits { target: 0, time: Duration::from_secs(30) };
    let old = Cancellation::default();
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        let running = scope.spawn(|| {
            let mut search = Search::new(&SOLVER).notify_start(&sender);
            let result = search.solve(&old_cube, limits, &old);
            assert_eq!(result.unwrap_err(), SolveError::Cancelled);
            search.stats
        });
        receiver.recv_timeout(Duration::from_secs(10)).unwrap();
        let mut other = Search::new(&SOLVER).forward_only();
        let solution = other.solve(&cube, Limits::default(), &Cancellation::default()).unwrap();
        old.cancel();
        let cancelled = running.join().unwrap();
        assert_eq!(cancelled.workers, 6);
        assert_eq!(cancelled.searches, 1);
        assert_eq!(other.stats.workers, 3);
        assert_eq!(other.stats.searches, 1);
        solution.validate(&cube).unwrap();

        let mut never_started = Search::new(&SOLVER);
        assert_eq!(never_started.solve(&cube, limits, &old).unwrap_err(), SolveError::Cancelled);
        assert_eq!(never_started.stats.searches, 0);
        assert_eq!(never_started.stats.workers, 0);
    });
}
