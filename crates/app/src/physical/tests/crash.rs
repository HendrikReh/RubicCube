//! End a real process between any two steps on the disk and look at what
//! the next start finds.
use super::*;
use std::process::Command as Process;

const FOLDER: &str = "RUBICCUBE_CRASH_FOLDER";
const STEP: &str = "RUBICCUBE_CRASH_STEP";
const POINTS: [Point; 7] = [
    Point::Write,
    Point::Validation,
    Point::Backup,
    Point::Recovery,
    Point::Rename,
    Point::Prune,
    Point::Purge,
];

/// Run the test again in a process that is killed at the given step. Returns
/// false once the work is over before that step is reached.
fn crashes(test: &str, folder: &Path, point: usize, hit: u32) -> bool {
    let output = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("physical::tests::crash::{test}"), "--nocapture"])
        .env(FOLDER, folder)
        .env(STEP, format!("{point} {hit}"))
        .output()
        .unwrap();
    if output.status.success() {
        return false;
    }
    use std::os::unix::process::ExitStatusExt;
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.signal(), Some(libc::SIGKILL), "{log}");
    true
}

fn child() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os(FOLDER)?);
    assert!(folder.starts_with(std::env::temp_dir()));
    let step = std::env::var(STEP).unwrap();
    let (point, hit) = step.split_once(' ').unwrap();
    CRASH.set(Some((POINTS[point.parse::<usize>().unwrap()], hit.parse().unwrap())));
    Some(folder)
}

/// Reopen after every possible interruption of `test`.
fn each_crash(test: &str, prepare: impl Fn(&Path), check: impl Fn(&Temporary, Point)) -> usize {
    let mut crashes_seen = 0;
    for (index, &point) in POINTS.iter().enumerate() {
        for hit in 0.. {
            let folder = Temporary::new();
            prepare(&folder.0);
            if !crashes(test, &folder.0, index, hit) {
                break;
            }
            crashes_seen += 1;
            check(&folder, point);
        }
    }
    crashes_seen
}

#[test]
fn every_interrupted_write_leaves_the_last_or_the_previous_turn() {
    if let Some(folder) = child() {
        let mut store = Store::open(&folder);
        let id = store.entries().iter().find(|e| e.summary.name.is_none()).unwrap().summary.id;
        let mut session = store.load(id).unwrap();
        let mut lesson = Lesson::resume(session.journal().unwrap());
        agree(&mut lesson, &mut session);
        for _ in 0..3 {
            turn(&mut lesson, &mut session, Unit::Turn);
            store.write(&session).unwrap();
            // Whatever the parent finds must be at least this recent.
            fs::write(folder.join("acknowledged"), session.revision().to_string()).unwrap();
        }
        session.rename(Some(name("Renamed")), 700);
        store.write(&session).unwrap();
        return;
    }
    let other = std::cell::RefCell::new(Vec::new());
    let count = each_crash(
        "every_interrupted_write_leaves_the_last_or_the_previous_turn",
        |folder| {
            let mut store = Store::open(folder);
            solving(&mut store, "R U F", 1);
            let (_, mut session) = begin("L");
            session.rename(Some(name("Other")), 90);
            store.create(&session).unwrap();
            other.replace(bytes(&session));
        },
        |folder, point| {
            let acknowledged = fs::read_to_string(folder.0.join("acknowledged"));
            let acknowledged: u64 = acknowledged.map_or(3, |text| text.parse().unwrap());
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready, "{point:?}");
            let mut found = 0;
            for entry in store.entries() {
                assert_eq!(entry.state, State::Ready, "{point:?}");
                let mut session = store.load(entry.summary.id).unwrap();
                if entry.summary.name == Some(name("Other")) {
                    assert_eq!(bytes(&session), *other.borrow());
                    continue;
                }
                let revision = session.revision();
                assert!(
                    (acknowledged..=acknowledged + 1).contains(&revision),
                    "{point:?}: {revision} after {acknowledged}"
                );
                let mut lesson = Lesson::resume(session.journal().unwrap());
                assert!(lesson.demonstration().is_none());
                agree(&mut lesson, &mut session);
                turn(&mut lesson, &mut session, Unit::Turn);
                store.write(&session).unwrap();
                found += 1;
            }
            assert_eq!(found, 1);
        },
    );
    // Three turns and a new name, each in several steps, and the index.
    assert!(count >= 20, "only {count} interruptions");
}

#[test]
fn an_interrupted_deletion_is_finished_by_the_next_start() {
    if let Some(folder) = child() {
        let mut store = Store::open(&folder);
        let entries = store.entries();
        let entry = entries.iter().find(|e| e.summary.name == Some(name("Secret"))).unwrap();
        store.delete(entry.summary.id).unwrap();
        return;
    }
    let count = each_crash(
        "an_interrupted_deletion_is_finished_by_the_next_start",
        |folder| {
            let mut store = Store::open(folder);
            let (_, mut session) = solving(&mut store, "R U F", 3);
            session.rename(Some(name("Secret")), 90);
            store.write(&session).unwrap();
            solving(&mut store, "L", 1);
        },
        |folder, point| {
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready, "{point:?}");
            let entries = store.entries();
            if let Some(entry) = entries.iter().find(|e| e.summary.name.is_some()) {
                // Not yet recorded, so nothing at all may be missing.
                assert_eq!(entries.len(), 2);
                assert_eq!(entry.state, State::Ready);
                store.load(entry.summary.id).unwrap();
            } else {
                assert_eq!(entries.len(), 1);
                let files = fs::read_dir(folder.sessions()).unwrap().count();
                assert_eq!(files, 2, "{point:?}: the other session and its backup");
            }
        },
    );
    assert!(count >= 8, "only {count} interruptions");
}

