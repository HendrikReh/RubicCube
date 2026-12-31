//! Everything happens in disposable folders. No test looks at a real save.

use super::store::{State, Status, Store};
use super::*;
use crate::storage::{CRASH, FAIL, Point, SKIP, sibling};
use cube::parse_sequence;
use gameplay::physical::{Command, Event, Phase, Session as Lesson, Unit};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

mod crash;
mod deletion;
pub mod documents;
mod exchange;
mod recovery;
mod storage;

struct Temporary(PathBuf);

impl Temporary {
    fn new() -> Self {
        // Two processes can draw the same number.
        let name = format!("rubiccube-physical-{}-{}", std::process::id(), fastrand::u64(..));
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn copy(&self) -> Self {
        let copy = Self::new();
        for (path, bytes) in self.contents() {
            let path = copy.0.join(path.strip_prefix(&self.0).unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        copy
    }
    fn sessions(&self) -> PathBuf {
        self.0.join("physical/sessions")
    }
    fn file(&self, id: Id) -> PathBuf {
        self.sessions().join(format!("{id}.json"))
    }
    /// Every file with its content, however deep.
    fn contents(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn visit(folder: &Path, found: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let meta = fs::symlink_metadata(&path).unwrap();
                if meta.is_dir() {
                    visit(&path, found);
                } else if meta.is_file() {
                    found.push((path.clone(), fs::read(&path).unwrap()));
                }
            }
        }
        let mut found = Vec::new();
        visit(&self.0, &mut found);
        found.sort();
        found
    }
    fn mentions(&self, text: &str) -> Vec<PathBuf> {
        let holds = |bytes: &[u8]| bytes.windows(text.len()).any(|part| part == text.as_bytes());
        let found = self.contents().into_iter();
        found
            .filter(|(path, bytes)| holds(bytes) || path.to_string_lossy().contains(text))
            .map(|(path, _)| path)
            .collect()
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Locked in Finder, so that not even its owner can delete it.
struct Immutable(PathBuf);

impl Immutable {
    fn flag(path: &Path, flags: libc::c_uint) {
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: the path is a valid string for the duration of the call.
        assert_eq!(unsafe { libc::chflags(path.as_ptr(), flags) }, 0);
    }
    fn new(path: &Path) -> Self {
        Self::flag(path, libc::UF_IMMUTABLE);
        Self(path.to_owned())
    }
}

impl Drop for Immutable {
    fn drop(&mut self) {
        Self::flag(&self.0, 0);
    }
}

/// Let the next visits of a point pass and then fail once.
fn fail_after(point: Point, skip: u32) {
    SKIP.set(skip);
    FAIL.set(Some(point));
}

/// Whether the failure is still to come.
fn fail_pending() -> bool {
    FAIL.get().is_some()
}

fn fail_never() {
    SKIP.set(0);
    FAIL.set(None);
}

fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

fn cube(notation: &str) -> Cube {
    flat(&Cube::from_sequence(&parse_sequence(notation).unwrap())).unwrap()
}

fn scheme() -> Scheme {
    Scheme::new(["Ivory", "Blue", "Pink", "Lemon", "Green", "Orange"].map(String::from)).unwrap()
}

fn profile(text: &str) -> Profile {
    Profile {
        id: Id::fresh(),
        name: name(text),
        scheme: scheme(),
        hold: acquisition::hold(cube::Face::F, cube::Face::U).unwrap(),
        created_at: 7,
    }
}

fn entered(notation: &str) -> Draft {
    Draft::from_scramble(scheme(), Rot::IDENTITY, notation).unwrap()
}

fn plan(lesson: &mut Lesson) {
    let response = lesson.request().unwrap().run();
    assert!(matches!(lesson.deliver(response), Ok(Event::Planned)));
}

/// The learner compares the entered cube and agrees.
fn begin(notation: &str) -> (Lesson, Session) {
    let mut draft = entered(notation);
    let mut session = Session::new(&draft, 100);
    let candidate = draft.validate().unwrap();
    let confirmed = draft.confirm(candidate).unwrap();
    let mut lesson = Lesson::new(confirmed.cube().clone());
    agree(&mut lesson, &mut session);
    (lesson, session)
}

fn agree(lesson: &mut Lesson, session: &mut Session) {
    match lesson.dispatch(lesson.ticket(), Command::Accept).unwrap() {
        Event::Agreed(checkpoint) => session.record(&checkpoint, 101).unwrap(),
        Event::Resumed => {}
        event => panic!("{event:?}"),
    }
    if lesson.phase() == Phase::Planning {
        plan(lesson);
    }
}

fn turn(lesson: &mut Lesson, session: &mut Session, unit: Unit) {
    lesson.dispatch(lesson.ticket(), Command::Show(unit)).unwrap();
    let Ok(Event::Committed(checkpoint)) = lesson.dispatch(lesson.ticket(), Command::Confirm)
    else {
        panic!()
    };
    session.record(&checkpoint, session.updated_at + 1).unwrap();
}

/// A stored solve after a few confirmed turns.
fn solving(store: &mut Store, notation: &str, turns: usize) -> (Lesson, Session) {
    let (mut lesson, mut session) = begin(notation);
    store.create(&session).unwrap();
    for _ in 0..turns {
        turn(&mut lesson, &mut session, Unit::Turn);
        store.write(&session).unwrap();
    }
    (lesson, session)
}

/// The same with whole steps, where a history can be cleared.
fn solving_steps(store: &mut Store, notation: &str, steps: usize) -> (Lesson, Session) {
    let (mut lesson, mut session) = solving(store, notation, 0);
    while lesson.ticket().cursor().step < steps {
        turn(&mut lesson, &mut session, Unit::Group);
        store.write(&session).unwrap();
    }
    (lesson, session)
}

fn bytes(session: &Session) -> Vec<u8> {
    codec::encode_session(session).unwrap()
}
