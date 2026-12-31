//! What is left after something has failed once and then worked, or after
//! two things have gone wrong.

use super::*;
use serde_json::json;
use std::os::unix::fs::MetadataExt;

pub(super) const FAILURES: [Point; 5] =
    [Point::Write, Point::Validation, Point::Backup, Point::Rename, Point::Purge];

pub(super) fn index(folder: &Temporary) -> codec::Index {
    let bytes = fs::read(folder.0.join("physical/index.json")).unwrap_or_default();
    codec::decode_index(&bytes).unwrap_or_default()
}

pub(super) fn backups(folder: &Temporary, id: Id) -> Vec<PathBuf> {
    folder.mentions(&format!("{id}.json.backup-"))
}

/// A stored session of a named cube with two earlier generations.
pub(super) fn owned(store: &mut Store, cube: &Profile) -> (Lesson, Session) {
    let (mut lesson, mut session) = solving(store, "R U F", 0);
    session.assign(Some(cube), 200);
    store.write(&session).unwrap();
    for _ in 0..3 {
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
    (lesson, session)
}

#[test]
fn a_session_that_was_hard_to_store_never_vanishes_from_the_list() {
    for point in [Point::Write, Point::Validation, Point::Rename] {
        let folder = Temporary::new();
        let mut store = Store::open(&folder.0);
        let (mut lesson, mut session) = begin("R U F");
        FAIL.set(Some(point));
        assert!(store.create(&session).is_err());
        assert_eq!(store.status(), Status::Failed);
        store.retry().unwrap();
        assert_eq!(store.status(), Status::Ready);
        assert_eq!(index(&folder).sessions.len(), 1, "{point:?}");

        FAIL.set(Some(point));
        session.rename(Some(name("Sunday")), 300);
        assert!(store.write(&session).is_err());
        store.retry().unwrap();
        assert_eq!(index(&folder).sessions[0].name, Some(name("Sunday")), "{point:?}");
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
        drop(store);

        fs::write(folder.file(session.id()), b"{ damaged").unwrap();
        fs::remove_file(folder.0.join("physical/index.json")).unwrap();
        for path in folder.mentions("index.json.backup-") {
            fs::remove_file(path).unwrap();
        }
        // Nobody continues the session at the first start.
        for _ in 0..3 {
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready);
            assert_eq!(store.entries().len(), 1);
            assert_eq!(store.entries()[0].state, State::Restored);
            assert_eq!(store.load(session.id()).unwrap().revision(), session.revision() - 1);
            assert_eq!(index(&folder).sessions.len(), 1, "rebuilt and written back");
        }
    }
}

#[test]
fn a_session_with_nothing_but_earlier_generations_is_found_without_an_index() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 3);
    drop(store);
    fs::remove_file(folder.file(session.id())).unwrap();
    fs::remove_dir_all(folder.0.join("physical")).ok();
    fs::create_dir_all(folder.sessions()).unwrap();
    let mut older = session.clone();
    older.rename(Some(name("Older")), 300);
    let number = |n: u64| sibling(&folder.file(session.id()), &format!(".backup-{n:020}"));
    fs::write(number(4), bytes(&older)).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.load(session.id()).unwrap().name(), Some(&name("Older")));
    assert_eq!(store.entries()[0].state, State::Restored);
    store.delete(session.id()).unwrap();
    assert!(!number(4).exists());
}

#[test]
fn a_cleared_history_stays_cleared_whatever_fails_on_the_way() {
    let prepared = Temporary::new();
    let id = solving_steps(&mut Store::open(&prepared.0), "R U F", 3).1.id();
    assert_eq!(backups(&prepared, id).len(), 2);
    // One failure at any step, then the learner tries again.
    for point in FAILURES {
        for skip in 0.. {
            let folder = prepared.copy();
            let mut store = Store::open(&folder.0);
            fail_after(point, skip);
            let result = store.clear_history(id, 600);
            let reached = !fail_pending();
            fail_never();
            let current = store.load(id).unwrap();
            let cleared = current.journal().unwrap().entries().is_empty();
            assert!(reached || (result.is_ok() && cleared));
            assert_eq!(result.is_ok() || store.status() == Status::Failed, cleared);
            store.retry().unwrap();
            assert_eq!(store.status(), Status::Ready, "{point:?} {skip}");
            drop(store);
            for _ in 0..2 {
                let mut store = Store::open(&folder.0);
                assert_eq!(store.status(), Status::Ready);
                let again = store.load(id).unwrap();
                assert_eq!(again.journal().unwrap().entries().is_empty(), cleared);
            }
            let history = folder.mentions("\"Turns\"");
            assert_eq!(history.is_empty(), cleared, "{point:?} {skip}: {history:?}");
            if !reached {
                assert!(skip > 0, "{point:?} never happens");
                break;
            }
        }
    }
}

