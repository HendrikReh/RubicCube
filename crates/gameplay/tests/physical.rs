use cube::{Cube, Face, method::Stage, parse_sequence};
use gameplay::physical::{Command::*, Confidence, Event, Evidence, Phase, Session, Unit};

fn position(turns: &str) -> Cube {
    Cube::from_sequence(&parse_sequence(turns).unwrap())
}

fn planned(cube: Cube) -> Session {
    let mut s = Session::new(cube);
    s.dispatch(s.ticket(), Accept).unwrap();
    let result = s.request().unwrap().run();
    s.deliver(result).unwrap();
    assert_eq!(s.phase(), Phase::Instructing);
    s
}

#[test]
fn previewing_a_regrip_never_turns_the_physical_cube() {
    let start = position("R U F");
    let mut s = planned(start.clone());
    s.dispatch(s.ticket(), Show(Unit::Group)).unwrap();
    let ticket = s.ticket();
    let expected = s.expected().unwrap().clone();
    assert_eq!(expected.center_color(Face::U), Face::D);
    assert_eq!(expected.center_color(Face::F), Face::F);
    assert_eq!(expected.center_color(Face::L), Face::R);
    for cursor in [1, 0, 1] {
        s.dispatch(ticket, Preview(cursor)).unwrap();
        assert_eq!(s.demonstration(), Some(if cursor == 1 { &expected } else { &start }));
        assert_eq!(s.confirmed(), Some(&start));
    }
    s.dispatch(ticket, Observe(Evidence::Partial)).unwrap();
    assert_eq!(s.confidence(), Confidence::PartiallyVerified);
    assert_eq!(s.confirmed(), Some(&start));
    let Event::Committed(checkpoint) = s.dispatch(ticket, Confirm).unwrap() else { panic!() };
    assert_eq!(checkpoint.cube, expected);
    assert_eq!(checkpoint.confidence, Confidence::UserConfirmed);
    assert_eq!(s.face_turns(), 0);
    assert_eq!(s.confirmed(), Some(&expected));
    assert!(s.dispatch(ticket, Confirm).is_err());
}

#[test]
fn solved_cube_stops_at_comparison_without_a_job_or_instruction() {
    let mut s = Session::new(position("z2"));
    assert!(s.confirmed().is_none());
    s.dispatch(s.ticket(), Accept).unwrap();
    assert_eq!(s.phase(), Phase::Complete);
    assert!(s.request().is_none());
    assert!(s.expected().is_none());
    assert_eq!(s.completed_stages(), Stage::ALL.len());
}

#[test]
fn replacing_or_correcting_a_position_cancels_the_old_worker() {
    let mut s = Session::new(position("F"));
    for _ in 0..12 {
        s.dispatch(s.ticket(), Accept).unwrap();
        let old = s.request().unwrap();
        let late = old.run();
        s.dispatch(s.ticket(), Replace(Box::new(position("F")))).unwrap();
        assert!(old.cancelled());
        assert_ne!(old.ticket().position().session(), s.ticket().position().session());
        assert!(s.deliver(late).is_err());
    }
    s.dispatch(s.ticket(), Accept).unwrap();
    let old = s.request().unwrap();
    let late = old.run();
    s.dispatch(s.ticket(), Correct(Box::new(position("D")))).unwrap();
    assert!(old.cancelled());
    assert_eq!(s.confirmed(), Some(&position("F")));
    assert_eq!(s.comparison(), Some(&position("D")));
    let Event::Agreed(checkpoint) = s.dispatch(s.ticket(), Accept).unwrap() else { panic!() };
    assert_eq!(checkpoint.cube, position("D"));
    assert_ne!(old.ticket().position().revision(), s.ticket().position().revision());
    assert!(s.deliver(late).is_err());
    let current = s.request().unwrap();
    s.dispatch(s.ticket(), Exit).unwrap();
    assert!(current.cancelled());
    assert!(s.deliver(current.run()).is_err());
}

#[test]
fn pause_rejects_late_success_and_failure_without_consuming_the_replacement() {
    let mut s = Session::new(position("B R F"));
    s.dispatch(s.ticket(), Accept).unwrap();
    let job = s.request().unwrap();
    let late = job.run();
    s.dispatch(s.ticket(), Pause).unwrap();
    assert!(job.cancelled());
    let cancelled = job.run();
    s.dispatch(s.ticket(), Resume).unwrap();
    assert_eq!(s.phase(), Phase::Comparing);
    assert!(matches!(s.dispatch(s.ticket(), Accept), Ok(Event::Resumed)));
    let next = s.request().unwrap();
    assert_eq!(job.ticket().position(), next.ticket().position());
    assert_ne!(job.ticket(), next.ticket());
    for stale in [late, cancelled] {
        assert!(s.deliver(stale).is_err());
        assert_eq!(s.request().unwrap().ticket(), next.ticket());
        assert!(!next.cancelled());
    }
    let duplicate = next.run();
    s.deliver(next.run()).unwrap();
    assert!(s.deliver(duplicate).is_err());
    let orphan = {
        let mut other = Session::new(position("B R F"));
        other.dispatch(other.ticket(), Accept).unwrap();
        let job = other.request().unwrap();
        assert!(other.deliver(next.run()).is_err());
        job
    };
    assert!(orphan.cancelled());
}

#[test]
fn a_contradiction_blocks_confirmation_until_fresh_agreement() {
    let start = position("U B R");
    let mut s = planned(start.clone());
    s.dispatch(s.ticket(), Show(Unit::Turn)).unwrap();
    let key = s.ticket();
    let expected = s.expected().unwrap().clone();
    assert!(s.dispatch(key, Preview(usize::MAX)).is_err());
    assert_eq!(s.demonstration(), Some(&start));
    s.dispatch(key, Observe(Evidence::Full(Box::new(expected)))).unwrap();
    assert_eq!(s.confidence(), Confidence::Verified);
    assert_eq!(s.confirmed(), Some(&start));
    s.dispatch(key, Observe(Evidence::Contradiction)).unwrap();
    assert_eq!(s.confidence(), Confidence::Desynchronized);
    assert!(s.dispatch(s.ticket(), Confirm).is_err());
    s.dispatch(s.ticket(), Correct(Box::new(start.clone()))).unwrap();
    s.dispatch(s.ticket(), Accept).unwrap();
    s.dispatch(s.ticket(), Show(Unit::Turn)).unwrap();
    assert!(s.dispatch(key, Confirm).is_err());
    assert!(s.dispatch(key, Observe(Evidence::Contradiction)).is_err());
    assert_eq!(s.confirmed(), Some(&start));
    let once = s.ticket();
    s.dispatch(once, Confirm).unwrap();
    s.dispatch(s.ticket(), Show(Unit::Turn)).unwrap();
    let before = s.ticket();
    assert!(s.dispatch(once, Confirm).is_err());
    assert_eq!(s.ticket(), before);
}
