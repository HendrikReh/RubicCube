//! My Cube: copy the stickers of a real cube, find mistakes, agree on the
//! position and solve it by hand. Nothing here touches the puzzle, its clock or
//! the scores.
//!
//! [Workspace] has everything on display. A [Session] goes from stickers to an
//! agreed position, and [solve::Solve] from there to a solved cube. Whatever is
//! worth keeping goes to the [Shelf] as it happens.

mod colours;
mod field;
mod film;
mod guide;
mod keys;
mod lesson;
mod page;
mod planner;
mod search;
mod shelf;
mod solve;
#[cfg(test)]
mod tests;
mod wording;

pub use crate::physical::Id;
pub use colours::Swatch;
pub use field::Key;
pub use film::Projector;
pub use guide::{UNFOLDED, sticker_index};
pub use keys::{Press, translate};
pub use page::{Block, Cell, Choice, Control, Editor, Move, Net, Page, Turned};
pub use planner::Planner;
pub use search::Search;
pub use shelf::Shelf;

use crate::actions::{Action, Screen, Tab};
use crate::frame::Frame;
use crate::game::{Game, Phase};
use crate::physical::store::{Entry, State, Status};
use crate::physical::{self, Group, MAX_ACTIVE, MAX_PROFILES, MAX_SESSIONS, Name, Profile};
use crate::scene::{Preview, Sticker};
use acquisition::{
    Candidate, Confidence, Conflict, Diagnosis, Draft, Provenance, Scheme, Snapshot, hold,
};
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::{RequestRedraw, WindowFocused};
use cube::{Cube, Face, Rot, parse_sequence};
use field::Field;
use film::Film;
use gameplay::ChapterId;
use gameplay::lessons::StepId;
use gameplay::physical::{Phase as Coaching, Return, Ticket};
use page::Location;
use planner::{Answer, Wish};
use shelf::{Order, Report};
pub use solve::{Mode, Reveal};
use solve::{Solve, View};
use std::time::Duration;

pub struct MyCubePlugin;

impl Plugin for MyCubePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Workspace>()
            .init_resource::<Reading>()
            .init_resource::<Search>()
            .init_resource::<Planner>()
            .init_resource::<Shelf>()
            .init_resource::<Projector>()
            .init_resource::<Preview>()
            .add_message::<RequestRedraw>()
            .add_systems(Startup, shelf::open)
            .add_systems(
                Update,
                (search::run, planner::run, shelf::run).chain().in_set(Frame::Jobs),
            )
            .add_systems(Update, present.in_set(Frame::Presentation));
    }
}

const TURNS_BYTES: usize = 1000;

/// A cube on its way from the first sticker to solved.
pub struct Session {
    /// What is kept of it.
    record: physical::Session,
    /// Not on the disk yet.
    dirty: bool,
    /// The stickers being entered, at first or to correct a solve.
    draft: Draft,
    stage: Stage,
    /// Since the stickers were agreed on.
    solve: Option<Solve>,
    /// The side and the sticker on it that the keyboard paints.
    side: Face,
    cell: usize,
    /// What the pointer paints. `None` erases.
    brush: Option<Face>,
    /// The side to look at while nothing is being edited.
    seen: Option<Face>,
    marked: Marked,
    /// The stickers as they were when asked to check them again.
    doubted: Option<[Option<Face>; 54]>,
}

/// The stickers to look at again, and all cells as they were when these came
/// into question.
#[derive(Default)]
struct Marked {
    indices: Vec<usize>,
    cells: Vec<acquisition::Cell>,
    /// Why, unless a search has looked at the whole cube.
    conflict: Option<Conflict>,
}

/// From stickers to an agreed position. Every edit goes back to `Stickers`.
pub enum Stage {
    Stickers,
    Problem(Conflict),
    Searching(Conflict),
    Suggestion(Candidate),
    Verdict(Verdict),
    Compare(Candidate),
    /// Agreed. The rest is up to [Solve].
    Solve,
}

/// A search that has nothing to suggest.
pub enum Verdict {
    Ambiguous,
    Impossible(Conflict),
    Limit,
}

impl Session {
    fn new(record: physical::Session, draft: Draft) -> Self {
        let front = guide::centre(&draft, Face::F);
        Self {
            record,
            dirty: false,
            draft,
            stage: Stage::Stickers,
            solve: None,
            side: Face::F,
            cell: 0,
            brush: Some(front),
            seen: None,
            marked: Marked::default(),
            doubted: None,
        }
    }

    /// From the disk. Undo steps, marks and films are not there.
    fn restore(record: physical::Session) -> Self {
        let solve = record.journal().map(Solve::resume);
        let entering = record.draft();
        let agreed = entering.is_none();
        let draft = entering.unwrap_or_else(|| {
            let solve = solve.as_ref().expect("a session has stickers or a history");
            Draft::new(record.scheme().clone(), solve.position().orientation())
        });
        let mut session = Self { solve, ..Self::new(record, draft) };
        if agreed {
            session.stage = Stage::Solve;
        } else if let Some(side) = session.next_missing() {
            session.open_side(side);
        }
        session
    }

    pub fn id(&self) -> Id {
        self.record.id()
    }

    fn is_solved(&self) -> bool {
        self.record.group() == Group::Completed
    }

    fn is_active(&self) -> bool {
        self.record.group() == Group::Active
    }

    /// The solve on display, unless stickers are being entered again.
    fn solving(&self) -> Option<&Solve> {
        self.solve.as_ref().filter(|_| matches!(self.stage, Stage::Solve))
    }

    fn solving_mut(&mut self) -> Option<&mut Solve> {
        self.solve.as_mut().filter(|_| matches!(self.stage, Stage::Solve))
    }

    /// There is no room in the history for another turn.
    fn is_full(&self) -> bool {
        self.record.operations().is_full() && !self.is_solved()
    }

    fn grid(&self) -> [Option<Face>; 54] {
        self.draft.cells().map(|cell| cell.colour)
    }

    /// Out of 48, since the centres are known from the start.
    fn entered(&self) -> usize {
        self.grid().iter().flatten().count() - 6
    }

    fn missing(&self, side: Face) -> Option<usize> {
        let start = 9 * side.index();
        self.grid()[start..start + 9].iter().position(Option::is_none)
    }

    /// The same stickers have failed before and were looked at again.
    fn rechecked(&self) -> bool {
        self.doubted == Some(self.grid())
    }

    fn open_side(&mut self, side: Face) {
        self.side = side;
        self.cell = self.missing(side).unwrap_or(0);
    }

    fn open_sticker(&mut self, index: usize) {
        self.side = Face::ALL[index / 9];
        self.cell = index % 9;
    }

    fn cursor(&self) -> usize {
        9 * self.side.index() + self.cell
    }

    /// The next side without all its stickers, going round from this one.
    fn next_missing(&self) -> Option<Face> {
        let here = guide::ROUND.iter().position(|side| *side == self.side).unwrap_or(0);
        (1..=6).map(|i| guide::ROUND[(here + i) % 6]).find(|&side| self.missing(side).is_some())
    }

    /// An identical sticker is not an edit, so that a drag can cross it twice.
    /// Painting one that was doubtful, worked out or in question confirms it.
    fn paint(&mut self, index: usize, colour: Option<Face>) -> bool {
        let Some(old) = self.draft.cells().get(index) else { return false };
        let known = old.confidence != Confidence::Doubtful
            && old.provenance != Provenance::Inferred
            && !self.marks().contains(&index);
        if old.colour == colour && known {
            return false;
        }
        self.draft.paint(index, colour).is_ok()
    }

    fn mark(&mut self, indices: Vec<usize>, conflict: Option<Conflict>) {
        self.marked = Marked { indices, cells: self.draft.cells().to_vec(), conflict };
    }

    /// The stickers to compare with the cube. While editing, only those that
    /// nobody has painted since, not even in the same colour: the learner has
    /// just looked at the others. Undo brings the very same ones back.
    fn marks(&self) -> Vec<usize> {
        let Marked { indices, cells, .. } = &self.marked;
        if !matches!(self.stage, Stage::Stickers) {
            return indices.clone();
        }
        let now = self.draft.cells();
        let same = |&&i: &&usize| now[i] == cells[i] && now[i].colour.is_some();
        let open: Vec<_> = indices.iter().filter(same).copied().collect();
        if open.is_empty() || self.is_resolved() { Vec::new() } else { open }
    }

