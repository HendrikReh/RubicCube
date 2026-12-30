//! The filesystem boundary. Reading and decoding alone never modify a file.

use super::{Problem, Save, Status, codec};
use bevy::prelude::warn;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

fn open_regular(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    let file = options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(io::Error::other("expected a single regular file"));
    }
    Ok(file)
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, Problem> {
    let file = match open_regular(path, OpenOptions::new().read(true)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Problem::Unreadable),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| Problem::Unreadable)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Problem::Unreadable);
    }
    Ok(Some(bytes))
}

/// Keep the lock on a stable sibling. Atomic replacement changes the inode of the save.
#[derive(Debug)]
pub(super) struct Writer {
    path: PathBuf,
    lock: File,
    original: Option<Vec<u8>>,
}

impl Drop for Writer {
    fn drop(&mut self) {
        // An inherited duplicate can outlive our descriptor while another
        // thread launches a process. Release ownership at writer shutdown.
        // Closing the file still provides the fallback on a failed unlock.
        let _ = self.lock.unlock();
    }
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn directory(path: &Path) -> &Path {
    path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

impl Writer {
    fn acquire(path: &Path) -> Result<Self, Problem> {
        fs::create_dir_all(directory(path)).map_err(|_| Problem::Unreadable)?;
        let lock = open_regular(
            &sibling(path, ".lock"),
            OpenOptions::new().read(true).write(true).create(true).mode(0o600),
        )
        .map_err(|_| Problem::Unreadable)?;
        lock.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => Problem::Locked,
            fs::TryLockError::Error(_) => Problem::Unreadable,
        })?;
        Ok(Self { path: path.to_owned(), lock, original: None })
    }

    fn check(&self) -> Result<(), Problem> {
        let current =
            fs::symlink_metadata(sibling(&self.path, ".lock")).map_err(|_| Problem::Changed)?;
        let held = self.lock.metadata().map_err(|_| Problem::Changed)?;
        if !current.is_file()
            || current.nlink() != 1
            || (current.dev(), current.ino()) != (held.dev(), held.ino())
            || read(&self.path)? != self.original
        {
            return Err(Problem::Changed);
        }
        Ok(())
    }
}

/// Number immutable generations so a failed replacement cannot shift either good
/// backup out of reach. Only prune older valid generations after the new primary exists.
fn backups(path: &Path) -> io::Result<Vec<(u64, PathBuf)>> {
    use std::os::unix::ffi::OsStrExt;
    let prefix = sibling(path, ".backup-");
    let prefix =
        prefix.file_name().ok_or_else(|| io::Error::other("missing file name"))?.as_bytes();
    let mut files = Vec::new();
    for entry in fs::read_dir(directory(path))? {
        let entry = entry?;
        let name = entry.file_name();
        if let Some(suffix) = name.as_bytes().strip_prefix(prefix)
            && suffix.len() == 20
            && suffix.iter().all(u8::is_ascii_digit)
            && let Ok(number) = String::from_utf8_lossy(suffix).parse::<u64>()
        {
            files.push((number, entry.path()));
        }
    }
    files.sort_unstable_by_key(|(n, _)| std::cmp::Reverse(*n));
    Ok(files)
}

fn validated(path: &Path) -> Option<Save> {
    codec::decode(&read(path).ok()??).ok()
}

fn restore(path: &Path) -> Result<Option<Save>, Problem> {
    let files = backups(path).map_err(|_| Problem::Recovery)?;
    Ok(files.iter().find_map(|(_, p)| validated(p)).map(|mut save| {
        save.status = Status::Restored;
        save
    }))
}

fn recover(writer: &Writer) -> Result<Save, Problem> {
    let restored = restore(&writer.path)?;
    writer.check()?;
    fault(Point::Recovery).map_err(|_| Problem::Recovery)?;
    let aside = sibling(&writer.path, &format!(".unreadable-{:016x}", fastrand::u64(..)));
    fs::hard_link(&writer.path, aside)
        .and_then(|()| fs::remove_file(&writer.path))
        .map_err(|_| Problem::Recovery)?;
    Ok(restored.unwrap_or_else(|| Save { status: Status::Recovered, ..Save::default() }))
}

