//! Exercise the app's handoff without a window or device. Acquisition is a
//! test-only dependency here. Both production libraries depend on cube alone.
use acquisition::{Diagnosis, Draft, EditError, Scheme, hold};
use cube::{Cancellation, Cube, Face, parse_sequence};
use gameplay::physical::{Command::*, Event, Phase, Session, Unit};

#[test]
fn hand_written_cube_reaches_solved_after_review_and_regrips() {
    let labels = ["Ivory", "Blue", "Pink", "Lemon", "Green", "Orange"];
    let scheme = Scheme::new(labels.map(String::from)).unwrap();
    let grip = hold(Face::L, Face::F).unwrap();
    let mut real = Cube::from_sequence(&parse_sequence("R U B L2 F' D").unwrap()).reoriented(&grip);
    let mut draft = Draft::new(scheme.clone(), grip);
    for (index, colour) in real.facelets().into_iter().enumerate() {
        if index % 9 != 4 && index != 5 {
            draft.paint(index, scheme.colour(labels[colour.index()])).unwrap();
        }
    }
    assert!(draft.validate().is_err());
    let Diagnosis::Unique(proposal) = draft.diagnose(&[], 64, &Cancellation::default()) else {
        panic!("one missing sticker should have exactly one completion");
    };
    assert_eq!(draft.confirm(proposal.clone()).unwrap_err(), EditError::NeedsReview);
    draft.accept(&proposal).unwrap();
    let preview = draft.validate().unwrap();
    assert_eq!(preview.facelets(), &real.facelets());
    let confirmed = draft.confirm(preview).unwrap();
    assert_eq!(confirmed.scheme(), &scheme);
    let mut session = Session::new(confirmed.cube().clone());
    assert_eq!(session.comparison().unwrap().orientation(), grip);
    session.dispatch(session.ticket(), Accept).unwrap();
    session.deliver(session.request().unwrap().run()).unwrap();
    for _ in 0..500 {
        if session.phase() == Phase::Complete {
            break;
        }
        session.dispatch(session.ticket(), Show(Unit::Turn)).unwrap();
        let token = session.ticket();
        let turn = session.instruction().unwrap().turns()[0];
        let before = real.facelets();
        session.dispatch(token, Preview(1)).unwrap();
        assert_eq!(session.confirmed().unwrap().facelets(), before);
        real.apply(turn);
        assert_eq!(session.expected().unwrap().facelets(), real.facelets());
        let Event::Committed(cp) = session.dispatch(token, Confirm).unwrap() else { panic!() };
        assert_eq!(cp.cube.facelets(), real.facelets());
        assert_eq!(cp.cube.orientation(), real.orientation());
    }
    assert_eq!(session.phase(), Phase::Complete);
    assert!(real.is_solved());
}
