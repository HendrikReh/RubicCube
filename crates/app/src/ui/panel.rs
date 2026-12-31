//! The panel on the right: Play, My Cube, Learn, Tutorial and Scores.
//!
//! The tab bar, notice, footer and current page have independent cache keys.
//! The scroll container survives every change.

mod model;
use model::{Activity, Badge, CoachCard, Instructions, Learn, Page, Play, ScorePage, Tutorial};

use super::widgets::*;
use crate::actions::{Action, Screen, Tab, next_chapter};
use crate::coach::{Coach, Finished, Mode};
use crate::game::{Game, Method, Outcome, Setup};
use crate::lessons::{Block, Pieces, TOPICS};
use crate::my_cube::Workspace;
use crate::playback::Playback;
use crate::puzzle::Puzzle;
use crate::save::{
    Board, Entry, Save, Solver, Speed, Status, format_date, format_elapsed, format_time,
};
use crate::theme;
use bevy::prelude::*;
use cube::method::Stage;
use cube::{Cube, Face, Turn, patterns};
use gameplay::{ChapterId, ComputerTimes, PaceClass, Scores, Unit};

#[derive(Component)]
pub struct Tabs;

#[derive(Component)]
pub struct Content;

#[derive(Component)]
pub struct Notice;

#[derive(Component)]
pub struct Footer;

pub fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(0),
            top: px(0),
            bottom: px(0),
            width: px(theme::PANEL_WIDTH),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(theme::PANEL),
        children![
            (
                Tabs,
                Node {
                    padding: UiRect { left: px(12), right: px(12), top: px(12), bottom: px(0) },
                    border: UiRect::bottom(px(1)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BorderColor::all(theme::LINE),
            ),
            (Notice, Node { flex_shrink: 0.0, ..default() }),
            (
                Content,
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    row_gap: px(12),
                    padding: UiRect::all(px(20)),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollPosition::default(),
            ),
            (
                Footer,
                Node {
                    padding: UiRect::axes(px(12), px(8)),
                    border: UiRect::top(px(1)),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                BorderColor::all(theme::LINE),
            ),
        ],
    ));
}

/// Persistent roots keep scroll state and unaffected button entities alive.
#[derive(Default)]
pub struct Panel {
    tab: Option<Tab>,
    notice: Option<(Status, bool)>,
    /// Whether the sound is on, and whether there is a cube to reset.
    footer: Option<(bool, bool)>,
    page: Option<Page>,
    instructions: Instructions,
}

pub fn rebuild(
    mut commands: Commands,
    (screen, game, coach, playback, puzzle, save, workspace): (
        Res<Screen>,
        Res<Game>,
        Res<Coach>,
        Res<Playback>,
        Res<Puzzle>,
        Res<Save>,
        Res<Workspace>,
    ),
    tabs: Single<Entity, With<Tabs>>,
    notice: Single<Entity, With<Notice>>,
    content: Single<(Entity, &mut ScrollPosition), With<Content>>,
    footer: Single<Entity, With<Footer>>,
    mut last: Local<Panel>,
) {
    if last.page.is_some()
        && !(screen.is_changed()
            || game.is_changed()
            || coach.is_changed()
            || playback.is_changed()
            || puzzle.is_changed()
            || save.is_changed()
            || workspace.is_changed())
    {
        return;
    }
    if last.tab != Some(screen.tab) {
        commands.entity(*tabs).despawn_children().with_children(|p| draw_tabs(p, screen.tab));
        last.tab = Some(screen.tab);
    }
    let status =
        (save.status, save.unsaved && !matches!(save.status, Status::Ready | Status::Failed));
    if last.notice != Some(status) {
        commands.entity(*notice).despawn_children().with_children(|p| draw_notice(p, status));
        last.notice = Some(status);
    }
    let footer_state = (save.settings.sound, screen.tab != Tab::MyCube);
    if last.footer != Some(footer_state) {
        commands.entity(*footer).despawn_children().with_children(|p| {
            let label = if save.settings.sound { "Sound is on" } else { "Sound is off" };
            button(p, label, Action::ToggleSound, Style::Quiet);
            button(p, "About", Action::About(true), Style::Quiet);
            if footer_state.1 {
                button(p, "Solved cube", Action::Reset, Style::Quiet);
            }
        });
        last.footer = Some(footer_state);
    }

    // A clock tick changes Game. Learn and Scores can ignore all gameplay activity.
    if !save.is_changed() {
        match (&last.page, screen.tab) {
            (Some(Page::Scores(s)), Tab::Scores) if s.board == screen.board => return,
            (Some(Page::Learn(_)), Tab::Learn) if !screen.is_changed() => return,
            (Some(Page::MyCube(_)), Tab::MyCube) if !workspace.is_changed() => return,
            _ => {}
        }
    }
    let page = Page::new(&screen, &game, &coach, &playback, &puzzle, &save, &workspace);
    let (heading, text) = page.instructions(&coach, &playback);
    if !last.instructions.update(heading, text) && last.page.as_ref() == Some(&page) {
        return;
    }
    #[cfg(feature = "profiling")]
    crate::profile::rebuild();
    let (content, mut scroll) = content.into_inner();
    if !last.page.as_ref().is_some_and(|previous| previous.same_location(&page)) {
        scroll.y = 0.0;
    }
    commands.entity(content).despawn_children().with_children(|p| match &page {
        Page::Play(play) => {
            let board = play.setup.board().and_then(|id| save.board(id.key()));
            draw_play(p, play, &last.instructions, board);
        }
        Page::MyCube(page) => super::my_cube::draw(p, page),
        Page::Learn(learn) => draw_learn(p, learn),
        Page::Tutorial(tutorial) => draw_tutorial(p, tutorial, &last.instructions),
        Page::Scores(scores) => {
            let key = scores.board.key();
            draw_scores(p, scores, save.previous.get(key), save.legacy.get(key));
        }
    });
    last.page = Some(page);
}

