//! See docs/engine-profiling.md. JSON Lines on stdout, no app or player data.

use cube::method::{self, Stage};
use cube::profiling::{Search, Stats};
use cube::{Cancellation, Cube, Limits, SolveError, Solver, inverse_sequence, move_count};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const SEED: u64 = 42;
const SETUP: Limits = Limits { target: 21, time: Duration::from_millis(100) };

#[derive(Default)]
struct Row {
    sample: usize,
    policy: usize,
    stage: usize,
    budget_ms: u64,
    elapsed: Duration,
    solution: Duration,
    cancel: Option<Duration>,
    moves: usize,
    stats: Stats,
}

impl Row {
    fn json(&self, kind: &'static str) -> String {
        let optional = |d: Option<Duration>| d.map_or("null".into(), |d| d.as_nanos().to_string());
        let s = self.stats;
        format!(
            concat!(
                r#"{{"schema":1,"kind":"{}","seed":{},"sample":{},"policy":{},"budget_ms":{},"stage":{},"#,
                r#""searches":{},"retries":{},"workers":{},"nodes":{},"moves":{},"overruns":{},"#,
                r#""elapsed_ns":{},"solution_ns":{},"dispatch_ns":{},"search_ns":{},"first_ns":{},"#,
                r#""drain_ns":{},"join_ns":{},"validation_ns":{},"cancel_ns":{}}}"#,
            ),
            kind,
            SEED,
            self.sample,
            self.policy,
            self.budget_ms,
            self.stage,
            s.searches,
            s.searches.saturating_sub(2),
            s.workers,
            s.nodes,
            self.moves,
            s.overruns,
            self.elapsed.as_nanos(),
            self.solution.as_nanos(),
            s.dispatch.as_nanos(),
            s.search.as_nanos(),
            optional(s.first),
            s.drain.as_nanos(),
            s.join.as_nanos(),
            s.validation.as_nanos(),
            optional(self.cancel),
        )
    }

    fn emit(&self, kind: &'static str) {
        println!("{}", self.json(kind));
    }
}

// Alternate which configuration goes first for each paired input.
fn policies(sample: usize) -> [usize; 2] {
    if sample.is_multiple_of(2) { [6, 3] } else { [3, 6] }
}

fn request(solver: &Solver, policy: usize) -> Search<'_> {
    let search = Search::new(solver);
    match policy {
        6 => search,
        3 => search.forward_only(),
        _ => unreachable!(),
    }
}

fn setup(
    mut search: Search<'_>,
    rng: &mut fastrand::Rng,
    stage: Option<Stage>,
    row: &mut Row,
) -> Result<Cube, SolveError> {
    let cancel = Cancellation::default();
    let start = Instant::now();
    if let Some(stage) = stage {
        let position = method::practice_position(
            stage,
            || Ok(Cube::from_sequence(&search.random_scramble(rng, &cancel)?)),
            &cancel,
        )?;
        let solution = search.solve(&position, SETUP, &cancel)?;
        let mut replay = Cube::solved().reoriented(&position.orientation());
        let turns = inverse_sequence(&solution.turns);
        row.elapsed = start.elapsed();
        row.solution = solution.elapsed;
        row.stage = stage.number();
        row.moves = move_count(&turns);
        row.stats = search.stats;
        replay.apply_all(&turns);
        assert_eq!(replay.facelets(), position.facelets());
        assert_eq!(method::current_stage(&position), Some(stage));
        Ok(position)
    } else {
        let turns = search.random_scramble(rng, &cancel)?;
        row.elapsed = start.elapsed();
        row.moves = move_count(&turns);
        row.stats = search.stats;
        Ok(Cube::from_sequence(&turns))
    }
}

fn paired_setup(
    solver: &Solver,
    sample: usize,
    rng: &mut fastrand::Rng,
    stage: Option<Stage>,
) -> Result<Cube, SolveError> {
    let [a, b] = policies(sample);
    let mut left = Row { sample, policy: a, budget_ms: 100, ..Row::default() };
    let mut right = Row { sample, policy: b, budget_ms: 100, ..Row::default() };
    let first = setup(request(solver, a), &mut rng.clone(), stage, &mut left)?;
    let second = setup(request(solver, b), rng, stage, &mut right)?;
    assert_eq!(first.facelets(), second.facelets());
    assert_eq!(left.stats.searches, right.stats.searches);
    let kind = if stage.is_some() { "practice" } else { "random" };
    left.emit(kind);
    right.emit(kind);
    Ok(if a == 6 { first } else { second })
}

