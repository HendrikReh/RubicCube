//! Solver statistics: `cargo run --release -p cube --example bench`

use cube::*;
use std::time::{Duration, Instant};

fn main() {
    let started = Instant::now();
    let solver = Solver::new();
    println!("tables      {:>7.1?}", started.elapsed());

    let mut rng = fastrand::Rng::with_seed(42);
    let cubes: Vec<Cube> =
        (0..200).map(|_| Cube::from_sequence(&solver.random_scramble(&mut rng))).collect();

    for (target, millis) in [(21, 1000), (20, 1000), (0, 100), (0, 250)] {
        let limits = Limits { target, time: Duration::from_millis(millis) };
        let mut times: Vec<Duration> = Vec::new();
        let mut turns = 0;
        for c in &cubes {
            let solution = solver.solve(c, limits);
            turns += solution.turns.len();
            times.push(solution.elapsed);
        }
        times.sort();
        println!(
            "target {target:>2}, limit {millis:>4} ms: {:.2} turns, median {:.1?}, 95% {:.1?}",
            turns as f64 / cubes.len() as f64,
            times[times.len() / 2],
            times[times.len() * 95 / 100],
        );
    }

    let started = Instant::now();
    let total: usize = cubes
        .iter()
        .flat_map(method::plan)
        .map(|step| step.turns.iter().filter(|t| !t.is_whole_cube()).count())
        .sum();
    println!(
        "layer by layer: {:.1} turns, {:.2?} per plan",
        total as f64 / cubes.len() as f64,
        started.elapsed() / cubes.len() as u32,
    );
}
