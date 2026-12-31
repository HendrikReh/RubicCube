use cube::method::{self, Stage};
use cube::*;
use std::cell::RefCell;

fn random_cube(rng: &mut fastrand::Rng) -> Cube {
    let turns: Vec<Turn> = (0..40)
        .map(|_| {
            Turn::new(
                Axis::ALL[rng.usize(0..3)],
                Layers::ALL[rng.usize(..6)],
                [-1, 1, 2][rng.usize(0..3)],
            )
            .unwrap()
        })
        .collect();
    Cube::from_sequence(&turns)
}

#[test]
fn plan_solves_every_cube_stage_by_stage() {
    let mut rng = fastrand::Rng::with_seed(11);
    let (mut total, mut longest) = (0, 0);
    let rounds = 1000;
    for _ in 0..rounds {
        let mut c = random_cube(&mut rng);
        let mut previous = Stage::WhiteCross;
        let mut length = 0;
        for step in method::plan(&c, &Cancellation::default()).unwrap() {
            assert!(!step.turns.is_empty(), "empty step: {}", step.text);
            assert!(!step.text.contains("  "), "{}", step.text);
            assert!(step.stage >= previous);
            if step.stage > previous {
                assert_eq!(method::current_stage(&c), Some(step.stage));
            }
            previous = step.stage;
            // Rotations of the whole cube come first, so the app can do them.
            let rotations = step.turns.iter().take_while(|t| t.is_whole_cube()).count();
            assert!(step.turns[rotations..].iter().all(|t| !t.is_whole_cube()));
            length += move_count(&step.turns);
            c.apply_all(&step.turns);
        }
        assert!(c.is_solved());
        total += length;
        longest = longest.max(length);
    }
    println!("average {} turns, longest {longest}", total / rounds);
    assert!(total / rounds < 175, "{}", total / rounds);
}

#[test]
fn solved_cube_needs_no_plan() {
    assert!(method::plan(&Cube::solved(), &Cancellation::default()).unwrap().is_empty());
    assert_eq!(method::current_stage(&Cube::solved()), None);
}

#[test]
fn practice_positions_start_at_their_stage() {
    let rng = RefCell::new(fastrand::Rng::with_seed(5));
    for stage in Stage::ALL {
        for _ in 0..20 {
            let c = method::practice_position(
                stage,
                || Ok(random_cube(&mut rng.borrow_mut())),
                &Cancellation::default(),
            )
            .unwrap();
            assert_eq!(method::current_stage(&c), Some(stage));
            assert_eq!(c.center_direction(Face::D), Face::U, "yellow is on top");
            assert_eq!(method::plan(&c, &Cancellation::default()).unwrap()[0].stage, stage);
        }
    }
}

#[test]
fn the_last_stage_can_be_picked_up_halfway() {
    let rng = RefCell::new(fastrand::Rng::with_seed(21));
    for round in 0..60 {
        let mut c = method::practice_position(
            Stage::TwistCorners,
            || Ok(random_cube(&mut rng.borrow_mut())),
            &Cancellation::default(),
        )
        .unwrap();
        // Play the stage and look at the cube after every round of the sequence.
        let turns: Vec<Turn> = method::plan(&c, &Cancellation::default())
            .unwrap()
            .into_iter()
            .flat_map(|s| s.turns)
            .collect();
        let mut since_round = 0;
        for turn in turns {
            c.apply(turn);
            since_round = if turn.axis() == Axis::Y && turn.layers() == Layers::Positive {
                0
            } else {
                since_round + 1
            };
            if since_round % 4 != 0 || c.is_solved() {
                continue;
            }
            // When the lower layers happen to be whole again, lining up the top
            // first is fine. Nothing before that may come up.
            assert!(method::current_stage(&c) >= Some(Stage::YellowEdges));
            // Also when it is picked up from another side in between.
            let turned = Rot::quarter_turns(Axis::Y, round % 4);
            let mut rest = c.reoriented(&turned);
            for step in method::plan(&rest, &Cancellation::default()).unwrap() {
                assert!(step.stage >= Stage::YellowEdges, "{}", step.text);
                rest.apply_all(&step.turns);
            }
            assert!(rest.is_solved());
        }
    }
}

