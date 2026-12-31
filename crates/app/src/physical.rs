//! Real cubes: their profiles, unfinished sticker drafts and confirmed solves.
//!
//! They live in the `physical` folder beside the save and never touch it.
//! [Session] is one cube being entered or solved, [store::Store] keeps all of them.
//! Demonstrations, pending instructions and undo steps are not part of either.

mod codec;
mod exchange;
pub mod store;

#[cfg(test)]
pub mod tests;

use crate::storage::Problem;
use acquisition::{Draft, Scheme, Snapshot};
use cube::{Cube, Rot};
use gameplay::physical::{Checkpoint, Journal, Lesson, Operation};
use serde::{Deserialize, Serialize};
use store::Usage;

pub const MAX_PROFILES: usize = 32;
pub const MAX_SESSIONS: usize = 100;
/// Sessions being entered or solved at the same time.
pub const MAX_ACTIVE: usize = 8;
pub const MAX_OPERATIONS: usize = 10_000;
pub const MAX_SESSION_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Profiles,
    Sessions,
    Active,
    Operations,
    Bytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Storage(Problem),
    /// Nothing is ever removed to make room.
    Full(Limit),
    /// No such session or profile, or none that can be read.
    Unknown,
    Exists,
    /// The stored session has moved on without this copy. Load it again.
    Stale,
    /// The content contradicts itself.
    Invalid,
    /// The history is needed to finish the step in progress.
    Unfinished,
}

impl From<Problem> for Error {
    fn from(problem: Problem) -> Self {
        Self::Storage(problem)
    }
}

/// Random and meaningless, so that a file name says nothing about its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id(u128);

impl Id {
    pub fn fresh() -> Self {
        Self(fastrand::u128(..))
    }

    /// Exactly the form that is written. Nothing else can become a path.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = |c: u8| c.is_ascii_digit() || (b'a'..=b'f').contains(&c);
        if text.len() != 32 || !text.bytes().all(hex) {
            return None;
        }
        u128::from_str_radix(text, 16).ok().map(Self)
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl From<Id> for String {
    fn from(id: Id) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for Id {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not an identifier")
    }
}

/// What the learner calls a cube or a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

impl Name {
    pub const MAX_BYTES: usize = 64;

    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let fits = !text.is_empty() && text.len() <= Self::MAX_BYTES;
        (fits && !text.contains(char::is_control)).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.0
    }
}

impl TryFrom<String> for Name {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text).filter(|name| name.0 == text).ok_or("not a name")
    }
}

/// A cube the learner owns, with the names of its colours and the usual grip.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: Id,
    pub name: Name,
    pub scheme: Scheme,
    pub hold: Rot,
    pub created_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    /// Being entered or solved.
    Active,
    Completed,
    /// Put aside by the learner, finished or not.
    Archived,
}

/// One cube on its way from the first sticker to solved. Every change gets
/// the next revision and a mark, so neither an older copy nor one that went
/// another way can replace the stored one.
#[derive(Clone, Debug)]
pub struct Session {
    id: Id,
    revision: u64,
    /// The random marks of the latest revisions, the current one last. Only in
    /// memory, where several copies of a session can exist.
    trail: Vec<u64>,
    /// Quick sessions have neither a name nor a profile.
    name: Option<Name>,
    /// Only the identifier, so that deleting a profile changes no session.
    profile: Option<Id>,
    group: Group,
    created_at: u64,
    updated_at: u64,
    /// As agreed. A draft that corrects a solve can have other colour names.
    scheme: Scheme,
    /// Stickers being entered, at the start or to correct a solve.
    draft: Option<Snapshot>,
    journal: Option<Journal>,
}

impl Session {
    /// A quick session for a cube that is still being entered.
    pub fn new(draft: &Draft, now: u64) -> Self {
        Self {
            id: Id::fresh(),
            revision: 1,
            trail: vec![fastrand::u64(..)],
            name: None,
            profile: None,
            group: Group::Active,
            created_at: now,
            updated_at: now,
            scheme: draft.scheme().clone(),
            draft: Some(Snapshot::clone(draft)),
            journal: None,
        }
    }