fn draw_notice(parent: &mut ChildSpawnerCommands, (status, unsaved): (Status, bool)) {
    use crate::save::Problem;
    let message = match status {
        Status::Ready => return,
        Status::ReadOnly(Problem::Locked) => {
            "Read-only while another copy owns the save. Close both and reopen one to save again."
        }
        Status::ReadOnly(Problem::Unsupported) => {
            "Read-only. This save needs a different version of RubicCube. Open it with a compatible version."
        }
        Status::ReadOnly(Problem::Recovery) => {
            "Read-only. The damaged save could not be moved safely. Copy the save folder before restoring a backup."
        }
        Status::ReadOnly(Problem::Changed) => {
            "Read-only. Your save changed elsewhere. Check the other copy before reopening."
        }
        Status::ReadOnly(_) => "Read-only. Check access to the save folder and reopen the app.",
        Status::Recovered => {
            "Your damaged save was kept separately. No usable backup was found. New scores start here."
        }
        Status::Restored => "Loaded a backup of your save. Check your scores before continuing.",
        Status::Failed => {
            "Changes are unsaved. Check free space and folder permissions, then retry before quitting."
        }
    };
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::axes(px(16), px(10)),
                width: percent(100),
                ..default()
            },
            BackgroundColor(theme::CARD),
        ))
        .with_children(|p| {
            text(p, message);
            if status == Status::Failed {
                button(p, "Retry save", Action::RetrySave, Style::Raised);
            } else if unsaved {
                note(p, "Your unsaved changes will be lost when you quit.");
            }
        });
}

fn draw_tabs(parent: &mut ChildSpawnerCommands, current: Tab) {
    for (tab, label) in Tab::ALL {
        let selected = tab == current;
        parent
            .spawn((
                button_base(Action::Tab(tab), Style::Quiet),
                Node {
                    flex_grow: 1.0,
                    padding: UiRect { top: px(9), bottom: px(10), ..default() },
                    border: UiRect::bottom(px(3)),
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::top(px(8)),
                    ..default()
                },
                BorderColor::all(if selected { theme::ACCENT } else { Color::NONE }),
            ))
            .with_child((
                Text::new(label),
                theme::font(15.0, if selected { 700 } else { 600 }),
                TextColor(if selected { theme::TEXT } else { theme::MUTED }),
                Pickable::IGNORE,
            ));
    }
}

fn title(parent: &mut ChildSpawnerCommands, text: &str) {
    parent.spawn((Text::new(text), theme::title()));
}

/// Starts a new part of the page.
pub fn heading(parent: &mut ChildSpawnerCommands, text: &str) {
    parent.spawn((
        Text::new(text),
        theme::heading(),
        Node { margin: UiRect::top(px(8)), ..default() },
    ));
}

pub fn text(parent: &mut ChildSpawnerCommands, text: &str) {
    parent.spawn((Text::new(text), theme::body()));
}

pub fn note(parent: &mut ChildSpawnerCommands, text: &str) {
    parent.spawn((Text::new(text), theme::note()));
}

// --- Play --------------------------------------------------------------------

fn draw_play(
    parent: &mut ChildSpawnerCommands,
    shown: &Play,
    instructions: &Instructions,
    board: Option<&Scores>,
) {
    if let Some(coach) = &shown.coach {
        draw_coach(parent, coach, instructions);
    } else {
        match &shown.activity {
            Activity::Done(outcome) => draw_outcome(parent, outcome, shown.setup, board),
            Activity::Computer => draw_solution(parent, shown, instructions),
            _ => {}
        }
    }

    heading(parent, "Set up a cube");
    // Only one thing at a time should ask for attention.
    let offered_above =
        matches!(shown.activity, Activity::Done(_)) && shown.setup.board().is_some();
    let fresh = matches!(shown.activity, Activity::Free | Activity::Done(_)) && !offered_above;
    let random = if fresh && shown.coach.is_none() { Style::Primary } else { Style::Normal };
    button(parent, "Random cube", Action::Setup(Setup::Random), random);
    note(parent, "Or start from a pattern:");
    parent
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(3, 1.0),
            column_gap: px(8),
            row_gap: px(8),
            ..default()
        })
        .with_children(|grid| {
            for pattern in &patterns::PATTERNS {
                let selected = shown.setup == Setup::Pattern(pattern);
                draw_pattern(grid, pattern, selected);
            }
        });

    heading(parent, "Solve it yourself");
    note(parent, "Drag a tile to turn its layer, or press R, L, U, D, F or B.");
    row(parent, |p| {
        let hint = shown.can_hint;
        button_if(p, "Hint", Action::Hint, Style::Normal, hint);
        button_if(p, "Undo", Action::Undo, Style::Normal, shown.can_undo);
        let (label, style) = if shown.inspection {
            ("Inspection on", Style::Selected)
        } else {
            ("Inspection off", Style::Normal)
        };
        button(p, label, Action::ToggleInspection, style);
    });

    heading(parent, "Let the computer solve it");
    row(parent, |p| {
        let enabled = shown.can_solve;
        button_if(p, "Short solution", Action::Solve(Method::Shortest), Style::Normal, enabled);
        button_if(p, "Layer by layer", Action::Solve(Method::LayerByLayer), Style::Normal, enabled);
    });
    draw_speed(parent, shown.speed);
}