    /// Whether the marked stickers are possible now. Another conflict can have
    /// taken the place of theirs, but that is no reason to trust them.
    fn is_resolved(&self) -> bool {
        use cube::FaceletError as Fault;
        let Marked { indices, cells, conflict } = &self.marked;
        let now = self.grid();
        match conflict {
            Some(Conflict::Overfilled { colour, .. }) => {
                self.draft.inventory()[colour.index()] <= 9
            }
            Some(
                Conflict::InvalidPiece { .. }
                | Conflict::DuplicatePiece { .. }
                | Conflict::Mechanical(Fault::InvalidPiece { .. } | Fault::DuplicatePiece { .. }),
            ) => {
                // One that has been taken out says nothing yet.
                if indices.iter().any(|&i| now[i].is_none() && cells[i].colour.is_some()) {
                    return false;
                }
                let mut alone = Draft::new(self.draft.scheme().clone(), self.draft.hold());
                for &i in indices {
                    let _ = alone.paint(i, now[i]);
                }
                matches!(alone.validate(), Err(Conflict::Incomplete { .. }))
            }
            _ => self.draft.validate().is_ok(),
        }
    }

    /// Whether a search could find what is wrong. It gets by with a few empty
    /// places, but not with colours that are there too often.
    fn searchable(&self) -> bool {
        const EMPTY: usize = 6;
        let Stage::Problem(conflict) = &self.stage else { return false };
        48 - self.entered() <= EMPTY
            && !matches!(
                conflict,
                Conflict::Overfilled { .. }
                    | Conflict::Doubtful { .. }
                    | Conflict::NoCompletion { .. }
            )
    }

    /// Goes to where something changed, so that Undo is never out of sight.
    fn revise(&mut self, change: impl FnOnce(&mut Draft) -> bool) -> bool {
        let before = self.grid();
        if !change(&mut self.draft) {
            return false;
        }
        self.edit();
        let after = self.grid();
        if let Some(index) = (0..54).find(|&i| before[i] != after[i]) {
            self.open_sticker(index);
        }
        true
    }

    /// Back to the stickers. An agreement or a suggestion ends here, and so do
    /// the marks of a suggestion that was not wanted.
    fn edit(&mut self) {
        if matches!(self.stage, Stage::Suggestion(_)) {
            self.marked = Marked::default();
        }
        self.stage = Stage::Stickers;
    }

    fn check(&mut self) {
        self.marked = Marked::default();
        self.seen = None;
        self.stage = match self.draft.validate() {
            Ok(candidate) => {
                self.doubted = None;
                Stage::Compare(candidate)
            }
            Err(conflict) => {
                self.mark(page::affected(&conflict), Some(conflict.clone()));
                Stage::Problem(conflict)
            }
        };
    }

    fn found(&mut self, result: Diagnosis) {
        let Stage::Searching(conflict) = std::mem::replace(&mut self.stage, Stage::Stickers) else {
            return;
        };
        self.marked = Marked::default();
        self.stage = match result {
            Diagnosis::Unique(candidate) => {
                let now = self.grid();
                let changed = |&i: &usize| now[i] != Some(candidate.facelets()[i]);
                self.mark((0..54).filter(changed).collect(), None);
                Stage::Suggestion(candidate)
            }
            Diagnosis::Ambiguous { indices } => {
                self.mark(indices, None);
                Stage::Verdict(Verdict::Ambiguous)
            }
            Diagnosis::Impossible(conflict) => {
                self.mark(page::affected(&conflict), Some(conflict.clone()));
                Stage::Verdict(Verdict::Impossible(conflict))
            }
            Diagnosis::Limit => Stage::Verdict(Verdict::Limit),
            Diagnosis::Incomplete { .. } | Diagnosis::NeedsReview { .. } | Diagnosis::Cancelled => {
                self.mark(page::affected(&conflict), Some(conflict.clone()));
                Stage::Problem(conflict)
            }
        };
    }
}

/// The colours and the grip of a cube that has no stickers yet.
#[derive(Clone)]
pub struct Setup {
    profile: Option<Id>,
    scheme: Scheme,
    top: Face,
    front: Face,
    /// The centre being recoloured, while the colours are open.
    centre: Option<Face>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            profile: None,
            scheme: Scheme::default(),
            top: Face::U,
            front: Face::F,
            centre: None,
        }
    }
}

/// The colours on top and in front.
fn sides(hold: &Rot) -> (Face, Face) {
    let cube = Cube::solved().reoriented(hold);
    (cube.center_color(Face::U), cube.center_color(Face::F))
}

impl Setup {
    fn of(profile: &Profile) -> Self {
        let (top, front) = sides(&profile.hold);
        Self { profile: Some(profile.id), scheme: profile.scheme.clone(), top, front, centre: None }
    }

    fn grip(&self) -> cube::Rot {
        hold(self.top, self.front).expect("a front beside the top was chosen")
    }

    /// The colours are asked for in the usual hold, whatever the grip is.
    fn shown(&self) -> cube::Rot {
        if self.centre.is_some() { cube::Rot::IDENTITY } else { self.grip() }
    }

    /// Put this colour on the chosen centre. If another centre has it, the two
    /// trade places, so there are always six different ones.
    fn recolour(&mut self, swatch: Swatch) -> bool {
        let Some(centre) = self.centre else { return false };
        let mut labels = Face::ALL.map(|face| self.scheme.label(face).to_owned());
        if let Some(other) = self.scheme.colour(swatch.name()) {
            labels.swap(centre.index(), other.index());
        } else {
            swatch.name().clone_into(&mut labels[centre.index()]);
        }
        let Ok(scheme) = Scheme::new(labels) else { return false };
        let changed = scheme != self.scheme;
        self.scheme = scheme;
        changed
    }
}

impl Place {
    /// The line being typed, on the pages that have one.
    fn field(&mut self) -> Option<&mut Field> {
        match self {
            Place::Scramble { field, .. }
            | Place::Name { field, .. }
            | Place::Moved { field, .. } => Some(field),
            _ => None,
        }
    }
}

pub enum Place {
    Home,
    Grip(Setup),
    Scramble {
        setup: Setup,
        field: Field,
        error: Option<String>,
    },
    /// For a new cube, or for the one with this id.
    Name {
        cube: Option<Id>,
        field: Field,
        error: Option<&'static str>,
    },
    Cube(Id),
    /// All introductions.
    Course,
    Introduction {
        chapter: ChapterId,
        /// The demonstration that the picture shows, and how often it was
        /// asked for.
        demo: StepId,
        runs: u32,
        /// The solve it was opened from.
        back: Option<Id>,
    },
    /// Turns of this cube that nobody asked for.
    Moved {
        cube: Id,
        field: Field,
        error: Option<String>,
    },
}

/// What needs a second answer because it cannot be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Delete(Id),
    /// Start this session over with another grip.
    Restart(Id),
    /// Give up the confirmed turns to make room for more.
    Forget(Id),
}

/// Everything a button or a key can ask of My Cube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent {
    /// Back one step, or away from a question.
    Cancel,
    Focus {
        back: bool,
    },
    /// Return or the space bar. What that presses is only known when its turn
    /// comes, see [Workspace::pressed].
    Press {
        space: bool,
    },
    New,
    Start(Id),
    Resume(Id),
    NameCube,
    Rename(Id),
    Ask(Question),
    Yes,

    Type(Key),
    /// The caller supplies the text, see [Workspace::paste].
    Paste,
    Submit,

    Top(Face),
    Front(Face),
    /// Opens the colours at this centre, or closes them.
    Centre(Option<Face>),
    Recolour(Swatch),
    Enter,
    Scramble,

    Side(Face),
    NextSide,
    PreviousSide,
    /// To the next side with an empty place.
    Onward,
    /// Back to the grip the learner started with, in the picture only.
    Look,
    Move {
        right: i8,
        down: i8,
    },
    /// Paint with the brush, by a click and by dragging on.
    Cell(usize),
    Stroke(usize),
    Brush(Option<Face>),
    /// Paint from the keyboard and go on to the next sticker.
    Write(Face),
    Erase,
    TurnSide {
        clockwise: u8,
    },
    Undo,
    Redo,
    Clear,

    Check,
    Search,
    Accept,
    Confirm,
    /// Back to the stickers, at the first one in question.
    Edit,

    /// The turns on display when the ticket was issued are done.
    Done(Ticket),
    /// The real cube looks like the one on display.
    Same,
    /// It does not, or nobody knows.
    Stuck,
    /// Say which turns were made.
    Moved,
    /// Enter the stickers of a solve again, or go on without that.
    Rescan,
    Discard,

    Mode(Mode),
    Reveal(Reveal),
    /// Show the turns once more.
    Replay,
    /// Through what was done before.
    Earlier,
    Later,
    /// Back to the next thing to do.
    Now,
    Study,
    Play,
    Step {
        forward: bool,
    },
    Short,
    Follow,

    /// The list of introductions, one of them, and its demonstrations.
    Course,
    Introduce(ChapterId),
    Demo(StepId),

    /// Write to the disk again.
    Retry,
}

