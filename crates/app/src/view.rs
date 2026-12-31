//! The cube turns in front of a fixed camera so the studio reflections
//! glide over the tiles. The gesture adapter owns pointer state.

use crate::actions::{Screen, Tab};
use crate::coach::Coach;
use crate::frame::Frame;
use crate::game::{Game, Phase};
use crate::input::Hand;
use crate::lessons::Pieces;
use crate::my_cube::Workspace;
use crate::playback::Playback;
use crate::puzzle::Puzzle;
use crate::scene::{Highlight, MainCamera};
use bevy::prelude::*;
use cube::{Axis, Cube, Rot, Vec3i};
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .init_resource::<Highlight>()
            .add_systems(Update, (hold_still, settle).chain().in_set(Frame::View))
            .add_systems(Update, point_out.in_set(Frame::Presentation));
    }
}

/// How the cube is held in front of the camera.
#[derive(Resource)]
pub struct View {
    /// Radians. Between -90° and 0° the viewer sees F on the left and R on the
    /// right.
    pub yaw: f32,
    pub pitch: f32,
    /// Camera position: how far away, and how far the cube is raised.
    pub distance: f32,
    pub lift: f32,
    target: Vec2,
    /// Larger is closer. 1 fits the cube into the free area.
    zoom: f32,
    /// Part of the scene's height that is taken by labels at the top and by the
    /// timer and the turns at the bottom.
    pub covered: Vec2,
    /// Width of the scene divided by its height.
    aspect: f32,
    /// Where the cube swings back to when let go, if it should.
    pub home: Option<Vec2>,
    /// How far the user has looked around in total, for the tutorial.
    pub travelled: f32,
}

impl View {
    pub const FOV: f32 = 0.45;
    /// Room for the cube in any position, corners included, in cubie widths.
    const CUBE_SIZE: f32 = 5.0;
    pub const RIGHT: Vec2 = Vec2::new(-0.62, 0.50);
    /// Shows the left side instead, for steps that work there.
    pub const LEFT: Vec2 = Vec2::new(0.62, 0.50);

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_x(self.pitch) * Quat::from_rotation_y(self.yaw)
    }

    pub fn look(&mut self, at: Vec2) {
        self.target = at;
    }

    pub fn orbit(&mut self, moved: Vec2) {
        const PITCH_LIMIT: f32 = 1.35;
        const RADIANS_PER_PIXEL: f32 = 0.0085;
        self.target.x += moved.x * RADIANS_PER_PIXEL;
        self.target.y =
            (self.target.y + moved.y * RADIANS_PER_PIXEL).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        self.travelled += moved.length() * RADIANS_PER_PIXEL;
    }

    pub fn zoom_by(&mut self, amount: f32) {
        self.zoom = (self.zoom * (amount * 0.08).exp()).clamp(0.55, 1.5);
    }

    pub fn is_moving(&self) -> bool {
        let (distance, lift) = self.framing();
        self.target.distance(Vec2::new(self.yaw, self.pitch)) > 0.001
            || (distance - self.distance).abs() + (lift - self.lift).abs() > 0.004
    }

    /// Distance and lift that put the cube in the middle of the free area and
    /// make it as large as fits.
    fn framing(&self) -> (f32, f32) {
        let free = (1.0 - self.covered.x - self.covered.y).max(0.3);
        // Height of the visible part of the world at the cube.
        let visible = (Self::CUBE_SIZE / free).max(Self::CUBE_SIZE / self.aspect) / self.zoom;
        let distance = visible / (2.0 * (Self::FOV / 2.0).tan());
        (distance, (self.covered.y - self.covered.x) / 2.0 * visible)
    }
}

impl Default for View {
    fn default() -> Self {
        View {
            yaw: Self::RIGHT.x - 0.5,
            pitch: Self::RIGHT.y - 0.2,
            distance: 17.0,
            lift: 0.0,
            target: Self::RIGHT,
            zoom: 1.0,
            covered: Vec2::new(0.1, 0.2),
            aspect: 1.0,
            home: None,
            travelled: 0.0,
        }
    }
}

