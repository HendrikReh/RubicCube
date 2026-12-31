use super::*;
use codec::{decode_index, decode_session};
use gameplay::physical::{Cursor, Entry as Step, Operation};
use serde_json::{Value, json};

fn reread(session: &Session) -> Session {
    let written = bytes(session);
    let again = decode_session(&written, session.id()).unwrap();
    assert_eq!(bytes(&again), written, "a second round changes nothing");
    again
}

#[test]
fn quick_and_named_sessions_round_trip_at_every_stage_of_a_solve() {
    let profile = Profile {
        id: Id::fresh(),
        name: name("Blue \"speed\" cube · 青"),
        scheme: scheme(),
        hold: acquisition::hold(cube::Face::R, cube::Face::F).unwrap(),
        created_at: 5,
    };
    for named in [false, true] {
        let mut draft = Draft::new(scheme(), profile.hold);
        let mut session = Session::new(&draft, 100);
        if named {
            session.rename(Some(name("Kitchen table")), 101);
            session.assign(Some(&profile), 102);
        }
        reread(&session);
        draft.paint(0, Some(cube::Face::B)).unwrap();
        draft.rotate(cube::Face::U, 1);
        session.enter(&draft, 103);
        let again = reread(&session);
        assert_eq!(again.name(), session.name());
        assert_eq!(again.profile(), named.then_some(profile.id));
        let restored = again.draft().unwrap();
        assert_eq!(restored.cells().map(|c| c.evidence()), draft.cells().map(|c| c.evidence()));
        assert_eq!((restored.scheme(), restored.hold()), (draft.scheme(), draft.hold()));

        let (mut lesson, mut session) = begin("R U F L2 D'");
        if named {
            session.assign(Some(&profile), 102);
        }
        let mut twisting = 0;
        for unit in 0.. {
            let again = reread(&session);
            assert_eq!(again.group(), session.group());
            let journal = again.journal().unwrap();
            twisting += usize::from(journal.lesson().protected.is_some());
            let mut resumed = Lesson::resume(journal);
            assert_eq!(resumed.phase(), Phase::Comparing);
            assert!(resumed.demonstration().is_none());
            resumed.dispatch(resumed.ticket(), Command::Accept).unwrap();
            if lesson.phase() == Phase::Complete {
                assert_eq!(resumed.phase(), Phase::Complete);
                assert_eq!(again.group(), Group::Completed);
                break;
            }
            plan(&mut resumed);
            assert_eq!(resumed.step(), lesson.step());
            let size = if unit % 2 == 0 { Unit::Turn } else { Unit::Group };
            turn(&mut lesson, &mut session, size);
        }
        assert!(twisting >= 3);
    }
}

#[test]
fn a_rescan_is_kept_beside_the_history_until_the_learner_agrees() {
    let (mut lesson, mut session) = begin("R U F");
    turn(&mut lesson, &mut session, Unit::Turn);
    let mut rescan = Draft::new(scheme(), Rot::IDENTITY);
    rescan.paint(0, Some(cube::Face::F)).unwrap();
    session.enter(&rescan, 200);
    let mut again = reread(&session);
    assert!(again.draft().is_some());
    assert_eq!(again.journal().unwrap().entries().len(), 1);
    again.discard_draft(201).unwrap();
    assert!(again.draft().is_none());
    assert_eq!(again.discard_draft(202), Err(Error::Invalid));
    assert_eq!(Session::new(&rescan, 1).discard_draft(2), Err(Error::Invalid));

    lesson.dispatch(lesson.ticket(), Command::Pause).unwrap();
    lesson.dispatch(lesson.ticket(), Command::Resume).unwrap();
    lesson.dispatch(lesson.ticket(), Command::Correct(Box::new(super::cube("L F")))).unwrap();
    agree(&mut lesson, &mut session);
    assert!(session.draft().is_none(), "the agreement settles it");
    reread(&session);
}

