use cube::*;
use std::sync::LazyLock;
use std::time::Duration;

static SOLVER: LazyLock<Solver> = LazyLock::new(Solver::new);

fn seq(s: &str) -> Vec<Turn> {
    parse_sequence(s).unwrap()
}

fn cube(s: &str) -> Cube {
    Cube::from_sequence(&seq(s))
}

fn random_turns(rng: &mut fastrand::Rng, n: usize) -> Vec<Turn> {
    let axes = Axis::ALL;
    (0..n)
        .map(|_| {
            let quarters = [-1, 1, 2][rng.usize(0..3)];
            Turn::new(axes[rng.usize(0..3)], Layers::ALL[rng.usize(..6)], quarters).unwrap()
        })
        .collect()
}

#[test]
fn single_turns_match_the_standard() {
    // Reference nets for R, U and F applied to a solved cube.
    let net = |s: &str| cube(s).to_string();
    assert_eq!(
        net("R"),
        "    UUF\n    UUF\n    UUF\nLLL FFD RRR UBB\nLLL FFD RRR UBB\nLLL FFD RRR UBB\n    DDB\n    DDB\n    DDB\n"
    );
    assert_eq!(
        net("U"),
        "    UUU\n    UUU\n    UUU\nFFF RRR BBB LLL\nLLL FFF RRR BBB\nLLL FFF RRR BBB\n    DDD\n    DDD\n    DDD\n"
    );
    assert_eq!(
        net("F"),
        "    UUU\n    UUU\n    LLL\nLLD FFF URR BBB\nLLD FFF URR BBB\nLLD FFF URR BBB\n    RRR\n    DDD\n    DDD\n"
    );
}

#[test]
fn slices_wide_turns_and_rotations_agree() {
    // The unprimed slice follows L, D and F.
    assert_eq!(cube("Rw"), cube("R M'"));
    assert_eq!(cube("Lw"), cube("L M"));
    assert_eq!(cube("Uw"), cube("U E'"));
    assert_eq!(cube("Fw"), cube("F S"));
    assert_eq!(cube("x"), cube("R M' L'"));
    assert_eq!(cube("y"), cube("U E' D'"));
    assert_eq!(cube("z"), cube("F S B'"));
    assert_eq!(cube("r"), cube("Rw"));
}

#[test]
fn known_orders() {
    for (s, order) in [("R", 4), ("R U R' U'", 6), ("R U", 105), ("M2 E2 S2", 2)] {
        let turns = seq(s);
        let mut c = Cube::solved();
        let mut n = 0;
        loop {
            c.apply_all(&turns);
            n += 1;
            if c.is_solved() {
                break;
            }
        }
        assert_eq!(n, order, "{s}");
    }
}

#[test]
fn notation_round_trips() {
    let all = "R R' R2 L M E S U D F B Rw Lw' Uw2 Dw Fw Bw x y' z2 M' E2 S'";
    assert_eq!(format_sequence(&seq(all)), all);
    for bad in ["", "Q", "R3", "R''", "RR", "2"] {
        assert!(bad.parse::<Turn>().is_err(), "{bad:?}");
    }
}

#[test]
fn inverse_undoes_and_rotated_renames() {
    let mut rng = fastrand::Rng::with_seed(1);
    for _ in 0..200 {
        let turns = random_turns(&mut rng, 25);
        let mut c = Cube::from_sequence(&turns);
        c.apply_all(&inverse_sequence(&turns));
        assert_eq!(c, Cube::solved());

        // Picking the cube up and doing the renamed turns is the same thing.
        let by = random_turns(&mut rng, 1)[0];
        let by = by.rotation();
        let renamed: Vec<Turn> = turns.iter().map(|t| t.rotated(&by)).collect();
        let mut picked_up = Cube::solved().reoriented(&by);
        picked_up.apply_all(&renamed);
        assert_eq!(picked_up, Cube::from_sequence(&turns).reoriented(&by));
    }
}

#[test]
fn solved_in_any_orientation() {
    assert!(cube("x y2 z'").is_solved());
    assert!(cube("R L' M'").is_solved(), "R L' M' only turns the cube");
    assert!(!cube("R").is_solved());
    assert!(!cube("M").is_solved());
}

#[test]
fn solver_solves_anything_held_any_way() {
    let mut rng = fastrand::Rng::with_seed(7);
    let limits = Limits { target: 22, time: Duration::from_millis(50) };
    for _ in 0..150 {
        let mut c = Cube::from_sequence(&random_turns(&mut rng, 40));
        let solution = SOLVER.solve(&c, limits, &Cancellation::default()).unwrap();
        assert!(solution.turns.len() <= 24, "{}", solution.turns.len());
        c.apply_all(&solution.turns);
        assert!(c.is_solved());
    }
}

#[test]
fn solver_finds_short_solutions_for_short_scrambles() {
    let limits = Limits { target: 0, time: Duration::from_secs(2) };
    for (s, most) in [("", 0), ("R", 1), ("x y", 0), ("R U F'", 3), ("U2 D2 F2 B2 L2 R2", 6)] {
        let solution = SOLVER.solve(&cube(s), limits, &Cancellation::default()).unwrap();
        assert!(solution.turns.len() <= most, "{s}: {}", format_sequence(&solution.turns));
    }
}

#[test]
fn random_scrambles_differ_and_are_long() {
    let mut rng = fastrand::Rng::with_seed(3);
    let a = SOLVER.random_scramble(&mut rng, &Cancellation::default()).unwrap();
    let b = SOLVER.random_scramble(&mut rng, &Cancellation::default()).unwrap();
    assert_ne!(a, b);
    assert!(a.len() >= 14 && a.len() <= 24, "{}", a.len());
    assert!(!Cube::from_sequence(&a).is_solved());
}