fn draw_speed(parent: &mut ChildSpawnerCommands, current: Speed) {
    row(parent, |p| {
        for speed in Speed::ALL {
            let style = if speed == current { Style::Selected } else { Style::Normal };
            button(p, speed.label(), Action::Speed(speed), style);
        }
    });
}

/// A button with a small picture of the pattern's front side.
fn draw_pattern(
    parent: &mut ChildSpawnerCommands,
    pattern: &'static patterns::Pattern,
    selected: bool,
) {
    let cube = Cube::from_sequence(&pattern.turns());
    let style = if selected { Style::Selected } else { Style::Normal };
    parent
        .spawn((
            button_base(Action::Setup(Setup::Pattern(pattern)), style),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4),
                padding: UiRect { top: px(7), bottom: px(5), ..default() },
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
        ))
        .with_children(|button| {
            button
                .spawn((
                    Node {
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::px(3, 9.0),
                        grid_template_rows: RepeatedGridTrack::px(3, 9.0),
                        column_gap: px(2),
                        row_gap: px(2),
                        padding: UiRect::all(px(3)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(theme::PLASTIC),
                    Pickable::IGNORE,
                ))
                .with_children(|face| {
                    for i in 0..9 {
                        let color =
                            cube.facelet(Face::F, i / 3, i % 3).expect("three-by-three grid");
                        face.spawn((
                            Node { border_radius: BorderRadius::all(px(2)), ..default() },
                            BackgroundColor(theme::sticker(color)),
                            Pickable::IGNORE,
                        ));
                    }
                });
            button.spawn((
                Text::new(pattern.name),
                theme::font(13.0, 500),
                TextColor(theme::TEXT),
                Pickable::IGNORE,
            ));
        });
}

fn draw_outcome(
    parent: &mut ChildSpawnerCommands,
    outcome: &Outcome,
    setup: Setup,
    board: Option<&Scores>,
) {
    card(parent, |p| {
        let headline = match (outcome.solver, outcome.place) {
            (Solver::Human, Some(1)) => "New best time!",
            (Solver::Human, _) => "Solved!",
            _ => "The computer is done",
        };
        title(p, headline);
        let result = format!(
            "{} with {} moves",
            crate::save::format_elapsed(outcome.elapsed),
            outcome.moves
        );
        text(p, &result);
        if let Some(times) = outcome.computer {
            note(p, &format!("{} · {}", pace(times.speed), breakdown(times)));
            if times.speed == PaceClass::Mixed && outcome.exclusion.is_none() {
                note(p, "Mixed speed · outside the rankings.");
            }
        }
        if let Some(reason) = outcome.exclusion {
            note(p, reason);
        } else if let Some(board) = board.filter(|_| outcome.solver == Solver::Human) {
            draw_averages(
                p,
                board.human().first().map(|e| e.elapsed),
                [board.average_of(5), board.average_of(12)],
            );
        }
        if let Some(best) = board.and_then(|b| b.human().first())
            && outcome.solver != Solver::Human
        {
            note(p, &format!("Your best here is {}.", format_elapsed(best.elapsed)));
        }
        if setup.board().is_some() {
            row(p, |p| {
                let again = if setup == Setup::Random { "Next cube" } else { "Again" };
                button(p, again, Action::Setup(setup), Style::Primary);
                button(p, "High scores", Action::Tab(Tab::Scores), Style::Quiet);
            });
        }
    });
}

fn draw_averages(
    parent: &mut ChildSpawnerCommands,
    best: Option<std::time::Duration>,
    averages: [Option<std::time::Duration>; 2],
) {
    let time = |t: Option<std::time::Duration>| t.map_or("not yet".to_owned(), format_elapsed);
    parent
        .spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() })
        .with_children(|p| {
            for (label, value) in
                [("Best", best), ("Average of 5", averages[0]), ("Average of 12", averages[1])]
            {
                p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(
                    |p| {
                        note(p, label);
                        p.spawn((Text::new(time(value)), theme::heading()));
                    },
                );
            }
        });
}

fn draw_solution(parent: &mut ChildSpawnerCommands, shown: &Play, instructions: &Instructions) {
    card(parent, |p| {
        if instructions.text.is_empty() {
            title(p, "The computer is solving");
        } else {
            p.spawn((Text::new(&instructions.heading), theme::heading()));
            text(p, &instructions.text);
        }
        if let Some((turns, micros)) = shown.solution {
            let thinking = if micros < 1000 {
                "less than a thousandth of a second".to_owned()
            } else {
                format!("{:.2} seconds", micros as f64 / 1e6)
            };
            let unit = if turns == 1 { "turn" } else { "turns" };
            note(p, &format!("{turns} {unit}, found in {thinking}."));
        }
        button(p, "Stop", Action::Stop, Style::Raised);
    });
}