#[test]
fn versions_and_identities_are_checked_before_anything_else() {
    let (_, session) = begin("R U F");
    let id = session.id();
    let good: Value = serde_json::from_slice(&bytes(&session)).unwrap();
    let decode = |value: &Value| decode_session(value.to_string().as_bytes(), id);
    assert!(decode(&good).is_ok());
    for version in [0u64, 2, 999] {
        let mut value = json!({ "version": version, "future": [1, 2, 3] });
        assert_eq!(decode(&value).unwrap_err(), Problem::Unsupported);
        value["id"] = json!("anything");
        assert_eq!(decode_index(value.to_string().as_bytes()).unwrap_err(), Problem::Unsupported);
    }
    for damaged in [json!({}), json!([]), json!(null), json!({ "version": "1" })] {
        assert_eq!(decode(&damaged).unwrap_err(), Problem::Damaged);
    }
    assert_eq!(decode_session(&bytes(&session), Id::fresh()).unwrap_err(), Problem::Damaged);
    let upper = "ABCDEF00000000000000000000000000";
    for text in ["", "../../save", "0", upper, "0000000000000000000000000000000g"] {
        assert!(Id::parse(text).is_none(), "{text}");
    }
    assert_eq!(Id::parse(&id.to_string()), Some(id));
}

#[test]
fn contradictions_in_a_document_are_damage() {
    let (mut lesson, mut session) = begin("R U F");
    while session.journal().unwrap().lesson().protected.is_none() {
        turn(&mut lesson, &mut session, Unit::Group);
    }
    turn(&mut lesson, &mut session, Unit::Turn);
    session.enter(&entered("L"), 300);
    session.rename(Some(name("Desk")), 301);
    let id = session.id();
    let good: Value = serde_json::from_slice(&bytes(&session)).unwrap();
    let solved: String = "URFDLB".chars().flat_map(|c| [c; 9]).collect();
    let long = "x".repeat(65);
    for (path, value) in [
        ("/id", json!("../escape")),
        ("/revision", json!(0)),
        ("/revision", json!(-1)),
        ("/name", json!("")),
        ("/name", json!(" Desk")),
        ("/name", json!(long)),
        ("/name", json!("two\nlines")),
        ("/profile", json!("x")),
        ("/profile", json!({ "id": Id::fresh(), "name": "y" })),
        ("/group", json!("Completed")),
        ("/group", json!("Deleted")),
        ("/created_at", json!(253_402_300_800u64)),
        ("/updated_at", json!(1e300)),
        ("/scheme", json!(["a", "b", "c", "d", "e"])),
        ("/scheme", json!(["a", "A", "c", "d", "e", "f"])),
        ("/scheme", json!([long, "b", "c", "d", "e", "f"])),
        ("/scheme", json!([" a", "b", "c", "d", "e", "f"])),
        ("/draft/hold/front", json!("D")),
        ("/draft/source", json!("Network")),
        ("/draft/cells", json!([])),
        ("/draft/cells/4/colour", json!("F")),
        ("/draft/cells/0/colour", json!("X")),
        ("/draft/cells/0/colour", json!(null)),
        ("/draft/cells/0/confidence", json!("Unknown")),
        ("/solve/start", json!(solved)),
        ("/solve/start", json!("U")),
        ("/solve/start", json!("é".repeat(27))),
        ("/solve/position", json!(solved)),
        ("/solve/face_turns", json!(1)),
        ("/solve/history", json!([])),
        ("/solve/history/0/Turns/turns", json!("")),
        ("/solve/history/0/Turns/turns", json!("Q")),
        ("/solve/history/0/Turns/turns", json!("r")),
        ("/solve/history/0/Turns/turns", json!("R ".repeat(65).trim())),
        ("/solve/history/0/Turns/stage", json!("first-sequence")),
        ("/solve/history/0/Turns/confirmed", json!("Assumed")),
        ("/solve/completed", json!(["white-corners"])),
        ("/solve/completed", json!(["white-cross", "white-cross"])),
        ("/solve/lesson/from", json!(10_000)),
        ("/solve/lesson/step", json!(u64::MAX)),
        ("/solve/lesson/offset", json!(9_999)),
        ("/solve/protected/start", json!(solved)),
        ("/solve/protected/step", json!(9_999)),
    ] {
        let mut wrong = good.clone();
        let place = wrong.pointer_mut(path).unwrap_or_else(|| panic!("no {path}"));
        assert_ne!(*place, value, "{path} would not change");
        *place = value.clone();
        let result = decode_session(wrong.to_string().as_bytes(), id);
        assert_eq!(result.unwrap_err(), Problem::Damaged, "{path} = {value}");
    }
    for extra in ["", "/draft", "/draft/cells/0", "/solve", "/solve/lesson", "/solve/protected"] {
        let mut wrong = good.clone();
        wrong.pointer_mut(extra).unwrap()["note"] = json!("hello");
        assert!(decode_session(wrong.to_string().as_bytes(), id).is_err(), "{extra}");
    }
    let mut empty = good.clone();
    empty["draft"] = json!(null);
    empty["solve"] = json!(null);
    assert!(decode_session(empty.to_string().as_bytes(), id).is_err());
    let twice = good.to_string().replacen('{', "{\"version\":1,", 1);
    assert!(decode_session(twice.as_bytes(), id).is_err(), "a repeated key");
}