impl Intent {
    /// Comes many times in a row, so a sound for each would be a nuisance.
    pub fn is_quiet(self) -> bool {
        matches!(
            self,
            Intent::Focus { .. } | Intent::Type(_) | Intent::Move { .. } | Intent::Stroke(_)
        )
    }

    /// Says something about the page it is on, or cannot be taken back.
    pub fn is_answer(self) -> bool {
        matches!(
            self,
            Intent::Yes
                | Intent::Check
                | Intent::Accept
                | Intent::Confirm
                | Intent::Edit
                | Intent::Done(_)
                | Intent::Same
                | Intent::Follow
                | Intent::Now
        )
    }
}

/// How long the page has been there to read. The next one can have a button in
/// the same place, and the second press of a double click is not meant for it.
#[derive(Resource, Default)]
pub struct Reading {
    page: Option<u32>,
    shown: Duration,
    press: Option<Click>,
}

/// Where the mouse button went down last, and on which page.
struct Click {
    at: Vec2,
    page: Option<u32>,
    /// Starts with the frame after the press.
    age: Option<Duration>,
}

impl Reading {
    /// Longer than between the two presses of a double click.
    const PAUSE: Duration = Duration::from_millis(600);

    /// More between two frames is a hitch, during which nobody saw anything
    /// new. [present] keeps the frames coming until the page has been read.
    const FRAME: Duration = Duration::from_millis(100);

    /// How far the pointer moves during a double click.
    const NEAR: f32 = 12.0;

    /// A click that brings the window to the front was not meant for a button.
    pub fn restart(&mut self) {
        self.shown = Duration::ZERO;
    }

    /// At the start of every frame, with the page on display, or `None` if that
    /// is not in My Cube. One that came up during the last frame counts from
    /// here.
    pub fn look(&mut self, page: Option<u32>, delta: Duration) {
        let short = delta.min(Self::FRAME);
        if self.page == page {
            self.shown = self.shown.saturating_add(short);
        } else {
            (self.page, self.shown) = (page, Duration::ZERO);
        }
        if let Some(press) = &mut self.press {
            // Without a new page there may be no frame for minutes.
            let delta = if press.page == page { delta } else { short };
            press.age = Some(press.age.map_or(Duration::ZERO, |age| age.saturating_add(delta)));
        }
    }

    pub fn is_done(&self, page: u32) -> bool {
        self.page == Some(page) && self.shown >= Self::PAUSE
    }

    /// Whether this is the second press of a double click, and the first one
    /// was on another page. Presses elsewhere are meant.
    pub fn repeats(&self, at: Vec2, page: Option<u32>) -> bool {
        self.turned(page) && self.press.as_ref().is_some_and(|p| p.at.distance(at) < Self::NEAR)
    }

    /// After everything has reacted to the button going down. A press that
    /// repeats another is not the start of the next double click.
    pub fn press(&mut self, at: Vec2, page: Option<u32>) {
        if !self.repeats(at, page) {
            self.press = Some(Click { at, page, age: None });
        }
    }

    /// Whether the page is another one than at the last press, just now.
    fn turned(&self, page: Option<u32>) -> bool {
        let recent = |press: &Click| press.age.is_none_or(|age| age < Self::PAUSE);
        self.press.as_ref().is_some_and(|press| press.page != page && recent(press))
    }

    /// Whether time has to go on, although nothing moves.
    fn needs_frames(&self, page: Option<u32>) -> bool {
        self.turned(page) || page.is_some_and(|page| !self.is_done(page))
    }
}

/// Whether an intent did something, for the sound and the messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Ignored,
    Done,
    /// The position is agreed on, or a stage of the solve is finished.
    Agreed,
    Solved,
}

#[derive(Resource)]
pub struct Workspace {
    profiles: Vec<Profile>,
    /// Most recently used last.
    sessions: Vec<Session>,
    place: Place,
    question: Option<Question>,
    /// The control that Return presses, chosen with Tab.
    focus: Option<Action>,
    disk: Disk,
    /// For the [Shelf], in this order.
    orders: Vec<Order>,
    /// Unix time in seconds.
    now: u64,
    /// Counts requests to look somewhere, so that asking twice looks twice.
    glances: u32,
    /// Counts the pages that came up, so that the same one again is another.
    page: u32,
    /// A solve in Play was on the clock when this page came up.
    live: bool,
    /// Something had not reached the disk when this page came up.
    unsaved: bool,
    /// “Try again” was the last thing the learner has pressed.
    retried: bool,
    /// Whether the page had been there for long enough when an intent came.
    read: bool,
}

/// What is known about the cubes on the disk.
#[derive(Default)]
struct Disk {
    /// Nothing can be done before the cubes from last time are here.
    opening: bool,
    /// Without one, cubes stay here until quitting.
    status: Option<Status>,
    /// Quitting now would lose something.
    unsaved: bool,
    /// Cubes could be stored for a while, but not any more.
    lost: bool,
    /// How the list of names was found.
    listing: Option<State>,
    entries: Vec<Entry>,
    /// Deleted here, whatever an older list says.
    gone: Vec<Id>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            sessions: Vec::new(),
            place: Place::Home,
            question: None,
            focus: None,
            disk: Disk::default(),
            orders: Vec::new(),
            now: 0,
            glances: 0,
            page: 0,
            live: false,
            unsaved: false,
            retried: false,
            read: true,
        }
    }
}

impl Workspace {
    /// The page, if it is there to be read and pressed.
    pub fn in_front(&self, screen: &Screen) -> Option<u32> {
        (screen.tab == Tab::MyCube && !screen.about).then(|| self.page())
    }

    pub fn set_read(&mut self, read: bool) {
        self.read = read;
    }

    pub fn set_time(&mut self, now: u64) {
        self.now = now;
    }

    /// A new number for every page that comes up.
    pub fn page(&self) -> u32 {
        self.page
    }

    /// What Return or the space bar presses on the page as it is now.
    pub fn pressed(&self, space: bool) -> Option<Action> {
        let page = Page::new(self);
        let controls = page.all_controls();
        if let Some(chosen) = controls.iter().find(|control| control.focused) {
            return chosen.enabled.then_some(chosen.action);
        }
        if !space {
            return controls.iter().find(|c| c.is_primary()).map(|control| control.action);
        }
        let intent = match (&self.place, self.current()) {
            (Place::Scramble { .. } | Place::Name { .. } | Place::Moved { .. }, _) => {
                Intent::Type(Key::Insert(' '))
            }
            (_, Some(session)) if matches!(session.stage, Stage::Stickers) => {
                Intent::Cell(session.cursor())
            }
            (_, Some(session)) => {
                match session.solving()?.view {
                    View::Study(_) => return Some(Action::MyCube(Intent::Play)),
                    View::Finished(_) => return Some(Action::MyCube(Intent::Now)),
                    _ => {}
                }
                // With both hands on the cube, the largest key will do.
                let done = Intent::Done(session.solving()?.ticket());
                let done = [done, Intent::Reveal(Reveal::Goal)].map(Action::MyCube);
                let primary = controls.iter().find(|control| control.is_primary())?;
                return done.contains(&primary.action).then_some(primary.action);
            }
            _ => return None,
        };
        Some(Action::MyCube(intent))
    }

    pub fn session(&self, id: Id) -> Option<&Session> {
        self.sessions.iter().find(|session| session.id() == id)
    }

