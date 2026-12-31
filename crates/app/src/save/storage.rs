//! Opening the save: ownership, damaged files and earlier generations.
//! Reading and decoding alone never modify a file.

use super::{Problem, Save, Status, codec};
use crate::storage::{Lock, Slot};
use std::path::Path;

#[cfg(test)]
pub(super) use crate::storage::{FAIL, Point};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct Writer {
    lock: Lock,
    slot: Slot,
}

fn slot(path: &Path) -> Slot {
    Slot::new(path, MAX_BYTES, |bytes| codec::decode(bytes).is_ok())
}

fn restore(slot: &Slot) -> Result<Option<Save>, Problem> {
    let Some(bytes) = slot.newest_backup()? else { return Ok(None) };
    let save = codec::decode(&bytes).map_err(|_| Problem::Recovery)?;
    Ok(Some(Save { status: Status::Restored, ..save }))
}

fn recover(writer: &mut Writer) -> Result<Save, Problem> {
    let restored = restore(&writer.slot)?;
    writer.slot.set_aside(&writer.lock)?;
    Ok(restored.unwrap_or_else(|| Save { status: Status::Recovered, ..Save::default() }))
}

pub(super) fn open(path: &Path) -> Save {
    let owner = Lock::acquire(path);
    let mut slot = slot(path);
    let decoded = match slot.load() {
        Ok(bytes) => bytes.map(codec::decode).transpose(),
        Err(reason) => return Save::read_only(reason),
    };
    let mut writer = match owner {
        Ok(lock) => Writer { lock, slot },
        Err(reason) => {
            let mut reader = match decoded {
                Ok(Some(save)) => save,
                Ok(None) | Err(Problem::Damaged) => {
                    restore(&slot).ok().flatten().unwrap_or_default()
                }
                Err(_) => Save::default(),
            };
            reader.status = Status::ReadOnly(reason);
            return reader;
        }
    };
    let data = match decoded {
        Ok(Some(save)) => Ok(save),
        Ok(None) => restore(&writer.slot).map(Option::unwrap_or_default),
        Err(Problem::Damaged) => recover(&mut writer),
        Err(reason) => Err(reason),
    };
    match data {
        Ok(save) => Save { writer: Some(writer), ..save },
        Err(reason) => Save::read_only(reason),
    }
}

impl Writer {
    pub(super) fn commit(&mut self, bytes: Vec<u8>) -> Result<(), Problem> {
        self.slot.commit(&self.lock, bytes)
    }
}

#[cfg(test)]
#[test]
fn dropping_writer_releases_lock_even_with_a_transient_duplicate() {
    super::tests::with_save_file(|path| {
        let lock = Lock::acquire(path).unwrap();
        // Another thread launching a process can transiently duplicate the
        // open file description while the writer is shutting down.
        let descriptor = lock.file.try_clone().unwrap();
        assert_eq!(Lock::acquire(path).unwrap_err(), Problem::Locked);
        drop(lock);
        let next = Lock::acquire(path).unwrap();
        drop(descriptor);
        assert_eq!(Lock::acquire(path).unwrap_err(), Problem::Locked);
        drop(next);
    });
}
