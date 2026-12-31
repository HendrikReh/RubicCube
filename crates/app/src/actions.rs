//! Everything a button or a shortcut can do, in one place.

use crate::coach::{Coach, Finished};
use crate::frame::Frame;
use crate::game::{Game, Jobs, Method, Setup};
use crate::input::Hand;
use crate::lessons::{Pieces, TopicId};
use crate::my_cube::{Intent, Reading, Reply, Workspace};
use crate::playback::Playback;
use crate::puzzle::{By, Pace, Puzzle, TurnBegan};
use crate::save::{Save, Speed};
use crate::sound::Sound;
use crate::ui::Facts;
use bevy::prelude::*;
use bevy::time::Real;
use cube::method::{self, Stage};
use cube::{Cube, Turn, inverse_sequence};
use gameplay::{BoardId, ChapterId, Command, Controls, Demo, Event};

pub struct CommandPlugin;

impl Plugin for CommandPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Action>()
            .add_message::<Accepted>()
            .init_resource::<Screen>()
            .add_systems(Update, perform.in_set(Frame::Commands));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Play,
    MyCube,
    Learn,
    Tutorial,
    Scores,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 5] = [
        (Tab::Play, "Play"),
        (Tab::MyCube, "My Cube"),
        (Tab::Learn, "Learn"),
        (Tab::Tutorial, "Tutorial"),
        (Tab::Scores, "Scores"),
    ];
}

#[derive(Component, Message, Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tab(Tab),
    Setup(Setup),
    Solve(Method),
    Hint,
    HintShortcut,
    /// The coach makes the turns of the current step.
    ShowStep,
    Replan,
    Undo,
    Reset,
    Stop,
    PlayPause,
    Forward,
    Back,
    Speed(Speed),
    RetrySave,
    ToggleSound,
    ToggleInspection,
    Topic(Option<TopicId>),
    Pieces(Pieces),
    Turn(Turn),
    Release {
        speed: f32,
        since: std::time::Duration,
    },
    Demo {
        sequence: &'static str,
        yellow_up: bool,
    },
    Chapter(ChapterId),
    Board(BoardId),
    MyCube(Intent),
    /// Opens or closes the dialog.
    About(bool),
    /// Version and technical details, for the clipboard.
    CopyReport,
}

impl Action {
    /// My Cube covers the puzzle. Nothing done there may turn, replace or stop
    /// what goes on in Play, and nothing outside may change the stickers.
    fn belongs_to(self, tab: Tab) -> bool {
        match self {
            Action::Tab(_)
            | Action::About(_)
            | Action::CopyReport
            | Action::ToggleSound
            | Action::RetrySave => true,
            Action::MyCube(_) => tab == Tab::MyCube,
            _ => tab != Tab::MyCube,
        }
    }
}

/// What the panel shows, and whether the About dialog is over it.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Screen {
    pub tab: Tab,
    pub topic: Option<TopicId>,
    pub pieces: Option<Pieces>,
    pub demo: Option<Demo>,
    pub board: BoardId,
    pub about: bool,
    /// Whether copying the details worked, once that was tried.
    pub copied: Option<bool>,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            tab: Tab::Play,
            topic: None,
            pieces: None,
            demo: None,
            board: BoardId::RANDOM,
            about: false,
            copied: None,
        }
    }
}

/// The same facts drive panel availability and command acceptance. Rebuild
/// between actions so a new lock or a pending Undo is visible immediately.
pub fn controls(puzzle: &Puzzle, coach: &Coach, playback: &Playback, screen: &Screen) -> Controls {
    Controls {
        locked: coach.blocks_turns(),
        solved: puzzle.cube.is_solved(),
        idle: puzzle.is_idle(),
        undoable: puzzle.can_undo(),
        coaching: coach.coaching(),
        can_show: coach.can_show(),
        can_replan: coach.can_replan(),
        loaded: playback.is_loaded(),
        finished: playback.is_finished(),
        can_reverse: playback.can_step_back(),
        demo: screen.demo,
    }
}

/// One receipt per accepted gameplay command, in input order.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accepted(pub Command);

/// Stickers never become commands for the puzzle.
fn edit(
    intent: Intent,
    workspace: &mut Workspace,
    clipboard: &mut Clipboard,
    sounds: &mut MessageWriter<Sound>,
) {
    let reply = match intent {
        Intent::Paste => {
            clipboard_text(clipboard).map_or(Reply::Ignored, |text| workspace.paste(&text))
        }
        _ => workspace.apply(intent),
    };
    match reply {
        Reply::Ignored => {}
        Reply::Done => {
            if !intent.is_quiet() {
                sounds.write(Sound::Tap);
            }
        }
        Reply::Agreed => {
            sounds.write(Sound::Agreed);
        }
        Reply::Solved => {
            sounds.write(Sound::Finished);
        }
    }
}