    fn session_mut(&mut self, id: Id) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|session| session.id() == id)
    }

    /// The name of its cube, or the one it was given for want of that.
    fn name_of(&self, profile: Option<Id>, own: Option<&Name>) -> String {
        let name = profile.and_then(|id| self.profile(id)).map(|profile| &profile.name).or(own);
        name.map_or_else(|| "Unnamed cube".to_owned(), |name| name.as_str().to_owned())
    }

    fn title(&self, session: &Session) -> String {
        self.name_of(session.record.profile(), session.record.name())
    }

    /// Cubes that are not at hand: solved on an earlier day, or damaged.
    fn shelved(&self) -> impl Iterator<Item = &Entry> {
        self.disk.entries.iter().filter(|entry| {
            let id = entry.summary.id;
            self.session(id).is_none() && !self.disk.gone.contains(&id)
        })
    }

    /// The session on display.
    pub fn current(&self) -> Option<&Session> {
        match self.place {
            Place::Cube(id) => self.session(id),
            _ => None,
        }
    }

    fn current_mut(&mut self) -> Option<&mut Session> {
        let Place::Cube(id) = self.place else { return None };
        self.session_mut(id)
    }

    fn profile(&self, id: Id) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    fn unfinished(&self) -> usize {
        self.sessions.iter().filter(|session| session.is_active()).count()
    }

    fn has_room(&self) -> bool {
        self.unfinished() < MAX_ACTIVE
            && self.sessions.len() + self.shelved().count() < MAX_SESSIONS
    }

    /// One more than any quick cube has, also those that are not at hand.
    fn quick_name(&self) -> Option<Name> {
        const QUICK: &str = "Quick cube ";
        let own = self.sessions.iter().map(|session| session.record.name());
        let shelved = self.shelved().map(|entry| entry.summary.name.as_ref());
        let number = |name: &Name| name.as_str().strip_prefix(QUICK)?.parse::<u32>().ok();
        let last = own.chain(shelved).flatten().filter_map(number).max().unwrap_or(0);
        Name::new(&format!("{QUICK}{}", last.saturating_add(1)))
    }

    /// Keep the picture still unless the learner asked to see something.
    fn glance(&mut self) {
        self.glances = self.glances.wrapping_add(1);
    }

    /// The 54 stickers of the cube on display as letters, for tests.
    #[cfg(any(test, feature = "script"))]
    pub fn stickers(&self) -> Option<String> {
        let session = self.current()?;
        let letter = |face| swatch(session.draft.scheme(), face).letter();
        Some(session.grid().iter().map(|cell| cell.map_or('.', letter)).collect())
    }

    /// What the learner has agreed to on display.
    #[cfg(test)]
    pub fn agreed(&self) -> Option<&Cube> {
        self.current()?.solving()?.coaching().confirmed()
    }

    #[cfg(test)]
    pub fn newest(&self) -> Option<Id> {
        self.sessions.last().map(Session::id)
    }

    fn go(&mut self, place: Place) -> Reply {
        self.place = place;
        Reply::Done
    }

    pub fn paste(&mut self, text: &str) -> Reply {
        let open = self.question.is_none();
        let Some(field) = self.place.field().filter(|_| open) else { return Reply::Ignored };
        field.paste(text);
        Reply::Done
    }

    /// The one entrance for changes. What does not fit the page is ignored, so
    /// a late key or a second click can never act on the next page.
    pub fn apply(&mut self, intent: Intent) -> Reply {
        if self.disk.opening {
            return Reply::Ignored;
        }
        // Its answer may move the page, but not once the learner has gone on.
        self.retried &= matches!(intent, Intent::Retry);
        let place = page::location(self);
        let reply = if self.question.is_some() {
            match intent {
                Intent::Yes => self.answer(),
                Intent::Cancel => {
                    self.question = None;
                    Reply::Done
                }
                Intent::Focus { back } => self.move_focus(back),
                _ => Reply::Ignored,
            }
        } else {
            self.dispatch(intent)
        };
        self.keep();
        self.turn_page(place);
        reply
    }

    /// Whatever has changed goes to the disk.
    fn keep(&mut self) {
        for session in &mut self.sessions {
            if std::mem::take(&mut session.dirty) {
                self.orders.push(Order::Keep(Box::new(session.record.clone())));
            }
        }
    }

    /// After anything that can lead to another page.
    fn turn_page(&mut self, from: Location) {
        if page::location(self) != from {
            self.page = self.page.wrapping_add(1);
            self.focus = None;
        } else if let Some(focus) = self.focus {
            // The button in focus can go while the page stays. What to do next
            // is in its place then.
            let page = Page::new(self);
            let controls = page.all_controls();
            if !controls.iter().any(|control| control.action == focus) {
                self.focus = controls.iter().find(|c| c.is_primary()).map(|c| c.action);
            }
        }
    }

    fn dispatch(&mut self, intent: Intent) -> Reply {
        match intent {
            Intent::Focus { back } => self.move_focus(back),
            Intent::Cancel => self.cancel(),
            Intent::Yes | Intent::Press { .. } => Reply::Ignored,
            Intent::Ask(question) => {
                let known = match question {
                    Question::Delete(id) => {
                        self.session(id).is_some()
                            || self.profile(id).is_some()
                            || self.shelved().any(|entry| entry.summary.id == id)
                    }
                    Question::Restart(id) => self.session(id).is_some_and(|s| s.solve.is_none()),
                    Question::Forget(id) => self.session(id).is_some_and(Session::is_full),
                };
                if !known {
                    return Reply::Ignored;
                }
                self.question = Some(question);
                // Nothing is lost with an empty session.
                let empty = match question {
                    Question::Delete(id) | Question::Restart(id) => {
                        self.session(id).is_some_and(|s| s.entered() == 0 && s.solve.is_none())
                    }
                    Question::Forget(_) => false,
                };
                if empty { self.answer() } else { Reply::Done }
            }

            Intent::New if self.has_room() => self.go(Place::Grip(Setup::default())),
            Intent::Start(id) if self.has_room() => {
                let Some(profile) = self.profile(id) else { return Reply::Ignored };
                self.go(Place::Grip(Setup::of(profile)))
            }
            Intent::Resume(id) => {
                if let Some(at) = self.sessions.iter().position(|s| s.id() == id) {
                    let mut session = self.sessions.remove(at);
                    if let Some(solve) = session.solving_mut()
                        && solve.phase() == Coaching::Paused
                    {
                        // Who knows where the cube has been in the meantime.
                        solve.compare();
                    }
                    self.sessions.push(session);
                } else if self.shelved().any(|entry| entry.summary.id == id) {
                    self.orders.push(Order::Load(id));
                } else {
                    return Reply::Ignored;
                }
                self.go(Place::Cube(id))
            }
            Intent::NameCube if self.profiles.len() < MAX_PROFILES => {
                let field = Field::new("", Name::MAX_BYTES);
                self.go(Place::Name { cube: None, field, error: None })
            }
            Intent::Rename(id) => {
                let Some(profile) = self.profile(id) else { return Reply::Ignored };
                let field = Field::new(profile.name.as_str(), Name::MAX_BYTES);
                self.go(Place::Name { cube: Some(id), field, error: None })
            }

            Intent::Submit => self.submit(),
            Intent::Type(key) => {
                let Some(field) = self.place.field() else { return Reply::Ignored };
                field.press(key);
                self.focus = None;
                Reply::Done
            }

            Intent::Top(_)
            | Intent::Front(_)
            | Intent::Centre(_)
            | Intent::Recolour(_)
            | Intent::Enter
            | Intent::Scramble => self.set_up(intent),

            Intent::New | Intent::Start(_) | Intent::NameCube | Intent::Paste => Reply::Ignored,
            Intent::Moved => {
                let Some(session) = self.current_mut() else { return Reply::Ignored };
                let id = session.id();
                if !session.is_asking() {
                    return Reply::Ignored;
                }
                let field = Field::new("", TURNS_BYTES);
                self.go(Place::Moved { cube: id, field, error: None })
            }
            Intent::Course => self.go(Place::Course),
            Intent::Introduce(chapter) => {
                let back = match &self.place {
                    Place::Introduction { back, .. } => *back,
                    _ => self.current().filter(|s| s.solving().is_some()).map(Session::id),
                };
                if back.is_none() && self.current().is_some() {
                    return Reply::Ignored;
                }
                let demo = lesson::demos(chapter).next().expect("there is one in every chapter").0;
                self.go(Place::Introduction { chapter, demo, runs: 0, back })
            }
            Intent::Demo(id) => {
                let Place::Introduction { chapter, demo, runs, .. } = &mut self.place else {
                    return Reply::Ignored;
                };
                if lesson::demos(*chapter).all(|(known, _)| known != id) {
                    return Reply::Ignored;
                }
                *demo = id;
                *runs += 1;
                Reply::Done
            }
            Intent::Replay if matches!(self.place, Place::Introduction { .. }) => {
                let Place::Introduction { demo, .. } = self.place else { unreachable!() };
                self.dispatch(Intent::Demo(demo))
            }
            Intent::Retry => {
                self.retried = true;
                self.orders.push(Order::Retry);
                Reply::Done
            }
            // Nothing else has to be decided on that page.
            Intent::Now if matches!(self.place, Place::Introduction { back: Some(_), .. }) => {
                self.cancel()
            }
            _ => {
                if matches!(intent, Intent::Move { .. } | Intent::Cell(_) | Intent::Stroke(_)) {
                    // Back to the stickers, so the space bar paints again.
                    self.focus = None;
                }
                if matches!(
                    intent,
                    Intent::Side(_)
                        | Intent::NextSide
                        | Intent::PreviousSide
                        | Intent::Onward
                        | Intent::Look
                ) {
                    self.glance();
                }
                let now = self.now;
                self.current_mut().map_or(Reply::Ignored, |session| session.change(intent, now))
            }
        }
    }

    /// The stickers to search, if someone waits for that, and the sides that may
    /// be turned. Empty places alone are no reason to turn anything.
    fn wanted(&self) -> Option<(Id, &Snapshot, &'static [Face])> {
        self.sessions.iter().find_map(|session| {
            let Stage::Searching(conflict) = &session.stage else { return None };
            let sides: &[Face] =
                if matches!(conflict, Conflict::Incomplete { .. }) { &[] } else { &Face::ALL };
            Some((session.id(), &*session.draft, sides))
        })
    }

    fn found(&mut self, id: Id, result: Diagnosis) {
        let place = page::location(self);
        if let Some(session) = self.session_mut(id) {
            session.found(result);
        }
        self.turn_page(place);
    }

    /// What the page on display is waiting for.
    fn wish(&self) -> Option<(Id, Wish)> {
        let session = self.current()?;
        let solve = session.solving()?;
        let wish = match (solve.request(), solve.wants_short()) {
            (Some(request), _) => Wish::Lesson(Box::new(request)),
            (None, Some(cube)) => Wish::Short(solve.ticket(), Box::new(cube.clone())),
            (None, None) => return None,
        };
        Some((session.id(), wish))
    }

    fn answered(&mut self, id: Id, answer: Answer) {
        let place = page::location(self);
        if let Some(solve) = self.session_mut(id).and_then(Session::solving_mut) {
            match answer {
                Answer::Lesson(response) => _ = solve.deliver(response),
                Answer::Short(found) => solve.found_short(found.ok()),
            }
        }
        self.turn_page(place);
    }

    /// A stroke can be on its way across the grid.
    fn is_painting(&self) -> bool {
        self.current().is_some_and(|session| matches!(session.stage, Stage::Stickers))
    }

    /// Whether anybody asks how far the film has got.
    fn is_studying(&self) -> bool {
        let solve = self.current().and_then(Session::solving);
        solve.is_some_and(|solve| matches!(solve.view, View::Study(_)))
    }

    fn watched(&mut self, at: usize) {
        if let Some(solve) = self.current_mut().and_then(Session::solving_mut) {
            solve.watched(at);
        }
    }

    fn has_orders(&self) -> bool {
        !self.orders.is_empty()
    }

    /// The cubes from last time are on their way.
    fn wait(&mut self) {
        self.disk.opening = true;
    }

    fn receive(&mut self, report: Report) {
        let place = page::location(self);
        let opened = report.opened.is_some();
        if let Some((listing, profiles)) = report.opened {
            self.disk.opening = false;
            self.disk.listing = Some(listing);
            self.profiles = profiles;
        }
        let works = |status| !matches!(status, Status::ReadOnly(_));
        let worked = self.disk.status.is_some_and(works);
        self.disk.lost = !works(report.status) && (self.disk.lost || worked);
        self.disk.status = Some(report.status);
        self.disk.unsaved = report.unsaved;
        self.disk.entries = report.entries;
        for (id, result) in report.loaded {
            let on_display = matches!(self.place, Place::Cube(shown) if shown == id);
            match (result, self.sessions.iter().position(|s| s.id() == id)) {
                (Ok(record), Some(at)) => {
                    // Unless more has happened since it was asked for.
                    if record.revision() > self.sessions[at].record.revision() {
                        self.sessions[at] = Session::restore(record);
                    }
                }
                (Ok(record), None) if opened || on_display => {
                    self.sessions.push(Session::restore(record));
                }
                // Its line in the list says what is wrong.
                (Err(_), None) if on_display => self.place = Place::Home,
                _ => {}
            }
        }
        self.turn_page(place);
    }

    fn cancel(&mut self) -> Reply {
        let read = self.read;
        match &mut self.place {
            Place::Home => Reply::Ignored,
            Place::Grip(setup) if setup.centre.is_some() => {
                setup.centre = None;
                Reply::Done
            }
            Place::Scramble { setup, .. } => {
                let setup = setup.clone();
                self.go(Place::Grip(setup))
            }
            Place::Moved { cube, .. } => {
                let id = *cube;
                self.go(Place::Cube(id))
            }
            Place::Cube(_) => {
                if let Some(session) = self.current_mut()
                    && let Some(solve) = session.solving_mut()
                {
                    let stays = solve.step_back();
                    if !stays {
                        solve.pause();
                    }
                    session.seen = None;
                    if stays {
                        return Reply::Done;
                    }
                } else if let Some(session) = self.current_mut()
                    && !matches!(session.stage, Stage::Stickers)
                {
                    let before = session.doubted;
                    let reply = session.apply(Intent::Edit, 0);
                    if !read {
                        // There is always a way back, but nobody has looked at
                        // the stickers again because of a page that was gone.
                        session.doubted = before;
                    }
                    return reply;
                }
                self.go(Place::Home)
            }
            Place::Introduction { back, .. } => {
                let place = back.map_or(Place::Course, Place::Cube);
                self.go(place)
            }
            Place::Grip(_) | Place::Name { .. } | Place::Course => self.go(Place::Home),
        }
    }

    fn answer(&mut self) -> Reply {
        match self.question.take() {
            Some(Question::Delete(id)) => {
                if self.profile(id).is_some() {
                    // Its stickers are still good. Only the link is gone.
                    self.profiles.retain(|profile| profile.id != id);
                    self.orders.push(Order::DeleteProfile(id));
                } else {
                    self.sessions.retain(|session| session.id() != id);
                    self.disk.gone.push(id);
                    self.orders.push(Order::Delete(id));
                }
                self.go(Place::Home)
            }
            Some(Question::Forget(id)) => {
                self.orders.push(Order::Shorten(id, self.now));
                Reply::Done
            }
            Some(Question::Restart(id)) => {
                let Some(at) = self.sessions.iter().position(|s| s.id() == id) else {
                    return Reply::Ignored;
                };
                let old = self.sessions.remove(at);
                self.disk.gone.push(id);
                self.orders.push(Order::Delete(id));
                let centre = |side| guide::centre(&old.draft, side);
                self.go(Place::Grip(Setup {
                    profile: old.record.profile(),
                    scheme: old.draft.scheme().clone(),
                    top: centre(Face::U),
                    front: centre(Face::F),
                    centre: None,
                }))
            }
            None => Reply::Ignored,
        }
    }

    fn submit(&mut self) -> Reply {
        match &mut self.place {
            Place::Name { cube, field, error } => {
                let (cube, text) = (*cube, field.text());
                let lower = text.trim().to_lowercase();
                let taken = self.profiles.iter().any(|profile| {
                    Some(profile.id) != cube && profile.name.as_str().to_lowercase() == lower
                });
                let name = Name::new(text).filter(|n| !n.as_str().chars().all(field::is_invisible));
                *error = if name.is_none() {
                    Some("Type a name first.")
                } else if taken {
                    Some("Another cube has this name.")
                } else {
                    None
                };
                let Some(name) = name.filter(|_| !taken) else { return Reply::Ignored };
                if let Some(id) = cube {
                    if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == id) {
                        profile.name = name;
                        self.orders.push(Order::SaveProfile(profile.clone()));
                    }
                    return self.go(Place::Home);
                }
                let id = Id::fresh();
                let setup = Setup::default();
                let (hold, scheme) = (setup.grip(), setup.scheme);
                let profile = Profile { id, name, scheme, hold, created_at: self.now };
                self.orders.push(Order::SaveProfile(profile.clone()));
                self.profiles.push(profile);
                if self.has_room() {
                    self.dispatch(Intent::Start(id))
                } else {
                    self.go(Place::Home)
                }
            }
            Place::Scramble { setup, field, error } => {
                let notation = match notation(field.text()) {
                    Ok(notation) => notation,
                    Err(problem) => {
                        *error = Some(problem);
                        return Reply::Ignored;
                    }
                };
                match Draft::from_scramble(setup.scheme.clone(), setup.grip(), &notation) {
                    Ok(draft) => {
                        let setup = setup.clone();
                        self.open(&setup, draft)
                    }
                    Err(problem) => {
                        *error = Some(not_a_turn(&problem.0));
                        Reply::Ignored
                    }
                }
            }
            Place::Moved { cube, field, error } => {
                let id = *cube;
                let turns = notation(field.text()).and_then(|notation| {
                    parse_sequence(&notation).map_err(|problem| not_a_turn(&problem.0))
                });
                match turns {
                    Ok(turns) => {
                        let known = self.sessions.iter_mut().find(|session| session.id() == id);
                        let solve = known.and_then(Session::solving_mut);
                        if solve.is_some_and(|solve| !solve.differs(Return::Moved(turns))) {
                            // Only possible while the corners are being twisted.
                            *error = Some(
                                "That only turns the whole cube. Hold it as before until the \
                                 last corner is done."
                                    .to_owned(),
                            );
                            return Reply::Ignored;
                        }
                        self.go(Place::Cube(id))
                    }
                    Err(problem) => {
                        *error = Some(problem);
                        Reply::Ignored
                    }
                }
            }
            _ => Reply::Ignored,
        }
    }

    fn set_up(&mut self, intent: Intent) -> Reply {
        let Place::Grip(setup) = &mut self.place else { return Reply::Ignored };
        let changed = match intent {
            Intent::Top(face) => {
                let old = std::mem::replace(&mut setup.top, face);
                if hold(setup.top, setup.front).is_err() {
                    // The old top is beside the new one or opposite, too.
                    setup.front = Face::ALL
                        .into_iter()
                        .cycle()
                        .skip(old.index())
                        .find(|&front| hold(face, front).is_ok())
                        .expect("every side has four neighbours");
                }
                old != face
            }
            Intent::Front(face) if hold(setup.top, face).is_ok() => {
                std::mem::replace(&mut setup.front, face) != face
            }
            Intent::Centre(centre) => std::mem::replace(&mut setup.centre, centre) != centre,
            Intent::Recolour(swatch) => setup.recolour(swatch),
            Intent::Enter if setup.centre.is_none() => {
                let setup = setup.clone();
                let draft = Draft::new(setup.scheme.clone(), setup.grip());
                return self.open(&setup, draft);
            }
            Intent::Scramble if setup.centre.is_none() => {
                let setup = setup.clone();
                let field = Field::new("", TURNS_BYTES);
                return self.go(Place::Scramble { setup, field, error: None });
            }
            _ => false,
        };
        if changed { Reply::Done } else { Reply::Ignored }
    }

    /// Start a session. A named cube remembers the colours and the grip.
    fn open(&mut self, setup: &Setup, draft: Draft) -> Reply {
        if !self.has_room() {
            return Reply::Ignored;
        }
        let mut record = physical::Session::new(&draft, self.now);
        let profile =
            setup.profile.and_then(|id| self.profiles.iter_mut().find(|profile| profile.id == id));
        if let Some(profile) = profile {
            if profile.scheme != setup.scheme || profile.hold != setup.grip() {
                profile.scheme.clone_from(&setup.scheme);
                profile.hold = setup.grip();
                self.orders.push(Order::SaveProfile(profile.clone()));
            }
            record.assign(Some(profile), self.now);
        } else {
            record.rename(self.quick_name(), self.now);
        }
        let id = record.id();
        let mut session = Session::new(record, draft);
        // Nobody would miss a cube without any stickers.
        session.dirty = session.entered() > 0;
        if session.entered() == 48 {
            session.check();
        }
        self.sessions.push(session);
        self.go(Place::Cube(id))
    }

    fn move_focus(&mut self, back: bool) -> Reply {
        let page = Page::new(self);
        let mut controls = page.all_controls();
        if back {
            controls.reverse();
        }
        // Go on from the button in focus even if it has nothing left to do.
        let here = controls.iter().position(|control| Some(control.action) == self.focus);
        controls.rotate_left(here.map_or(0, |at| at + 1));
        let next = controls.iter().find(|control| control.enabled).map(|c| c.action);
        if next.is_none() {
            return Reply::Ignored;
        }
        self.focus = next;
        Reply::Done
    }

    /// The angle of the picture, whether a drag springs back to it, and a number
    /// that changes when the learner asks for the same angle again.
    pub fn look(&self) -> (Vec2, bool, u32) {
        let (at, held) = match self.current() {
            Some(session) if matches!(session.stage, Stage::Stickers) => {
                (guide::look(session.side), true)
            }
            // "In front" has to stay in front while a turn is explained.
            Some(session) if session.seen.is_none() && session.solving().is_some() => {
                let solve = session.solving().expect("just seen");
                (solve.side(), solve.phase() == Coaching::Waiting)
            }
            Some(session) => (session.seen.map_or_else(guide::overview, guide::look), false),
            None => match &self.place {
                Place::Grip(Setup { centre: Some(centre), .. }) => (guide::look(*centre), true),
                _ => (guide::overview(), true),
            },
        };
        (at, held, self.glances)
    }

    /// The name above the picture, and what the learner should be holding.
    pub fn heading(&self) -> (String, String) {
        match (&self.place, self.current()) {
            (_, Some(session)) if let Some(solve) = session.solving() => {
                let scheme = session.record.scheme();
                let held = match session.seen {
                    None => wording::grip(solve.shown().0, scheme),
                    // The colours as the cube is held by now.
                    Some(side) => {
                        let name = |side| colour(scheme, solve.position().center_color(side));
                        format!("{} side, with {} above it", name(side), name(guide::above(side)))
                    }
                };
                (self.title(session), page::capitalised(&held))
            }
            (_, Some(session)) => {
                let side = match session.stage {
                    Stage::Stickers => Some(session.side),
                    _ => session.seen,
                };
                let hold = side.map_or_else(
                    || page::capitalised(&guide::grip(&session.draft)),
                    |side| {
                        let over = guide::centre(&session.draft, guide::above(side));
                        page::capitalised(&format!(
                            "{}, with {} above it",
                            guide::side_name(&session.draft, side),
                            colour(session.draft.scheme(), over)
                        ))
                    },
                );
                (self.title(session), hold)
            }
            (Place::Moved { cube, .. }, _)
                if let Some(session) = self.session(*cube)
                    && let Some(solve) = session.solving() =>
            {
                let grip = wording::grip(solve.position(), session.record.scheme());
                (self.title(session), page::capitalised(&grip))
            }
            (Place::Introduction { .. }, _) => {
                let film = self.film().expect("every introduction shows something");
                let grip = wording::grip(&film.start, &film.scheme);
                ("My Cube".to_owned(), page::capitalised(&grip))
            }
            _ => ("My Cube".to_owned(), String::new()),
        }
    }

    /// What the picture plays, if anything.
    fn film(&self) -> Option<Film> {
        if let Place::Introduction { chapter, demo, runs, back } = &self.place {
            let session = back.and_then(|id| self.session(id));
            let scheme = session.map_or_else(Scheme::default, |s| s.record.scheme().clone());
            let (start, turns) = lesson::demonstration(*chapter, *demo)?;
            let until = turns.len();
            let id = (self.page, *runs);
            return Some(Film { id, start, turns, from: 0, until, scheme, focus: Vec::new() });
        }
        let session = self.current().filter(|_| self.question.is_none())?;
        let (scheme, solve) = (session.record.scheme().clone(), session.solving()?);
        let (start, turns, focus) = solve.shown();
        let (from, until) = match &solve.view {
            View::Study(study) => (study.at, study.until),
            _ => (0, turns.len()),
        };
        let id = (self.page, solve.runs);
        Some(Film { id, start: start.clone(), turns, from, until, scheme, focus })
    }

    /// What the picture of the cube shows while nothing moves.
    fn preview(&self) -> Preview {
        let of = |draft: &Draft| draft.cells().map(|cell| cell.colour);
        let shown = match &self.place {
            Place::Cube(_) => self.current(),
            Place::Moved { cube, .. } => self.session(*cube),
            Place::Home => self.sessions.last(),
            _ => None,
        };
        if let Some(session) = shown {
            if let Some(solve) = session.solving() {
                return Preview::new(film::stickers(
                    solve.position(),
                    session.record.scheme(),
                    &[],
                ));
            }
            let scheme = session.draft.scheme();
            let grid = match &session.stage {
                Stage::Suggestion(candidate) => candidate.facelets().map(Some),
                _ => of(&session.draft),
            };
            // While painting, every colour stays as it is on the cube.
            let marks = session.marks();
            let point_out = !marks.is_empty()
                && !matches!(session.stage, Stage::Stickers)
                && matches!(self.place, Place::Cube(_));
            return Preview::new(std::array::from_fn(|i| Sticker {
                swatch: grid[i].map(|face| swatch(scheme, face)),
                dimmed: point_out && !marks.contains(&i),
            }));
        }
        let default = Setup::default();
        let (setup, solved) = match &self.place {
            Place::Grip(setup) => (setup, false),
            Place::Scramble { setup, .. } => (setup, true),
            _ => (&default, false),
        };
        let cube = Cube::solved().reoriented(&setup.shown()).facelets();
        Preview::new(std::array::from_fn(|i| Sticker {
            swatch: (solved || i % 9 == 4).then(|| swatch(&setup.scheme, cube[i])),
            dimmed: false,
        }))
    }
}

