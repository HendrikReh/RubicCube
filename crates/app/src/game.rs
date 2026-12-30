//! Solving: setting up a position, timing, and letting the computer do it.

#[cfg(test)]
mod tests;

use crate::coach::Coach;
use crate::playback::Playback;
use crate::puzzle::{By, Puzzle, TurnBegan, TurnFinished};
use crate::save::{Entry, Save, Solver as SolvedBy};
use crate::sound::Sound;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::time::Real;
use cube::method;
#[cfg(test)]
use cube::method::Stage;
use cube::{Cancellation, Cube, Limits, SolveError, Solver, Turn, inverse_sequence};
use std::sync::LazyLock;
use std::time::Duration;

/// Building the tables takes a moment, so it happens once, in the background.
static SOLVER: LazyLock<Solver> = LazyLock::new(Solver::new);

use gameplay::{Completion, PositionId, Reason};
pub use gameplay::{Method, Phase, Setup};

/// Target zero spends the soft budget looking for improvements on an unsolved cube.
pub const SHORT_SOLUTION_LIMITS: Limits = Limits { target: 0, time: Duration::from_millis(100) };

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub solver: SolvedBy,
    pub elapsed: Duration,
    pub moves: u32,
    pub place: Option<usize>,
    pub assisted: bool,
}

fn solver(method: Option<Method>) -> SolvedBy {
    match method {
        None => SolvedBy::Human,
        Some(Method::Shortest) => SolvedBy::Shortest,
        Some(Method::LayerByLayer) => SolvedBy::LayerByLayer,
    }
}

/// Presentation details and Bevy input guards around the domain session.
#[derive(Resource, Default)]
pub struct Game {
    pub session: gameplay::Session,
    pub thinking: Option<Duration>,
    pub locked: bool,
    pub now: Duration,
    place: Option<usize>,
    last_beep: u64,
}

impl Game {
    pub fn phase(&self) -> Phase {
        self.session.phase()
    }

    pub fn outcome(&self, result: Completion) -> Outcome {
        Outcome {
            solver: solver(result.method),
            elapsed: result.elapsed,
            moves: result.moves,
            place: self.place,
            assisted: result.board.is_none(),
        }
    }

    pub fn accepts_turns(&self) -> bool {
        !self.locked && self.session.accepts_turns()
    }

    pub fn reading(&self) -> Duration {
        self.session.elapsed(self.now)
    }
    pub fn clock_runs(&self) -> bool {
        self.session.running()
    }

    pub fn can_undo(&self, puzzle: &Puzzle) -> bool {
        self.accepts_turns() && puzzle.can_undo()
    }

    fn clear_presentation(&mut self) {
        self.thinking = None;
        self.place = None;
        self.last_beep = 0;
        self.locked = false;
    }

    pub fn reset_view(&mut self, puzzle: &mut Puzzle, playback: &mut Playback, cube: Cube) {
        puzzle.reset(cube);
        playback.clear();
        self.clear_presentation();
    }

    pub fn undo(&mut self, puzzle: &mut Puzzle) {
        if self.accepts_turns() && puzzle.undo() {
            self.session.deny(Reason::Undo);
        }
    }

    pub fn abandon(&mut self) {
        self.session.stop();
        self.clear_presentation();
    }
}

/// Work done off the main thread.
#[derive(Resource, Default)]
pub struct Jobs {
    position: Option<Job<(Cube, Vec<Turn>)>>,
    solution: Option<Job<Found>>,
}

enum Found {
    Turns(Vec<Turn>, Duration),
    Steps(Vec<method::Step>, Duration),
}

impl Jobs {
    pub fn is_busy(&self) -> bool {
        self.position.is_some() || self.solution.is_some()
    }
}

