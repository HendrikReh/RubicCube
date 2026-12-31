//! Solving: setting up a position, timing, and letting the computer do it.

#[cfg(test)]
mod tests;

use crate::coach::Coach;
use crate::frame::Frame;
use crate::playback::Playback;
use crate::puzzle::{By, Puzzle, TurnBegan, TurnFinished};
use crate::save::{Save, Solver as SolvedBy, Speed};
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

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        use crate::{playback, timing};
        app.init_resource::<Game>()
            .init_resource::<Jobs>()
            .init_resource::<Playback>()
            .add_message::<timing::Slept>()
            .add_systems(Update, timing::interruptions.in_set(Frame::Interrupt))
            .add_systems(Update, collect_jobs.in_set(Frame::Jobs))
            .add_systems(Update, playback::play.in_set(Frame::Playback))
            .add_systems(
                Update,
                (playback::track_starts, follow).chain().in_set(Frame::Completion),
            );
    }
}

/// Building the tables takes a moment, so it happens once, in the background.
pub static SOLVER: LazyLock<Solver> = LazyLock::new(crate::platform::solver);

use gameplay::{Completion, ComputerClock, ComputerTimes, PaceClass, Request, Requests, Work};
pub use gameplay::{Method, Phase, Setup};

/// Target zero spends the soft budget looking for improvements on an unsolved cube.
pub const SHORT_SOLUTION_LIMITS: Limits = Limits { target: 0, time: Duration::from_millis(100) };

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub solver: SolvedBy,
    pub elapsed: Duration,
    pub moves: u32,
    pub place: Option<usize>,
    pub exclusion: Option<&'static str>,
    pub computer: Option<ComputerTimes>,
}

impl From<Speed> for PaceClass {
    fn from(speed: Speed) -> Self {
        match speed {
            Speed::Slow => Self::Slow,
            Speed::Normal => Self::Normal,
            Speed::Fast => Self::Fast,
        }
    }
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
    /// Worker-only diagnostic, distinct from the user-visible search interval.
    pub thinking: Option<Duration>,
    computer: Option<ComputerClock>,
    pub now: Duration,
    place: Option<usize>,
}

impl Game {
    pub fn phase(&self) -> Phase {
        self.session.phase()
    }

    pub fn exclusion(&self) -> Option<&'static str> {
        use gameplay::Reason;
        if self.session.setup().board().is_none() {
            return Some("Free play has no score board.");
        }
        Some(match self.session.disqualification()? {
            Reason::Undo => "Unranked · You used Undo.",
            Reason::Hint => "Unranked · You asked for a hint.",
            Reason::Demonstration => "Unranked · The coach showed a step.",
            Reason::Takeover => "Unranked · The computer took over a started solve.",
            Reason::Pause => "Unranked · Playback was paused.",
            Reason::Step => "Unranked · You stepped through the solution.",
            Reason::Interruption => "Unranked · The Mac went to sleep.",
            Reason::IncompleteSetup => "Unranked · Setup was interrupted.",
        })
    }

    pub fn outcome(&self, result: Completion) -> Outcome {
        Outcome {
            solver: solver(result.method),
            elapsed: result.elapsed,
            moves: result.moves,
            place: self.place,
            exclusion: self.exclusion(),
            computer: self.computer_times(),
        }
    }

    pub fn start_computer(&mut self, speed: Speed) {
        self.clear_presentation();
        self.computer = Some(ComputerClock::new(speed.into()));
    }

    pub fn observe_speed(&mut self, speed: Speed) {
        if matches!(self.phase(), Phase::Computing(_) | Phase::Playing(_) | Phase::Paused(_))
            && let Some(clock) = &mut self.computer
        {
            clock.speed_changed(speed.into());
        }
    }

    pub fn computer_times(&self) -> Option<ComputerTimes> {
        let Phase::Done(result) = self.phase() else { return None };
        self.computer?.times(result)
    }

    pub fn accepts_turns(&self, coach: &Coach) -> bool {
        !coach.blocks_turns() && self.session.accepts_turns()
    }

    pub fn reading(&self) -> Duration {
        self.session.elapsed(self.now)
    }
    /// A solver can still be waiting for the last player turn when the worker
    /// slot is empty. Scripts and headless tests must wait across that frame.
    #[cfg(any(test, feature = "script"))]
    pub fn settled(&self, puzzle: &Puzzle, jobs: &Jobs, coach: &Coach) -> bool {
        puzzle.is_idle()
            && !jobs.is_busy()
            && Work::pending(&self.session).is_none()
            && !self.session.playing()
            && !coach.showing()
    }

    pub fn clock_runs(&self) -> bool {
        self.session.running()
    }

    pub fn clear_presentation(&mut self) {
        self.thinking = None;
        self.computer = None;
        self.place = None;
    }

    pub fn reset_view(&mut self, puzzle: &mut Puzzle, playback: &mut Playback, cube: Cube) {
        puzzle.reset(cube);
        playback.clear();
        self.clear_presentation();
    }

    pub fn abandon(&mut self) {
        self.session.stop();
        self.clear_presentation();
    }
}