/// The turns as [parse_sequence] takes them, or what is wrong with them.
fn notation(typed: &str) -> Result<String, String> {
    // Text from a web page often has typographic primes.
    let notation = typed.replace(['’', '‘', '′', '`', '´'], "'");
    if notation.trim().is_empty() {
        return Err("Type the turns first.".to_owned());
    }
    // By the book this turns two layers. Many write it for one.
    let small = |turn: &&str| turn.starts_with(['r', 'l', 'u', 'd', 'f', 'b']);
    if let Some(turn) = notation.split_whitespace().find(small) {
        let letter = turn[..1].to_uppercase();
        return Err(format!(
            "“{turn}” can mean two things. Write {letter} for one layer or {letter}w for two."
        ));
    }
    Ok(notation)
}

fn not_a_turn(text: &str) -> String {
    format!("“{text}” is not a turn. Write R, L, U, D, F or B, with ' or 2 after it.")
}

impl Session {
    /// Does what was asked for and writes down what that changes.
    fn change(&mut self, intent: Intent, now: u64) -> Reply {
        let before = self.draft.revision();
        let reply = if self.solving().is_some() {
            self.go_on(intent, now)
        } else {
            self.apply(intent, now)
        };
        if self.draft.revision() != before && !matches!(self.stage, Stage::Solve) {
            self.record.enter(&self.draft, now);
            self.dirty = true;
        }
        reply
    }

