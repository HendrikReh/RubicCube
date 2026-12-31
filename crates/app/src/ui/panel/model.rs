//! Values observed by each page. Gameplay and persistence keep ownership of the source data.

use crate::actions::{Screen, Tab};
use crate::coach::{Coach, Finished, Mode};
use crate::game::{Game, Outcome, Phase, Setup};
use crate::lessons::{Block, Pieces, TopicId};
use crate::my_cube::{self, Workspace};
use crate::playback::Playback;
use crate::puzzle::Puzzle;
use crate::save::{Save, Speed};
use cube::method::Stage;
use cube::{Turn, patterns};
use gameplay::{Achievement, BoardId, ChapterId, Scores, Unit};

/// The active page alone observes gameplay. About and Copy have their own
/// projection in about::toggle, so opening the dialog never replaces a page.
#[derive(PartialEq)]
pub(super) enum Page {
    Play(Play),
    MyCube(my_cube::Page),
    Tutorial(Tutorial),
    Learn(Learn),
    Scores(ScorePage),
}

#[derive(PartialEq)]
pub(super) struct Play {
    pub(super) inspection: bool,
    pub(super) speed: Speed,
    pub(super) setup: Setup,
    pub(super) activity: Activity,
    pub(super) can_undo: bool,
    pub(super) can_hint: bool,
    pub(super) can_solve: bool,
    pub(super) coach: Option<CoachCard>,
    /// Length of the solution and how long it took to find.
    pub(super) solution: Option<(usize, u128)>,
}

#[derive(PartialEq)]
pub(super) enum Activity {
    Free,
    Busy,
    Human,
    Computer,
    Done(Outcome),
}

#[derive(PartialEq)]
pub(super) struct Tutorial {
    pub(super) coach: Option<CoachCard>,
    pub(super) busy: bool,
    pub(super) next: Option<ChapterId>,
    chapters: [Badge; ChapterId::COUNT],
    practice: [Badge; Stage::ALL.len()],
    pub(super) earlier_chapters: usize,
}

impl Tutorial {
    pub(super) fn badge(&self, unit: Unit) -> Badge {
        match unit {
            Unit::Chapter(id) => self.chapters[id.index()],
            Unit::Practice(stage) => self.practice[stage.number() - 1],
        }
    }
}

/// A task's exact resume step is private to gameplay. Only the displayed
/// achievement belongs in the chapter list's invalidation key.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Badge {
    Available,
    Started,
    Assisted,
    Independent,
}

impl From<Achievement> for Badge {
    fn from(value: Achievement) -> Self {
        match value {
            Achievement::Available => Self::Available,
            Achievement::Task { .. } | Achievement::Started => Self::Started,
            Achievement::Assisted => Self::Assisted,
            Achievement::Independent => Self::Independent,
        }
    }
}

#[derive(PartialEq)]
pub(super) struct CoachCard {
    pub(super) mode: Mode,
    pub(super) finished: Option<Finished>,
    pub(super) stage: Option<Stage>,
    pub(super) take_back: Option<Turn>,
    pub(super) showing: bool,
    pub(super) has_turns: bool,
    pub(super) can_show: bool,
    pub(super) can_replan: bool,
}

impl CoachCard {
    fn goal(&self) -> (Mode, Option<Finished>, Option<Stage>) {
        (self.mode, self.finished, self.stage)
    }
}

/// A changing clock should never allocate a copy of the current explanation.
/// Both the coach and the computer display one heading and one paragraph.
#[derive(Default)]
pub(super) struct Instructions {
    pub(super) heading: String,
    pub(super) text: String,
}

impl Instructions {
    pub(super) fn update(&mut self, heading: &str, text: &str) -> bool {
        if self.heading == heading && self.text == text {
            return false;
        }
        heading.clone_into(&mut self.heading);
        text.clone_into(&mut self.text);
        true
    }
}

#[derive(PartialEq)]
pub(super) struct Learn {
    pub(super) topic: Option<TopicId>,
    pub(super) pieces: Option<Pieces>,
    pub(super) speed: Option<Speed>,
    pub(super) practice: [Badge; Stage::ALL.len()],
}

impl Learn {
    fn new(screen: &Screen, save: &Save) -> Self {
        let mut page = Self {
            topic: screen.topic,
            pieces: None,
            speed: None,
            practice: [Badge::Available; Stage::ALL.len()],
        };
        if let Some(id) = screen.topic {
            for block in id.topic().blocks {
                match block {
                    Block::PieceButtons => page.pieces = screen.pieces,
                    Block::Demo { .. } => page.speed = Some(save.settings.speed),
                    Block::Practice(stage) => {
                        page.practice[stage.number() - 1] =
                            save.progress.status(Unit::Practice(*stage)).into()
                    }
                    _ => {}
                }
            }
        }
        page
    }
}

