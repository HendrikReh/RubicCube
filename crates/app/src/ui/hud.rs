//! What is drawn over the cube: name of the position, the turns being made, and
//! the timer.

use super::widgets::{Style, button_base, button_layout};
use crate::actions::{Action, Screen, Tab};
use crate::coach::{Coach, Mode};
use crate::game::{Game, Method, Phase, Setup};
use crate::my_cube::Workspace;
use crate::playback::Playback;
use crate::save::Solver;
use crate::theme;
use crate::view::View;
use bevy::prelude::*;
use cube::{Turn, format_sequence};
use std::time::Duration;

#[derive(Component)]
pub struct Title;

#[derive(Component)]
pub struct Subtitle;

/// Labels belong either to the puzzle or to the cube in My Cube.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Puzzle,
    MyCube,
}

#[derive(Component)]
pub struct MyCubeTitle;

#[derive(Component)]
pub struct MyCubeSubtitle;

/// The timer and the turns, whatever is there of them.
#[derive(Component)]
pub struct Bottom;

#[derive(Component)]
pub struct Strip;

#[derive(Component)]
pub struct Chips;

#[derive(Component)]
pub struct Controls;

#[derive(Component)]
pub struct PlayButton;

#[derive(Component)]
pub struct PlayLabel;

#[derive(Component)]
pub struct Progress;

#[derive(Component)]
pub struct Timer;

#[derive(Component)]
pub struct Status;

#[derive(Component)]
pub struct Moves;

/// One of the seven bars of a digit.
#[derive(Component)]
pub struct Segment {
    digit: usize,
    bar: usize,
}

/// The tens of minutes, which are only there when needed.
#[derive(Component)]
pub struct LeadingDigit;

const MARGIN: f32 = 22.0;
const DIGIT_WIDTH: f32 = 28.0;
const DIGIT_HEIGHT: f32 = 48.0;
const BAR: f32 = 6.0;

/// Which bars are on for each digit: top, upper right, lower right, bottom,
/// lower left, upper left, middle.
const DIGITS: [u8; 10] = [
    0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111,
    0b1111111, 0b1101111,
];

pub fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(theme::PANEL_WIDTH),
                top: px(0),
                bottom: px(0),
                padding: UiRect::all(px(MARGIN)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|hud| {
            let labels = Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                max_width: percent(80),
                ..default()
            };
            let subtitle = || {
                (
                    Text::default(),
                    theme::font(15.0, 500),
                    TextColor(theme::TEXT.with_alpha(0.86)),
                    Pickable::IGNORE,
                )
            };
            hud.spawn((
                About::Puzzle,
                labels.clone(),
                Pickable::IGNORE,
                children![
                    (Title, Text::default(), theme::title(), Pickable::IGNORE),
                    (Subtitle, subtitle()),
                ],
            ));
            hud.spawn((
                About::MyCube,
                Node { display: Display::None, ..labels },
                Pickable::IGNORE,
                children![
                    (
                        MyCubeTitle,
                        Text::default(),
                        theme::title(),
                        theme::long_words(),
                        Pickable::IGNORE,
                    ),
                    (MyCubeSubtitle, subtitle()),
                ],
            ));
            hud.spawn((
                Bottom,
                About::Puzzle,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(10),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|bottom| {
                spawn_strip(bottom);
                spawn_timer(bottom);
            });
        });
}

fn spawn_strip(parent: &mut ChildSpawnerCommands) {
    let control = |action: Action, label: &'static str| {
        (
            button_base(action, Style::Raised),
            Node { min_width: px(92), ..button_layout() },
            children![(
                Text::new(label),
                theme::font(14.0, 600),
                TextColor(theme::TEXT),
                Pickable::IGNORE,
            )],
        )
    };
    parent
        .spawn((
            Strip,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(10),
                padding: UiRect::all(px(12)),
                max_width: percent(96),
                border_radius: BorderRadius::all(px(16)),
                ..default()
            },
            BackgroundColor(theme::LCD_CASE.with_alpha(0.88)),
        ))
        .with_children(|strip| {
            strip.spawn((
                Chips,
                Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    column_gap: px(4),
                    row_gap: px(4),
                    ..default()
                },
            ));
            strip
                .spawn((
                    Controls,
                    Node { column_gap: px(8), align_items: AlignItems::Center, ..default() },
                ))
                .with_children(|controls| {
                    controls.spawn(control(Action::Back, "Back"));
                    controls.spawn((
                        PlayButton,
                        button_base(Action::PlayPause, Style::Raised),
                        Node { min_width: px(92), ..button_layout() },
                        children![(
                            PlayLabel,
                            Text::new("Pause"),
                            theme::font(14.0, 600),
                            TextColor(theme::TEXT),
                            Pickable::IGNORE,
                        )],
                    ));
                    controls.spawn(control(Action::Forward, "Forward"));
                    controls.spawn((
                        Progress,
                        Text::default(),
                        theme::note(),
                        Node { margin: UiRect::left(px(8)), ..default() },
                    ));
                });
        });
}