#[test]
fn patterns_look_like_their_names() {
    let faces = |id: &str| {
        let f = Cube::from_sequence(&patterns::by_id(id).unwrap().turns()).facelets();
        (0..6).map(|i| f[i * 9..][..9].to_vec()).collect::<Vec<_>>()
    };
    // Cells (0..9) that share the centre's colour, for one face.
    let like_centre = |face: &[Face]| (0..9).filter(|&i| face[i] == face[4]).collect::<Vec<_>>();
    let distinct = |face: &[Face]| {
        let mut c: Vec<u8> = face.iter().map(|&f| f as u8).collect();
        c.sort();
        c.dedup();
        c.len()
    };

    for face in faces("checkerboard") {
        assert_eq!(like_centre(&face), [0, 2, 4, 6, 8]);
        assert_eq!(distinct(&face), 2);
    }
    for face in faces("six-spots") {
        assert_eq!(like_centre(&face), [4]);
        assert_eq!(distinct(&face), 2);
    }
    assert_eq!(faces("four-spots").iter().filter(|f| like_centre(f) == [4]).count(), 4);
    for face in faces("superflip") {
        assert_eq!(like_centre(&face), [0, 2, 4, 6, 8]);
        assert_eq!(distinct(&face), 5);
    }
    for face in faces("crosses") {
        assert_eq!(like_centre(&face), [1, 3, 4, 5, 7]);
        assert_eq!(distinct(&face), 2);
    }
    for face in faces("cube-in-cube") {
        assert_eq!(like_centre(&face).len(), 4);
        assert_eq!(distinct(&face), 2);
    }
    for id in ["stripes", "tetris", "twister", "anaconda", "nested-cubes", "wire"] {
        let seen: Vec<usize> = faces(id).iter().map(|f| distinct(f)).collect();
        assert!(seen.iter().all(|&d| d <= 3) && seen.iter().any(|&d| d > 1), "{id}: {seen:?}");
    }
}

#[test]
fn easy_positions_get_short_solutions() {
    let solver = &*SOLVER;
    let limits = Limits { target: 0, time: Duration::from_secs(2) };
    for (id, turns) in [("tetris", 8), ("checkerboard", 6), ("six-spots", 8)] {
        let pattern = cube::patterns::by_id(id).expect(id);
        let start = Cube::from_sequence(&pattern.turns());
        let solution = solver.solve(&start, limits, &Cancellation::default()).unwrap();
        assert!(solution.turns.len() <= turns, "{id}: {}", format_sequence(&solution.turns));
    }
}

#[test]
fn oversized_soft_budget_can_finish_by_target() {
    let limits = Limits { target: 1, time: Duration::MAX };
    let solution = SOLVER.solve(&cube("R"), limits, &Cancellation::default()).unwrap();
    assert_eq!(solution.turns, seq("R'"));
}

#[test]
fn cancellation_precedes_work_and_even_a_solved_input() {
    let token = Cancellation::default();
    let worker = token.clone();
    token.cancel();
    assert_eq!(
        SOLVER.solve(&Cube::solved(), Limits::default(), &worker).unwrap_err(),
        SolveError::Cancelled
    );
    let mut rng = fastrand::Rng::with_seed(73);
    let mut expected = rng.clone();
    assert_eq!(SOLVER.random_scramble(&mut rng, &worker), Err(SolveError::Cancelled));
    assert_eq!(rng.u64(..), expected.u64(..));
}

#[test]
fn validation_rejects_another_frame_and_empty_answers() {
    let c = cube("R");
    let solution = Solution { turns: seq("R'"), elapsed: Duration::ZERO };
    assert_eq!(solution.validate(&c), Ok(()));
    assert_eq!(
        solution.validate(&c.reoriented(&Rot::quarter_turns(Axis::Y, 1))),
        Err(SolveError::InvalidSolution)
    );
    let empty = Solution { turns: Vec::new(), elapsed: Duration::ZERO };
    assert_eq!(empty.validate(&c), Err(SolveError::InvalidSolution));
    assert_eq!(empty.validate(&cube("x")), Ok(()));
}

#[test]
fn seeded_search_replays_in_all_frames_even_with_zero_budget() {
    let mut rng = fastrand::Rng::with_seed(735);
    let mut frames = vec![Rot::IDENTITY];
    let mut i = 0;
    while i < frames.len() {
        for axis in Axis::ALL {
            let r = Rot::quarter_turns(axis, 1).after(&frames[i]);
            if !frames.contains(&r) {
                frames.push(r);
            }
        }
        i += 1;
    }
    assert_eq!(frames.len(), 24);
    let limits = Limits { target: 0, time: Duration::ZERO };
    let cancel = Cancellation::default();
    for _ in 0..2 {
        let cube = Cube::from_sequence(&random_turns(&mut rng, 40));
        for by in &frames {
            let held = cube.reoriented(by);
            let solution = SOLVER.solve(&held, limits, &cancel).unwrap();
            assert_eq!(solution.validate(&held), Ok(()));
        }
    }
}

#[test]
fn both_short_solution_budgets_return_verified_moves() {
    let start = cube("x R U2 L' B D2 F Rw");
    for millis in [100, 250] {
        let limits = Limits { target: 0, time: Duration::from_millis(millis) };
        let answer = SOLVER.solve(&start, limits, &Cancellation::default()).unwrap();
        assert_eq!(answer.validate(&start), Ok(()));
    }
}