/// Exactly one setup or solution worker can own the current position.
#[derive(Resource, Default)]
pub struct Jobs {
    requests: Requests,
    active: Option<Job>,
}

enum Found {
    Setup(cube::Rot, Vec<Turn>),
    Turns(Vec<Turn>, Duration),
    Steps(Vec<method::Step>, Duration),
}

impl Jobs {
    pub fn is_busy(&self) -> bool {
        self.active.is_some()
    }

    pub fn cancel(&mut self) {
        self.requests.cancel();
        #[cfg(feature = "profiling")]
        let stopped = self.active.as_ref().map(|job| job.stop.signal());
        self.active = None;
        #[cfg(feature = "profiling")]
        if let Some(time) = stopped {
            crate::profile::detached(time);
        }
    }

    fn poll(
        &mut self,
        session: &gameplay::Session,
        cube: &Cube,
    ) -> Option<(Request, Result<Found, SolveError>)> {
        let frame = cube.orientation();
        if self.active.is_none() || !self.requests.current(session, frame) {
            self.cancel();
            let request = self.requests.start(session, frame)?;
            let input = cube.clone();
            self.active =
                Some(spawn_job(request, move |cancel| run(request.work(), &input, cancel)));
            // A fast worker must not finish a solve on the very timestamp
            // that issued it. Poll solutions from the next update onward.
            if matches!(request.work(), Work::Solve(_)) {
                return None;
            }
        }
        let job = self.active.as_mut()?;
        let (request, result) = block_on(poll_once(&mut job.task))?;
        self.active = None;
        self.requests.consume(request, session, frame).then_some((request, result))
    }
}

