use super::*;
use crate::save::Save;
use gameplay::physical::Return;
use std::os::unix::fs::{PermissionsExt, symlink};

fn states(store: &Store) -> Vec<State> {
    let mut entries = store.entries();
    entries.sort_by_key(|entry| entry.summary.id);
    entries.into_iter().map(|entry| entry.state).collect()
}

#[test]
fn the_player_save_and_the_physical_folder_do_not_know_each_other() {
    let folder = Temporary::new();
    let path = folder.0.join("save.json");
    let original = include_bytes!("../../../../../art/screenshots/scores.json");
    fs::write(&path, original).unwrap();
    let mut save = Save::load_from(&path);
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 3);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(store.status(), Status::Ready);

    save.settings.inspection = true;
    save.store();
    assert!(!save.unsaved);
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    drop(save);
    let again = Save::load_from(&path);
    assert!(again.settings.inspection);
    assert_eq!(again.status, crate::save::Status::Ready);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 4);
}

#[test]
fn profiles_groups_and_sessions_survive_a_restart() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Travel cube");
    store.save_profile(cube.clone()).unwrap();
    let (mut lesson, mut done) = solving(&mut store, "R", 0);
    while lesson.phase() != Phase::Complete {
        turn(&mut lesson, &mut done, Unit::Group);
        store.write(&done).unwrap();
    }
    let (_, mut active) = solving(&mut store, "R U F", 2);
    active.assign(Some(&cube), 500);
    active.rename(Some(name("Sunday")), 501);
    store.write(&active).unwrap();
    let mut old = Session::new(&entered("L"), 50);
    old.archive(51);
    store.create(&old).unwrap();
    drop(store);

    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    assert_eq!(store.profiles(), std::slice::from_ref(&cube));
    let listed: Vec<_> =
        store.entries().iter().map(|e| (e.summary.id, e.summary.group, e.state)).collect();
    assert_eq!(
        listed,
        [
            (active.id(), Group::Active, State::Ready),
            (done.id(), Group::Completed, State::Ready),
            (old.id(), Group::Archived, State::Ready),
        ],
        "the most recent comes first"
    );
    assert_eq!(bytes(&store.load(active.id()).unwrap()), bytes(&active));
    assert_eq!(store.entries()[0].summary.profile, Some(cube.id));
    let size = Usage { used: bytes(&active).len(), limit: MAX_SESSION_BYTES };
    assert_eq!(store.entries()[0].size, size);
    for path in [folder.0.join("physical"), folder.sessions()] {
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o077, 0);
    }
    assert_eq!(fs::metadata(folder.file(done.id())).unwrap().permissions().mode() & 0o077, 0);
    fn sent<T: Send>(_: T) {}
    sent(store);
}

#[test]
fn a_restart_compares_first_and_all_four_answers_can_be_stored() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 3);
    let confirmed = lesson.confirmed().unwrap().facelets();
    // Watching the next turn, even to its end, does not store anything.
    let files = folder.contents();
    lesson.dispatch(lesson.ticket(), Command::Show(Unit::Turn)).unwrap();
    lesson.dispatch(lesson.ticket(), Command::Preview(1)).unwrap();
    assert_ne!(lesson.demonstration().unwrap().facelets(), confirmed);
    assert_eq!(folder.contents(), files);
    drop((lesson, store));

    let extra = parse_sequence("U2 L").unwrap();
    let rescan = Box::new(super::cube("L F"));
    for answer in [
        Return::Matches,
        Return::Moved(extra.clone()),
        Return::Rescanned(rescan.clone()),
        Return::New(rescan.clone()),
    ] {
        let mut store = Store::open(&folder.0);
        session = store.load(session.id()).unwrap();
        let entries = session.journal().unwrap().entries().len();
        let before = session.journal().unwrap().position().clone();
        let mut lesson = Lesson::resume(session.journal().unwrap());
        assert_eq!(lesson.comparison().unwrap().facelets(), before.facelets());
        assert!(lesson.demonstration().is_none() && lesson.instruction().is_none());
        let command = lesson.returning(answer.clone()).unwrap();
        match answer {
            Return::Matches => {
                assert_eq!(before.facelets(), confirmed);
                assert!(matches!(lesson.dispatch(lesson.ticket(), command), Ok(Event::Resumed)));
                plan(&mut lesson);
            }
            Return::New(_) => {
                lesson.dispatch(lesson.ticket(), command).unwrap();
                let mut fresh = Session::new(&entered("L F"), 900);
                agree(&mut lesson, &mut fresh);
                store.create(&fresh).unwrap();
                assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
                assert_eq!(store.entries().len(), 2);
                continue;
            }
            _ => {
                lesson.dispatch(lesson.ticket(), command).unwrap();
                let stored = store.load(session.id()).unwrap();
                assert_eq!(bytes(&stored), bytes(&session), "not before the agreement");
                agree(&mut lesson, &mut session);
                assert_eq!(session.journal().unwrap().entries().len(), entries + 1);
            }
        }
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
}

