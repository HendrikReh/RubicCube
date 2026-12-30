use cube::{
    Cube, Turn,
    method::{self, Stage},
};
use gameplay::coaching::{Coach, Finished};
use gameplay::{Achievement, ChapterId, Progress, Unit};

fn advance(c: &mut Coach, cube: &mut Cube, progress: &mut Progress) {
    if c.pending() {
        let update = c.prepare(cube, 0., progress).unwrap();
        for rotation in update.rotations {
            cube.apply(rotation);
            c.observe(rotation, true);
        }
    }
}

fn play(c: &mut Coach, cube: &mut Cube, progress: &mut Progress, turn: Turn) {
    cube.apply(turn);
    c.observe(turn, false);
    advance(c, cube, progress);
}

#[test]
fn task_checkpoint_resumes_with_help_and_replays_completed_tasks_only() {
    let id = ChapterId::FirstSequence;
    let unit = Unit::Chapter(id);
    let mut progress = Progress::default();
    let mut coach = Coach::default();
    let mut cube = coach.start_lesson(id, &progress);
    advance(&mut coach, &mut cube, &mut progress);
    coach.show_step();
    for _ in 0..4 {
        let turn = coach.expected().unwrap();
        play(&mut coach, &mut cube, &mut progress, turn);
    }
    let previous = cube.clone();
    let turn = coach.expected().unwrap();
    play(&mut coach, &mut cube, &mut progress, turn);
    coach.stop();
    cube = coach.start_lesson(id, &progress);
    assert_eq!(cube, previous);
    advance(&mut coach, &mut cube, &mut progress);
    assert_eq!(coach.turns().len(), 20);
    for _ in 0..20 {
        let turn = coach.expected().unwrap();
        play(&mut coach, &mut cube, &mut progress, turn);
    }
    assert!(cube.is_solved());
    assert_eq!(progress.status(unit), Achievement::Assisted);
    assert_eq!(coach.finished(), Some(Finished::Chapter(id)));
    assert!(coach.expected().is_none());
    assert!(!coach.can_show());
    assert!(!coach.is_active());
    assert!(!coach.is_guiding());
}

#[test]
fn hint_replans_from_the_actual_cube_and_accepts_rotated_corrections() {
    let mut progress = Progress::default();
    let mut cube = Cube::from_sequence(&cube::parse_sequence("U R F").unwrap());
    let mut c = Coach::default();
    c.start_hint();
    advance(&mut c, &mut cube, &mut progress);
    let expected = c.expected().unwrap();
    let wrong = if expected.axis() == cube::Axis::X { "F" } else { "R" }.parse().unwrap();
    play(&mut c, &mut cube, &mut progress, wrong);
    let rotation = Turn::new(cube::Axis::Y, cube::Layers::All, 1).unwrap();
    play(&mut c, &mut cube, &mut progress, rotation);
    let correction = wrong.inverse().rotated(&rotation.rotation());
    assert_eq!(c.expected(), Some(correction));
    play(&mut c, &mut cube, &mut progress, correction);
    assert_eq!(c.expected(), Some(expected.rotated(&rotation.rotation())));
    let wrong = wrong.rotated(&rotation.rotation());
    play(&mut c, &mut cube, &mut progress, wrong);
    assert!(c.can_replan());
    c.replan();
    assert!(c.expected().is_none());
    advance(&mut c, &mut cube, &mut progress);
    assert!(c.can_show());
    assert_eq!(c.undo_first(), None);
    assert_eq!(progress, Progress::default());
}

#[test]
fn guided_plan_handles_a_surplus_layer_at_a_step_boundary() {
    let mut progress = Progress::default();
    let mut cube = Cube::from_sequence(&cube::parse_sequence("R U F L").unwrap());
    let mut c = Coach::default();
    c.start_solve(None);
    advance(&mut c, &mut cube, &mut progress);
    for turn in c.turns().to_vec() {
        cube.apply(turn);
        c.observe(turn, false);
    }
    assert!(c.pending());
    let extra: Turn = "D".parse().unwrap();
    cube.apply(extra);
    c.observe(extra, false);
    advance(&mut c, &mut cube, &mut progress);
    for _ in 0..400 {
        if c.finished().is_some() {
            break;
        }
        let turn = c.expected().unwrap();
        play(&mut c, &mut cube, &mut progress, turn);
    }
    assert!(cube.is_solved());
    assert_eq!(c.finished(), Some(Finished::Cube));
}

#[test]
fn every_practice_stage_ends_separately_and_never_earns_a_chapter() {
    for stage in Stage::ALL.into_iter().rev() {
        let mut progress = Progress::default();
        let mut n = 0;
        let mut cube = method::practice_position(
            stage,
            || {
                n += 1;
                let mut turns = cube::parse_sequence("R U F D' B2 R D R' U' F2 L").unwrap();
                for index in 0..n {
                    turns.push(["U", "R", "B", "L'", "F"][index % 5].parse().unwrap());
                }
                Ok(Cube::from_sequence(&turns))
            },
            &cube::Cancellation::default(),
        )
        .unwrap();
        let mut coach = Coach::default();
        coach.start_solve(Some(stage));
        advance(&mut coach, &mut cube, &mut progress);
        assert_eq!(progress.status(Unit::Practice(stage)), Achievement::Started);
        coach.show_step();
        for _ in 0..300 {
            if coach.finished().is_some() {
                break;
            }
            let turn = coach.expected().unwrap();
            play(&mut coach, &mut cube, &mut progress, turn);
        }
        assert_eq!(coach.finished(), Some(Finished::Stage(stage)));
        assert_eq!(progress.status(Unit::Practice(stage)), Achievement::Assisted);
        assert_eq!(
            progress.status(Unit::Chapter(ChapterId::for_stage(stage))),
            Achievement::Available
        );
    }
}

