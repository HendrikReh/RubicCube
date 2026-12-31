//! Parallel two-phase solver (Kociemba's algorithm).
//!
//! Phase 1 brings the cube into the subgroup ⟨U, D, R2, L2, F2, B2⟩; phase 2
//! finishes inside it. Longer phase-1 paths often allow a shorter total, so the
//! search keeps going until its target length or time limit is reached.
//!
//! Six workers search the same position seen along the three axes, forwards and
//! inverted. They share the best length found so far, so every improvement in
//! one tightens the pruning in all the others.

use crate::contract::{Cancellation, SolveError};
use crate::cubie::{CubieCube, FACE_TURNS, turn_of};
use crate::geometry::{Axis, Rot};
use crate::spatial::Cube;
use crate::turn::{Turn, inverse_sequence};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

const TWISTS: usize = 2187; // 3^7
const FLIPS: usize = 2048; // 2^11
const SLICES: usize = 495; // 12 choose 4
const PERMS_8: usize = 40320; // 8!
const PERMS_4: usize = 24; // 4!

/// Turns that stay inside the phase-2 subgroup: all of U and D, half turns else.
const PHASE_2_TURNS: [usize; 10] = [0, 1, 2, 9, 10, 11, 4, 7, 13, 16];
const PHASE_2_MAX_DEPTH: u8 = 10;
/// Twelve turns always reach the phase-2 subgroup; going further only pays off
/// while there is time left to look for something shorter.
const PHASE_1_MAX_DEPTH: u8 = 20;
const NO_SOLUTION: u8 = u8::MAX;

/// When to stop looking for something shorter.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Stop as soon as a solution of at most this many turns is known.
    pub target: u8,
    /// Stop after this long, but never without a solution.
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { target: 19, time: Duration::from_millis(250) }
    }
}

#[derive(Clone, Debug)]
pub struct Solution {
    /// Face turns in the frame of the cube that was passed in.
    pub turns: Vec<Turn>,
    pub elapsed: Duration,
}

impl Solution {
    /// Replay in the caller's coordinate frame, including any initial rotation.
    pub fn validate(&self, cube: &Cube) -> Result<(), SolveError> {
        let mut replay = cube.clone();
        replay.apply_all(&self.turns);
        if replay.is_solved() { Ok(()) } else { Err(SolveError::InvalidSolution) }
    }
}

/// Move and pruning tables. Building them takes a fraction of a second in an
/// optimised build; create one and share it.
pub struct Solver {
    worker_start: fn(),
    twist_moves: Vec<[u16; 18]>,
    flip_moves: Vec<[u16; 18]>,
    slice_moves: Vec<[u16; 18]>,
    corner_moves: Vec<[u16; 10]>,
    edge_moves: Vec<[u16; 10]>,
    slice_perm_moves: Vec<[u16; 10]>,
    twist_slice: Vec<u8>,
    flip_slice: Vec<u8>,
    twist_flip: Vec<u8>,
    corner_slice: Vec<u8>,
    edge_slice: Vec<u8>,
    solved_slice: u16,
}

impl Default for Solver {
    fn default() -> Self {
        Solver::new()
    }
}

impl Solver {
    pub fn new() -> Solver {
        let all: [CubieCube; 18] = *FACE_TURNS;
        let phase_2: [CubieCube; 10] = PHASE_2_TURNS.map(|m| all[m]);

        let twist_moves = move_table(TWISTS, &all, with_twist, twist_of);
        let flip_moves = move_table(FLIPS, &all, with_flip, flip_of);
        let slice_moves = move_table(SLICES, &all, with_slice, slice_of);
        let corner_moves = move_table(PERMS_8, &phase_2, with_corners, corners_of);
        let edge_moves = move_table(PERMS_8, &phase_2, with_edges, edges_of);
        let slice_perm_moves = move_table(PERMS_4, &phase_2, with_slice_perm, slice_perm_of);
        let solved_slice = slice_of(&CubieCube::SOLVED);

        let slice = solved_slice as usize;
        let (twist_slice, flip_slice, twist_flip, corner_slice, edge_slice) =
            std::thread::scope(|scope| {
                let ts = scope.spawn(|| distances(&twist_moves, &slice_moves, slice));
                let fs = scope.spawn(|| distances(&flip_moves, &slice_moves, slice));
                let tf = scope.spawn(|| distances(&twist_moves, &flip_moves, 0));
                let cs = scope.spawn(|| distances(&corner_moves, &slice_perm_moves, 0));
                let es = scope.spawn(|| distances(&edge_moves, &slice_perm_moves, 0));
                (join(ts), join(fs), join(tf), join(cs), join(es))
            });

        Solver {
            worker_start: || {},
            twist_moves,
            flip_moves,
            slice_moves,
            corner_moves,
            edge_moves,
            slice_perm_moves,
            twist_slice,
            flip_slice,
            twist_flip,
            corner_slice,
            edge_slice,
            solved_slice,
        }
    }