#[test]
fn a_full_disk_keeps_every_change_until_a_retry_succeeds() {
    for point in [Point::Write, Point::Validation, Point::Backup, Point::Rename] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
        let (_, other) = solving(&mut store, "L", 0);
        let stored = fs::read(folder.file(session.id())).unwrap();
        FAIL.set(Some(point));
        turn(&mut lesson, &mut session, Unit::Turn);
        assert_eq!(store.write(&session), Err(Error::Storage(Problem::Write)), "{point:?}");
        assert_eq!(FAIL.get(), None, "{point:?} was not reached");
        assert_eq!(fs::read(folder.file(session.id())).unwrap(), stored);
        assert!(store.unsaved() && store.status() == Status::Failed);
        let waiting = store.entries().iter().filter(|entry| entry.unsaved).count();
        assert_eq!(waiting, 1, "the other session is not affected");
        assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));

        // The next turn fails as well. One retry stores both, in order.
        FAIL.set(Some(point));
        turn(&mut lesson, &mut session, Unit::Turn);
        assert!(store.write(&session).is_err());
        store.retry().unwrap();
        assert_eq!(store.status(), Status::Ready);
        drop(store);
        let mut store = Store::open(&folder.0);
        assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
        assert_eq!(bytes(&store.load(other.id()).unwrap()), bytes(&other));
        assert!(folder.mentions(".tmp-").is_empty());
    }
}

#[test]
fn older_revisions_never_replace_newer_ones() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
    let first = session.clone();
    turn(&mut lesson, &mut session, Unit::Turn);
    let second = session.clone();
    turn(&mut lesson, &mut session, Unit::Turn);
    // A worker may deliver them in the wrong order.
    store.write(&session).unwrap();
    for late in [&second, &first, &session] {
        assert_eq!(store.write(late), Err(Error::Stale));
    }
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
    assert_eq!(store.create(&session), Err(Error::Exists));
    assert_eq!(store.write(&Session::new(&entered("R"), 1)), Err(Error::Unknown));
}

