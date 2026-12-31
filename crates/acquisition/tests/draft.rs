use acquisition::{Draft, EditError, Provenance, Scheme, Source};
use cube::{Face, Rot};

#[test]
fn scheme_inventory_and_locked_centres() {
    assert_eq!(
        Scheme::new(["White", "Blue", "blue ", "Black", "Red", "Tan"].map(String::from)),
        Err(EditError::Scheme)
    );
    let scheme =
        Scheme::new(["Black", "Pink", "Teal", "White", "Blue", "Sand"].map(String::from)).unwrap();
    assert_eq!(scheme.colour("pink"), Some(Face::R));
    assert_eq!(scheme.label(Face::R), "Pink");
    let mut draft = Draft::new(scheme, Rot::IDENTITY);
    assert_eq!(draft.inventory(), [1; 6]);
    assert_eq!(draft.paint(54, None), Err(EditError::Index));
    for f in Face::ALL {
        assert_eq!(draft.paint(9 * f.index() + 4, None), Err(EditError::Centre));
    }
    for i in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
        draft.paint(i, Some(Face::F)).unwrap();
    }
    assert_eq!(draft.inventory()[2], 10);
    assert_eq!(draft.cells()[9].provenance, Provenance::Confirmed);
    assert!(draft.undo());
    assert_eq!(draft.inventory()[2], 9);
    assert!(draft.redo());
    assert_eq!(draft.inventory()[2], 10);
}

#[test]
fn undo_keeps_evidence_and_never_resurrects_a_revision() {
    let mut d = Draft::new(Scheme::default(), Rot::IDENTITY);
    let initial = d.revision();
    d.paint(0, Some(Face::U)).unwrap();
    let manual = d.cells()[0];
    d.switch(Source::Camera);
    assert_eq!(d.cells()[0], manual);
    assert!(d.undo());
    assert_eq!(d.source(), Source::Manual);
    assert!(d.undo());
    assert_ne!(d.revision(), initial);
    assert_eq!(d.cells()[0].colour, None);
    assert!(d.redo());
    assert_eq!(d.cells()[0], manual);
    // The change of source is still there to redo.
    assert!(d.can_undo() && d.can_redo());
    assert!(d.undo());
    assert!(!d.can_undo() && d.can_redo());
    d.paint(1, Some(Face::B)).unwrap();
    assert!(d.can_undo() && !d.can_redo());
    assert!(!d.redo());
}
