//! Drives the app from a text file, with the same events a mouse and keyboard
//! send, and takes screenshots. Only built with `--features script`:
//!
//! ```sh
//! RUBIC_SCRIPT=steps.txt cargo run --features script
//! ```
//!
//! Saves stay in memory unless RUBIC_SAVE names a disposable fixture file.
//!
//! One command per line; positions are logical pixels in the window:
//!
//! ```text
//! wait 1.5            until idle [seconds]
//! sleep 5             (waits, but lets the app save power meanwhile)
//! click x y           drag x1 y1 x2 y2 [seconds]
//! scroll x y amount   type RUr      (capital letters hold Shift)
//! key Space           (also Shift-Left, Cmd-z)
//! press "label"       (the button with that text)
//! write any text      (into a field, with its spaces)
//! stickers WW..R      (fails unless My Cube shows these 54)
//! size 960 640        shot file.png
//! film folder 30      cut           (a picture of every frame, and the end of that)
//! solve [seconds]     turns seconds R U2 F'       (as if by hand, at that pace)
//! obey [count]        disobey       (what the coach asks for, or a wrong turn)
//! log                 quit
//! terminate           (what Cmd-Q does)
//! ```

use crate::coach::Coach;
use crate::game::{Game, Jobs};
use crate::puzzle::Puzzle;
use crate::save::Save;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::Button;
use bevy::window::{CursorMoved, CursorOptions, PrimaryWindow, WindowEvent, WindowLevel};
use bevy::winit::{UpdateMode, WinitSettings};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn save_file() -> Save {
    let Some(path) = std::env::var_os("RUBIC_SAVE") else { return Save::default() };
    let Some(path) = fixture_path(path.as_ref()) else {
        eprintln!("Cannot use RUBIC_SAVE safely. Script changes will stay in memory.");
        return Save::default();
    };
    Save::load_from(&path)
}

/// Cubes go next to the save, under the same conditions.
pub fn cube_folder() -> Option<PathBuf> {
    let path = fixture_path(std::env::var_os("RUBIC_SAVE")?.as_ref())?;
    Some(path.parent()?.to_owned())
}

/// Protect the whole save folder, including backups and the writer lock.
/// Check both the requested directory and the destination of directory links.
fn fixture_path(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let folder = path.parent()?;
    // Default macOS volumes are case-insensitive.
    let protected = |dir: &Path| {
        let suffix = format!("/{}", crate::save::FOLDER).to_ascii_lowercase();
        dir.ancestors()
            .any(|ancestor| ancestor.to_string_lossy().to_ascii_lowercase().ends_with(&suffix))
    };
    if protected(folder) {
        return None;
    }
    let folder = folder.canonicalize().ok()?;
    if protected(&folder) {
        return None;
    }
    // A user can move Application Support to another volume and leave a
    // directory link behind. Compare directories before opening any save.
    let personal = crate::platform::save_folder()?;
    match personal.canonicalize() {
        Ok(actual) if folder.starts_with(&actual) => return None,
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return None,
        _ => {}
    }
    let file = folder.join(path.file_name()?);
    match file.symlink_metadata() {
        #[cfg(unix)]
        Ok(meta) if std::os::unix::fs::MetadataExt::nlink(&meta) != 1 => return None,
        Ok(meta) if meta.is_file() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return None,
    }
    Some(file)
}

/// Points of the window that stay on the screen. macOS stops drawing a window
/// that is out of sight completely, and scripts would stall.
const SLIVER: f32 = 2.0;

/// A window that macOS keeps drawing without being in anyone's way: on top, but
/// past the right edge of the screen, and clicks go through the sliver left.
pub fn window_plugin(mut window: Window) -> WindowPlugin {
    if let Some(scale) = reference_scale() {
        let size = window.resolution.size();
        window.resolution.set_scale_factor_override(Some(scale));
        window.resolution.set(size.x, size.y);
    }
    window.focused = false;
    window.window_level = WindowLevel::AlwaysOnTop;
    // With a title bar, macOS would move the whole window back onto the screen.
    window.decorations = false;
    window.has_shadow = false;
    let (screens, scale) = crate::platform::screens();
    if let Some(position) = out_of_the_way(&screens) {
        window.position = WindowPosition::At((position * scale).as_ivec2());
    }
    WindowPlugin {
        primary_window: Some(window),
        primary_cursor_options: Some(CursorOptions { hit_test: false, ..default() }),
        ..default()
    }
}

