//! Everything a button or a shortcut can do, in one place.

use crate::coach::{Coach, Finished};
use crate::game::{self, Game, Jobs, Method, Phase, Setup};
use crate::lessons::{CHAPTER_COUNT, CHAPTERS, Pieces};
use crate::playback::Playback;
use crate::puzzle::{By, Pace, Puzzle};
use crate::save::{Save, Speed};
use crate::scene::Highlight;
use crate::sound::Sound;
use crate::ui::Facts;
use crate::view::View;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::time::Real;
use cube::method::{self, Stage};
use cube::{Cube, Turn, Vec3i, inverse_sequence, parse_sequence};
use gameplay::{BoardId, ChapterId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Play,
    Learn,
    Tutorial,
    Scores,
}

impl Tab {
    pub const ALL: [(Tab, &'static str); 4] = [
        (Tab::Play, "Play"),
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
    Topic(Option<usize>),
    Pieces(Pieces),
    Turn(Turn),
    Demo {
        sequence: &'static str,
        yellow_up: bool,
    },
    Chapter(ChapterId),
    Board(BoardId),
    /// Opens or closes the dialog.
    About(bool),
    /// Version and technical details, for the clipboard.
    CopyReport,
}

/// What the panel shows, and whether the About dialog is over it.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Screen {
    pub tab: Tab,
    pub topic: Option<usize>,
    pub pieces: Option<Pieces>,
    pub demo: Option<&'static str>,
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

/// Read turns and shortcuts together so keys in one frame keep their order.
/// Logical letters follow the player's keyboard layout.
pub fn shortcuts(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    playback: Res<Playback>,
    screen: Res<Screen>,
    mut actions: MessageWriter<Action>,
) {
    let command = held.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
    let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for key in keys.read() {
        if key.state != ButtonState::Pressed || key.repeat {
            continue;
        }
        let action = match &key.logical_key {
            Key::Escape | Key::Enter if screen.about => Action::About(false),
            _ if screen.about => continue,
            Key::Character(c) if command => match c.to_lowercase().as_str() {
                "z" => Action::Undo,
                "1" => Action::Tab(Tab::Play),
                "2" => Action::Tab(Tab::Learn),
                "3" => Action::Tab(Tab::Tutorial),
                "4" => Action::Tab(Tab::Scores),
                _ => continue,
            },
            Key::Character(c) => match c.to_lowercase().as_str() {
                "n" => Action::Setup(Setup::Random),
                "h" => Action::Hint,
                letter => {
                    let symbol = match letter {
                        "r" | "l" | "u" | "d" | "f" | "b" | "m" | "e" | "s" => {
                            letter.to_uppercase()
                        }
                        "x" | "y" | "z" => letter.to_owned(),
                        _ => continue,
                    };
                    let turn: Turn = symbol.parse().expect("all of these are turns");
                    Action::Turn(if shift { turn.inverse() } else { turn })
                }
            },
            Key::Backspace => Action::Undo,
            Key::Escape => Action::Stop,
            Key::Space if playback.is_loaded() => Action::PlayPause,
            Key::ArrowRight if playback.is_loaded() => Action::Forward,
            Key::ArrowLeft if playback.is_loaded() => Action::Back,
            _ => continue,
        };
        actions.write(action);
    }
}

pub fn perform(
    mut actions: MessageReader<Action>,
    time: Res<Time<Real>>,
    mut screen: ResMut<Screen>,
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
) {
    for &action in actions.read() {
        match action {
            Action::Tab(tab) => {
                screen.tab = tab;
                if tab == Tab::Scores
                    && let Some(board) = game.setup.board()
                {
                    screen.board = board;
                }
            }

            Action::Setup(setup) => {
                coach.stop();
                playback.clear();
                puzzle.clear_queue();
                screen.demo = None;
                screen.pieces = None;
                screen.tab = match setup {
                    Setup::Practice { .. } => Tab::Tutorial,
                    _ => Tab::Play,
                };
                game::begin(setup, &mut game, &mut jobs);
            }
            Action::Chapter(id) if id.index() < CHAPTERS.len() => {
                let chapter = id.index();
                game.reset(&mut puzzle, &mut playback, Cube::solved());
                screen.tab = Tab::Tutorial;
                screen.demo = None;
                screen.pieces = None;
                coach.start_lesson(chapter);
            }
            Action::Chapter(id) => {
                let chapter = id.index();
                let stage = Stage::ALL[chapter - CHAPTERS.len()];
                coach.stop();
                playback.clear();
                screen.demo = None;
                screen.pieces = None;
                screen.tab = Tab::Tutorial;
                let setup = Setup::Practice { stage, only: false };
                game::begin(setup, &mut game, &mut jobs);
            }

            Action::Solve(method) => {
                let may_solve = game.accepts_turns() && !coach.is_guiding();
                if may_solve && !puzzle.cube.is_solved() {
                    coach.stop();
                    playback.clear();
                    // Stop and a new request can arrive before the next job poll.
                    *jobs = Jobs::default();
                    game::solve(method, &mut game, &puzzle, &time);
                }
            }
            Action::Hint => {
                if coach.is_active() {
                    coach.show_step();
                } else if game.accepts_turns() && !puzzle.cube.is_solved() {
                    playback.clear();
                    game.assisted = true;
                    coach.start_hint();
                }
            }
            Action::ShowStep => coach.show_step(),
            Action::Replan => coach.replan(),
            Action::Undo => game.undo(&mut puzzle),
            Action::Reset => {
                coach.stop();
                screen.demo = None;
                game.reset(&mut puzzle, &mut playback, Cube::solved());
            }
            Action::Stop => {
                let guided = coach.is_guiding();
                coach.stop();
                playback.clear();
                puzzle.stop_queue();
                screen.demo = None;
                if guided
                    || matches!(
                        game.phase,
                        Phase::Preparing | Phase::Mixing | Phase::Computing | Phase::Computer
                    )
                {
                    game.abandon();
                }
            }

            Action::PlayPause => {
                if playback.is_finished() {
                    if let (Some(sequence), Some(topic)) = (screen.demo, screen.topic) {
                        let yellow_up = crate::lessons::TOPICS[topic].yellow_up;
                        demo(sequence, yellow_up, &mut game, &mut puzzle, &mut playback);
                    }
                } else {
                    playback.playing = !playback.playing;
                    // A solve that was paused is not a time to compare.
                    game.assisted = true;
                }
            }
            Action::Forward | Action::Back => {
                game.assisted = true;
                playback.playing = false;
                if puzzle.is_idle() {
                    if action == Action::Forward {
                        playback.step_forward(&mut puzzle);
                    } else if playback.can_step_back() {
                        playback.step_back(&mut puzzle);
                        if matches!(game.phase, Phase::Done(_)) {
                            game.phase = Phase::Computer;
                        }
                    }
                }
            }

            Action::Speed(speed) => {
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
            Action::Turn(turn) => {
                if game.accepts_turns() {
                    puzzle.push(turn, By::Player);
                }
            }
            Action::Demo { sequence, yellow_up } => {
                coach.stop();
                screen.demo = Some(sequence);
                screen.pieces = None;
                demo(sequence, yellow_up, &mut game, &mut puzzle, &mut playback);
            }
            Action::Board(board) => screen.board = board,
            Action::About(open) => {
                screen.about = open;
                screen.copied = None;
            }
            Action::CopyReport => screen.copied = Some(facts.copy_report(&mut clipboard)),
        }
        if !matches!(action, Action::Turn(_) | Action::Undo | Action::Forward | Action::Back) {
            sounds.write(Sound::Tap);
        }
    }
}

/// Plays a sequence from the position it solves.
fn demo(
    sequence: &str,
    yellow_up: bool,
    game: &mut Game,
    puzzle: &mut Puzzle,
    playback: &mut Playback,
) {
    let turns = parse_sequence(sequence).expect("demos are valid");
    let mut cube = Cube::solved();
    if yellow_up {
        cube = method::yellow_up(&cube);
    }
    cube.apply_all(&inverse_sequence(&turns));
    game.reset(puzzle, playback, cube);
    playback.load_turns(turns, true);
}

/// Lights up what the current explanation is about.
pub fn point_out(
    screen: Res<Screen>,
    coach: Res<Coach>,
    playback: Res<Playback>,
    mut highlight: ResMut<Highlight>,
) {
    if !(screen.is_changed() || coach.is_changed() || playback.is_changed()) {
        return;
    }
    let mut next = Highlight::default();
    if coach.is_active() {
        next.show_step(&coach.focus);
    } else if playback.is_loaded() && !playback.is_finished() {
        if let Some((_, group)) = playback.current() {
            next.show_step(&group.focus);
        }
    } else if let (Tab::Learn, Some(pieces)) = (screen.tab, screen.pieces) {
        let sides = match pieces {
            Pieces::Centers => 1,
            Pieces::Edges => 2,
            Pieces::Corners => 3,
        };
        let cells: Vec<Vec3i> = Cube::solved()
            .cubies()
            .iter()
            .map(cube::Cubie::home)
            .filter(|home| home.iter().filter(|c| **c != 0).count() == sides)
            .collect();
        next.show(&cells);
    }
    highlight.set_if_neq(next);
}

/// Explanations say "in front" and "on the right", so the cube must not be left
/// lying the other way round while one is on screen.
pub fn hold_still(
    screen: Res<Screen>,
    coach: Res<Coach>,
    playback: Res<Playback>,
    game: Res<Game>,
    mut view: ResMut<View>,
) {
    let explaining = coach.is_active()
        || (playback.is_loaded() && game.phase == Phase::Idle)
        || (matches!(screen.tab, Tab::Learn | Tab::Tutorial) && !game.clock_runs());
    if !explaining {
        if view.home.is_some() {
            view.home = None;
        }
        return;
    }
    let home =
        if coach.is_active() && coach.finished.is_none() { coach.side() } else { View::RIGHT };
    if view.home != Some(home) {
        view.home = Some(home);
        view.look(home);
    }
}

pub fn next_chapter(finished: Finished) -> Option<usize> {
    let next = match finished {
        Finished::Chapter(chapter) => chapter + 1,
        Finished::Stage(stage) => crate::lessons::chapter_of(stage) + 1,
        Finished::Cube => return None,
    };
    (next < CHAPTER_COUNT).then_some(next)
}
