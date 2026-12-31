//! Frame traces shared across the original and modular schedules.
use super::*;
use crate::actions::{Accepted, Tab};
use crate::view::View;
use bevy::camera::{CameraProjection, RenderTargetInfo};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseWheel;
use bevy::picking::hover::HoverMap;
use bevy::window::{CursorMoved, WindowFocused};
use gameplay::Command;

#[test]
fn buffered_keys_start_and_finish_once_in_order_in_one_frame() {
    let mut session = Session::new();
    for (letter, repeat) in [("r", false), ("r", true), ("u", false), ("f", false)] {
        session.0.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
            logical_key: Key::Character(letter.into()),
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
    }
    session.frame(250);
    let receipts = session.get::<Messages<Accepted>>();
    let starts = session.get::<Messages<TurnBegan>>();
    let finishes = session.get::<Messages<TurnFinished>>();
    let expected = parse_sequence("R U F").unwrap();
    let mut accepted = receipts.get_cursor();
    let mut began = starts.get_cursor();
    let mut ended = finishes.get_cursor();
    let ordered: Vec<_> = accepted.read(receipts).map(|a| a.0).collect();
    let motions: Vec<_> = began.read(starts).map(|s| (s.id, s.turn, s.by)).collect();
    let settled: Vec<_> = ended.read(finishes).map(|s| (s.id, s.turn, s.by)).collect();
    assert_eq!(ordered, expected.iter().copied().map(Command::Turn).collect::<Vec<_>>());
    assert_eq!(motions, settled);
    assert_eq!(motions.iter().map(|m| m.1).collect::<Vec<_>>(), expected);
    assert_eq!(session.get::<Game>().session.moves(), 3);
    assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&expected));
    session.frame(16);
    assert_eq!(accepted.read(session.get::<Messages<Accepted>>()).count(), 0);
    assert_eq!(began.read(session.get::<Messages<TurnBegan>>()).count(), 0);
    assert_eq!(ended.read(session.get::<Messages<TurnFinished>>()).count(), 0);
}

// A front-on camera and a stationary root let us exercise real hit testing
// and projection without creating a graphics device.
fn with_pointer() -> Session {
    let mut session = Session::new();
    session
        .0
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<HoverMap>()
        .add_message::<CursorMoved>()
        .add_message::<MouseWheel>()
        .add_plugins(crate::input::PointerPlugin);
    let world = session.0.world_mut();
    let (mut camera, mut transform) =
        world.query::<(&mut Camera, &mut GlobalTransform)>().single_mut(world).unwrap();
    camera.computed.target_info =
        Some(RenderTargetInfo { physical_size: UVec2::splat(800), scale_factor: 1.0 });
    camera.computed.clip_from_view =
        PerspectiveProjection { fov: View::FOV, ..default() }.get_clip_from_view();
    *transform = GlobalTransform::from_translation(Vec3::Z * 12.0);
    world.spawn((scene::CubeRoot, GlobalTransform::IDENTITY));
    session
}

fn mouse(session: &mut Session, x: f32, y: f32, down: bool) {
    let world = session.0.world_mut();
    world.write_message(CursorMoved {
        window: Entity::PLACEHOLDER,
        position: Vec2::new(x, y),
        delta: None,
    });
    let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
    buttons.clear();
    if down {
        buttons.press(MouseButton::Left);
    } else {
        buttons.release(MouseButton::Left);
    }
    session.frame(16);
}

#[test]
fn sticker_motion_commits_on_release_unless_focus_was_lost() {
    for blurred in [false, true] {
        let mut session = with_pointer();
        mouse(&mut session, 400., 250., true);
        mouse(&mut session, 403., 250., true);
        assert!(session.get::<Puzzle>().is_idle());
        mouse(&mut session, 425., 250., true);
        mouse(&mut session, 680., 250., true);
        assert!(session.get::<Puzzle>().is_held());
        assert!(session.get::<Messages<Accepted>>().is_empty());
        if blurred {
            session
                .0
                .world_mut()
                .write_message(WindowFocused { window: Entity::PLACEHOLDER, focused: false });
        }
        mouse(&mut session, 680., 250., false);
        let count = usize::from(!blurred);
        assert_eq!(session.get::<Messages<Accepted>>().len(), count);
        assert_eq!(session.get::<Messages<TurnBegan>>().len(), count);
        session.frame(250);
        assert_eq!(session.get::<Messages<TurnFinished>>().len(), count);
        assert_eq!(session.get::<Puzzle>().cube.is_solved(), blurred);
        assert!(session.get::<Puzzle>().is_idle());
    }
}

#[test]
fn orbit_in_learn_returns_home_without_committing_a_turn() {
    let mut session = with_pointer();
    session.act(Action::Tab(Tab::Learn));
    session.frame(1000);
    mouse(&mut session, 20., 20., true);
    mouse(&mut session, 180., 100., true);
    assert!(session.get::<View>().travelled > 1.0);
    assert!((session.get::<View>().yaw - View::RIGHT.x).abs() > 0.1);
    mouse(&mut session, 180., 100., false);
    session.frame(1000);
    let view = session.get::<View>();
    assert!(Vec2::new(view.yaw, view.pitch).distance(View::RIGHT) < 0.001);
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Game>().session.moves(), 0);
}

