//! A session can only return through the confirmed history. Every test
//! rebuilds it from sticker colours, just as a file on disk would.
use cube::{Axis, Cube, Rot, method::Stage, parse_sequence};
use gameplay::physical::{
    Checkpoint, Command::*, Cursor, Entry, Event, Evidence, Journal, Lesson, Operation, Phase,
    Protection, Return, Session, Unit,
};

fn held(notation: &str) -> Cube {
    let cube = Cube::from_sequence(&parse_sequence(notation).unwrap());
    Cube::from_facelets(&cube.facelets()).unwrap()
}

fn agree(s: &mut Session) -> Box<Checkpoint> {
    let Ok(Event::Agreed(checkpoint)) = s.dispatch(s.ticket(), Accept) else { panic!() };
    checkpoint
}

fn plan(s: &mut Session) {
    let response = s.request().unwrap().run();
    assert!(matches!(s.deliver(response), Ok(Event::Planned)));
}

fn begin(notation: &str) -> (Session, Journal) {
    let mut s = Session::new(held(notation));
    let journal = Journal::begin(&agree(&mut s)).unwrap();
    if s.phase() == Phase::Planning {
        plan(&mut s);
    }
    (s, journal)
}

fn step(s: &mut Session, unit: Unit) -> Box<Checkpoint> {
    s.dispatch(s.ticket(), Show(unit)).unwrap();
    let Ok(Event::Committed(checkpoint)) = s.dispatch(s.ticket(), Confirm) else { panic!() };
    checkpoint
}

/// Drop everything a sticker grid cannot show, including centre spins.
fn stored(journal: &Journal) -> Journal {
    let flat = |cube: &Cube| Cube::from_facelets(&cube.facelets()).unwrap();
    let entries = journal
        .entries()
        .iter()
        .map(|entry| Entry {
            operation: match &entry.operation {
                Operation::Turns(turns) => Operation::Turns(turns.clone()),
                Operation::Corrected(cube) => Operation::Corrected(Box::new(flat(cube))),
            },
            ..*entry
        })
        .collect();
    let mut lesson = journal.lesson().clone();
    if let Some(protected) = &mut lesson.protected {
        protected.start = flat(&protected.start);
    }
    Journal::restore(flat(journal.start()), entries, lesson).unwrap()
}

#[test]
fn every_confirmed_unit_survives_a_restart_with_the_same_next_instruction() {
    let (mut s, mut journal) = begin("R U F L2 D' B");
    let mut twists = 0;
    let mut units = 0;
    while s.phase() != Phase::Complete {
        let size = if units % 3 == 0 { Unit::Group } else { Unit::Turn };
        let before = s.step().unwrap().stage;
        journal.record(&step(&mut s, size)).unwrap();
        assert_eq!(journal.entries().last().unwrap().stage, Some(before));
        units += 1;

        let mut again = Session::resume(&stored(&journal));
        assert_eq!(again.phase(), Phase::Comparing, "a restart always compares first");
        assert!(again.expected().is_none() && again.demonstration().is_none());
        assert_eq!(again.comparison().unwrap().facelets(), s.confirmed().unwrap().facelets());
        assert_eq!(again.face_turns(), s.face_turns());
        assert_eq!(again.completed_stages(), s.completed_stages());
        assert_ne!(again.ticket().position().session(), s.ticket().position().session());
        assert!(matches!(again.dispatch(again.ticket(), Accept), Ok(Event::Resumed)));
        if s.phase() == Phase::Complete {
            assert_eq!(again.phase(), Phase::Complete);
            break;
        }
        plan(&mut again);
        assert_eq!(again.ticket().cursor(), s.ticket().cursor());
        assert_eq!(again.step(), s.step());
        assert_eq!(again.protection().is_some(), s.protection().is_some());
        if let (Some(a), Some(b)) = (again.protection(), s.protection()) {
            assert_eq!(a.start.facelets(), b.start.facelets());
            assert_eq!(a.cursor, b.cursor);
            twists += 1;
        }
        // Continue on the restored copy, so that errors would accumulate.
        s = again;
        journal = stored(&journal);
    }
    assert!(twists >= 4, "the final twist was interrupted {twists} times");
    assert!(journal.is_complete() && journal.position().is_solved());
    assert_eq!(journal.entries().len(), units);
}