// A task can be running synchronous CPU work when Bevy drops its future.
// Signal the workers before releasing the task handle.
struct Job {
    #[cfg(feature = "profiling")]
    stop: crate::profile::Stop,
    cancel: Cancellation,
    task: Task<(Request, Result<Found, SolveError>)>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn spawn_job(
    request: Request,
    work: impl FnOnce(&Cancellation) -> Result<Found, SolveError> + Send + 'static,
) -> Job {
    let pool = AsyncComputeTaskPool::get();
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    #[cfg(feature = "profiling")]
    let stop = crate::profile::Stop::spawn();
    #[cfg(feature = "profiling")]
    let worker = stop.clone();
    let job = async move {
        let result = signal.check().and_then(|()| work(&signal));
        #[cfg(feature = "profiling")]
        worker.returned();
        (request, result)
    };
    #[cfg(not(test))]
    let task = pool.spawn(job);
    // Headless tests explicitly tick this executor to control when results arrive.
    #[cfg(test)]
    let task = pool.spawn_local(job);
    Job {
        #[cfg(feature = "profiling")]
        stop,
        cancel,
        task,
    }
}

pub fn warm_up_solver() {
    AsyncComputeTaskPool::get().spawn(async { LazyLock::force(&SOLVER) }).detach();
}

fn run(work: Work, cube: &Cube, cancel: &Cancellation) -> Result<Found, SolveError> {
    let mut rng = fastrand::Rng::new();
    Ok(match work {
        Work::Prepare(Setup::Free) => Found::Setup(cube::Rot::IDENTITY, Vec::new()),
        Work::Prepare(Setup::Random) => {
            Found::Setup(cube::Rot::IDENTITY, SOLVER.random_scramble(&mut rng, cancel)?)
        }
        Work::Prepare(Setup::Pattern(pattern)) => {
            Found::Setup(cube::Rot::IDENTITY, pattern.turns())
        }
        Work::Prepare(Setup::Practice { stage, .. }) => {
            let position = method::practice_position(
                stage,
                || Ok(Cube::from_sequence(&SOLVER.random_scramble(&mut rng, cancel)?)),
                cancel,
            )?;
            let limits = Limits { target: 21, time: Duration::from_millis(100) };
            let solution = SOLVER.solve(&position, limits, cancel)?;
            Found::Setup(position.orientation(), inverse_sequence(&solution.turns))
        }
        Work::Solve(Method::Shortest) => {
            let solution = SOLVER.solve(cube, SHORT_SOLUTION_LIMITS, cancel)?;
            Found::Turns(solution.turns, solution.elapsed)
        }
        Work::Solve(Method::LayerByLayer) => {
            let started = std::time::Instant::now();
            let steps = method::plan(cube, cancel)?;
            Found::Steps(steps, started.elapsed())
        }
    })
}

/// Check the response against the requested operation before publishing it.
fn publish(
    request: Request,
    found: Found,
    now: Duration,
    game: &mut Game,
    puzzle: &mut Puzzle,
    playback: &mut Playback,
) -> Result<(), SolveError> {
    let mut candidate = Playback::default();
    let thinking = match (request.work(), found) {
        (Work::Prepare(setup), Found::Setup(frame, turns)) => {
            let start = Cube::solved().reoriented(&frame);
            let mut end = start.clone();
            end.apply_all(&turns);
            match setup {
                Setup::Practice { stage, .. } if method::current_stage(&end) != Some(stage) => {
                    return Err(SolveError::InvalidPlan);
                }
                Setup::Random | Setup::Pattern(_)
                    if end.is_solved() || frame != cube::Rot::IDENTITY =>
                {
                    return Err(SolveError::InvalidSolution);
                }
                _ => {}
            }
            game.session
                .prepared(request.position(), &start, turns)
                .map_err(|_| SolveError::InvalidSolution)?;
            playback.clear();
            puzzle.reset(start);
            for &turn in game.session.scramble() {
                puzzle.push(turn, By::Setup);
            }
            return Ok(());
        }
        (Work::Solve(Method::Shortest), Found::Turns(turns, thinking)) => {
            candidate.load_turns(turns);
            thinking
        }
        (Work::Solve(Method::LayerByLayer), Found::Steps(steps, thinking)) => {
            method::validate_plan(&puzzle.cube, &steps)?;
            candidate.load_plan(steps);
            thinking
        }
        _ => return Err(SolveError::InvalidSolution),
    };
    if !candidate.solves(&puzzle.cube) {
        return Err(SolveError::InvalidSolution);
    }
    game.session.loaded(request.position()).map_err(|_| SolveError::InvalidSolution)?;
    let elapsed = game.session.elapsed(now);
    let clock = game.computer.as_mut().ok_or(SolveError::InvalidSolution)?;
    clock.published(elapsed);
    game.thinking = Some(thinking);
    *playback = candidate;
    Ok(())
}

/// Wait for the last player turn before taking the search snapshot. A setup
/// replaces any old motion and can start immediately.
fn collect_jobs(
    time: Res<Time<Real>>,
    mut jobs: ResMut<Jobs>,
    mut game: ResMut<Game>,
    mut puzzle: ResMut<Puzzle>,
    mut playback: ResMut<Playback>,
) {
    let ready = match Work::pending(&game.session) {
        Some(Work::Prepare(_)) => true,
        Some(Work::Solve(_)) => puzzle.is_idle(),
        None => false,
    };
    if !ready {
        if jobs.is_busy() {
            jobs.cancel();
        }
        return;
    }
    let Some((request, result)) = jobs.poll(&game.session, &puzzle.cube) else { return };
    if let Err(error) = result.and_then(|found| {
        publish(request, found, time.elapsed(), &mut game, &mut puzzle, &mut playback)
    }) {
        warn!("Discarding {:?}: {error}", request.work());
        playback.clear();
        game.abandon();
    }
}

/// Deliver motion acknowledgements in order, even when several settle together.
fn follow(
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
    let previous = game.session.inspection_seconds(game.now);
    let first =
        began.read().filter(|t| t.by == By::Player && !t.turn.is_whole_cube()).map(|t| t.at).min();
    if first.is_some() || matches!(game.phase(), Phase::Inspecting { .. }) {
        game.session.tick(now, first);
    }
    let mut layer_settled = false;
    if let Some(whole @ 1..=3) = game.session.inspection_seconds(now)
        && previous != Some(whole)
    {
        sounds.write(Sound::Tick);
    }

    for TurnFinished { id, turn, by } in finished.read() {
        layer_settled |= !turn.is_whole_cube();
        let result = match by {
            By::Setup => game.session.setup_turn(*turn),
            By::Player | By::Undo => {
                if playback.is_loaded() {
                    playback.clear();
                    game.clear_presentation();
                }
                game.session.player_turn(*turn)
            }
            By::Computer if playback.is_loaded() => {
                if !playback.finish(*id) {
                    continue;
                }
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

    // A queued rotation may still be moving after the solving layer.
    // Hold that frame's reading until the board can be checked at rest.
    // A subsequent layer resumes the same uninterrupted clock.
    let rotation_tail = game.phase() == Phase::Solving && !layer_settled && puzzle.cube.is_solved();
    if !rotation_tail && (game.clock_runs() || matches!(game.phase(), Phase::Inspecting { .. })) {
        game.now = now;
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
            if !puzzle.cube.is_solved() {
                warn!("Discarding a demonstration that ended on an unsolved cube");
                playback.clear();
            }
            game.abandon();
            return;
        }
        _ => return,
    }
    let settled_at = if rotation_tail { game.now } else { now };
    let Ok(result) = game.session.finish(&puzzle.cube, settled_at) else {
        warn!("Playback ended before the cube was solved");
        playback.clear();
        game.abandon();
        return;
    };
    let solver = solver(result.method);
    let timing = game.computer_times();
    game.place = save.record_completion(result, timing, crate::save::now());
    let record = game.place == Some(1) && solver == SolvedBy::Human;
    sounds.write(if record { Sound::Record } else { Sound::Solved });
    puzzle.forget_history();
}
