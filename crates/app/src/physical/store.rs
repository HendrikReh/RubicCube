//! All sessions of real cubes in one folder with one owner.
//!
//! Each session is its own document and says everything about itself. The
//! index holds the profiles, what to show for a session whose file is damaged
//! and every deletion that is not finished. It is written after the session,
//! and its list of sessions is rebuilt from them if lost. Whether it lacks
//! something is always found by comparing, so a failed write cannot be
//! forgotten.
//!
//! The store never changes a session by itself. A lesson in progress has a
//! copy, which could not be written any more after that.

use super::codec::{
    Index, MAX_LISTED, Summary, decode_index, decode_session, encode_index, encode_session,
};
use super::*;
use crate::storage::{COPIES, Lock, Slot, TEMPORARY};
use gameplay::physical::Entry as Unit;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

const MAX_INDEX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    /// Nothing can be stored until the app starts again.
    ReadOnly(Problem),
    /// Something has not reached the disk or has not been deleted from it.
    /// [Store::retry] tries again.
    Failed,
}

/// Whether one session can be used, independently of all others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    /// The newest file was damaged or gone. This is the one before it.
    Restored,
    /// Left as it is on disk.
    Blocked(Problem),
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub used: usize,
    pub limit: usize,
}

impl Usage {
    pub fn is_full(self) -> bool {
        self.used >= self.limit
    }
    /// Time to suggest an export or a clean-up.
    pub fn is_nearly_full(self) -> bool {
        self.used + 1 >= self.limit || self.used * 10 >= self.limit * 9
    }
}

/// A line in the list of sessions.
#[derive(Clone, Debug)]
pub struct Entry {
    pub summary: Summary,
    pub state: State,
    pub unsaved: bool,
    pub size: Usage,
}

struct Item {
    summary: Summary,
    state: State,
    revision: u64,
    /// Tells this revision from the same number in a copy that went another way.
    mark: u64,
    size: usize,
    /// Present once the session has been opened for writing.
    slot: Option<Slot>,
    /// The newest revision, if it could not be written.
    pending: Option<Vec<u8>>,
}

impl Item {
    fn is_usable(&self) -> bool {
        matches!(self.state, State::Ready | State::Restored)
    }
    fn is_active(&self) -> bool {
        self.summary.group == Group::Active && self.is_usable()
    }
    /// Added, but no file has been written yet.
    fn is_new(&self) -> bool {
        let empty = self.slot.as_ref().is_some_and(|slot| slot.content().is_none());
        self.pending.is_some() && self.state == State::Ready && empty
    }
}

/// A folder of our own. A link in its place could lead writes elsewhere.
struct Folder {
    path: PathBuf,
    identity: (u64, u64),
}

impl Folder {
    fn open(path: PathBuf) -> Result<Self, Problem> {
        // Whether it existed before or could not be created shows next.
        let _ = fs::DirBuilder::new().mode(0o700).create(&path);
        let identity = identify(&path).ok_or(Problem::Unreadable)?;
        Ok(Self { path, identity })
    }

    fn check(&self) -> Result<(), Problem> {
        if identify(&self.path) != Some(self.identity) {
            return Err(Problem::Changed);
        }
        Ok(())
    }
}

/// The same for every path of a folder.
pub(super) fn identify(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::symlink_metadata(path).ok()?;
    meta.is_dir().then(|| (meta.dev(), meta.ino()))
}

pub struct Store {
    folders: Option<[Folder; 2]>,
    lock: Option<Lock>,
    read_only: Option<Problem>,
    index: Slot,
    listing: State,
    /// What the index on the disk says.
    written: Index,
    profiles: Vec<Profile>,
    items: BTreeMap<Id, Item>,
    // Deletions in progress, see [Index].
    removing: BTreeSet<Id>,
    clearing: BTreeMap<Id, u64>,
    forgotten: BTreeSet<Id>,
}

impl Summary {
    fn of(session: &Session) -> Self {
        Self {
            id: session.id,
            name: session.name.clone(),
            profile: session.profile(),
            group: session.group,
            created_at: session.created_at,
            updated_at: session.updated_at,
        }
    }

    /// The index does not follow every turn.
    fn is_listed_as(&self, other: &Self) -> bool {
        (&self.name, self.profile, self.group) == (&other.name, other.profile, other.group)
    }
}

