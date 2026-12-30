//! Solving: setting up a position, timing, and letting the computer do it.

#[cfg(test)]
mod tests;

use crate::coach::Coach;
use crate::playback::Playback;
use crate::puzzle::{By, Puzzle, TurnBegan, TurnFinished};
use crate::save::{Entry, Save, Solver as SolvedBy, now};
use crate::sound::Sound;
use crate::view::Hand;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::time::Real;
use cube::method::{self, Stage};
use cube::{Cancellation, Cube, Limits, Pattern, Rot, SolveError, Solver, Turn, inverse_sequence};
use std::sync::LazyLock;
use std::time::Duration;

/// Building the tables takes a moment, so it happens once, in the background.
static SOLVER: LazyLock<Solver> = LazyLock::new(Solver::new);

pub const INSPECTION_SECONDS: f32 = 15.0;

/// Target zero spends the soft budget looking for improvements on an unsolved cube.
pub const SHORT_SOLUTION_LIMITS: Limits = Limits { target: 0, time: Duration::from_millis(100) };

/// Where the current position came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// Turned freely from the solved cube.
    Free,
    Random,
    Pattern(&'static Pattern),
    /// A position in which this stage of the method comes next. The coach guides
    /// through that stage only, or from there to the end.
    Practice {
        stage: Stage,
        only: bool,
    },
}