#[test]
fn a_deleted_profile_stays_deleted_whatever_fails_on_the_way() {
    let prepared = Temporary::new();
    let mut store = Store::open(&prepared.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let first = owned(&mut store, &cube).1;
    let second = owned(&mut store, &cube).1;
    drop(store);
    for point in FAILURES {
        for skip in 0.. {
            let mut reached = false;
            for retry in [true, false] {
                let folder = prepared.copy();
                let mut store = Store::open(&folder.0);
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
                // Without a retry, quitting is all the learner does.
                drop(store);
                let mut store = Store::open(&folder.0);
                assert_eq!(store.status(), Status::Ready);
                assert_eq!(store.profiles().is_empty(), gone, "{point:?} {skip}");
                let named = folder.mentions("Secret cube");
                assert_eq!(named.is_empty(), gone, "{point:?} {skip}: {named:?}");
                for session in [&first, &second] {
                    let found = store.load(session.id()).unwrap();
                    assert_eq!(found.profile().is_none(), gone);
                    let entries = |s: &Session| s.journal().unwrap().entries().len();
                    assert_eq!(entries(&found), entries(session));
                }
            }
            if !reached {
                assert!(skip > 0, "{point:?} never happens");
                break;
            }
        }
    }
}

#[test]
fn a_deleted_session_leaves_no_name_whatever_fails_on_the_way() {
    let prepared = Temporary::new();
    let mut store = Store::open(&prepared.0);
    let (_, mut session) = solving(&mut store, "R U F", 3);
    session.rename(Some(name("Secret session")), 300);
    store.write(&session).unwrap();
    drop(store);
    for point in FAILURES {
        for skip in 0.. {
            let mut reached = false;
            for retry in [true, false] {
                let folder = prepared.copy();
                let mut store = Store::open(&folder.0);
                fail_after(point, skip);
                let result = store.delete(session.id());
                reached = !fail_pending();
                fail_never();
                let gone = store.entries().is_empty();
                assert_eq!(result.is_ok() || store.status() == Status::Failed, gone);
                if retry {
                    store.retry().unwrap();
                }
                drop(store);
                let store = Store::open(&folder.0);
                assert_eq!(store.status(), Status::Ready);
                assert_eq!(store.entries().is_empty(), gone);
                let named = folder.mentions("Secret session");
                assert_eq!(named.is_empty(), gone, "{point:?} {skip}: {named:?}");
            }
            if !reached {
                assert!(skip > 0, "{point:?} never happens");
                break;
            }
        }
    }
}

#[test]
fn a_deletion_leaves_an_earlier_index_behind() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    for i in 0..3 {
        store.save_profile(profile(&format!("Cube {i}"))).unwrap();
    }
    let (_, session) = solving(&mut store, "R", 0);
    store.delete(session.id()).unwrap();
    drop(store);
    fs::write(folder.0.join("physical/index.json"), b"{ damaged").unwrap();
    let store = Store::open(&folder.0);
    assert_eq!(store.profiles().len(), 3);
    assert!(store.entries().is_empty());
}

#[test]
fn a_damaged_file_moves_aside_in_one_step() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 2);
    drop(store);
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    let inode = fs::metadata(folder.file(session.id())).unwrap().ino();
    let store = Store::open(&folder.0);
    assert_eq!(store.entries()[0].state, State::Restored);
    let aside = folder.mentions(".unreadable-");
    assert_eq!(aside.len(), 1);
    let meta = fs::metadata(&aside[0]).unwrap();
    assert_eq!((meta.ino(), meta.nlink()), (inode, 1));
}