#[test]
fn folders_without_write_permission_keep_changes_in_memory() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
    let mode = |mode| {
        fs::set_permissions(folder.sessions(), fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o500);
    if fs::write(folder.sessions().join("probe"), b"").is_ok() {
        return mode(0o700); // Running as root, where permissions mean nothing.
    }
    turn(&mut lesson, &mut session, Unit::Turn);
    assert!(store.write(&session).is_err());
    assert_eq!(store.status(), Status::Failed);
    assert!(store.create(&Session::new(&entered("L"), 9)).is_err());
    mode(0o700);
    store.retry().unwrap();
    assert_eq!(store.status(), Status::Ready);
    drop(store);
    assert_eq!(Store::open(&folder.0).entries().len(), 2);

    let sealed = Temporary::new();
    fs::set_permissions(&sealed.0, fs::Permissions::from_mode(0o500)).unwrap();
    let mut store = Store::open(&sealed.0);
    assert_eq!(store.status(), Status::ReadOnly(Problem::Unreadable));
    assert!(store.create(&session).is_err());
    fs::set_permissions(&sealed.0, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn links_in_place_of_our_folders_and_files_are_not_followed() {
    let elsewhere = Temporary::new();
    let precious = elsewhere.0.join("precious");
    fs::write(&precious, b"do not touch").unwrap();
    let untouched =
        || assert_eq!(elsewhere.contents(), [(precious.clone(), b"do not touch".to_vec())]);

    let folder = Temporary::new();
    symlink(&elsewhere.0, folder.0.join("physical")).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::ReadOnly(Problem::Unreadable));
    let (_, session) = begin("R");
    assert!(store.create(&session).is_err());
    untouched();

    let folder = Temporary::new();
    fs::create_dir(folder.0.join("physical")).unwrap();
    symlink(&elsewhere.0, folder.sessions()).unwrap();
    assert_eq!(Store::open(&folder.0).status(), Status::ReadOnly(Problem::Unreadable));
    untouched();

    // One linked, one hard-linked and one real session.
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let ids: Vec<_> = (0..3).map(|_| solving(&mut store, "R U F", 1).1.id()).collect();
    drop(store);
    fs::remove_file(folder.file(ids[0])).unwrap();
    symlink(&precious, folder.file(ids[0])).unwrap();
    fs::hard_link(folder.file(ids[1]), folder.0.join("second name")).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    for id in &ids[..2] {
        assert_eq!(store.load(*id).unwrap_err(), Error::Storage(Problem::Unreadable));
    }
    let mut session = store.load(ids[2]).unwrap();
    session.rename(Some(name("Fine")), 800);
    store.write(&session).unwrap();
    store.delete(ids[0]).unwrap();
    untouched();

    // The folder is swapped while the app is running.
    fs::rename(folder.sessions(), folder.0.join("moved")).unwrap();
    symlink(&elsewhere.0, folder.sessions()).unwrap();
    session.rename(Some(name("Lost")), 801);
    assert_eq!(store.write(&session), Err(Error::Storage(Problem::Changed)));
    assert_eq!(store.status(), Status::ReadOnly(Problem::Changed));
    assert!(store.unsaved(), "the change is still known");
    assert_eq!(store.load(session.id()).unwrap().name(), Some(&name("Lost")));
    untouched();
}

#[test]
fn a_second_owner_can_look_but_not_touch() {
    let folder = Temporary::new();
    let mut first = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut first, "R U F", 2);
    let (_, broken) = solving(&mut first, "L", 1);
    fs::write(folder.file(broken.id()), b"{ damaged").unwrap();
    let files = folder.contents();
    let mut second = Store::open(&folder.0);
    assert_eq!(second.status(), Status::ReadOnly(Problem::Locked));
    let mut copy = second.load(session.id()).unwrap();
    assert_eq!(bytes(&copy), bytes(&session));
    assert_eq!(second.load(broken.id()).unwrap().revision(), broken.revision() - 1);
    copy.rename(Some(name("Second")), 900);
    assert_eq!(second.write(&copy), Err(Error::Storage(Problem::Locked)));
    assert!(second.delete(session.id()).is_err());
    assert!(second.create(&begin("F").1).is_err());
    assert!(second.save_profile(profile("Second")).is_err());
    assert!(second.profiles().is_empty());
    assert_eq!(folder.contents(), files, "not even the damaged file has moved");

    turn(&mut lesson, &mut session, Unit::Turn);
    first.write(&session).unwrap();
    // Deleting the lock file breaks ownership, so stop writing at once.
    fs::remove_file(folder.0.join("physical/index.json.lock")).unwrap();
    turn(&mut lesson, &mut session, Unit::Turn);
    assert!(first.write(&session).is_err());
    assert_eq!(first.status(), Status::ReadOnly(Problem::Changed));
}

