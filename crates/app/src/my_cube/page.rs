//! What the panel says about My Cube, worked out without drawing any of it.
//! `ui/my_cube.rs` turns this into widgets and compares it to know when to.

use super::lesson::{self, Sheet};
use super::{
    Id, Intent, MAX_ACTIVE, MAX_PROFILES, Place, Question, Session, Setup, Stage, Swatch, Verdict,
    Workspace, colour, guide, sides, swatch,
};
use crate::actions::{Action, Tab};
use crate::physical::Group;
use crate::physical::store::{State, Status};
use crate::storage::Problem;
use crate::ui::Style;
use acquisition::{Candidate, Conflict, Provenance, Scheme, Snapshot, hold};
use cube::{Face, FaceletError, InvalidState};
use gameplay::ChapterId;
use gameplay::physical::Ticket;

/// Pages with the same location keep their scroll position and the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Opening,
    Home,
    Grip,
    Colours,
    Scramble,
    Name,
    Course,
    Introduction(ChapterId),
    Moved(Id),
    Loading(Id),
    Stickers(Id),
    Problem(Id),
    Search(Id),
    Suggestion(Id),
    Verdict(Id),
    Compare(Id),
    /// Every unit has a page of its own, so nobody confirms one unseen.
    Solve(Id, Ticket, Sheet),
    Question(Question),
}

pub fn location(workspace: &Workspace) -> Location {
    if workspace.disk.opening {
        return Location::Opening;
    }
    if let Some(question) = workspace.question {
        return Location::Question(question);
    }
    match &workspace.place {
        Place::Home => Location::Home,
        Place::Grip(Setup { centre: None, .. }) => Location::Grip,
        Place::Grip(_) => Location::Colours,
        Place::Scramble { .. } => Location::Scramble,
        Place::Name { .. } => Location::Name,
        Place::Course => Location::Course,
        Place::Introduction { chapter, .. } => Location::Introduction(*chapter),
        Place::Moved { cube, .. } => Location::Moved(*cube),
        Place::Cube(id) => match workspace.session(*id).map(|session| &session.stage) {
            None => Location::Loading(*id),
            Some(Stage::Stickers) => Location::Stickers(*id),
            Some(Stage::Problem(_)) => Location::Problem(*id),
            Some(Stage::Searching(_)) => Location::Search(*id),
            Some(Stage::Suggestion(_)) => Location::Suggestion(*id),
            Some(Stage::Verdict(_)) => Location::Verdict(*id),
            Some(Stage::Compare(_)) => Location::Compare(*id),
            Some(Stage::Solve) => {
                let session = workspace.session(*id).expect("just found");
                let solve = session.solving().expect("an agreed cube is being solved");
                Location::Solve(*id, solve.ticket(), lesson::sheet(session, solve))
            }
        },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub location: Location,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Title(String),
    Heading(String),
    /// Of a cube, on its card.
    Name(String),
    Text(String),
    Note(String),
    /// Something to put right.
    Warning(String),
    /// Above the grid: how to hold the cube, or what to put right. It takes
    /// the same height either way, so the grid stays put during a stroke.
    Prompt {
        text: String,
        warning: bool,
    },
    /// A line being typed: before the cursor, after it, and an example.
    Field(String, String, &'static str),
    /// Only text, above the title.
    Back(Control),
    Row(Vec<Control>),
    Swatches(Vec<Choice>),
    Editor(Editor),
    /// Turns to make by hand, one below the other.
    Moves(Vec<Move>),
    /// All six sides laid out flat, to compare.
    Net(Net),
    /// One side as it was entered, and how it is suggested to be.
    Change([Cell; 9], [Cell; 9]),
    Card(Vec<Block>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub notation: String,
    pub text: String,
    /// The side as it is seen straight on, unless it is one of many.
    pub side: Option<Turned>,
}

/// A side before it turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    pub cells: [Cell; 9],
    /// In quarter turns, from 1 to 3.
    pub clockwise: i8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub label: String,
    pub action: Action,
    pub style: Style,
    pub enabled: bool,
    /// Return presses this one, unless it has nothing to do.
    pub focused: bool,
}

impl Control {
    pub fn is_primary(&self) -> bool {
        self.enabled && self.style == Style::Primary
    }
}

/// A colour to pick. The label below it is a name or how many are left.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub control: Control,
    /// Nothing is the eraser.
    pub swatch: Option<Swatch>,
    pub warning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub swatch: Option<Swatch>,
    /// In question, or different from what was entered.
    pub marked: bool,
}

/// The side being painted, large, and next to it where it is on the cube.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    /// Index of the first of the nine stickers.
    pub start: usize,
    pub cells: [Cell; 9],
    /// Where the keyboard paints.
    pub cursor: usize,
    /// The side that has to be above.
    pub above: Swatch,
    pub net: Net,
    /// What the tools are for.
    pub hint: &'static str,
    pub tools: Vec<Control>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    pub cells: [Cell; 54],
    /// Shows a side when pressed, in the order of [Face::ALL].
    pub sides: [Control; 6],
}

