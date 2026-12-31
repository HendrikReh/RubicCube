use acquisition::{
    Confidence, Diagnosis, Draft, EditError, Evidence, Overwrite, Provenance, Scheme, Snapshot,
    Source, hold,
};
use cube::{Cancellation, Cube, Face, parse_sequence};

fn restore(from: &Snapshot) -> Snapshot {
    let evidence = from.cells().map(|cell| cell.evidence());
    Snapshot::restore(from.scheme().clone(), from.hold(), from.source(), &evidence).unwrap()
}

fn assert_same(a: &Snapshot, b: &Snapshot) {
    assert_eq!(a.cells().map(|c| c.evidence()), b.cells().map(|c| c.evidence()));
    assert_eq!((a.scheme(), a.hold(), a.source()), (b.scheme(), b.hold(), b.source()));
}

/// Every kind of evidence that editing can leave behind has to come back.
#[test]
fn drafts_from_every_source_and_hold_survive_a_restart() {
    let labels = ["Ivory", "Blue", "Pink", "Lemon", "Green", "Orange"].map(String::from);
    let scheme = Scheme::new(labels).unwrap();
    let mut holds = 0;
    for top in Face::ALL {
        for front in Face::ALL {
            let Ok(grip) = hold(top, front) else { continue };
            holds += 1;
            let cube = Cube::from_sequence(&parse_sequence("R U F L2").unwrap()).reoriented(&grip);
            let colours = cube.facelets();

            let mut draft = Draft::new(scheme.clone(), grip);
            assert_same(&draft, &restore(&draft));
            for index in (0..54).filter(|i| i % 9 != 4 && *i != 7) {
                draft.paint(index, Some(colours[index])).unwrap();
            }
            draft.paint(8, None).unwrap();
            draft.rotate(Face::R, 1);
            assert_same(&draft, &restore(&draft));
            draft.rotate(Face::R, 3);
            draft.paint(8, Some(colours[8])).unwrap();
            let Diagnosis::Unique(found) = draft.diagnose(&[], 100, &Cancellation::default())
            else {
                panic!()
            };
            draft.accept(&found).unwrap();
            assert_eq!(draft.cells()[7].provenance, Provenance::Inferred);
            assert_same(&draft, &restore(&draft));

            draft.switch(Source::Photo);
            let capture = draft.capture(top, front).unwrap();
            let samples = std::array::from_fn(|i| {
                let colour = if i == 3 { None } else { Some(colours[18 + i]) };
                capture.sample(colour, if i == 0 { Confidence::Doubtful } else { Confidence::High })
            });
            draft.observe(samples, Overwrite::Replace).unwrap();
            assert_same(&draft, &restore(&draft));

            let known = Draft::from_scramble(scheme.clone(), grip, "R U x M").unwrap();
            assert_same(&known, &restore(&known));
        }
    }
    assert_eq!(holds, 24);
}

#[test]
fn a_restored_draft_rejects_results_from_before_the_restart() {
    let mut draft = Draft::from_scramble(Scheme::default(), cube::Rot::IDENTITY, "R U").unwrap();
    let before = draft.validate().unwrap();
    let saved = restore(&draft);
    let mut again = Draft::from(saved.clone());
    assert_eq!(again.confirm(before.clone()).unwrap_err(), EditError::Stale);
    assert_eq!(again.accept(&before).unwrap_err(), EditError::Stale);
    // Two drafts from the same snapshot do not share an identity either.
    let other = Draft::from(saved.clone()).validate().unwrap();
    assert_eq!(again.confirm(other).unwrap_err(), EditError::Stale);
    assert_eq!(again.confirm(saved.validate().unwrap()).unwrap_err(), EditError::Stale);
    assert!(!again.undo() && !again.redo(), "undo starts afresh");
    let current = again.validate().unwrap();
    assert!(again.confirm(current).is_ok());
    assert!(draft.confirm(before).is_ok(), "the original is unaffected");
}

#[test]
fn evidence_that_no_edit_produces_is_rejected() {
    use {Confidence as C, Provenance as P};
    let draft = Draft::new(Scheme::default(), cube::Rot::IDENTITY);
    let good = draft.cells().map(|cell| cell.evidence());
    let restore = |cells: &[Evidence; 54]| {
        Snapshot::restore(Scheme::default(), draft.hold(), Source::Manual, cells)
    };
    assert!(restore(&good).is_ok());
    let mut accepted = 0;
    for colour in [None, Some(Face::U)] {
        for provenance in [P::Unknown, P::Observed, P::Inferred, P::Confirmed] {
            for confidence in [C::Unknown, C::Doubtful, C::High] {
                let mut cells = good;
                cells[7] = Evidence { colour, source: Source::Manual, provenance, confidence };
                match restore(&cells) {
                    Ok(_) => accepted += 1,
                    Err(error) => assert_eq!(error.index, 7),
                }
            }
        }
    }
    assert_eq!(accepted, 6);
    for face in Face::ALL {
        for colour in [None, Some(Face::ALL[(face.index() + 1) % 6])] {
            let mut cells = good;
            cells[9 * face.index() + 4].colour = colour;
            assert_eq!(restore(&cells).unwrap_err().index, 9 * face.index() + 4);
        }
    }
}
