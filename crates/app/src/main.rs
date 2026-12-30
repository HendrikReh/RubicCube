//! A Rubik's Cube to play with, race against and learn on.

mod actions;
mod coach;
mod game;
mod lessons;
mod playback;
mod puzzle;
mod save;
mod scene;
#[cfg(feature = "script")]
mod script;
mod sound;
mod theme;
mod timing;
mod ui;
mod view;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::window::{PresentMode, RawHandleWrapper, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

#[cfg(test)]
mod startup_tests;

fn startup_save() -> save::Save {
    // Loading may recover a damaged file. Choose the destination before any load.
    #[cfg(feature = "script")]
    {
        script::save_file()
    }
    #[cfg(not(feature = "script"))]
    {
        save::Save::load()
    }
}

fn main() -> AppExit {
    let save = startup_save();

    let window = Window {
        title: "RubicCube".into(),
        resolution: WindowResolution::new(1280, 820),
        resize_constraints: WindowResizeConstraints {
            min_width: 960.0,
            min_height: 640.0,
            ..default()
        },
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    #[cfg(not(feature = "script"))]
    let window = WindowPlugin { primary_window: Some(window), ..default() };
    #[cfg(feature = "script")]
    let window = script::window_plugin(window);

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(window)
            .set(LogPlugin { filter: "warn,rubiccube=info".into(), ..default() }),
    )
    .add_plugins((scene::ScenePlugin, sound::SoundPlugin, ui::UiPlugin))
    .add_systems(Startup, game::warm_up_solver)
    .add_systems(Update, keep_window)
    .add_systems(
        Update,
        (view::follow_cursor, view::pointer, view::zoom).chain().before(actions::shortcuts),
    )
    .add_systems(Update, save_power.after(actions::point_out));
    add_gameplay(&mut app, save);
    #[cfg(target_os = "macos")]
    app.add_systems(PreUpdate, timing::mac::sample);
    #[cfg(feature = "script")]
    app.add_plugins(script::ScriptPlugin);
    app.run()
}

/// The same ordered systems run in the window and in headless regression tests.
fn add_gameplay(app: &mut App, save: save::Save) {
    let pace = puzzle::Pace { computer: save.settings.speed.seconds_per_turn() };
    app.add_message::<actions::Action>()
        .add_message::<timing::Slept>()
        .add_message::<actions::Accepted>()
        .add_message::<puzzle::TurnBegan>()
        .add_message::<puzzle::TurnFinished>()
        .insert_resource(save)
        .insert_resource(pace)
        .init_resource::<actions::Screen>()
        .init_resource::<coach::Coach>()
        .init_resource::<game::Game>()
        .init_resource::<game::Jobs>()
        .init_resource::<playback::Playback>()
        .init_resource::<puzzle::Puzzle>()
        .init_resource::<view::Cursor>()
        .init_resource::<view::Hand>()
        .init_resource::<view::View>()
        .add_systems(
            Update,
            (
                timing::interruptions.before(view::pointer),
                actions::shortcuts,
                actions::perform,
                actions::taps,
                // What the computer wants.
                (game::collect_jobs, playback::play, coach::show).chain(),
                // The cube moves, and everyone takes note.
                (
                    puzzle::advance,
                    playback::track_starts,
                    game::follow,
                    coach::watch,
                    coach::plan_step,
                    coach::finish_lesson,
                )
                    .chain(),
                // What there is to see.
                (actions::hold_still, view::settle, actions::point_out).chain(),
            )
                .chain(),
        );
}

/// Draws at the display's full rate while something moves and hardly at all
/// otherwise, so a cube nobody touches costs no battery.
fn save_power(
    time: Res<Time<bevy::time::Real>>,
    puzzle: Res<puzzle::Puzzle>,
    view: Res<view::View>,
    hand: Res<view::Hand>,
    game: Res<game::Game>,
    jobs: Res<game::Jobs>,
    mut settings: ResMut<WinitSettings>,
    mut last_busy: Local<Duration>,
) {
    let busy = !puzzle.is_idle()
        || view.is_moving()
        || !matches!(*hand, view::Hand::Free)
        || game.clock_runs()
        || matches!(game.phase(), game::Phase::Inspecting { .. } | game::Phase::Preparing)
        || jobs.is_busy()
        || game.session.playing()
        // Give meshes, fonts and shaders time to load.
        || time.elapsed() < Duration::from_secs(4);
    if busy {
        *last_busy = time.elapsed();
    }
    let awake = time.elapsed() - *last_busy < Duration::from_millis(400);
    let mode = if awake {
        UpdateMode::Continuous
    } else {
        UpdateMode::reactive_low_power(Duration::from_millis(500))
    };
    if settings.focused_mode != mode || settings.unfocused_mode != mode {
        settings.focused_mode = mode;
        settings.unfocused_mode = mode;
    }
}

/// Holds on to the window until the process ends. When quitting, the render
/// thread may otherwise be the last to let go of it. macOS closes windows on the
/// main thread only, which is waiting for the render thread by then, and the app
/// would hang (Bevy 0.20).
fn keep_window(windows: Query<&RawHandleWrapper, Added<RawHandleWrapper>>) {
    for window in &windows {
        std::mem::forget(window.clone());
    }
}