/// Where the top left of the window goes, in points. No screen continues past
/// the rightmost one. Half way down, the sliver is in sight at any window size.
fn out_of_the_way(screens: &[Rect]) -> Option<Vec2> {
    let screen = screens.iter().max_by(|a, b| a.max.x.total_cmp(&b.max.x))?;
    Some(Vec2::new(screen.max.x - SLIVER, screen.center().y))
}

/// Fixed scale and simulation clock are opt-in for the reference suite.
pub fn reference_scale() -> Option<f32> {
    match std::env::var("RUBIC_SCALE").as_deref() {
        Ok("1") => Some(1.0),
        Ok("2") => Some(2.0),
        Ok(_) => panic!("RUBIC_SCALE must be 1 or 2"),
        Err(_) => None,
    }
}

pub struct ScriptPlugin;

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        let Some(path) = std::env::var_os("RUBIC_SCRIPT") else { return };
        if reference_scale().is_some() {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 30.0,
            )));
        }
        #[cfg(feature = "profiling")]
        crate::profile::install(app);
        let text = std::fs::read_to_string(&path).expect("script can be read");
        let commands = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_owned)
            .collect();
        // Everything about sound happens, except for the noise.
        app.insert_resource(GlobalVolume::new(bevy::audio::Volume::SILENT));
        app.insert_resource(Script { commands, ..default() })
            .add_systems(Last, stay_awake)
            // Picking has to read a click in the frame that sends it. A frame
            // later, one goes astray now and then.
            .add_systems(
                First,
                run.after(bevy::ecs::message::MessageUpdateSystems)
                    .before(bevy::picking::PickingSystems::Input),
            );
    }
}

#[derive(Resource, Default)]
struct Script {
    commands: VecDeque<String>,
    wait: f32,
    drag: Option<Drag>,
    /// The button goes down there in the next frame, and up in the one after.
    click: Option<Vec2>,
    pressed: Option<Vec2>,
    asleep: bool,
    /// Since the last `log`.
    frames: Vec<f32>,
    #[cfg(feature = "profiling")]
    dropped: u64,
    /// Where pictures go while filming, and how many there are.
    film: Option<(PathBuf, usize)>,
}

#[cfg(test)]
pub fn run_line(world: &mut World, line: &str) -> bool {
    let mut script = Script { commands: [line.to_owned()].into(), ..default() };
    step(world, &mut script, 0.0);
    script.commands.is_empty()
}

struct Drag {
    from: Vec2,
    to: Vec2,
    time: f32,
    duration: f32,
}

/// Events from a script do not wake up the app the way real ones do.
fn stay_awake(script: Res<Script>, mut settings: ResMut<WinitSettings>) {
    if !script.asleep {
        settings.focused_mode = UpdateMode::Continuous;
        settings.unfocused_mode = UpdateMode::Continuous;
    }
}

fn run(world: &mut World) {
    let dt = world.resource::<Time<bevy::time::Real>>().delta_secs();
    world.resource_scope(|world, mut script: Mut<Script>| step(world, &mut script, dt));
}