#[test]
fn a_finished_cube_that_moved_again_is_kept_even_beyond_the_limit() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving(&mut store, "R", 0);
    while lesson.phase() != Phase::Complete {
        turn(&mut lesson, &mut session, Unit::Group);
    }
    store.write(&session).unwrap();
    assert_eq!(session.group(), Group::Completed);
    for _ in 0..MAX_ACTIVE {
        store.create(&Session::new(&entered("R"), 9)).unwrap();
    }
    let mut lesson = Lesson::resume(session.journal().unwrap());
    let scrambled = parse_sequence("L F").unwrap();
    let command = lesson.returning(gameplay::physical::Return::Moved(scrambled)).unwrap();
    lesson.dispatch(lesson.ticket(), command).unwrap();
    agree(&mut lesson, &mut session);
    assert_eq!(session.group(), Group::Active);
    store.write(&session).unwrap();
    turn(&mut lesson, &mut session, Unit::Turn);
    store.write(&session).unwrap();
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&session));
    let usage = store.usage(Limit::Active).unwrap();
    assert!(usage.used == MAX_ACTIVE + 1 && usage.is_full());
    assert!(store.create(&Session::new(&entered("R"), 9)).is_err());
}

#[test]
fn a_copy_that_went_another_way_never_replaces_the_stored_one() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (mut lesson, mut session) = solving_steps(&mut store, "R U F", 2);
    let cleared = store.clear_history(session.id(), 600).unwrap();
    // The lesson still has the session from before.
    for _ in 0..4 {
        turn(&mut lesson, &mut session, Unit::Turn);
        assert_eq!(store.write(&session), Err(Error::Stale));
    }
    assert_eq!(bytes(&store.load(session.id()).unwrap()), bytes(&cleared));

    let mut one = store.load(session.id()).unwrap();
    let mut two = store.load(session.id()).unwrap();
    one.rename(Some(name("One")), 700);
    store.write(&one).unwrap();
    for _ in 0..3 {
        two.rename(Some(name("Two")), 701);
        assert_eq!(store.write(&two), Err(Error::Stale));
    }
    // Looking at a session does not get in the way of the one in use.
    drop(store.load(session.id()).unwrap());
    one.rename(Some(name("One more")), 702);
    store.write(&one).unwrap();
    // Neither does a file that somebody has changed, even without counting on.
    for revision in [one.revision(), one.revision() + 5] {
        let mut edited: serde_json::Value = serde_json::from_slice(&bytes(&one)).unwrap();
        edited["name"] = json!("Edited");
        edited["revision"] = json!(revision);
        fs::write(folder.file(one.id()), edited.to_string()).unwrap();
        let mut accepted = store.load(one.id()).unwrap();
        for _ in 0..7 {
            one.rename(Some(name("Not seen")), 703);
            assert_eq!(store.write(&one), Err(Error::Stale));
        }
        accepted.rename(Some(name("One more")), 703);
        store.write(&accepted).unwrap();
        one = accepted;
    }
    // Nor does giving up let the given up copy continue.
    FAIL.set(Some(Point::Rename));
    one.rename(Some(name("Lost")), 703);
    assert!(store.write(&one).is_err());
    let mut kept = store.revert(session.id()).unwrap();
    assert_eq!(kept.name(), Some(&name("One more")));
    one.rename(Some(name("Lost again")), 704);
    assert_eq!(store.write(&one), Err(Error::Stale));
    kept.rename(Some(name("Kept")), 705);
    store.write(&kept).unwrap();
}

#[test]
fn leftovers_of_an_interrupted_write_are_swept_up_by_the_owner() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 1);
    let leftovers = [
        sibling(&folder.file(session.id()), ".tmp-0123456789abcdef"),
        sibling(&folder.file(Id::fresh()), ".tmp-0123456789abcdef"),
        folder.0.join("physical/index.json.tmp-0123456789abcdef"),
    ];
    leftovers.iter().for_each(|path| fs::write(path, b"stickers").unwrap());
    drop(Store::open(&folder.0));
    assert!(leftovers.iter().all(|path| path.exists()), "not ours while someone else writes");
    drop(store);
    let store = Store::open(&folder.0);
    assert!(leftovers.iter().all(|path| !path.exists()));
    assert_eq!(store.entries().len(), 1);
}

/// Counting on from the highest number would end the app.
#[test]
fn an_edited_revision_number_cannot_overflow() {
    let (_, session) = begin("R U F");
    let mut json: serde_json::Value = serde_json::from_slice(&bytes(&session)).unwrap();
    for (revision, accepted) in [(u64::MAX, false), (u64::MAX / 2 + 1, false), (900, true)] {
        json["revision"] = json!(revision);
        let decoded = codec::decode_session(json.to_string().as_bytes(), session.id());
        assert_eq!(decoded.is_ok(), accepted, "{revision}");
    }
}