pub(super) fn open(path: &Path) -> Save {
    let owner = Writer::acquire(path);
    let bytes = match read(path) {
        Ok(data) => data,
        Err(reason) => return Save::read_only(reason),
    };
    let decoded = bytes.as_deref().map(codec::decode).transpose();
    let mut writer = match owner {
        Ok(writer) => writer,
        Err(reason) => {
            let mut reader = match decoded {
                Ok(Some(save)) => save,
                Ok(None) | Err(Problem::Damaged) => {
                    restore(path).ok().flatten().unwrap_or_default()
                }
                Err(_) => Save::default(),
            };
            reader.status = Status::ReadOnly(reason);
            return reader;
        }
    };
    writer.original = bytes;
    let mut data = match decoded {
        Ok(Some(save)) => save,
        Ok(None) => match restore(path) {
            Ok(save) => save.unwrap_or_default(),
            Err(reason) => return Save::read_only(reason),
        },
        Err(Problem::Damaged) => match recover(&writer) {
            Ok(recovered) => {
                writer.original = None;
                recovered
            }
            Err(reason) => return Save::read_only(reason),
        },
        Err(reason) => return Save::read_only(reason),
    };
    data.writer = Some(writer);
    data
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Point {
    Write,
    Validation,
    Backup,
    Recovery,
    Rename,
}

#[cfg(test)]
thread_local! {
    pub(super) static FAIL: std::cell::Cell<Option<Point>> = const { std::cell::Cell::new(None) };
}

fn fault(_point: Point) -> io::Result<()> {
    #[cfg(test)]
    if FAIL.get() == Some(_point) {
        FAIL.set(None);
        return Err(io::Error::from(io::ErrorKind::StorageFull));
    }
    Ok(())
}

/// Remove uncommitted files on any error. Never truncate an existing path.
struct Staged {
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
    fn create(name: PathBuf, bytes: &[u8]) -> io::Result<Self> {
        let mut file = OpenOptions::new().create_new(true).write(true).mode(0o600).open(&name)?;
        let staged = Self { path: name, keep: false };
        fault(Point::Write)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fault(Point::Validation)?;
        let verified = read(&staged.path).ok().flatten();
        if verified.as_deref() != Some(bytes) || codec::decode(bytes).is_err() {
            return Err(io::Error::other("save verification failed"));
        }
        Ok(staged)
    }
}

impl Writer {
    pub(super) fn commit(&mut self, bytes: Vec<u8>) -> Result<(), Problem> {
        self.check()?;
        if self.original.as_ref() == Some(&bytes) {
            return Ok(());
        }
        let temp = sibling(&self.path, &format!(".tmp-{:016x}", fastrand::u64(..)));
        let mut staged = Staged::create(temp, &bytes).map_err(|_| Problem::Write)?;
        let files = backups(&self.path).map_err(|_| Problem::Write)?;
        let mut backup = None;
        // A crash after writing a backup but before rename can leave the
        // latest backup identical to the primary. Reuse it for this commit.
        if let Some(previous) = &self.original
            && !files
                .first()
                .is_some_and(|(_, path)| read(path).ok().flatten().as_ref() == Some(previous))
        {
            let next = files.first().map_or(0, |(n, _)| *n).checked_add(1).ok_or(Problem::Write)?;
            let name = sibling(&self.path, &format!(".backup-{next:020}"));
            fault(Point::Backup).map_err(|_| Problem::Write)?;
            backup = Some(Staged::create(name, previous).map_err(|_| Problem::Write)?);
        }
        self.check()?;
        fault(Point::Rename)
            .and_then(|()| fs::rename(&staged.path, &self.path))
            .map_err(|_| Problem::Write)?;
        staged.keep = true;
        self.original = Some(bytes);
        let keep = if let Some(mut copy) = backup {
            copy.keep = true;
            1
        } else {
            2
        };
        for (_, old) in files.into_iter().filter(|(_, path)| validated(path).is_some()).skip(keep) {
            if fs::remove_file(old).is_err() {
                warn!("could not prune an old save backup");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn dropping_writer_releases_lock_even_with_a_transient_duplicate() {
    super::tests::with_save_file(|path| {
        let writer = Writer::acquire(path).unwrap();
        // Another thread launching a process can transiently duplicate the
        // open file description while the writer is shutting down.
        let descriptor = writer.lock.try_clone().unwrap();
        assert_eq!(Writer::acquire(path).unwrap_err(), Problem::Locked);
        drop(writer);
        let next = Writer::acquire(path).unwrap();
        drop(descriptor);
        assert_eq!(Writer::acquire(path).unwrap_err(), Problem::Locked);
        drop(next);
    });
}