#[test]
fn pending_lesson_and_unsettled_turn_reject_input() {
    use gameplay::{Command, Controls, Session};
    let mut c = Coach::default();
    let mut session = Session::default();
    let id = ChapterId::FirstSequence;
    session.lesson(id);
    c.start_lesson(id, &Progress::default());
    let controls = Controls { locked: c.blocks_turns(), ..Default::default() };
    assert!(
        session
            .dispatch(Command::Turn("F".parse().unwrap()), &controls, std::time::Duration::ZERO)
            .is_err()
    );
    let moving = Controls {
        coaching: gameplay::Coaching::Guided,
        can_show: true,
        can_replan: true,
        idle: false,
        ..Default::default()
    };
    for cmd in [Command::ShowStep, Command::Replan] {
        assert!(session.dispatch(cmd, &moving, std::time::Duration::ZERO).is_err());
    }
}

#[test]
fn rotating_between_scripted_tasks_keeps_the_same_faces() {
    let mut progress = Progress::default();
    let mut c = Coach::default();
    let id = ChapterId::FirstSequence;
    let mut cube = c.start_lesson(id, &progress);
    advance(&mut c, &mut cube, &mut progress);
    for turn in c.turns().to_vec() {
        cube.apply(turn);
        c.observe(turn, false);
    }
    let rotation = Turn::new(cube::Axis::Y, cube::Layers::All, 1).unwrap();
    play(&mut c, &mut cube, &mut progress, rotation);
    for _ in 0..20 {
        let turn = c.expected().unwrap();
        play(&mut c, &mut cube, &mut progress, turn);
    }
    assert!(cube.is_solved());
    assert_eq!(progress.status(Unit::Chapter(id)), Achievement::Independent);
}

#[test]
fn practice_keeps_help_while_repairing_earlier_stages() {
    let mut p = Progress::default();
    let mut c = Coach::default();
    let mut cube = Cube::from_sequence(&cube::parse_sequence("D").unwrap());
    let stage = Stage::YellowEdges;
    c.start_solve(Some(stage));
    advance(&mut c, &mut cube, &mut p);
    play(&mut c, &mut cube, &mut p, "D".parse().unwrap());
    assert!(c.can_replan());
    c.replan();
    advance(&mut c, &mut cube, &mut p);
    assert!(c.stage().unwrap() < stage);
    c.show_step();
    for _ in 0..400 {
        if c.finished().is_some() {
            break;
        }
        let turn = c.expected().unwrap();
        play(&mut c, &mut cube, &mut p, turn);
    }
    assert_eq!(c.finished(), Some(Finished::Stage(stage)));
    assert_eq!(p.status(Unit::Practice(stage)), Achievement::Assisted);
    assert!(
        Unit::all()
            .filter(|&unit| unit != Unit::Practice(stage))
            .all(|unit| p.status(unit) == Achievement::Available)
    );
}

#[test]
fn a_mistake_mid_half_turn_keeps_the_remaining_quarter() {
    let mut p = Progress::default();
    let mut c = Coach::default();
    let mut cube = c.start_lesson(ChapterId::ReadTheMoves, &p);
    advance(&mut c, &mut cube, &mut p);
    for turn in cube::parse_sequence("R R' U F2 F F").unwrap() {
        play(&mut c, &mut cube, &mut p, turn);
    }
    assert_eq!(c.expected(), Some("U".parse().unwrap()));
    assert!(!c.can_replan());
    play(&mut c, &mut cube, &mut p, "U".parse().unwrap());
    assert_eq!(c.expected(), Some("F".parse().unwrap()));
    assert_eq!(cube, Cube::from_sequence(&cube::parse_sequence("U2").unwrap()));
}

#[test]
fn fourth_error_replans_a_hint_but_keeps_fixed_lessons_reversible() {
    for hint in [false, true] {
        let mut p = Progress::default();
        let mut c = Coach::default();
        let mut cube = if hint {
            c.start_hint();
            Cube::from_sequence(&cube::parse_sequence("R U F").unwrap())
        } else {
            c.start_lesson(ChapterId::FirstSequence, &p)
        };
        advance(&mut c, &mut cube, &mut p);
        for _ in 0..4 {
            let axis = c.expected().unwrap().axis();
            let turn = if axis == cube::Axis::X { "F" } else { "R" }.parse().unwrap();
            play(&mut c, &mut cube, &mut p, turn);
        }
        assert_eq!(c.undo_first().is_none(), hint);
        assert!(c.can_show());
        if hint {
            assert_eq!(p, Progress::default());
        } else {
            for _ in 0..4 {
                let turn = c.undo_first().unwrap();
                play(&mut c, &mut cube, &mut p, turn);
            }
            assert!(cube.is_solved());
            assert_eq!(c.expected(), Some("R".parse().unwrap()));
        }
    }
}