    /// Run a caller's scheduling hint once inside each scoped search thread.
    /// The hook must return promptly and must not panic. Table builders skip it.
    pub fn with_worker_start(mut self, hook: fn()) -> Self {
        self.worker_start = hook;
        self
    }

    /// Solves a cube held in any orientation. The turns are named in the frame
    /// the cube is held in, so they can be applied to it directly.
    ///
    /// The budget is soft. Cancellation interrupts both phases even while
    /// looking for the first solution and discards any provisional answer.
    pub fn solve(
        &self,
        cube: &Cube,
        limits: Limits,
        cancel: &Cancellation,
    ) -> Result<Solution, SolveError> {
        Search::new(self).solve(cube, limits, cancel)
    }

    /// Turns that take a solved cube to a uniformly random position.
    pub fn random_scramble(
        &self,
        rng: &mut fastrand::Rng,
        cancel: &Cancellation,
    ) -> Result<Vec<Turn>, SolveError> {
        Search::new(self).random_scramble(rng, cancel)
    }
}

#[cfg(feature = "profiling")]
mod measurements;
#[cfg(feature = "profiling")]
pub use measurements::Stats;

/// One caller's searches using shared immutable solver tables.
pub struct Search<'a> {
    solver: &'a Solver,
    #[cfg(feature = "profiling")]
    pub stats: Stats,
    #[cfg(feature = "profiling")]
    forward_only: bool,
    #[cfg(feature = "profiling")]
    started: Option<&'a std::sync::mpsc::Sender<()>>,
}

impl<'a> Search<'a> {
    pub fn new(solver: &'a Solver) -> Self {
        Self {
            solver,
            #[cfg(feature = "profiling")]
            stats: Stats::default(),
            #[cfg(feature = "profiling")]
            forward_only: false,
            #[cfg(feature = "profiling")]
            started: None,
        }
    }

    /// Execute [`Solver::solve`] and accumulate its measurements.
    pub fn solve(
        &mut self,
        cube: &Cube,
        limits: Limits,
        cancel: &Cancellation,
    ) -> Result<Solution, SolveError> {
        cancel.check()?;
        let held = cube.orientation();
        let mut solution = self.solve_normalized(&cube.normalized(), limits, cancel)?;
        for turn in &mut solution.turns {
            *turn = turn.rotated(&held);
        }
        #[cfg(feature = "profiling")]
        let start = Instant::now();
        solution.validate(cube)?;
        #[cfg(feature = "profiling")]
        {
            self.stats.validation += start.elapsed();
        }
        cancel.check()?;
        Ok(solution)
    }

    /// Turns that take a solved cube to a uniformly random position.
    pub fn random_scramble(
        &mut self,
        rng: &mut fastrand::Rng,
        cancel: &Cancellation,
    ) -> Result<Vec<Turn>, SolveError> {
        cancel.check()?;
        let position = CubieCube::random(rng);
        let limits = Limits { target: 21, time: Duration::from_millis(100) };
        let views = [(position, Rot::IDENTITY, false), (position.inverse(), Rot::IDENTITY, true)];
        let turns = inverse_sequence(&self.search(&views, limits, cancel)?);
        #[cfg(feature = "profiling")]
        let start = Instant::now();
        if CubieCube::from_cube(&Cube::from_sequence(&turns)) != position {
            return Err(SolveError::InvalidSolution);
        }
        #[cfg(feature = "profiling")]
        {
            self.stats.validation += start.elapsed();
        }
        cancel.check()?;
        Ok(turns)
    }