fn spawn_timer(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Timer,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(7),
                padding: UiRect { bottom: px(9), ..UiRect::all(px(10)) },
                border_radius: BorderRadius::all(px(18)),
                ..default()
            },
            BackgroundColor(theme::LCD_CASE),
        ))
        .with_children(|case| {
            case.spawn((
                Node {
                    align_items: AlignItems::FlexEnd,
                    column_gap: px(9),
                    padding: UiRect::axes(px(18), px(11)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                },
                BackgroundColor(theme::LCD),
            ))
            .with_children(|lcd| {
                for digit in 0..6 {
                    spawn_digit(lcd, digit);
                    match digit {
                        1 => spawn_mark(lcd, &[0.30, 0.70]),
                        3 => spawn_mark(lcd, &[1.0]),
                        _ => {}
                    }
                }
                lcd.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    margin: UiRect::left(px(12)),
                    min_width: px(48),
                    ..default()
                })
                .with_children(|column| {
                    column.spawn((
                        Moves,
                        Text::new("0"),
                        theme::font(24.0, 700),
                        TextColor(theme::LCD_ON),
                    ));
                    column.spawn((
                        Text::new("moves"),
                        theme::font(13.0, 600),
                        TextColor(theme::LCD_ON),
                    ));
                });
            });
            case.spawn((
                Status,
                Text::default(),
                theme::font(14.0, 500),
                TextColor(theme::TEXT),
                TextLayout::justify(Justify::Center),
            ));
        });
}

fn spawn_digit(parent: &mut ChildSpawnerCommands, digit: usize) {
    let mut node =
        parent.spawn(Node { width: px(DIGIT_WIDTH), height: px(DIGIT_HEIGHT), ..default() });
    if digit == 0 {
        node.insert(LeadingDigit);
    }
    node.with_children(|parent| {
        let (w, h) = (DIGIT_WIDTH, DIGIT_HEIGHT);
        let (long, tall) = (w - 1.5 * BAR, h / 2.0 - 1.1 * BAR);
        let middle = (h - BAR) / 2.0;
        let (upper, lower) = (0.8 * BAR, h / 2.0 + 0.3 * BAR);
        let bars = [
            (0.75 * BAR, 0.0, long, BAR),
            (w - BAR, upper, BAR, tall),
            (w - BAR, lower, BAR, tall),
            (0.75 * BAR, h - BAR, long, BAR),
            (0.0, lower, BAR, tall),
            (0.0, upper, BAR, tall),
            (0.75 * BAR, middle, long, BAR),
        ];
        for (bar, (left, top, width, height)) in bars.into_iter().enumerate() {
            parent.spawn((
                Segment { digit, bar },
                Node {
                    position_type: PositionType::Absolute,
                    left: px(left),
                    top: px(top),
                    width: px(width),
                    height: px(height),
                    border_radius: BorderRadius::all(px(BAR / 2.0)),
                    ..default()
                },
                BackgroundColor(theme::LCD_OFF),
            ));
        }
    });
}

/// The colon or the point, as dots at the given heights.
fn spawn_mark(parent: &mut ChildSpawnerCommands, heights: &[f32]) {
    parent.spawn(Node { width: px(BAR), height: px(DIGIT_HEIGHT), ..default() }).with_children(
        |mark| {
            for height in heights {
                mark.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: px((DIGIT_HEIGHT - BAR) * height),
                        width: px(BAR),
                        height: px(BAR),
                        border_radius: BorderRadius::all(px(2)),
                        ..default()
                    },
                    BackgroundColor(theme::LCD_ON),
                ));
            }
        },
    );
}