/// Only the visible rankings, never the full rolling history. Imported
/// histories are immutable for the lifetime of the running application.
#[derive(PartialEq)]
pub(super) struct ScorePage {
    pub(super) board: BoardId,
    pub(super) patterns: [bool; patterns::PATTERNS.len()],
    pub(super) human: Vec<gameplay::Score>,
    pub(super) computer: Vec<gameplay::ComputerScore>,
    pub(super) averages: [Option<std::time::Duration>; 2],
}

impl ScorePage {
    fn new(board: BoardId, save: &Save) -> Self {
        let empty = Scores::default();
        let data = save.board(board.key()).unwrap_or(&empty);
        Self {
            board,
            patterns: patterns::PATTERNS.map(|p| {
                p.id == board.key()
                    || save.board(p.id).is_some()
                    || save.previous.contains_key(p.id)
                    || save.legacy.contains_key(p.id)
            }),
            human: data.human().to_vec(),
            computer: data.computer().to_vec(),
            averages: [data.average_of(5), data.average_of(12)],
        }
    }
}

impl Page {
    pub(super) fn new(
        screen: &Screen,
        game: &Game,
        coach: &Coach,
        playback: &Playback,
        puzzle: &Puzzle,
        save: &Save,
        workspace: &Workspace,
    ) -> Self {
        match screen.tab {
            Tab::MyCube => return Self::MyCube(my_cube::Page::new(workspace)),
            Tab::Learn => return Self::Learn(Learn::new(screen, save)),
            Tab::Scores => return Self::Scores(ScorePage::new(screen.board, save)),
            Tab::Play | Tab::Tutorial => {}
        }
        let controls = crate::actions::controls(puzzle, coach, playback, screen);
        let card = coach
            .mode()
            .filter(|mode| match screen.tab {
                Tab::Tutorial => *mode != Mode::Hint,
                _ => coach.is_active(),
            })
            .map(|mode| CoachCard {
                mode,
                finished: coach.finished(),
                stage: coach.stage(),
                take_back: coach.undo_first(),
                showing: coach.showing(),
                can_show: game.session.can_show_step(&controls),
                can_replan: game.session.can_replan(&controls),
                has_turns: !coach.turns().is_empty(),
            });
        let activity = match game.phase() {
            Phase::Idle | Phase::Tutorial(_) | Phase::Demo { .. } => Activity::Free,
            Phase::Preparing | Phase::Mixing { .. } | Phase::Computing(_) => Activity::Busy,
            Phase::Ready | Phase::Inspecting { .. } | Phase::Solving => Activity::Human,
            Phase::Playing(_) | Phase::Paused(_) => Activity::Computer,
            Phase::Done(outcome) => Activity::Done(game.outcome(outcome)),
        };
        if screen.tab == Tab::Tutorial {
            return Self::Tutorial(Tutorial {
                busy: activity == Activity::Busy && card.is_none(),
                coach: card,
                next: save.progress.next_chapter(),
                chapters: ChapterId::ALL.map(|id| save.progress.status(Unit::Chapter(id)).into()),
                practice: Stage::ALL
                    .map(|stage| save.progress.status(Unit::Practice(stage)).into()),
                earlier_chapters: save.earlier_chapters,
            });
        }
        Self::Play(Play {
            inspection: save.settings.inspection,
            speed: save.settings.speed,
            setup: game.session.setup(),
            activity,
            can_undo: game.session.can_undo(&controls),
            can_solve: game.session.can_solve(&controls),
            can_hint: game.session.can_hint(&controls),
            coach: card,
            solution: if matches!(game.phase(), Phase::Playing(_) | Phase::Paused(_)) {
                game.thinking.map(|t| (playback.turns_total(), t.as_micros()))
            } else {
                None
            },
        })
    }

    pub(super) fn same_location(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Play(a), Self::Play(b)) => {
                a.activity == b.activity
                    && a.coach.as_ref().map(CoachCard::goal)
                        == b.coach.as_ref().map(CoachCard::goal)
            }
            (Self::Tutorial(a), Self::Tutorial(b)) => {
                a.busy == b.busy
                    && a.coach.as_ref().map(CoachCard::goal)
                        == b.coach.as_ref().map(CoachCard::goal)
            }
            (Self::MyCube(a), Self::MyCube(b)) => a.location == b.location,
            (Self::Learn(a), Self::Learn(b)) => a.topic == b.topic,
            (Self::Scores(a), Self::Scores(b)) => a.board == b.board,
            _ => false,
        }
    }

    pub(super) fn instructions<'a>(
        &self,
        coach: &'a Coach,
        playback: &'a Playback,
    ) -> (&'a str, &'a str) {
        match self {
            Self::Play(Play { coach: Some(_), .. })
            | Self::Tutorial(Tutorial { coach: Some(_), .. }) => {
                (coach.praise().unwrap_or_default(), coach.text())
            }
            Self::Play(Play { activity: Activity::Computer, .. }) => playback
                .current()
                .filter(|step| step.turn.is_some() && !step.group.text.is_empty())
                .map(|step| (step.group.heading.as_str(), step.group.text.as_str()))
                .unwrap_or_default(),
            _ => ("", ""),
        }
    }
}