    fn solve_normalized(
        &mut self,
        cube: &Cube,
        limits: Limits,
        cancel: &Cancellation,
    ) -> Result<Solution, SolveError> {
        let started = Instant::now();
        // A third of a turn about the long diagonal maps U→R→F→U.
        let step = Rot::quarter_turns(Axis::X, 1).after(&Rot::quarter_turns(Axis::Y, 1));
        let mut views = Vec::with_capacity(6);
        let mut by = Rot::IDENTITY;
        for _ in 0..3 {
            let position = CubieCube::from_normalized(&cube.conjugated(&by));
            views.push((position, by, false));
            views.push((position.inverse(), by, true));
            by = step.after(&by);
        }
        let turns = self.search(&views, limits, cancel)?;
        Ok(Solution { turns, elapsed: started.elapsed() })
    }

    fn search(
        &mut self,
        views: &[(CubieCube, Rot, bool)],
        limits: Limits,
        cancel: &Cancellation,
    ) -> Result<Vec<Turn>, SolveError> {
        cancel.check()?;
        let shared = Shared::new(limits, cancel);
        let solver = self.solver;
        std::thread::scope(|scope| {
            for (position, by, inverted) in views {
                #[cfg(feature = "profiling")]
                if self.forward_only && *inverted {
                    continue;
                }
                let shared = &shared;
                #[cfg(feature = "profiling")]
                let signal = self.started;
                scope.spawn(move || {
                    (solver.worker_start)();
                    #[cfg(feature = "profiling")]
                    shared.measurements.start(shared.started.elapsed(), signal);
                    let mut worker = Worker::new(solver, shared, *position, *by, *inverted);
                    worker.run();
                    #[cfg(feature = "profiling")]
                    shared.measurements.finish(shared.started.elapsed(), worker.nodes);
                });
            }
        });
        #[cfg(feature = "profiling")]
        self.stats.record(&shared, shared.started.elapsed());
        cancel.check()?;
        if shared.best.into_inner() == NO_SOLUTION {
            return Err(SolveError::Exhausted);
        }
        Ok(shared.turns.into_inner().expect("no worker panicked"))
    }
}

fn join<T>(handle: std::thread::ScopedJoinHandle<'_, T>) -> T {
    handle.join().expect("table thread does not panic")
}

struct Shared {
    #[cfg(feature = "profiling")]
    measurements: measurements::Measurements,
    best: AtomicU8,
    stop: AtomicBool,
    turns: Mutex<Vec<Turn>>,
    limits: Limits,
    started: Instant,
    cancel: Cancellation,
}

impl Shared {
    fn stop(&self) {
        #[cfg(feature = "profiling")]
        self.measurements.stop.get_or_init(|| self.started.elapsed());
        self.stop.store(true, Relaxed);
    }

    fn new(limits: Limits, cancel: &Cancellation) -> Self {
        Self {
            #[cfg(feature = "profiling")]
            measurements: measurements::Measurements::default(),
            best: AtomicU8::new(NO_SOLUTION),
            stop: AtomicBool::new(false),
            turns: Mutex::new(Vec::new()),
            limits,
            started: Instant::now(),
            cancel: cancel.clone(),
        }
    }
}

struct Worker<'a> {
    solver: &'a Solver,
    shared: &'a Shared,
    start: CubieCube,
    by: Rot,
    inverted: bool,
    path: [u8; 32],
    nodes: u32,
    #[cfg(test)]
    cancel_on_node: Option<u32>,
}

impl<'a> Worker<'a> {
    fn new(
        solver: &'a Solver,
        shared: &'a Shared,
        start: CubieCube,
        by: Rot,
        inverted: bool,
    ) -> Self {
        Worker {
            solver,
            shared,
            start,
            by,
            inverted,
            path: [0; 32],
            nodes: 0,
            #[cfg(test)]
            cancel_on_node: None,
        }
    }

    fn run(&mut self) {
        let (twist, flip) = (twist_of(&self.start), flip_of(&self.start));
        let slice = slice_of(&self.start);
        for depth in 0..=PHASE_1_MAX_DEPTH {
            if depth >= self.shared.best.load(Relaxed) || self.stopped() {
                return;
            }
            self.phase_1(twist, flip, slice, 0, depth);
        }
    }

    fn stopped(&self) -> bool {
        self.shared.stop.load(Relaxed) || self.shared.cancel.is_cancelled()
    }