/// Builds controls that know whether they are in focus.
pub struct Maker<'a>(&'a Workspace);

impl Maker<'_> {
    fn make(&self, label: impl Into<String>, action: Action, style: Style) -> Control {
        let focused = self.0.focus == Some(action);
        Control { label: label.into(), action, style, enabled: true, focused }
    }

    pub fn button(&self, label: impl Into<String>, intent: Intent, style: Style) -> Control {
        self.make(label, Action::MyCube(intent), style)
    }

    pub fn button_if(
        &self,
        label: impl Into<String>,
        intent: Intent,
        style: Style,
        enabled: bool,
    ) -> Control {
        Control { enabled, ..self.button(label, intent, style) }
    }

    pub fn back(&self, label: &str) -> Block {
        Block::Back(self.button(label, Intent::Cancel, Style::Quiet))
    }

    fn choice(&self, swatch: Swatch, label: String, intent: Intent, on: bool) -> Choice {
        let style = if on { Style::Selected } else { Style::Quiet };
        let control = self.button(label, intent, style);
        Choice { control, swatch: Some(swatch), warning: false }
    }

    fn net(&self, session: &Session, marked: &[usize]) -> Net {
        let shown = match session.stage {
            Stage::Stickers => Some(session.side),
            _ => session.seen,
        };
        self.sides(cells(session.draft.scheme(), &session.grid(), marked), shown)
    }

    pub fn sides(&self, cells: [Cell; 54], shown: Option<Face>) -> Net {
        Net {
            cells,
            sides: guide::UNFOLDED.map(|side| {
                let style = if shown == Some(side) { Style::Selected } else { Style::Quiet };
                self.button(guide::position_name(side), Intent::Side(side), style)
            }),
        }
    }

    pub fn name(&self, session: &Session) -> String {
        self.0.title(session)
    }
    pub fn knows(&self, profile: Id) -> bool {
        self.0.profile(profile).is_some()
    }
    pub fn has_room(&self) -> bool {
        self.0.has_room()
    }
}

pub fn cells(scheme: &Scheme, grid: &[Option<Face>; 54], marked: &[usize]) -> [Cell; 54] {
    std::array::from_fn(|i| Cell {
        swatch: grid[i].map(|face| swatch(scheme, face)),
        marked: marked.contains(&i),
    })
}

impl Page {
    pub fn new(workspace: &Workspace) -> Self {
        let make = Maker(workspace);
        let mut blocks = Vec::new();
        if workspace.live {
            let back = make.make("Back to Play", Action::Tab(Tab::Play), Style::Raised);
            blocks.push(Block::Card(vec![
                Block::Note("Your solve in Play is still on the clock.".into()),
                Block::Row(vec![back]),
            ]));
        }
        // At home, that is at the top of the list.
        if workspace.unsaved && !matches!(workspace.place, Place::Home) {
            blocks.push(match workspace.disk.status {
                Some(Status::ReadOnly(problem)) => Block::Card(vec![read_only(problem)]),
                _ => unsaved(&make),
            });
        }
        if workspace.disk.opening {
            blocks.push(Block::Title("My Cube".into()));
            blocks.push(Block::Text("Opening your cubes.".into()));
            return Self { location: location(workspace), blocks };
        }
        blocks.extend(match (workspace.question, &workspace.place) {
            (Some(question), _) => asked(&make, question),
            (None, Place::Home) => home(&make),
            (None, Place::Grip(setup)) => match setup.centre {
                None => grip(&make, setup),
                Some(centre) => colours(&make, setup, centre),
            },
            (None, Place::Scramble { setup, field, error }) => {
                let (before, after) = field.parts();
                let mut blocks = vec![
                    make.back("Back"),
                    Block::Title("Enter a scramble".into()),
                    Block::Text(format!(
                        "Type the turns, starting from a solved cube with {} on top and {} facing you.",
                        colour(&setup.scheme, setup.top),
                        colour(&setup.scheme, setup.front),
                    )),
                    Block::Field(before.into(), after.into(), "R U2 F' L"),
                ];
                blocks.extend(error.clone().map(Block::Warning));
                blocks.push(Block::Row(vec![make.button(
                    "Show the result",
                    Intent::Submit,
                    Style::Primary,
                )]));
                blocks.push(Block::Note(
                    "Cmd-V pastes. You compare the result with your cube next.".into(),
                ));
                blocks
            }
            (None, Place::Name { cube, field, error }) => {
                let (before, after) = field.parts();
                let title = if cube.is_some() { "Rename your cube" } else { "Name your cube" };
                let mut blocks = vec![
                    make.back("Back"),
                    Block::Title(title.into()),
                    Block::Text("Pick something that tells it from your other cubes.".into()),
                    Block::Field(before.into(), after.into(), "The one from the kitchen"),
                ];
                blocks.extend(error.map(|error| Block::Warning(error.into())));
                blocks.push(Block::Row(vec![make.button(
                    "Use this name",
                    Intent::Submit,
                    Style::Primary,
                )]));
                blocks
            }
            (None, Place::Course) => lesson::course(&make),
            (None, Place::Introduction { chapter, demo, back, .. }) => {
                let session = back.and_then(|id| workspace.session(id));
                lesson::introduction(&make, *chapter, *demo, session)
            }
            (None, Place::Moved { field, error, .. }) => {
                let (before, after) = field.parts();
                let mut blocks = vec![
                    make.back("Back"),
                    Block::Title("Which turns did you make?".into()),
                    Block::Text(
                        "Type everything you turned since the cube in the picture, held the same \
                         way."
                            .into(),
                    ),
                    Block::Field(before.into(), after.into(), "R U'"),
                ];
                blocks.extend(error.clone().map(Block::Warning));
                blocks.push(Block::Row(vec![make.button(
                    "Show the result",
                    Intent::Submit,
                    Style::Primary,
                )]));
                blocks.push(Block::Note("You compare the result with your cube next.".into()));
                blocks
            }
            (None, Place::Cube(id)) => match workspace.session(*id) {
                Some(session) => cube(&make, session),
                None => vec![
                    make.back("All cubes"),
                    Block::Title("One moment".into()),
                    Block::Text("Opening your cube.".into()),
                ],
            },
        });
        Self { location: location(workspace), blocks }
    }

