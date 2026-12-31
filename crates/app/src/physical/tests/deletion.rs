//! What has been deleted never returns, and deleting never gets in the way of
//! a cube that is being solved.

use super::recovery::{FAILURES, backups, index, owned};
use super::*;
use cube::method::Stage;
use gameplay::physical::Return;

/// The learner says which turns the cube got in the meantime, and it shows them.
fn moved(session: &mut Session, notation: &str) -> Lesson {
    let mut lesson = Lesson::resume(session.journal().unwrap());
    let turns = parse_sequence(notation).unwrap();
    let command = lesson.returning(Return::Moved(turns)).unwrap();
    lesson.dispatch(lesson.ticket(), command).unwrap();
    agree(&mut lesson, session);
    lesson
}

/// The turns of the step that comes next, in the notation of the learner.
fn upcoming(session: &Session, count: usize) -> Option<String> {
    let mut lesson = Lesson::resume(session.journal().unwrap());
    agree(&mut lesson, &mut session.clone());
    let mut again = session.clone();
    let mut turns = Vec::new();
    for _ in 0..count {
        turn(&mut lesson, &mut again, Unit::Turn);
        turns.push(cube::format_sequence(&last_turns(&again)));
    }
    (lesson.ticket().cursor().offset == count).then(|| turns.join(" "))
}

/// Confirm everything up to the next step.
fn step(lesson: &mut Lesson, session: &mut Session) -> Vec<cube::Turn> {
    let mut turns = Vec::new();
    while turns.is_empty() || lesson.ticket().cursor().offset > 0 {
        turn(lesson, session, Unit::Group);
        turns.extend(last_turns(session));
    }
    turns
}

fn last_turns(session: &Session) -> Vec<cube::Turn> {
    match &session.journal().unwrap().entries().last().unwrap().operation {
        gameplay::physical::Operation::Turns(turns) => turns.clone(),
        operation => panic!("{operation:?}"),
    }
}

#[test]
fn a_deleted_profile_is_gone_wherever_its_sessions_went() {
    for way in 0..5 {
        for failure in [false, true] {
            let folder = Temporary::new();
            let mut store = Store::open(&folder.0);
            let (secret, other) = (profile("Secret cube"), profile("Other cube"));
            store.save_profile(secret.clone()).unwrap();
            store.save_profile(other.clone()).unwrap();
            let (_, mut session) = owned(&mut store, &secret);
            match way {
                0 => session.assign(None, 300),
                1 => session.assign(Some(&other), 300),
                2 => session.archive(300),
                3 => session.rename(Some(name("Renamed")), 300),
                _ => {}
            }
            if way < 4 {
                if failure {
                    FAIL.set(Some(Point::Rename));
                }
                assert_eq!(store.write(&session).is_err(), failure);
            }
            store.delete_profile(secret.id).unwrap();
            assert!(folder.mentions("Secret cube").is_empty(), "{way} {failure}");
            assert_eq!(store.profiles(), std::slice::from_ref(&other));
            if failure && way < 4 {
                store.revert(session.id()).unwrap();
            }
            assert_eq!(store.status(), Status::Ready);
            drop(store);
            // Neither an earlier generation nor a lost index brings it back.
            fs::write(folder.file(session.id()), b"{ damaged").unwrap();
            for lost in [false, true] {
                if lost {
                    fs::write(folder.0.join("physical/index.json"), b"{ damaged").unwrap();
                    for path in folder.mentions("index.json.backup-") {
                        fs::remove_file(path).unwrap();
                    }
                }
                let mut store = Store::open(&folder.0);
                assert!(store.profiles().iter().all(|profile| profile.id == other.id));
                let found = store.load(session.id()).unwrap();
                assert_ne!(found.profile(), Some(secret.id));
                assert!(store.entries().iter().all(|e| e.summary.profile != Some(secret.id)));
                assert_eq!(store.status(), Status::Ready);
            }
        }
    }
}