    #[inline]
    fn stop_at_node(&mut self) -> bool {
        self.nodes = self.nodes.wrapping_add(1);
        #[cfg(test)]
        if self.cancel_on_node == Some(self.nodes) {
            self.shared.cancel.cancel();
        }
        // Check the cheaper stop flags at every node. Sample the clock
        // occasionally, and only once we have a solution worth returning.
        if self.nodes & 0x3ff == 0
            && self.shared.best.load(Relaxed) != NO_SOLUTION
            && self.shared.started.elapsed() >= self.shared.limits.time
        {
            self.shared.stop();
        }
        self.stopped()
    }

    #[inline]
    fn phase_1_distance(&self, twist: u16, flip: u16, slice: u16) -> u8 {
        let (t, f, s) = (twist as usize, flip as usize, slice as usize);
        self.solver.twist_flip[t * FLIPS + f]
            .max(self.solver.twist_slice[t * SLICES + s])
            .max(self.solver.flip_slice[f * SLICES + s])
    }

    /// Visits every path of exactly `len + left` turns into the subgroup.
    fn phase_1(&mut self, twist: u16, flip: u16, slice: u16, len: usize, left: u8) {
        if self.stop_at_node() {
            return;
        }
        if left == 0 {
            if self.phase_1_distance(twist, flip, slice) == 0 {
                self.phase_2_from(len);
            }
            return;
        }
        for m in 0..18usize {
            if !self.may_follow(len, m) {
                continue;
            }
            // A path ending on a phase-2 turn was already in the subgroup before
            // it, so it was handled at a smaller depth.
            if left == 1 && PHASE_2_TURNS.contains(&m) {
                continue;
            }
            let t = self.solver.twist_moves[twist as usize][m];
            let f = self.solver.flip_moves[flip as usize][m];
            let s = self.solver.slice_moves[slice as usize][m];
            if self.phase_1_distance(t, f, s) < left {
                self.path[len] = m as u8;
                self.phase_1(t, f, s, len + 1, left - 1);
            }
        }
    }

    /// No two turns of one face in a row, and opposite faces in one order only.
    #[inline]
    fn may_follow(&self, len: usize, m: usize) -> bool {
        if len == 0 {
            return true;
        }
        let (previous, face) = (self.path[len - 1] as usize / 3, m / 3);
        previous != face && previous != face + 3
    }

    fn phase_2_from(&mut self, len: usize) {
        let mut cube = self.start;
        for &m in &self.path[..len] {
            cube = cube.then(&FACE_TURNS[m as usize]);
        }
        debug_assert_eq!(slice_of(&cube), self.solver.solved_slice);
        let (corners, edges) = (corners_of(&cube), edges_of(&cube));
        let slice = slice_perm_of(&cube);
        let mut depth = self.phase_2_distance(corners, edges, slice);
        loop {
            let best = self.shared.best.load(Relaxed);
            let room = best.saturating_sub(len as u8 + 1).min(PHASE_2_MAX_DEPTH);
            if best <= len as u8 || depth > room || self.stopped() {
                return;
            }
            if self.phase_2(corners, edges, slice, len, depth) {
                self.report(len + depth as usize);
                return;
            }
            depth += 1;
        }
    }

    #[inline]
    fn phase_2_distance(&self, corners: u16, edges: u16, slice: u16) -> u8 {
        let s = slice as usize;
        self.solver.corner_slice[corners as usize * PERMS_4 + s]
            .max(self.solver.edge_slice[edges as usize * PERMS_4 + s])
    }

    fn phase_2(&mut self, corners: u16, edges: u16, slice: u16, len: usize, left: u8) -> bool {
        if self.stop_at_node() {
            return false;
        }
        if left == 0 {
            return corners == 0 && edges == 0 && slice == 0;
        }
        for (i, &m) in PHASE_2_TURNS.iter().enumerate() {
            if !self.may_follow(len, m) {
                continue;
            }
            let c = self.solver.corner_moves[corners as usize][i];
            let e = self.solver.edge_moves[edges as usize][i];
            let s = self.solver.slice_perm_moves[slice as usize][i];
            if self.phase_2_distance(c, e, s) < left {
                self.path[len] = m as u8;
                if self.phase_2(c, e, s, len + 1, left - 1) {
                    return true;
                }
            }
        }
        false
    }

