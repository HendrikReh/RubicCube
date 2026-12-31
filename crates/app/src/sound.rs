//! Sound effects, synthesised by art/build_sounds.py.

use crate::actions::{Accepted, Screen, Tab};
use crate::frame::Frame;
use crate::puzzle::{By, TurnBegan};
use crate::save::Save;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::audio::Volume;
use bevy::prelude::*;
use gameplay::Command;

/// Everything that makes a noise besides the cube itself.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Tap,
    Tick,
    Step,
    Wrong,
    Solved,
    Record,
    /// The learner has confirmed a cube in My Cube, or finished a stage there.
    Agreed,
    /// The learner's own cube is solved.
    Finished,
}

/// Keep receipts and cues available even in a replay without an audio device.
pub struct FeedbackPlugin;

impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sound>().add_systems(Update, taps.in_set(Frame::Feedback));
    }
}

fn taps(mut receipts: MessageReader<Accepted>, mut sounds: MessageWriter<Sound>) {
    for Accepted(command) in receipts.read() {
        if !matches!(command, Command::Turn(_) | Command::Undo | Command::Forward | Command::Back) {
            sounds.write(Sound::Tap);
        }
    }
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "../assets/sounds/turn1.wav");
        embedded_asset!(app, "../assets/sounds/turn2.wav");
        embedded_asset!(app, "../assets/sounds/turn3.wav");
        embedded_asset!(app, "../assets/sounds/turn4.wav");
        embedded_asset!(app, "../assets/sounds/turn5.wav");
        embedded_asset!(app, "../assets/sounds/rotate.wav");
        embedded_asset!(app, "../assets/sounds/tap.wav");
        embedded_asset!(app, "../assets/sounds/tick.wav");
        embedded_asset!(app, "../assets/sounds/step.wav");
        embedded_asset!(app, "../assets/sounds/wrong.wav");
        embedded_asset!(app, "../assets/sounds/solved.wav");
        embedded_asset!(app, "../assets/sounds/record.wav");
        app.add_systems(Startup, load).add_systems(PostUpdate, play);
    }
}

#[cfg(test)]
pub fn test_output(app: &mut App) {
    app.init_resource::<Sounds>().add_systems(PostUpdate, play);
}

#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
struct Sounds {
    turns: [Handle<AudioSource>; 5],
    rotate: Handle<AudioSource>,
    tap: Handle<AudioSource>,
    tick: Handle<AudioSource>,
    step: Handle<AudioSource>,
    wrong: Handle<AudioSource>,
    solved: Handle<AudioSource>,
    record: Handle<AudioSource>,
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let assets = &*assets;
    commands.insert_resource(Sounds {
        turns: [
            load_embedded_asset!(assets, "../assets/sounds/turn1.wav"),
            load_embedded_asset!(assets, "../assets/sounds/turn2.wav"),
            load_embedded_asset!(assets, "../assets/sounds/turn3.wav"),
            load_embedded_asset!(assets, "../assets/sounds/turn4.wav"),
            load_embedded_asset!(assets, "../assets/sounds/turn5.wav"),
        ],
        rotate: load_embedded_asset!(assets, "../assets/sounds/rotate.wav"),
        tap: load_embedded_asset!(assets, "../assets/sounds/tap.wav"),
        tick: load_embedded_asset!(assets, "../assets/sounds/tick.wav"),
        step: load_embedded_asset!(assets, "../assets/sounds/step.wav"),
        wrong: load_embedded_asset!(assets, "../assets/sounds/wrong.wav"),
        solved: load_embedded_asset!(assets, "../assets/sounds/solved.wav"),
        record: load_embedded_asset!(assets, "../assets/sounds/record.wav"),
    });
}

fn play(
    mut commands: Commands,
    sounds: Res<Sounds>,
    save: Res<Save>,
    screen: Res<Screen>,
    mut turns: MessageReader<TurnBegan>,
    mut others: MessageReader<Sound>,
    mut last_variant: Local<usize>,
) {
    if !save.settings.sound {
        turns.clear();
        others.clear();
        return;
    }
    if screen.tab == Tab::MyCube {
        // The puzzle is out of sight, and the cube in the picture does not turn.
        turns.clear();
    }
    // These would seem to be about the cube being entered.
    let seen = screen.tab != Tab::MyCube;
    let mut start = |source: &Handle<AudioSource>, volume: f32, speed: f32| {
        commands.spawn((
            AudioPlayer::new(source.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)).with_speed(speed),
        ));
    };
    for TurnBegan { turn, by, .. } in turns.read() {
        if turn.is_whole_cube() {
            start(&sounds.rotate, 0.45, 1.0);
            continue;
        }
        // Never the same recording twice in a row.
        *last_variant = (*last_variant + fastrand::usize(1..5)) % 5;
        let volume = if *by == By::Setup { 0.35 } else { 0.7 };
        let speed = if *by == By::Setup { 1.35 } else { 0.96 + 0.08 * fastrand::f32() };
        start(&sounds.turns[*last_variant], volume, speed);
    }
    for sound in others.read() {
        match sound {
            Sound::Tap => start(&sounds.tap, 0.25, 1.0),
            Sound::Tick => start(&sounds.tick, 0.6, 1.0),
            Sound::Agreed => start(&sounds.step, 0.4, 1.0),
            Sound::Step if seen => start(&sounds.step, 0.4, 1.0),
            Sound::Wrong if seen => start(&sounds.wrong, 0.45, 1.0),
            Sound::Finished => start(&sounds.solved, 0.6, 1.0),
            Sound::Solved if seen => start(&sounds.solved, 0.6, 1.0),
            Sound::Record if seen => start(&sounds.record, 0.7, 1.0),
            Sound::Step | Sound::Wrong | Sound::Solved | Sound::Record => {}
        }
    }
}