/// Whatever happens to the bytes, decoding answers. What it accepts is sound.
#[test]
fn random_damage_never_panics_or_produces_an_inconsistent_session() {
    let (mut lesson, mut session) = begin("R U F");
    for _ in 0..12 {
        turn(&mut lesson, &mut session, Unit::Group);
    }
    session.enter(&entered("L"), 300);
    let good = bytes(&session);
    let mut rng = fastrand::Rng::with_seed(94);
    let mut accepted = 0;
    for _ in 0..4_000 {
        let mut text = good.clone();
        for _ in 0..rng.usize(1..4) {
            let at = rng.usize(..text.len());
            match rng.u8(..4) {
                0 => text[at] = rng.u8(..),
                1 => text[at] = *b"0123456789URFDLB'\",:{}[]".get(rng.usize(..24)).unwrap(),
                2 if text.len() > 1 => drop(text.remove(at)),
                _ => text.truncate(at.max(1)),
            }
        }
        if let Ok(session) = decode_session(&text, session.id()) {
            accepted += 1;
            reread(&session);
            if let Some(journal) = session.journal() {
                let mut lesson = Lesson::resume(journal);
                lesson.dispatch(lesson.ticket(), Command::Accept).unwrap();
                plan(&mut lesson);
            }
        }
    }
    assert!(accepted > 0, "some changes are harmless, such as another date");
}

/// `R` and its inverse ten thousand times, confirmed one by one.
pub fn long(entries: usize) -> Session {
    let (_, mut session) = begin("R U F");
    let turns = [parse_sequence("R").unwrap(), parse_sequence("R'").unwrap()];
    let history = (0..entries).map(|i| Step {
        operation: Operation::Turns(turns[i % 2].clone()),
        stage: Some(cube::method::Stage::TwistCorners),
        confidence: gameplay::physical::Confidence::UserConfirmed,
    });
    let start = session.journal().unwrap().start().clone();
    let lesson = super::super::Lesson {
        next: Cursor { step: 0, offset: entries },
        ..super::super::Lesson::default()
    };
    session.journal = Some(Journal::restore(start, history.collect(), lesson).unwrap());
    session
}

#[test]
fn the_history_is_bounded_and_warns_in_time() {
    let mut session = long(MAX_OPERATIONS);
    assert!(session.operations().is_full());
    assert!(bytes(&session).len() < MAX_SESSION_BYTES);
    reread(&session);
    let mut lesson = Lesson::resume(session.journal().unwrap());
    let other = Box::new(super::cube("L"));
    lesson.dispatch(lesson.ticket(), Command::Correct(other)).unwrap();
    let Ok(Event::Agreed(next)) = lesson.dispatch(lesson.ticket(), Command::Accept) else {
        panic!()
    };
    let before = bytes(&session);
    assert_eq!(session.record(&next, 9), Err(Error::Full(Limit::Operations)));
    assert_eq!(bytes(&session), before);

    let over = long(MAX_OPERATIONS + 1);
    assert_eq!(decode_session(&bytes(&over), over.id()).unwrap_err(), Problem::Damaged);
    let near = |used, limit| Usage { used, limit }.is_nearly_full();
    assert!(!near(8_999, MAX_OPERATIONS) && near(9_000, MAX_OPERATIONS));
    assert!(!near(6, MAX_ACTIVE) && near(7, MAX_ACTIVE));
}

