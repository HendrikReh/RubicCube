//! `.rubiccube` files. Chosen by the learner, so any path and any content.

use super::codec::{decode_exchange, encode_exchange};
use super::store::identify;
use super::*;
use crate::storage::{Staged, read, sibling};
use std::fs;
use std::io;
use std::path::Path;

pub(super) fn export(
    session: &Session,
    target: &Path,
    replace: bool,
    own: Option<(u64, u64)>,
) -> Result<(), Error> {
    let bytes = encode_exchange(session)?;
    let folder = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(|_| Problem::Write)?;
    // One folder can have several paths, even without links.
    if own.is_some() && folder.ancestors().any(|path| identify(path) == own) {
        return Err(Problem::Write.into());
    }
    let staged = |path| {
        Staged::create(path, &bytes, MAX_SESSION_BYTES as u64, &|b| decode_exchange(b).is_ok())
    };
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::AlreadyExists => Error::Exists,
        _ => Problem::Write.into(),
    };
    match fs::symlink_metadata(target) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            staged(target.to_owned()).map_err(failed)?.keep();
            Ok(())
        }
        Ok(meta) if meta.is_file() && replace => {
            let temporary = sibling(target, &format!(".tmp-{:016x}", fastrand::u64(..)));
            staged(temporary).and_then(|file| file.replace(target)).map_err(failed)
        }
        Ok(meta) if meta.is_file() => Err(Error::Exists),
        _ => Err(Problem::Write.into()),
    }
}

pub(super) fn import(path: &Path, now: u64) -> Result<Session, Error> {
    let bytes = read(path, MAX_SESSION_BYTES as u64)?.ok_or(Error::Unknown)?;
    let (scheme, journal) = decode_exchange(&bytes)?;
    let mut session = Session {
        id: Id::fresh(),
        revision: 1,
        trail: vec![fastrand::u64(..)],
        name: None,
        profile: None,
        group: Group::Active,
        created_at: now,
        updated_at: now,
        scheme,
        draft: None,
        journal: Some(journal),
    };
    session.settle();
    Ok(session)
}