impl Setup {
    /// Key of the high score list, for positions that have one.
    pub fn board(self) -> Option<&'static str> {
        match self {
            Setup::Random => Some("random"),
            Setup::Pattern(pattern) => Some(pattern.id),
            Setup::Free | Setup::Practice { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Shortest,
    LayerByLayer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub solver: SolvedBy,
    pub seconds: f32,
    pub moves: u32,
    /// Place on the high score list, from 1.
    pub place: Option<usize>,
    /// Help was used, so the result does not count.
    pub assisted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    /// Nothing is being timed.
    #[default]
    Idle,
    /// Waiting for a starting position to be worked out.
    Preparing,
    /// The setup turns are being made.
    Mixing,
    /// Looking at the position before the clock starts by itself.
    Inspecting {
        left: f32,
    },
    /// The clock starts with the first turn.
    Ready,
    /// The user is solving against the clock.
    Solving,
    /// The computer is looking for a solution.
    Computing,
    /// The computer is making the turns.
    Computer,
    Done(Outcome),
}

/// Runs on real time, so slow frames do not make anyone faster.
#[derive(Clone, Copy, Debug, Default)]
struct Clock {
    started: Option<Duration>,
    reading: f32,
}

#[derive(Resource)]
pub struct Game {
    pub setup: Setup,
    pub phase: Phase,
    /// The setup turns, as shown to the user.
    pub scramble: Vec<Turn>,
    pub moves: u32,
    pub assisted: bool,
    /// How long the solver thought about the current solution.
    pub thinking: Option<Duration>,
    /// The computer is making turns, so the user cannot.
    pub locked: bool,
    method: Method,
    history: Vec<Turn>,
    clock: Clock,
    last_beep: i32,
}

impl Default for Game {
    fn default() -> Self {
        Game {
            setup: Setup::Free,
            phase: Phase::Idle,
            scramble: Vec::new(),
            moves: 0,
            assisted: false,
            thinking: None,
            locked: false,
            method: Method::Shortest,
            history: Vec::new(),
            clock: Clock::default(),
            last_beep: 0,
        }
    }
}

impl Game {
    pub fn accepts_turns(&self) -> bool {
        !self.locked
            && matches!(
                self.phase,
                Phase::Idle
                    | Phase::Inspecting { .. }
                    | Phase::Ready
                    | Phase::Solving
                    | Phase::Done(_)
            )
    }

    /// Seconds on the clock.
    pub fn reading(&self) -> f32 {
        self.clock.reading
    }

    pub fn clock_runs(&self) -> bool {
        self.clock.started.is_some()
    }

    pub fn can_undo(&self, puzzle: &Puzzle) -> bool {
        self.accepts_turns()
            && !puzzle.is_held()
            && (puzzle.has_pending_player_turn() || !self.history.is_empty())
    }

    pub fn method(&self) -> Method {
        self.method
    }

    pub fn rename(&mut self, by: &Rot) {
        for turn in &mut self.history {
            *turn = turn.rotated(by);
        }
    }

    /// Back to a cube nobody has touched, held in the given way.
    pub fn reset(&mut self, puzzle: &mut Puzzle, playback: &mut Playback, cube: Cube) {
        puzzle.reset(cube);
        playback.clear();
        *self = Game::default();
    }

    pub fn undo(&mut self, puzzle: &mut Puzzle) {
        if !self.can_undo(puzzle) {
            return;
        }
        if !puzzle.undo_pending() {
            let Some(turn) = self.history.pop() else { return };
            puzzle.push(turn.inverse(), By::Undo);
        }
        self.assisted = true;
    }

    /// Gives up on what is being solved. The cube stays as it is.
    pub fn abandon(&mut self) {
        *self = Game::default();
    }

    fn start_clock(&mut self, at: Duration) {
        self.clock = Clock { started: Some(at), reading: 0.0 };
    }

    fn stop_clock(&mut self) -> f32 {
        self.clock.started = None;
        self.clock.reading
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
    cancel: Cancellation,
    task: Task<Result<T, SolveError>>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn spawn_job<T: Send + 'static>(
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
    Job { cancel, task }
}

pub fn warm_up_solver() {
    AsyncComputeTaskPool::get().spawn(async { LazyLock::force(&SOLVER) }).detach();
}

/// Works out a starting position; [`collect_jobs`] then has it set up.
pub fn begin(setup: Setup, game: &mut Game, jobs: &mut Jobs) {
    jobs.solution = None;
    jobs.position = Some(spawn_job(move |cancel| {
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
    *game = Game { setup, phase: Phase::Preparing, ..default() };
}

/// Lets the computer solve whatever is on the cube.
pub fn solve(method: Method, game: &mut Game, puzzle: &Puzzle, time: &Time<Real>) {
    if puzzle.cube.is_solved() && puzzle.is_idle() {
        return;
    }
    // Only an untouched starting position counts as the computer's own solve.
    let untouched = matches!(game.phase, Phase::Ready | Phase::Inspecting { .. });
    game.assisted |= !untouched || game.setup.board().is_none();
    game.method = method;
    game.moves = 0;
    game.thinking = None;
    game.phase = Phase::Computing;
    game.start_clock(time.elapsed());
}

/// Starts the search once the last turn has come to rest, and picks up results.
pub fn collect_jobs(
    mut jobs: ResMut<Jobs>,
    mut game: ResMut<Game>,
    mut puzzle: ResMut<Puzzle>,
    mut playback: ResMut<Playback>,
) {
    // A reset, lesson or demo can replace setup before its worker returns.
    if game.phase != Phase::Preparing {
        jobs.position = None;
    } else if let Some(task) = &mut jobs.position
        && let Some(result) = block_on(poll_once(&mut task.task))
    {
        jobs.position = None;
        playback.clear();
        let (start, turns) = match result {
            Ok(data) => data,
            Err(error) => {
                warn!("Setup stopped: {error}");
                game.abandon();
                return;
            }
        };
        puzzle.reset(start);
        for &turn in &turns {
            puzzle.push(turn, By::Setup);
        }
        game.scramble = turns;
        game.phase = Phase::Mixing;
    }

    if game.phase == Phase::Computing && jobs.solution.is_none() && puzzle.is_idle() {
        let cube = puzzle.cube.clone();
        let method = game.method;
        jobs.solution = Some(spawn_job(move |cancel| {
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
    if game.phase != Phase::Computing {
        jobs.solution = None;
    } else if let Some(task) = &mut jobs.solution
        && let Some(result) = block_on(poll_once(&mut task.task))
    {
        jobs.solution = None;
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
        game.phase = Phase::Computer;
    }
}

/// Moves from phase to phase as turns come in.
pub fn follow(
    time: Res<Time<Real>>,
    hand: Res<Hand>,
    puzzle: Res<Puzzle>,
    mut playback: ResMut<Playback>,
    mut finished: MessageReader<TurnFinished>,
    mut began: MessageReader<TurnBegan>,
    mut game: ResMut<Game>,
    mut save: ResMut<Save>,
    mut coach: ResMut<Coach>,
    mut sounds: MessageWriter<Sound>,
) {
    // The clock starts when a layer starts to move, not when it arrives.
    let first_turn = began.read().any(|t| t.by == By::Player && !t.turn.is_whole_cube())
        || matches!(*hand, Hand::Turning { .. });
    let mut out_of_time = false;
    if let Phase::Inspecting { left } = &mut game.phase {
        *left -= time.delta_secs();
        out_of_time = *left <= 0.0;
        let whole = left.ceil() as i32;
        if whole <= 3 && whole > 0 && whole != game.last_beep {
            game.last_beep = whole;
            sounds.write(Sound::Tick);
        }
    }
    if matches!(game.phase, Phase::Ready | Phase::Inspecting { .. })
        && !coach.is_guiding()
        && (first_turn || out_of_time)
    {
        game.phase = Phase::Solving;
        game.start_clock(time.elapsed());
    }

    for TurnFinished { turn, by } in finished.read() {
        // A layer from the previous board may settle while its replacement loads.
        if game.phase == Phase::Preparing {
            continue;
        }
        match by {
            By::Player | By::Undo => {
                let moves = cube::move_count([turn]) as u32;
                if moves != 0 {
                    // A turn and Solve can arrive together, before the clock starts.
                    if game.phase == Phase::Computing {
                        game.assisted = true;
                    }
                    game.moves += moves;
                }
                if *by == By::Player {
                    game.history.push(*turn);
                }
                if matches!(game.phase, Phase::Done(_)) {
                    game.phase = Phase::Idle;
                    game.setup = Setup::Free;
                }
            }
            // Taken from the player, which can also step back.
            By::Computer if game.phase == Phase::Computer => {
                game.moves = playback.turns_done() as u32
            }
            By::Computer | By::Setup => {}
        }
    }

    if game.phase == Phase::Computer && !playback.playing && !playback.is_finished() {
        // Paused to read or to step through, so the clock waits as well.
        if let Some(started) = &mut game.clock.started {
            *started += time.delta();
        }
    }
    if let Some(started) = game.clock.started {
        game.clock.reading = time.elapsed().saturating_sub(started).as_secs_f32();
    }

    match game.phase {
        Phase::Mixing if puzzle.is_idle() => {
            game.phase = match game.setup {
                Setup::Free => Phase::Idle,
                Setup::Practice { stage, only } => {
                    coach.start_solve(only.then_some(stage));
                    Phase::Idle
                }
                _ if save.settings.inspection => Phase::Inspecting { left: INSPECTION_SECONDS },
                _ => Phase::Ready,
            };
        }
        Phase::Solving if puzzle.is_idle() && puzzle.cube.is_solved() => {
            finish(SolvedBy::Human, &mut game, &mut save, &mut sounds);
        }
        Phase::Computer if playback.is_finished() && puzzle.is_idle() => {
            if !puzzle.cube.is_solved() {
                warn!("Playback ended before the cube was solved");
                playback.clear();
                game.abandon();
                return;
            }
            let solver = match game.method {
                Method::Shortest => SolvedBy::Shortest,
                Method::LayerByLayer => SolvedBy::LayerByLayer,
            };
            finish(solver, &mut game, &mut save, &mut sounds);
        }
        _ => {}
    }
}

fn finish(solver: SolvedBy, game: &mut Game, save: &mut Save, sounds: &mut MessageWriter<Sound>) {
    let seconds = game.stop_clock();
    let (moves, assisted) = (game.moves, game.assisted);
    let place = match game.setup.board() {
        Some(board) if !assisted => save.record(board, Entry { seconds, moves, solver, at: now() }),
        _ => None,
    };
    let record = place == Some(1) && solver == SolvedBy::Human;
    sounds.write(if record { Sound::Record } else { Sound::Solved });
    game.history.clear();
    game.phase = Phase::Done(Outcome { solver, seconds, moves, place, assisted });
}
