use acquisition::{Confidence, Draft, EditError, Overwrite, Scheme, Source, hold};
use cube::{
    Cube,
    Face::{self, *},
    Rot, parse_sequence,
};

#[test]
fn every_returned_viewpoint_reconstructs_the_same_cube() {
    let original = Cube::from_sequence(&parse_sequence("R U' F2 L B D").unwrap());
    let mut count = 0;
    for top in Face::ALL {
        for front in Face::ALL {
            if top.axis() == front.axis() {
                assert_eq!(hold(top, front), Err(EditError::InvalidHold));
                continue;
            }
            count += 1;
            let grip = hold(top, front).unwrap();
            let held = original.reoriented(&grip);
            assert_eq!(held.center_color(U), top);
            assert_eq!(held.center_color(F), front);
            let mut d = Draft::new(Scheme::default(), grip);
            d.switch(Source::Photo);
            for upper in Face::ALL {
                for viewed in Face::ALL {
                    if upper.axis() == viewed.axis() {
                        continue;
                    }
                    let capture = d.capture(upper, viewed).unwrap();
                    let view = capture.view();
                    let seen = held.reoriented(&view.to_view());
                    let source = seen.facelets();
                    assert_eq!(seen.center_color(U), upper);
                    assert_eq!(seen.center_color(F), viewed);
                    assert_eq!(seen.reoriented(&view.to_view().inverse()), held);
                    let samples = std::array::from_fn(|i| {
                        capture.sample(Some(source[18 + i]), Confidence::High)
                    });
                    d.observe(samples, Overwrite::Preserve).unwrap();
                    for i in view.face().index() * 9..view.face().index() * 9 + 9 {
                        assert_eq!(d.cells()[i].colour, Some(held.facelets()[i]));
                    }
                }
            }
            assert_eq!(d.cells().map(|c| c.colour.unwrap()), held.facelets());
        }
    }
    assert_eq!(count, 24);
}

#[test]
fn retakes_preserve_other_faces_and_reject_mixed_or_stale_samples() {
    let mut d = Draft::new(Scheme::default(), Rot::IDENTITY);
    d.switch(Source::Camera);
    let old = d.capture(U, F).unwrap();
    let mut samples = [old.sample(Some(F), Confidence::High); 9];
    d.paint(18, Some(B)).unwrap();
    assert_eq!(d.observe(samples, Overwrite::Replace), Err(EditError::Stale));
    let current = d.capture(U, F).unwrap();
    samples[0] = current.sample(Some(F), Confidence::High);
    assert_eq!(d.observe(samples, Overwrite::Preserve), Err(EditError::Stale));
    let samples = [samples[0]; 9];
    assert_eq!(d.observe(samples, Overwrite::Preserve), Err(EditError::ManualOverride));
    let before = (*d).clone();
    d.observe(samples, Overwrite::Replace).unwrap();
    assert_eq!(d.observe(samples, Overwrite::Replace), Err(EditError::Stale));
    assert_ne!(before.face_revision(F), d.face_revision(F));
    for f in [R, U, D, L, B] {
        let start = 9 * f.index();
        assert_eq!(before.face_revision(f), d.face_revision(f));
        assert_eq!(before.cells()[start..start + 9], d.cells()[start..start + 9]);
    }
    assert_eq!(d.cells()[18].colour, Some(F));
    assert!(d.undo());
    assert_eq!(d.cells()[18].colour, Some(B));
}

#[test]
fn known_notation_tracks_the_actual_final_hold() {
    let grip = hold(D, F).unwrap();
    assert!(Draft::from_scramble(Scheme::default(), grip, "R ? U").is_err());
    let mut d = Draft::from_scramble(Scheme::default(), grip, "U M y Rw").unwrap();
    let mut expected = Cube::solved().reoriented(&grip);
    expected.apply_all(&parse_sequence("U M y Rw").unwrap());
    assert_eq!(d.hold(), expected.orientation());
    assert_eq!(d.cells().map(|cell| cell.colour.unwrap()), expected.facelets());
    let before = (*d).clone();
    for _ in 0..4 {
        d.rotate(F, 1);
    }
    assert_eq!(d.cells(), before.cells());
}
