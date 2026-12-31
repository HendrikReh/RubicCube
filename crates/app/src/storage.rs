//! Small documents that survive a crash. The save and the sessions of real
//! cubes share this file format independent part: one owner, bounded reads,
//! atomic replacement and two earlier generations.

use bevy::prelude::warn;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Damaged,
    Unsupported,
    Unreadable,
    Recovery,
    Locked,
    Changed,
    Write,
}

fn open_regular(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    let file = options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(io::Error::other("expected a single regular file"));
    }
    Ok(file)
}

/// At most `limit` bytes of a regular file, or `None` if there is no file.
pub fn read(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, Problem> {
    let file = match open_regular(path, OpenOptions::new().read(true)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Problem::Unreadable),
    };
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| Problem::Unreadable)?;
    if bytes.len() as u64 > limit {
        return Err(Problem::Unreadable);
    }
    Ok(Some(bytes))
}

pub fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn directory(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// Keep the lock on a stable sibling. Atomic replacement changes the inode of the document.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
    pub(crate) file: File,
}

impl Drop for Lock {
    fn drop(&mut self) {
        // An inherited duplicate can outlive our descriptor while another
        // thread launches a process. Release ownership at writer shutdown.
        // Closing the file still provides the fallback on a failed unlock.
        let _ = self.file.unlock();
    }
}

impl Lock {
    /// Become the only writer of the document at `path`.
    pub fn acquire(path: &Path) -> Result<Self, Problem> {
        fs::create_dir_all(directory(path)).map_err(|_| Problem::Unreadable)?;
        let path = sibling(path, ".lock");
        let file =
            open_regular(&path, OpenOptions::new().read(true).write(true).create(true).mode(0o600))
                .map_err(|_| Problem::Unreadable)?;
        file.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => Problem::Locked,
            fs::TryLockError::Error(_) => Problem::Unreadable,
        })?;
        Ok(Self { path, file })
    }

    /// Someone may have deleted or replaced the lock file in the meantime.
    pub fn check(&self) -> Result<(), Problem> {
        let current = fs::symlink_metadata(&self.path).map_err(|_| Problem::Changed)?;
        let held = self.file.metadata().map_err(|_| Problem::Changed)?;
        if !current.is_file()
            || current.nlink() != 1
            || (current.dev(), current.ino()) != (held.dev(), held.ino())
        {
            return Err(Problem::Changed);
        }
        Ok(())
    }
}

const BACKUP: &str = ".backup-";
/// Files with this number or a higher one are not ours.
const LAST_BACKUP: u64 = u64::MAX / 2;
const UNREADABLE: &str = ".unreadable-";
pub const TEMPORARY: &str = ".tmp-";
/// Everything that can lie beside a document and have content of it.
pub const COPIES: [&str; 3] = [BACKUP, UNREADABLE, TEMPORARY];

type Valid = Box<dyn Fn(&[u8]) -> bool + Send + Sync>;

/// One document, the bytes it is known to contain and its earlier generations.
pub struct Slot {
    path: PathBuf,
    limit: u64,
    valid: Valid,
    original: Option<Vec<u8>>,
}

impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slot").finish_non_exhaustive()
    }
}

impl Slot {
    pub fn new(
        path: &Path,
        limit: u64,
        valid: impl Fn(&[u8]) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self { path: path.to_owned(), limit, valid: Box::new(valid), original: None }
    }

    pub fn load(&mut self) -> Result<Option<&[u8]>, Problem> {
        self.original = read(&self.path, self.limit)?;
        Ok(self.original.as_deref())
    }

    fn unchanged(&self) -> Result<(), Problem> {
        if read(&self.path, self.limit)? != self.original {
            return Err(Problem::Changed);
        }
        Ok(())
    }