    pub fn id(&self) -> Id {
        self.id
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn name(&self) -> Option<&Name> {
        self.name.as_ref()
    }
    pub fn profile(&self) -> Option<Id> {
        self.profile
    }
    pub fn group(&self) -> Group {
        self.group
    }
    pub fn scheme(&self) -> &Scheme {
        &self.scheme
    }
    /// Continue editing under a fresh identity, without earlier undo steps.
    pub fn draft(&self) -> Option<Draft> {
        self.draft.clone().map(Draft::from)
    }
    pub fn journal(&self) -> Option<&Journal> {
        self.journal.as_ref()
    }

    fn touch(&mut self, now: u64) {
        self.revision = self.revision.checked_add(1).expect("session revision exhausted");
        self.trail.push(fastrand::u64(..));
        self.updated_at = now;
    }

    fn mark(&self) -> u64 {
        *self.trail.last().expect("every revision has a mark")
    }

    /// Whether this copy went through the revision with that mark.
    fn follows(&self, revision: u64, mark: u64) -> bool {
        let back = self.revision.checked_sub(revision).and_then(|back| usize::try_from(back).ok());
        back.and_then(|back| self.trail.iter().rev().nth(back)) == Some(&mark)
    }

    fn solved(&self) -> bool {
        self.journal.as_ref().is_some_and(Journal::is_complete)
    }

    /// Where a session belongs unless the learner has put it aside.
    fn settle(&mut self) {
        if self.group != Group::Archived {
            self.group = if self.solved() { Group::Completed } else { Group::Active };
        }
    }

    pub fn rename(&mut self, name: Option<Name>, now: u64) {
        self.name = name;
        self.touch(now);
    }

    pub fn assign(&mut self, profile: Option<&Profile>, now: u64) {
        self.profile = profile.map(|profile| profile.id);
        self.touch(now);
    }

    pub fn archive(&mut self, now: u64) {
        self.group = Group::Archived;
        self.touch(now);
    }

    /// For [store::Store::unarchive], which looks for a free place first.
    fn unarchive(&mut self, now: u64) {
        self.group = Group::Active;
        self.settle();
        self.touch(now);
    }

    /// Keep the stickers entered so far. During a solve this is a rescan,
    /// which leaves the confirmed history alone until the learner agrees.
    pub fn enter(&mut self, draft: &Draft, now: u64) {
        if self.journal.is_none() {
            self.scheme = draft.scheme().clone();
        }
        self.draft = Some(Snapshot::clone(draft));
        self.touch(now);
    }

    /// Give up a rescan. A session without a history needs its draft.
    pub fn discard_draft(&mut self, now: u64) -> Result<(), Error> {
        if self.journal.is_none() || self.draft.take().is_none() {
            return Err(Error::Invalid);
        }
        self.touch(now);
        Ok(())
    }

    /// The rescan shows the position agreed on before. That is no change of
    /// the solve, so there is no checkpoint to [record](Self::record).
    pub fn accept_draft(&mut self, now: u64) -> Result<(), Error> {
        let agreed = self.journal.as_ref().ok_or(Error::Invalid)?.position();
        let draft = self.draft.take_if(|draft| shows(draft, agreed)).ok_or(Error::Invalid)?;
        self.scheme = draft.scheme().clone();
        self.touch(now);
        Ok(())
    }

    /// Write down what the learner has just agreed on. Rejects a checkpoint
    /// that does not directly follow the last one, without any change.
    pub fn record(&mut self, checkpoint: &Checkpoint, now: u64) -> Result<(), Error> {
        if let Some(journal) = &mut self.journal {
            if journal.entries().len() >= MAX_OPERATIONS {
                return Err(Error::Full(Limit::Operations));
            }
            journal.record(checkpoint).map_err(|_| Error::Invalid)?;
        } else {
            self.journal = Some(Journal::begin(checkpoint).map_err(|_| Error::Invalid)?);
        }
        // An agreement settles the draft, but only the one it came from had
        // its colour names on display.
        if checkpoint.turns.is_empty()
            && let Some(draft) = self.draft.take()
            && shows(&draft, &checkpoint.cube)
        {
            self.scheme = draft.scheme().clone();
        }
        self.settle();
        self.touch(now);
        Ok(())
    }

    /// Forget how the cube got here and continue from its current position.
    /// Inside a step that position alone would lead back to an earlier stage,
    /// and after a correction the place in the lesson is not known yet. A full
    /// history can go anyway, since the solve could not go on with it.
    fn clear_history(&mut self, now: u64) -> Result<(), Error> {
        let journal = self.journal.as_ref().ok_or(Error::Invalid)?;
        let Lesson { next, protected, .. } = journal.lesson();
        let corrected = journal
            .entries()
            .last()
            .is_some_and(|entry| matches!(entry.operation, Operation::Corrected(_)));
        let inside = next.offset > 0 || protected.is_some() || corrected;
        if inside && !self.solved() && !self.operations().is_full() {
            return Err(Error::Unfinished);
        }
        let lesson = Lesson { completed: journal.lesson().completed, ..Lesson::default() };
        let start = flat(journal.position())?;
        self.journal =
            Some(Journal::restore(start, Vec::new(), lesson).map_err(|_| Error::Invalid)?);
        self.touch(now);
        Ok(())
    }

    pub fn operations(&self) -> Usage {
        let used = self.journal.as_ref().map_or(0, |journal| journal.entries().len());
        Usage { used, limit: MAX_OPERATIONS }
    }
}

fn shows(draft: &Snapshot, cube: &Cube) -> bool {
    draft.validate().is_ok_and(|candidate| *candidate.facelets() == cube.facelets())
}

/// Only what the stickers show. The spin of a plain centre is not known.
fn flat(cube: &Cube) -> Result<Cube, Error> {
    Cube::from_facelets(&cube.facelets()).map_err(|_| Error::Invalid)
}