#[test]
fn an_interrupted_start_of_a_session_is_found_or_leaves_nothing() {
    if let Some(folder) = child() {
        let mut store = Store::open(&folder);
        store.create(&begin("R U F").1).unwrap();
        return;
    }
    let count = each_crash(
        "an_interrupted_start_of_a_session_is_found_or_leaves_nothing",
        |folder| drop(Store::open(folder)),
        |folder, point| {
            let store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready, "{point:?}");
            assert!(store.entries().iter().all(|entry| entry.state == State::Ready));
            assert!(store.entries().len() <= 1);
        },
    );
    assert!(count >= 6, "only {count} interruptions");
}

/// A session of a named cube with two earlier generations, and another one.
fn prepare_owned(folder: &Path) {
    let mut store = Store::open(folder);
    let cube = Profile {
        id: Id::fresh(),
        name: name("Secret"),
        scheme: scheme(),
        hold: Rot::IDENTITY,
        created_at: 7,
    };
    store.save_profile(cube.clone()).unwrap();
    let (mut lesson, mut session) = solving(&mut store, "R U F", 0);
    session.assign(Some(&cube), 200);
    for _ in 0..3 {
        turn(&mut lesson, &mut session, Unit::Group);
        store.write(&session).unwrap();
    }
    solving(&mut store, "L", 1);
}

#[test]
fn an_interrupted_farewell_to_a_profile_is_finished_by_the_next_start() {
    if let Some(folder) = child() {
        let mut store = Store::open(&folder);
        store.delete_profile(store.profiles()[0].id).unwrap();
        return;
    }
    let count = each_crash(
        "an_interrupted_farewell_to_a_profile_is_finished_by_the_next_start",
        prepare_owned,
        |folder, point| {
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready, "{point:?}");
            let gone = store.profiles().is_empty();
            let named = folder.mentions("Secret");
            assert_eq!(named.is_empty(), gone, "{point:?}: {named:?}");
            assert_eq!(store.entries().len(), 2);
            for entry in store.entries() {
                assert_eq!(entry.state, State::Ready);
                let session = store.load(entry.summary.id).unwrap();
                assert!(!session.journal().unwrap().entries().is_empty());
            }
        },
    );
    assert!(count >= 12, "only {count} interruptions");
}

#[test]
fn an_interrupted_clearing_happens_completely_or_not_at_all() {
    if let Some(folder) = child() {
        let mut store = Store::open(&folder);
        let session = store.entries().into_iter().find(|e| e.summary.profile.is_some()).unwrap();
        store.clear_history(session.summary.id, 900).unwrap();
        return;
    }
    let count = each_crash(
        "an_interrupted_clearing_happens_completely_or_not_at_all",
        prepare_owned,
        |folder, point| {
            let mut store = Store::open(&folder.0);
            assert_eq!(store.status(), Status::Ready, "{point:?}");
            let entries = store.entries();
            let entry = entries.iter().find(|e| e.summary.profile.is_some()).unwrap();
            assert_eq!(entry.state, State::Ready);
            let session = store.load(entry.summary.id).unwrap();
            let cleared = session.journal().unwrap().entries().is_empty();
            let own = folder.mentions(&session.id().to_string()).into_iter();
            let copies = own.filter(|path| path.starts_with(folder.sessions())).count();
            // An interrupted write can leave one more backup.
            assert!(if cleared { copies == 1 } else { copies >= 3 }, "{point:?}: {copies}");
        },
    );
    assert!(count >= 10, "only {count} interruptions");
}

#[test]
fn a_damaged_file_survives_an_interrupted_recovery() {
    if let Some(folder) = child() {
        return drop(Store::open(&folder));
    }
    let count = each_crash(
        "a_damaged_file_survives_an_interrupted_recovery",
        |folder| {
            prepare_owned(folder);
            for file in fs::read_dir(folder.join("physical/sessions")).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|extension| extension == "json") {
                    fs::write(path, b"{ damaged").unwrap();
                }
            }
            fs::write(folder.join("physical/index.json"), b"{ damaged").unwrap();
        },
        |folder, point| {
            for _ in 0..2 {
                let mut store = Store::open(&folder.0);
                assert_eq!(store.status(), Status::Ready, "{point:?}");
                assert_eq!(store.profiles().len(), 1);
                let entries = store.entries();
                assert_eq!(entries.len(), 2);
                for entry in entries {
                    assert_eq!(entry.state, State::Restored, "{point:?}");
                    store.load(entry.summary.id).unwrap();
                }
            }
            assert_eq!(folder.mentions("{ damaged").len(), 3, "kept for a closer look");
        },
    );
    assert!(count >= 6, "only {count} interruptions");
}