// A task can be running synchronous CPU work when Bevy drops its future.
// Signal the workers before releasing the task handle.
struct Job<T> {
    position: PositionId,
    cancel: Cancellation,
    task: Task<Result<T, SolveError>>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn spawn_job<T: Send + 'static>(
    position: PositionId,
    work: impl FnOnce(&Cancellation) -> Result<T, SolveError> + Send + 'static,
) -> Job<T> {
    let pool = AsyncComputeTaskPool::get();
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    let job = async move {
        signal.check()?;
        work(&signal)
    };
    #[cfg(not(test))]
    let task = pool.spawn(job);
    // Headless tests explicitly tick this executor to control when results arrive.
    #[cfg(test)]
    let task = pool.spawn_local(job);
    Job { position, cancel, task }
}

pub fn warm_up_solver() {
    AsyncComputeTaskPool::get().spawn(async { LazyLock::force(&SOLVER) }).detach();
}

/// Works out a starting position; [`collect_jobs`] then has it set up.
pub fn begin(setup: Setup, game: &mut Game, jobs: &mut Jobs) {
    jobs.solution = None;
    game.session.prepare(setup);
    game.clear_presentation();
    jobs.position = Some(spawn_job(game.session.position(), move |cancel| {
        let mut rng = fastrand::Rng::new();
        Ok(match setup {
            Setup::Free => (Cube::solved(), Vec::new()),
            Setup::Random => (Cube::solved(), SOLVER.random_scramble(&mut rng, cancel)?),
            Setup::Pattern(pattern) => (Cube::solved(), pattern.turns()),
            Setup::Practice { stage, .. } => {
                let position = method::practice_position(
                    stage,
                    || Ok(Cube::from_sequence(&SOLVER.random_scramble(&mut rng, cancel)?)),
                    cancel,
                )?;
                let limits = Limits { target: 21, time: Duration::from_millis(100) };
                let solution = SOLVER.solve(&position, limits, cancel)?;
                let start = Cube::solved().reoriented(&position.orientation());
                (start, inverse_sequence(&solution.turns))
            }
        })
    }));
}

/// Starts the search once the last turn has come to rest, and picks up results.
pub fn collect_jobs(
    mut jobs: ResMut<Jobs>,
    mut game: ResMut<Game>,
    mut puzzle: ResMut<Puzzle>,
    mut playback: ResMut<Playback>,
) {
    // A reset, lesson or demo can replace setup before its worker returns.
    if game.phase() != Phase::Preparing {
        jobs.position = None;
    } else if let Some(task) = &mut jobs.position
        && let Some(result) = block_on(poll_once(&mut task.task))
    {
        let requested = task.position;
        jobs.position = None;
        if requested != game.session.position() {
            return;
        }
        playback.clear();
        let (start, turns) = match result {
            Ok(data) => data,
            Err(error) => {
                warn!("Setup stopped: {error}");
                game.abandon();
                return;
            }
        };
        if game.session.prepared(requested, &start, turns).is_err() {
            game.abandon();
            return;
        }
        puzzle.reset(start);
        for &turn in game.session.scramble() {
            puzzle.push(turn, By::Setup);
        }
    }

    if let Phase::Computing(method) = game.phase()
        && jobs.solution.is_none()
        && puzzle.is_idle()
    {
        let cube = puzzle.cube.clone();
        jobs.solution = Some(spawn_job(game.session.position(), move |cancel| {
            Ok(match method {
                Method::Shortest => {
                    let solution = SOLVER.solve(&cube, SHORT_SOLUTION_LIMITS, cancel)?;
                    Found::Turns(solution.turns, solution.elapsed)
                }
                Method::LayerByLayer => {
                    let started = std::time::Instant::now();
                    let steps = method::plan(&cube, cancel)?;
                    Found::Steps(steps, started.elapsed())
                }
            })
        }));
    }
    if !matches!(game.phase(), Phase::Computing(_)) {
        jobs.solution = None;
    } else if let Some(task) = &mut jobs.solution
        && let Some(result) = block_on(poll_once(&mut task.task))
    {
        let requested = task.position;
        jobs.solution = None;
        if requested != game.session.position() {
            return;
        }
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                warn!("Solve stopped: {error}");
                playback.clear();
                game.abandon();
                return;
            }
        };
        let thinking = match found {
            Found::Turns(turns, thinking) => {
                playback.load_turns(turns, true);
                thinking
            }
            Found::Steps(steps, thinking) => {
                playback.load_plan(steps, true);
                thinking
            }
        };
        if !playback.solves(&puzzle.cube) {
            warn!("Discarding a solution that does not solve the current cube");
            playback.clear();
            game.abandon();
            return;
        }
        game.thinking = Some(thinking);
        if game.session.loaded(requested).is_err() {
            playback.clear();
            game.abandon();
        }
    }
}