    /// Everything that can be pressed, in reading order.
    #[cfg(test)]
    pub fn controls(&self) -> Vec<&Control> {
        let mut controls = self.all_controls();
        controls.retain(|control| control.enabled);
        controls
    }

    /// Also those that have nothing to do at the moment.
    pub fn all_controls(&self) -> Vec<&Control> {
        fn collect<'a>(blocks: &'a [Block], all: &mut Vec<&'a Control>) {
            for block in blocks {
                match block {
                    Block::Back(control) => all.push(control),
                    Block::Row(controls) => all.extend(controls),
                    Block::Swatches(choices) => all.extend(choices.iter().map(|c| &c.control)),
                    Block::Editor(editor) => {
                        all.extend(&editor.net.sides);
                        all.extend(&editor.tools);
                    }
                    Block::Net(net) => all.extend(&net.sides),
                    Block::Card(blocks) => collect(blocks, all),
                    Block::Title(_)
                    | Block::Heading(_)
                    | Block::Name(_)
                    | Block::Text(_)
                    | Block::Note(_)
                    | Block::Warning(_)
                    | Block::Prompt { .. }
                    | Block::Field(..)
                    | Block::Moves(_)
                    | Block::Change(..) => {}
                }
            }
        }
        let mut all = Vec::new();
        collect(&self.blocks, &mut all);
        all
    }
}

fn asked(make: &Maker, question: Question) -> Vec<Block> {
    let workspace = make.0;
    let (title, text, yes) = match question {
        Question::Delete(id) => match (workspace.session(id), workspace.profile(id)) {
            (Some(session), _) => (
                format!("Delete “{}”?", workspace.title(session)),
                if session.solve.is_some() {
                    "Its stickers and all your turns will be gone.".to_owned()
                } else {
                    format!("The {} you entered will be gone.", stickers(session.entered()))
                },
                "Delete",
            ),
            (None, Some(profile)) => (
                format!("Delete the name “{}”?", profile.name.as_str()),
                "Cubes you entered with it stay in your list.".to_owned(),
                "Delete",
            ),
            (None, None) => {
                let Some(entry) = workspace.shelved().find(|entry| entry.summary.id == id) else {
                    return Vec::new();
                };
                let name = workspace.name_of(entry.summary.profile, entry.summary.name.as_ref());
                (
                    format!("Delete “{name}”?"),
                    "Its stickers and all your turns will be gone.".to_owned(),
                    "Delete",
                )
            }
        },
        Question::Forget(_) => (
            "Forget the turns so far?".to_owned(),
            "You cannot look back at them any more. Your cube stays as it is.".to_owned(),
            "Forget them",
        ),
        Question::Restart(id) => {
            let entered = workspace.session(id).map_or(0, Session::entered);
            (
                "Start this cube again?".to_owned(),
                format!(
                    "Another grip or other colours need new stickers. The {} you entered will be gone.",
                    stickers(entered)
                ),
                "Start again",
            )
        }
    };
    vec![Block::Card(vec![
        Block::Title(title),
        Block::Text(text),
        Block::Row(vec![
            make.button("Keep it", Intent::Cancel, Style::Raised),
            make.button(yes, Intent::Yes, Style::Raised),
        ]),
    ])]
}