fn step(world: &mut World, script: &mut Script, dt: f32) {
    #[cfg(feature = "profiling")]
    if script.frames.len() == crate::profile::MAX_FRAMES {
        script.dropped += 1;
    } else {
        script.frames.push(dt * 1000.0);
    }
    #[cfg(not(feature = "profiling"))]
    script.frames.push(dt * 1000.0);
    if let Some((folder, count)) = &mut script.film {
        *count += 1;
        let file = folder.join(format!("{count:05}.png"));
        world.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
    }
    if let Some(at) = script.click.take() {
        // This frame is part of the pause after the command. The reference
        // pictures depend on how long a script takes.
        script.wait -= dt;
        button(world, at, ButtonState::Pressed);
        script.pressed = Some(at);
        return;
    }
    if let Some(at) = script.pressed.take() {
        button(world, at, ButtonState::Released);
        return;
    }
    if let Some(drag) = &mut script.drag {
        drag.time += dt;
        let t = (drag.time / drag.duration).min(1.0);
        let at = drag.from.lerp(drag.to, t);
        move_to(world, at);
        if t >= 1.0 {
            script.pressed = Some(at);
            script.drag = None;
        }
        return;
    }
    script.wait -= dt;
    if script.wait > 0.0 {
        return;
    }
    let Some(line) = script.commands.pop_front() else { return };
    let mut words = line.split_whitespace();
    let command = words.next().unwrap_or_default();
    let rest: Vec<&str> = words.collect();
    let number = |i: usize| rest.get(i).and_then(|s| s.parse::<f32>().ok());
    let point = |i: usize| Vec2::new(number(i).expect("x"), number(i + 1).expect("y"));
    script.wait = 0.05;
    script.asleep = command == "sleep";
    match command {
        "wait" | "sleep" => script.wait = number(0).expect("seconds"),
        "until" => {
            let left = number(1).unwrap_or(30.0);
            let idle = world.resource::<Game>().settled(
                world.resource::<Puzzle>(),
                world.resource::<Jobs>(),
                world.resource::<Coach>(),
            ) && !world.resource::<crate::my_cube::Search>().is_busy()
                && !world.resource::<crate::my_cube::Planner>().is_busy()
                && !world.resource::<crate::my_cube::Shelf>().is_busy()
                && !world.resource::<crate::my_cube::Projector>().is_running();
            if !idle {
                assert!(left > 0.0, "still busy");
                script.commands.push_front(format!("until idle {}", left - 0.05));
            }
        }
        "click" => {
            move_to(world, point(0));
            // The hover state needs a frame or two to catch up.
            script.commands.push_front(format!("down {} {}", rest[0], rest[1]));
        }
        "down" => {
            script.click = Some(point(0));
        }
        "press" => {
            let label = line["press".len()..].trim().trim_matches('"').to_owned();
            let Some(at) = find_button(world, &label) else {
                let mut texts = world.query::<&Text>();
                let seen: Vec<_> = texts.iter(world).map(|text| &text.0).collect();
                panic!("no button {label:?} among {seen:?}");
            };
            script.commands.push_front(format!("click {} {}", at.x, at.y));
        }
        "drag" => {
            move_to(world, point(0));
            script.commands.push_front(format!("pull {}", rest.join(" ")));
        }
        "pull" => {
            button(world, point(0), ButtonState::Pressed);
            let duration = number(4).unwrap_or(0.25);
            script.drag = Some(Drag { from: point(0), to: point(2), time: 0.0, duration });
        }
        "scroll" => {
            move_to(world, point(0));
            let window = window(world);
            world.write_message(MouseWheel {
                unit: MouseScrollUnit::Pixel,
                x: 0.0,
                y: number(2).expect("amount"),
                window,
                phase: bevy::input::touch::TouchPhase::Moved,
            });
        }
        "type" => {
            for c in rest.concat().chars() {
                let key = Key::Character(c.to_lowercase().to_string().into());
                type_key(world, key, c.is_uppercase().then_some(SHIFT));
            }
        }
        "write" => {
            for c in line["write".len()..].trim().chars() {
                let key = if c == ' ' { Key::Space } else { Key::Character(c.to_string().into()) };
                type_key(world, key, None);
            }
        }
        "stickers" => {
            let shown = world.resource::<crate::my_cube::Workspace>().stickers();
            assert_eq!(shown.as_deref(), rest.first().copied(), "stickers of My Cube");
        }
        "key" => {
            let (held, name) = match rest[0].split_once('-') {
                Some(("Shift", name)) => (Some(SHIFT), name),
                Some(("Cmd", name)) => (Some(COMMAND), name),
                _ => (None, rest[0]),
            };
            let key = match name {
                "Space" => Key::Space,
                "Escape" => Key::Escape,
                "Enter" => Key::Enter,
                "Backspace" => Key::Backspace,
                "Tab" => Key::Tab,
                "Left" => Key::ArrowLeft,
                "Right" => Key::ArrowRight,
                "Up" => Key::ArrowUp,
                "Down" => Key::ArrowDown,
                one if one.chars().count() == 1 => Key::Character(one.into()),
                other => panic!("unknown key {other}"),
            };
            type_key(world, key, held);
        }
        "size" => {
            let entity = window(world);
            let mut window = world.get_mut::<Window>(entity).expect("window");
            window.resolution.set(rest[0].parse().unwrap(), rest[1].parse().unwrap());
        }
        "shot" => {
            world.spawn(Screenshot::primary_window()).observe(save_to_disk(PathBuf::from(rest[0])));
            script.wait = 0.4;
        }
        // Every frame counts as equally long, however long the picture takes.
        "film" => {
            let folder = PathBuf::from(rest[0]);
            std::fs::create_dir_all(&folder).expect("folder for the film");
            script.film = Some((folder, 0));
            let frame = Duration::from_secs_f32(1.0 / number(1).unwrap_or(30.0));
            world.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
        }
        "cut" => {
            script.film = None;
            world.insert_resource(TimeUpdateStrategy::Automatic);
        }
        #[cfg(feature = "profiling")]
        "profile-search" => {
            world.write_message(crate::actions::Action::Solve(crate::game::Method::Shortest));
        }
        #[cfg(feature = "profiling")]
        "profile-stop" => {
            world.write_message(crate::actions::Action::Stop);
        }
        "log" => {
            #[cfg(feature = "profiling")]
            crate::profile::report(&script.frames, std::mem::take(&mut script.dropped));
            let mut frames = std::mem::take(&mut script.frames);
            frames.sort_by(f32::total_cmp);
            let at = |part: f32| frames[((frames.len() - 1) as f32 * part) as usize];
            let frames =
                format!("ms per frame {:.1}, 99% {:.1}, max {:.1}", at(0.5), at(0.99), at(1.0));
            let playing = world.query::<&bevy::audio::AudioSink>().iter(world).len();
            let players = world.query::<&bevy::audio::AudioPlayer>().iter(world).len();
            let frames = format!("{frames} | sounds {playing}/{players}");
            let game = world.resource::<Game>();
            let coach = world.resource::<Coach>();
            info!(
                "{} | {:?} about {} setup {:?} phase {:?} moves {} time {:.2} assisted {} solved {} | coach {:?} stage {:?} {}/{} back {:?} | {frames}",
                rest.join(" "),
                world.resource::<crate::actions::Screen>().tab,
                world.resource::<crate::actions::Screen>().about,
                game.session.setup(),
                game.phase(),
                game.session.moves(),
                game.reading().as_secs_f64(),
                game.session.assisted(),
                world.resource::<Puzzle>().cube.is_solved(),
                coach.mode(),
                coach.stage(),
                coach.done(),
                coach.turns().len(),
                coach.undo_first().map(|t| t.to_string()),
            );
        }
        // Follows the coach: makes the turn it expects, as a user would.
        "obey" => {
            let count = number(0).unwrap_or(1.0) as usize;
            let ready = world.resource::<Puzzle>().is_idle();
            let expected = world.resource::<Coach>().expected();
            if ready && let Some(turn) = expected {
                world.write_message(crate::actions::Action::Turn(turn));
            }
            let left = if ready && expected.is_some() { count - 1 } else { count };
            let over = world.resource::<Coach>().finished().is_some()
                || !world.resource::<Coach>().is_active();
            if left > 0 && !over {
                script.commands.push_front(format!("obey {left}"));
                script.wait = 0.0;
            }
        }
        "disobey" => {
            // Another axis than the expected turn, so never a part of it.
            let expected = world.resource::<Coach>().expected().expect("a turn to make");
            let wrong = if expected.axis() == cube::Axis::X { "F" } else { "R" };
            let wrong = wrong.parse().expect("a turn");
            world.write_message(crate::actions::Action::Turn(wrong));
        }
        // Solves the cube through the game as if by hand, using a short solution.
        "solve" => {
            let cube = world.resource::<Puzzle>().cube.clone();
            let result = crate::platform::solver().solve(
                &cube,
                crate::game::SHORT_SOLUTION_LIMITS,
                &cube::Cancellation::default(),
            );
            let turns = match result {
                Ok(solution) if solution.turns.is_empty() => return,
                Ok(solution) => solution.turns,
                Err(error) => {
                    error!("Script solve failed: {error}");
                    world.write_message(AppExit::error());
                    return;
                }
            };
            let pace = number(0).unwrap_or(0.0);
            script.commands.push_front(format!("turns {pace} {}", cube::format_sequence(&turns)));
            script.wait = 0.0;
        }
        "turns" => {
            let turn = rest[1].parse().expect("a turn");
            world.write_message(crate::actions::Action::Turn(turn));
            script.wait = number(0).expect("seconds");
            if rest.len() > 2 {
                script.commands.push_front(format!("turns {} {}", rest[0], rest[2..].join(" ")));
            }
        }
        "quit" => {
            world.write_message(AppExit::Success);
        }
        "terminate" => {
            if !crate::platform::request_termination() {
                error!("Cannot request AppKit termination from this thread");
                world.write_message(AppExit::error());
            }
        }
        other => panic!("unknown command {other:?}"),
    }
}

