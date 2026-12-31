//! JSON documents of version 1. Decoding replays a history completely, so
//! nothing that contradicts itself gets past this file.

use super::*;
use acquisition::{Confidence, Evidence, Provenance, Source};
use cube::{Face, Turn, format_sequence, method::Stage, parse_sequence};
use gameplay::ChapterId;
use gameplay::physical::{Confidence as Trust, Cursor, Entry as Operation, Protection};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u64 = 1;
/// More than one unit of any lesson contains, and few enough for a session
/// with [MAX_OPERATIONS] units to stay below [MAX_SESSION_BYTES].
pub(super) const MAX_TURNS: usize = 24;
/// Out of reach by counting, but not so high that counting on could overflow.
const LAST_REVISION: u64 = u64::MAX / 2;
/// More than a store lets anyone create, so copied files still show up.
pub(super) const MAX_LISTED: usize = 1000;
/// Through the end of 9999 UTC.
const LAST_DATE: u64 = 253_402_300_799;

// --- Notation ------------------------------------------------------------------

/// 54 home colours in URFDLB order, each face read from outside.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Stickers(Box<Cube>);

impl From<Stickers> for String {
    fn from(grid: Stickers) -> Self {
        grid.0.facelets().map(Face::letter).iter().collect()
    }
}

impl From<&Cube> for Stickers {
    fn from(cube: &Cube) -> Self {
        Self(Box::new(cube.clone()))
    }
}

impl TryFrom<String> for Stickers {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text.len() != 54 {
            return Err("expected 54 stickers");
        }
        let faces: Option<Vec<_>> = text.chars().map(face).collect();
        let faces = faces.ok_or("unknown sticker")?;
        Cube::from_facelets(&faces).map(|cube| Self(Box::new(cube))).map_err(|_| "impossible cube")
    }
}

fn face(letter: char) -> Option<Face> {
    Face::ALL.into_iter().find(|face| face.letter() == letter)
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "char", into = "char")]
struct Colour(Face);

impl From<Colour> for char {
    fn from(colour: Colour) -> Self {
        colour.0.letter()
    }
}

impl TryFrom<char> for Colour {
    type Error = &'static str;
    fn try_from(letter: char) -> Result<Self, Self::Error> {
        face(letter).map(Self).ok_or("unknown colour")
    }
}

/// The colours facing up and towards the learner.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hold {
    top: Colour,
    front: Colour,
}

impl From<Rot> for Hold {
    fn from(hold: Rot) -> Self {
        let to_home = hold.inverse();
        Self {
            top: Colour(to_home.apply_face(Face::U)),
            front: Colour(to_home.apply_face(Face::F)),
        }
    }
}