#[test]
fn a_profile_without_sessions_is_deleted_completely_whatever_fails() {
    for blocked in [false, true] {
        for point in FAILURES {
            for skip in 0.. {
                let mut reached = false;
                for retry in [true, false] {
                    let folder = Temporary::new();
                    let mut store = Store::open(&folder.0);
                    let cube = profile("Secret cube");
                    store.save_profile(cube.clone()).unwrap();
                    if blocked {
                        let (_, session) = owned(&mut store, &cube);
                        drop(store);
                        let link = folder.0.join("second name");
                        fs::hard_link(folder.file(session.id()), link).unwrap();
                        store = Store::open(&folder.0);
                    }
                    fail_after(point, skip);
                    let result = store.delete_profile(cube.id);
                    reached = !fail_pending();
                    fail_never();
                    let gone = store.profiles().is_empty();
                    assert_eq!(result.is_ok() || store.status() == Status::Failed, gone);
                    if retry {
                        store.retry().unwrap();
                        assert_eq!(store.status(), Status::Ready, "{point:?} {skip}");
                    }
                    drop(store);
                    let store = Store::open(&folder.0);
                    assert_eq!(store.status(), Status::Ready);
                    assert_eq!(store.profiles().is_empty(), gone);
                    let named = folder.mentions("Secret cube");
                    assert_eq!(named.is_empty(), gone, "{point:?} {skip}: {named:?}");
                }
                if !reached {
                    break;
                }
            }
        }
    }
}

/// Nobody has to load a session again because something else was deleted.
#[test]
fn a_solve_goes_on_while_its_profile_is_deleted() {
    for (point, skip) in FAILURES.into_iter().flat_map(|point| (0..4).map(move |i| (point, i))) {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let cube = profile("Secret cube");
        store.save_profile(cube.clone()).unwrap();
        let (mut lesson, mut session) = owned(&mut store, &cube);
        fail_after(point, skip);
        let _ = store.delete_profile(cube.id);
        fail_never();
        for _ in 0..3 {
            turn(&mut lesson, &mut session, Unit::Turn);
            store.write(&session).unwrap();
        }
        // Not even giving up a change makes the store refuse what it returned.
        fail_after(Point::Rename, 0);
        let mut lost = session.clone();
        lost.rename(Some(name("Lost")), 900);
        assert!(store.write(&lost).is_err());
        fail_never();
        let mut session = store.revert(session.id()).unwrap();
        for _ in 0..3 {
            session.rename(Some(name("Kept")), 901);
            store.write(&session).unwrap();
        }
        assert_eq!(store.status(), Status::Ready);
    }
}

#[test]
fn a_solve_goes_on_after_its_file_was_unreadable_for_a_while() {
    for action in 0..3 {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let cube = profile("Secret cube");
        store.save_profile(cube.clone()).unwrap();
        let (_, mut session) = solving_steps(&mut store, "R U F", 1);
        session.assign(Some(&cube), 500);
        if action == 2 {
            session.archive(501);
        }
        store.write(&session).unwrap();
        drop(store);
        let link = folder.0.join("second name");
        fs::hard_link(folder.file(session.id()), &link).unwrap();
        let mut store = Store::open(&folder.0);
        store.delete_profile(cube.id).unwrap();
        fs::remove_file(link).unwrap();
        let mut session = match action {
            0 => store.load(session.id()).unwrap(),
            1 => store.clear_history(session.id(), 600).unwrap(),
            _ => store.unarchive(session.id(), 600).unwrap(),
        };
        assert_eq!(session.profile(), None);
        for _ in 0..3 {
            session.rename(Some(name("Goes on")), 601);
            store.write(&session).unwrap();
        }
        assert_eq!(store.status(), Status::Ready);
        assert!(folder.mentions("Secret cube").is_empty());
    }
}