    fn report(&self, len: usize) {
        let mut turns = self.shared.turns.lock().expect("no worker panicked");
        if len as u8 >= self.shared.best.load(Relaxed) {
            return;
        }
        let undo = self.by.inverse();
        *turns = self.path[..len].iter().map(|&m| turn_of(m as usize).rotated(&undo)).collect();
        if self.inverted {
            *turns = inverse_sequence(&turns);
        }
        #[cfg(feature = "profiling")]
        self.shared.measurements.first.get_or_init(|| self.shared.started.elapsed());
        self.shared.best.store(len as u8, Relaxed);
        if len as u8 <= self.shared.limits.target {
            self.shared.stop();
        }
    }
}

// --- Coordinates: numbering of partial cube states ---------------------------

fn twist_of(cube: &CubieCube) -> u16 {
    cube.corner_twist[..7].iter().fold(0, |n, &t| n * 3 + t as u16)
}

fn with_twist(mut n: usize) -> CubieCube {
    let mut cube = CubieCube::SOLVED;
    let mut sum = 0;
    for i in (0..7).rev() {
        cube.corner_twist[i] = (n % 3) as u8;
        sum += n % 3;
        n /= 3;
    }
    cube.corner_twist[7] = ((3 - sum % 3) % 3) as u8;
    cube
}

fn flip_of(cube: &CubieCube) -> u16 {
    cube.edge_flip[..11].iter().fold(0, |n, &f| n * 2 + f as u16)
}

fn with_flip(mut n: usize) -> CubieCube {
    let mut cube = CubieCube::SOLVED;
    let mut sum = 0;
    for i in (0..11).rev() {
        cube.edge_flip[i] = (n % 2) as u8;
        sum ^= cube.edge_flip[i];
        n /= 2;
    }
    cube.edge_flip[11] = sum;
    cube
}

const fn choose(n: usize, k: usize) -> usize {
    let (mut result, mut i) = (1, 0);
    if k > n {
        return 0;
    }
    while i < k {
        result = result * (n - i) / (i + 1);
        i += 1;
    }
    result
}

/// Which four slots hold the middle-slice edges, ignoring their order.
fn slice_of(cube: &CubieCube) -> u16 {
    let (mut n, mut seen) = (0, 0);
    for (slot, &edge) in cube.edge_perm.iter().enumerate() {
        if edge >= 8 {
            seen += 1;
            n += choose(slot, seen);
        }
    }
    n as u16
}

fn with_slice(mut n: usize) -> CubieCube {
    let mut cube = CubieCube::SOLVED;
    let mut slots = [false; 12];
    for k in (1..=4).rev() {
        let slot = (0..12).rev().find(|&s| choose(s, k) <= n).expect("n < 495");
        n -= choose(slot, k);
        slots[slot] = true;
    }
    let (mut slice_edge, mut other_edge) = (8, 0);
    for (slot, is_slice) in slots.into_iter().enumerate() {
        let next = if is_slice { &mut slice_edge } else { &mut other_edge };
        cube.edge_perm[slot] = *next;
        *next += 1;
    }
    cube
}

/// Lexicographic rank of a permutation of `0..len`.
fn rank(perm: &[u8]) -> u16 {
    let len = perm.len();
    (0..len).fold(0, |n, i| {
        let smaller = perm[i + 1..].iter().filter(|&&p| p < perm[i]).count();
        n * (len - i) as u16 + smaller as u16
    })
}

fn unrank<const N: usize>(mut n: usize) -> [u8; N] {
    let mut digits = [0; N];
    for i in (0..N).rev() {
        digits[i] = n % (N - i);
        n /= N - i;
    }
    let mut left: Vec<u8> = (0..N as u8).collect();
    digits.map(|d| left.remove(d))
}

fn corners_of(cube: &CubieCube) -> u16 {
    rank(&cube.corner_perm)
}

fn with_corners(n: usize) -> CubieCube {
    CubieCube { corner_perm: unrank(n), ..CubieCube::SOLVED }
}

fn edges_of(cube: &CubieCube) -> u16 {
    rank(&cube.edge_perm[..8])
}

fn with_edges(n: usize) -> CubieCube {
    let mut cube = CubieCube::SOLVED;
    cube.edge_perm[..8].copy_from_slice(&unrank::<8>(n));
    cube
}

fn slice_perm_of(cube: &CubieCube) -> u16 {
    let mut perm: [u8; 4] = cube.edge_perm[8..].try_into().expect("four slots");
    for edge in &mut perm {
        *edge -= 8;
    }
    rank(&perm)
}