// --- Coach -------------------------------------------------------------------

fn draw_coach(parent: &mut ChildSpawnerCommands, coach: &CoachCard, instructions: &Instructions) {
    if let Some(finished) = coach.finished {
        return draw_coach_finished(parent, finished);
    }
    card(parent, |p| {
        if !instructions.heading.is_empty() {
            p.spawn((
                Text::new(&instructions.heading),
                theme::font(15.0, 700),
                TextColor(theme::GOOD),
            ));
        }
        let name = match (coach.mode, coach.stage) {
            (Mode::Lesson { chapter, .. }, _) => chapter.title().to_owned(),
            (_, Some(stage)) => format!("Stage {}: {}", stage.number(), stage.title()),
            _ => String::new(),
        };
        p.spawn((Text::new(name), theme::heading()));
        text(p, &instructions.text);
        if let Some(turn) = coach.take_back {
            p.spawn((
                Text::new(format!(
                    "That turn was not part of this step. Take it back with {turn}."
                )),
                theme::font(15.0, 600),
                TextColor(theme::BAD),
            ));
        }
        row(p, |p| {
            if coach.has_turns {
                let label = if coach.showing { "Watch the cube" } else { "Show me" };
                button_if(p, label, Action::ShowStep, Style::Primary, coach.can_show);
            }
            if coach.can_replan {
                button(p, "Go on from here", Action::Replan, Style::Quiet);
            }
            let stop = if coach.mode == Mode::Hint { "Hide hint" } else { "Stop" };
            button(p, stop, Action::Stop, Style::Quiet);
        });
    });
}

fn draw_coach_finished(parent: &mut ChildSpawnerCommands, finished: Finished) {
    card(parent, |p| match finished {
        Finished::Cube => {
            title(p, "You solved the cube!");
            text(
                p,
                "That is the whole method. Do it a few more times with the coach, then try \
                     one on your own in the Play tab. The Hint button is there if you get stuck.",
            );
            row(p, |p| {
                let cross = Action::Chapter(ChapterId::for_stage(Stage::WhiteCross));
                button(p, "Another one", cross, Style::Primary);
                button(p, "Go to Play", Action::Setup(Setup::Random), Style::Raised);
            });
        }
        Finished::Stage(stage) => {
            title(p, &format!("{} done", stage.title()));
            text(p, "Do it again until you no longer need the coach, or go on.");
            row(p, |p| {
                let again = Setup::Practice { stage, only: true };
                button(p, "Once more", Action::Setup(again), Style::Raised);
                if let Some(stage) = next_chapter(finished).and_then(ChapterId::stage) {
                    let practice = Setup::Practice { stage, only: true };
                    button(p, "Next stage", Action::Setup(practice), Style::Primary);
                }
            });
        }
        Finished::Chapter(chapter) => {
            title(p, &format!("{}: done", chapter.title()));
            if let Some(next) = next_chapter(finished) {
                let label = format!("Next: {}", next.title());
                button(p, &label, Action::Chapter(next), Style::Primary);
            }
        }
    });
}

// --- Tutorial ----------------------------------------------------------------

