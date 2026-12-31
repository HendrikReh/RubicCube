use acquisition::{
    Confidence, Conflict, Diagnosis, Draft, EditError, Overwrite, Provenance, Scheme, Source,
};
use cube::{
    Cancellation, Cube,
    Face::{self, *},
    FaceletError, InvalidState, Rot, parse_sequence,
};

fn draft(moves: &str) -> Draft {
    Draft::from_scramble(Scheme::default(), Rot::IDENTITY, moves).unwrap()
}

fn diagnose(d: &Draft, faces: &[Face]) -> Diagnosis {
    d.diagnose(faces, 65536, &Cancellation::default())
}

#[test]
fn confirmation_binds_the_current_revision_scheme_and_grip() {
    let mut d = draft("M E R U z");
    let other = draft("M E R U z").validate().unwrap();
    assert_eq!(d.confirm(other).unwrap_err(), EditError::Stale);
    let stale = d.validate().unwrap();
    let scheme =
        Scheme::new(["white", "blue", "red", "black", "orange", "green"].map(String::from))
            .unwrap();
    d.relabel(scheme.clone());
    assert_eq!(d.confirm(stale).unwrap_err(), EditError::Stale);
    let candidate = d.validate().unwrap();
    let same = d.validate().unwrap();
    let confirmed = d.confirm(candidate).unwrap();
    assert_eq!(confirmed.scheme(), &scheme);
    assert_eq!(
        confirmed.cube().facelets(),
        Cube::from_sequence(&parse_sequence("M E R U z").unwrap()).facelets()
    );
    assert_eq!(d.confirm(same).unwrap_err(), EditError::Stale);
}

#[test]
fn partial_conflicts_have_local_offsets() {
    let mut d = Draft::new(Scheme::default(), Rot::IDENTITY);
    assert!(matches!(diagnose(&d, &[]), Diagnosis::Incomplete { .. }));
    d.paint(7, Some(U)).unwrap();
    d.paint(19, Some(D)).unwrap();
    assert_eq!(d.validate().unwrap_err(), Conflict::InvalidPiece { indices: vec![7, 19] });
    d.paint(19, Some(F)).unwrap();
    d.paint(5, Some(F)).unwrap();
    d.paint(10, Some(U)).unwrap();
    assert!(matches!(d.validate(), Err(Conflict::DuplicatePiece { .. })));
    d.clear();
    for index in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
        d.paint(index, Some(F)).unwrap();
    }
    assert!(matches!(
        diagnose(&d, &[]),
        Diagnosis::Impossible(Conflict::Overfilled { colour: F, .. })
    ));
}

#[test]
fn unique_completion_preserves_original_evidence_until_accepted() {
    let mut d = draft("R U B L2 M F'");
    let original = d.validate().unwrap();
    d.paint(5, None).unwrap();
    let before = *d.cells();
    let Diagnosis::Unique(proposal) = diagnose(&d, &[]) else { panic!() };
    assert_eq!(d.cells(), &before);
    assert_eq!(proposal.facelets(), original.facelets());
    assert_eq!(d.confirm(proposal.clone()).unwrap_err(), EditError::NeedsReview);
    d.accept(&proposal).unwrap();
    assert_eq!(d.cells()[5].provenance, Provenance::Inferred);
    assert_eq!(d.accept(&proposal), Err(EditError::Stale));
    assert!(d.undo());
    assert_eq!(d.cells(), &before);
    assert!(d.redo());
    let current = d.validate().unwrap();
    assert_eq!(d.confirm(current).unwrap().cube().facelets(), *original.facelets());
}