/// Six digits: minutes, seconds, hundredths.
fn digits_of(elapsed: Duration) -> [usize; 6] {
    let hundredths = (elapsed.as_millis() / 10).min(599_999) as usize;
    let (minutes, rest) = (hundredths / 6000, hundredths % 6000);
    let (whole, part) = (rest / 100, rest % 100);
    [minutes / 10, minutes % 10, whole / 10, whole % 10, part / 10, part % 10]
}

#[derive(Default)]
pub struct TimerReading {
    digits: Option<[usize; 6]>,
    moves: Option<u32>,
    status: Option<TimerStatus>,
}

#[derive(PartialEq)]
enum TimerStatus {
    Message(&'static str),
    Result(crate::game::Outcome),
}

pub fn update_timer(
    game: Res<Game>,
    coach: Res<Coach>,
    mut timer: Single<&mut Node, (With<Timer>, Without<LeadingDigit>)>,
    mut leading: Single<&mut Node, (With<LeadingDigit>, Without<Timer>)>,
    mut segments: Query<(&Segment, &mut BackgroundColor)>,
    mut status: Single<&mut Text, (With<Status>, Without<Moves>)>,
    mut moves: Single<&mut Text, (With<Moves>, Without<Status>)>,
    mut shown: Local<TimerReading>,
) {
    if !(game.is_changed() || coach.is_changed()) {
        return;
    }
    let visible = !coach.is_guiding() && game.session.setup().board().is_some()
        || matches!(
            game.phase(),
            Phase::Computing(_) | Phase::Playing(_) | Phase::Paused(_) | Phase::Done(_)
        );
    let display = if visible { Display::Flex } else { Display::None };
    if timer.display != display {
        timer.display = display;
    }

    let seconds = game
        .session
        .inspection_seconds(game.now)
        .map(Duration::from_secs)
        .unwrap_or_else(|| game.reading());
    let digits = digits_of(seconds);
    if shown.digits != Some(digits) {
        shown.digits = Some(digits);
        for (segment, mut color) in &mut segments {
            let on = DIGITS[digits[segment.digit]] & (1 << segment.bar) != 0;
            let next = if on { theme::LCD_ON } else { theme::LCD_OFF };
            color.set_if_neq(BackgroundColor(next));
        }
        let display = if digits[0] > 0 { Display::Flex } else { Display::None };
        if leading.display != display {
            leading.display = display;
        }
    }
    let count = game.session.moves();
    if shown.moves != Some(count) {
        set_text(&mut moves, count.to_string());
        shown.moves = Some(count);
    }
    let label = timer_status(&game, &coach);
    if shown.status.as_ref() != Some(&label) {
        set_text(&mut status, label.text());
        shown.status = Some(label);
    }
}

fn timer_status(game: &Game, coach: &Coach) -> TimerStatus {
    if game.session.assisted()
        && let Some(message) = game.exclusion()
    {
        return TimerStatus::Message(message);
    }
    TimerStatus::Message(match game.phase() {
        Phase::Idle | Phase::Tutorial(_) | Phase::Demo { .. } => "",
        Phase::Preparing => "Working out a position",
        Phase::Mixing { .. } => "Mixing up the cube",
        Phase::Inspecting { .. } => "Take a good look. Your first turn starts the clock.",
        Phase::Ready if coach.mode() == Some(Mode::Hint) => {
            "Your first turn starts the clock. With a hint, the time does not count."
        }
        Phase::Ready => "Ready. Your first turn starts the clock.",
        Phase::Solving => "Solving",
        Phase::Computing(_) => "The computer is looking for a way",
        Phase::Playing(method) | Phase::Paused(method) => match method {
            Method::Shortest => "The computer follows a short solution",
            Method::LayerByLayer => "The computer solves it layer by layer",
        },
        Phase::Done(result) => return TimerStatus::Result(game.outcome(result)),
    })
}

impl TimerStatus {
    fn text(&self) -> String {
        match self {
            Self::Message(msg) => (*msg).to_owned(),
            Self::Result(outcome) => {
                let who = if outcome.solver == Solver::Human { "Solved" } else { "Computer done" };
                let rate = outcome.moves as f32 / outcome.elapsed.as_secs_f32().max(0.01);
                let place = match (outcome.place, outcome.solver) {
                    (Some(1), Solver::Human) => ". New best time!".to_owned(),
                    (Some(place), Solver::Human) => format!(". Number {place} on your list"),
                    _ => String::new(),
                };
                format!("{who} at {rate:.1} turns a second{place}")
            }
        }
    }
}

pub fn update_labels(
    game: Res<Game>,
    coach: Res<Coach>,
    mut shown: Local<Vec<Turn>>,
    mut title: Single<&mut Text, (With<Title>, Without<Subtitle>)>,
    mut subtitle: Single<&mut Text, (With<Subtitle>, Without<Title>)>,
) {
    if !(game.is_changed() || coach.is_changed()) {
        return;
    }
    let name = match game.session.setup() {
        _ if matches!(coach.mode(), Some(Mode::Lesson { .. })) => "",
        Setup::Free => "",
        Setup::Random => "Random cube",
        Setup::Pattern(pattern) => pattern.name,
        Setup::Practice { .. } => match coach.stage() {
            Some(stage) => stage.title(),
            None => "",
        },
    };
    if title.0 != name {
        name.clone_into(&mut title.0);
    }
    let scramble = match game.session.setup() {
        Setup::Random | Setup::Pattern(_) => game.session.scramble(),
        _ => &[],
    };
    if shown.as_slice() != scramble {
        set_text(&mut subtitle, format_sequence(scramble));
        scramble.clone_into(&mut shown);
    }
}

/// In My Cube, the picture has a heading of its own and no timer below it.
pub fn show_my_cube(
    screen: Res<Screen>,
    workspace: Res<Workspace>,
    mut parts: Query<(&About, &mut Node)>,
    mut title: Single<&mut Text, (With<MyCubeTitle>, Without<MyCubeSubtitle>)>,
    mut subtitle: Single<&mut Text, (With<MyCubeSubtitle>, Without<MyCubeTitle>)>,
) {
    if !(screen.is_changed() || workspace.is_changed()) {
        return;
    }
    let my_cube = screen.tab == Tab::MyCube;
    for (about, mut node) in &mut parts {
        let shown = (*about == About::MyCube) == my_cube;
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    if my_cube {
        let (name, holding) = workspace.heading();
        set_text(&mut title, name);
        set_text(&mut subtitle, holding);
    }
}

/// Tells the camera how much room is left for the cube.
pub fn report_size(
    bottom: Single<&ComputedNode, With<Bottom>>,
    window: Single<&Window>,
    mut view: ResMut<View>,
) {
    let height = bottom.size().y * bottom.inverse_scale_factor();
    let bottom = if height > 0.0 { height + 1.6 * MARGIN } else { MARGIN };
    let covered = Vec2::new(64.0, bottom) / window.height().max(1.0);
    if view.covered.distance(covered) > 0.001 {
        view.covered = covered;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Chip {
    Done,
    Next,
    Later,
    TakeBack,
}

/// Borrow the active explanation's turns. Tick-only frames need neither
/// a temporary list of chips nor a formatted progress string.
#[derive(Default)]
struct StripView<'a> {
    turns: &'a [Turn],
    next: usize,
    expected: Option<Turn>,
    back: Option<Turn>,
    controls: Option<ControlLabels>,
}

#[derive(PartialEq)]
struct ControlLabels {
    play: &'static str,
    group: Option<(usize, usize)>,
    done: usize,
    total: usize,
}

impl ControlLabels {
    fn progress(&self) -> String {
        match self.group {
            Some((group, groups)) => {
                format!("Step {group} of {groups} · {}/{} done", self.done, self.total)
            }
            None => format!("Turn {} of {}", self.done, self.total),
        }
    }
}

impl StripView<'_> {
    fn chips(&self) -> impl Iterator<Item = (Turn, Chip)> {
        let back = self.back.into_iter().map(|turn| (turn, Chip::TakeBack));
        back.chain(self.turns.iter().enumerate().map(|(i, &turn)| match i.cmp(&self.next) {
            std::cmp::Ordering::Less => (turn, Chip::Done),
            std::cmp::Ordering::Equal if self.back.is_none() => {
                (self.expected.unwrap_or(turn), Chip::Next)
            }
            _ => (turn, Chip::Later),
        }))
    }
}

fn strip_content<'a>(coach: &'a Coach, playback: &'a Playback, game: &Game) -> StripView<'a> {
    if coach.is_active() {
        return StripView {
            turns: coach.turns(),
            next: coach.done(),
            // Half of a half turn may be done already.
            expected: coach.expected(),
            back: coach.undo_first(),
            controls: None,
        };
    }
    let Some(step) = playback.current() else { return StripView::default() };
    let groups = playback.groups().len();
    StripView {
        turns: &step.group.turns,
        next: step.turn_index,
        expected: step.turn,
        back: None,
        controls: Some(ControlLabels {
            play: match (playback.is_finished(), game.session.playing(), game.phase()) {
                (true, _, Phase::Idle) => "Again",
                // A finished solve can only be looked at again step by step.
                (true, ..) => "",
                (_, true, _) => "Pause",
                _ => "Play",
            },
            group: (groups > 1).then_some((step.group_index + 1, groups)),
            done: playback.turns_done(),
            total: playback.turns_total(),
        }),
    }
}

#[derive(Default)]
pub struct StripContent {
    chips: Vec<(Turn, Chip)>,
    controls: Option<ControlLabels>,
}

pub fn update_strip(
    mut commands: Commands,
    coach: Res<Coach>,
    playback: Res<Playback>,
    game: Res<Game>,
    mut strip: Single<&mut Node, (With<Strip>, Without<Controls>, Without<PlayButton>)>,
    mut controls: Single<&mut Node, (With<Controls>, Without<PlayButton>)>,
    mut play_button: Single<&mut Node, With<PlayButton>>,
    chips: Single<Entity, With<Chips>>,
    mut play_label: Single<&mut Text, (With<PlayLabel>, Without<Progress>)>,
    mut progress: Single<&mut Text, (With<Progress>, Without<PlayLabel>)>,
    mut shown: Local<Option<StripContent>>,
) {
    if shown.is_some() && !(coach.is_changed() || playback.is_changed() || game.is_changed()) {
        return;
    }
    let content = strip_content(&coach, &playback, &game);
    let first = shown.is_none();
    let last = shown.get_or_insert_default();
    let show = |visible: bool| if visible { Display::Flex } else { Display::None };
    if first || !content.chips().eq(last.chips.iter().copied()) {
        last.chips.clear();
        last.chips.extend(content.chips());
        strip.display = show(!last.chips.is_empty());
        commands.entity(*chips).despawn_children().with_children(|parent| {
            for &(turn, chip) in &last.chips {
                let (background, text) = match chip {
                    Chip::Done => (Color::NONE, theme::MUTED.with_alpha(0.5)),
                    Chip::Next => (theme::ACCENT, theme::ON_ACCENT),
                    Chip::Later => (theme::CARD_HOVER, theme::TEXT),
                    Chip::TakeBack => (theme::BAD, theme::ON_ACCENT),
                };
                parent.spawn((
                    Node {
                        min_width: px(34),
                        height: px(34),
                        padding: UiRect::horizontal(px(5)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(9)),
                        ..default()
                    },
                    BackgroundColor(background),
                    children![(
                        Text::new(turn.to_string()),
                        theme::font(17.0, 700),
                        TextColor(text),
                    )],
                ));
            }
        });
    }
    if first || last.controls != content.controls {
        let label = content.controls.as_ref();
        controls.display = show(label.is_some());
        play_button.display = show(label.is_some_and(|c| !c.play.is_empty()));
        let play = label.map_or("", |c| c.play);
        if play_label.0 != play {
            play.clone_into(&mut play_label.0);
        }
        set_text(&mut progress, label.map_or_else(String::new, ControlLabels::progress));
        last.controls = content.controls;
    }
}

fn set_text(text: &mut Mut<Text>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_clock_only_changes_the_digits() {
        use super::super::panel::{self, Content, Footer, Tabs};
        use crate::{actions::Screen, puzzle::Puzzle, save::Save};
        let mut game = Game::default();
        let session = &mut game.session;
        let turns = cube::parse_sequence("R U").unwrap();
        session.prepare(Setup::Random);
        session.prepared(session.position(), &cube::Cube::solved(), turns.clone()).unwrap();
        for &turn in &turns {
            session.setup_turn(turn).unwrap();
        }
        session.mixed(&cube::Cube::from_sequence(&turns), Duration::ZERO, false).unwrap();
        session.tick(Duration::ZERO, Some(Duration::ZERO));
        let mut app = App::new();
        app.insert_resource(game)
            .init_resource::<Coach>()
            .init_resource::<Playback>()
            .init_resource::<Screen>()
            .init_resource::<Puzzle>()
            .init_resource::<Save>()
            .init_resource::<Workspace>()
            .add_systems(Startup, (spawn, panel::spawn))
            .add_systems(PostUpdate, (panel::rebuild, update_strip, update_timer, update_labels));
        app.update();
        let world = app.world_mut();
        let root = world.query_filtered::<Entity, With<Content>>().single(world).unwrap();
        world.get_mut::<ScrollPosition>(root).unwrap().y = 120.0;
        let widgets = |world: &mut World| {
            let mut query =
                world.query_filtered::<&Children, Or<(With<Tabs>, With<Footer>, With<Content>)>>();
            let children =
                query.iter(world).flat_map(|kids| kids[..].iter().copied()).collect::<Vec<_>>();
            let labels = world
                .query::<(Entity, Ref<Text>)>()
                .iter(world)
                .map(|(id, text)| (id, text.last_changed()))
                .collect::<Vec<_>>();
            (children, labels)
        };
        let digits = |world: &mut World| {
            world
                .query_filtered::<&BackgroundColor, With<Segment>>()
                .iter(world)
                .map(|color| color.0)
                .collect::<Vec<_>>()
        };
        let before = widgets(world);
        let initial = digits(world);
        for tick in 1..=12 {
            app.world_mut().resource_mut::<Game>().now = Duration::from_millis(10 * tick);
            app.update();
            assert_eq!(widgets(app.world_mut()), before);
            assert_eq!(app.world().get::<ScrollPosition>(root).unwrap().y, 120.0);
        }
        assert_ne!(digits(app.world_mut()), initial);
    }

    #[test]
    fn pausing_relabels_the_control_without_replacing_turns() {
        let mut app = App::new();
        app.init_resource::<Game>()
            .init_resource::<Coach>()
            .init_resource::<Playback>()
            .add_systems(Startup, spawn)
            .add_systems(PostUpdate, update_strip);
        app.world_mut().resource_mut::<Game>().session.demo();
        app.world_mut().resource_mut::<Playback>().load_turns(cube::parse_sequence("R U").unwrap());
        let frame = |app: &mut App, label: &str| {
            app.update();
            let world = app.world_mut();
            let text = world.query_filtered::<&Text, With<PlayLabel>>().single(world).unwrap();
            assert_eq!(text.0, label);
            world.query_filtered::<&Children, With<Chips>>().single(world).unwrap().to_vec()
        };
        let playing = frame(&mut app, "Pause");
        assert_eq!(playing.len(), 2);
        app.world_mut().resource_mut::<Game>().session.pause(Duration::ZERO).unwrap();
        assert_eq!(frame(&mut app, "Play"), playing);
    }

    #[test]
    fn the_reverse_chip_names_the_inverse_without_decrementing_early() {
        let mut playback = Playback::default();
        playback.load_turns(cube::parse_sequence("R U").unwrap());
        let mut history = gameplay::History::default();
        let id = playback.schedule(&mut history, gameplay::Direction::Forward).unwrap();
        assert!(playback.begin(history.begin_next().unwrap().id));
        assert!(history.settle(id).is_some());
        assert!(playback.finish(id));
        playback.schedule(&mut history, gameplay::Direction::Back).unwrap();
        let coach = Coach::default();
        let strip = strip_content(&coach, &playback, &Game::default());
        assert_eq!(strip.controls.as_ref().unwrap().progress(), "Turn 1 of 2");
        let (turn, chip) = strip.chips().next().unwrap();
        assert_eq!(turn, "R'".parse().unwrap());
        assert!(chip == Chip::Next);
    }

    #[test]
    fn digits_split_the_time() {
        assert_eq!(digits_of(Duration::ZERO), [0, 0, 0, 0, 0, 0]);
        assert_eq!(digits_of(Duration::from_millis(83450)), [0, 1, 2, 3, 4, 5]);
        assert_eq!(digits_of(Duration::from_secs(754)), [1, 2, 3, 4, 0, 0]);
        assert_eq!(digits_of(Duration::from_secs(1_000_000_000)), [9, 9, 5, 9, 9, 9]);
    }
}