/// Something did not get to the disk.
fn unsaved(make: &Maker) -> Block {
    Block::Card(vec![
        Block::Warning("The latest changes are not saved yet.".into()),
        Block::Note("Check that your Mac has free space. Quitting now would lose them.".into()),
        Block::Row(vec![make.button("Try again", Intent::Retry, Style::Raised)]),
    ])
}

fn read_only(problem: Problem) -> Block {
    Block::Warning(
        match problem {
            Problem::Locked => {
                "Another copy of RubicCube has your cubes open. Changes here are gone when you \
                 quit."
            }
            Problem::Unsupported => {
                "Your cubes need a newer version of RubicCube. Changes here are gone when you quit."
            }
            _ => {
                "RubicCube cannot write to the folder with your cubes. Changes here are gone when \
                 you quit."
            }
        }
        .into(),
    )
}

/// What the learner should know about the cubes on the disk.
fn notices(make: &Maker) -> Vec<Block> {
    let disk = &make.0.disk;
    let mut blocks = Vec::new();
    match disk.status {
        Some(Status::ReadOnly(problem)) => blocks.push(read_only(problem)),
        // What the next start puts right by itself is nothing to worry about.
        Some(Status::Ready | Status::Failed) | None => {}
    }
    if disk.unsaved {
        blocks.push(unsaved(make));
    }
    match disk.listing {
        Some(State::Blocked(_)) => blocks.push(Block::Warning(
            "The names of your cubes could not be read. The cubes themselves are still here."
                .into(),
        )),
        Some(State::Restored) => blocks.push(Block::Note(
            "The names of your cubes come from a backup. The latest changes to them may be \
             missing."
                .into(),
        )),
        Some(State::Ready | State::Missing) | None => {}
    }
    blocks
}

fn home(make: &Maker) -> Vec<Block> {
    let workspace = make.0;
    let room = workspace.has_room();
    let mut blocks = vec![
        Block::Title("My Cube".into()),
        Block::Text(
            "Copy the stickers of a real cube, one side at a time. RubicCube then shows you how \
             to solve it, turn by turn."
                .into(),
        ),
    ];
    blocks.extend(notices(make));
    let recent = workspace.sessions.iter().rev().find(|session| session.is_active());
    let recent = recent.map(Session::id);
    let fresh = if recent.is_none() { Style::Primary } else { Style::Normal };
    blocks.push(Block::Row(vec![make.button_if("Enter a cube", Intent::New, fresh, room)]));
    if !room {
        blocks.push(Block::Note(if workspace.unfinished() >= MAX_ACTIVE {
            format!("{MAX_ACTIVE} cubes are unfinished. Solve or delete one to enter another.")
        } else {
            "Your list is full. Delete a cube to enter another.".into()
        }));
    }
    let card = |session: &Session| {
        let (label, style) = if recent == Some(session.id()) {
            ("Go on", Style::Primary)
        } else {
            ("Open", Style::Raised)
        };
        Block::Card(vec![
            Block::Name(workspace.title(session)),
            Block::Note(lesson::card(session)),
            Block::Row(vec![
                make.button(label, Intent::Resume(session.id()), style),
                make.button("Delete", Intent::Ask(Question::Delete(session.id())), Style::Quiet),
            ]),
        ])
    };
    let sessions = || workspace.sessions.iter().rev();
    let (damaged, solved): (Vec<_>, Vec<_>) = workspace
        .shelved()
        .partition(|entry| matches!(entry.state, State::Blocked(_) | State::Missing));
    if workspace.unfinished() + damaged.len() > 0 {
        blocks.push(Block::Heading("Your cubes".into()));
        blocks.extend(sessions().filter(|session| session.is_active()).map(card));
    }
    let title = |entry: &crate::physical::store::Entry| {
        Block::Name(workspace.name_of(entry.summary.profile, entry.summary.name.as_ref()))
    };
    let delete = |id| make.button("Delete", Intent::Ask(Question::Delete(id)), Style::Quiet);
    blocks.extend(damaged.into_iter().map(|entry| {
        let text = match entry.state {
            State::Missing => "Its file is gone.",
            State::Blocked(Problem::Unsupported) => "It needs a newer version of RubicCube.",
            _ => "Its file is damaged, and there is no backup.",
        };
        Block::Card(vec![
            title(entry),
            Block::Warning(text.into()),
            Block::Row(vec![delete(entry.summary.id)]),
        ])
    }));
    if sessions().any(Session::is_solved) || !solved.is_empty() {
        blocks.push(Block::Heading("Solved".into()));
        blocks.extend(sessions().filter(|session| session.is_solved()).map(card));
        blocks.extend(solved.into_iter().map(|entry| {
            let id = entry.summary.id;
            let state =
                if entry.summary.group == Group::Completed { "Solved" } else { "Put aside" };
            Block::Card(vec![
                title(entry),
                Block::Note(state.into()),
                Block::Row(vec![
                    make.button("Open", Intent::Resume(id), Style::Raised),
                    delete(id),
                ]),
            ])
        }));
    }
    blocks.push(Block::Heading("Named cubes".into()));
    if workspace.profiles.is_empty() {
        blocks.push(Block::Note(
            "Give a cube a name to keep its colours and how you hold it for next time.".into(),
        ));
    }
    blocks.extend(workspace.profiles.iter().map(|profile| {
        let (top, front) = sides(&profile.hold);
        let grip = format!(
            "{} on top, {} facing you",
            capitalised(colour(&profile.scheme, top)),
            colour(&profile.scheme, front)
        );
        Block::Card(vec![
            Block::Name(profile.name.as_str().to_owned()),
            Block::Note(grip),
            Block::Row(vec![
                make.button_if("Enter", Intent::Start(profile.id), Style::Raised, room),
                make.button("Rename", Intent::Rename(profile.id), Style::Quiet),
                make.button("Delete", Intent::Ask(Question::Delete(profile.id)), Style::Quiet),
            ]),
        ])
    }));
    blocks.push(Block::Row(vec![make.button_if(
        "Name a cube",
        Intent::NameCube,
        Style::Normal,
        workspace.profiles.len() < MAX_PROFILES,
    )]));
    blocks.push(Block::Heading("Introductions".into()));
    blocks.push(Block::Text("Ten short ones, for the cube in your hands.".into()));
    blocks.push(Block::Row(vec![make.button("Show the list", Intent::Course, Style::Normal)]));
    blocks.push(Block::Note(
        match workspace.disk.status {
            Some(Status::Ready | Status::Failed) => {
                "RubicCube keeps your cubes and names on this Mac."
            }
            Some(Status::ReadOnly(_)) | None => {
                "Cubes and names stay here until you quit RubicCube."
            }
        }
        .into(),
    ));
    blocks
}

