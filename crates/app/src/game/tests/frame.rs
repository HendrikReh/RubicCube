//! Frame traces shared across the original and modular schedules.
use super::*;
use crate::actions::{Accepted, Tab};
use crate::view::{self, View};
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
        .add_systems(
            Update,
            (view::follow_cursor, view::pointer, view::zoom)
                .chain()
                .before(crate::actions::shortcuts),
        );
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
