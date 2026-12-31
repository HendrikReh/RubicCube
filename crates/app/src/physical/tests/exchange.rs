use super::*;
use serde_json::{Value, json};
use std::os::unix::fs::symlink;

fn solved_half_way() -> Session {
    let (mut lesson, mut session) = begin("R U F L2");
    for _ in 0..4 {
        turn(&mut lesson, &mut session, Unit::Group);
    }
    lesson.dispatch(lesson.ticket(), Command::Pause).unwrap();
    lesson.dispatch(lesson.ticket(), Command::Resume).unwrap();
    lesson.dispatch(lesson.ticket(), Command::Correct(Box::new(cube("L F")))).unwrap();
    agree(&mut lesson, &mut session);
    turn(&mut lesson, &mut session, Unit::Turn);
    session.rename(Some(name("Private name")), 400);
    session
}

#[test]
fn an_export_returns_as_a_new_session_that_can_be_finished() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let session = solved_half_way();
    store.create(&session).unwrap();
    let target = folder.0.join("Shared.rubiccube");
    store.export(&session, &target, false).unwrap();

    let mut imported = Store::import(&target, 800).unwrap();
    assert_ne!(imported.id(), session.id());
    assert_eq!((imported.name(), imported.profile()), (None, None));
    assert_eq!(imported.scheme(), session.scheme());
    let (a, b) = (imported.journal().unwrap(), session.journal().unwrap());
    assert_eq!(a.start().facelets(), b.start().facelets());
    assert_eq!(a.position().facelets(), b.position().facelets());
    assert_eq!((a.entries().len(), a.face_turns()), (b.entries().len(), b.face_turns()));
    assert_eq!(a.lesson().completed, 0, "no achievements by import");
    store.create(&imported).unwrap();
    store.create(&Store::import(&target, 801).unwrap()).unwrap();
    assert_eq!(store.entries().len(), 3, "each import has its own identity");

    let mut lesson = Lesson::resume(imported.journal().unwrap());
    agree(&mut lesson, &mut imported);
    while lesson.phase() != Phase::Complete {
        turn(&mut lesson, &mut imported, Unit::Group);
        store.write(&imported).unwrap();
    }
    assert_eq!(imported.group(), Group::Completed);
    let again = folder.0.join("Finished.rubiccube");
    store.export(&imported, &again, false).unwrap();
    assert_eq!(Store::import(&again, 900).unwrap().group(), Group::Completed);
}

#[test]
fn an_export_contains_only_the_cube_and_its_moves() {
    let folder = Temporary::new();
    let store = Store::open(&folder.0);
    let session = solved_half_way();
    let target = folder.0.join("Shared.rubiccube");
    store.export(&session, &target, false).unwrap();
    let text = fs::read_to_string(&target).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    let keys: Vec<_> = json.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["format", "history", "position", "scheme", "start", "version"]);
    for step in json["history"].as_array().unwrap() {
        let (kind, value) = step.as_object().unwrap().iter().next().unwrap();
        assert!(kind == "Turns" || kind == "Corrected");
        assert!(value.is_string());
    }
    for private in ["Private", &session.id().to_string(), "/", "_at", "stage", "white-cross"] {
        assert!(!text.contains(private), "{private}");
    }
    let draft = Session::new(&entered("R"), 1);
    let none = folder.0.join("None.rubiccube");
    assert_eq!(store.export(&draft, &none, false), Err(Error::Invalid));
    assert!(!none.exists());
}