#[test]
fn a_copy_in_memory_does_not_bring_a_deleted_profile_back() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, mut old) = solving(&mut store, "R U F", 1);
    let (_, mut new) = begin("L");
    old.assign(Some(&cube), 300);
    new.assign(Some(&cube), 300);
    store.delete_profile(cube.id).unwrap();
    store.write(&old).unwrap();
    store.create(&new).unwrap();
    assert_eq!(store.status(), Status::Ready);
    for lost in [false, true] {
        drop(store);
        if lost {
            fs::remove_file(folder.0.join("physical/index.json")).unwrap();
            for path in folder.mentions("index.json.backup-") {
                fs::remove_file(path).unwrap();
            }
        }
        store = Store::open(&folder.0);
        assert!(store.profiles().is_empty() && folder.mentions("Secret cube").is_empty());
        assert!(store.entries().iter().all(|entry| entry.summary.profile.is_none()));
        for id in [old.id(), new.id()] {
            assert_eq!(store.load(id).unwrap().profile(), None);
        }
        assert_eq!(store.status(), Status::Ready);
    }
}

/// An undo in the app would do that.
#[test]
fn a_deleted_profile_can_be_saved_again_at_any_time() {
    for skip in 0..3 {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let cube = profile("Travel cube");
        store.save_profile(cube.clone()).unwrap();
        let (_, session) = owned(&mut store, &cube);
        fail_after(Point::Purge, skip);
        let _ = store.delete_profile(cube.id);
        fail_never();
        store.save_profile(cube.clone()).unwrap();
        store.retry().unwrap();
        assert_eq!(store.status(), Status::Ready);
        drop(store);
        let mut store = Store::open(&folder.0);
        assert_eq!(store.profiles(), std::slice::from_ref(&cube));
        assert_eq!(store.load(session.id()).unwrap().profile(), Some(cube.id));
    }
}

/// After a correction only the next plan says where the lesson is.
#[test]
fn a_history_stays_while_the_place_in_the_lesson_is_uncertain() {
    let mut inside = 0;
    for steps in 0..8 {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (_, mut session) = solving_steps(&mut store, "R U F L2 D' B", steps);
        let Some(turns) = upcoming(&session, 2) else { continue };
        let mut lesson = moved(&mut session, &turns);
        assert_eq!(lesson.ticket().cursor().offset, 2);
        inside += 1;
        store.write(&session).unwrap();
        assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Error::Unfinished);
        assert_eq!(store.status(), Status::Ready);
        // The end of the step settles it.
        while lesson.ticket().cursor().offset > 0 {
            turn(&mut lesson, &mut session, Unit::Group);
        }
        store.write(&session).unwrap();
        store.clear_history(session.id(), 601).unwrap();
    }
    assert!(inside >= 3, "only {inside} positions");
}

#[test]
fn a_history_stays_in_the_final_twists_however_the_learner_got_there() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 0);
    let start = loop {
        let before = session.journal().unwrap().position().clone();
        turn(&mut lesson, &mut session, Unit::Group);
        if session.journal().unwrap().entries().last().unwrap().stage == Some(Stage::TwistCorners) {
            break before;
        }
    };
    // The twists are where this one begins.
    let mut lesson = Lesson::new(start);
    let mut session = Session::new(&entered(""), 100);
    agree(&mut lesson, &mut session);
    store.create(&session).unwrap();
    let turns = upcoming(&session, 1).unwrap();
    let mut lesson = moved(&mut session, &turns);
    store.write(&session).unwrap();
    while lesson.phase() != Phase::Complete {
        assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Error::Unfinished);
        turn(&mut lesson, &mut session, Unit::Group);
        store.write(&session).unwrap();
    }
    store.clear_history(session.id(), 601).unwrap();
}

#[test]
fn a_full_history_can_always_be_cleared() {
    let (mut lesson, mut session) = begin("R U F");
    while lesson.ticket().cursor().offset == 0 {
        turn(&mut lesson, &mut session, Unit::Turn);
    }
    assert_eq!(session.clone().clear_history(600), Err(Error::Unfinished));
    let there_and_back = ["R", "R'"].map(|text| parse_sequence(text).unwrap());
    let journal = session.journal().unwrap();
    let mut entries = journal.entries().to_vec();
    let entry = entries[0].clone();
    for turns in there_and_back.iter().cycle().take(MAX_OPERATIONS - entries.len()) {
        let operation = gameplay::physical::Operation::Turns(turns.clone());
        entries.push(gameplay::physical::Entry { operation, ..entry.clone() });
    }
    let journal = Journal::restore(journal.start().clone(), entries, journal.lesson().clone());
    session.journal = Some(journal.unwrap());
    assert!(session.operations().is_full());
    let position = session.journal().unwrap().position().facelets();
    session.clear_history(601).unwrap();
    assert_eq!(session.operations().used, 0);
    assert_eq!(session.journal().unwrap().position().facelets(), position);
}