fn grip(make: &Maker, setup: &Setup) -> Vec<Block> {
    let pick = |chosen: Face, intent: fn(Face) -> Intent, possible: &dyn Fn(Face) -> bool| {
        let choices = Face::ALL.into_iter().filter(|&face| possible(face)).map(|face| {
            let name = colour(&setup.scheme, face).to_owned();
            make.choice(swatch(&setup.scheme, face), name, intent(face), face == chosen)
        });
        Block::Swatches(choices.collect())
    };
    vec![
        make.back("All cubes"),
        Block::Title("How do you hold it?".into()),
        Block::Text(
            "The middle sticker of a side never moves, so it gives the side its name.".into(),
        ),
        Block::Heading("Middle sticker on top".into()),
        pick(setup.top, Intent::Top, &|_| true),
        Block::Heading("Middle sticker facing you".into()),
        pick(setup.front, Intent::Front, &|face| hold(setup.top, face).is_ok()),
        Block::Row(vec![make.button("Enter the stickers", Intent::Enter, Style::Primary)]),
        Block::Row(vec![
            make.button("I know the scramble", Intent::Scramble, Style::Normal),
            make.button("Other colours", Intent::Centre(Some(Face::U)), Style::Normal),
        ]),
    ]
}

fn colours(make: &Maker, setup: &Setup, centre: Face) -> Vec<Block> {
    let sides = guide::ROUND.map(|face| {
        let swatch = swatch(&setup.scheme, face);
        make.choice(
            swatch,
            guide::position_name(face).into(),
            Intent::Centre(Some(face)),
            face == centre,
        )
    });
    let current = swatch(&setup.scheme, centre);
    let all = Swatch::ALL.map(|swatch| {
        make.choice(swatch, swatch.name().into(), Intent::Recolour(swatch), swatch == current)
    });
    vec![
        make.back("Back"),
        Block::Title("Colours of your cube".into()),
        Block::Text(
            "Hold it any way you like and match the six middle stickers, one side at a time."
                .into(),
        ),
        Block::Heading("Side".into()),
        Block::Swatches(sides.into()),
        Block::Heading("Colour in its middle".into()),
        Block::Swatches(all.into()),
        Block::Note("If another side has that colour, the two trade places.".into()),
        Block::Row(vec![make.button("Done", Intent::Centre(None), Style::Primary)]),
    ]
}