    /// Number immutable generations so a failed replacement cannot shift either good
    /// backup out of reach. Only prune older valid generations after the new primary exists.
    fn backups(&self) -> io::Result<Vec<(u64, PathBuf)>> {
        use std::os::unix::ffi::OsStrExt;
        let prefix = sibling(&self.path, BACKUP);
        let prefix =
            prefix.file_name().ok_or_else(|| io::Error::other("missing file name"))?.as_bytes();
        let mut files = Vec::new();
        for entry in fs::read_dir(directory(&self.path))? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(suffix) = name.as_bytes().strip_prefix(prefix)
                && suffix.len() == 20
                && suffix.iter().all(u8::is_ascii_digit)
                && let Ok(number) = String::from_utf8_lossy(suffix).parse::<u64>()
                && number < LAST_BACKUP
            {
                files.push((number, entry.path()));
            }
        }
        files.sort_unstable_by_key(|(n, _)| std::cmp::Reverse(*n));
        Ok(files)
    }

    fn validated(&self, path: &Path) -> Option<Vec<u8>> {
        read(path, self.limit).ok().flatten().filter(|bytes| (self.valid)(bytes))
    }

    /// The backups that can be read, newest first. A foreign file with a name
    /// like ours does not take the place of a good generation.
    fn generations(&self) -> io::Result<Vec<(u64, PathBuf, Vec<u8>)>> {
        let good = |(number, path): (u64, PathBuf)| {
            let bytes = self.validated(&path)?;
            Some((number, path, bytes))
        };
        Ok(self.backups()?.into_iter().filter_map(good).collect())
    }

    /// The most recent earlier generation that can still be read.
    pub fn newest_backup(&self) -> Result<Option<Vec<u8>>, Problem> {
        let files = self.backups().map_err(|_| Problem::Recovery)?;
        Ok(files.iter().find_map(|(_, path)| self.validated(path)))
    }

    /// The first free name after all others, given those that can be read. The
    /// others count as well: a backup of a later version, for example, must not
    /// become the newest once it can be read again. Only a number that nobody
    /// reaches by counting says nothing, unless we have gone on from it.
    fn next_backup(&self, readable: &[(u64, PathBuf, Vec<u8>)]) -> io::Result<PathBuf> {
        let highest = match self.backups()?.first() {
            Some((number, _)) if *number < LAST_BACKUP / 2 => *number,
            _ => readable.first().map_or(0, |(number, ..)| *number),
        };
        for number in highest + 1..LAST_BACKUP {
            let path = sibling(&self.path, &format!("{BACKUP}{number:020}"));
            match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(path),
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
        Err(io::Error::other("no number left for a backup"))
    }

    /// Make sure that the newest backup says the same as the document, so that
    /// all earlier ones can go.
    pub fn back_up(&self, lock: &Lock) -> Result<(), Problem> {
        lock.check()?;
        self.unchanged()?;
        let Some(bytes) = &self.original else { return Ok(()) };
        let files = self.generations().map_err(|_| Problem::Write)?;
        if files.first().is_some_and(|(.., newest)| newest == bytes) {
            return Ok(());
        }
        let write = || {
            fault(Point::Backup)?;
            Staged::create(self.next_backup(&files)?, bytes, self.limit, &self.valid)
        };
        write().map_err(|_| Problem::Write)?.keep();
        Ok(())
    }

    /// What the document on the disk contains, if there is one.
    pub fn content(&self) -> Option<&[u8]> {
        self.original.as_deref()
    }

    /// Whether both know the same content.
    pub fn agrees_with(&self, other: &Self) -> bool {
        self.original == other.original
    }

    /// Keep a damaged document under a unique name, out of the way of the next
    /// write. A single rename, because a crash between linking and removing
    /// would leave a file with two names, which is never opened again.
    pub fn set_aside(&mut self, lock: &Lock) -> Result<(), Problem> {
        lock.check()?;
        self.unchanged()?;
        fault(Point::Recovery).map_err(|_| Problem::Recovery)?;
        let aside = sibling(&self.path, &format!("{UNREADABLE}{:016x}", fastrand::u64(..)));
        match fs::symlink_metadata(&aside) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(Problem::Recovery),
        }
        fs::rename(&self.path, aside).map_err(|_| Problem::Recovery)?;
        self.original = None;
        let _ = fault(Point::Recovery);
        Ok(())
    }

    pub fn commit(&mut self, lock: &Lock, bytes: Vec<u8>) -> Result<(), Problem> {
        lock.check()?;
        self.unchanged()?;
        if self.original.as_ref() == Some(&bytes) {
            return Ok(());
        }
        let staged = |name, bytes: &[u8]| {
            Staged::create(name, bytes, self.limit, &self.valid).map_err(|_| Problem::Write)
        };
        let mut next =
            staged(sibling(&self.path, &format!("{TEMPORARY}{:016x}", fastrand::u64(..))), &bytes)?;
        let files = self.generations().map_err(|_| Problem::Write)?;
        let mut backup = None;
        // A crash after writing a backup but before rename can leave the
        // latest backup identical to the primary. Reuse it for this commit.
        if let Some(previous) = &self.original
            && files.first().is_none_or(|(.., newest)| newest != previous)
        {
            fault(Point::Backup).map_err(|_| Problem::Write)?;
            let path = self.next_backup(&files).map_err(|_| Problem::Write)?;
            backup = Some(staged(path, previous)?);
        }
        lock.check()?;
        self.unchanged()?;
        fault(Point::Rename)
            .and_then(|()| fs::rename(&next.path, &self.path))
            .map_err(|_| Problem::Write)?;
        next.keep = true;
        self.original = Some(bytes);
        let keep = if let Some(mut copy) = backup {
            copy.keep = true;
            1
        } else {
            2
        };
        let old = files.into_iter().skip(keep);
        // The new document is in place, so nothing here can fail the commit.
        if fault(Point::Prune).is_ok() {
            for (_, path, _) in old {
                if fs::remove_file(path).is_err() {
                    warn!("could not prune an old backup");
                }
            }
        }
        Ok(())
    }

    /// Delete the earlier generations, damaged copies and leftovers of an
    /// interrupted write, for data that is not supposed to come back. Good
    /// generations without that data can stay. Only while the document itself
    /// is good, or the last good copy would go.
    pub fn purge_copies(
        &self,
        lock: &Lock,
        harmless: impl Fn(&[u8]) -> bool,
    ) -> Result<(), Problem> {
        lock.check()?;
        self.unchanged()?;
        if !self.original.as_ref().is_some_and(|bytes| (self.valid)(bytes)) {
            return Err(Problem::Write);
        }
        let files = self.generations().map_err(|_| Problem::Write)?;
        let stays: Vec<_> = files
            .into_iter()
            .filter(|(.., bytes)| harmless(bytes))
            .map(|(_, path, _)| path)
            .collect();
        self.remove_siblings(&COPIES, &stays).map_err(|_| Problem::Write)
    }

    /// Delete what an interrupted write has left. Only the owner may, since
    /// it could belong to a write in progress.
    pub fn purge_temporaries(&self, lock: &Lock) -> Result<(), Problem> {
        lock.check()?;
        self.remove_siblings(&[TEMPORARY], &[]).map_err(|_| Problem::Write)
    }

    /// One that cannot be deleted does not save the others.
    fn remove_siblings(&self, kinds: &[&str], stays: &[PathBuf]) -> io::Result<()> {
        use std::os::unix::ffi::OsStrExt;
        let name = self.path.file_name().ok_or_else(|| io::Error::other("missing file name"))?;
        let mut result = Ok(());
        for entry in fs::read_dir(directory(&self.path))? {
            let entry = entry?;
            let file = entry.file_name();
            if let Some(suffix) = file.as_bytes().strip_prefix(name.as_bytes())
                && kinds.iter().any(|kind| suffix.starts_with(kind.as_bytes()))
                && !stays.contains(&entry.path())
            {
                result = result.and(remove(&entry.path()));
            }
        }
        result
    }

    /// Delete the document and then its copies. After a crash in between,
    /// doing it again removes the rest.
    pub fn purge(&mut self) -> io::Result<()> {
        let result = remove(&self.path);
        if result.is_ok() {
            self.original = None;
        }
        result.and(self.remove_siblings(&COPIES, &[]))
    }
}