#[test]
fn a_copy_that_cannot_be_deleted_costs_no_new_generation() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving_steps(&mut store, "R U F", 3);
    let old = backups(&folder, session.id());
    let locked = Immutable::new(&old[0]);
    assert!(store.clear_history(session.id(), 600).is_err());
    assert_eq!(store.status(), Status::Failed);
    let mut session = store.load(session.id()).unwrap();
    let mut lesson = Lesson::resume(session.journal().unwrap());
    agree(&mut lesson, &mut session);
    for _ in 0..4 {
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
    assert_eq!(store.status(), Status::Failed, "the old one is still there");
    assert!(!old[1].exists() && backups(&folder, session.id()).len() == 3);
    drop(store);
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.load(session.id()).unwrap().revision(), session.revision() - 1);
    drop(locked);
    store.retry().unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(!old[0].exists());
}

#[test]
fn an_index_copy_that_cannot_be_deleted_costs_nothing_else() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (secret, other) = (profile("Secret cube"), profile("Other cube"));
    store.save_profile(secret.clone()).unwrap();
    let (_, mut session) = solving_steps(&mut store, "R U F", 3);
    store.save_profile(other.clone()).unwrap();
    let named = folder.mentions("Secret cube");
    let old = named.iter().find(|path| path.to_string_lossy().contains(".backup-")).unwrap();
    let locked = Immutable::new(old);
    // Nothing in the index is about a history.
    session = store.clear_history(session.id(), 600).unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(store.delete_profile(secret.id).is_err());
    for _ in 0..4 {
        session.rename(Some(name("Goes on")), 601);
        store.write(&session).unwrap();
    }
    assert_eq!(store.status(), Status::Failed);
    assert_eq!(backups(&folder, session.id()).len(), 2);
    assert_eq!(folder.mentions("Secret cube"), std::slice::from_ref(old));
    // The names that are left survive a damaged index.
    session.rename(Some(name("Another name")), 602);
    store.write(&session).unwrap();
    drop(store);
    fs::write(folder.0.join("physical/index.json"), b"{ damaged").unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.profiles(), std::slice::from_ref(&other));
    drop(locked);
    store.retry().unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(folder.mentions("Secret cube").is_empty());
}

#[test]
fn a_folder_with_the_name_of_a_copy_is_not_ours() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, session) = owned(&mut store, &cube);
    let foreign = [
        folder.0.join("physical/index.json.backup-old"),
        sibling(&folder.file(session.id()), ".backup-old"),
        folder.sessions().join(format!("{}.json", Id::fresh())),
    ];
    foreign.iter().for_each(|path| fs::create_dir(path).unwrap());
    store.delete_profile(cube.id).unwrap();
    store.delete(session.id()).unwrap();
    assert_eq!(store.status(), Status::Ready);
    drop(store);
    let store = Store::open(&folder.0);
    assert_eq!((store.status(), store.entries().len()), (Status::Ready, 0));
    assert!(foreign.iter().all(|path| path.is_dir()));
}

/// Somebody has put an older file back, so its numbers are lower than those of
/// the generations beside it.
#[test]
fn a_cleared_history_goes_from_copies_with_higher_numbers_too() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 0);
    let first = bytes(&session);
    let (mut lesson, mut session) = (Lesson::resume(session.journal().unwrap()), session);
    agree(&mut lesson, &mut session);
    while lesson.ticket().cursor().step < 3 {
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
    drop(store);
    fs::write(folder.file(session.id()), first).unwrap();
    let mut store = Store::open(&folder.0);
    store.clear_history(session.id(), 600).unwrap();
    assert!(folder.mentions("\"Turns\"").is_empty());
}