#[test]
fn an_edit_by_another_program_blocks_only_that_session() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
    let (mut other_lesson, mut other) = solving(&mut store, "L", 0);
    let mut edited = session.clone();
    edited.rename(Some(name("Edited")), 700);
    fs::write(folder.file(session.id()), bytes(&edited)).unwrap();
    turn(&mut lesson, &mut session, Unit::Turn);
    assert_eq!(store.write(&session), Err(Error::Storage(Problem::Changed)));
    assert!(states(&store).contains(&State::Blocked(Problem::Changed)));
    turn(&mut other_lesson, &mut other, Unit::Turn);
    store.write(&other).unwrap();
    assert_eq!(fs::read(folder.file(session.id())).unwrap(), bytes(&edited));
    let accepted = store.revert(session.id()).unwrap();
    assert_eq!(accepted.name(), Some(&name("Edited")));
    assert_eq!(store.status(), Status::Ready);
}

#[test]
fn a_damaged_session_returns_to_its_predecessor_and_leaves_the_others_alone() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, healthy) = solving(&mut store, "L", 2);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 3);
    let previous = bytes(&session);
    turn(&mut lesson, &mut session, Unit::Turn);
    store.write(&session).unwrap();
    let (_, alone) = begin("F");
    store.create(&alone).unwrap();
    let mut newer = begin("B").1;
    newer.rename(Some(name("From the future")), 600);
    store.create(&newer).unwrap();
    drop(store);
    let half = &bytes(&session)[..200];
    fs::write(folder.file(session.id()), half).unwrap();
    fs::write(folder.file(alone.id()), b"").unwrap();
    let future = br#"{"version":2,"id":"unknown"}"#;
    fs::write(folder.file(newer.id()), future).unwrap();

    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    let restored = store.load(session.id()).unwrap();
    assert_eq!(bytes(&restored), previous, "the last turn but one");
    let state = |store: &Store, id| {
        store.entries().iter().find(|entry| entry.summary.id == id).unwrap().state
    };
    assert_eq!(state(&store, session.id()), State::Restored);
    let aside = folder.mentions(".unreadable-");
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read(&aside[0]).unwrap(), half);
    assert_eq!(state(&store, alone.id()), State::Blocked(Problem::Damaged));
    assert_eq!(store.load(alone.id()).unwrap_err(), Error::Storage(Problem::Damaged));
    assert_eq!(fs::read(folder.file(alone.id())).unwrap(), b"");
    assert_eq!(state(&store, newer.id()), State::Blocked(Problem::Unsupported));
    assert_eq!(fs::read(folder.file(newer.id())).unwrap(), future);
    let listed = store.entries().into_iter().find(|e| e.summary.id == newer.id()).unwrap();
    assert_eq!(listed.summary.name, Some(name("From the future")), "the index remembers");
    assert_eq!(bytes(&store.load(healthy.id()).unwrap()), bytes(&healthy));

    // Continue from the predecessor. The next write makes it regular again.
    let mut restored = restored;
    restored.rename(Some(name("Saved")), 950);
    store.write(&restored).unwrap();
    assert_eq!(state(&store, session.id()), State::Ready);
    drop(store);
    assert_eq!(state(&Store::open(&folder.0), session.id()), State::Ready);

    // Without its file, there is nothing left but the line in the index.
    fs::remove_file(folder.file(alone.id())).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(state(&store, alone.id()), State::Missing);
    assert_eq!(store.load(alone.id()).unwrap_err(), Error::Unknown);
    store.delete(alone.id()).unwrap();
    assert_eq!(store.entries().len(), 3);
}