    /// The learner is asked how the cube looks.
    fn is_asking(&self) -> bool {
        self.solving().is_some_and(Solve::is_asking)
    }

    /// Everything while a cube is being solved. Only an agreement and a turn
    /// that is done change the record.
    fn go_on(&mut self, intent: Intent, now: u64) -> Reply {
        let full = self.is_full();
        let asking = self.is_asking();
        // All six sides are on display.
        let compares = asking || self.is_solved();
        let Some(solve) = &mut self.solve else { return Reply::Ignored };
        let history = self.record.journal();
        let count = history.map_or(0, |journal| journal.entries().len());
        let look_back = |solve: &mut Solve, entry: Option<usize>| {
            let (Some(journal), Some(entry)) = (history, entry) else { return false };
            solve.look_back(journal, entry)
        };
        let done = match intent {
            Intent::Done(ticket) if !full => {
                let Some(checkpoint) = solve.done(ticket) else { return Reply::Ignored };
                self.seen = None;
                let reply = match solve.view {
                    _ if solve.phase() == Coaching::Complete => Reply::Solved,
                    View::Finished(_) => Reply::Agreed,
                    _ => Reply::Done,
                };
                self.write_down(&checkpoint, now);
                return reply;
            }
            Intent::Same if asking => {
                self.seen = None;
                // Back from the last look at the cube, whatever was said since.
                if solve.phase() == Coaching::Recovering {
                    solve.compare();
                }
                if let Some(checkpoint) = solve.agree() {
                    self.write_down(&checkpoint, now);
                }
                return Reply::Agreed;
            }
            Intent::Rescan if asking => {
                // Inside the last twists, nothing but the agreed grip will do.
                let held = match solve.coaching().protection() {
                    Some(_) => solve.coaching().confirmed().expect("agreed before"),
                    None => solve.position(),
                };
                let hold = held.orientation();
                solve.compare();
                self.draft = Draft::new(self.record.scheme().clone(), hold);
                self.marked = Marked::default();
                self.doubted = None;
                self.seen = None;
                self.edit();
                self.open_side(Face::F);
                self.brush = Some(guide::centre(&self.draft, Face::F));
                true
            }
            Intent::Stuck => solve.help(),
            Intent::Mode(mode) => solve.set_mode(mode),
            Intent::Reveal(reveal) => solve.reveal(reveal),
            Intent::Replay => solve.replay(),
            Intent::Earlier => match &solve.view {
                View::Past(past) => {
                    let entry = past.entry.checked_sub(1);
                    look_back(solve, entry)
                }
                _ => look_back(solve, count.checked_sub(1)),
            },
            Intent::Later => match &solve.view {
                View::Past(past) if past.entry + 1 < count => {
                    let entry = past.entry + 1;
                    look_back(solve, Some(entry))
                }
                View::Past(_) => solve.now(),
                _ => false,
            },
            Intent::Now => solve.now(),
            Intent::Study => solve.study(),
            Intent::Play => solve.play(),
            Intent::Step { forward } => solve.step(forward),
            Intent::Short => solve.find_short(),
            Intent::Follow => solve.follow(),
            Intent::Side(side) if compares => {
                self.seen = Some(side);
                true
            }
            Intent::NextSide | Intent::PreviousSide if compares => {
                self.see_next(intent == Intent::NextSide);
                true
            }
            Intent::Look => {
                self.seen = None;
                true
            }
            _ => false,
        };
        if done { Reply::Done } else { Reply::Ignored }
    }