#[test]
fn a_failed_export_preserves_what_was_there() {
    let folder = Temporary::new();
    let store = Store::open(&folder.0);
    let session = solved_half_way();
    let target = folder.0.join("Shared.rubiccube");
    fs::write(&target, b"holiday photos").unwrap();
    assert_eq!(store.export(&session, &target, false), Err(Error::Exists));
    let only = |expected: &[u8]| {
        let files: Vec<_> = folder.contents();
        let files: Vec<_> = files.iter().filter(|(p, _)| p.parent() == Some(&folder.0)).collect();
        assert_eq!(files.len(), 1, "{files:?}");
        assert_eq!(files[0].1, expected);
    };
    for point in [Point::Write, Point::Validation, Point::Rename] {
        FAIL.set(Some(point));
        assert_eq!(store.export(&session, &target, true), Err(Error::Storage(Problem::Write)));
        only(b"holiday photos");
    }
    store.export(&session, &target, true).unwrap();
    assert!(Store::import(&target, 1).is_ok());

    let fresh = folder.0.join("Fresh.rubiccube");
    FAIL.set(Some(Point::Validation));
    assert!(store.export(&session, &fresh, false).is_err());
    assert!(!fresh.exists(), "no half-written file");

    let link = folder.0.join("Link.rubiccube");
    symlink(&target, &link).unwrap();
    let before = fs::read(&target).unwrap();
    for replace in [false, true] {
        assert!(store.export(&session, &link, replace).is_err());
        assert!(store.export(&session, &folder.0, replace).is_err());
        assert!(store.export(&session, &folder.0.join("none/x"), replace).is_err());
        let index = folder.0.join("physical/index.json");
        assert!(store.export(&session, &index, replace).is_err());
        let hidden = folder.0.join("physical/../physical/sessions/x.json");
        assert!(store.export(&session, &hidden, replace).is_err());
        assert!(!hidden.exists() && !index.exists());
    }
    assert_eq!(fs::read(&target).unwrap(), before);
}

#[test]
fn hostile_imports_are_refused_and_change_nothing() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let session = solved_half_way();
    store.create(&session).unwrap();
    let target = folder.0.join("Shared.rubiccube");
    store.export(&session, &target, false).unwrap();
    let good: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    let physical = |folder: &Temporary| {
        let files = folder.contents().into_iter();
        files.filter(|(p, _)| p.starts_with(folder.0.join("physical"))).collect::<Vec<_>>()
    };
    let before = physical(&folder);
    let refuse = |bytes: &[u8], problem: Problem| {
        fs::write(&target, bytes).unwrap();
        assert_eq!(Store::import(&target, 1).unwrap_err(), Error::Storage(problem));
    };
    for (path, value) in [
        ("/format", json!("zip")),
        ("/scheme/0", json!("")),
        ("/start", json!("../../etc/passwd")),
        ("/position", good["start"].clone()),
        ("/history", json!([])),
        ("/history/0", json!({ "Turns": "Q" })),
        ("/history/0", json!({ "Photo": "/Users/someone/cube.jpg" })),
        ("/history", json!(vec![json!({ "Turns": "R" }); MAX_OPERATIONS + 1])),
    ] {
        let mut wrong = good.clone();
        *wrong.pointer_mut(path).unwrap() = value;
        refuse(wrong.to_string().as_bytes(), Problem::Damaged);
    }
    for extra in ["name", "path", "device"] {
        let mut wrong = good.clone();
        wrong[extra] = json!("x");
        refuse(wrong.to_string().as_bytes(), Problem::Damaged);
    }
    let mut newer = good.clone();
    newer["version"] = json!(2);
    refuse(newer.to_string().as_bytes(), Problem::Unsupported);
    refuse(&bytes(&session), Problem::Damaged);
    refuse(&[b'['; 100_000], Problem::Damaged);
    refuse(&vec![b' '; MAX_SESSION_BYTES + 1], Problem::Unreadable);

    let link = folder.0.join("link");
    symlink(folder.file(session.id()), &link).unwrap();
    for path in [link, folder.0.clone(), PathBuf::from("/dev/zero")] {
        assert_eq!(Store::import(&path, 1).unwrap_err(), Error::Storage(Problem::Unreadable));
    }
    assert_eq!(Store::import(&folder.0.join("none"), 1).unwrap_err(), Error::Unknown);
    assert_eq!(physical(&folder), before);
    assert_eq!(store.entries().len(), 1);
}

/// The file does not say where the lesson was, only where the cube is.
#[test]
fn a_cube_exported_after_any_turn_can_be_solved_after_the_import() {
    let folder = Temporary::new();
    let store = Store::open(&folder.0);
    let (mut lesson, mut session) = begin("R U F");
    let mut twisting = 0;
    while lesson.phase() != Phase::Complete {
        turn(&mut lesson, &mut session, Unit::Turn);
        twisting += usize::from(lesson.protection().is_some());
        let target = folder.0.join("Shared.rubiccube");
        store
            .export(&session, &target, true)
            .or_else(|_| store.export(&session, &target, false))
            .unwrap();
        let mut imported = Store::import(&target, 1).unwrap();
        let mut again = Lesson::resume(imported.journal().unwrap());
        agree(&mut again, &mut imported);
        assert_ne!(again.phase(), Phase::Recovering);
    }
    assert!(twisting > 8);
}