#[test]
fn a_session_that_was_never_stored_leaves_no_trace() {
    for point in [Point::Write, Point::Validation, Point::Rename] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (_, session) = begin("R U F");
        fail_after(point, 0);
        assert!(store.create(&session).is_err());
        assert_eq!(store.revert(session.id()).unwrap_err(), Error::Unknown);
        assert!(store.entries().is_empty() && store.status() == Status::Ready);
        fail_after(point, 0);
        assert!(store.create(&session).is_err());
        assert_eq!((store.entries().len(), store.status()), (1, Status::Failed));
        // The index follows another session, and then the learner quits.
        let (_, other) = begin("L");
        store.create(&other).unwrap();
        assert!(index(&folder).sessions.iter().all(|row| row.id == other.id()));
        drop(store);
        let mut store = Store::open(&folder.0);
        assert_eq!((store.entries().len(), store.status()), (1, Status::Ready));
        store.create(&session).unwrap();
        assert_eq!(index(&folder).sessions.len(), 2);
    }
}

#[test]
fn a_history_is_only_cleared_once_the_session_has_been_stored() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, mut session) = begin("R U F");
    fail_after(Point::Write, 0);
    assert!(store.create(&session).is_err());
    fail_after(Point::Write, 0);
    assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Problem::Write.into());
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
    session = store.clear_history(session.id(), 600).unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert_eq!(fs::read(folder.file(session.id())).unwrap(), bytes(&session));
}

/// Only somebody with an editor gets there.
#[test]
fn a_session_with_the_last_number_does_not_stop_the_others() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, mut session) = solving_steps(&mut store, "R U F", 2);
    session.assign(Some(&cube), 500);
    store.write(&session).unwrap();
    drop(store);
    let mut json: serde_json::Value = serde_json::from_slice(&bytes(&session)).unwrap();
    json["revision"] = serde_json::json!(u64::MAX / 2);
    fs::write(folder.file(session.id()), json.to_string()).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Error::Invalid);
    assert_eq!(store.status(), Status::Ready);
    store.delete_profile(cube.id).unwrap();
    assert_eq!(store.status(), Status::Ready);
    store.delete(session.id()).unwrap();
    assert_eq!(store.status(), Status::Ready);
}

#[test]
fn a_foreign_file_with_the_highest_number_does_not_stop_writing() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
    let last = format!(".backup-{}", u64::MAX);
    fs::write(sibling(&folder.file(session.id()), &last), b"junk").unwrap();
    fs::write(folder.0.join(format!("physical/index.json{last}")), b"junk").unwrap();
    for _ in 0..3 {
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
    store.save_profile(profile("One")).unwrap();
    store.save_profile(profile("Two")).unwrap();
    store.delete(session.id()).unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(folder.mentions(&last).is_empty());
}

#[test]
fn nothing_outside_our_folders_is_touched_by_looking_at_a_session() {
    let folder = Temporary::new();
    let elsewhere = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 2);
    for path in folder.mentions(&session.id().to_string()) {
        if path.starts_with(folder.sessions()) {
            fs::copy(&path, elsewhere.0.join(path.file_name().unwrap())).unwrap();
        }
    }
    let foreign = elsewhere.0.join(format!("{}.json", session.id()));
    fs::write(foreign, b"{ damaged").unwrap();
    let before = elsewhere.contents();
    fs::rename(folder.sessions(), folder.0.join("moved")).unwrap();
    std::os::unix::fs::symlink(&elsewhere.0, folder.sessions()).unwrap();
    for _ in 0..2 {
        assert_eq!(store.load(session.id()).unwrap_err(), Problem::Changed.into());
    }
    assert_eq!(elsewhere.contents(), before);
    assert_eq!(store.status(), Status::ReadOnly(Problem::Changed));
}