    fn write_down(&mut self, checkpoint: &gameplay::physical::Checkpoint, now: u64) {
        let result = self.record.record(checkpoint, now);
        self.dirty |= result.is_ok();
        if let Err(error) = result {
            // What cannot be written down has not happened. The learner
            // compares with the last cube that is certain.
            error!("a turn could not be recorded: {error:?}");
            self.solve = self.record.journal().map(Solve::resume);
            if self.solve.is_none() {
                self.stage = Stage::Stickers;
            }
        }
    }

    fn see_next(&mut self, forward: bool) {
        self.seen = Some(match self.seen {
            None if forward => guide::ROUND[0],
            None => guide::ROUND[5],
            Some(side) => round(side, forward),
        });
    }

    fn apply(&mut self, intent: Intent, now: u64) -> Reply {
        use Stage::*;
        let done = match (&self.stage, intent) {
            (Stickers, Intent::Side(side)) => {
                self.open_side(side);
                true
            }
            (Stickers, Intent::NextSide | Intent::PreviousSide) => {
                self.open_side(round(self.side, intent == Intent::NextSide));
                true
            }
            (Stickers, Intent::Onward) => {
                let next = self.next_missing();
                if let Some(side) = next {
                    self.open_side(side);
                }
                next.is_some()
            }
            (Searching(_), Intent::Side(_) | Intent::NextSide | Intent::PreviousSide) => false,
            (_, Intent::Side(side)) => {
                self.seen = Some(side);
                true
            }
            (_, Intent::NextSide | Intent::PreviousSide) => {
                self.see_next(intent == Intent::NextSide);
                true
            }
            (Stickers, Intent::Look) => false,
            (_, Intent::Look) => {
                self.seen = None;
                true
            }

            (Stickers, Intent::Move { right, down }) => {
                let step = |at: usize, by: i8| at.saturating_add_signed(by.into()).min(2);
                let cell = 3 * step(self.cell / 3, down) + step(self.cell % 3, right);
                std::mem::replace(&mut self.cell, cell) != cell
            }
            (Stickers, Intent::Brush(colour)) => {
                std::mem::replace(&mut self.brush, colour) != colour
            }
            (Stickers, Intent::Cell(index) | Intent::Stroke(index)) => {
                let on_side = index < 54 && index / 9 == self.side.index();
                if on_side && index % 9 != 4 {
                    self.cell = index % 9;
                    self.paint(index, self.brush)
                } else {
                    false
                }
            }
            (Stickers, Intent::Write(colour)) => {
                self.brush = Some(colour);
                if self.cell == 4 {
                    // The centre is fixed. Writing starts right after it.
                    self.cell = 5;
                }
                self.paint(self.cursor(), Some(colour));
                self.cell = match self.cell {
                    3 => 5,
                    8 => 8,
                    cell => cell + 1,
                };
                true
            }
            (Stickers, Intent::Erase) => {
                let known = |s: &Self| s.cell != 4 && s.grid()[s.cursor()].is_some();
                if !known(self) {
                    self.cell = match self.cell {
                        5 => 3,
                        cell => cell.saturating_sub(1),
                    };
                }
                known(self) && self.paint(self.cursor(), None)
            }
            (Stickers, Intent::TurnSide { clockwise }) if clockwise % 4 != 0 => {
                let start = 9 * self.side.index();
                let grid = self.grid();
                let any = (start..start + 9).any(|i| i % 9 != 4 && grid[i].is_some());
                if any {
                    self.draft.rotate(self.side, clockwise);
                }
                any
            }
            (Stickers, Intent::Clear) => {
                let any = self.entered() > 0;
                if any {
                    self.draft.clear();
                    self.open_side(Face::F);
                }
                any
            }
            (Searching(_), Intent::Undo | Intent::Redo) => false,
            (_, Intent::Undo) => self.revise(Draft::undo),
            (_, Intent::Redo) => self.revise(Draft::redo),

            (Stickers, Intent::Check) => {
                self.check();
                true
            }
            (Problem(conflict), Intent::Search) if self.searchable() => {
                let conflict = conflict.clone();
                self.stage = Searching(conflict);
                true
            }
            (Suggestion(candidate), Intent::Accept) => {
                let candidate = candidate.clone();
                let accepted = self.draft.accept(&candidate).is_ok();
                self.check();
                accepted
            }
            (Compare(_), Intent::Confirm) => {
                // Take the only candidate. A second answer finds none.
                let Compare(candidate) = std::mem::replace(&mut self.stage, Stickers) else {
                    unreachable!("just matched")
                };
                match self.draft.confirm(candidate) {
                    Ok(confirmed) => {
                        self.seen = None;
                        self.agree_on(confirmed.cube().clone(), now);
                        return Reply::Agreed;
                    }
                    Err(_) => {
                        self.check();
                        false
                    }
                }
            }
            (_, Intent::Discard) if self.solve.is_some() => {
                if self.record.draft().is_some() && self.record.discard_draft(now).is_ok() {
                    self.dirty = true;
                }
                self.seen = None;
                self.stage = Solve;
                true
            }
            (Stickers, Intent::Edit) => false,
            (Searching(conflict), Intent::Edit) => {
                // Stopping a search is not yet an answer to the problem.
                let conflict = conflict.clone();
                self.stage = Problem(conflict);
                true
            }
            (_, Intent::Edit) => {
                let failed = matches!(self.stage, Problem(_) | Verdict(_));
                let seen = self.seen;
                if failed {
                    self.doubted = Some(self.grid());
                }
                self.edit();
                match (self.marked.indices.first(), seen) {
                    (Some(&index), _) => self.open_sticker(index),
                    (None, side) => self.open_side(side.unwrap_or(Face::F)),
                }
                true
            }
            _ => false,
        };
        if done { Reply::Done } else { Reply::Ignored }
    }
}