#[test]
fn distinguish_multiple_completions_impossibility_and_exhaustion() {
    let mut d = draft("");
    for index in [5, 10, 7, 19] {
        d.paint(index, None).unwrap();
    }
    assert!(matches!(diagnose(&d, &[]), Diagnosis::Ambiguous { .. }));
    assert!(matches!(d.diagnose(&[], 1, &Cancellation::default()), Diagnosis::Limit));
    let cancel = Cancellation::default();
    cancel.cancel();
    assert!(matches!(d.diagnose(&[F], 65536, &cancel), Diagnosis::Cancelled));
    d.paint(5, Some(R)).unwrap();
    d.paint(10, Some(U)).unwrap();
    d.paint(7, Some(U)).unwrap();
    d.paint(19, Some(F)).unwrap();
    assert!(matches!(
        diagnose(&d, &[]),
        Diagnosis::Impossible(Conflict::Mechanical(FaceletError::Unreachable {
            reason: InvalidState::Flip,
            ..
        }))
    ));
}

#[test]
fn rotation_suggestions_are_deduplicated_and_reversible() {
    let mut d = draft("R U B L2 M F'");
    let original = *d.cells();
    d.rotate(B, 3);
    assert!(d.validate().is_err());
    let Diagnosis::Unique(proposal) = diagnose(&d, &[B, B]) else { panic!() };
    assert_eq!(proposal.rotations()[B.index()], 1);
    let before = *d.cells();
    d.accept(&proposal).unwrap();
    assert_eq!(d.cells(), &original);
    d.undo();
    assert_eq!(d.cells(), &before);
    assert!(matches!(diagnose(&draft(""), &Face::ALL), Diagnosis::Unique(_)));
}

#[test]
fn doubtful_camera_values_require_review() {
    let mut d = draft("");
    d.switch(Source::Camera);
    let ticket = d.capture(U, F).unwrap();
    let mut samples = [ticket.sample(Some(F), Confidence::High); 9];
    // A doubtful tenth red sticker is uncertain evidence, not proof of overfill.
    samples[0] = ticket.sample(Some(R), Confidence::Doubtful);
    d.observe(samples, Overwrite::Preserve).unwrap();
    assert_eq!(d.validate().unwrap_err(), Conflict::Doubtful { indices: vec![18] });
    assert!(matches!(diagnose(&d, &[]), Diagnosis::NeedsReview { indices } if indices == [18]));
    d.paint(18, Some(F)).unwrap();
    assert!(d.validate().is_ok());
}

#[test]
fn any_one_missing_sticker_is_recoverable_in_every_grip() {
    for top in Face::ALL {
        for front in Face::ALL {
            let Ok(hold) = acquisition::hold(top, front) else { continue };
            let mut d = Draft::from_scramble(Scheme::default(), hold, "M F L2 R' S B U2").unwrap();
            let original = d.validate().unwrap();
            for index in (0..54).filter(|i| i % 9 != 4) {
                d.paint(index, None).unwrap();
                let Diagnosis::Unique(proposal) = diagnose(&d, &[]) else {
                    panic!("missing {index} in {hold:?}")
                };
                assert_eq!(proposal.facelets(), original.facelets());
                d.undo();
                assert_eq!(d.accept(&proposal), Err(EditError::Stale));
            }
        }
    }
}

#[test]
fn a_partial_search_never_claims_uniqueness_and_bad_grids_get_no_completion() {
    let mut d = draft("M F L2 R' S B U2");
    assert!(matches!(d.diagnose(&[F], 2, &Cancellation::default()), Diagnosis::Limit));
    let before = d.validate().unwrap();
    d.paint(18, None).unwrap();
    d.rotate(F, 1);
    let Diagnosis::Unique(proposal) = diagnose(&d, &[F]) else { panic!() };
    assert_eq!(proposal.facelets(), before.facelets());
    d.accept(&proposal).unwrap();
    assert_eq!(d.validate().unwrap().facelets(), before.facelets());

    let mut d = draft("");
    d.paint(7, Some(F)).unwrap();
    d.paint(19, None).unwrap();
    assert!(matches!(diagnose(&d, &[]), Diagnosis::Impossible(Conflict::NoCompletion { .. })));
}