fn cube(make: &Maker, session: &Session) -> Vec<Block> {
    let draft: &Snapshot = &session.draft;
    match &session.stage {
        Stage::Stickers => editor(make, session),
        Stage::Problem(conflict) => {
            let trouble = explain(draft, conflict, session.rechecked());
            let mut row = Vec::new();
            if session.searchable() {
                let label = match conflict {
                    Conflict::Incomplete { .. } => "Work them out",
                    _ => "Look for a turned side",
                };
                row.push(make.button(label, Intent::Search, Style::Normal));
            }
            if session.rechecked()
                && session.solve.is_none()
                && matches!(
                    conflict,
                    Conflict::InvalidPiece { .. }
                        | Conflict::Mechanical(FaceletError::InvalidPiece { .. })
                )
            {
                let restart = Intent::Ask(Question::Restart(session.id()));
                row.push(make.button("Other colours", restart, Style::Normal));
            }
            problem(make, session, trouble, row)
        }
        Stage::Searching(conflict) => {
            let text = match conflict {
                Conflict::Incomplete { .. } => "Trying every colour in the empty places.",
                _ => "Trying every way to turn the six sides.",
            };
            vec![
                Block::Title("One moment".into()),
                Block::Text(text.into()),
                Block::Row(vec![make.button("Stop", Intent::Cancel, Style::Normal)]),
            ]
        }
        Stage::Suggestion(candidate) => suggestion(make, session, candidate),
        Stage::Verdict(Verdict::Ambiguous) => {
            let trouble = Trouble {
                title: "Only your cube can tell".into(),
                text: "More than one set of stickers would fit, so there is nothing to suggest. \
                       Compare the marked ones with your cube."
                    .into(),
            };
            problem(make, session, trouble, Vec::new())
        }
        Stage::Verdict(Verdict::Limit) => {
            let trouble = Trouble {
                title: "Too many possibilities".into(),
                text: "Fill in the empty places you can see, then check again.".into(),
            };
            problem(make, session, trouble, Vec::new())
        }
        Stage::Verdict(Verdict::Impossible(conflict)) => {
            let known = session.rechecked() || matches!(conflict, Conflict::NoCompletion { .. });
            let trouble = if known {
                explain(draft, conflict, true)
            } else {
                Trouble {
                    title: "It is not a turned side".into(),
                    text: "Turning the sides you entered never makes a cube that can be solved. \
                           Two stickers must be mixed up. Compare the marked ones with your cube."
                        .into(),
                }
            };
            problem(make, session, trouble, Vec::new())
        }
        Stage::Compare(_) => {
            let inferred: Vec<_> =
                (0..54).filter(|&i| draft.cells()[i].provenance == Provenance::Inferred).collect();
            let first = if inferred.is_empty() {
                ""
            } else {
                " Look at the marked stickers first, you did not enter them."
            };
            vec![
                Block::Title("Is this your cube?".into()),
                Block::Text(format!(
                    "It can be solved, but a sticker may still be wrong. Hold yours with {} and compare all six sides.{first}",
                    guide::grip(draft)
                )),
                Block::Net(make.net(session, &inferred)),
                Block::Row(vec![make.button("Yes, they match", Intent::Confirm, Style::Primary)]),
                Block::Row(vec![
                    make.button("Change a sticker", Intent::Edit, Style::Normal),
                    make.button("Back to my grip", Intent::Look, Style::Normal),
                ]),
            ]
        }
        Stage::Solve => {
            session.solving().map(|solve| lesson::pages(make, session, solve)).unwrap_or_default()
        }
    }
}