/// A folder is never ours, whatever its name.
fn remove(path: &Path) -> io::Result<()> {
    fault(Point::Purge)?;
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir()) {
        return Ok(());
    }
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Point {
    Write,
    Validation,
    Backup,
    Recovery,
    Rename,
    Prune,
    Purge,
}

#[cfg(test)]
thread_local! {
    pub static FAIL: std::cell::Cell<Option<Point>> = const { std::cell::Cell::new(None) };
    /// How often to pass that point before it fails.
    pub static SKIP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Kill the process at a point, after passing it the given number of times.
    pub static CRASH: std::cell::Cell<Option<(Point, u32)>> = const { std::cell::Cell::new(None) };
}

fn fault(_point: Point) -> io::Result<()> {
    #[cfg(test)]
    {
        if let Some((point, left)) = CRASH.get()
            && point == _point
        {
            if left == 0 {
                // An abort would leave a report in the user's Library each time.
                // SAFETY: signals only this process and does not return.
                unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
            }
            CRASH.set(Some((point, left - 1)));
        }
        if FAIL.get() == Some(_point) {
            if SKIP.get() > 0 {
                SKIP.set(SKIP.get() - 1);
                return Ok(());
            }
            FAIL.set(None);
            return Err(io::Error::from(io::ErrorKind::StorageFull));
        }
    }
    Ok(())
}

/// Remove uncommitted files on any error. Never truncate an existing path.
pub struct Staged {
    path: PathBuf,
    keep: bool,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl Staged {
    pub fn create(
        name: PathBuf,
        bytes: &[u8],
        limit: u64,
        valid: &dyn Fn(&[u8]) -> bool,
    ) -> io::Result<Self> {
        let mut file = OpenOptions::new().create_new(true).write(true).mode(0o600).open(&name)?;
        let staged = Self { path: name, keep: false };
        fault(Point::Write)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fault(Point::Validation)?;
        let verified = read(&staged.path, limit).ok().flatten();
        if verified.as_deref() != Some(bytes) || !valid(bytes) {
            return Err(io::Error::other("verification failed"));
        }
        Ok(staged)
    }

    /// Leave the file where it was created.
    pub fn keep(mut self) {
        self.keep = true;
    }

    pub fn replace(mut self, target: &Path) -> io::Result<()> {
        fault(Point::Rename)?;
        fs::rename(&self.path, target)?;
        self.keep = true;
        Ok(())
    }
}
