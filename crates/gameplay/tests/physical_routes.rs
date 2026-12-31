//! Other ways through the same solve: larger units, a short solution and the
//! way back to the lesson. All of them share one confirmed history.
use cube::{Cube, Turn, inverse_sequence, parse_sequence};
use gameplay::physical::{Command::*, Cursor, Event, Journal, Operation, Phase, Session, Unit};

const MIXED: &str = "R U2 F' L D B2 U' R2 F";

fn turns(notation: &str) -> Vec<Turn> {
    parse_sequence(notation).unwrap()
}

fn begin(cube: &Cube) -> (Session, Journal) {
    let mut session = Session::new(Cube::from_facelets(&cube.facelets()).unwrap());
    let Event::Agreed(start) = session.dispatch(session.ticket(), Accept).unwrap() else {
        panic!()
    };
    plan(&mut session);
    (session, Journal::begin(&start).unwrap())
}

fn plan(session: &mut Session) {
    session.deliver(session.request().unwrap().run()).unwrap();
}

fn confirm(session: &mut Session, journal: &mut Journal, unit: Unit) {
    session.dispatch(session.ticket(), Show(unit)).unwrap();
    let Event::Committed(done) = session.dispatch(session.ticket(), Confirm).unwrap() else {
        panic!()
    };
    journal.record(&done).unwrap();
}

/// A solution of the current position: everything so far, backwards.
fn way_back(journal: &Journal) -> Vec<Turn> {
    let mut done = turns(MIXED);
    for entry in journal.entries() {
        let Operation::Turns(turns) = &entry.operation else { panic!() };
        done.extend(turns);
    }
    inverse_sequence(&done)
}

fn finish(session: &mut Session, journal: &mut Journal) {
    for _ in 0..500 {
        if session.phase() == Phase::Complete {
            assert!(journal.is_complete());
            assert_eq!(journal.face_turns(), session.face_turns());
            return;
        }
        confirm(session, journal, Unit::Group);
    }
    panic!("the lesson does not end");
}

#[test]
fn another_unit_replaces_the_one_on_display() {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    let next = |session: &Session| session.step().unwrap().turns.clone();
    while next(&session).len() < 2 || next(&session)[0].is_whole_cube() {
        confirm(&mut session, &mut journal, Unit::Group);
    }
    let before = session.confirmed().unwrap().clone();
    session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
    let old = session.ticket();
    let one = session.instruction().unwrap().turns().to_vec();
    session.dispatch(old, Show(Unit::Group)).unwrap();
    let all = session.instruction().unwrap().turns().to_vec();
    assert!(all.len() > one.len() && all.starts_with(&one));
    assert!(session.dispatch(old, Confirm).is_err(), "that was for the single turn");
    assert_eq!(session.confirmed(), Some(&before));
    let mut after = before;
    after.apply_all(&all);
    assert_eq!(session.expected(), Some(&after));
}

#[test]
fn a_short_way_is_confirmed_turn_by_turn_in_the_same_history() {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    for _ in 0..3 {
        confirm(&mut session, &mut journal, Unit::Turn);
    }
    let (left, before) = (session.confirmed().unwrap().clone(), journal.entries().len());
    let way = way_back(&journal);
    let mut count = session.face_turns();
    session.dispatch(session.ticket(), Follow(way.clone())).unwrap();
    assert_eq!(session.remaining(), way);
    for (done, &turn) in way.iter().enumerate() {
        assert_eq!(session.phase(), Phase::Instructing);
        assert!(session.step().is_none(), "nothing is being taught");
        session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
        assert_eq!(session.instruction().unwrap().turns(), [turn]);
        let Event::Committed(checkpoint) = session.dispatch(session.ticket(), Confirm).unwrap()
        else {
            panic!()
        };
        count += usize::from(!turn.is_whole_cube());
        assert_eq!((checkpoint.stage, checkpoint.face_turns), (None, count));
        // The place is counted from where the lesson was left.
        assert_eq!(checkpoint.origin, left);
        assert_eq!(checkpoint.next, Cursor { step: done + 1, offset: 0 });
        journal.record(&checkpoint).unwrap();
        assert_eq!(session.remaining(), &way[done + 1..]);
    }
    assert_eq!(session.phase(), Phase::Complete);
    assert!(journal.is_complete());
    assert_eq!(journal.entries().len(), before + way.len());
}