// No audio device in this fixture. Count the entities submitted to the
// output plugin, using empty asset handles in place of decoded samples.
#[test]
fn muted_events_are_drained_and_each_new_motion_plays_once() {
    fn players(session: &mut Session) -> usize {
        let world = session.0.world_mut();
        world.query::<&AudioPlayer>().iter(world).count()
    }

    let mut session = Session::new();
    crate::sound::test_output(&mut session.0);
    session.turns("R U F");
    session.frame(250);
    assert_eq!(players(&mut session), 3);
    session.send(Action::ToggleSound);
    session.turns("D L");
    session.frame(250);
    assert_eq!(players(&mut session), 3);
    session.act(Action::ToggleSound);
    assert_eq!(players(&mut session), 4, "only the enable tap");
    session.frame(16);
    assert_eq!(players(&mut session), 4);
    session.turns("x");
    session.frame(250);
    assert_eq!(players(&mut session), 5);
}

#[test]
fn buffered_modifiers_apply_at_the_key_press() {
    use ButtonState::{Pressed, Released};
    let mut session = Session::new();
    for (key_code, logical_key, state) in [
        (KeyCode::ShiftLeft, Key::Shift, Pressed),
        (KeyCode::ShiftRight, Key::Shift, Pressed),
        (KeyCode::ShiftLeft, Key::Shift, Released),
        (KeyCode::KeyR, Key::Character("r".into()), Pressed),
        (KeyCode::ShiftRight, Key::Shift, Released),
        (KeyCode::KeyU, Key::Character("u".into()), Pressed),
        (KeyCode::SuperRight, Key::Super, Pressed),
        (KeyCode::KeyZ, Key::Character("z".into()), Pressed),
        (KeyCode::SuperRight, Key::Super, Released),
    ] {
        session.0.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    }
    session.frame(250);
    let actions = session.get::<Messages<Action>>();
    assert_eq!(
        actions.get_cursor().read(actions).copied().collect::<Vec<_>>(),
        [Action::Turn("R'".parse().unwrap()), Action::Turn("U".parse().unwrap()), Action::Undo]
    );
}

#[cfg(feature = "script")]
#[test]
fn scripted_shift_can_end_before_the_next_letter_in_a_frame() {
    let mut session = Session::new();
    let world = session.0.world_mut();
    world.spawn((Window::default(), bevy::window::PrimaryWindow));
    world.init_resource::<Messages<bevy::window::WindowEvent>>();
    assert!(crate::script::run_line(world, "type Rr"));
    session.frame(250);
    assert_eq!(session.get::<Game>().session.moves(), 2);
    assert!(session.get::<Puzzle>().cube.is_solved());
}

#[test]
fn release_and_repress_cannot_orphan_a_held_layer() {
    let mut session = with_pointer();
    mouse(&mut session, 400., 250., true);
    mouse(&mut session, 425., 250., true);
    mouse(&mut session, 680., 250., true);
    assert!(session.get::<Puzzle>().is_held());
    let world = session.0.world_mut();
    world.write_message(CursorMoved {
        window: Entity::PLACEHOLDER,
        position: Vec2::new(400., 250.),
        delta: None,
    });
    let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
    buttons.clear();
    buttons.release(MouseButton::Left);
    buttons.press(MouseButton::Left);
    session.frame(16);
    assert!(!session.get::<Puzzle>().is_held());
    assert_eq!(session.get::<Messages<Accepted>>().len(), 1);
    mouse(&mut session, 400., 250., false);
    session.frame(250);
    assert!(session.get::<Puzzle>().is_idle());
    assert_eq!(session.get::<Game>().session.moves(), 1);
}

#[test]
fn held_shift_is_forgotten_when_bevy_releases_keys_on_focus_loss() {
    use bevy::input::keyboard::{KeyboardFocusLost, keyboard_input_system};
    let mut session = Session::new();
    session
        .0
        .init_resource::<ButtonInput<Key>>()
        .add_message::<KeyboardFocusLost>()
        .add_systems(PreUpdate, keyboard_input_system);
    let press = |session: &mut Session, key_code, logical_key| {
        session.0.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        session.frame(16);
    };
    let mut cursor = session.get::<Messages<Action>>().get_cursor();
    press(&mut session, KeyCode::ShiftLeft, Key::Shift);
    press(&mut session, KeyCode::KeyR, Key::Character("r".into()));
    assert_eq!(
        cursor.read(session.get::<Messages<Action>>()).next(),
        Some(&Action::Turn("R'".parse().unwrap()))
    );
    session.0.world_mut().write_message(KeyboardFocusLost);
    session.frame(16);
    press(&mut session, KeyCode::KeyU, Key::Character("u".into()));
    assert_eq!(
        cursor.read(session.get::<Messages<Action>>()).next(),
        Some(&Action::Turn("U".parse().unwrap()))
    );
}

#[test]
fn idle_window_wakes_for_motion_and_waits_before_sleeping_again() {
    use bevy::winit::{UpdateMode, WinitSettings};
    let mut session = Session::new();
    session.0.init_resource::<WinitSettings>().add_plugins(crate::window::LifecyclePlugin);
    let modes = |s: &Session, expected| {
        let settings = s.get::<WinitSettings>();
        assert_eq!(settings.focused_mode, expected);
        assert_eq!(settings.unfocused_mode, expected);
    };
    let idle = UpdateMode::reactive_low_power(Duration::from_secs(1));
    session.frame(3500);
    modes(&session, UpdateMode::Continuous);
    session.frame(1500);
    modes(&session, idle);
    session.turns("R");
    session.frame(16);
    modes(&session, UpdateMode::Continuous);
    session.frame(399);
    modes(&session, UpdateMode::Continuous);
    session.frame(1);
    modes(&session, idle);

    session.act(pattern("six-spots"));
    modes(&session, UpdateMode::Continuous);
    session.settle();
    session.frame(1100);
    modes(&session, idle);
    session.turns("D");
    session.settle();
    session.frame(1100);
    assert!(session.get::<Game>().clock_runs());
    modes(&session, UpdateMode::Continuous);
}