/// The session that a file belongs to and what follows its name.
fn parse_file(name: &str) -> Option<(Id, &str)> {
    let (id, rest) = name.split_once(".json")?;
    if !rest.is_empty() && !COPIES.iter().any(|kind| rest.starts_with(kind)) {
        return None;
    }
    Some((Id::parse(id)?, rest))
}

/// Whether everything in an earlier history is also in this one.
fn continues(all: &Journal, part: &Journal) -> bool {
    let same = |(a, b): (&Unit, &Unit)| match (&a.operation, &b.operation) {
        (Operation::Turns(a), Operation::Turns(b)) => a == b,
        (Operation::Corrected(a), Operation::Corrected(b)) => a.facelets() == b.facelets(),
        _ => false,
    };
    all.start().facelets() == part.start().facelets()
        && all.entries().len() >= part.entries().len()
        && all.entries().iter().zip(part.entries()).all(same)
}

fn session_slot(sessions: &Path, id: Id) -> Slot {
    let path = sessions.join(format!("{id}.json"));
    Slot::new(&path, MAX_SESSION_BYTES as u64, move |bytes| decode_session(bytes, id).is_ok())
}

/// The newest good generation. Only a damaged file that has a good
/// predecessor is moved, and only by the owner of the folder.
fn read_session(slot: &mut Slot, id: Id, lock: Option<&Lock>) -> (State, Option<Session>, usize) {
    let (size, decoded) = match slot.load() {
        Ok(bytes) => (bytes.map_or(0, <[u8]>::len), bytes.map(|bytes| decode_session(bytes, id))),
        Err(problem) => return (State::Blocked(problem), None, 0),
    };
    let without = match decoded {
        Some(Ok(session)) => return (State::Ready, Some(session), size),
        Some(Err(Problem::Damaged)) => State::Blocked(Problem::Damaged),
        Some(Err(problem)) => return (State::Blocked(problem), None, size),
        None => State::Missing,
    };
    let previous = slot.newest_backup().ok().flatten();
    let Some(session) = previous.as_deref().and_then(|b| decode_session(b, id).ok()) else {
        return (without, None, size);
    };
    if without != State::Missing
        && let Some(lock) = lock
        && let Err(problem) = slot.set_aside(lock)
    {
        return (State::Blocked(problem), None, size);
    }
    (State::Restored, Some(session), previous.map_or(0, |bytes| bytes.len()))
}

impl Store {
    /// Read everything below `root`/physical. A store always opens. What it
    /// cannot read or own shows in its [status](Self::status) and entries.
    pub fn open(root: &Path) -> Self {
        let path = root.join("physical");
        let index = Slot::new(&path.join("index.json"), MAX_INDEX_BYTES, |bytes| {
            decode_index(bytes).is_ok()
        });
        let mut store = Self {
            folders: None,
            lock: None,
            read_only: None,
            index,
            listing: State::Missing,
            written: Index::default(),
            profiles: Vec::new(),
            items: BTreeMap::new(),
            removing: BTreeSet::new(),
            clearing: BTreeMap::new(),
            forgotten: BTreeSet::new(),
        };
        let _ = fs::create_dir_all(root);
        let folders = Folder::open(path.clone())
            .and_then(|physical| Ok([physical, Folder::open(path.join("sessions"))?]));
        match folders {
            Ok(folders) => store.folders = Some(folders),
            Err(problem) => {
                store.read_only = Some(problem);
                return store;
            }
        }
        match Lock::acquire(&path.join("index.json")) {
            Ok(lock) => store.lock = Some(lock),
            Err(problem) => store.read_only = Some(problem),
        }
        let index = store.read_index();
        store.read_sessions(index);
        if let Some(lock) = &store.lock {
            // Finish whatever was interrupted. A failure shows in the status.
            let _ = store.index.purge_temporaries(lock);
            let _ = store.catch_up();
        }
        store
    }

    fn give_up(&mut self, problem: Problem) {
        self.lock = None;
        self.read_only.get_or_insert(problem);
    }

