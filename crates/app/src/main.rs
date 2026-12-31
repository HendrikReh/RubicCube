//! A Rubik's Cube to play with, race against and learn on.

mod actions;
mod coach;
mod frame;
mod game;
mod input;
pub(crate) use gameplay::lessons;
mod platform;
mod playback;
#[cfg(feature = "profiling")]
mod profile;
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
mod window;

use bevy::log::LogPlugin;
use bevy::prelude::*;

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

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(window::configuration())
            .set(LogPlugin { filter: "warn,rubiccube=info".into(), ..default() }),
    )
    .insert_resource(save)
    .add_plugins((
        frame::FramePlugin,
        window::LifecyclePlugin,
        input::PointerPlugin,
        scene::ScenePlugin,
        sound::SoundPlugin,
        ui::UiPlugin,
    ))
    .add_systems(Startup, game::warm_up_solver);
    #[cfg(feature = "script")]
    app.add_plugins(script::ScriptPlugin);
    app.run()
}