/// Otherwise a turn that has been made could not be stored any more, or an
/// imported file could not be added.
#[test]
fn the_longest_allowed_history_always_fits_into_a_file() {
    let all = cube::Axis::ALL.into_iter().flat_map(|axis| {
        let turns = cube::Layers::ALL.into_iter().flat_map(move |layers| {
            [-1, 1, 2].into_iter().filter_map(move |n| cube::Turn::new(axis, layers, n))
        });
        turns.collect::<Vec<_>>()
    });
    let longest = all.max_by_key(|turn| turn.to_string().len()).unwrap();
    let (_, mut session) = begin("R U F");
    let entry = Step {
        operation: Operation::Turns(vec![longest; codec::MAX_TURNS]),
        stage: Some(cube::method::Stage::WhiteCorners),
        confidence: gameplay::physical::Confidence::Verified,
    };
    let start = session.journal().unwrap().start().clone();
    let lesson = super::super::Lesson { from: MAX_OPERATIONS, ..Default::default() };
    let history = vec![entry; MAX_OPERATIONS];
    session.journal = Some(Journal::restore(start, history, lesson).unwrap());
    let label = |i: usize| format!("{i}{}", "\"".repeat(63));
    let names = Scheme::new(std::array::from_fn(label)).unwrap();
    session.enter(&Draft::from_scramble(names, Rot::IDENTITY, "R").unwrap(), 5);
    session.rename(Some(name(&"\"".repeat(64))), 6);
    let written = bytes(&session);
    assert!(written.len() * 10 < MAX_SESSION_BYTES * 9, "{} bytes", written.len());
    reread(&session);
}

#[test]
fn every_unit_of_a_lesson_is_short_enough_to_be_stored() {
    let mut rng = fastrand::Rng::with_seed(24);
    let mut longest = 0;
    for _ in 0..200 {
        let turns: Vec<_> = (0..30)
            .map(|_| {
                cube::Turn::face(cube::Face::ALL[rng.usize(..6)], [-1, 1, 2][rng.usize(..3)])
                    .unwrap()
            })
            .collect();
        let steps = cube::method::plan(&Cube::from_sequence(&turns), &Default::default()).unwrap();
        longest = steps.iter().map(|step| step.turns.len()).max().unwrap().max(longest);
    }
    assert!((16..=codec::MAX_TURNS).contains(&longest), "{longest} turns");
}

#[test]
fn an_index_with_impossible_deletions_is_damaged() {
    let (session, other) = (Id::fresh(), Id::fresh());
    let good = json!({
        "version": 1,
        "profiles": [{
            "id": other, "name": "Cube", "scheme": ["U", "R", "F", "D", "L", "B"],
            "hold": { "top": "U", "front": "F" }, "created_at": 1,
        }],
        "sessions": [{
            "id": session, "name": null, "profile": null, "group": "Active",
            "created_at": 1, "updated_at": 1,
        }],
        "removing": [Id::fresh()],
        "clearing": [{ "id": session, "revision": 3 }],
        "forgotten": [Id::fresh()],
    });
    let index = decode_index(good.to_string().as_bytes()).unwrap();
    assert_eq!(index.clearing[&session], 3);
    let again = decode_index(&codec::encode_index(&index)).unwrap();
    assert_eq!(again.clearing, index.clearing);
    assert_eq!((again.removing, again.forgotten), (index.removing, index.forgotten));
    let clearing = |id: Id| json!({ "id": id, "revision": 3 });
    for (path, value) in [
        ("/clearing", json!([clearing(Id::fresh())])),
        ("/clearing", json!([clearing(session), clearing(session)])),
        ("/forgotten", json!([other])),
        ("/forgotten", json!([session, session])),
        ("/removing", json!([session])),
    ] {
        let mut wrong = good.clone();
        *wrong.pointer_mut(path).unwrap() = value;
        let result = decode_index(wrong.to_string().as_bytes());
        assert_eq!(result.unwrap_err(), Problem::Damaged, "{path}: {wrong}");
    }
}