    fn read_index(&mut self) -> Index {
        let decoded = match self.index.load() {
            Ok(bytes) => bytes.map(decode_index),
            Err(problem) => {
                self.listing = State::Blocked(problem);
                self.give_up(problem);
                return Index::default();
            }
        };
        let damaged = match decoded {
            Some(Ok(index)) => {
                self.listing = State::Ready;
                self.written = index.clone();
                return index;
            }
            Some(Err(problem)) => {
                self.listing = State::Blocked(problem);
                if problem != Problem::Damaged {
                    self.give_up(problem);
                    return Index::default();
                }
                true
            }
            None => false,
        };
        let previous = self.index.newest_backup().ok().flatten();
        if damaged
            && let Some(lock) = &self.lock
            && let Err(problem) = self.index.set_aside(lock)
        {
            self.give_up(problem);
        }
        let Some(index) = previous.and_then(|bytes| decode_index(&bytes).ok()) else {
            return Index::default();
        };
        self.listing = State::Restored;
        index
    }

    fn sessions_folder(&self) -> Option<&Path> {
        self.folders.as_ref().map(|[_, sessions]| sessions.path.as_path())
    }

    fn read_sessions(&mut self, index: Index) {
        let Index { profiles, sessions, removing, clearing, forgotten } = index;
        self.profiles = profiles;
        self.removing = removing;
        self.clearing = clearing;
        self.forgotten = forgotten;
        let mut known: BTreeMap<Id, Option<Summary>> =
            sessions.into_iter().map(|summary| (summary.id, Some(summary))).collect();
        let Some(folder) = self.sessions_folder().map(Path::to_owned) else { return };
        let Ok(files) = fs::read_dir(&folder) else {
            self.give_up(Problem::Unreadable);
            return;
        };
        for file in files.flatten() {
            let name = file.file_name();
            let Some((id, copy)) = name.to_str().and_then(parse_file) else { continue };
            if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            if copy.starts_with(TEMPORARY) {
                // Never acknowledged, so nobody misses it.
                if self.lock.is_some() {
                    let _ = fs::remove_file(file.path());
                }
            } else if !self.removing.contains(&id) {
                // A session can be down to its earlier generations.
                known.entry(id).or_insert(None);
                if known.len() > MAX_LISTED {
                    // Not our doing. Better none than an arbitrary selection.
                    self.give_up(Problem::Unreadable);
                    return;
                }
            }
        }
        for (id, listed) in known {
            let mut slot = session_slot(&folder, id);
            let (state, session, size) = read_session(&mut slot, id, self.lock.as_ref());
            let revision = session.as_ref().map_or(0, |session| session.revision);
            let summary = match (session, listed) {
                (Some(session), _) => Summary::of(&session),
                (None, Some(summary)) => summary,
                (None, None) => Summary {
                    id,
                    name: None,
                    profile: None,
                    group: Group::Archived,
                    created_at: 0,
                    updated_at: 0,
                },
            };
            if state == State::Missing {
                // Without a file there is nothing left to delete either.
                self.clearing.remove(&id);
            }
            let mark = fastrand::u64(..);
            let item = Item { summary, state, revision, mark, size, slot: None, pending: None };
            self.items.insert(id, item);
        }
    }

    pub fn status(&self) -> Status {
        if let Some(problem) = self.read_only {
            Status::ReadOnly(problem)
        } else if self.unsaved() || self.is_behind() || self.has_deletions() {
            Status::Failed
        } else {
            Status::Ready
        }
    }

    /// Whether quitting now would lose something. The next start brings the
    /// index up to date and finishes deletions by itself.
    pub fn unsaved(&self) -> bool {
        self.items.values().any(|item| item.pending.is_some())
    }