#[test]
fn a_rescan_brings_its_colour_names_only_once_it_is_agreed_on() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, mut session) = solving(&mut store, "R U F", 0);
    let other = ["White", "Blue", "Red", "Yellow", "Green", "Orange"].map(String::from);
    let other = Scheme::new(other).unwrap();
    let rescan = Draft::from_scramble(other.clone(), Rot::IDENTITY, "R U F").unwrap();
    session.enter(&rescan, 300);
    store.write(&session).unwrap();
    let mut session = store.load(session.id()).unwrap();
    assert_eq!(session.scheme(), &scheme());
    assert_eq!(session.draft().unwrap().scheme(), &other);
    let mut given_up = session.clone();
    given_up.discard_draft(301).unwrap();
    assert!(given_up.draft().is_none() && given_up.scheme() == &scheme());

    // The same cube as before, so there is no checkpoint to record.
    let entries = session.journal().unwrap().entries().len();
    let mut corrected = session.clone();
    let turned = Draft::from_scramble(other.clone(), Rot::IDENTITY, "L F").unwrap();
    corrected.enter(&turned, 302);
    let mut lesson = Lesson::resume(session.journal().unwrap());
    let elsewhere = Box::new(cube("L F"));
    lesson.dispatch(lesson.ticket(), Command::Correct(elsewhere)).unwrap();
    agree(&mut lesson, &mut corrected);
    assert!(corrected.draft().is_none() && corrected.scheme() == &other);
    session.accept_draft(302).unwrap();
    assert!(session.draft().is_none());
    assert_eq!(session.accept_draft(303), Err(Error::Invalid));
    store.write(&session).unwrap();
    let session = store.load(session.id()).unwrap();
    assert_eq!(session.scheme(), &other);
    assert_eq!(session.journal().unwrap().entries().len(), entries);
    assert_eq!(Session::new(&rescan, 1).accept_draft(2), Err(Error::Invalid));
}

/// Finder and most programs show the first one, but both are the same folder.
#[test]
fn another_path_of_our_folder_is_still_ours() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving(&mut store, "R U F", 1);
    let index = folder.0.canonicalize().unwrap().join("physical/index.json");
    let other = Path::new("/System/Volumes/Data").join(index.strip_prefix("/").unwrap());
    let before = fs::read(&index).unwrap();
    for path in [&index, &other] {
        assert!(store.export(&session, path, true).is_err());
        let fresh = path.with_file_name("sessions").join("x.rubiccube");
        assert!(store.export(&session, &fresh, false).is_err());
    }
    assert_eq!(fs::read(&index).unwrap(), before);
}

#[test]
fn a_store_says_when_its_list_of_profiles_was_lost() {
    let folder = Temporary::new();
    let index = folder.0.join("physical/index.json");
    let mut store = Store::open(&folder.0);
    assert_eq!(store.listing(), State::Missing);
    store.save_profile(profile("One")).unwrap();
    store.save_profile(profile("Two")).unwrap();
    drop(store);
    assert_eq!(Store::open(&folder.0).listing(), State::Ready);
    fs::write(&index, b"{ damaged").unwrap();
    let store = Store::open(&folder.0);
    assert_eq!((store.listing(), store.profiles().len()), (State::Restored, 1));
    drop(store);
    folder.mentions("index.json.backup-").iter().for_each(|path| fs::remove_file(path).unwrap());
    fs::write(&index, b"{ damaged").unwrap();
    let store = Store::open(&folder.0);
    assert_eq!(store.listing(), State::Blocked(Problem::Damaged));
    assert_eq!((store.status(), store.profiles().len()), (Status::Ready, 0));
}

