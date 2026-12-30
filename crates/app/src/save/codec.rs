//! Save version 4. Older score groups are kept intact and never promoted.
use super::{Board, Problem, Save, Settings, Solver};
use gameplay::{Achievement, ChapterId, Progress, Unit};
use gameplay::{ComputerScore, ComputerTimes, Method, PaceClass, Score, Scores};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

const VERSION: u64 = 4;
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
struct Document<S, T = Tutorial> {
    version: u64,
    settings: Settings,
    tutorial: T,
    scores: S,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prefixes {
    visible_prefix: usize,
    legacy_prefix: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tutorial {
    visible_prefix: usize,
    legacy_prefix: usize,
    records: Vec<Record>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    kind: Kind,
    key: String,
    achievement: Mark,
}

#[derive(Serialize, Deserialize)]
enum Kind {
    Chapter,
    Practice,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Mark {
    Started,
    Task { step: String, assisted: bool },
    Assisted,
    Independent,
}

impl From<Prefixes> for Tutorial {
    fn from(old: Prefixes) -> Self {
        Self {
            visible_prefix: old.visible_prefix,
            legacy_prefix: old.legacy_prefix,
            records: Vec::new(),
        }
    }
}

impl Tutorial {
    fn restore(self) -> Result<Progress, Problem> {
        let mut progress = Progress::default();
        for row in self.records {
            let id = ChapterId::parse(&row.key).ok_or(Problem::Damaged)?;
            let unit = match row.kind {
                Kind::Chapter => Unit::Chapter(id),
                Kind::Practice => Unit::Practice(id.stage().ok_or(Problem::Damaged)?),
            };
            let value = match row.achievement {
                Mark::Started => Achievement::Started,
                Mark::Task { step, assisted } => Achievement::Task {
                    step: gameplay::lessons::StepId::parse(&step).ok_or(Problem::Damaged)?,
                    assisted,
                },
                Mark::Assisted => Achievement::Assisted,
                Mark::Independent => Achievement::Independent,
            };
            if progress.status(unit) != Achievement::Available || !progress.record(unit, value) {
                return Err(Problem::Damaged);
            }
        }
        Ok(progress)
    }

    fn from_save(data: &Save) -> Self {
        let records = Unit::all()
            .filter_map(|unit| {
                let achievement = match data.progress.status(unit) {
                    Achievement::Available => return None,
                    Achievement::Started => Mark::Started,
                    Achievement::Task { step, assisted } => {
                        Mark::Task { step: step.key().into(), assisted }
                    }
                    Achievement::Assisted => Mark::Assisted,
                    Achievement::Independent => Mark::Independent,
                };
                let (kind, id) = match unit {
                    Unit::Chapter(id) => (Kind::Chapter, id),
                    Unit::Practice(stage) => (Kind::Practice, ChapterId::for_stage(stage)),
                };
                Some(Record { kind, key: id.key().into(), achievement })
            })
            .collect();
        Self { visible_prefix: data.earlier_chapters, legacy_prefix: data.legacy_chapters, records }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionTwo {
    #[serde(deserialize_with = "boards")]
    current: Boards,
    #[serde(deserialize_with = "boards")]
    legacy: Boards,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct History {
    #[serde(deserialize_with = "boards")]
    verified: BTreeMap<String, Ranking>,
    #[serde(deserialize_with = "boards")]
    previous: Boards,
    #[serde(deserialize_with = "boards")]
    legacy: Boards,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ranking {
    human: Vec<Row>,
    recent: Vec<Row>,
    computer: Vec<Run>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    elapsed_ns: u64,
    moves: u32,
    at: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    solved: bool,
    result: Row,
    method: Solver,
    speed: Pace,
    search_ns: u64,
    playback_ns: u64,
}

#[derive(Serialize, Deserialize)]
enum Pace {
    Slow,
    Normal,
    Fast,
    Mixed,
}

impl From<Row> for Score {
    fn from(row: Row) -> Self {
        Self { elapsed: Duration::from_nanos(row.elapsed_ns), moves: row.moves, at: row.at }
    }
}

impl From<&Score> for Row {
    fn from(score: &Score) -> Self {
        // Scores enforces the nanosecond range on insertion and restore.
        Self { elapsed_ns: score.elapsed.as_nanos() as u64, moves: score.moves, at: score.at }
    }
}

impl From<&Scores> for Ranking {
    fn from(scores: &Scores) -> Self {
        Self {
            human: scores.human().iter().map(Row::from).collect(),
            recent: scores.recent().iter().map(Row::from).collect(),
            computer: scores
                .computer()
                .iter()
                .map(|run| Run {
                    solved: true,
                    result: Row::from(&run.result),
                    method: match run.method {
                        Method::Shortest => Solver::Shortest,
                        Method::LayerByLayer => Solver::LayerByLayer,
                    },
                    speed: match run.times.speed {
                        PaceClass::Slow => Pace::Slow,
                        PaceClass::Normal => Pace::Normal,
                        PaceClass::Fast => Pace::Fast,
                        PaceClass::Mixed => Pace::Mixed,
                    },
                    search_ns: run.times.search.as_nanos() as u64,
                    playback_ns: run.times.playback.as_nanos() as u64,
                })
                .collect(),
        }
    }
}

impl Ranking {
    fn restore(self) -> Result<Scores, Problem> {
        let mut runs = Vec::with_capacity(self.computer.len());
        for run in self.computer {
            if !run.solved {
                return Err(Problem::Damaged);
            }
            runs.push(ComputerScore {
                result: run.result.into(),
                method: match run.method {
                    Solver::Human => return Err(Problem::Damaged),
                    Solver::Shortest => Method::Shortest,
                    Solver::LayerByLayer => Method::LayerByLayer,
                },
                times: ComputerTimes {
                    speed: match run.speed {
                        Pace::Slow => PaceClass::Slow,
                        Pace::Normal => PaceClass::Normal,
                        Pace::Fast => PaceClass::Fast,
                        Pace::Mixed => PaceClass::Mixed,
                    },
                    search: Duration::from_nanos(run.search_ns),
                    playback: Duration::from_nanos(run.playback_ns),
                },
            });
        }
        Scores::restore(
            self.human.into_iter().map(Score::from).collect(),
            self.recent.into_iter().map(Score::from).collect(),
            runs,
        )
        .map_err(|_| Problem::Damaged)
    }
}

// BTreeMap alone would silently overwrite a duplicate board key.
fn boards<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> Result<BTreeMap<String, T>, D::Error> {
    struct Unique<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of unique starting positions")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut boards = BTreeMap::new();
            while let Some((id, board)) = map.next_entry::<String, T>()? {
                if !known(&id) || boards.insert(id, board).is_some() {
                    return Err(serde::de::Error::custom("unknown or duplicate board"));
                }
            }
            Ok(boards)
        }
    }
    input.deserialize_map(Unique(std::marker::PhantomData))
}

pub(super) fn known(id: &str) -> bool {
    gameplay::BoardId::parse(id).is_some()
}

fn time(seconds: f32) -> bool {
    // Keep times within the range of a u64 count of nanoseconds.
    seconds.is_finite() && seconds > 0.0 && seconds < u64::MAX as f32 / 1e9
}

fn valid_entry(e: &super::Entry) -> bool {
    time(e.seconds) && e.at <= 253_402_300_799 // through the end of 9999 UTC
}

fn valid(boards: &Boards) -> bool {
    boards.iter().all(|(id, board)| {
        known(id)
            && board.recent.len() <= 100
            && board.recent.iter().copied().all(time)
            && [(&board.human, true), (&board.computer, false)].into_iter().all(
                |(entries, human)| {
                    entries.len() <= gameplay::BEST
                        && entries.is_sorted_by(|a, b| a.seconds <= b.seconds)
                        && entries
                            .iter()
                            .all(|e| (e.solver == Solver::Human) == human && valid_entry(e))
                },
            )
    })
}

impl Document<History> {
    fn validate(&self) -> Result<(), Problem> {
        if self.tutorial.visible_prefix > ChapterId::COUNT
            || self.tutorial.legacy_prefix > self.tutorial.visible_prefix
            || !valid(&self.scores.previous)
            || !valid(&self.scores.legacy)
            || !self.scores.verified.keys().all(|id| known(id))
        {
            return Err(Problem::Damaged);
        }
        Ok(())
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<Save, Problem> {
    #[derive(Deserialize)]
    struct Header {
        #[serde(default)]
        version: Option<u64>,
    }
    if bytes.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
        return Err(Problem::Damaged);
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
    let document: Document<History> = match header.version {
        Some(VERSION) => serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?,
        Some(3) => {
            let old: Document<History, Prefixes> =
                serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
            Document {
                version: VERSION,
                settings: old.settings,
                tutorial: old.tutorial.into(),
                scores: old.scores,
            }
        }
        Some(2) => {
            let old: Document<VersionTwo, Prefixes> =
                serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
            Document {
                version: VERSION,
                settings: old.settings,
                tutorial: old.tutorial.into(),
                scores: History {
                    previous: old.scores.current,
                    legacy: old.scores.legacy,
                    ..History::default()
                },
            }
        }
        Some(_) => return Err(Problem::Unsupported),
        None => {
            let old: Legacy = serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
            Document {
                version: VERSION,
                settings: old.settings,
                tutorial: Prefixes { visible_prefix: old.chapters, legacy_prefix: old.chapters }
                    .into(),
                scores: History { legacy: old.boards, ..History::default() },
            }
        }
    };
    document.validate()?;
    let mut boards = BTreeMap::new();
    for (id, ranking) in document.scores.verified {
        boards.insert(id, ranking.restore()?);
    }
    Ok(Save {
        settings: document.settings,
        earlier_chapters: document.tutorial.visible_prefix,
        legacy_chapters: document.tutorial.legacy_prefix,
        progress: document.tutorial.restore()?,
        boards,
        previous: document.scores.previous,
        legacy: document.scores.legacy,
        ..Save::default()
    })
}

pub(super) fn encode(data: &Save) -> Result<Vec<u8>, Problem> {
    let doc = Document {
        version: VERSION,
        settings: data.settings.clone(),
        tutorial: Tutorial::from_save(data),
        scores: History {
            verified: data.boards.iter().map(|(id, s)| (id.clone(), Ranking::from(s))).collect(),
            previous: data.previous.clone(),
            legacy: data.legacy.clone(),
        },
    };
    doc.validate().map_err(|_| Problem::Write)?;
    serde_json::to_vec(&doc).map_err(|_| Problem::Write)
}