#[test]
fn a_lost_index_is_rebuilt_and_a_newer_one_is_left_alone() {
    let folder = Temporary::new();
    let index = folder.0.join("physical/index.json");
    let mut store = Store::open(&folder.0);
    let cube = profile("Travel cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, mut session) = solving(&mut store, "R U F", 2);
    session.assign(Some(&cube), 500);
    store.write(&session).unwrap();
    let (_, unowned) = solving(&mut store, "L", 0);
    drop(store);

    for damage in [None, Some(b"{ damaged".as_slice()), Some(b"")] {
        for backups in [true, false] {
            let folder = folder.copy();
            let index = folder.0.join("physical/index.json");
            match damage {
                None => fs::remove_file(&index).unwrap(),
                Some(bytes) => fs::write(&index, bytes).unwrap(),
            }
            if !backups {
                for path in folder.mentions("index.json.backup-") {
                    fs::remove_file(path).unwrap();
                }
            }
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready);
            assert_eq!(states(&store), [State::Ready; 2]);
            // The names of the cubes are nowhere else.
            let known = if backups { std::slice::from_ref(&cube) } else { &[] };
            assert_eq!(store.profiles(), known);
            let mut expected = session.clone();
            expected.profile = backups.then_some(cube.id);
            assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&expected));
            assert_eq!(bytes(&store.load(unowned.id()).unwrap()), bytes(&unowned));
            if damage.is_some() {
                assert!(!folder.mentions("index.json.unreadable-").is_empty());
            }
        }
    }

    let future = br#"{"version":2,"cubes":[]}"#;
    fs::write(&index, future).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::ReadOnly(Problem::Unsupported));
    assert!(store.load(session.id()).is_ok(), "still there to look at");
    session.rename(None, 600);
    assert!(store.write(&session).is_err());
    assert_eq!(fs::read(&index).unwrap(), future);
    drop(store);

    // The same identifier twice, or one that is also being deleted.
    let twice = |removing| {
        let row = serde_json::json!({
            "id": session.id(), "name": null, "profile": null, "group": "Active",
            "created_at": 1, "updated_at": 1,
        });
        let rows = if removing { vec![row] } else { vec![row.clone(), row] };
        let removing = if removing { vec![session.id()] } else { Vec::new() };
        serde_json::json!({
            "version": 1, "profiles": [], "sessions": rows, "removing": removing,
            "clearing": [], "forgotten": [],
        })
    };
    for removing in [true, false] {
        fs::write(&index, twice(removing).to_string()).unwrap();
        let store = Store::open(&folder.0);
        assert_eq!(states(&store), [State::Ready; 2]);
    }
}

#[test]
fn a_session_is_safe_before_the_index_knows_it() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let physical = folder.0.join("physical");
    let mode = |mode| fs::set_permissions(&physical, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    if fs::write(physical.join("probe"), b"").is_ok() {
        return mode(0o700); // Running as root, where permissions mean nothing.
    }
    let (mut lesson, mut session) = begin("R U F");
    store.create(&session).unwrap();
    assert_eq!(store.status(), Status::Failed, "the index is waiting");
    assert!(folder.file(session.id()).exists() && !physical.join("index.json").exists());
    mode(0o700);
    turn(&mut lesson, &mut session, Unit::Turn);
    store.write(&session).unwrap();
    assert_eq!(store.status(), Status::Ready, "the next write brings it along");
    assert!(!folder.mentions("index.json").is_empty());
    let index = codec::decode_index(&fs::read(physical.join("index.json")).unwrap()).unwrap();
    assert_eq!(index.sessions.len(), 1);
}

#[test]
fn an_implausible_number_of_sessions_is_not_cut_short() {
    let folder = Temporary::new();
    drop(Store::open(&folder.0));
    for _ in 0..=codec::MAX_LISTED {
        fs::write(folder.file(Id::fresh()), b"").unwrap();
    }
    let store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::ReadOnly(Problem::Unreadable));
    let row = |i: u128| {
        serde_json::json!({
            "id": format!("{i:032x}"), "name": null, "profile": null, "group": "Active",
            "created_at": 1, "updated_at": 1,
        })
    };
    for (count, accepted) in [(codec::MAX_LISTED, true), (codec::MAX_LISTED + 1, false)] {
        let rows: Vec<_> = (0..count as u128).map(row).collect();
        let index = serde_json::json!({
            "version": 1, "profiles": [], "sessions": rows, "removing": [],
            "clearing": [], "forgotten": [],
        });
        assert_eq!(codec::decode_index(index.to_string().as_bytes()).is_ok(), accepted);
    }
}