fn plan(cube: &Cube, sample: usize) -> Result<(), SolveError> {
    let cancel = Cancellation::default();
    let start = Instant::now();
    let steps = method::plan(cube, &cancel)?;
    let elapsed = start.elapsed();
    let replay = Instant::now();
    method::validate_plan(cube, &steps)?;
    let stats = Stats { validation: replay.elapsed(), ..Stats::default() };
    let moves = move_count(steps.iter().flat_map(|step| &step.turns));
    Row { sample, elapsed, stats, moves, ..Row::default() }.emit("plan");
    Ok(())
}

fn solve(
    mut search: Search<'_>,
    cube: &Cube,
    limits: Limits,
    mut row: Row,
) -> Result<Row, SolveError> {
    let cancel = Cancellation::default();
    let start = Instant::now();
    let solution = search.solve(cube, limits, &cancel)?;
    row.elapsed = start.elapsed();
    row.solution = solution.elapsed;
    row.moves = move_count(&solution.turns);
    row.stats = search.stats;
    solution.validate(cube)?;
    Ok(row)
}

fn cancellation(
    solver: &Solver,
    cube: &Cube,
    limits: Limits,
    policy: usize,
    sample: usize,
    overlap: bool,
) -> Result<(), SolveError> {
    let row =
        || Row { sample, policy, budget_ms: limits.time.as_millis() as u64, ..Row::default() };
    let cancel = Cancellation::default();
    let (sender, receiver) = mpsc::channel();
    let await_entry = || receiver.recv_timeout(Duration::from_secs(5)).expect("worker entry");
    thread::scope(|scope| {
        let old = scope.spawn(|| {
            let mut search = request(solver, policy).notify_start(&sender);
            let start = Instant::now();
            let result = search.solve(cube, limits, &cancel);
            let end = Instant::now();
            assert_eq!(result.unwrap_err(), SolveError::Cancelled);
            (end, Row { elapsed: end - start, stats: search.stats, ..row() })
        });
        await_entry();
        let replacement = overlap.then(|| {
            let handle = scope.spawn(|| {
                solve(request(solver, policy).notify_start(&sender), cube, limits, row())
            });
            await_entry();
            handle
        });
        thread::sleep(Duration::from_millis(2));
        let sent = Instant::now();
        cancel.cancel();
        let (end, mut cancelled) = old.join().unwrap();
        cancelled.cancel = Some(end - sent);
        if let Some(handle) = replacement {
            handle.join().unwrap()?.emit("replacement");
        }
        cancelled.emit(if overlap { "overlap" } else { "cancel" });
        Ok(())
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut count = |default| args.next().map_or(Ok(default), |s| s.parse::<usize>());
    let (positions, cycles, cancellations) = (count(200)?, count(30)?, count(20)?);
    if args.next().is_some()
        || !(1..=1000).contains(&positions)
        || cycles > 1000
        || cancellations > 1000
    {
        return Err(
            "engine_profile [positions 1..1000] [cycles 0..1000] [cancellations 0..1000]".into()
        );
    }
    let start = Instant::now();
    let solver = Solver::new();
    Row { elapsed: start.elapsed(), ..Row::default() }.emit("tables");

    let mut rng = fastrand::Rng::with_seed(SEED);
    let cubes = (0..positions)
        .map(|i| paired_setup(&solver, i, &mut rng, None))
        .collect::<Result<Vec<_>, _>>()?;
    for i in 0..cycles {
        for stage in Stage::ALL {
            paired_setup(&solver, i, &mut rng, Some(stage))?;
        }
    }
    for (sample, cube) in cubes.iter().enumerate() {
        plan(cube, sample)?;
    }
    for budget_ms in [100, 250] {
        let limits = Limits { target: 0, time: Duration::from_millis(budget_ms) };
        for (sample, cube) in cubes.iter().enumerate() {
            for policy in policies(sample) {
                let row = Row { sample, policy, budget_ms, ..Row::default() };
                solve(request(&solver, policy), cube, limits, row)?.emit("search");
            }
        }
        for sample in 0..cancellations {
            let cube = &cubes[sample % positions];
            for policy in policies(sample) {
                for overlap in [false, true] {
                    cancellation(&solver, cube, limits, policy, sample, overlap)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_json_line() {
        let row = Row { cancel: Some(Duration::from_nanos(42)), ..Row::default() };
        assert_eq!(
            row.json("cancel"),
            concat!(
                r#"{"schema":1,"kind":"cancel","seed":42,"sample":0,"policy":0,"budget_ms":0,"stage":0,"#,
                r#""searches":0,"retries":0,"workers":0,"nodes":0,"moves":0,"overruns":0,"#,
                r#""elapsed_ns":0,"solution_ns":0,"dispatch_ns":0,"search_ns":0,"first_ns":null,"#,
                r#""drain_ns":0,"join_ns":0,"validation_ns":0,"cancel_ns":42}"#,
            )
        );
    }
}