/// Its stickers are not what the learner agreed on in the end.
#[test]
fn an_abandoned_rescan_does_not_change_the_colour_names() {
    let other = ["White", "Blue", "Red", "Yellow", "Green", "Orange"].map(String::from);
    let other = Scheme::new(other).unwrap();
    let (_, session) = begin("R U F");
    let empty = Draft::new(other.clone(), Rot::IDENTITY);
    let elsewhere = Draft::from_scramble(other.clone(), Rot::IDENTITY, "L2").unwrap();
    let same = Draft::from_scramble(other.clone(), Rot::IDENTITY, "R U F").unwrap();
    let moved_on = Draft::from_scramble(other.clone(), Rot::IDENTITY, "R U F D2").unwrap();
    for (draft, agreed, corrected) in [
        (&empty, false, false),
        (&elsewhere, false, false),
        (&same, true, false),
        (&moved_on, false, true),
    ] {
        let mut session = session.clone();
        session.enter(draft, 300);
        let expected = |taken: bool| if taken { other.clone() } else { scheme() };
        let mut accepted = session.clone();
        assert_eq!(accepted.accept_draft(301).is_ok(), agreed);
        assert_eq!(accepted.draft().is_none(), agreed);
        assert_eq!(accepted.scheme(), &expected(agreed));
        moved(&mut session, "D2");
        assert!(session.draft().is_none());
        assert_eq!(session.scheme(), &expected(corrected));
    }
}

/// The turns are gone either way, but so is where the cube came from.
#[test]
fn a_cleared_history_leaves_no_earlier_position() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 0);
    turn(&mut lesson, &mut session, Unit::Turn);
    store.write(&session).unwrap();
    assert!(!backups(&folder, session.id()).is_empty(), "one from before the first turn");
    store.clear_history(session.id(), 600).unwrap();
    assert!(backups(&folder, session.id()).is_empty());
}

/// The learner came back to where the solve began, so both histories start
/// alike. The turns in the copy are still not those in the file.
#[test]
fn a_copy_with_other_turns_from_the_same_position_goes() {
    fn inverse(turns: &[cube::Turn]) -> Vec<cube::Turn> {
        turns.iter().rev().map(|turn| turn.inverse()).collect()
    }
    let journal = |session: &Session| session.journal().unwrap().clone();
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut earlier) = solving(&mut store, "R U F", 0);
    let before = step(&mut lesson, &mut earlier);
    let begin = format!("R U F {}", cube::format_sequence(&before));
    let (mut lesson, mut session) = solving(&mut store, &begin, 0);
    let first = step(&mut lesson, &mut session);
    let length = journal(&session).entries().len();
    store.write(&session).unwrap();
    // One step too far back and then forward again
    let back = [inverse(&first), inverse(&before)].concat();
    let mut lesson = moved(&mut session, &cube::format_sequence(&back));
    store.write(&session).unwrap();
    let copy = backups(&folder, session.id()).pop().unwrap();
    let kept = codec::decode_session(&fs::read(&copy).unwrap(), session.id()).unwrap();
    assert_eq!(journal(&kept).entries().len(), length);
    step(&mut lesson, &mut session);
    store.write(&session).unwrap();

    let locked = Immutable::new(&copy);
    assert_eq!(store.clear_history(session.id(), 600).err(), Some(Problem::Write.into()));
    let mut session = store.load(session.id()).unwrap();
    assert!(journal(&session).entries().is_empty());
    assert_eq!(journal(&session).start().facelets(), journal(&kept).start().facelets());
    while journal(&session).entries().len() < length {
        moved(&mut session, "U D R");
    }
    store.write(&session).unwrap();
    assert!(copy.exists());
    drop(locked);
    store.retry().unwrap();
    assert!(!copy.exists());
    assert_eq!(store.status(), Status::Ready);
}

#[test]
fn one_file_that_cannot_be_deleted_does_not_save_the_others() {
    // The same names each time, so that the files are found in the same order
    // and the one that stays is not always the last.
    let prepared = Temporary::new();
    let (_, session) = solving_steps(&mut Store::open(&prepared.0), "R U F", 3);
    for which in 0..3 {
        let folder = prepared.copy();
        let mut store = Store::open(&folder.0);
        let mut files = backups(&folder, session.id());
        files.push(folder.file(session.id()));
        assert_eq!(files.len(), 3);
        let locked = Immutable::new(&files[which]);
        assert!(store.delete(session.id()).is_err());
        for (i, file) in files.iter().enumerate() {
            assert_eq!(file.exists(), i == which, "{which}: {}", file.display());
        }
        drop(locked);
        store.retry().unwrap();
        assert!(!files[which].exists());
        assert_eq!(store.status(), Status::Ready);
    }
}