#[test]
fn a_copied_session_file_does_not_become_a_second_session() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 1);
    drop(store);
    let copy = Id::fresh();
    fs::copy(folder.file(session.id()), folder.file(copy)).unwrap();
    for stray in ["notes.txt", "..json", "0.json", "x/../y.json.bak"] {
        let _ = fs::write(folder.sessions().join(stray), b"{}");
    }
    let mut store = Store::open(&folder.0);
    assert_eq!(store.entries().len(), 2);
    assert_eq!(store.load(copy).unwrap_err(), Error::Storage(Problem::Damaged));
    assert!(store.load(session.id()).is_ok());
}

#[test]
fn full_collections_refuse_more_and_never_evict() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    for i in 0..MAX_PROFILES {
        store.save_profile(profile(&format!("Cube {i}"))).unwrap();
    }
    let extra = store.save_profile(profile("One more"));
    assert_eq!(extra, Err(Error::Full(Limit::Profiles)));
    let mut known = store.profiles()[0].clone();
    known.name = name("Renamed");
    store.save_profile(known).unwrap();
    assert_eq!(store.profiles().len(), MAX_PROFILES);

    let mut active = Vec::new();
    for i in 0..MAX_ACTIVE {
        assert_eq!(store.usage(Limit::Active).unwrap().is_nearly_full(), i >= 7);
        let session = Session::new(&entered("R"), i as u64);
        store.create(&session).unwrap();
        active.push(session);
    }
    let ninth = Session::new(&entered("R"), 9);
    assert_eq!(store.create(&ninth), Err(Error::Full(Limit::Active)));
    assert_eq!(store.entries().len(), MAX_ACTIVE);
    active[0].archive(10);
    store.write(&active[0]).unwrap();
    store.create(&ninth).unwrap();
    let id = active[0].id();
    assert_eq!(store.unarchive(id, 11).unwrap_err(), Error::Full(Limit::Active));
    assert_eq!(store.load(id).unwrap().group(), Group::Archived);
    assert_eq!(store.status(), Status::Ready);

    while !store.usage(Limit::Sessions).unwrap().is_full() {
        let mut session = Session::new(&entered("L"), 20);
        session.archive(21);
        store.create(&session).unwrap();
    }
    assert_eq!(store.entries().len(), MAX_SESSIONS);
    let mut last = Session::new(&entered("L"), 20);
    last.archive(21);
    assert_eq!(store.create(&last), Err(Error::Full(Limit::Sessions)));
    drop(store);
    let mut store = Store::open(&folder.0);
    assert_eq!(states(&store), [State::Ready; MAX_SESSIONS]);
    store.delete(ninth.id()).unwrap();
    store.create(&last).unwrap();
}

#[test]
fn deleting_leaves_no_copy_of_what_was_deleted() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, mut session) = solving_steps(&mut store, "R U F", 3);
    session.assign(Some(&cube), 500);
    store.write(&session).unwrap();
    session.rename(Some(name("Secret session")), 501);
    store.write(&session).unwrap();
    session.rename(Some(name("Secret session again")), 502);
    store.write(&session).unwrap();
    let (_, other) = solving(&mut store, "L", 1);
    let known = |text: &str| !folder.mentions(text).is_empty();
    assert!(known("Secret cube") && known("Secret session"));

    // The session outlives its profile.
    store.delete_profile(cube.id).unwrap();
    assert!(!known("Secret cube"), "{:?}", folder.mentions("Secret cube"));
    assert!(store.profiles().is_empty());
    let mut session = store.load(session.id()).unwrap();
    assert_eq!((session.profile(), session.scheme()), (None, &scheme()));
    assert_eq!(store.delete_profile(cube.id), Err(Error::Unknown));

    // The cube outlives its history.
    let before = session.journal().unwrap().position().facelets();
    assert!(known("\"Turns\""));
    session = store.clear_history(session.id(), 600).unwrap();
    let journal = session.journal().unwrap();
    assert!(journal.entries().is_empty());
    assert_eq!(journal.start().facelets(), before);
    let own = folder.mentions(&session.id().to_string());
    let own = own.iter().filter(|p| p.starts_with(folder.sessions()));
    assert_eq!(own.count(), 1, "earlier generations contain the history");

    fs::write(folder.sessions().join(format!("{}.json.unreadable-1", session.id())), b"Secret")
        .unwrap();
    store.delete(session.id()).unwrap();
    assert!(!known("Secret"));
    let left = folder.mentions(&session.id().to_string());
    assert!(left.iter().all(|path| path.starts_with(folder.0.join("physical"))), "{left:?}");
    assert!(left.iter().all(|path| !path.starts_with(folder.sessions())), "{left:?}");
    assert_eq!(store.load(session.id()).unwrap_err(), Error::Unknown);
    assert_eq!(bytes(&store.load(other.id()).unwrap()), bytes(&other));
    drop(store);
    let store = Store::open(&folder.0);
    assert_eq!(store.entries().len(), 1);
    assert_eq!(store.status(), Status::Ready);
}