/// Deliver motion acknowledgements in order, even when several settle together.
pub fn follow(
    time: Res<Time<Real>>,
    mut puzzle: ResMut<Puzzle>,
    mut playback: ResMut<Playback>,
    mut finished: MessageReader<TurnFinished>,
    mut began: MessageReader<TurnBegan>,
    mut game: ResMut<Game>,
    mut save: ResMut<Save>,
    mut coach: ResMut<Coach>,
    mut sounds: MessageWriter<Sound>,
) {
    let now = time.elapsed();
    let first = began
        .read()
        .filter(|t| t.by == By::Player && !t.turn.is_whole_cube())
        .map(|t| t.drag_start.unwrap_or(now))
        .min();
    if first.is_some() || matches!(game.phase(), Phase::Inspecting { .. }) {
        game.session.tick(now, first);
    }
    if game.clock_runs() || matches!(game.phase(), Phase::Inspecting { .. }) {
        game.now = now;
    }
    if let Phase::Inspecting { deadline } = game.phase() {
        let whole = deadline.saturating_sub(now).as_secs_f64().ceil() as u64;
        if (1..=3).contains(&whole) && whole != game.last_beep {
            game.last_beep = whole;
            sounds.write(Sound::Tick);
        }
    }

    for TurnFinished { turn, by } in finished.read() {
        let result = match by {
            By::Setup => game.session.setup_turn(*turn),
            By::Player | By::Undo => game.session.player_turn(*turn),
            By::Computer if playback.is_loaded() => {
                game.session.playback_turn(playback.turns_done() as u32)
            }
            // Coach actions are untimed and never belong to the player's history.
            By::Computer => game.session.uncounted_turn(),
        };
        if result.is_err() && matches!(game.phase(), Phase::Mixing { .. }) {
            puzzle.new_session();
            game.abandon();
        }
    }

    if !puzzle.is_idle() {
        return;
    }
    match game.phase() {
        Phase::Mixing { .. } => {
            if game.session.mixed(&puzzle.cube, now, save.settings.inspection).is_err() {
                game.abandon();
                return;
            }
            game.now = now;
            if let Setup::Practice { stage, only } = game.session.setup() {
                coach.start_solve(only.then_some(stage));
            }
            return;
        }
        Phase::Solving if puzzle.cube.is_solved() => {}
        Phase::Playing(_) | Phase::Paused(_) if playback.is_finished() => {}
        Phase::Demo { .. } if playback.is_finished() => {
            game.abandon();
            return;
        }
        _ => return,
    }
    let Ok(result) = game.session.finish(&puzzle.cube, now) else {
        warn!("Playback ended before the cube was solved");
        playback.clear();
        game.abandon();
        return;
    };
    let solver = solver(result.method);
    game.place = result.board.and_then(|board| {
        save.record(
            board.key(),
            Entry {
                seconds: result.elapsed.as_secs_f32(),
                moves: result.moves,
                solver,
                at: crate::save::now(),
            },
        )
    });
    let record = game.place == Some(1) && solver == SolvedBy::Human;
    sounds.write(if record { Sound::Record } else { Sound::Solved });
    puzzle.forget_history();
}