impl Hold {
    fn restore(self) -> Result<Rot, Problem> {
        acquisition::hold(self.top.0, self.front.0).map_err(|_| Problem::Damaged)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Turns(Vec<Turn>);

impl From<Turns> for String {
    fn from(turns: Turns) -> Self {
        format_sequence(&turns.0)
    }
}

impl TryFrom<String> for Turns {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let turns = parse_sequence(&text).map_err(|_| "unknown turn")?;
        // One way to write each turn, and never an unreasonable number.
        if turns.is_empty() || turns.len() > MAX_TURNS || format_sequence(&turns) != text {
            return Err("not a confirmed unit");
        }
        Ok(Self(turns))
    }
}

/// Stage keys are shared with the tutorial and do not depend on any order.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Objective(Stage);

impl From<Objective> for String {
    fn from(objective: Objective) -> Self {
        ChapterId::for_stage(objective.0).key().to_owned()
    }
}

impl TryFrom<String> for Objective {
    type Error = &'static str;
    fn try_from(key: String) -> Result<Self, Self::Error> {
        ChapterId::parse(&key).and_then(ChapterId::stage).map(Self).ok_or("unknown stage")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(try_from = "[String; 6]", into = "[String; 6]")]
#[derive(Clone)]
struct Labels(Scheme);

impl From<Labels> for [String; 6] {
    fn from(labels: Labels) -> Self {
        Face::ALL.map(|face| labels.0.label(face).to_owned())
    }
}

impl TryFrom<[String; 6]> for Labels {
    type Error = &'static str;
    fn try_from(names: [String; 6]) -> Result<Self, Self::Error> {
        let scheme = Scheme::new(names.clone()).map_err(|_| "invalid colour names")?;
        if Face::ALL.iter().any(|&f| scheme.label(f) != names[f.index()]) {
            return Err("colour names with spaces around them");
        }
        Ok(Self(scheme))
    }
}

// --- Sessions ------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionDocument {
    version: u64,
    id: Id,
    revision: u64,
    name: Option<Name>,
    profile: Option<Id>,
    group: Group,
    created_at: u64,
    updated_at: u64,
    scheme: Labels,
    draft: Option<Entered>,
    solve: Option<Solve>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entered {
    scheme: Labels,
    hold: Hold,
    source: SourceKind,
    cells: Vec<Sticker>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sticker {
    colour: Option<Colour>,
    source: SourceKind,
    provenance: ProvenanceKind,
    confidence: ConfidenceKind,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(remote = "Source")]
enum SourceDef {
    Manual,
    Scramble,
    Photo,
    Camera,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(remote = "Provenance")]
enum ProvenanceDef {
    Unknown,
    Observed,
    Inferred,
    Confirmed,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(remote = "Confidence")]
enum ConfidenceDef {
    Unknown,
    Doubtful,
    High,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct SourceKind(#[serde(with = "SourceDef")] Source);
#[derive(Clone, Copy, Serialize, Deserialize)]
struct ProvenanceKind(#[serde(with = "ProvenanceDef")] Provenance);
#[derive(Clone, Copy, Serialize, Deserialize)]
struct ConfidenceKind(#[serde(with = "ConfidenceDef")] Confidence);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Solve {
    start: Stickers,
    history: Vec<Step>,
    /// Both repeat what the history says, to notice a damaged file.
    position: Stickers,
    face_turns: usize,
    completed: Vec<Objective>,
    lesson: Place,
    protected: Option<Protected>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Step {
    /// Without a stage if the history was imported.
    Turns {
        turns: Turns,
        stage: Option<Objective>,
        confirmed: Confirmation,
    },
    Corrected {
        position: Stickers,
        confirmed: Confirmation,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Confirmation {
    User,
    Verified,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    from: usize,
    step: usize,
    offset: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Protected {
    start: Stickers,
    step: usize,
    offset: usize,
}

impl From<&Snapshot> for Entered {
    fn from(draft: &Snapshot) -> Self {
        let cells = draft.cells().iter().map(|cell| Sticker {
            colour: cell.colour.map(Colour),
            source: SourceKind(cell.source),
            provenance: ProvenanceKind(cell.provenance),
            confidence: ConfidenceKind(cell.confidence),
        });
        Self {
            scheme: Labels(draft.scheme().clone()),
            hold: draft.hold().into(),
            source: SourceKind(draft.source()),
            cells: cells.collect(),
        }
    }
}

impl Entered {
    fn restore(self) -> Result<Snapshot, Problem> {
        let cells: Vec<_> = self
            .cells
            .into_iter()
            .map(|cell| Evidence {
                colour: cell.colour.map(|colour| colour.0),
                source: cell.source.0,
                provenance: cell.provenance.0,
                confidence: cell.confidence.0,
            })
            .collect();
        let cells = cells.try_into().map_err(|_| Problem::Damaged)?;
        Snapshot::restore(self.scheme.0, self.hold.restore()?, self.source.0, &cells)
            .map_err(|_| Problem::Damaged)
    }
}

fn step(entry: &Operation) -> Result<Step, Error> {
    use gameplay::physical::Operation as Op;
    let confirmed = match entry.confidence {
        Trust::UserConfirmed => Confirmation::User,
        Trust::Verified => Confirmation::Verified,
        // Nothing doubtful can have been confirmed.
        _ => return Err(Error::Invalid),
    };
    Ok(match (&entry.operation, entry.stage) {
        (Op::Turns(turns), stage) => {
            Step::Turns { turns: Turns(turns.clone()), stage: stage.map(Objective), confirmed }
        }
        (Op::Corrected(cube), None) => {
            Step::Corrected { position: cube.as_ref().into(), confirmed }
        }
        _ => return Err(Error::Invalid),
    })
}

impl From<Step> for Operation {
    fn from(step: Step) -> Self {
        use gameplay::physical::Operation as Op;
        let (operation, stage, confirmed) = match step {
            Step::Turns { turns, stage, confirmed } => {
                (Op::Turns(turns.0), stage.map(|stage| stage.0), confirmed)
            }
            Step::Corrected { position, confirmed } => (Op::Corrected(position.0), None, confirmed),
        };
        let confidence = match confirmed {
            Confirmation::User => Trust::UserConfirmed,
            Confirmation::Verified => Trust::Verified,
        };
        Self { operation, stage, confidence }
    }
}

impl Solve {
    fn new(journal: &Journal) -> Result<Self, Error> {
        let lesson = journal.lesson();
        Ok(Self {
            start: journal.start().into(),
            history: journal.entries().iter().map(step).collect::<Result<_, _>>()?,
            position: journal.position().into(),
            face_turns: journal.face_turns(),
            completed: Stage::ALL[..lesson.completed].iter().copied().map(Objective).collect(),
            lesson: Place { from: lesson.from, step: lesson.next.step, offset: lesson.next.offset },
            protected: lesson.protected.as_ref().map(|p| Protected {
                start: (&p.start).into(),
                step: p.cursor.step,
                offset: p.cursor.offset,
            }),
        })
    }

    fn restore(self) -> Result<Journal, Problem> {
        let stages = self.completed.iter().map(|objective| objective.0);
        if self.history.len() > MAX_OPERATIONS
            || self.completed.len() > Stage::ALL.len()
            || !stages.eq(Stage::ALL[..self.completed.len()].iter().copied())
        {
            return Err(Problem::Damaged);
        }
        let lesson = Lesson {
            from: self.lesson.from,
            next: Cursor { step: self.lesson.step, offset: self.lesson.offset },
            completed: self.completed.len(),
            protected: self.protected.map(|p| Protection {
                start: *p.start.0,
                cursor: Cursor { step: p.step, offset: p.offset },
            }),
        };
        let history = self.history.into_iter().map(Operation::from).collect();
        let journal =
            Journal::restore(*self.start.0, history, lesson).map_err(|_| Problem::Damaged)?;
        if journal.position().facelets() != self.position.0.facelets()
            || journal.face_turns() != self.face_turns
        {
            return Err(Problem::Damaged);
        }
        Ok(journal)
    }
}

/// Tell an unknown version apart from damage before looking at the rest.
fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Problem> {
    #[derive(Deserialize)]
    struct Header {
        version: u64,
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)?;
    if header.version != VERSION {
        return Err(Problem::Unsupported);
    }
    serde_json::from_slice(bytes).map_err(|_| Problem::Damaged)
}

fn consistent(session: &Session) -> bool {
    let entered = |draft: &Snapshot| draft.scheme() == &session.scheme;
    (session.journal.is_some() || session.draft.as_ref().is_some_and(entered))
        && (session.group == Group::Archived
            || (session.group == Group::Completed) == session.solved())
        && (1..=LAST_REVISION).contains(&session.revision)
        && session.created_at <= LAST_DATE
        && session.updated_at <= LAST_DATE
}

/// `id` comes from the file name. A copy under another name is not trusted.
pub(super) fn decode_session(bytes: &[u8], id: Id) -> Result<Session, Problem> {
    let doc: SessionDocument = parse(bytes)?;
    let session = Session {
        id: doc.id,
        revision: doc.revision,
        trail: vec![fastrand::u64(..)],
        name: doc.name,
        profile: doc.profile,
        group: doc.group,
        created_at: doc.created_at,
        updated_at: doc.updated_at,
        scheme: doc.scheme.0,
        draft: doc.draft.map(Entered::restore).transpose()?,
        journal: doc.solve.map(Solve::restore).transpose()?,
    };
    if session.id != id || !consistent(&session) {
        return Err(Problem::Damaged);
    }
    Ok(session)
}

pub(super) fn encode_session(session: &Session) -> Result<Vec<u8>, Error> {
    if !consistent(session) {
        return Err(Error::Invalid);
    }
    let bytes = serde_json::to_vec(&SessionDocument {
        version: VERSION,
        id: session.id,
        revision: session.revision,
        name: session.name.clone(),
        profile: session.profile,
        group: session.group,
        created_at: session.created_at,
        updated_at: session.updated_at,
        scheme: Labels(session.scheme.clone()),
        draft: session.draft.as_ref().map(Entered::from),
        solve: session.journal.as_ref().map(Solve::new).transpose()?,
    })
    .map_err(|_| Error::Invalid)?;
    if bytes.len() > MAX_SESSION_BYTES {
        return Err(Error::Full(Limit::Bytes));
    }
    Ok(bytes)
}

// --- Exchange ------------------------------------------------------------------

/// For another Mac or another person: the cube and what was done to it, but
/// no names, dates, identifiers or progress.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExchangeDocument {
    format: Format,
    version: u64,
    scheme: Labels,
    start: Stickers,
    history: Vec<Move>,
    position: Stickers,
}

#[derive(Serialize, Deserialize)]
enum Format {
    #[serde(rename = "rubiccube")]
    RubicCube,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Move {
    Turns(Turns),
    Corrected(Stickers),
}

pub(super) fn encode_exchange(session: &Session) -> Result<Vec<u8>, Error> {
    use gameplay::physical::Operation as Op;
    let journal = session.journal.as_ref().ok_or(Error::Invalid)?;
    let history = journal.entries().iter().map(|entry| match &entry.operation {
        Op::Turns(turns) => Move::Turns(Turns(turns.clone())),
        Op::Corrected(cube) => Move::Corrected(cube.as_ref().into()),
    });
    let bytes = serde_json::to_vec(&ExchangeDocument {
        format: Format::RubicCube,
        version: VERSION,
        scheme: Labels(session.scheme.clone()),
        start: journal.start().into(),
        history: history.collect(),
        position: journal.position().into(),
    })
    .map_err(|_| Error::Invalid)?;
    if bytes.len() > MAX_SESSION_BYTES {
        return Err(Error::Full(Limit::Bytes));
    }
    Ok(bytes)
}

/// The scheme and a replayed history. The next lesson starts at its end.
pub(super) fn decode_exchange(bytes: &[u8]) -> Result<(Scheme, Journal), Problem> {
    use gameplay::physical::Operation as Op;
    let doc: ExchangeDocument = parse(bytes)?;
    if doc.history.len() > MAX_OPERATIONS {
        return Err(Problem::Damaged);
    }
    // Someone else's confirmation is no more than a claim here.
    let confidence = Trust::UserConfirmed;
    let history: Vec<_> = doc
        .history
        .into_iter()
        .map(|entry| match entry {
            Move::Turns(turns) => {
                Operation { operation: Op::Turns(turns.0), stage: None, confidence }
            }
            Move::Corrected(grid) => {
                Operation { operation: Op::Corrected(grid.0), stage: None, confidence }
            }
        })
        .collect();
    let completed = if doc.position.0.is_solved() { Stage::ALL.len() } else { 0 };
    let lesson = Lesson { from: history.len(), completed, ..Lesson::default() };
    let journal = Journal::restore(*doc.start.0, history, lesson).map_err(|_| Problem::Damaged)?;
    if journal.position().facelets() != doc.position.0.facelets() {
        return Err(Problem::Damaged);
    }
    Ok((doc.scheme.0, journal))
}

// --- Index ---------------------------------------------------------------------

/// What is worth knowing about a session without opening it.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub id: Id,
    pub name: Option<Name>,
    pub profile: Option<Id>,
    pub group: Group,
    pub created_at: u64,
    pub updated_at: u64,
}

/// The last three name what the learner has deleted. They stay until no copy
/// of it is left, however often the app has to start again for that.
#[derive(Clone, Debug, Default)]
pub(super) struct Index {
    pub profiles: Vec<Profile>,
    pub sessions: Vec<Summary>,
    pub removing: BTreeSet<Id>,
    /// Sessions whose earlier generations have to go as soon as the file has
    /// reached this revision.
    pub clearing: BTreeMap<Id, u64>,
    /// Profiles that an earlier copy of this index can still contain.
    pub forgotten: BTreeSet<Id>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexDocument {
    version: u64,
    profiles: Vec<ProfileRow>,
    sessions: Vec<SessionRow>,
    removing: Vec<Id>,
    clearing: Vec<Clearing>,
    forgotten: Vec<Id>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Clearing {
    id: Id,
    revision: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileRow {
    id: Id,
    name: Name,
    scheme: Labels,
    hold: Hold,
    created_at: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRow {
    id: Id,
    name: Option<Name>,
    profile: Option<Id>,
    group: Group,
    created_at: u64,
    updated_at: u64,
}

pub(super) fn decode_index(bytes: &[u8]) -> Result<Index, Problem> {
    let doc: IndexDocument = parse(bytes)?;
    let count = doc.sessions.len();
    let mut ids: BTreeSet<Id> = doc.sessions.iter().map(|row| row.id).collect();
    let removing: BTreeSet<Id> = doc.removing.iter().copied().collect();
    let clearing: BTreeMap<Id, u64> =
        doc.clearing.iter().map(|row| (row.id, row.revision)).collect();
    let forgotten: BTreeSet<Id> = doc.forgotten.iter().copied().collect();
    let owners: BTreeSet<Id> = doc.profiles.iter().map(|row| row.id).collect();
    let dates = doc.profiles.iter().map(|p| p.created_at);
    let mut dates = dates.chain(doc.sessions.iter().flat_map(|s| [s.created_at, s.updated_at]));
    if ids.len() != count
        || clearing.len() != doc.clearing.len()
        || !clearing.keys().all(|id| ids.contains(id))
        || forgotten.len() != doc.forgotten.len()
        || forgotten.len() > MAX_LISTED
        || !forgotten.is_disjoint(&owners)
        || removing.len() != doc.removing.len()
        || owners.len() != doc.profiles.len()
        || doc.profiles.len() > MAX_PROFILES
        || count + removing.len() > MAX_LISTED
        || removing.iter().any(|&id| !ids.insert(id))
        || dates.any(|at| at > LAST_DATE)
    {
        return Err(Problem::Damaged);
    }
    let profiles = doc.profiles.into_iter().map(|row| {
        Ok(Profile {
            id: row.id,
            name: row.name,
            scheme: row.scheme.0,
            hold: row.hold.restore()?,
            created_at: row.created_at,
        })
    });
    let sessions = doc.sessions.into_iter().map(|row| Summary {
        id: row.id,
        name: row.name,
        profile: row.profile,
        group: row.group,
        created_at: row.created_at,
        updated_at: row.updated_at,
    });
    Ok(Index {
        profiles: profiles.collect::<Result<_, Problem>>()?,
        sessions: sessions.collect(),
        removing,
        clearing,
        forgotten,
    })
}

pub(super) fn encode_index(index: &Index) -> Vec<u8> {
    let profiles = index.profiles.iter().map(|profile| ProfileRow {
        id: profile.id,
        name: profile.name.clone(),
        scheme: Labels(profile.scheme.clone()),
        hold: profile.hold.into(),
        created_at: profile.created_at,
    });
    let sessions = index.sessions.iter().map(|session| SessionRow {
        id: session.id,
        name: session.name.clone(),
        profile: session.profile,
        group: session.group,
        created_at: session.created_at,
        updated_at: session.updated_at,
    });
    serde_json::to_vec(&IndexDocument {
        version: VERSION,
        profiles: profiles.collect(),
        sessions: sessions.collect(),
        removing: index.removing.iter().copied().collect(),
        clearing: index.clearing.iter().map(|(&id, &revision)| Clearing { id, revision }).collect(),
        forgotten: index.forgotten.iter().copied().collect(),
    })
    .expect("plain values always serialise")
}