#[test]
fn a_demonstration_or_an_open_instruction_never_reaches_the_journal() {
    let (mut s, mut journal) = begin("R U F");
    journal.record(&step(&mut s, Unit::Turn)).unwrap();
    let confirmed = s.confirmed().unwrap().facelets();
    s.dispatch(s.ticket(), Show(Unit::Group)).unwrap();
    s.dispatch(s.ticket(), Preview(1)).unwrap();
    s.dispatch(s.ticket(), Observe(Evidence::Full(Box::new(s.expected().unwrap().clone()))))
        .unwrap();
    assert_ne!(s.demonstration().unwrap().facelets(), confirmed);
    let again = Session::resume(&stored(&journal));
    assert_eq!(again.comparison().unwrap().facelets(), confirmed);
    assert!(again.demonstration().is_none() && again.instruction().is_none());
}

#[test]
fn the_four_answers_on_return_lead_to_a_comparison_or_a_new_session() {
    let (mut s, mut journal) = begin("R U F");
    for _ in 0..3 {
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
    let position = journal.position().clone();
    let back = || Session::resume(&stored(&journal));

    let mut same = back();
    let command = same.returning(Return::Matches).unwrap();
    assert!(matches!(same.dispatch(same.ticket(), command), Ok(Event::Resumed)));
    plan(&mut same);
    assert_eq!(same.ticket().cursor(), journal.lesson().next);

    let turns = parse_sequence("R2 y U'").unwrap();
    let mut moved = back();
    let command = moved.returning(Return::Moved(turns.clone())).unwrap();
    assert!(matches!(moved.dispatch(moved.ticket(), command), Ok(Event::Comparing)));
    assert_eq!(moved.confirmed().unwrap().facelets(), position.facelets());
    let mut real = position.clone();
    real.apply_all(&turns);
    assert_eq!(moved.comparison().unwrap().facelets(), real.facelets());
    let mut history = stored(&journal);
    history.record(&agree(&mut moved)).unwrap();
    plan(&mut moved);
    history.record(&step(&mut moved, Unit::Turn)).unwrap();
    assert_eq!(history.lesson().from, 4, "the lesson starts at the correction");
    assert_eq!(moved.face_turns(), history.face_turns());
    stored(&history);

    let mut scanned = back();
    let other = held("L F");
    let command = scanned.returning(Return::Rescanned(Box::new(other.clone()))).unwrap();
    scanned.dispatch(scanned.ticket(), command).unwrap();
    let mut history = stored(&journal);
    history.record(&agree(&mut scanned)).unwrap();
    assert_eq!(history.position().facelets(), other.facelets());
    assert_eq!(history.start().facelets(), journal.start().facelets());

    let mut fresh = back();
    let old = fresh.ticket();
    let command = fresh.returning(Return::New(Box::new(other.clone()))).unwrap();
    fresh.dispatch(old, command).unwrap();
    assert_ne!(fresh.ticket().position().session(), old.position().session());
    assert!(fresh.confirmed().is_none() && fresh.face_turns() == 0);

    // The question only makes sense while an agreed position is compared.
    assert!(same.returning(Return::Matches).is_err());
    assert!(fresh.returning(Return::Matches).is_err());
}

#[test]
fn a_twist_resumed_in_another_grip_asks_for_the_original_one() {
    let (mut s, mut journal) = begin("R U F");
    while s.protection().is_none() {
        journal.record(&step(&mut s, Unit::Group)).unwrap();
    }
    journal.record(&step(&mut s, Unit::Turn)).unwrap();
    let mut again = Session::resume(&stored(&journal));
    let turned = journal.position().reoriented(&Rot::quarter_turns(Axis::Y, 1));
    let turned = Cube::from_facelets(&turned.facelets()).unwrap();
    assert!(again.requires_original_grip(&turned), "known before any plan has been rebuilt");
    let command = again.returning(Return::Rescanned(Box::new(turned))).unwrap();
    assert!(again.dispatch(again.ticket(), command).is_err());
    let command = again.returning(Return::Matches).unwrap();
    again.dispatch(again.ticket(), command).unwrap();
    plan(&mut again);
    assert_eq!(again.step().unwrap().stage, Stage::TwistCorners);
}

/// A later version may teach in another order. Its plan no longer reaches
/// the saved cursor, so the lesson starts again at the agreed position.
#[test]
fn a_cursor_from_another_planner_starts_a_new_lesson_at_the_agreed_position() {
    let (mut s, mut journal) = begin("R U F");
    for _ in 0..4 {
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
    let foreign = Lesson { next: Cursor { step: 0, offset: 0 }, ..journal.lesson().clone() };
    assert_ne!(foreign.next, journal.lesson().next);
    let mut journal =
        Journal::restore(journal.start().clone(), journal.entries().to_vec(), foreign).unwrap();
    let mut again = Session::resume(&journal);
    again.dispatch(again.ticket(), Accept).unwrap();
    plan(&mut again);
    assert_eq!(again.ticket().cursor(), Cursor::default());
    assert_eq!(again.confirmed().unwrap().facelets(), journal.position().facelets());
    while again.phase() != Phase::Complete {
        journal.record(&step(&mut again, Unit::Group)).unwrap();
        journal = stored(&journal);
        assert_eq!(journal.lesson().from, 4);
    }
    assert!(journal.is_complete());
}

#[test]
fn a_solved_start_and_repeated_checkpoints_leave_no_phantom_entries() {
    let (s, journal) = begin("");
    assert_eq!(s.phase(), Phase::Complete);
    assert!(journal.is_complete() && journal.entries().is_empty());
    let mut again = Session::resume(&stored(&journal));
    again.dispatch(again.ticket(), Accept).unwrap();
    assert_eq!(again.phase(), Phase::Complete);

    let (mut s, mut journal) = begin("R U F");
    let first = step(&mut s, Unit::Turn);
    let second = step(&mut s, Unit::Turn);
    assert!(journal.record(&second).is_err(), "a gap in the order");
    journal.record(&first).unwrap();
    assert!(journal.record(&first).is_err(), "the same checkpoint twice");
    journal.record(&second).unwrap();
    assert_eq!(journal.entries().len(), 2);
    assert!(Journal::begin(&second).is_err(), "a history starts with an agreement");
    let mut third = step(&mut s, Unit::Turn);
    third.origin = held("L");
    assert!(journal.record(&third).is_err(), "a lesson that starts somewhere else");
    assert_eq!(journal.entries().len(), 2);
    let (mut other, _) = begin("L D");
    assert!(journal.record(&step(&mut other, Unit::Turn)).is_err());
}

#[test]
fn inconsistent_histories_are_rejected() {
    let (mut s, mut journal) = begin("R U F");
    while s.protection().is_none() {
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
    journal.record(&step(&mut s, Unit::Turn)).unwrap();
    let entries = journal.entries().to_vec();
    let lesson = journal.lesson().clone();
    let restore = |entries: Vec<Entry>, lesson: Lesson| {
        Journal::restore(journal.start().clone(), entries, lesson)
    };
    assert!(restore(entries.clone(), lesson.clone()).is_ok());

    let with = |operation| {
        let mut changed = entries.clone();
        changed.push(Entry { operation, ..entries[0] });
        changed
    };
    let same = Operation::Corrected(Box::new(journal.position().clone()));
    let moved = Operation::Corrected(Box::new(held("L")));
    assert!(restore(with(Operation::Turns(Vec::new())), lesson.clone()).is_err());
    assert!(restore(with(same), lesson.clone()).is_err(), "a correction changes something");
    // Whether the lesson can go on after a correction shows in its plan.
    let unsure = restore(with(moved.clone()), lesson.clone()).unwrap();
    let mut again = Session::resume(&unsure);
    again.dispatch(again.ticket(), Accept).unwrap();
    plan(&mut again);
    assert_eq!(again.ticket().cursor(), Cursor::default());
    assert!(again.protection().is_none());
    let from = entries.len() + 1;
    let restarted = Lesson { from, completed: 6, ..Lesson::default() };
    assert!(restore(with(moved), restarted).is_ok());

    let total = entries.len();
    for wrong in [
        Lesson { from: total + 1, ..Lesson::default() },
        Lesson { completed: 8, ..lesson.clone() },
        Lesson { next: Cursor { step: usize::MAX, offset: 1 }, ..lesson.clone() },
        Lesson { next: Cursor { step: 0, offset: 10_000 }, ..lesson.clone() },
        Lesson {
            protected: Some(Protection { start: held("L"), ..lesson.protected.clone().unwrap() }),
            ..lesson.clone()
        },
        Lesson {
            protected: Some(Protection {
                cursor: Cursor { step: lesson.next.step + 1, offset: 0 },
                ..lesson.protected.clone().unwrap()
            }),
            ..lesson.clone()
        },
    ] {
        assert!(restore(entries.clone(), wrong.clone()).is_err(), "accepted {wrong:?}");
    }
}

#[test]
fn a_finished_cube_scrambled_again_keeps_its_achievements_and_a_valid_history() {
    let (mut s, mut journal) = begin("R");
    while s.phase() != Phase::Complete {
        journal.record(&step(&mut s, Unit::Group)).unwrap();
    }
    let mut again = Session::resume(&stored(&journal));
    let command = again.returning(Return::Rescanned(Box::new(held("L F")))).unwrap();
    again.dispatch(again.ticket(), command).unwrap();
    journal.record(&agree(&mut again)).unwrap();
    assert_eq!(journal.lesson().completed, 7);
    assert!(!journal.is_complete(), "the cube is no longer solved");
    let mut again = Session::resume(&stored(&journal));
    again.dispatch(again.ticket(), Accept).unwrap();
    plan(&mut again);
    assert_eq!(again.step().unwrap().stage, Stage::WhiteCross);
}

#[test]
fn a_protected_twist_with_the_wrong_cursor_is_planned_again() {
    let (mut s, mut journal) = begin("R U F");
    while s.protection().is_none() {
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
    journal.record(&step(&mut s, Unit::Turn)).unwrap();
    let mut lesson = journal.lesson().clone();
    lesson.protected.as_mut().unwrap().cursor = Cursor::default();
    let journal =
        Journal::restore(journal.start().clone(), journal.entries().to_vec(), lesson).unwrap();
    let mut again = Session::resume(&journal);
    again.dispatch(again.ticket(), Accept).unwrap();
    plan(&mut again);
    assert_eq!(again.ticket().cursor(), Cursor::default());
    // Inside a round the planner cannot recognise the twist by itself. It
    // starts over with a legal plan rather than trusting the wrong cursor.
    assert_eq!(again.step().unwrap().stage, Stage::WhiteCross);
    assert!(again.protection().is_none());
    while again.phase() != Phase::Complete {
        step(&mut again, Unit::Group);
    }
    assert!(again.confirmed().unwrap().is_solved());
}

/// Turns made while the app was closed are usually the ones it asked for.
#[test]
fn turns_the_lesson_was_waiting_for_continue_it() {
    let mut twists = 0;
    {
        let (mut s, mut journal) = begin("R U F");
        while s.phase() != Phase::Complete {
            let next = s.ticket().cursor();
            let step_now = s.step().unwrap().clone();
            let remaining = &step_now.turns[next.offset..];
            for count in 1..=remaining.len() {
                if count > 2 && count < remaining.len() {
                    continue;
                }
                let mut history = stored(&journal);
                let mut again = Session::resume(&history);
                let moved = Return::Moved(remaining[..count].to_vec());
                let command = again.returning(moved).unwrap();
                again.dispatch(again.ticket(), command).unwrap();
                history.record(&agree(&mut again)).unwrap();
                // Quitting right after the agreement must not lose the place.
                for mut again in [again, Session::resume(&stored(&history))] {
                    if again.phase() == Phase::Comparing {
                        again.dispatch(again.ticket(), Accept).unwrap();
                    }
                    let mut history = stored(&history);
                    if again.phase() == Phase::Complete {
                        assert!(again.confirmed().unwrap().is_solved());
                        continue;
                    }
                    plan(&mut again);
                    let expected = if count == remaining.len() {
                        Cursor { step: next.step + 1, offset: 0 }
                    } else {
                        Cursor { offset: next.offset + count, ..next }
                    };
                    if again.phase() == Phase::Complete {
                        continue;
                    }
                    assert_eq!(again.ticket().cursor(), expected, "{:?}", step_now.stage);
                    twists += usize::from(again.protection().is_some());
                    history.record(&step(&mut again, Unit::Turn)).unwrap();
                    let mut last = Session::resume(&stored(&history));
                    last.dispatch(last.ticket(), Accept).unwrap();
                    if last.phase() == Phase::Planning {
                        plan(&mut last);
                    }
                    assert_eq!(last.ticket().cursor(), again.ticket().cursor());
                    assert_eq!(last.step(), again.step());
                }
            }
            journal.record(&step(&mut s, Unit::Turn)).unwrap();
        }
    }
    assert!(twists > 20, "only {twists} inside the final twists");
}

/// Turns of the step after that could start a twist that nobody has explained.
#[test]
fn a_position_beyond_the_current_step_starts_a_new_lesson() {
    let (mut s, mut journal) = begin("R U F");
    let mut twists = 0;
    while s.phase() != Phase::Complete {
        let mut ahead = Session::resume(&stored(&journal));
        ahead.dispatch(ahead.ticket(), Accept).unwrap();
        plan(&mut ahead);
        let mut turns = ahead.step().unwrap().turns.clone();
        while ahead.ticket().cursor().step == s.ticket().cursor().step {
            step(&mut ahead, Unit::Group);
        }
        if let Some(next) = ahead.step() {
            twists += usize::from(next.stage == Stage::TwistCorners);
            turns.push(next.turns[0]);
            let mut again = Session::resume(&stored(&journal));
            let command = again.returning(Return::Moved(turns)).unwrap();
            again.dispatch(again.ticket(), command).unwrap();
            agree(&mut again);
            if again.phase() != Phase::Complete {
                plan(&mut again);
                assert_eq!(again.ticket().cursor(), Cursor::default());
            }
        }
        let here = s.ticket().cursor().step;
        while s.phase() != Phase::Complete && s.ticket().cursor().step == here {
            journal.record(&step(&mut s, Unit::Group)).unwrap();
        }
    }
    assert!(twists > 0);
}

#[test]
fn other_turns_at_any_point_lead_to_a_plan_from_the_agreed_position() {
    let (mut s, mut journal) = begin("R U F");
    while s.phase() != Phase::Complete {
        for other in ["R'", "D", "L2", "y R'"] {
            let turns = parse_sequence(other).unwrap();
            let mut history = stored(&journal);
            let mut again = Session::resume(&history);
            let command = again.returning(Return::Moved(turns)).unwrap();
            again.dispatch(again.ticket(), command).unwrap();
            history.record(&agree(&mut again)).unwrap();
            if again.phase() == Phase::Planning {
                plan(&mut again);
            }
            if again.phase() != Phase::Complete {
                history.record(&step(&mut again, Unit::Group)).unwrap();
            }
            // Finishing a few of them is enough.
            while other == "D" && again.phase() != Phase::Complete {
                history.record(&step(&mut again, Unit::Group)).unwrap();
            }
            history = stored(&history);
            assert_eq!(history.is_complete(), again.phase() == Phase::Complete);
        }
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
}

#[test]
fn more_turns_add_to_the_cube_already_shown() {
    let (mut s, mut journal) = begin("R U F");
    journal.record(&step(&mut s, Unit::Turn)).unwrap();
    let mut again = Session::resume(&stored(&journal));
    let mut real = journal.position().clone();
    for next in ["R", "U"] {
        let turns = parse_sequence(next).unwrap();
        real.apply_all(&turns);
        let command = again.returning(Return::Moved(turns)).unwrap();
        again.dispatch(again.ticket(), command).unwrap();
        assert_eq!(again.comparison().unwrap().facelets(), real.facelets());
    }
}

/// Some sequences pass through the solved cube before their last turn.
#[test]
fn a_cube_solved_in_the_middle_of_a_step_is_finished() {
    let (mut s, mut journal) = begin("D' L D");
    while s.phase() != Phase::Complete {
        assert!(!s.confirmed().unwrap().is_solved(), "nothing left to teach");
        journal.record(&step(&mut s, Unit::Turn)).unwrap();
    }
    assert!(s.confirmed().unwrap().is_solved());
    assert!(journal.is_complete());
    let mut again = Session::resume(&stored(&journal));
    again.dispatch(again.ticket(), Accept).unwrap();
    assert_eq!(again.phase(), Phase::Complete);
}