/// The index must not depend on a single file for as long as something is locked.
#[test]
fn an_unfinished_deletion_leaves_a_backup_of_the_index() {
    for whole_profile in [false, true] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (_, session) = solving_steps(&mut store, "R U F", 2);
        solving(&mut store, "F R U", 0);
        let known = ["Cube A", "Cube B", "Cube C"].map(profile);
        for cube in &known {
            store.save_profile(cube.clone()).unwrap();
        }
        let main = folder.0.join("physical/index.json");
        let (locked, left) = if whole_profile {
            let copy = folder.0.join("physical/index.json.unreadable-0000000000000001");
            fs::write(&copy, "Cube A").unwrap();
            let locked = Immutable::new(&copy);
            assert!(store.delete_profile(known[0].id).is_err());
            (locked, &known[1..])
        } else {
            let locked = Immutable::new(&folder.file(session.id()));
            assert!(store.delete(session.id()).is_err());
            (locked, &known[..])
        };
        let mut files = Vec::new();
        for again in [false, true] {
            if again {
                assert!(store.retry().is_err());
            }
            assert_eq!(store.status(), Status::Failed);
            let copies = folder.mentions("index.json.backup-");
            let good = |path: &&PathBuf| codec::decode_index(&fs::read(path).unwrap()).is_ok();
            assert!(copies.iter().filter(good).count() >= 1, "{whole_profile} {again}");
            assert!(!again || copies == files, "one copy is enough");
            files = copies;
        }
        let before = fs::read(&main).unwrap();
        drop(store);
        fs::write(&main, b"{ damaged").unwrap();
        let mut store = Store::open(&folder.0);
        assert_eq!(store.listing(), State::Restored);
        assert_eq!(store.profiles(), left);
        assert_eq!(store.entries().len(), if whole_profile { 2 } else { 1 });
        drop(locked);
        store.retry().unwrap();
        assert_eq!(store.status(), Status::Ready);
        assert_ne!(fs::read(&main).unwrap(), before, "nothing is waiting any more");
        assert!(folder.mentions(&format!("{}.json", session.id())).is_empty() || whole_profile);
        assert!(folder.mentions("Cube A").is_empty() || !whole_profile);
    }
}

/// Names that look like ours but cannot be read, wherever counting would go.
#[test]
fn no_number_of_a_foreign_file_stops_writing() {
    let (quarter, half) = (u64::MAX / 4, u64::MAX / 2);
    let near = |number: u64| [number - 5, number - 2, number - 1, number, number + 1];
    let numbers = [[3, 4, 5, u64::MAX - 1, u64::MAX], near(quarter), near(half)];
    for number in numbers.concat() {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
        let place = folder.file(session.id());
        // One of them has the very next number.
        let foreign = std::collections::BTreeSet::from([2, number])
            .into_iter()
            .map(|number| PathBuf::from(format!("{}.backup-{number:020}", place.display())))
            .collect::<Vec<_>>();
        for file in &foreign {
            assert!(!file.exists());
            fs::write(file, b"not ours").unwrap();
        }
        for _ in 0..8 {
            turn(&mut lesson, &mut session, Unit::Turn);
            store.write(&session).unwrap();
        }
        assert_eq!(store.status(), Status::Ready, "{number}");
        assert!(foreign.iter().all(|file| fs::read(file).unwrap() == b"not ours"));
        assert_eq!(backups(&folder, session.id()).len(), 2 + foreign.len(), "{number}");
        drop(store);
        fs::write(&place, b"{ damaged").unwrap();
        let mut store = Store::open(&folder.0);
        assert_eq!(store.load(session.id()).unwrap().revision(), session.revision() - 1);
    }
}

