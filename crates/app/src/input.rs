//! Convert logical keys and pointer gestures into ordered actions. Only
//! preview motion and camera movement bypass the discrete command stream.

use crate::actions::{Action, Screen, Tab};
use crate::coach::Coach;
use crate::frame::Frame;
use crate::game::{Game, Setup};
use crate::my_cube::{self, Workspace};
use crate::puzzle::{Puzzle, axis_vector};
use crate::scene::{CubeRoot, MainCamera};
use crate::view::View;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::CursorMoved;
use cube::{Axis, Turn, Vec3i};
use std::f32::consts::FRAC_PI_2;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hand>().add_systems(Update, shortcuts.in_set(Frame::Keyboard));
    }
}

pub struct PointerPlugin;

impl Plugin for PointerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cursor>()
            .add_systems(Update, (follow_cursor, pointer, zoom).chain().in_set(Frame::Pointer));
    }
}

/// Read turns and shortcuts together so keys in one frame keep their order.
/// Logical letters follow the player's keyboard layout.
fn shortcuts(
    mut keys: MessageReader<KeyboardInput>,
    held: Res<ButtonInput<KeyCode>>,
    mut modifiers: Local<[bool; 4]>,
    screen: Res<Screen>,
    workspace: Res<Workspace>,
    mut actions: MessageWriter<Action>,
) {
    const MODIFIERS: [KeyCode; 4] =
        [KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::SuperLeft, KeyCode::SuperRight];
    // ButtonInput already reflects the end of the frame. Start with the
    // previous frame and replay both edges, including each side separately.
    for key in keys.read() {
        if let Some(index) = MODIFIERS.iter().position(|code| *code == key.key_code) {
            modifiers[index] = key.state == ButtonState::Pressed;
            continue;
        }
        let [left_shift, right_shift, left_command, right_command] = *modifiers;
        let shift = left_shift || right_shift;
        let command = left_command || right_command;
        if key.state != ButtonState::Pressed {
            continue;
        }
        let tab = match &key.logical_key {
            Key::Character(c) if command => match c.as_str() {
                "1" => Some(Tab::Play),
                "2" => Some(Tab::Learn),
                "3" => Some(Tab::Tutorial),
                "4" => Some(Tab::Scores),
                "5" => Some(Tab::MyCube),
                _ => None,
            },
            _ => None,
        };
        if screen.tab == Tab::MyCube && !screen.about && tab.is_none() {
            let press = my_cube::Press {
                key: &key.logical_key,
                text: key.text.as_deref(),
                shift,
                command,
                repeat: key.repeat,
            };
            my_cube::translate(&workspace, &press, |action| {
                actions.write(action);
            });
            continue;
        }
        if key.repeat {
            continue;
        }
        let action = match &key.logical_key {
            Key::Escape | Key::Enter if screen.about => Action::About(false),
            _ if screen.about => continue,
            Key::Character(c) if command => match (tab, c.to_lowercase().as_str()) {
                (Some(tab), _) => Action::Tab(tab),
                (None, "z") => Action::Undo,
                _ => continue,
            },
            Key::Character(c) => match c.to_lowercase().as_str() {
                "n" => Action::Setup(Setup::Random),
                "h" => Action::HintShortcut,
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
            Key::Space => Action::PlayPause,
            Key::ArrowRight => Action::Forward,
            Key::ArrowLeft => Action::Back,
            _ => continue,
        };
        actions.write(action);
    }
    // Bevy may clear pressed keys on focus loss without individual releases.
    *modifiers = MODIFIERS.map(|code| held.pressed(code));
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
        since: std::time::Duration,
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
struct Cursor(Option<Vec2>);

fn follow_cursor(mut moves: MessageReader<CursorMoved>, mut cursor: ResMut<Cursor>) {
    if let Some(last) = moves.read().last() {
        cursor.0 = Some(last.position);
    }
}

fn pointer(
    cursor: Res<Cursor>,
    buttons: Res<ButtonInput<MouseButton>>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    root: Single<&GlobalTransform, With<CubeRoot>>,
    hover: Res<HoverMap>,
    ui: Query<(), With<Node>>,
    game: Res<Game>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut hand: ResMut<Hand>,
    mut puzzle: ResMut<Puzzle>,
    mut view: ResMut<View>,
    coach: Res<Coach>,
    screen: Res<Screen>,
    mut actions: MessageWriter<Action>,
) {
    if screen.about {
        return;
    }
    let (camera, camera_transform) = *camera;
    let cursor = cursor.0;

    // Both edges can arrive in one update. Finish the previous gesture
    // before a new hit test can replace the hand that owns a held layer.
    let down = buttons.pressed(MouseButton::Left);
    if (buttons.just_released(MouseButton::Left) || !down) && !matches!(*hand, Hand::Free) {
        match std::mem::take(&mut *hand) {
            Hand::Turning { speed, since, .. } => {
                actions.write(Action::Release { speed, since });
            }
            Hand::LookingAround { .. } => {
                if let Some(home) = view.home {
                    view.look(home);
                }
            }
            Hand::OnSticker { .. } | Hand::Free => {}
        }
    }
    if !down {
        return;
    }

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
                Some((point, normal, cell))
                    if game.accepts_turns(&coach) && screen.tab != Tab::MyCube =>
                {
                    Hand::OnSticker { start: cursor, point, normal, cell }
                }
                _ => Hand::LookingAround { last: cursor },
            };
        }
    }

    let Some(cursor) = cursor else { return };
    match &mut *hand {
        Hand::Free => {}
        Hand::LookingAround { last } => {
            let moved = cursor - *last;
            if moved != Vec2::ZERO {
                *last = cursor;
                let travelled = view.travelled;
                view.orbit(moved);
                if screen.tab == Tab::MyCube {
                    // The tutorial asks to look at the puzzle, not at this.
                    view.travelled = travelled;
                }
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
            if game.accepts_turns(&coach) && puzzle.grab(axis, 1 << (cell[index] + 1)) {
                *hand = Hand::Turning {
                    since: real.elapsed(),
                    start: *start,
                    along: per_unit.normalize_or_zero(),
                    radians_per_pixel: sign * FRAC_PI_2 / 2.3 / per_unit.length().max(1.0),
                    speed: 0.0,
                    angle: 0.0,
                };
            }
        }
        Hand::Turning { start, along, radians_per_pixel, speed, angle, .. } => {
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

fn zoom(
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
            view.zoom_by(amount);
        }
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