/// Read only when asked to paste.
fn clipboard_text(clipboard: &mut Clipboard) -> Option<String> {
    // A script must not depend on what the user has copied, or show it.
    if cfg!(feature = "script") {
        return None;
    }
    match clipboard.fetch_text().poll_result()? {
        Ok(text) => Some(text),
        Err(error) => {
            warn!("pasting failed: {error}");
            None
        }
    }
}

/// UI-only requests end here. Each gameplay action produces a single command.
fn translate(
    action: Action,
    puzzle: &mut Puzzle,
    screen: &mut Screen,
    game: &mut Game,
    coach: &Coach,
    save: &mut Save,
    pace: &mut Pace,
    facts: &Facts,
    clipboard: &mut Clipboard,
    sounds: &mut MessageWriter<Sound>,
) -> Option<Command> {
    match action {
        Action::Setup(setup) => return Some(Command::Setup(setup)),
        Action::Chapter(id) => return Some(Command::Lesson(id)),
        Action::Demo { sequence, yellow_up } => {
            return Some(Command::Demo(Demo { sequence, yellow_up }));
        }
        Action::Solve(method) => return Some(Command::Solve(method)),
        Action::HintShortcut if screen.tab == Tab::Tutorial && coach.finished().is_some() => {
            return None;
        }
        Action::HintShortcut if coach.is_active() => return Some(Command::ShowStep),
        Action::Hint | Action::HintShortcut => return Some(Command::Hint),
        Action::ShowStep => return Some(Command::ShowStep),
        Action::Replan => return Some(Command::Replan),
        Action::Undo => return Some(Command::Undo),
        Action::Reset => return Some(Command::Reset),
        Action::Stop => return Some(Command::Stop),
        Action::PlayPause => return Some(Command::PlayPause),
        Action::Forward => return Some(Command::Forward),
        Action::Back => return Some(Command::Back),
        Action::Turn(turn) => return Some(Command::Turn(turn)),
        Action::Release { speed, .. } => {
            let Some(turn) = puzzle.preview_release(speed) else {
                puzzle.cancel_drag();
                return None;
            };
            return Some(Command::Turn(turn));
        }
        Action::Tab(tab) => {
            screen.tab = tab;
            if tab == Tab::Scores
                && let Some(board) = game.session.setup().board()
            {
                screen.board = board;
            }
        }

        Action::Speed(speed) => {
            game.observe_speed(speed);
            save.settings.speed = speed;
            pace.computer = speed.seconds_per_turn();
            save.store();
        }
        Action::RetrySave => save.retry(),
        Action::ToggleSound => {
            save.settings.sound = !save.settings.sound;
            save.store();
        }
        Action::ToggleInspection => {
            save.settings.inspection = !save.settings.inspection;
            save.store();
        }

        Action::Topic(topic) => {
            screen.topic = topic;
            screen.pieces = None;
        }
        Action::Pieces(pieces) => {
            screen.pieces = (screen.pieces != Some(pieces)).then_some(pieces);
        }
        Action::Board(board) => screen.board = board,
        Action::About(open) => {
            screen.about = open;
            screen.copied = None;
        }
        Action::CopyReport => screen.copied = Some(facts.copy_report(clipboard)),
        Action::MyCube(_) => unreachable!("My Cube has commands of its own"),
    }
    sounds.write(Sound::Tap);
    None
}