fn draw_tutorial(parent: &mut ChildSpawnerCommands, shown: &Tutorial, instructions: &Instructions) {
    let coaching = shown.coach.as_ref();
    if let Some(coach) = coaching {
        draw_coach(parent, coach, instructions);
    } else if shown.busy {
        card(parent, |p| {
            text(p, "Mixing up a cube for you.");
        });
    } else {
        title(parent, "Your first solve");
        text(
            parent,
            "Ten short chapters, from the first turn to a solved cube. The coach watches your \
             turns, lights up the pieces you need and tells you when something went wrong.",
        );
        let next = shown.next;
        let chapter = next.unwrap_or(ChapterId::for_stage(Stage::WhiteCross));
        let label = match next {
            None => "Solve another cube with the coach".to_owned(),
            Some(id) if shown.badge(Unit::Chapter(id)) == Badge::Started => {
                format!("Continue: {}", id.title())
            }
            Some(_)
                if ChapterId::ALL
                    .into_iter()
                    .all(|id| shown.badge(Unit::Chapter(id)) == Badge::Available) =>
            {
                "Start".to_owned()
            }
            Some(id) => format!("Go on with: {}", id.title()),
        };
        button(parent, &label, Action::Chapter(chapter), Style::Primary);
    }

    let current = coaching.and_then(|coach| match coach.mode {
        Mode::Lesson { chapter, .. } => Some(Unit::Chapter(chapter)),
        Mode::Solve { until: Some(stage) } => Some(Unit::Practice(stage)),
        _ => coach.stage.map(|stage| Unit::Chapter(ChapterId::for_stage(stage))),
    });
    let working = coaching.is_some_and(|coach| coach.finished.is_none());
    heading(parent, "Chapters");
    if shown.earlier_chapters > 0 {
        note(
            parent,
            &format!(
                "Earlier versions marked chapters through {} as finished. They did not track individual results.",
                shown.earlier_chapters
            ),
        );
    }
    let list = |parent: &mut ChildSpawnerCommands, practice: bool| {
        parent
            .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() })
            .with_children(|list| {
                for unit in Unit::all().filter(|u| matches!(u, Unit::Practice(_)) == practice) {
                    let (title, action) = match unit {
                        Unit::Chapter(id) => {
                            (format!("{}. {}", id.index() + 1, id.title()), Action::Chapter(id))
                        }
                        Unit::Practice(stage) => (
                            stage.title().to_owned(),
                            Action::Setup(Setup::Practice { stage, only: true }),
                        ),
                    };
                    let selected = current == Some(unit);
                    let style = if selected { Style::Selected } else { Style::Quiet };
                    list.spawn((
                        button_base(action, style),
                        Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(px(12), px(8)),
                            border_radius: BorderRadius::all(px(10)),
                            ..default()
                        },
                    ))
                    .with_children(|line| {
                        line.spawn((
                            Text::new(title),
                            theme::font(15.0, if selected { 700 } else { 500 }),
                            TextColor(theme::TEXT),
                            Pickable::IGNORE,
                        ));
                        let (label, color) = if selected && working {
                            ("Now", theme::ACCENT)
                        } else {
                            achievement_label(shown.badge(unit))
                        };
                        line.spawn((
                            Text::new(label),
                            theme::font(13.0, 700),
                            TextColor(color),
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
    };
    list(parent, false);
    heading(parent, "Practice");
    note(parent, "Try one stage at a time. Practice results are separate from chapters.");
    list(parent, true);
}

fn achievement_label(result: Badge) -> (&'static str, Color) {
    match result {
        Badge::Available => ("", theme::MUTED),
        Badge::Started => ("Started", theme::MUTED),
        Badge::Assisted => ("With help", theme::ACCENT),
        Badge::Independent => ("Independent", theme::GOOD),
    }
}

// --- Learn -------------------------------------------------------------------

fn draw_learn(parent: &mut ChildSpawnerCommands, shown: &Learn) {
    let Some(id) = shown.topic else {
        title(parent, "Learn");
        text(
            parent,
            "Look things up and try them on the cube. For a guided start, open the Tutorial.",
        );
        for topic in &TOPICS {
            parent
                .spawn((
                    button_base(Action::Topic(Some(topic.id)), Style::Normal),
                    Node {
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(px(14), px(9)),
                        border_radius: BorderRadius::all(px(10)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ))
                .with_children(|p| {
                    p.spawn((Text::new(topic.title), theme::heading(), Pickable::IGNORE));
                    p.spawn((Text::new(topic.summary), theme::note(), Pickable::IGNORE));
                });
        }
        return;
    };

    let topic = id.topic();
    parent.spawn(Node { margin: UiRect::left(px(-14)), ..default() }).with_children(|p| {
        p.spawn((
            button_base(Action::Topic(None), Style::Quiet),
            button_layout(),
            children![(
                Text::new("All topics"),
                theme::font(14.0, 600),
                TextColor(theme::MUTED),
                Pickable::IGNORE,
            )],
        ));
    });
    title(parent, topic.title);
    for block in topic.blocks {
        match block {
            Block::Text(content) => text(parent, content),
            Block::Heading(content) => heading(parent, content),
            Block::PieceButtons => row(parent, |p| {
                for (label, pieces) in [
                    ("Centres", Pieces::Centers),
                    ("Edges", Pieces::Edges),
                    ("Corners", Pieces::Corners),
                ] {
                    let on = shown.pieces == Some(pieces);
                    let style = if on { Style::Selected } else { Style::Normal };
                    button(p, label, Action::Pieces(pieces), style);
                }
            }),
            Block::TurnButtons => draw_turn_buttons(parent),
            Block::Demo { name, sequence, text, .. } => {
                draw_demo(parent, name, sequence, text, topic.yellow_up);
            }
            Block::Practice(stage) => {
                let result = shown.practice[stage.number() - 1];
                if result != Badge::Available {
                    note(parent, &format!("Practice · {}", achievement_label(result).0));
                }
                let practice = Setup::Practice { stage: *stage, only: true };
                button(parent, "Practise this stage", Action::Setup(practice), Style::Primary);
            }
            Block::Keys(keys) => draw_keys(parent, keys),
        }
    }
    if let Some(speed) = shown.speed {
        note(parent, "Speed of the demonstrations:");
        draw_speed(parent, speed);
    }
}

fn draw_turn_buttons(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(6, 1.0),
            column_gap: px(6),
            row_gap: px(6),
            ..default()
        })
        .with_children(|grid| {
            for suffix in ["", "'", "2"] {
                for symbol in ["R", "L", "U", "D", "F", "B"] {
                    turn_button(grid, &format!("{symbol}{suffix}"));
                }
            }
            for name in ["M", "E", "S", "x", "y", "z"] {
                turn_button(grid, name);
            }
        });
}

fn turn_button(parent: &mut ChildSpawnerCommands, name: &str) {
    let turn: Turn = name.parse().expect("valid turn");
    button(parent, name, Action::Turn(turn), Style::Normal);
}

fn draw_demo(
    parent: &mut ChildSpawnerCommands,
    name: &str,
    sequence: &'static str,
    explanation: &str,
    yellow_up: bool,
) {
    card(parent, |p| {
        p.spawn((Text::new(name), theme::heading()));
        p.spawn((Text::new(sequence), theme::font(18.0, 700), TextColor(theme::ACCENT)));
        text(p, explanation);
        button(p, "Show it on the cube", Action::Demo { sequence, yellow_up }, Style::Raised);
    });
}

fn draw_keys(parent: &mut ChildSpawnerCommands, keys: &[(&str, &str)]) {
    parent
        .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() })
        .with_children(|p| {
            for (key, meaning) in keys {
                p.spawn(Node { column_gap: px(12), ..default() }).with_children(|p| {
                    p.spawn((
                        Text::new(*key),
                        theme::font(15.0, 700),
                        TextColor(theme::TEXT),
                        Node { width: px(158), flex_shrink: 0.0, ..default() },
                    ));
                    p.spawn((Text::new(*meaning), theme::body()));
                });
            }
        });
}

// --- Scores ------------------------------------------------------------------

fn draw_scores(
    parent: &mut ChildSpawnerCommands,
    shown: &ScorePage,
    previous: Option<&Board>,
    imported: Option<&Board>,
) {
    let current = shown.board.key();
    title(parent, "High scores");
    parent
        .spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), ..default() })
        .with_children(|p| {
            let patterns = patterns::PATTERNS
                .iter()
                .zip(shown.patterns)
                .filter(|(_, visible)| *visible)
                .map(|(p, _)| (p.id, p.name));
            for (id, name) in std::iter::once(("random", "Random cube")).chain(patterns) {
                let style = if id == current { Style::Selected } else { Style::Normal };
                p.spawn((
                    button_base(
                        Action::Board(gameplay::BoardId::parse(id).expect("known board")),
                        style,
                    ),
                    Node { padding: UiRect::axes(px(12), px(7)), ..button_layout() },
                    children![(
                        Text::new(name),
                        theme::font(14.0, 600),
                        TextColor(theme::TEXT),
                        Pickable::IGNORE,
                    )],
                ));
            }
        });

    heading(parent, "You · Verified");
    if shown.human.is_empty() {
        text(parent, "No verified times yet. Set up this cube and solve it without help.");
        let setup = patterns::by_id(current).map_or(Setup::Random, Setup::Pattern);
        button(parent, "Set it up", Action::Setup(setup), Style::Primary);
    } else {
        card(parent, |p| draw_averages(p, shown.human.first().map(|e| e.elapsed), shown.averages));
        draw_rows(
            parent,
            shown
                .human
                .iter()
                .map(|score| (format_elapsed(score.elapsed), score.moves, format_date(score.at))),
        );
    }
    if !shown.computer.is_empty() {
        heading(parent, "Computer · Verified");
    }
    for runs in shown.computer.chunk_by(|a, b| a.group() == b.group()) {
        let (method, speed) = runs[0].group();
        let method = match method {
            Method::Shortest => "Short solution",
            Method::LayerByLayer => "Layer by layer",
        };
        heading(parent, &format!("{} · {}", method, pace(speed)));
        if speed == PaceClass::Mixed {
            note(parent, "Speed changed during these solves. Newest first, unranked.");
        }
        for (index, run) in runs.iter().enumerate() {
            let prefix =
                if speed == PaceClass::Mixed { String::new() } else { format!("{}.  ", index + 1) };
            let score = run.result;
            card(parent, |p| {
                text(
                    p,
                    &format!(
                        "{prefix}{} total · {} moves",
                        format_elapsed(score.elapsed),
                        score.moves
                    ),
                );
                note(p, &breakdown(run.times));
                note(p, &format_date(score.at));
            });
        }
    }
    if previous.is_some() || imported.is_some() {
        heading(parent, "Earlier scores");
        note(parent, "These results stay separate from verified rankings and averages.");
    }
    for (group, old) in [("Version 2", previous), ("Original", imported)] {
        let Some(old) = old else { continue };
        if !old.human.is_empty() || !old.recent.is_empty() {
            heading(parent, &format!("{group} · You"));
            let average =
                |count| old.average_of(count).map_or_else(|| "not yet".to_owned(), format_time);
            note(
                parent,
                &format!("Average of 5  {}    Average of 12  {}", average(5), average(12)),
            );
            draw_earlier(parent, &old.human);
        }
        if !old.computer.is_empty() {
            heading(parent, &format!("{group} · Computer"));
            draw_earlier(parent, &old.computer);
        }
    }
}