fn window(world: &mut World) -> Entity {
    world.query_filtered::<Entity, With<PrimaryWindow>>().single(world).expect("one window")
}

fn move_to(world: &mut World, position: Vec2) {
    // Only an event: setting the position on the window would move the pointer of
    // whoever is using this computer.
    let event = CursorMoved { window: window(world), position, delta: None };
    world.write_message(WindowEvent::CursorMoved(event.clone()));
    world.write_message(event);
}

fn button(world: &mut World, at: Vec2, state: ButtonState) {
    // Picking uses the last cursor event, which may have changed since hover.
    move_to(world, at);
    let window = window(world);
    let event = MouseButtonInput { button: MouseButton::Left, state, window };
    world.write_message(WindowEvent::MouseButtonInput(event));
    world.write_message(event);
}

type Modifier = (Key, KeyCode);
const SHIFT: Modifier = (Key::Shift, KeyCode::ShiftLeft);
const COMMAND: Modifier = (Key::Super, KeyCode::SuperLeft);

fn type_key(world: &mut World, key: Key, held: Option<Modifier>) {
    let window = window(world);
    let mut send = |key: Key, key_code: KeyCode, state: ButtonState| {
        let event =
            KeyboardInput { key_code, logical_key: key, state, text: None, repeat: false, window };
        world.write_message(WindowEvent::KeyboardInput(event.clone()));
        world.write_message(event);
    };
    if let Some((modifier, code)) = &held {
        send(modifier.clone(), *code, ButtonState::Pressed);
    }
    send(key.clone(), KeyCode::F35, ButtonState::Pressed);
    send(key, KeyCode::F35, ButtonState::Released);
    if let Some((modifier, code)) = held {
        send(modifier, code, ButtonState::Released);
    }
}