#[test]
fn a_way_that_does_not_solve_the_cube_is_refused() {
    let (mut session, _) = begin(&Cube::from_sequence(&turns(MIXED)));
    let ticket = session.ticket();
    for wrong in ["", "R", "F' R2 U B2 D' L' F U2 R"] {
        assert!(session.dispatch(ticket, Follow(turns(wrong))).is_err(), "{wrong}");
        assert_eq!((session.ticket(), session.phase()), (ticket, Phase::Instructing));
        assert!(session.step().is_some());
    }
    assert!(session.dispatch(ticket, Teach).is_err(), "it already teaches");
}

/// Up to the middle of a corner twist, where only the lesson knows the way.
fn twisting() -> (Session, Journal) {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    while session.protection().is_none() {
        confirm(&mut session, &mut journal, Unit::Group);
    }
    while session.ticket().cursor().offset < 2 {
        confirm(&mut session, &mut journal, Unit::Turn);
    }
    (session, journal)
}

#[test]
fn a_look_at_the_short_way_costs_nothing_even_inside_a_twist() {
    let (mut session, mut journal) = twisting();
    let cursor = session.ticket().cursor();
    let step = session.step().cloned();
    let way = way_back(&journal);
    for shown in [false, true] {
        session.dispatch(session.ticket(), Follow(way.clone())).unwrap();
        if shown {
            session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
        }
        session.dispatch(session.ticket(), Teach).unwrap();
        assert_eq!(session.phase(), Phase::Instructing);
        assert_eq!(session.ticket().cursor(), cursor);
        assert_eq!(session.step().cloned(), step);
        assert!(session.protection().is_some());
    }
    finish(&mut session, &mut journal);
}

#[test]
fn the_lesson_goes_on_from_wherever_the_short_way_was_left() {
    for inside in [false, true] {
        for done in 1..9 {
            let (mut session, mut journal) =
                if inside { twisting() } else { begin(&Cube::from_sequence(&turns(MIXED))) };
            session.dispatch(session.ticket(), Follow(way_back(&journal))).unwrap();
            for _ in 0..done {
                confirm(&mut session, &mut journal, Unit::Turn);
            }
            // After quitting, nothing but the history is left.
            let mut restarted = Session::resume(&journal);
            let mut copy = journal.clone();
            assert_eq!(restarted.confirmed().unwrap(), session.confirmed().unwrap());
            restarted.dispatch(restarted.ticket(), Accept).unwrap();
            plan(&mut restarted);
            finish(&mut restarted, &mut copy);

            session.dispatch(session.ticket(), Teach).unwrap();
            assert_eq!(session.phase(), Phase::Planning);
            plan(&mut session);
            finish(&mut session, &mut journal);
        }
    }
}

#[test]
fn a_break_does_not_end_the_short_way() {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    session.dispatch(session.ticket(), Follow(way_back(&journal))).unwrap();
    confirm(&mut session, &mut journal, Unit::Turn);
    session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
    let left = session.remaining();
    session.dispatch(session.ticket(), Pause).unwrap();
    session.dispatch(session.ticket(), Resume).unwrap();
    assert!(session.is_rerouted());
    assert!(matches!(session.dispatch(session.ticket(), Accept), Ok(Event::Resumed)));
    assert_eq!(session.phase(), Phase::Instructing);
    assert_eq!(session.remaining(), left);
    finish(&mut session, &mut journal);
    assert_eq!(journal.face_turns(), 1 + left.len(), "no turn twice and none left out");
}

#[test]
fn another_cube_ends_the_short_way() {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    session.dispatch(session.ticket(), Follow(way_back(&journal))).unwrap();
    confirm(&mut session, &mut journal, Unit::Turn);
    session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
    session.dispatch(session.ticket(), Help).unwrap();
    let mut other = session.confirmed().unwrap().clone();
    other.apply_all(&turns("R U"));
    session.dispatch(session.ticket(), Correct(Box::new(other))).unwrap();
    assert!(matches!(session.dispatch(session.ticket(), Accept), Ok(Event::Agreed(_))));
    assert!(!session.is_rerouted());
    plan(&mut session);
    assert!(session.step().is_some());
}

#[test]
fn what_is_left_of_the_lesson_solves_the_cube() {
    let (mut session, mut journal) = begin(&Cube::from_sequence(&turns(MIXED)));
    for _ in 0..12 {
        let mut cube = session.confirmed().unwrap().clone();
        cube.apply_all(&session.remaining());
        assert!(cube.is_solved());
        confirm(&mut session, &mut journal, Unit::Turn);
    }
}
