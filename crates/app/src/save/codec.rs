//! The wire format is independent of writer ownership and transient UI state.
//! Migration is lazy. Opening an old save alone never writes a new one.

use super::{BOARD_SIZE, Board, Problem, RECENT_SIZE, Save, Settings, Solver};
use crate::lessons::CHAPTER_COUNT;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const VERSION: u64 = 2;
type Boards = BTreeMap<String, Board>;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Legacy {
    settings: Settings,
    chapters: usize,
    #[serde(deserialize_with = "boards")]
    boards: Boards,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u64,
    settings: Settings,
    tutorial: Tutorial,
    scores: Scores,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tutorial {
    visible_prefix: usize,
    legacy_prefix: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scores {
    #[serde(deserialize_with = "boards")]
    current: Boards,
    #[serde(deserialize_with = "boards")]
    legacy: Boards,
}

impl From<Legacy> for Document {
    fn from(old: Legacy) -> Self {
        Self {
            version: VERSION,
            settings: old.settings,
            tutorial: Tutorial { visible_prefix: old.chapters, legacy_prefix: old.chapters },
            scores: Scores { current: Boards::new(), legacy: old.boards },
        }
    }
}

// The standard BTreeMap decoder silently replaces an earlier entry with the same key.
fn boards<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Boards, D::Error> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = Boards;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of unique starting positions")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Boards, A::Error> {
            let mut boards = Boards::new();
            while let Some((id, board)) = map.next_entry()? {
                if boards.insert(id, board).is_some() {
                    return Err(serde::de::Error::custom("duplicate board"));
                }
            }
            Ok(boards)
        }
    }
    input.deserialize_map(Unique)
}

pub(super) fn known(id: &str) -> bool {
    id == "random" || cube::patterns::by_id(id).is_some()
}

fn time(seconds: f32) -> bool {
    // Keep times within the range of a u64 count of nanoseconds.
    seconds.is_finite() && seconds > 0.0 && seconds < u64::MAX as f32 / 1e9
}

pub(super) fn valid_entry(e: &super::Entry) -> bool {
    time(e.seconds) && e.at <= 253_402_300_799 // through the end of 9999 UTC
}

fn valid(boards: &Boards) -> bool {
    boards.iter().all(|(id, board)| {
        known(id)
            && board.recent.len() <= RECENT_SIZE
            && board.recent.iter().copied().all(time)
            && [(&board.human, true), (&board.computer, false)].into_iter().all(
                |(entries, human)| {
                    entries.len() <= BOARD_SIZE
                        && entries.is_sorted_by(|a, b| a.seconds <= b.seconds)
                        && entries
                            .iter()
                            .all(|e| (e.solver == Solver::Human) == human && valid_entry(e))
                },
            )
    })
}

impl Document {
    fn validate(&self) -> Result<(), Problem> {
        if self.tutorial.visible_prefix > CHAPTER_COUNT
            || self.tutorial.legacy_prefix > self.tutorial.visible_prefix
            || !valid(&self.scores.current)
            || !valid(&self.scores.legacy)
        {
            return Err(Problem::Damaged);
        }
        Ok(())
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<Save, Problem> {
    // Inspect only the tag. Future versions may have a completely different body.
    #[derive(Deserialize)]
    struct Header {
        #[serde(default)]
        version: Option<u64>,
    }
    if bytes.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
        return Err(Problem::Damaged);
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
    let document: Document = match header.version {
        Some(VERSION) => serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?,
        Some(_) => return Err(Problem::Unsupported),
        None => serde_json::from_slice::<Legacy>(bytes).map_err(|_| Problem::Damaged)?.into(),
    };
    document.validate()?;
    Ok(Save {
        settings: document.settings,
        chapters: document.tutorial.visible_prefix,
        legacy_chapters: document.tutorial.legacy_prefix,
        boards: document.scores.current,
        legacy: document.scores.legacy,
        ..Save::default()
    })
}

pub(super) fn encode(data: &Save) -> Result<Vec<u8>, Problem> {
    let doc = Document {
        version: VERSION,
        settings: data.settings.clone(),
        tutorial: Tutorial { visible_prefix: data.chapters, legacy_prefix: data.legacy_chapters },
        scores: Scores { current: data.boards.clone(), legacy: data.legacy.clone() },
    };
    doc.validate().map_err(|_| Problem::Write)?;
    serde_json::to_vec_pretty(&doc).map_err(|_| Problem::Write)
}
