use cube::{
    Axis, Cancellation, Cube, Face, Rot, Turn,
    method::{self, Stage},
    parse_sequence,
};
use gameplay::physical::{Command::*, Confidence, Event, Evidence, Phase, Session, Unit};

fn start(held: &Cube) -> Session {
    let mut s = Session::new(Cube::from_facelets(&held.facelets()).unwrap());
    s.dispatch(s.ticket(), Accept).unwrap();
    s.deliver(s.request().unwrap().run()).unwrap();
    s
}

#[test]
fn every_stage_and_hold_replays_against_a_separate_physical_cube() {
    let mut rng = fastrand::Rng::with_seed(73);
    let cancel = Cancellation::default();
    let mut doubles = 0;
    let mut groups = 0;
    let mut holds = 0;
    for stage in Stage::ALL {
        let start_cube = method::practice_position(
            stage,
            || {
                let turns: Vec<_> = (0..32)
                    .map(|_| Turn::face(Face::ALL[rng.usize(..6)], rng.i8(1..=3)).unwrap())
                    .collect();
                Ok(Cube::from_sequence(&turns))
            },
            &cancel,
        )
        .unwrap();
        for top in Face::ALL {
            for front in Face::ALL {
                let Some(grip) = Face::ALL
                    .into_iter()
                    .find_map(|r| Rot::try_from([r.normal(), top.normal(), front.normal()]).ok())
                else {
                    continue;
                };
                holds += 1;
                let mut real = start_cube.normalized().reoriented(&grip);
                let mut s = start(&real);
                assert_eq!(s.step().unwrap().stage, stage);
                let mut count = 0;
                let mut progress = stage.number() - 1;
                for unit in 0..500 {
                    if s.phase() == Phase::Complete {
                        break;
                    }
                    assert_eq!(s.completed_stages(), s.step().unwrap().stage.number() - 1);
                    let size = if unit % 3 == 0 { Unit::Group } else { Unit::Turn };
                    s.dispatch(s.ticket(), Show(size)).unwrap();
                    let instruction = s.instruction().unwrap();
                    let turns = instruction.turns().to_vec();
                    assert_eq!(instruction.grip(), real.orientation());
                    if size == Unit::Turn || turns.iter().any(|t| t.is_whole_cube()) {
                        assert_eq!(turns.len(), 1);
                    }
                    groups += usize::from(turns.len() > 1);
                    for &turn in &turns {
                        doubles += usize::from(turn.quarters() == 2 && !turn.is_whole_cube());
                        count += usize::from(!turn.is_whole_cube());
                        real.apply(turn);
                    }
                    assert_eq!(instruction.expected().facelets(), real.facelets());
                    for piece in instruction.targets() {
                        let found = real.cubie_at(piece.position()).unwrap();
                        assert_eq!(found.home(), piece.home());
                        for face in Face::ALL {
                            if piece.home()[face.axis().index()] == face.sign() {
                                assert_eq!(found.direction_of(face), piece.direction_of(face));
                            }
                        }
                    }
                    let ticket = s.ticket();
                    s.dispatch(ticket, Preview(turns.len())).unwrap();
                    assert_eq!(s.demonstration().unwrap().facelets(), real.facelets());
                    s.dispatch(ticket, Observe(Evidence::Full(Box::new(real.clone())))).unwrap();
                    let Event::Committed(cp) = s.dispatch(ticket, Confirm).unwrap() else {
                        panic!()
                    };
                    assert_eq!(cp.confidence, Confidence::Verified);
                    assert_eq!(cp.position, s.ticket().position());
                    assert_eq!(cp.next, s.ticket().cursor());
                    assert_eq!(cp.cube.facelets(), real.facelets());
                    assert_eq!(cp.turns, turns);
                    assert_eq!(cp.face_turns, count);
                    assert!(cp.completed_stages >= progress);
                    progress = cp.completed_stages;
                }
                assert!(real.is_solved());
                assert_eq!(s.phase(), Phase::Complete);
                assert_eq!(progress, 7);
            }
        }
    }
    assert_eq!(holds, 7 * 24);
    assert!(groups > 0 && doubles > 0);
}

#[test]
fn interrupted_twists_keep_the_cursor_and_require_the_original_grip() {
    let mut s = start(&Cube::from_sequence(&parse_sequence("R U F").unwrap()));
    let mut interrupted = 0;
    while s.phase() != Phase::Complete {
        let key = s.ticket();
        let protected = s.protection().is_some();
        let before = s.confirmed().unwrap().clone();
        s.dispatch(key, Show(Unit::Turn)).unwrap();
        if protected {
            let expected = s.expected().unwrap().clone();
            let safe = s.protection().unwrap().start.clone();
            s.dispatch(s.ticket(), Preview(1)).unwrap();
            s.dispatch(s.ticket(), Pause).unwrap();
            s.dispatch(s.ticket(), Resume).unwrap();
            assert_eq!(s.comparison(), Some(&before));
            let changed = before.reoriented(&Rot::quarter_turns(Axis::Y, 1));
            let rotated = Cube::from_facelets(&changed.facelets()).unwrap();
            assert!(s.dispatch(s.ticket(), Correct(Box::new(rotated))).is_err());
            let rescanned = Cube::from_facelets(&before.facelets()).unwrap();
            s.dispatch(s.ticket(), Correct(Box::new(rescanned))).unwrap();
            assert!(matches!(s.dispatch(s.ticket(), Accept), Ok(Event::Resumed)));
            assert_eq!(s.ticket().cursor(), key.cursor());
            assert_eq!(s.step().unwrap().stage, Stage::TwistCorners);
            assert_eq!(s.protection().unwrap().start, safe);
            s.dispatch(s.ticket(), Show(Unit::Turn)).unwrap();
            assert_eq!(s.expected(), Some(&expected));
            interrupted += 1;
        }
        let Event::Committed(cp) = s.dispatch(s.ticket(), Confirm).unwrap() else { panic!() };
        assert_eq!(cp.protected.is_some(), s.protection().is_some());
    }
    assert!(interrupted >= 4);
    assert!(s.confirmed().unwrap().is_solved());
    assert!(s.protection().is_none());
}

#[test]
fn agreement_on_a_new_position_can_leave_protection_without_erasing_progress() {
    let mut s = start(&Cube::from_sequence(&parse_sequence("R U F").unwrap()));
    while s.protection().is_none() {
        s.dispatch(s.ticket(), Show(Unit::Group)).unwrap();
        s.dispatch(s.ticket(), Confirm).unwrap();
    }
    let previous = s.completed_stages();
    assert_eq!(previous, 6);
    s.dispatch(s.ticket(), Show(Unit::Turn)).unwrap();
    s.dispatch(s.ticket(), Help).unwrap();
    let corrected = Cube::from_sequence(&parse_sequence("L F").unwrap());
    assert!(!s.requires_original_grip(&corrected));
    s.dispatch(s.ticket(), Correct(Box::new(corrected.clone()))).unwrap();
    assert!(s.protection().is_some());
    s.dispatch(s.ticket(), Accept).unwrap();
    s.deliver(s.request().unwrap().run()).unwrap();
    assert!(s.protection().is_none());
    assert_eq!(s.confirmed(), Some(&corrected));
    assert_eq!(s.step().unwrap().stage, Stage::WhiteCross);
    assert_eq!(s.completed_stages(), previous);
}
