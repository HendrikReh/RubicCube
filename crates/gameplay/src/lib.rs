//! Gameplay identities and rules without window, clock or storage dependencies.
//!
//! ```
//! use gameplay::{BoardId, ChapterId};
//! assert_eq!(BoardId::parse("six-spots").unwrap().key(), "six-spots");
//! assert_eq!(ChapterId::parse("white-cross"), ChapterId::at(3));
//! assert!(ChapterId::at(10).is_none());
//! ```

use cube::{Pattern, method::Stage, patterns};

/// A persisted score key. Free play, lessons and practice have no board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoardId(&'static str);

impl BoardId {
    pub const RANDOM: Self = Self("random");

    pub fn parse(key: &str) -> Option<Self> {
        if key == Self::RANDOM.key() {
            Some(Self::RANDOM)
        } else {
            patterns::by_id(key).map(|p| Self(p.id))
        }
    }

    pub const fn key(self) -> &'static str {
        self.0
    }
}

/// The chapter key survives display title changes. The index is for today's
/// chapter order and the schema 2 progress prefix only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChapterId(u8);

impl ChapterId {
    const KEYS: [&'static str; 10] = [
        "handle-the-cube",
        "read-the-moves",
        "first-sequence",
        "white-cross",
        "white-corners",
        "middle-edges",
        "yellow-cross",
        "yellow-edges",
        "place-corners",
        "twist-corners",
    ];
    pub const COUNT: usize = Self::KEYS.len();

    pub fn for_stage(stage: Stage) -> Self {
        Self((Self::COUNT - Stage::ALL.len() + stage.number() - 1) as u8)
    }
    pub fn at(index: usize) -> Option<Self> {
        (index < Self::COUNT).then_some(Self(index as u8))
    }
    pub fn parse(key: &str) -> Option<Self> {
        Self::KEYS.iter().position(|&s| s == key).and_then(Self::at)
    }
    pub const fn index(self) -> usize {
        self.0 as usize
    }
    pub const fn key(self) -> &'static str {
        Self::KEYS[self.index()]
    }
}

/// The source of a new position, shared by setup jobs and the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    Free,
    Random,
    Pattern(&'static Pattern),
    Practice { stage: Stage, only: bool },
}

impl Setup {
    pub fn board(self) -> Option<BoardId> {
        match self {
            Self::Random => Some(BoardId::RANDOM),
            Self::Pattern(p) => BoardId::parse(p.id),
            Self::Free | Self::Practice { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SessionId(u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Revision(u64);

/// Work belongs to one session and one version of its position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PositionId {
    session: SessionId,
    revision: Revision,
}

impl PositionId {
    pub fn session(self) -> SessionId {
        self.session
    }
    pub fn revision(self) -> Revision {
        self.revision
    }

    pub fn replace(&mut self) {
        self.session.0 = self.session.0.checked_add(1).expect("session counter exhausted");
        self.revision = Revision::default();
    }
    pub fn advance(&mut self) {
        self.revision.0 = self.revision.0.checked_add(1).expect("revision counter exhausted");
    }
}

mod attempt;
pub use attempt::{Attempt, Reason};

mod session;
pub use session::{Completion, Method, Phase, Rejected, Session};

mod history;
pub use history::{By, History, Started, TurnId};

mod command;
pub use command::{Coaching, Command, Controls, Demo, Event};

mod request;
pub use request::{Request, Requests, Work};

mod playback;
pub use playback::{Direction, Group, Playback};

mod computer;
pub use computer::{ComputerClock, ComputerTimes, PaceClass};

mod scores;
pub use scores::{BEST, ComputerScore, RECENT, Score, Scores};