/// A blocked file still belongs to its profile. Once it can be read again
/// that must not bring the profile back.
#[test]
fn a_profile_does_not_return_with_a_file_that_was_unreadable() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    let (_, session) = owned(&mut store, &cube);
    drop(store);
    let path = folder.file(session.id());
    fs::hard_link(&path, folder.0.join("second name")).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.entries()[0].state, State::Blocked(Problem::Unreadable));
    store.delete_profile(cube.id).unwrap();
    assert_eq!(store.entries()[0].summary.profile, None);
    assert_eq!(store.status(), Status::Ready, "nothing that could be done now");
    drop(store);
    fs::remove_file(folder.0.join("second name")).unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    assert!(store.profiles().is_empty() && folder.mentions("Secret cube").is_empty());
    let found = store.load(session.id()).unwrap();
    assert_eq!((found.profile(), found.revision()), (None, session.revision()));
    assert!(index(&folder).forgotten.is_empty());
}

/// The last good generation may only go once there is a better one.
#[test]
fn deleting_never_takes_the_only_good_copy() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving_steps(&mut store, "R U F", 3);
    drop(store);
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.entries()[0].state, State::Restored);
    let mut found = store.load(session.id()).unwrap();
    let entries = |s: &Session| s.journal().unwrap().entries().len();
    assert_eq!(entries(&found), entries(&session) - 1);

    // Cleared and then damaged before the copies are gone.
    let mut lesson = Lesson::resume(found.journal().unwrap());
    agree(&mut lesson, &mut found);
    while lesson.ticket().cursor().step < 3 {
        turn(&mut lesson, &mut found, Unit::Group);
    }
    store.write(&found).unwrap();
    found.rename(Some(name("Same position")), 800);
    store.write(&found).unwrap();
    let locked: Vec<_> =
        backups(&folder, session.id()).iter().map(|path| Immutable::new(path)).collect();
    assert!(store.clear_history(session.id(), 900).is_err());
    drop((store, locked));
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    let kept = store.load(session.id()).unwrap();
    assert_eq!(
        kept.journal().unwrap().position().facelets(),
        found.journal().unwrap().position().facelets()
    );
}

#[test]
fn a_profile_without_sessions_leaves_nothing_to_do() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let cube = profile("Secret cube");
    store.save_profile(cube.clone()).unwrap();
    store.delete_profile(cube.id).unwrap();
    assert_eq!(store.status(), Status::Ready);
    assert!(index(&folder).forgotten.is_empty() && folder.mentions("Secret cube").is_empty());
}

/// Two things go wrong. The generation in use is one that was to be deleted.
#[test]
fn a_clearing_is_finished_from_an_earlier_generation() {
    let folder = Temporary::new();
    let mut store = Store::open(&folder.0);
    let (_, session) = solving_steps(&mut store, "R U F", 3);
    fail_after(Point::Purge, 0);
    assert!(store.clear_history(session.id(), 600).is_err());
    let mut cleared = store.load(session.id()).unwrap();
    cleared.rename(Some(name("Cleared")), 601);
    fail_after(Point::Purge, 0);
    store.write(&cleared).unwrap();
    assert!(!fail_pending() && store.status() == Status::Failed);
    drop(store);
    assert!(!folder.mentions("\"Turns\"").is_empty());
    fs::write(folder.file(session.id()), b"{ damaged").unwrap();
    let mut store = Store::open(&folder.0);
    assert_eq!(store.status(), Status::Ready);
    let found = store.load(session.id()).unwrap();
    assert!(found.journal().unwrap().entries().is_empty());
    assert_eq!(found.revision(), cleared.revision() - 1);
    assert!(folder.mentions("\"Turns\"").is_empty());
}

#[test]
fn copies_are_only_purged_beside_a_good_document() {
    use crate::storage::{Lock, Slot};
    let folder = Temporary::new();
    let path = folder.0.join("notes");
    let backup = sibling(&path, ".backup-00000000000000000001");
    fs::write(&backup, b"good").unwrap();
    let lock = Lock::acquire(&path).unwrap();
    let mut slot = Slot::new(&path, 100, |bytes| bytes.starts_with(b"good"));
    for content in [None, Some(b"bad")] {
        if let Some(bytes) = content {
            fs::write(&path, bytes).unwrap();
        }
        slot.load().unwrap();
        assert_eq!(slot.purge_copies(&lock, |_| false), Err(Problem::Write));
        assert!(backup.exists());
    }
    fs::write(&path, b"good again").unwrap();
    assert_eq!(slot.purge_copies(&lock, |_| false), Err(Problem::Changed), "not the one we know");
    slot.load().unwrap();
    slot.purge_copies(&lock, |_| false).unwrap();
    assert!(!backup.exists() && path.exists());
}
