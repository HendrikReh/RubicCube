//! Looking at the cube and turning it by hand: mouse, trackpad and keyboard.
//!
//! The cube turns in front of a fixed camera, like a cube held in the hand, so
//! the studio's reflections glide over the tiles.

use crate::actions::Screen;
use crate::coach::Coach;
use crate::game::{Game, Phase};
use crate::playback::Playback;
use crate::puzzle::{By, Puzzle, TurnBegan, axis_vector};
use crate::scene::{CubeRoot, MainCamera};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::CursorMoved;
use cube::{Axis, Turn, Vec3i};
use std::f32::consts::FRAC_PI_2;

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
    const PITCH_LIMIT: f32 = 1.35;

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_x(self.pitch) * Quat::from_rotation_y(self.yaw)
    }

    pub fn look(&mut self, at: Vec2) {
        self.target = at;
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

/// What the pressed pointer is doing.
#[derive(Resource, Default)]
pub enum Hand {
    #[default]
    Free,
    LookingAround {
        last: Vec2,
    },
    /// On a sticker, but it is not clear yet which way the layer should go.
    OnSticker {
        start: Vec2,
        point: Vec3,
        normal: Vec3,
        cell: Vec3i,
    },
    Turning {
        start: Vec2,
        /// Direction on screen in which the layer moves.
        along: Vec2,
        radians_per_pixel: f32,
        /// Recent angular speed, for flicks.
        speed: f32,
        angle: f32,
    },
}

/// Movement in pixels before a press on a sticker becomes a turn.
const DRAG_THRESHOLD: f32 = 7.0;

/// Where the pointer was last seen, in logical pixels of the window. During a
/// drag it may be outside.
#[derive(Resource, Default)]
pub struct Cursor(Option<Vec2>);

pub fn follow_cursor(mut moves: MessageReader<CursorMoved>, mut cursor: ResMut<Cursor>) {
    if let Some(last) = moves.read().last() {
        cursor.0 = Some(last.position);
    }
}

pub fn pointer(
    cursor: Res<Cursor>,
    buttons: Res<ButtonInput<MouseButton>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    root: Single<&GlobalTransform, With<CubeRoot>>,
    hover: Res<HoverMap>,
    ui: Query<(), With<Node>>,
    game: Res<Game>,
    time: Res<Time>,
    mut hand: ResMut<Hand>,
    mut puzzle: ResMut<Puzzle>,
    mut view: ResMut<View>,
    mut began: MessageWriter<TurnBegan>,
) {
    let (camera, camera_transform) = *camera;
    let cursor = cursor.0;

    if buttons.just_pressed(MouseButton::Left)
        && let Some(cursor) = cursor
    {
        let over_ui =
            hover.get(&PointerId::Mouse).is_some_and(|hits| hits.keys().any(|e| ui.contains(*e)));
        let in_scene = camera.logical_viewport_rect().is_some_and(|rect| rect.contains(cursor));
        if in_scene && !over_ui {
            let hit = camera
                .viewport_to_world(camera_transform, cursor)
                .ok()
                .and_then(|ray| hit_cube(ray, &root));
            *hand = match hit {
                Some((point, normal, cell)) if game.accepts_turns() => {
                    Hand::OnSticker { start: cursor, point, normal, cell }
                }
                _ => Hand::LookingAround { last: cursor },
            };
        }
    }

    if !buttons.pressed(MouseButton::Left) {
        match *hand {
            Hand::Free => return,
            Hand::Turning { speed, .. } => {
                if let Some(turn) = puzzle.release(speed) {
                    began.write(TurnBegan { turn, by: By::Player });
                }
            }
            Hand::LookingAround { .. } => {
                if let Some(home) = view.home {
                    view.look(home);
                }
            }
            Hand::OnSticker { .. } => {}
        }
        *hand = Hand::Free;
        return;
    }

    let Some(cursor) = cursor else { return };
    match &mut *hand {
        Hand::Free => {}
        Hand::LookingAround { last } => {
            let moved = cursor - *last;
            if moved != Vec2::ZERO {
                *last = cursor;
                view.target.x += moved.x * 0.0085;
                view.target.y =
                    (view.target.y + moved.y * 0.0085).clamp(-View::PITCH_LIMIT, View::PITCH_LIMIT);
                view.travelled += moved.length() * 0.0085;
            }
        }
        Hand::OnSticker { start, point, normal, cell } => {
            let moved = cursor - *start;
            // While another layer settles, wait and take hold right after.
            if moved.length() < DRAG_THRESHOLD || !puzzle.is_idle() {
                return;
            }
            let on_screen =
                |p: Vec3| camera.world_to_viewport(camera_transform, root.transform_point(p)).ok();
            let best = Axis::ALL
                .into_iter()
                .map(axis_vector)
                .filter(|t| t.dot(*normal).abs() < 0.5)
                .filter_map(|tangent| {
                    let per_unit =
                        on_screen(*point + tangent * 0.5)? - on_screen(*point - tangent * 0.5)?;
                    let fit = moved.dot(per_unit.normalize_or_zero()).abs();
                    Some((fit, tangent, per_unit))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, tangent, per_unit)) = best else { return };
            // Turning by a positive angle about this axis moves the grabbed
            // point along the tangent.
            let about = normal.cross(tangent);
            let index = about.abs().max_position();
            let sign = about[index].signum();
            let axis = Axis::ALL[index];
            if puzzle.grab(axis, 1 << (cell[index] + 1)) {
                *hand = Hand::Turning {
                    start: *start,
                    along: per_unit.normalize_or_zero(),
                    radians_per_pixel: sign * FRAC_PI_2 / 2.3 / per_unit.length().max(1.0),
                    speed: 0.0,
                    angle: 0.0,
                };
            }
        }
        Hand::Turning { start, along, radians_per_pixel, speed, angle } => {
            let now = (cursor - *start).dot(*along) * *radians_per_pixel;
            let dt = time.delta_secs().max(0.001);
            *speed = speed.lerp((now - *angle) / dt, (dt * 25.0).min(1.0));
            *angle = now;
            puzzle.drag_to(now);
        }
    }
}

/// Where a ray meets the cube, in the cube's own frame: point, outward normal
/// and the cell behind it.
fn hit_cube(ray: Ray3d, root: &GlobalTransform) -> Option<(Vec3, Vec3, Vec3i)> {
    const HALF: f32 = 1.52;
    let to_local = root.affine().inverse();
    let origin = to_local.transform_point3(ray.origin);
    let direction = to_local.transform_vector3(*ray.direction);
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for i in 0..3 {
        let a = (-HALF - origin[i]) / direction[i];
        let b = (HALF - origin[i]) / direction[i];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    if !(near <= far && near > 0.0) {
        return None;
    }
    let point = origin + direction * near;
    let index = point.abs().max_position();
    let mut normal = Vec3::ZERO;
    normal[index] = point[index].signum();
    let cell = point.to_array().map(|c| c.round().clamp(-1.0, 1.0) as i8);
    Some((point, normal, cell))
}

pub fn zoom(
    mut wheel: MessageReader<MouseWheel>,
    cursor: Res<Cursor>,
    camera: Single<&Camera, With<MainCamera>>,
    screen: Res<Screen>,
    mut view: ResMut<View>,
) {
    for event in wheel.read() {
        let over_scene = cursor
            .0
            .zip(camera.logical_viewport_rect())
            .is_some_and(|(cursor, rect)| rect.contains(cursor));
        if over_scene && !screen.about {
            let amount = match event.unit {
                MouseScrollUnit::Line => event.y * 0.5,
                MouseScrollUnit::Pixel => event.y * 0.02,
            };
            view.zoom = (view.zoom * (amount * 0.08).exp()).clamp(0.55, 1.5);
        }
    }
}

/// Letters turn the side they stand for. They are read as typed, not by key
/// position, so they are right on every keyboard layout.
pub fn keyboard(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    game: Res<Game>,
    screen: Res<Screen>,
    mut puzzle: ResMut<Puzzle>,
) {
    let command = held.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
    let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for key in keys.read() {
        if key.state != ButtonState::Pressed || key.repeat || command {
            continue;
        }
        if screen.about || !game.accepts_turns() {
            continue;
        }
        let Key::Character(typed) = &key.logical_key else { continue };
        let symbol = match typed.to_lowercase().as_str() {
            s @ ("r" | "l" | "u" | "d" | "f" | "b" | "m" | "e" | "s") => s.to_uppercase(),
            s @ ("x" | "y" | "z") => s.to_owned(),
            _ => continue,
        };
        let turn: Turn = symbol.parse().expect("all of these are turns");
        puzzle.push(if shift { turn.inverse() } else { turn }, By::Player);
    }
}

/// Eases the view towards its target, and keeps the names of the sides true.
///
/// When the user has walked around far enough that another side is in front, the
/// cube is renamed as if it had been picked up that way: F is always the side
/// facing the viewer on the left, whatever its colour.
pub fn settle(
    time: Res<Time>,
    hand: Res<Hand>,
    mut view: ResMut<View>,
    mut puzzle: ResMut<Puzzle>,
    mut game: ResMut<Game>,
    mut playback: ResMut<Playback>,
    coach: Res<Coach>,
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
    let may_rename = game.phase != Phase::Computing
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
    if may_rename && quarters != 0 {
        let by = Turn::new(Axis::Y, Turn::ALL_LAYERS, quarters).rotation();
        puzzle.rename(&by);
        playback.rename(&by);
        game.rename(&by);
        let angle = quarters as f32 * FRAC_PI_2;
        view.yaw -= angle;
        view.target.x -= angle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_the_front() {
        let ray = Ray3d::new(Vec3::new(1.0, -1.0, 10.0), Dir3::NEG_Z);
        let (_, normal, cell) = hit_cube(ray, &GlobalTransform::IDENTITY).unwrap();
        assert_eq!((normal, cell), (Vec3::Z, [1, -1, 1]));
        let miss = Ray3d::new(Vec3::new(3.0, 0.0, 10.0), Dir3::NEG_Z);
        assert!(hit_cube(miss, &GlobalTransform::IDENTITY).is_none());
    }
}