fn perform(
    mut actions: MessageReader<Action>,
    time: Res<Time<Real>>,
    (mut screen, mut workspace, mut reading): (ResMut<Screen>, ResMut<Workspace>, ResMut<Reading>),
    mut game: ResMut<Game>,
    mut jobs: ResMut<Jobs>,
    mut puzzle: ResMut<Puzzle>,
    mut playback: ResMut<Playback>,
    mut coach: ResMut<Coach>,
    mut save: ResMut<Save>,
    mut pace: ResMut<Pace>,
    mut sounds: MessageWriter<Sound>,
    facts: Res<Facts>,
    mut clipboard: ResMut<Clipboard>,
    mut hand: ResMut<Hand>,
    mut receipts: MessageWriter<Accepted>,
    mut began: MessageWriter<TurnBegan>,
) {
    let mut drag = None;
    reading.look(workspace.in_front(&screen), time.delta());
    for &(mut action) in actions.read() {
        // The modal can open earlier in this same batch, after key translation.
        // So can another tab. Late keys and clicks must not reach what is there now.
        if screen.about && !matches!(action, Action::About(_) | Action::CopyReport)
            || !action.belongs_to(screen.tab)
        {
            if matches!(action, Action::Release { .. }) {
                puzzle.cancel_drag();
            }
            continue;
        }
        if action == Action::About(true) {
            *hand = Hand::Free;
            puzzle.cancel_drag();
        }
        if let Action::MyCube(Intent::Press { space }) = action {
            // Keys before this one can have moved the focus or turned the page.
            let Some(pressed) = workspace.pressed(space) else { continue };
            action = pressed;
        }
        if let Action::MyCube(intent) = action {
            let read = reading.is_done(workspace.page());
            if read || !intent.is_answer() {
                workspace.set_read(read);
                workspace.set_time(crate::save::now());
                edit(intent, &mut workspace, &mut clipboard, &mut sounds);
            }
            continue;
        }
        if let Action::Tab(tab) = action
            && (tab == Tab::MyCube) != (screen.tab == Tab::MyCube)
        {
            // Another cube is in the picture now. A drag was not meant for that.
            *hand = Hand::Free;
            puzzle.cancel_drag();
        }
        let Some(command) = translate(
            action,
            &mut puzzle,
            &mut screen,
            &mut game,
            &coach,
            &mut save,
            &mut pace,
            &facts,
            &mut clipboard,
            &mut sounds,
        ) else {
            continue;
        };
        let session = game.session.position().session();
        let facts = controls(&puzzle, &coach, &playback, &screen);
        let Ok(event) = game.session.dispatch(command, &facts, time.elapsed()) else {
            if matches!(action, Action::Release { .. }) {
                puzzle.cancel_drag();
            }
            continue;
        };
        if game.session.position().session() != session {
            // A press, a drag and any uncollected work belong to the old board.
            *hand = Hand::Free;
            drag = None;
            if puzzle.is_held() {
                puzzle.new_session();
            }
            jobs.cancel();
        }
        match event {
            Event::Prepare(setup) => {
                coach.stop();
                playback.clear();
                puzzle.new_session();
                screen.demo = None;
                screen.pieces = None;
                screen.tab = match setup {
                    Setup::Practice { .. } => Tab::Tutorial,
                    _ => Tab::Play,
                };
                game.clear_presentation();
            }
            Event::Lesson(id) => {
                let position = coach.start_lesson(id, &save.progress);
                game.reset_view(&mut puzzle, &mut playback, position);
                screen.tab = Tab::Tutorial;
                screen.demo = None;
                screen.pieces = None;
            }
            Event::Compute => {
                coach.stop();
                playback.clear();
                screen.demo = None;
                jobs.cancel();
                game.start_computer(save.settings.speed);
            }
            Event::Hint => {
                playback.clear();
                screen.demo = None;
                coach.start_hint();
            }
            Event::ShowStep => coach.show_step(),
            Event::Replan => coach.replan(),
            Event::Undo => assert!(puzzle.undo(), "Undo was reserved against the current history"),
            Event::Reset => {
                coach.stop();
                screen.demo = None;
                game.reset_view(&mut puzzle, &mut playback, Cube::solved());
            }
            Event::Stop { abandoned } => {
                coach.stop();
                playback.clear();
                screen.demo = None;
                puzzle.stop_queue();
                if abandoned {
                    puzzle.forget_history();
                    game.clear_presentation();
                }
            }
            // Pause and resume have already updated the session clock and phase.
            Event::Paused | Event::Resumed => {}
            Event::StepForward => playback.step_forward(&mut puzzle),
            Event::StepBack => playback.step_back(&mut puzzle),
            Event::Queue(turn) => {
                if let Action::Release { speed, since } = action {
                    puzzle.release(speed);
                    drag = Some(TurnBegan {
                        id: puzzle.active_id().expect("committed drag"),
                        turn,
                        by: By::Player,
                        at: since,
                    });
                } else {
                    puzzle.push(turn, By::Player);
                }
            }
            Event::Demonstrate(demo, turns) => {
                coach.stop();
                screen.demo = Some(demo);
                screen.pieces = None;
                let mut cube = Cube::solved();
                if demo.yellow_up {
                    cube = method::yellow_up(&cube);
                }
                cube.apply_all(&inverse_sequence(&turns));
                game.reset_view(&mut puzzle, &mut playback, cube);
                playback.load_turns(turns);
            }
        }
        receipts.write(Accepted(command));
    }
    if let Some(start) = drag {
        began.write(start);
    }
}

pub fn next_chapter(finished: Finished) -> Option<ChapterId> {
    match finished {
        Finished::Chapter(chapter) => ChapterId::at(chapter.index() + 1),
        Finished::Stage(stage) => Stage::ALL.get(stage.number()).copied().map(ChapterId::for_stage),
        Finished::Cube => None,
    }
}