fn with_slice_perm(n: usize) -> CubieCube {
    let mut cube = CubieCube::SOLVED;
    cube.edge_perm[8..].copy_from_slice(&unrank::<4>(n).map(|e| e + 8));
    cube
}

// --- Tables ------------------------------------------------------------------

fn move_table<const M: usize>(
    size: usize,
    moves: &[CubieCube; M],
    decode: fn(usize) -> CubieCube,
    encode: fn(&CubieCube) -> u16,
) -> Vec<[u16; M]> {
    (0..size)
        .map(|n| {
            let cube = decode(n);
            std::array::from_fn(|m| encode(&cube.then(&moves[m])))
        })
        .collect()
}

/// Turns needed to bring a pair of coordinates to `(0, goal)`, for every pair.
fn distances<const M: usize>(a: &[[u16; M]], b: &[[u16; M]], goal: usize) -> Vec<u8> {
    const UNKNOWN: u8 = u8::MAX;
    let (na, nb) = (a.len(), b.len());
    let mut table = vec![UNKNOWN; na * nb];
    table[goal] = 0;
    let (mut known, mut depth) = (1, 0u8);
    while known < table.len() {
        // Working backwards from the gaps is cheaper once most entries are known.
        let backwards = known > table.len() / 3;
        let before = known;
        for i in 0..na {
            for j in 0..nb {
                let entry = table[i * nb + j];
                if entry != if backwards { UNKNOWN } else { depth } {
                    continue;
                }
                for m in 0..M {
                    let next = a[i][m] as usize * nb + b[j][m] as usize;
                    if backwards {
                        if table[next] == depth {
                            table[i * nb + j] = depth + 1;
                            known += 1;
                            break;
                        }
                    } else if table[next] == UNKNOWN {
                        table[next] = depth + 1;
                        known += 1;
                    }
                }
            }
        }
        assert!(known > before, "every state is reachable");
        depth += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_hook_runs_once_per_search_thread() {
        use std::sync::atomic::AtomicUsize;

        static STARTS: AtomicUsize = AtomicUsize::new(0);
        let solver = Solver::new().with_worker_start(|| {
            STARTS.fetch_add(1, Relaxed);
        });
        let cancel = Cancellation::default();
        solver.solve(&Cube::default(), Limits::default(), &cancel).unwrap();
        assert_eq!(STARTS.load(Relaxed), 6);
        solver.random_scramble(&mut fastrand::Rng::with_seed(8), &cancel).unwrap();
        assert_eq!(STARTS.load(Relaxed), 8);
    }

    #[test]
    fn cancellation_interrupts_recursion_in_each_phase() {
        let solver = Solver::new();
        // U R needs a first-phase turn, while U is already in the subgroup.
        for (start, depth) in [("U R", 1), ("U", 0)] {
            let cube = Cube::from_sequence(&crate::parse_sequence(start).unwrap());
            let position = CubieCube::from_cube(&cube);
            let cancel = Cancellation::default();
            let shared = Shared::new(Limits::default(), &cancel);
            let mut worker = Worker::new(&solver, &shared, position, Rot::IDENTITY, false);
            // The first recursive descent in each phase must see a cancellation.
            worker.cancel_on_node = Some(if depth == 1 { 2 } else { 3 });
            worker.phase_1(twist_of(&position), flip_of(&position), slice_of(&position), 0, depth);
            assert!(cancel.is_cancelled(), "{start}");
            assert_eq!(shared.best.load(Relaxed), NO_SOLUTION);
        }
    }

    #[test]
    fn coordinates_round_trip() {
        for n in 0..TWISTS {
            assert_eq!(twist_of(&with_twist(n)) as usize, n);
        }
        for n in 0..FLIPS {
            assert_eq!(flip_of(&with_flip(n)) as usize, n);
        }
        for n in 0..SLICES {
            assert_eq!(slice_of(&with_slice(n)) as usize, n);
        }
        for n in 0..PERMS_8 {
            assert_eq!(corners_of(&with_corners(n)) as usize, n);
            assert_eq!(edges_of(&with_edges(n)) as usize, n);
        }
        for n in 0..PERMS_4 {
            assert_eq!(slice_perm_of(&with_slice_perm(n)) as usize, n);
        }
    }
}