impl Session {
    /// The stickers match the real cube. That begins a solve, or puts one right.
    fn agree_on(&mut self, cube: Cube, now: u64) {
        let full = self.is_full();
        self.stage = Stage::Solve;
        let Some(solve) = &mut self.solve else {
            let (solve, checkpoint) = self::Solve::begin(cube);
            self.solve = Some(solve);
            self.write_down(&checkpoint, now);
            return;
        };
        if !solve.differs(Return::Rescanned(Box::new(cube))) {
            // Not in this grip. The stickers are still there.
            self.stage = Stage::Stickers;
            return;
        }
        // The page says that there is no room for another cube.
        if full && solve.is_changed() {
            return;
        }
        match solve.agree() {
            Some(checkpoint) => self.write_down(&checkpoint, now),
            // The cube was right all along.
            None => self.dirty |= self.record.accept_draft(now).is_ok(),
        }
    }
}

fn round(side: Face, forward: bool) -> Face {
    let at = guide::ROUND.iter().position(|s| *s == side).expect("six sides");
    guide::ROUND[(at + if forward { 1 } else { 5 }) % 6]
}

/// The learner's name for a colour.
pub fn colour(scheme: &Scheme, face: Face) -> &str {
    scheme.label(face)
}

/// A scheme from elsewhere can hold names without a colour of their own. Those
/// look like the usual colour of that side.
pub fn swatch(scheme: &Scheme, face: Face) -> Swatch {
    Swatch::parse(scheme.label(face))
        .or_else(|| Swatch::parse(face.color_name()))
        .expect("all usual colours are there")
}

pub fn present(
    time: Res<Time<Real>>,
    mut workspace: ResMut<Workspace>,
    screen: Res<Screen>,
    game: Res<Game>,
    mut reading: ResMut<Reading>,
    mut windows: MessageReader<WindowFocused>,
    mut projector: ResMut<Projector>,
    mut preview: ResMut<Preview>,
    mut shown: Local<Option<u32>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if windows.read().any(|window| window.focused) {
        reading.restart();
    }
    if reading.needs_frames(workspace.in_front(&screen)) {
        redraw.write(RequestRedraw);
    }
    let page = (screen.tab == Tab::MyCube).then(|| workspace.page());
    let unsaved = workspace.disk.unsaved || workspace.disk.lost;
    if *shown != page {
        *shown = page;
        // Only now. Anything that came or went later on would move the grid
        // away from the pointer.
        let live = matches!(game.phase(), Phase::Inspecting { .. } | Phase::Solving);
        if page.is_some() && (workspace.live != live || workspace.unsaved != unsaved) {
            workspace.live = live;
            workspace.unsaved = unsaved;
            workspace.retried = false;
        }
    } else if page.is_some()
        && workspace.unsaved != unsaved
        && (workspace.retried || !workspace.is_painting())
    {
        // The last turn of a solve has no page after it to say this. The
        // buttons move, so nobody has read the page as it is now.
        workspace.unsaved = unsaved;
        workspace.retried = false;
        reading.restart();
    }
    if workspace.is_changed() || screen.is_changed() {
        projector.load(workspace.film().filter(|_| page.is_some()));
        if !projector.is_loaded() {
            let next = if page.is_some() { workspace.preview() } else { Preview::default() };
            preview.set_if_neq(next);
            return;
        }
    } else if !projector.is_running() || screen.about {
        return;
    }
    if !screen.about
        && let Some(at) = projector.advance(time.delta())
        && workspace.is_studying()
    {
        workspace.watched(at);
    }
    preview.set_if_neq(projector.picture());
}