/// Eases the view towards its target, and keeps the names of the sides true.
///
/// When the user has walked around far enough that another side is in front, the
/// cube is renamed as if it had been picked up that way: F is always the side
/// facing the viewer on the left, whatever its colour.
fn settle(
    time: Res<Time>,
    hand: Res<Hand>,
    mut view: ResMut<View>,
    mut puzzle: ResMut<Puzzle>,
    mut game: ResMut<Game>,
    mut playback: ResMut<Playback>,
    (coach, screen): (Res<Coach>, Res<Screen>),
    camera: Single<&Camera, With<MainCamera>>,
) {
    let aspect = camera.logical_viewport_size().map_or(1.0, |size| size.x / size.y);
    if view.aspect != aspect {
        view.aspect = aspect;
    }
    if view.is_moving() {
        let ease = 1.0 - (-time.delta_secs() * 14.0).exp();
        let glide = 1.0 - (-time.delta_secs() * 7.0).exp();
        let (distance, lift) = view.framing();
        view.yaw = view.yaw.lerp(view.target.x, ease);
        view.pitch = view.pitch.lerp(view.target.y, ease);
        view.distance = view.distance.lerp(distance, glide);
        view.lift = view.lift.lerp(lift, glide);
    }

    // A pending solution uses the names of the faces at the start of the search.
    // Once loaded, playback.rename can keep it in sync with the view again.
    let may_rename = screen.tab != Tab::MyCube
        && view.home.is_none()
        && !coach.is_active()
        && puzzle.is_idle()
        && !matches!(*hand, Hand::OnSticker { .. } | Hand::Turning { .. });
    // A little past the corner, so that it does not flip back and forth.
    const SLACK: f32 = 0.15;
    let quarters: i8 = if view.yaw > SLACK {
        1
    } else if view.yaw < -FRAC_PI_2 - SLACK {
        -1
    } else {
        0
    };
    if may_rename && quarters != 0 && game.session.uncounted_turn().is_ok() {
        let by = Rot::quarter_turns(Axis::Y, quarters);
        puzzle.rename(&by);
        playback.rename(&by);
        let angle = quarters as f32 * FRAC_PI_2;
        view.yaw -= angle;
        view.target.x -= angle;
    }
}
/// Lights up what the current explanation is about.
fn point_out(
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
        next.show_step(coach.focus());
    } else if let Some(step) = playback.current().filter(|step| step.turn.is_some()) {
        next.show_step(&step.group.focus);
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

/// Where the puzzle was seen from before My Cube took its place, and where My
/// Cube looks now.
struct Aside {
    puzzle: Vec2,
    zoom: f32,
    look: (Vec2, bool, u32),
}

/// Explanations say "in front" and "on the right", so the cube must not be left
/// lying the other way round while one is on screen.
fn hold_still(
    screen: Res<Screen>,
    coach: Res<Coach>,
    playback: Res<Playback>,
    game: Res<Game>,
    workspace: Res<Workspace>,
    mut aside: Local<Option<Aside>>,
    mut view: ResMut<View>,
) {
    if screen.tab == Tab::MyCube {
        let look = workspace.look();
        if aside.as_ref().is_none_or(|aside| aside.look != look) {
            let (puzzle, zoom) =
                aside.as_ref().map_or((view.target, view.zoom), |aside| (aside.puzzle, aside.zoom));
            *aside = Some(Aside { puzzle, zoom, look });
            let (at, held, _) = look;
            // The short way round, after any number of full turns.
            let turns = ((view.target.x - at.x) / TAU).round();
            let at = at + Vec2::X * turns * TAU;
            view.look(at);
            view.home = held.then_some(at);
        }
        return;
    }
    if let Some(aside) = aside.take() {
        // The puzzle is back in the same frame, seen as it was. Gliding there
        // would pass other corners, and those rename its sides.
        view.look(aside.puzzle);
        (view.yaw, view.pitch) = aside.puzzle.into();
        view.zoom = aside.zoom;
        view.home = None;
    }
    // A completed solution can still be reviewed with Back. Renaming its
    // turns would leave references to "front" and "right" in the old frame.
    let explaining = coach.is_active()
        || playback.current().is_some_and(|step| !step.group.text.is_empty())
        || (playback.is_loaded() && matches!(game.phase(), Phase::Idle | Phase::Demo { .. }))
        || (matches!(screen.tab, Tab::Learn | Tab::Tutorial) && !game.clock_runs());
    if !explaining {
        if view.home.is_some() {
            view.home = None;
        }
        return;
    }
    let home = if coach.is_active() { coach.side() } else { View::RIGHT };
    if view.home != Some(home) {
        view.home = Some(home);
        view.look(home);
    }
}