fn editor(make: &Maker, session: &Session) -> Vec<Block> {
    let draft: &Snapshot = &session.draft;
    let (scheme, side) = (draft.scheme(), session.side);
    // Counts are below the colours. Missing stickers are plain to see.
    let conflict = match draft.validate() {
        Err(Conflict::Incomplete { .. } | Conflict::Overfilled { .. }) | Ok(_) => None,
        Err(conflict) => Some(conflict),
    };
    let clash = conflict.as_ref().filter(|c| !matches!(c, Conflict::Mechanical(_)));
    // The warning is about these. Older marks come back once it is gone.
    let marked = clash.map_or_else(|| session.marks(), affected);
    let net = make.net(session, &marked);
    let start = 9 * side.index();
    let entered = session.entered() > 0;

    let counts = draft.inventory();
    let mut palette: Vec<_> = Face::ALL
        .into_iter()
        .map(|face| {
            let left = 9 - i32::from(counts[face.index()]);
            let label = if left < 0 { format!("{} over", -left) } else { format!("{left} left") };
            let on = session.brush == Some(face);
            let choice = make.choice(swatch(scheme, face), label, Intent::Brush(Some(face)), on);
            Choice { warning: left < 0, ..choice }
        })
        .collect();
    let on = if session.brush.is_none() { Style::Selected } else { Style::Quiet };
    let eraser = make.button("Erase", Intent::Brush(None), on);
    palette.push(Choice { control: eraser, swatch: None, warning: false });

    let next = session.next_missing().filter(|&next| next != side);
    let check = if next.is_none() { Style::Primary } else { Style::Normal };
    let mut onward = Vec::new();
    if let Some(next) = next {
        let label = format!("Next: {}", guide::side_name(draft, next));
        onward.push(make.button(label, Intent::Onward, Style::Primary));
    }
    onward.push(make.button("Check", Intent::Check, check));

    let warning = clash.is_some();
    let text = if warning {
        "The marked stickers cannot be on one cube. Compare them with yours.".into()
    } else {
        guide::regrip(draft, side)
    };
    let turn = |clockwise| Intent::TurnSide { clockwise };
    let any = (start..start + 9).any(|i| i % 9 != 4 && draft.cells()[i].colour.is_some());
    vec![
        make.back("All cubes"),
        Block::Title(format!("{}: {}", guide::position_name(side), guide::side_name(draft, side))),
        Block::Prompt { text, warning },
        Block::Editor(Editor {
            start,
            cells: std::array::from_fn(|i| net.cells[start + i]),
            cursor: session.cell,
            above: swatch(scheme, guide::centre(draft, guide::above(side))),
            net,
            hint: "Copied it turned?",
            tools: vec![
                make.button_if("Turn left", turn(3), Style::Normal, any),
                make.button_if("Turn right", turn(1), Style::Normal, any),
            ],
        }),
        Block::Swatches(palette),
        Block::Row(onward),
        Block::Row(vec![
            make.button_if("Undo", Intent::Undo, Style::Normal, session.draft.can_undo()),
            make.button_if("Redo", Intent::Redo, Style::Normal, session.draft.can_redo()),
            make.button_if("Clear all", Intent::Clear, Style::Normal, entered),
        ]),
        Block::Note(format!(
            "Keys: arrows, {} and Delete. T turns the grid, Shift with an arrow \
             changes the side.",
            Face::ALL.map(|face| swatch(scheme, face).letter().to_string()).join(" "),
        )),
        Block::Row(vec![if session.solve.is_some() {
            make.button("Go on without this", Intent::Discard, Style::Quiet)
        } else {
            let restart = Intent::Ask(Question::Restart(session.id()));
            make.button("Other grip or colours", restart, Style::Quiet)
        }]),
    ]
}

struct Trouble {
    title: String,
    text: String,
}

fn problem(
    make: &Maker,
    session: &Session,
    Trouble { title, text }: Trouble,
    others: Vec<Control>,
) -> Vec<Block> {
    let edit = match &session.stage {
        Stage::Problem(Conflict::Incomplete { .. }) => "Go to the first",
        _ => "Look at the stickers again",
    };
    let mut blocks = vec![
        make.back("Stickers"),
        Block::Title(title),
        Block::Text(text),
        Block::Net(make.net(session, &session.marks())),
        Block::Row(vec![make.button(edit, Intent::Edit, Style::Primary)]),
    ];
    if !others.is_empty() {
        blocks.push(Block::Row(others));
    }
    blocks
}

fn suggestion(make: &Maker, session: &Session, candidate: &Candidate) -> Vec<Block> {
    let draft: &Snapshot = &session.draft;
    let turned: Vec<_> =
        Face::ALL.into_iter().filter(|side| candidate.rotations()[side.index()] != 0).collect();
    let (title, text) = match turned[..] {
        [] => (
            "Only one way fits".to_owned(),
            "No other colours are possible in the empty places. Compare them with your cube."
                .to_owned(),
        ),
        [side] => (
            format!("Is the {} turned?", guide::side_name(draft, side)),
            format!(
                "Everything fits if you turn it {}. Look straight at that side of your cube, with {} above it. Which picture is right?",
                match candidate.rotations()[side.index()] {
                    1 => "a quarter to the right",
                    2 => "upside down",
                    _ => "a quarter to the left",
                },
                colour(draft.scheme(), guide::centre(draft, guide::above(side))),
            ),
        ),
        _ => (
            "Are some sides turned?".to_owned(),
            "Everything fits if you turn these sides. Compare each with your cube.".to_owned(),
        ),
    };
    let mut blocks = vec![make.back("Stickers"), Block::Title(title), Block::Text(text)];
    let before = cells(draft.scheme(), &session.grid(), &[]);
    let after = cells(draft.scheme(), &candidate.facelets().map(Some), &session.marks());
    for side in Face::ALL {
        let part = |all: &[Cell; 54]| std::array::from_fn(|i| all[9 * side.index() + i]);
        let (before, after): ([Cell; 9], [Cell; 9]) = (part(&before), part(&after));
        if after.iter().any(|cell| cell.marked) {
            blocks.push(Block::Name(capitalised(&guide::side_name(draft, side))));
            blocks.push(Block::Change(before, after));
        }
    }
    blocks.push(Block::Row(vec![
        make.button("Use the suggestion", Intent::Accept, Style::Primary),
        make.button("Keep mine", Intent::Edit, Style::Normal),
    ]));
    blocks
}

