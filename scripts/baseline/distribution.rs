//! Copy to crates/cube/examples/distribution.rs in a disposable daeb868 snapshot.
use cube::{Cube, Limits, Solver, method};
use std::time::{Duration, Instant};

fn report(label: &str, mut durations: Vec<Duration>) {
    durations.sort_unstable();
    let n = durations.len();
    let ms = |p: usize| durations[(p * n).div_ceil(100) - 1].as_secs_f64() * 1000.0;
    println!("{label} n={n} median={:.3} p95={:.3} p99={:.3} ms", ms(50), ms(95), ms(99));
}

fn main() {
    let solver = Solver::new();
    let mut rng = fastrand::Rng::with_seed(42);
    let mut times = Vec::new();
    let cubes: Vec<_> = (0..200)
        .map(|_| {
            let start = Instant::now();
            let turns = solver.random_scramble(&mut rng);
            times.push(start.elapsed());
            Cube::from_sequence(&turns)
        })
        .collect();
    report("random", times);
    let mut times = Vec::new();
    for _ in 0..30 {
        for stage in method::Stage::ALL {
            let start = Instant::now();
            let position = method::practice_position(stage, || {
                Cube::from_sequence(&solver.random_scramble(&mut rng))
            });
            let solution =
                solver.solve(&position, Limits { target: 21, time: Duration::from_millis(100) });
            let initial = Cube::solved().reoriented(&position.orientation());
            let turns = cube::inverse_sequence(&solution.turns);
            times.push(start.elapsed());
            let mut playback = initial;
            playback.apply_all(&turns);
            assert_eq!(playback.facelets(), position.facelets());
        }
    }
    report("practice", times);
    for millis in [100, 250] {
        let mut lengths = 0;
        let mut times = Vec::new();
        for cube in &cubes {
            let solved =
                solver.solve(cube, Limits { target: 0, time: Duration::from_millis(millis) });
            times.push(solved.elapsed);
            lengths += solved.turns.len();
            let mut check = cube.clone();
            check.apply_all(&solved.turns);
            assert!(check.is_solved());
        }
        report(
            &format!("search {millis} ms, mean {} moves", lengths as f64 / cubes.len() as f64),
            times,
        );
    }
}