/// Between two rounds the last stage recognises itself. One turn away from
/// there it does not, but the first turns of the new plan can lead back.
#[test]
fn a_cube_left_inside_a_twisting_round_always_has_a_plan() {
    let rng = RefCell::new(fastrand::Rng::with_seed(34));
    for _ in 0..40 {
        let cancel = Cancellation::default();
        let start = || Ok(random_cube(&mut rng.borrow_mut()));
        let mut c = method::practice_position(Stage::TwistCorners, start, &cancel).unwrap();
        for step in method::plan(&c, &cancel).unwrap() {
            for turn in step.turns {
                c.apply(turn);
                let mut rest = c.clone();
                let plan = method::plan(&c, &cancel).unwrap();
                method::validate_plan(&c, &plan).unwrap();
                plan.iter().for_each(|step| rest.apply_all(&step.turns));
                assert!(rest.is_solved());
            }
        }
    }
}

#[test]
fn plans_are_bound_to_the_initial_frame_and_structure() {
    let mut rng = fastrand::Rng::with_seed(73);
    let cancel = Cancellation::default();
    let mut frames = vec![Rot::IDENTITY];
    for i in 0..24 {
        for axis in Axis::ALL {
            let frame = Rot::quarter_turns(axis, 1).after(&frames[i]);
            if !frames.contains(&frame) {
                frames.push(frame);
            }
        }
    }
    assert_eq!(frames.len(), 24);
    for _ in 0..3 {
        let start = random_cube(&mut rng);
        let steps = method::plan(&start, &cancel).unwrap();
        for by in &frames {
            let held = start.reoriented(by);
            let plan = method::plan(&held, &cancel).unwrap();
            assert!(method::validate_plan(&held, &plan).is_ok());
            if *by != Rot::IDENTITY {
                assert_eq!(method::validate_plan(&held, &steps), Err(SolveError::InvalidPlan));
            }
        }
        let mut broken = steps.clone();
        let first = broken[0].stage;
        for step in &mut broken {
            step.stage = first;
        }
        assert_eq!(method::validate_plan(&start, &broken), Err(SolveError::InvalidPlan));
        // A step that claims to belong to the next stage already.
        let last = steps.iter().rposition(|step| step.stage == Stage::WhiteCross).unwrap();
        assert!(last > 0);
        let mut broken = steps.clone();
        broken[last].stage = Stage::WhiteCorners;
        assert_eq!(method::validate_plan(&start, &broken), Err(SolveError::InvalidPlan));
        let mut broken = steps.clone();
        broken[0].text.clear();
        assert_eq!(method::validate_plan(&start, &broken), Err(SolveError::InvalidPlan));
        assert_eq!(method::validate_plan(&start, &[]), Err(SolveError::InvalidPlan));
        let mut broken = steps;
        broken[0].focus.push([0; 3]);
        assert_eq!(method::validate_plan(&start, &broken), Err(SolveError::InvalidPlan));
    }
}

#[test]
fn teaching_can_be_cancelled_and_practice_cannot_spin_forever() {
    let token = Cancellation::default();
    assert_eq!(
        method::practice_position(Stage::WhiteCross, || Ok(Cube::solved()), &token),
        Err(SolveError::Exhausted)
    );
    let signal = token.clone();
    assert_eq!(
        method::practice_position(
            Stage::MiddleEdges,
            || {
                signal.cancel();
                Ok(Cube::solved())
            },
            &token
        ),
        Err(SolveError::Cancelled)
    );
    assert_eq!(method::plan(&Cube::solved(), &token), Err(SolveError::Cancelled));
}