/// The stickers to look at again. Those in the middle are right by definition.
pub fn affected(conflict: &Conflict) -> Vec<usize> {
    let mut indices = match conflict {
        Conflict::Incomplete { indices }
        | Conflict::Doubtful { indices }
        | Conflict::Overfilled { indices, .. }
        | Conflict::InvalidPiece { indices }
        | Conflict::NoCompletion { indices }
        | Conflict::Mechanical(
            FaceletError::InvalidPiece { indices } | FaceletError::Unreachable { indices, .. },
        ) => indices.clone(),
        Conflict::DuplicatePiece { first, second }
        | Conflict::Mechanical(FaceletError::DuplicatePiece { first, second }) => {
            [first.as_slice(), second].concat()
        }
        Conflict::Mechanical(FaceletError::Mismatch { index }) => vec![*index],
        Conflict::Mechanical(
            FaceletError::Length { .. } | FaceletError::Count { .. } | FaceletError::Centres,
        ) => Vec::new(),
    };
    indices.retain(|index| index % 9 != 4);
    indices
}

/// First ask for another look. Only the same stickers a second time are a
/// reason to talk about how the cube was put together.
fn explain(draft: &Snapshot, conflict: &Conflict, rechecked: bool) -> Trouble {
    let names = |indices: &[usize]| {
        let mut names: Vec<&str> = Vec::new();
        for face in indices.iter().filter_map(|&i| draft.cells()[i].colour) {
            let name = colour(draft.scheme(), face);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        listed(&names)
    };
    let (title, text) = match conflict {
        Conflict::Incomplete { indices } => (
            capitalised(&format!(
                "{} missing",
                if indices.len() == 1 {
                    "one sticker is".to_owned()
                } else {
                    format!("{} stickers are", indices.len())
                }
            )),
            "The empty places are marked.".to_owned(),
        ),
        Conflict::Doubtful { .. } => (
            "Some stickers are uncertain".to_owned(),
            "Compare the marked ones with your cube.".to_owned(),
        ),
        Conflict::Overfilled { colour: face, indices } => {
            let name = colour(draft.scheme(), *face);
            (
                format!("Too much {name}"),
                format!(
                    "You entered {} {name} stickers, and a cube has nine. One of the marked ones has another colour.",
                    indices.len()
                ),
            )
        }
        Conflict::InvalidPiece { indices }
        | Conflict::Mechanical(FaceletError::InvalidPiece { indices }) => {
            let names = names(indices);
            if rechecked {
                (
                    "No cube has this piece".to_owned(),
                    format!(
                        "If {names} really are on one piece, a sticker was replaced, or the middle stickers have other colours than you chose.",
                    ),
                )
            } else {
                (
                    "This piece cannot be right".to_owned(),
                    format!(
                        "No piece has {names} like this. Compare the marked stickers with your cube.",
                    ),
                )
            }
        }
        Conflict::DuplicatePiece { first, .. }
        | Conflict::Mechanical(FaceletError::DuplicatePiece { first, .. }) => (
            "One piece is there twice".to_owned(),
            format!(
                "Both marked pieces have {}, and a cube has only one like that. Compare them with yours.",
                names(first)
            ),
        ),
        Conflict::Mechanical(FaceletError::Unreachable { reason, .. }) if rechecked => {
            match reason {
                InvalidState::Twist => (
                    "A corner is twisted".to_owned(),
                    "If every sticker matches, a corner of your cube was twisted where it sits. No turns can undo that. Twist one corner by hand, then enter it again."
                        .to_owned(),
                ),
                InvalidState::Flip => (
                    "An edge is flipped".to_owned(),
                    "If every sticker matches, an edge of your cube was put in the wrong way round. No turns can undo that. Take one edge out, flip it, then enter it again."
                        .to_owned(),
                ),
                InvalidState::Parity | InvalidState::Corners | InvalidState::Edges => (
                    "Two pieces have swapped places".to_owned(),
                    "If every sticker matches, your cube was put together with two pieces swapped. No turns can undo that. Take two edges out, swap them, then enter it again."
                        .to_owned(),
                ),
            }
        }
        Conflict::Mechanical(_) => (
            "This cannot be solved yet".to_owned(),
            "Each piece exists, but no turns lead here. Most often a side was entered turned, or two stickers were mixed up. Compare them with your cube."
                .to_owned(),
        ),
        Conflict::NoCompletion { .. } => (
            "Nothing fits here".to_owned(),
            "No colours in the marked places make a cube that can be solved. Another sticker must be wrong."
                .to_owned(),
        ),
    };
    Trouble { title, text }
}

fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn stickers(count: usize) -> String {
    if count == 1 { "sticker".to_owned() } else { format!("{count} stickers") }
}

pub fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}