/// Centre of the button with the given text, in logical pixels.
fn find_button(world: &mut World, label: &str) -> Option<Vec2> {
    let mut texts = world.query::<(&Text, &ChildOf)>();
    let found: Vec<Entity> = texts
        .iter(world)
        .filter(|(text, _)| text.0 == label)
        .map(|(_, parent)| parent.parent())
        .collect();
    let mut buttons = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Button>>();
    found.into_iter().find_map(|entity| {
        let (node, transform) = buttons.get(world, entity).ok()?;
        (node.size().x > 0.0).then(|| transform.translation * node.inverse_scale_factor())
    })
}

#[test]
fn only_a_sliver_of_the_window_is_on_any_screen() {
    let main = Rect::new(0.0, 0.0, 3840.0, 2160.0);
    let left = Rect::new(-1512.0, 600.0, 0.0, 1582.0);
    let right = Rect::new(3840.0, -300.0, 5400.0, 2260.0);
    let above = Rect::new(600.0, -1440.0, 3160.0, 0.0);
    // The largest window a script opens: 1280 x 820 at 2x on a 1x screen.
    let size = Vec2::new(2560.0, 1640.0);
    for screens in [vec![main], vec![main, left], vec![right, main], vec![main, above, left]] {
        let position = out_of_the_way(&screens).unwrap();
        let window = Rect::from_corners(position, position + size);
        let seen: Vec<Vec2> = screens
            .iter()
            .map(|screen| screen.intersect(window).size())
            .filter(|seen| seen.x * seen.y > 0.0)
            .collect();
        assert_eq!(seen.len(), 1, "{screens:?}");
        assert_eq!(seen[0].x, SLIVER, "{screens:?}");
        assert!(seen[0].y > 100.0, "{screens:?}");
    }
    assert_eq!(out_of_the_way(&[]), None);
}

#[test]
fn terminate_off_main_thread_exits_with_an_error() {
    std::thread::spawn(|| {
        let mut app = App::new();
        run_line(app.world_mut(), "terminate");
        assert_eq!(app.should_exit(), Some(AppExit::error()));
    })
    .join()
    .unwrap();
}

#[test]
fn scripted_click_and_drag_use_the_requested_position_after_other_motion() {
    let mut app = App::new();
    app.add_message::<WindowEvent>().add_message::<CursorMoved>().add_message::<MouseButtonInput>();
    let world = app.world_mut();
    world.spawn(PrimaryWindow);
    let start = Vec2::new(120.0, 30.0);
    let end = Vec2::new(200.0, 45.0);
    move_to(world, start);
    move_to(world, Vec2::ZERO);
    button(world, start, ButtonState::Pressed);
    move_to(world, end);
    move_to(world, Vec2::ZERO);
    button(world, end, ButtonState::Released);

    // Bevy picking attaches the last cursor position to each button event.
    let mut cursor = Vec2::ZERO;
    let mut hits = Vec::new();
    for event in world.resource_mut::<Messages<WindowEvent>>().drain() {
        match event {
            WindowEvent::CursorMoved(event) => cursor = event.position,
            WindowEvent::MouseButtonInput(input) => hits.push((input.state, cursor)),
            _ => {}
        }
    }
    assert_eq!(hits, [(ButtonState::Pressed, start), (ButtonState::Released, end)]);
}