#[test]
fn a_refused_clearing_leaves_nothing_to_do() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = begin("R U F");
    FAIL.set(Some(Point::Write));
    assert!(store.create(&session).is_err());
    let mut session = session;
    moved(&mut session, "U D R");
    FAIL.set(Some(Point::Write));
    assert!(store.write(&session).is_err());
    assert_eq!(store.clear_history(session.id(), 600).err(), Some(Error::Unfinished));
    assert!(!store.unsaved());
    assert_eq!(store.status(), Status::Ready);
}

/// On a full disk, for example. The names can wait, the last backup cannot.
#[test]
fn copies_of_the_index_stay_until_there_is_a_new_one() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let known = ["Cube A", "Cube B", "Cube C"].map(profile);
    for cube in &known {
        store.save_profile(cube.clone()).unwrap();
    }
    let copies = |folder: &Temporary| folder.mentions("index.json.backup-");
    assert_eq!(copies(&folder).len(), 2);
    // The first backup belongs to the index that says what has to go.
    fail_after(Point::Backup, 1);
    assert_eq!(store.delete_profile(known[0].id).err(), Some(Problem::Write.into()));
    assert!(!fail_pending());
    assert_eq!((copies(&folder).len(), store.status()), (2, Status::Failed));
    store.retry().unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(folder.mentions("Cube A").is_empty() && !copies(&folder).is_empty());
}

/// A good generation that somebody has given a number of their own.
#[test]
fn a_copy_with_an_impossible_number_does_not_stop_writing() {
    for number in [u64::MAX / 2, u64::MAX] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (mut lesson, mut session) = solving(&mut store, "R U F", 2);
        let place = folder.file(session.id());
        let foreign = PathBuf::from(format!("{}.backup-{number:020}", place.display()));
        fs::copy(&place, foreign).unwrap();
        for _ in 0..4 {
            turn(&mut lesson, &mut session, Unit::Turn);
            store.write(&session).unwrap();
        }
        assert_eq!(store.status(), Status::Ready);
        drop(store);
        fs::write(&place, b"{ damaged").unwrap();
        let mut store = Store::open(&folder.0);
        assert_eq!(store.load(session.id()).unwrap().revision(), session.revision() - 1);
    }
}

/// Backups of a later version, for example, or of another user.
#[test]
fn backups_that_were_unreadable_for_a_while_do_not_become_the_newest() {
    use std::os::unix::fs::PermissionsExt;
    let allow = |files: &[PathBuf], mode: u32| {
        for file in files {
            fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    let write = |store: &mut Store, session: &mut Session, times: u64| {
        for i in 0..times {
            session.rename(Some(name(&format!("Name {i}"))), 700);
            store.write(session).unwrap();
        }
    };
    for later in [0, 1, 2, 10] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (_, mut session) = solving(&mut store, "R U F", 0);
        write(&mut store, &mut session, 30);
        let old = backups(&folder, session.id());
        assert_eq!(old.len(), 2);
        allow(&old, 0o000);
        write(&mut store, &mut session, 10);
        allow(&old, 0o600);
        write(&mut store, &mut session, later);
        drop(store);
        fs::write(folder.file(session.id()), b"{ damaged").unwrap();
        let mut store = Store::open(&folder.0);
        let found = store.load(session.id()).unwrap().revision();
        assert_eq!(found, session.revision() - 1, "{later}");
    }
}

/// Nothing can follow it. Better an error than turns without a backup.
#[test]
fn a_good_copy_with_the_last_number_is_reported() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 2);
    let place = folder.file(session.id());
    let last = u64::MAX / 2 - 1;
    let copy = PathBuf::from(format!("{}.backup-{last:020}", place.display()));
    fs::copy(&place, &copy).unwrap();
    // The first write finds that very copy and needs no other.
    let writes: Vec<_> = (0..3)
        .map(|_| {
            turn(&mut lesson, &mut session, Unit::Turn);
            store.write(&session).is_ok()
        })
        .collect();
    assert_eq!(writes, [true, false, false]);
    assert_eq!((store.status(), store.unsaved()), (Status::Failed, true));
    fs::remove_file(&copy).unwrap();
    store.retry().unwrap();
    assert_eq!((store.status(), store.unsaved()), (Status::Ready, false));
}