    /// What this start found as the list of profiles. Unless it was Ready or
    /// Restored, they are gone, and their sessions have become independent.
    pub fn listing(&self) -> State {
        self.listing
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    fn known(&self, profile: Option<Id>) -> Option<Id> {
        profile.filter(|id| self.profiles.iter().any(|known| known.id == *id))
    }

    /// What the list says about a session. Its file can still mention a
    /// profile that has been deleted.
    fn row(&self, item: &Item) -> Summary {
        Summary { profile: self.known(item.summary.profile), ..item.summary.clone() }
    }

    /// The most recently used first.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries: Vec<_> = self
            .items
            .values()
            .map(|item| Entry {
                summary: self.row(item),
                state: item.state,
                unsaved: item.pending.is_some(),
                size: Usage { used: item.size, limit: MAX_SESSION_BYTES },
            })
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.summary.updated_at));
        entries
    }

    pub fn usage(&self, limit: Limit) -> Option<Usage> {
        let (used, limit) = match limit {
            Limit::Profiles => (self.profiles.len(), MAX_PROFILES),
            Limit::Sessions => (self.items.len(), MAX_SESSIONS),
            Limit::Active => {
                (self.items.values().filter(|item| item.is_active()).count(), MAX_ACTIVE)
            }
            // These belong to a single session.
            Limit::Operations | Limit::Bytes => return None,
        };
        Some(Usage { used, limit })
    }

    fn check_room(&self, limit: Limit) -> Result<(), Error> {
        match self.usage(limit) {
            Some(usage) if usage.is_full() => Err(Error::Full(limit)),
            _ => Ok(()),
        }
    }

    /// Still the owner of the very folders that were opened.
    fn guard(&mut self) -> Result<(), Error> {
        let check = || {
            let lock = self.lock.as_ref()?;
            let folders = self.folders.as_ref()?;
            Some(lock.check().and_then(|()| folders.iter().try_for_each(Folder::check)))
        };
        match check() {
            Some(Ok(())) => Ok(()),
            Some(Err(problem)) => {
                self.give_up(problem);
                Err(problem.into())
            }
            None => Err(self.read_only.unwrap_or(Problem::Changed).into()),
        }
    }

    // --- Sessions --------------------------------------------------------------

    /// The newest revision, whether or not it has reached the disk. Loading
    /// again accepts a file that another program has changed in the meantime.
    pub fn load(&mut self, id: Id) -> Result<Session, Error> {
        let mut session = self.open_session(id)?;
        session.profile = self.known(session.profile);
        Ok(session)
    }

    fn open_session(&mut self, id: Id) -> Result<Session, Error> {
        let folder = self.sessions_folder().ok_or(Error::Unknown)?.to_owned();
        let waiting = self.items.get(&id).is_some_and(|item| item.pending.is_some());
        if !waiting {
            // Another program can have replaced a folder in the meantime. An
            // owner moves damaged files, and readers would show foreign ones.
            let _ = self.guard();
            self.folders.iter().flatten().try_for_each(Folder::check)?;
        }
        let item = self.items.get_mut(&id).ok_or(Error::Unknown)?;
        if let Some(bytes) = &item.pending {
            let mut session = decode_session(bytes, id)?;
            session.trail = vec![item.mark];
            return Ok(session);
        }
        let mut slot = session_slot(&folder, id);
        let (state, session, size) = read_session(&mut slot, id, self.lock.as_ref());
        let same = item.slot.as_ref().is_none_or(|known| known.agrees_with(&slot));
        // A backup in use stays marked until the next successful write.
        item.state = state;
        item.size = size;
        let Some(mut session) = session else {
            return Err(match state {
                State::Blocked(problem) => problem.into(),
                _ => Error::Unknown,
            });
        };
        if !same || session.revision != item.revision {
            // Copies of anything else cannot go on from here.
            item.mark = fastrand::u64(..);
        }
        session.trail = vec![item.mark];
        item.slot = Some(slot);
        item.summary = Summary::of(&session);
        item.revision = session.revision;
        Ok(session)
    }

    /// Give up changes that could not be written and return to the file. A
    /// session that has none is unknown from then on.
    pub fn revert(&mut self, id: Id) -> Result<Session, Error> {
        let item = self.items.get_mut(&id).ok_or(Error::Unknown)?;
        if item.is_new() {
            self.items.remove(&id);
            return Err(Error::Unknown);
        }
        item.pending = None;
        let session = self.load(id)?;
        let _ = self.catch_up();
        Ok(session)
    }

    /// Add a new or imported session.
    pub fn create(&mut self, session: &Session) -> Result<(), Error> {
        let bytes = encode_session(session)?;
        self.guard()?;
        if self.items.contains_key(&session.id) || self.removing.contains(&session.id) {
            return Err(Error::Exists);
        }
        self.check_room(Limit::Sessions)?;
        if session.group == Group::Active {
            self.check_room(Limit::Active)?;
        }
        let folder = self.sessions_folder().ok_or(Error::Unknown)?;
        let mut slot = session_slot(folder, session.id);
        if slot.load()?.is_some() {
            return Err(Error::Exists);
        }
        let item = Item {
            summary: Summary::of(session),
            state: State::Ready,
            revision: session.revision,
            mark: session.mark(),
            size: bytes.len(),
            slot: Some(slot),
            pending: Some(bytes),
        };
        self.items.insert(session.id, item);
        self.flush(session.id)?;
        // The session is safe. Its line in the index can be rebuilt.
        let _ = self.catch_up();
        Ok(())
    }

    /// Store the next revision. If that fails it stays here, and the next
    /// write or [Self::retry] brings the file up to date. No limit on the
    /// number of sessions can refuse a turn that has been made.
    pub fn write(&mut self, session: &Session) -> Result<(), Error> {
        self.store(session)?;
        let _ = self.catch_up();
        Ok(())
    }

    fn store(&mut self, session: &Session) -> Result<(), Error> {
        let bytes = encode_session(session)?;
        let item = self.items.get_mut(&session.id).ok_or(Error::Unknown)?;
        if session.revision <= item.revision || !session.follows(item.revision, item.mark) {
            return Err(Error::Stale);
        }
        item.summary = Summary::of(session);
        item.revision = session.revision;
        item.mark = session.mark();
        item.size = bytes.len();
        item.pending = Some(bytes);
        self.flush(session.id)
    }

    /// Take a session back from the archive if there is a free place for it.
    /// After an error, go on from [Self::load].
    pub fn unarchive(&mut self, id: Id, now: u64) -> Result<Session, Error> {
        let mut session = self.load(id)?;
        if session.group != Group::Archived {
            return Err(Error::Invalid);
        }
        session.unarchive(now);
        if session.group == Group::Active {
            self.check_room(Limit::Active)?;
        }
        self.write(&session)?;
        Ok(session)
    }

    fn flush(&mut self, id: Id) -> Result<(), Error> {
        self.guard()?;
        let folder = self.sessions_folder().ok_or(Error::Unknown)?.to_owned();
        let (Some(item), Some(lock)) = (self.items.get_mut(&id), &self.lock) else {
            return Err(Error::Unknown);
        };
        let Some(bytes) = &item.pending else { return Ok(()) };
        if item.slot.is_none() {
            let mut slot = session_slot(&folder, id);
            slot.load()?;
            item.slot = Some(slot);
        }
        let slot = item.slot.as_mut().expect("opened above");
        match slot.commit(lock, bytes.clone()) {
            Ok(()) => {
                item.pending = None;
                item.state = State::Ready;
                Ok(())
            }
            Err(problem) => Err(self.refused(id, problem)),
        }
    }

    /// Either this one file changed, or we lost the whole folder.
    fn refused(&mut self, id: Id, problem: Problem) -> Error {
        if problem != Problem::Write {
            if let Err(error) = self.guard() {
                return error;
            }
            if let Some(item) = self.items.get_mut(&id) {
                item.state = State::Blocked(problem);
            }
        }
        problem.into()
    }

    /// Whether the index on the disk lacks something. Dates do not count, since
    /// it does not follow every turn. A session without a file is not listed.
    fn is_behind(&self) -> bool {
        let listed = |row: &Summary| {
            let item = self.items.get(&row.id).filter(|item| !item.is_new());
            item.is_some_and(|item| self.row(item).is_listed_as(row))
        };
        self.written.sessions.len() != self.items.values().filter(|item| !item.is_new()).count()
            || !self.written.sessions.iter().all(listed)
            || self.written.profiles != self.profiles
            || self.written.removing != self.removing
            || self.written.clearing != self.clearing
            || self.written.forgotten != self.forgotten
    }

    fn write_index(&mut self) -> Result<(), Error> {
        self.guard()?;
        let index = Index {
            profiles: self.profiles.clone(),
            sessions: self
                .items
                .values()
                .filter(|item| !item.is_new())
                .map(|item| self.row(item))
                .collect(),
            removing: self.removing.clone(),
            clearing: self.clearing.clone(),
            forgotten: self.forgotten.clone(),
        };
        let lock = self.lock.as_ref().ok_or(Problem::Changed)?;
        match self.index.commit(lock, encode_index(&index)) {
            Ok(()) => {
                self.written = index;
                Ok(())
            }
            Err(Problem::Write) => Err(Problem::Write.into()),
            Err(problem) => {
                self.give_up(problem);
                Err(problem.into())
            }
        }
    }

    /// Write everything that is still waiting. Each session has its own turn.
    pub fn retry(&mut self) -> Result<(), Error> {
        let waiting: Vec<_> =
            self.items.iter().filter(|(_, i)| i.pending.is_some()).map(|(&id, _)| id).collect();
        let mut result = Ok(());
        for id in waiting {
            result = result.and(self.flush(id));
        }
        result.and(self.catch_up())
    }

    /// Everything but the sessions themselves.
    fn catch_up(&mut self) -> Result<(), Error> {
        let mut result = Ok(());
        if self.is_behind() {
            result = self.write_index();
        }
        if self.has_deletions() {
            result = result.and(self.finish_deletions());
        }
        result
    }

    // --- Deletions -------------------------------------------------------------
    //
    // The index first says what has to go. If that cannot be written, nothing
    // has happened. After that there is no way back, except for a history: it
    // is only gone once its session has been written. Any later error means
    // that some of it is still there. The status shows it, and the next write,
    // retry or start carries on.

    /// Delete a session with its earlier generations and damaged copies.
    /// Exported files are the learner's own.
    pub fn delete(&mut self, id: Id) -> Result<(), Error> {
        self.guard()?;
        let item = self.items.remove(&id).ok_or(Error::Unknown)?;
        let clearing = self.clearing.remove(&id);
        self.removing.insert(id);
        if let Err(error) = self.write_index() {
            self.removing.remove(&id);
            self.clearing.extend(clearing.map(|revision| (id, revision)));
            self.items.insert(id, item);
            return Err(error);
        }
        self.finish_deletions()
    }

    /// Forget the confirmed turns but keep the cube as it is now. Earlier
    /// generations contain them as well and go at the same time. A lesson in
    /// progress has to resume from the session returned here or, after an
    /// error, from [Self::load]: the history can be gone all the same.
    pub fn clear_history(&mut self, id: Id, now: u64) -> Result<Session, Error> {
        // Whatever is still waiting goes first.
        self.flush(id)?;
        let _ = self.catch_up();
        let mut session = self.load(id)?;
        session.clear_history(now)?;
        encode_session(&session)?;
        let before = self.clearing.clone();
        self.clearing.insert(id, session.revision);
        if let Err(error) = self.write_index() {
            self.clearing = before;
            return Err(error);
        }
        self.store(&session)?;
        self.catch_up()?;
        Ok(session)
    }

    /// Deletions that can go on now. A file that cannot be read keeps what it has.
    fn has_deletions(&self) -> bool {
        let waits = |(id, item): (&Id, &Item)| item.is_usable() && self.clearing.contains_key(id);
        !self.removing.is_empty() || !self.forgotten.is_empty() || self.items.iter().any(waits)
    }

    fn finish_deletions(&mut self) -> Result<(), Error> {
        self.guard()?;
        let folder = self.sessions_folder().ok_or(Error::Unknown)?.to_owned();
        // The learner gave up a cleared session, or its file was damaged.
        let items = &self.items;
        self.clearing.retain(|id, revision| {
            let item = items.get(id);
            item.is_some_and(|i| !i.is_usable() || i.pending.is_some() || i.revision >= *revision)
        });
        if self.is_behind() {
            self.write_index()?;
        }
        let mut result = Ok(());
        for id in self.clearing.keys().copied().collect::<Vec<_>>() {
            match self.clear_copies(id) {
                Ok(true) => _ = self.clearing.remove(&id),
                Ok(false) => {}
                Err(error) => result = result.and(Err(error)),
            }
        }
        let purge = |id: &&Id| session_slot(&folder, **id).purge().is_ok();
        let removed: Vec<Id> = self.removing.iter().filter(purge).copied().collect();
        if removed.len() < self.removing.len() {
            result = result.and(Err(Problem::Write.into()));
        }
        if !self.removing.is_empty() || !self.forgotten.is_empty() {
            // Its own earlier generations have names in them too. They go while
            // the index still says that there is something to do, and only once
            // there is a copy of what it says now.
            let harmless = |bytes: &[u8]| {
                decode_index(bytes).is_ok_and(|old| {
                    !old.sessions.iter().any(|row| self.removing.contains(&row.id))
                        && !old.profiles.iter().any(|row| self.forgotten.contains(&row.id))
                })
            };
            let lock = self.lock.as_ref().ok_or(Problem::Changed)?;
            let copied = self.index.back_up(lock);
            match copied.and_then(|()| self.index.purge_copies(lock, harmless)) {
                Ok(()) => {
                    self.removing.retain(|id| !removed.contains(id));
                    self.forgotten.clear();
                }
                Err(problem) => result = result.and(Err(problem.into())),
            }
        }
        if self.is_behind() {
            result = result.and(self.write_index());
        }
        result
    }

    /// Delete every copy of a session that has more history than its file.
    /// Returns false if the file is not ready for that.
    fn clear_copies(&mut self, id: Id) -> Result<bool, Error> {
        let ready = |item: &&Item| item.is_usable() && item.pending.is_none();
        let Some(item) = self.items.get(&id).filter(ready) else { return Ok(false) };
        if item.slot.is_none() || item.state == State::Restored {
            let session = self.open_session(id)?;
            let item = self.items.get_mut(&id).ok_or(Error::Unknown)?;
            if item.state == State::Restored {
                // What is in use now is one of the copies.
                item.pending = Some(encode_session(&session)?);
                self.flush(id)?;
            }
        }
        let item = self.items.get(&id).ok_or(Error::Unknown)?;
        let slot = item.slot.as_ref().ok_or(Error::Unknown)?;
        let journal = |bytes: &[u8]| decode_session(bytes, id).ok()?.journal;
        let current = slot.content().and_then(journal);
        // Not by revision. Somebody can have put an older file back, and then
        // the copies beside it have higher ones.
        let harmless = |bytes: &[u8]| {
            current.as_ref().zip(journal(bytes)).is_some_and(|(all, part)| continues(all, &part))
        };
        let lock = self.lock.as_ref().ok_or(Problem::Changed)?;
        let purged = slot.purge_copies(lock, harmless);
        purged.map(|()| true).map_err(|problem| self.refused(id, problem))
    }

    // --- Profiles --------------------------------------------------------------

    /// Add a profile or change the one with the same identifier.
    pub fn save_profile(&mut self, profile: Profile) -> Result<(), Error> {
        self.guard()?;
        let place = self.profiles.iter().position(|known| known.id == profile.id);
        if place.is_none() {
            self.check_room(Limit::Profiles)?;
        }
        let before = (self.profiles.clone(), self.forgotten.clone());
        // Saved again before the last copy was gone, it is welcome back.
        self.forgotten.remove(&profile.id);
        match place {
            Some(place) => self.profiles[place] = profile,
            None => self.profiles.push(profile),
        }
        self.write_index().inspect_err(|_| (self.profiles, self.forgotten) = before)
    }

    /// Delete a profile but none of its sessions. They become independent. No
    /// file but the index has the name, so not even a damaged one can keep it.
    pub fn delete_profile(&mut self, id: Id) -> Result<(), Error> {
        self.guard()?;
        let place = self.profiles.iter().position(|p| p.id == id).ok_or(Error::Unknown)?;
        let profile = self.profiles.remove(place);
        self.forgotten.insert(id);
        if let Err(error) = self.write_index() {
            self.forgotten.remove(&id);
            self.profiles.insert(place, profile);
            return Err(error);
        }
        self.finish_deletions()
    }

    // --- Exchange --------------------------------------------------------------

    /// Write a session for use elsewhere. An existing file stays unless the
    /// learner has agreed to replace it, and then until the new one is good.
    pub fn export(&self, session: &Session, target: &Path, replace: bool) -> Result<(), Error> {
        let own = self.folders.as_ref().map(|[folder, _]| folder.identity);
        exchange::export(session, target, replace, own)
    }

    /// Read a file from elsewhere into a session with an identity of its own.
    /// Only [Self::create] adds it.
    pub fn import(path: &Path, now: u64) -> Result<Session, Error> {
        exchange::import(path, now)
    }
}
