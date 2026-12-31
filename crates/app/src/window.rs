//! Window creation, platform lifecycle and the idle update policy.

use crate::{frame::Frame, game, input, my_cube, puzzle, view};
use bevy::prelude::*;
#[cfg(target_os = "macos")]
use bevy::window::RawHandleWrapper;
use bevy::window::{PresentMode, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

pub fn configuration() -> WindowPlugin {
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
    {
        WindowPlugin { primary_window: Some(window), ..default() }
    }
    #[cfg(feature = "script")]
    {
        crate::script::window_plugin(window)
    }
}

pub struct LifecyclePlugin;

impl Plugin for LifecyclePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, save_power.in_set(Frame::Presentation).after(my_cube::present));
        #[cfg(target_os = "macos")]
        app.add_systems(PreUpdate, crate::timing::mac::sample).add_systems(Update, keep_window);
    }
}

/// Draws at the display's full rate while something moves and hardly at all
/// otherwise, so a cube nobody touches costs no battery.
fn save_power(
    time: Res<Time<bevy::time::Real>>,
    puzzle: Res<puzzle::Puzzle>,
    view: Res<view::View>,
    hand: Res<input::Hand>,
    game: Res<game::Game>,
    jobs: Res<game::Jobs>,
    (search, planner, shelf, projector): (
        Res<my_cube::Search>,
        Res<my_cube::Planner>,
        Res<my_cube::Shelf>,
        Res<my_cube::Projector>,
    ),
    mut settings: ResMut<WinitSettings>,
    mut last_busy: Local<Duration>,
) {
    let busy = !puzzle.is_idle()
        || view.is_moving()
        || !matches!(*hand, input::Hand::Free)
        || game.clock_runs()
        || matches!(game.phase(), game::Phase::Inspecting { .. } | game::Phase::Preparing)
        || jobs.is_busy()
        || search.is_busy()
        || planner.is_busy()
        || shelf.is_busy()
        || projector.is_running()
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
        // Window and user events still wake immediately. Only the fallback redraw waits.
        UpdateMode::reactive_low_power(Duration::from_secs(1))
    };
    if settings.focused_mode != mode || settings.unfocused_mode != mode {
        settings.focused_mode = mode;
        settings.unfocused_mode = mode;
    }
}

#[cfg(target_os = "macos")]
/// Holds on to the window until the process ends. When quitting, the render
/// thread may otherwise be the last to let go of it. macOS closes windows on the
/// main thread only, which is waiting for the render thread by then, and the app
/// would hang (Bevy 0.20).
fn keep_window(windows: Query<&RawHandleWrapper, Added<RawHandleWrapper>>) {
    for window in &windows {
        std::mem::forget(window.clone());
    }
}
