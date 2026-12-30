//! Prints the step-by-step solution of a random cube:
//! `cargo run --release -p cube --example explain -- [seed]`

use cube::*;

fn main() -> Result<(), SolveError> {
    let cancel = Cancellation::default();
    let seed = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let scramble = Solver::new().random_scramble(&mut fastrand::Rng::with_seed(seed), &cancel)?;
    println!("scramble: {}\n", format_sequence(&scramble));
    let mut stage = None;
    for step in method::plan(&Cube::from_sequence(&scramble), &cancel)? {
        if stage != Some(step.stage) {
            stage = Some(step.stage);
            println!("{}. {}", step.stage.number(), step.stage.title());
        }
        println!("   {:<42} {}", format_sequence(&step.turns), step.text);
    }
    Ok(())
}
