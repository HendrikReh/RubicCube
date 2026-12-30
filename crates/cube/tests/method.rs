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
        for step in method::plan(&c) {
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
    assert!(method::plan(&Cube::solved()).is_empty());
    assert_eq!(method::current_stage(&Cube::solved()), None);
}

#[test]
fn practice_positions_start_at_their_stage() {
    let rng = RefCell::new(fastrand::Rng::with_seed(5));
    for stage in Stage::ALL {
        for _ in 0..20 {
            let c = method::practice_position(stage, || random_cube(&mut rng.borrow_mut()));
            assert_eq!(method::current_stage(&c), Some(stage));
            assert_eq!(c.center_direction(Face::D), Face::U, "yellow is on top");
            assert_eq!(method::plan(&c)[0].stage, stage);
        }
    }
}

#[test]
fn the_last_stage_can_be_picked_up_halfway() {
    let rng = RefCell::new(fastrand::Rng::with_seed(21));
    for round in 0..60 {
        let mut c =
            method::practice_position(Stage::TwistCorners, || random_cube(&mut rng.borrow_mut()));
        // Play the stage and look at the cube after every round of the sequence.
        let turns: Vec<Turn> = method::plan(&c).into_iter().flat_map(|s| s.turns).collect();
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
            for step in method::plan(&rest) {
                assert!(step.stage >= Stage::YellowEdges, "{}", step.text);
                rest.apply_all(&step.turns);
            }
            assert!(rest.is_solved());
        }
    }
}