#[test]
fn the_history_stays_during_a_twist_and_when_clearing_fails() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R U F", 1);
    let original = bytes(&session);
    FAIL.set(Some(Point::Rename));
    assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Problem::Write.into());
    assert_eq!(fs::read(folder.file(session.id())).unwrap(), original);
    assert_eq!(bytes(&store.revert(session.id()).unwrap()), original);

    // Inside any step, the position alone would lead back to an earlier stage.
    while lesson.ticket().cursor().offset == 0 {
        turn(&mut lesson, &mut session, Unit::Turn);
    }
    store.write(&session).unwrap();
    assert!(session.journal().unwrap().lesson().protected.is_none());
    assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Error::Unfinished);
    while session.journal().unwrap().lesson().protected.is_none() {
        turn(&mut lesson, &mut session, Unit::Group);
    }
    store.write(&session).unwrap();
    assert_eq!(store.clear_history(session.id(), 600).unwrap_err(), Error::Unfinished);
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
}

#[test]
fn a_deletion_that_cannot_be_recorded_does_not_happen() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 1);
    // Refused changes are not waiting for anything either.
    let refused = |store: &Store| assert_eq!(store.status(), Status::Ready);
    FAIL.set(Some(Point::Rename));
    assert!(store.delete(session.id()).is_err());
    refused(&store);
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
    let cube = profile("Kept");
    FAIL.set(Some(Point::Rename));
    assert!(store.save_profile(cube.clone()).is_err());
    refused(&store);
    assert!(store.profiles().is_empty());
    store.save_profile(cube.clone()).unwrap();
    FAIL.set(Some(Point::Rename));
    assert!(store.delete_profile(cube.id).is_err());
    refused(&store);
    assert_eq!(store.profiles(), [cube]);

    // Recorded but interrupted. A retry finishes it.
    FAIL.set(Some(Point::Purge));
    assert!(store.delete(session.id()).is_err());
    assert_eq!(store.load(session.id()).unwrap_err(), Error::Unknown);
    store.retry().unwrap();
    assert!(!folder.file(session.id()).exists());
}

/// Run alone, see docs/persistence.md:
/// `cargo test --release -p rubiccube physical_store_timing -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn physical_store_timing() {
    let measure = |label: &str, rounds: usize, mut work: Box<dyn FnMut() + '_>| {
        let mut times: Vec<_> = (0..rounds)
            .map(|_| {
                let start = std::time::Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{label}: median {:.2} ms, worst {:.2} ms", times[rounds / 2], times[rounds - 1]);
    };
    for entries in [100, MAX_OPERATIONS] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let mut session = super::documents::long(entries);
        store.create(&session).unwrap();
        println!("{entries} turns, {} bytes", bytes(&session).len());
        let mut now = 1000;
        let write = || {
            now += 1;
            session.rename(None, now);
            store.write(&session).unwrap();
        };
        measure("  write", 50, Box::new(write));
        drop(store);
        measure("  open with one session", 20, Box::new(|| drop(Store::open(&folder.0))));
    }
    for entries in [100, MAX_OPERATIONS] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        for _ in 0..MAX_SESSIONS {
            let mut session = super::documents::long(entries);
            session.archive(500);
            store.create(&session).unwrap();
        }
        drop(store);
        let open = Box::new(|| drop(Store::open(&folder.0)));
        measure(&format!("open with 100 sessions of {entries} turns"), 5, open);
    }
}