fn draw_earlier(parent: &mut ChildSpawnerCommands, entries: &[Entry]) {
    draw_rows(
        parent,
        entries.iter().map(|entry| {
            let last = match entry.solver {
                Solver::Human => format_date(entry.at),
                Solver::Shortest => "Short solution".to_owned(),
                Solver::LayerByLayer => "Layers".to_owned(),
            };
            (format_time(entry.seconds), entry.moves, last)
        }),
    );
}

fn pace(speed: PaceClass) -> &'static str {
    match speed {
        PaceClass::Slow => "Slow",
        PaceClass::Normal => "Normal",
        PaceClass::Fast => "Fast",
        PaceClass::Mixed => "Mixed",
    }
}

fn breakdown(times: ComputerTimes) -> String {
    format!(
        "Search {}  ·  Playback {}",
        format_elapsed(times.search),
        format_elapsed(times.playback)
    )
}

fn draw_rows(
    parent: &mut ChildSpawnerCommands,
    entries: impl Iterator<Item = (String, u32, String)>,
) {
    let cell = |p: &mut ChildSpawnerCommands, value: String, strong: bool, grow: f32| {
        p.spawn((
            Text::new(value),
            theme::font(14.0, if strong { 700 } else { 500 }),
            TextColor(if strong { theme::TEXT } else { theme::MUTED }),
            TextLayout::no_wrap(),
            Node { flex_grow: grow, flex_basis: px(0), ..default() },
        ));
    };
    parent
        .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(7), ..default() })
        .with_children(|table| {
            for (i, (time, moves, last)) in entries.enumerate() {
                table.spawn(Node { column_gap: px(10), ..default() }).with_children(|p| {
                    cell(p, format!("{}", i + 1), false, 0.35);
                    cell(p, time, true, 1.1);
                    cell(p, format!("{moves} moves"), false, 1.3);
                    cell(p, last, false, 1.5);
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::Problem;
    use gameplay::Progress;

    fn panel_app() -> App {
        let mut app = App::new();
        app.init_resource::<Screen>()
            .init_resource::<Game>()
            .init_resource::<Coach>()
            .init_resource::<Playback>()
            .init_resource::<Puzzle>()
            .init_resource::<Save>()
            .init_resource::<Workspace>()
            .add_systems(Startup, spawn)
            .add_systems(Update, rebuild);
        app
    }

    fn first_child<T: Component>(world: &mut World) -> Entity {
        world.query_filtered::<&Children, With<T>>().single(world).unwrap()[0]
    }

    #[test]
    fn panel_replacements_are_local_and_ready_in_the_same_frame() {
        use super::super::about::{self, Dialog, Facts};
        use crate::lessons::TopicId;
        let mut app = panel_app();
        app.init_resource::<Facts>().add_systems(Update, about::toggle);
        app.world_mut().resource_mut::<Save>().status = Status::Recovered;
        let frame = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let about = world.resource::<Screen>().about;
            assert_eq!(world.query::<&Dialog>().iter(world).count(), usize::from(about));
            [
                first_child::<Tabs>(world),
                first_child::<Notice>(world),
                first_child::<Content>(world),
                first_child::<Footer>(world),
            ]
        };
        let mut previous = frame(&mut app);
        let mut replacements = [0; 4];
        let mut step = |change: fn(&mut World)| {
            change(app.world_mut());
            let next = frame(&mut app);
            for i in 0..4 {
                replacements[i] += usize::from(previous[i] != next[i]);
            }
            previous = next;
        };
        step(|w| w.resource_mut::<Screen>().about = true);
        step(|w| w.resource_mut::<Screen>().copied = Some(true));
        step(|w| w.resource_mut::<Screen>().about = false);
        step(|w| w.resource_mut::<Save>().settings.sound = false);
        step(|w| w.resource_mut::<Save>().status = Status::Restored);
        step(|w| w.resource_mut::<Save>().settings.inspection = true);
        step(|w| w.resource_mut::<Screen>().tab = Tab::Learn);
        step(|w| w.resource_mut::<Screen>().topic = Some(TopicId::Pieces));
        step(|w| w.resource_mut::<Screen>().pieces = Some(Pieces::Edges));
        step(|w| w.resource_mut::<Save>().settings.speed = Speed::Slow);
        step(|w| w.resource_mut::<Coach>().start_hint());
        assert_eq!(replacements, [1, 1, 4, 1], "tabs, notice, body, footer");
    }

    #[test]
    fn new_page_exists_before_ui_preparation_stacking_and_visibility() {
        use bevy::camera::visibility::VisibilitySystems;
        use bevy::input::mouse::MouseWheel;
        use bevy::picking::hover::HoverMap;
        use bevy::ui::UiSystems;

        // A final-frame assertion alone cannot detect an empty or stale page
        // during one of Bevy's three independent presentation stages.
        fn check(screen: Res<Screen>, page: Query<&Children, With<Content>>, labels: Query<&Text>) {
            let first = page.single().unwrap()[0];
            let expected = match screen.tab {
                Tab::Play => "Set up a cube",
                Tab::MyCube => "My Cube",
                Tab::Learn => "Learn",
                Tab::Tutorial => "Your first solve",
                Tab::Scores => "High scores",
            };
            assert_eq!(labels.get(first).unwrap().0, expected);
        }

        let mut app = App::new();
        app.init_resource::<Screen>()
            .init_resource::<Game>()
            .init_resource::<Coach>()
            .init_resource::<Playback>()
            .init_resource::<Puzzle>()
            .init_resource::<Save>()
            .init_resource::<Workspace>()
            .init_resource::<crate::my_cube::Reading>()
            .init_resource::<crate::view::View>()
            .init_resource::<Assets<Font>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<HoverMap>()
            .add_message::<MouseWheel>()
            .add_message::<bevy::window::WindowEvent>()
            .add_message::<bevy::window::RequestRedraw>()
            .add_message::<Action>()
            .add_plugins(crate::ui::UiPlugin)
            .add_systems(
                PostUpdate,
                (
                    check.in_set(UiSystems::Prepare),
                    check.in_set(UiSystems::Stack),
                    check.in_set(VisibilitySystems::VisibilityPropagate),
                ),
            );
        app.world_mut().spawn(Window::default());
        for (tab, _) in Tab::ALL {
            app.world_mut().resource_mut::<Screen>().tab = tab;
            app.update();
        }
    }

    #[test]
    fn the_visible_score_board_refreshes_on_a_new_result() {
        let mut app = panel_app();
        app.world_mut().resource_mut::<Screen>().tab = Tab::Scores;
        app.update();
        let result = gameplay::Completion {
            board: Some(gameplay::BoardId::RANDOM),
            method: None,
            elapsed: std::time::Duration::from_secs(31),
            moves: 13,
        };
        // Isolate a data-only change from a new notice or game phase.
        app.world_mut().resource_mut::<Save>().unsaved = true;
        app.update();
        app.world_mut().resource_mut::<Save>().record_completion(result, None, 1);
        app.update();
        let world = app.world_mut();
        assert!(world.query::<&Text>().iter(world).any(|t| t.0 == "31.00"));
    }

    #[test]
    fn solve_buttons_describe_the_methods_and_preserve_score_compatibility() {
        let mut app = panel_app();
        app.update();
        let world = app.world_mut();
        let labels: Vec<_> = world.query::<&Text>().iter(world).map(|t| t.0.as_str()).collect();
        assert!(labels.contains(&"Short solution"));
        assert!(labels.contains(&"Layer by layer"));
        assert!(!labels.contains(&"Shortest"));
        assert_eq!(serde_json::to_value(Solver::Shortest).unwrap(), "Shortest");
    }

    #[test]
    fn changing_chapters_reveals_the_new_goal() {
        let mut app = panel_app();
        app.world_mut().resource_mut::<Screen>().tab = Tab::Tutorial;
        app.world_mut()
            .resource_mut::<Coach>()
            .start_lesson(ChapterId::HandleTheCube, &Progress::default());
        app.update();
        let scroll = |world: &mut World| {
            world.query_filtered::<Entity, With<Content>>().single(world).unwrap()
        };
        let content = scroll(app.world_mut());
        app.world_mut().get_mut::<ScrollPosition>(content).unwrap().y = 420.;
        app.world_mut()
            .resource_mut::<Coach>()
            .start_lesson(ChapterId::ReadTheMoves, &Progress::default());
        app.update();
        assert_eq!(app.world().get::<ScrollPosition>(content).unwrap().y, 0.);
    }

    #[test]
    fn tutorial_panel_separates_progress_and_earlier_marks() {
        let mut app = panel_app();
        app.world_mut().resource_mut::<Screen>().tab = Tab::Tutorial;
        let mut labels = |data: &[u8]| {
            app.insert_resource(crate::save::example(data));
            app.update();
            let world = app.world_mut();
            world.query::<&Text>().iter(world).map(|t| t.0.as_str()).collect::<Vec<_>>().join("\n")
        };
        let old = labels(include_bytes!("../save/fixtures/version3.json"));
        assert!(old.contains("through 4"));
        assert!(!old.contains("Independent"));
        let current = labels(include_bytes!("../../../../art/screenshots/scores.json"));
        assert!(current.contains("Go on with: White corners"));
        assert!(current.contains("With help"));
        assert_eq!(current.matches("Independent").count(), 3);
        assert!(current.contains("Started"));
    }

    #[test]
    fn score_panel_separates_verified_configurations_legacy_and_empty_history() {
        let mut app = panel_app();
        let data = include_bytes!("../../../../art/screenshots/scores.json");
        let save = crate::save::example(data);
        app.insert_resource(save);
        app.world_mut().resource_mut::<Screen>().tab = Tab::Scores;
        let mut labels = |key| {
            app.world_mut().resource_mut::<Screen>().board = gameplay::BoardId::parse(key).unwrap();
            app.update();
            let world = app.world_mut();
            world.query::<&Text>().iter(world).map(|t| t.0.as_str()).collect::<Vec<_>>().join("\n")
        };
        let random = labels("random");
        for label in [
            "You · Verified",
            "2:01.30",
            "2:10.55",
            "2:16.48",
            "Short solution · Normal",
            "Short solution · Fast",
            "Layer by layer · Normal",
            "Short solution · Mixed",
            "Search 0.13",
            "Earlier scores",
            "Version 2 · You",
        ] {
            assert!(random.contains(label), "{label}");
        }
        let older = labels("tetris");
        assert!(older.contains("No verified times"));
        assert!(older.contains("Earlier scores"));
        assert!(!older.contains("Computer · Verified"));
        let empty = labels("six-spots");
        assert!(empty.contains("Set it up"));
        assert!(!empty.contains("Earlier scores"));
    }

    #[test]
    fn save_notice_is_visible_and_only_failed_writes_can_retry() {
        let mut app = panel_app();
        for (status, fragment, retry) in [
            (Status::ReadOnly(Problem::Locked), "another copy", false),
            (Status::ReadOnly(Problem::Unsupported), "version", false),
            (Status::Restored, "backup", false),
            (Status::Recovered, "damaged", false),
            (Status::Failed, "unsaved", true),
            (Status::Ready, "", false),
        ] {
            app.world_mut().resource_mut::<Save>().status = status;
            app.update();
            let world = app.world_mut();
            let labels: Vec<_> = world.query::<&Text>().iter(world).map(|t| t.0.as_str()).collect();
            assert!(labels.iter().any(|label| label.contains(fragment)), "{status:?}");
            assert_eq!(labels.contains(&"Retry save"), retry);
        }
    }
}
