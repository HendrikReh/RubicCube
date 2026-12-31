//! My Cube with Bevy's own layout, text and picking, but without a window.
use super::my_cube::{open_editor, read, title, type_cube};
use super::*;
use crate::actions::{Screen, Tab};
use crate::my_cube::{Intent, Page, Workspace};
use bevy::camera::RenderTargetInfo;
use bevy::input::{ButtonState, mouse::MouseButtonInput};
use bevy::ui::UiGlobalTransform;
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};
use cube::Face;

/// A window of this size, in logical pixels.
fn laid_out(size: UVec2) -> Session {
    let mut session = Session::new();
    session
        .0
        .add_plugins((
            bevy::asset::AssetPlugin::default(),
            bevy::transform::TransformPlugin,
            bevy::input::InputPlugin,
            bevy::window::WindowPlugin { primary_window: Some(default()), ..default() },
        ))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_asset::<Mesh>()
        .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
        .add_plugins((
            bevy::text::TextPlugin,
            bevy::camera::visibility::VisibilityPlugin,
            bevy::input_focus::InputFocusPlugin,
            bevy::input_focus::InputDispatchPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
            bevy::picking::input::PointerInputPlugin,
            bevy::ui::UiPlugin,
            bevy::ui_widgets::UiWidgetsPlugins,
            ui::UiPlugin,
        ));
    session.0.finish();
    session.0.cleanup();
    session.frame(16);
    resize(&mut session, size);
    session.frame(16);
    session.frame(16);
    session
}

fn bounds(node: &ComputedNode, place: &UiGlobalTransform) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(place.translation * scale, node.size() * scale)
}

/// Where the button with this action is.
fn button(session: &mut Session, action: Action) -> Rect {
    let world = session.0.world_mut();
    let mut buttons = world.query::<(&Action, &ComputedNode, &UiGlobalTransform)>();
    let found: Vec<_> =
        buttons.iter(world).filter(|(a, ..)| **a == action).map(|(_, n, t)| bounds(n, t)).collect();
    assert_eq!(found.len(), 1, "{action:?}");
    found[0]
}

const SMALL: UVec2 = UVec2::new(960, 640);

fn scroll(session: &mut Session) -> Mut<'_, ScrollPosition> {
    let world = session.0.world_mut();
    let mut panels = world.query::<(&mut ScrollPosition, &Node)>();
    let mut found: Vec<_> = panels
        .iter_mut(world)
        .filter(|(_, node)| node.overflow.y == OverflowAxis::Scroll)
        .map(|(position, _)| position)
        .collect();
    assert_eq!(found.len(), 1);
    found.pop().unwrap()
}

/// The reason why an answer takes a moment: the two buttons share their place.
#[test]
fn a_double_click_on_check_is_not_an_agreement() {
    let mut session = laid_out(UVec2::new(1280, 820));
    open_editor(&mut session);
    let solved: String =
        Cube::solved().facelets().iter().map(|f| f.color_name()[..1].to_uppercase()).collect();
    type_cube(&mut session, &solved);
    read(&mut session);
    let check = button(&mut session, Action::MyCube(Intent::Check));
    session.act(Action::MyCube(Intent::Check));
    session.frame(16);
    let agree = button(&mut session, Action::MyCube(Intent::Confirm));
    assert!(agree.contains(check.center()));
    session.act(Action::MyCube(Intent::Confirm));
    assert_eq!(title(&session), "Is this your cube?");
}

#[test]
fn long_names_stay_in_their_boxes() {
    let name = "W".repeat(64);
    let mut session = laid_out(SMALL);
    let inside = |session: &mut Session, page: &str| {
        session.frame(16);
        session.frame(16);
        let world = session.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &UiGlobalTransform, &ChildOf)>();
        let mut boxes = world.query::<(&ComputedNode, &UiGlobalTransform)>();
        let mut seen = 0;
        for (text, node, place, parent) in texts.iter(world) {
            if text.contains("WWWW") && node.size().x > 0.0 {
                let (node, place) = (bounds(node, place), boxes.get(world, parent.0).unwrap());
                let around = bounds(place.0, place.1);
                assert!(
                    node.max.x <= around.max.x + 0.5 && node.max.y <= around.max.y + 0.5,
                    "{page}: {node:?} in {around:?}"
                );
                seen += 1;
            }
        }
        assert!(seen > 0, "{page}");
    };
    session.act(Action::Tab(Tab::MyCube));
    let act = |session: &mut Session, intent| session.act(Action::MyCube(intent));
    act(&mut session, Intent::NameCube);
    for _ in 0..name.len() {
        act(&mut session, Intent::Type(crate::my_cube::Key::Insert('W')));
    }
    inside(&mut session, "being typed");
    act(&mut session, Intent::Submit);
    act(&mut session, Intent::Enter);
    act(&mut session, Intent::Write(Face::U));
    inside(&mut session, "above the picture");
    let id = session.get::<Workspace>().newest().unwrap();
    act(&mut session, Intent::Cancel);
    inside(&mut session, "in the list");
    act(&mut session, Intent::Ask(crate::my_cube::Question::Delete(id)));
    inside(&mut session, "in the question");
}

/// Everything redraws the page, and with it the button in focus.
#[test]
fn only_a_moving_focus_scrolls_the_page() {
    let mut session = laid_out(SMALL);
    open_editor(&mut session);
    session.act(Action::MyCube(Intent::Focus { back: true }));
    session.frame(16);
    assert!(scroll(&mut session).y > 0.0, "the last button is below the edge");
    scroll(&mut session).y = 0.0;
    for colour in [Face::R, Face::U] {
        session.act(Action::MyCube(Intent::Brush(Some(colour))));
        session.frame(16);
    }
    assert_eq!(scroll(&mut session).y.to_bits(), 0.0_f32.to_bits());
    session.act(Action::MyCube(Intent::Focus { back: false }));
    session.act(Action::MyCube(Intent::Focus { back: true }));
    session.frame(16);
    assert!(scroll(&mut session).y > 0.0);
}

/// Press and release the left button of the mouse there.
fn click(session: &mut Session, at: Vec2) {
    let world = session.0.world_mut();
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).unwrap();
    let mut send = |event| {
        world.write_message::<WindowEvent>(event);
    };
    send(CursorMoved { window, position: at, delta: None }.into());
    for state in [ButtonState::Pressed, ButtonState::Released] {
        send(MouseButtonInput { button: MouseButton::Left, state, window }.into());
    }
    session.frame(16);
}

/// Somebody clicks everything twice, as on a desktop.
#[test]
fn the_second_press_of_a_double_click_never_reaches_the_next_page() {
    let solved: String =
        Cube::solved().facelets().iter().map(|f| f.color_name()[..1].to_uppercase()).collect();
    let mut flipped: Vec<char> = solved.chars().collect();
    flipped.swap(7, 19);
    let flipped: String = flipped.into_iter().collect();
    let cube = |session: &Session| session.get::<Workspace>().stickers();
    let mut twice = 0;
    for size in [UVec2::new(1280, 820), SMALL] {
        for (entered, way) in [(&solved, "home"), (&solved, "ready"), (&flipped, "problem")] {
            let mut session = laid_out(size);
            open_editor(&mut session);
            type_cube(&mut session, entered);
            session.act(Action::MyCube(Intent::Brush(Some(Face::B))));
            read(&mut session);
            let id = session.get::<Workspace>().newest().unwrap();
            let pressed = match way {
                "home" => {
                    session.act(Action::MyCube(Intent::Cancel));
                    Intent::Resume(id)
                }
                _ => {
                    session.act(Action::MyCube(Intent::Check));
                    Intent::Edit
                }
            };
            let page = title(&session);
            read(&mut session);
            session.frame(16);
            let area = button(&mut session, Action::MyCube(pressed));
            for (x, y) in (0..5).flat_map(|x| (0..5).map(move |y| (x, y))) {
                let part = Vec2::new(x as f32, y as f32) / 4.0;
                // The corners are round.
                let at = area.min + 5.0 + (area.size() - 10.0) * part;
                for jitter in [Vec2::ZERO, Vec2::new(3.0, 2.0)] {
                    click(&mut session, at);
                    assert_ne!(title(&session), page, "{way}: a click at {at} works");
                    session.frame(100);
                    let before = Page::new(session.get::<Workspace>());
                    click(&mut session, at + jitter);
                    assert_eq!(cube(&session).as_ref(), Some(entered), "{way} at {at}");
                    let after = Page::new(session.get::<Workspace>());
                    assert_eq!(after, before, "{way} at {at}");
                    twice += 1;
                    // Back to where the button is.
                    read(&mut session);
                    session.act(Action::MyCube(match way {
                        "home" => Intent::Cancel,
                        _ => Intent::Check,
                    }));
                    read(&mut session);
                    assert_eq!(title(&session).is_empty(), page.is_empty());
                    session.frame(16);
                }
            }
        }
    }
    assert_eq!(twice, 300);
}

/// Nothing else has to wait: not another place, and not the same button.
#[test]
fn quick_clicks_that_are_meant_are_not_lost() {
    let mut session = laid_out(UVec2::new(1280, 820));
    open_editor(&mut session);
    letter_by_letter(&mut session);
    session.act(Action::MyCube(Intent::Cancel));
    read(&mut session);
    let id = session.get::<Workspace>().newest().unwrap();
    session.frame(16);
    let resume = button(&mut session, Action::MyCube(Intent::Resume(id))).center();
    click(&mut session, resume);
    session.frame(16);
    let undo = button(&mut session, Action::MyCube(Intent::Undo)).center();
    assert!(undo.distance(resume) > 20.0);
    let entered = |session: &Session| {
        54 - session.get::<Workspace>().stickers().unwrap().matches('.').count()
    };
    let before = entered(&session);
    for left in 1..=3 {
        click(&mut session, undo);
        assert_eq!(entered(&session), before - left);
    }
}

fn letter_by_letter(session: &mut Session) {
    for face in [Face::U, Face::R, Face::F, Face::D] {
        session.act(Action::MyCube(Intent::Write(face)));
    }
}

#[test]
fn a_long_word_in_a_warning_stays_in_the_panel() {
    let mut session = laid_out(SMALL);
    session.act(Action::Tab(Tab::MyCube));
    session.act(Action::MyCube(Intent::New));
    session.act(Action::MyCube(Intent::Scramble));
    for _ in 0..120 {
        session.act(Action::MyCube(Intent::Type(crate::my_cube::Key::Insert('X'))));
    }
    session.act(Action::MyCube(Intent::Submit));
    session.frame(16);
    session.frame(16);
    let world = session.0.world_mut();
    let mut texts = world.query::<(&Text, &ComputedNode, &bevy::text::TextLayoutInfo)>();
    let mut seen = 0;
    for (text, node, drawn) in texts.iter(world) {
        if text.contains("XXXX") && node.size().x > 0.0 {
            assert!(drawn.size.x <= node.size().x + 0.5, "{} wide: {}", drawn.size.x, text.0);
            seen += 1;
        }
    }
    assert!(seen >= 2, "the line and the warning");
}

/// So fast that the page is only one frame old.
#[test]
fn the_very_next_frame_is_too_early_as_well() {
    let mut session = laid_out(UVec2::new(1280, 820));
    open_editor(&mut session);
    letter_by_letter(&mut session);
    let entered = session.get::<Workspace>().stickers();
    session.act(Action::MyCube(Intent::Cancel));
    read(&mut session);
    let id = session.get::<Workspace>().newest().unwrap();
    session.frame(16);
    let area = button(&mut session, Action::MyCube(Intent::Resume(id)));
    for (x, y) in (0..9).flat_map(|x| (0..9).map(move |y| (x, y))) {
        let at = area.min + 5.0 + (area.size() - 10.0) * Vec2::new(x as f32, y as f32) / 8.0;
        click(&mut session, at);
        let before = Page::new(session.get::<Workspace>());
        assert_ne!(title(&session), "My Cube");
        click(&mut session, at);
        assert_eq!(session.get::<Workspace>().stickers(), entered, "{at}");
        assert_eq!(Page::new(session.get::<Workspace>()), before, "{at}");
        read(&mut session);
        session.act(Action::MyCube(Intent::Cancel));
        read(&mut session);
        session.frame(16);
    }
}

/// Only My Cube puts another button under the pointer.
#[test]
fn a_double_click_in_play_takes_back_two_turns() {
    let mut session = laid_out(UVec2::new(1280, 820));
    session.turns("R U F");
    session.settle();
    session.frame(1000);
    session.frame(16);
    let after = |turns| Cube::from_sequence(&parse_sequence(turns).unwrap());
    let shows = |session: &Session| {
        let cube = &session.get::<Puzzle>().cube;
        ["", "R", "R U", "R U F"].into_iter().find(|turns| *cube == after(turns))
    };
    assert_eq!(shows(&session), Some("R U F"));
    let undo = button(&mut session, Action::Undo).center();
    // Bevy only releases a button that the pointer was on a frame earlier.
    let world = session.0.world_mut();
    let window = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world).unwrap();
    let there = CursorMoved { window, position: undo, delta: None };
    world.write_message::<WindowEvent>(there.into());
    session.frame(16);
    click(&mut session, undo);
    click(&mut session, undo);
    for _ in 0..200 {
        session.frame(16);
    }
    assert_eq!(shows(&session), Some("R"));
}

/// The one on the card, not the tab.
fn back_to_play(session: &mut Session) -> Rect {
    let world = session.0.world_mut();
    let mut buttons = world.query::<(&Action, &ComputedNode, &UiGlobalTransform)>();
    buttons
        .iter(world)
        .filter(|(action, ..)| **action == Action::Tab(Tab::Play))
        .map(|(_, node, place)| bounds(node, place))
        .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .unwrap()
}

/// "Random cube" comes up where "Back to Play" was.
#[test]
fn a_double_click_on_the_way_back_keeps_the_solve() {
    for size in [UVec2::new(1280, 820), SMALL] {
        let mut session = laid_out(size);
        session.act(Action::Setup(Setup::Random));
        session.settle();
        session.turns("R U F");
        session.settle();
        let cube = session.get::<Puzzle>().cube.clone();
        for part in 0..12 {
            for gap in [0, 160, 320, 480] {
                session.act(Action::Tab(Tab::MyCube));
                read(&mut session);
                session.frame(16);
                let area = back_to_play(&mut session);
                let at = Vec2::new(
                    area.center().x,
                    area.min.y + 2.0 + (area.height() - 4.0) * part as f32 / 11.0,
                );
                click(&mut session, at);
                assert_eq!(session.get::<Screen>().tab, Tab::Play);
                for _ in 0..gap / 16 {
                    session.frame(16);
                }
                click(&mut session, at);
                session.frame(16);
                assert_eq!(session.get::<Game>().phase(), Phase::Solving, "{part} {gap}");
                assert_eq!(session.get::<Puzzle>().cube, cube, "{part} {gap}");
                assert_eq!(session.get::<Screen>().tab, Tab::Play);
            }
        }
    }
}

/// Only the time since the press counts, whatever happened to the page.
#[test]
fn a_later_press_in_the_same_place_is_meant() {
    let mut session = laid_out(UVec2::new(1280, 820));
    open_editor(&mut session);
    session.act(Action::MyCube(Intent::Brush(Some(Face::B))));
    session.frame(16);
    let place = |session: &mut Session, index: usize| {
        let world = session.0.world_mut();
        let mut stickers =
            world.query::<(&ui::my_cube::Sticker, &ComputedNode, &UiGlobalTransform)>();
        let (_, node, place) = stickers.iter(world).find(|(s, ..)| s.0 == index).unwrap();
        bounds(node, place).center()
    };
    let colour =
        |session: &Session| session.get::<Workspace>().stickers().unwrap().chars().nth(18).unwrap();
    let at = place(&mut session, 18);
    // Away and back with the keyboard, quickly and after sitting still
    for (wait, frames, painted) in [(40, 5, false), (100, 7, true), (5000, 1, true)] {
        click(&mut session, at);
        assert_ne!(colour(&session), '.', "{wait}");
        for _ in 0..frames {
            session.frame(wait);
        }
        session.act(Action::MyCube(Intent::Undo));
        session.act(Action::MyCube(Intent::Cancel));
        let id = session.get::<Workspace>().newest().unwrap();
        session.act(Action::MyCube(Intent::Resume(id)));
        session.frame(16);
        assert_eq!(colour(&session), '.');
        click(&mut session, at);
        assert_eq!(colour(&session) != '.', painted, "{wait}");
        read(&mut session);
        if painted {
            session.act(Action::MyCube(Intent::Undo));
        }
    }
}

/// Holding back a double click takes frames, also in Play, but not for ever.
#[test]
fn frames_end_soon_after_the_way_back() {
    let mut session = laid_out(UVec2::new(1280, 820));
    session.act(Action::Setup(Setup::Random));
    session.settle();
    session.act(Action::Tab(Tab::MyCube));
    read(&mut session);
    session.frame(16);
    let back = back_to_play(&mut session).center();
    click(&mut session, back);
    let mut cursor = session.get::<Messages<bevy::window::RequestRedraw>>().get_cursor_current();
    let frames = (0..100).filter(|_| {
        session.frame(16);
        cursor.read(session.get::<Messages<bevy::window::RequestRedraw>>()).count() > 0
    });
    assert!((30..45).contains(&frames.count()));
}

/// On a screen without doubled pixels, bold letters below 13 px run together.
#[test]
fn every_word_is_large_enough_and_has_room() {
    let check = |session: &mut Session, page: &str| {
        session.frame(16);
        session.frame(16);
        let world = session.0.world_mut();
        let mut texts =
            world.query::<(&Text, &TextFont, &ComputedNode, &UiGlobalTransform, &ChildOf)>();
        let mut boxes = world.query::<(&ComputedNode, &UiGlobalTransform)>();
        let mut short = 0;
        // The letters on the stickers stand alone.
        for (text, font, node, place, parent) in
            texts.iter(world).filter(|(text, _, node, ..)| text.len() > 2 && node.size().x > 0.0)
        {
            let FontSize::Px(size) = font.font_size else { panic!("{page}: {}", text.0) };
            assert!(size >= 13.0, "{page}: {} has {size} px", text.0);
            let label = ["left", "above", "Erase", "white", "yellow", "orange", "Bottom"];
            if text.len() <= 12 && label.iter().any(|word| text.contains(word)) {
                let (words, around) = (bounds(node, place), boxes.get(world, parent.0).unwrap());
                let around = bounds(around.0, around.1);
                assert!(words.height() < 2.0 * size, "{page}: {} is broken in two", text.0);
                assert!(
                    around.contains(words.min + 0.5) && around.contains(words.max - 0.5),
                    "{page}: {} at {words:?} in {around:?}",
                    text.0
                );
                short += 1;
            }
        }
        assert!(short >= 4, "{page}: {short}");
    };
    let mut session = laid_out(SMALL);
    session.act(Action::Tab(Tab::MyCube));
    session.act(Action::MyCube(Intent::New));
    for face in Face::ALL {
        session.act(Action::MyCube(Intent::Centre(Some(face))));
        check(&mut session, "colours");
    }
    let mut session = laid_out(SMALL);
    open_editor(&mut session);
    for face in Face::ALL {
        session.act(Action::MyCube(Intent::Side(face)));
        for brush in Face::ALL {
            session.act(Action::MyCube(Intent::Brush(Some(brush))));
            check(&mut session, "stickers");
        }
    }
    session.act(Action::MyCube(Intent::Brush(None)));
    check(&mut session, "stickers");
}

/// Every page of a solve in the smallest window: nothing sticks out, and the
/// one thing to do is in sight without scrolling.
#[test]
fn a_solve_fits_the_smallest_window() {
    use crate::my_cube::Planner;
    let plan = |session: &mut Session| {
        loop {
            session.run_jobs();
            session.frame(16);
            if !session.get::<Planner>().is_busy() {
                break;
            }
        }
        read(session);
    };
    let inside = |session: &mut Session, name: &str| {
        session.frame(16);
        session.frame(16);
        let world = session.0.world_mut();
        let mut texts = world.query::<(&Text, &ComputedNode, &bevy::text::TextLayoutInfo)>();
        for (text, node, drawn) in texts.iter(world) {
            // The space at the end of a line counts, although nobody sees it.
            let fits = drawn.size.x <= node.size().x + 6.0;
            assert!(
                node.size().x == 0.0 || fits,
                "{name}: {} in {}: {}",
                drawn.size.x,
                node.size().x,
                text.0
            );
        }
        let mut boxes = world.query::<(&ComputedNode, &UiGlobalTransform)>();
        for (node, place) in boxes.iter(world) {
            let area = bounds(node, place);
            assert!(area.max.x <= SMALL.x as f32 + 0.5, "{name}: {area:?}");
        }
    };
    let fits = |session: &mut Session, name: &str| {
        inside(session, name);
        let page = Page::new(session.get::<Workspace>());
        let primary = page.controls().iter().find(|c| c.is_primary()).map(|c| c.action);
        if let Some(action) = primary {
            let area = button(session, action);
            assert!(area.max.y <= SMALL.y as f32 - 8.0, "{name}: {area:?}");
        }
    };
    let mixed = Cube::from_sequence(&parse_sequence("R U2 F' L D B2 U' R2 F").unwrap());
    let mut session = laid_out(SMALL);
    open_editor(&mut session);
    type_cube(&mut session, &super::my_cube::letters(&mixed));
    read(&mut session);
    session.act(Action::MyCube(Intent::Check));
    read(&mut session);
    session.act(Action::MyCube(Intent::Confirm));
    plan(&mut session);
    // The whole lesson, turn by turn
    let mut turns = 0;
    let done = |session: &Session| {
        let page = Page::new(session.get::<Workspace>());
        page.controls().iter().find(|c| c.label == "Done").map(|c| c.action)
    };
    let mut around = false;
    while let Some(action) = done(&session) {
        let name = format!("turn {turns}: {}", title(&session));
        fits(&mut session, &name);
        if turns == 20 && !around {
            around = true;
            use crate::my_cube::{Mode, Reveal};
            let ways: [&[Intent]; 9] = [
                &[Intent::Stuck],
                &[Intent::Stuck, Intent::Moved],
                &[Intent::Stuck, Intent::Rescan, Intent::Discard, Intent::Same],
                &[Intent::Earlier],
                &[Intent::Study],
                &[Intent::Short],
                &[Intent::Mode(Mode::Hint)],
                &[Intent::Mode(Mode::Hint), Intent::Reveal(Reveal::Goal)],
                &[Intent::Mode(Mode::Hint), Intent::Reveal(Reveal::Turns)],
            ];
            for way in ways {
                for intent in way {
                    session.act(Action::MyCube(*intent));
                    plan(&mut session);
                    fits(&mut session, &format!("{intent:?}"));
                }
                for _ in 0..3 {
                    // Out of whatever that was, and back into the solve.
                    session.act(Action::MyCube(Intent::Cancel));
                    read(&mut session);
                }
                let id = session.get::<Workspace>().newest().unwrap();
                session.act(Action::MyCube(Intent::Resume(id)));
                read(&mut session);
                session.act(Action::MyCube(Intent::Same));
                plan(&mut session);
                session.act(Action::MyCube(Intent::Mode(Mode::Teach)));
                plan(&mut session);
            }
            continue;
        }
        session.act(action);
        plan(&mut session);
        turns += 1;
        if title(&session).ends_with(" is done") {
            fits(&mut session, &format!("a stage after {turns}"));
            session.act(Action::MyCube(Intent::Now));
            read(&mut session);
        }
    }
    fits(&mut session, "the end");
    for chapter in gameplay::ChapterId::ALL {
        for way in [Intent::Cancel, Intent::Cancel, Intent::Course, Intent::Introduce(chapter)] {
            session.act(Action::MyCube(way));
        }
        let name = title(&session);
        assert_eq!(name, chapter.title());
        // Something to read, so the button at its end can be further down.
        inside(&mut session, &name);
    }
    session.act(Action::MyCube(Intent::Cancel));
    inside(&mut session, "all introductions");
    session.act(Action::MyCube(Intent::Cancel));
    let id = session.get::<Workspace>().newest().unwrap();
    session.act(Action::MyCube(Intent::Resume(id)));
    assert_eq!(title(&session), "Solved");
    assert!(turns > 60);
}

/// The text beside a film changes with every step, and nobody looks away from
/// the cube to follow a button that slides down.
#[test]
fn buttons_stay_where_they_are_while_the_text_changes() {
    for size in [UVec2::new(1280, 820), UVec2::new(960, 640)] {
        let mut session = laid_out(size);
        open_editor(&mut session);
        let mixed = Cube::from_sequence(&parse_sequence("R U2 F' L D B2 U' R2 F").unwrap());
        type_cube(&mut session, &super::my_cube::letters(&mixed));
        let act = |session: &mut Session, intent: Intent| {
            read(session);
            session.act(Action::MyCube(intent));
            session.run_jobs();
            session.frame(16);
            session.frame(16);
        };
        act(&mut session, Intent::Check);
        act(&mut session, Intent::Confirm);
        let places = |session: &mut Session, intents: &[Intent]| -> Vec<Rect> {
            intents.iter().map(|&intent| button(session, Action::MyCube(intent))).collect()
        };
        let texts = |session: &Session| Page::new(session.get::<Workspace>());

        act(&mut session, Intent::Study);
        act(&mut session, Intent::Play);
        let forward = Intent::Step { forward: true };
        let controls = [Intent::Step { forward: false }, Intent::Play, forward, Intent::Now];
        let (before, first) = (places(&mut session, &controls), texts(&session));
        for turn in 0..60 {
            act(&mut session, forward);
            assert_eq!(places(&mut session, &controls), before, "after {} turns", turn + 1);
        }
        assert_ne!(texts(&session), first);
        act(&mut session, Intent::Now);

        for _ in 0..12 {
            let page = Page::new(session.get::<Workspace>());
            let next = page.controls().iter().find(|c| c.is_primary()).unwrap().action;
            let Action::MyCube(next) = next else { panic!("{next:?}") };
            act(&mut session, next);
        }
        act(&mut session, Intent::Earlier);
        let controls = [Intent::Earlier, Intent::Later, Intent::Replay, Intent::Now];
        let (before, first) = (places(&mut session, &controls), texts(&session));
        for step in 0..12 {
            act(&mut session, Intent::Earlier);
            assert_eq!(places(&mut session, &controls), before, "{} steps back", step + 1);
        }
        assert_ne!(texts(&session), first);
    }
}

/// Does what `script.rs` does with a walk through My Cube, but without a window
/// or pictures. Returns the title of the page in every picture.
fn walk(steps: &str) -> Vec<(String, String)> {
    use super::my_cube::{COMMAND, SHIFT, letter, send};
    use crate::my_cube::{Planner, Projector, Search};
    use bevy::input::keyboard::Key;
    let mut size = UVec2::new(1280, 820);
    let mut session = laid_out(size);
    let mut pictures = Vec::new();
    let pass = |session: &mut Session, seconds: f32| {
        for _ in 0..(seconds / 0.05).round() as usize {
            session.frame(50);
        }
    };
    let point = |words: &[&str]| -> Vec2 {
        let at: Vec<f32> = words[..2].iter().map(|word| word.parse().unwrap()).collect();
        Vec2::new(at[0], at[1])
    };
    let lines = steps.lines().map(str::trim).enumerate();
    for (i, line) in lines.filter(|(_, line)| !line.is_empty() && !line.starts_with('#')) {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split_whitespace().collect();
        let page = title(&session);
        let here = format!("line {}, on the page {page:?}: {line}", i + 1);
        match command {
            "wait" => pass(&mut session, rest.parse().unwrap()),
            "until" => {
                // As patient as the script itself, in steps of a twentieth.
                let seconds: usize = words.get(1).map_or(30, |word| word.parse().unwrap());
                for left in (0..20 * seconds).rev() {
                    session.run_jobs();
                    session.frame(50);
                    let busy = session.get::<Planner>().is_busy()
                        || session.get::<Search>().is_busy()
                        || session.get::<Projector>().is_running();
                    if !busy {
                        break;
                    }
                    assert!(left > 0, "{here}: still busy");
                }
            }
            "press" => {
                let label = rest.trim_matches('"');
                let page = Page::new(session.get::<Workspace>());
                let found = page.controls().into_iter().find(|c| c.label == label);
                let Some(control) = found else {
                    let all: Vec<_> = page.controls().iter().map(|c| c.label.clone()).collect();
                    panic!("{here}: only {all:?}");
                };
                assert!(control.enabled, "{here}: there is nothing to press yet");
                let area = button(&mut session, control.action);
                let seen = area.min.y >= 0.0 && area.max.y <= size.y as f32;
                assert!(seen, "{here}: out of sight at {area:?}");
                // The pointer needs a moment to get there, as in the real window.
                pass(&mut session, 0.15);
                click(&mut session, area.center());
            }
            "click" => click(&mut session, point(&words)),
            "drag" => {
                let (from, to) = (point(&words), point(&words[2..]));
                stroke(&mut session, from, to);
            }
            "key" => {
                let (held, name) = match rest.split_once('-') {
                    Some(("Shift", name)) => (SHIFT, name),
                    Some(("Cmd", name)) => (COMMAND, name),
                    _ => (None, rest),
                };
                let key = match name {
                    "Space" => Key::Space,
                    "Escape" => Key::Escape,
                    "Enter" => Key::Enter,
                    "Tab" => Key::Tab,
                    "Left" => Key::ArrowLeft,
                    "Right" => Key::ArrowRight,
                    "Up" => Key::ArrowUp,
                    "Down" => Key::ArrowDown,
                    one => Key::Character(one.into()),
                };
                send(&mut session, held, key);
            }
            "type" => {
                for c in rest.chars() {
                    letter(&mut session, None, &c.to_string());
                }
            }
            "write" => {
                for c in rest.chars() {
                    let key =
                        if c == ' ' { Key::Space } else { Key::Character(c.to_string().into()) };
                    send(&mut session, None, key);
                }
            }
            "stickers" => {
                assert_eq!(session.get::<Workspace>().stickers().as_deref(), Some(rest), "{here}");
            }
            "size" => {
                size = UVec2::new(words[0].parse().unwrap(), words[1].parse().unwrap());
                resize(&mut session, size);
            }
            "shot" => {
                if rest == "turning.png" {
                    let done =
                        session.get::<Projector>().picture().turning().map_or(0.0, |t| t.done);
                    assert!((0.2..0.8).contains(&done), "{here}: {done} of the turn");
                }
                pictures.push((rest.to_owned(), page));
            }
            "quit" => return pictures,
            _ => panic!("{here}: unknown"),
        }
        pass(&mut session, 0.05);
    }
    panic!("the app would stay open");
}

fn stroke(session: &mut Session, from: Vec2, to: Vec2) {
    let world = session.0.world_mut();
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).unwrap();
    let send = |session: &mut Session, event: WindowEvent| {
        session.0.world_mut().write_message(event);
        session.frame(16);
    };
    let button = |state| MouseButtonInput { button: MouseButton::Left, state, window };
    send(session, CursorMoved { window, position: from, delta: None }.into());
    send(session, button(ButtonState::Pressed).into());
    for i in 1..=20 {
        let position = from.lerp(to, i as f32 / 20.0);
        send(session, CursorMoved { window, position, delta: None }.into());
    }
    send(session, button(ButtonState::Released).into());
}

fn resize(session: &mut Session, size: UVec2) {
    let world = session.0.world_mut();
    let mut cameras = world.query_filtered::<&mut Camera, With<IsDefaultUiCamera>>();
    for mut camera in cameras.iter_mut(world) {
        camera.computed.target_info =
            Some(RenderTargetInfo { physical_size: size, scale_factor: 1.0 });
    }
}

/// Taking the pictures opens a window on somebody's screen. Whether a walk
/// still works has to be known before that.
#[test]
fn the_walks_for_the_pictures_reach_every_page() {
    let entering = walk(include_str!("../../../../../art/screenshots/my-cube.txt"));
    let solving = walk(include_str!("../../../../../art/screenshots/my-cube-solve.txt"));
    let pages = [
        ("impossible.png", "This piece cannot be right"),
        ("turned.png", "Is the green side turned?"),
        ("ready.png", "Turn the whole cube"),
        ("small-missing.png", "45 stickers are missing"),
        ("small-ready.png", "Is this still your cube?"),
        ("small-stroke.png", "Front: green side"),
        ("introduction.png", "Read the moves"),
        ("grip.png", "Turn the whole cube"),
        ("turn.png", "Turn the front clockwise"),
        ("goal.png", "Does it look like this?"),
        ("watch.png", "The rest of the solve"),
        ("short.png", "A short way"),
        ("past.png", "You did this"),
        ("help.png", "Compare your cube"),
        ("changed.png", "Is this your cube now?"),
        ("done.png", "Stage 6 is done"),
        ("rounds.png", "Do these 8 turns"),
        ("again.png", "Is this still your cube?"),
        ("solved.png", "Solved"),
        ("small-turn.png", "Turn the front counterclockwise"),
        ("small-group.png", "Do these 2 turns"),
        ("small-goal.png", "Does it look like this?"),
    ];
    for (picture, title) in pages {
        let mut found = entering.iter().chain(&solving).filter(|(name, _)| name == picture);
        assert_eq!(found.next().map(|(_, page)| page.as_str()), Some(title), "{picture}");
        assert_eq!(found.next(), None, "{picture} means one page");
    }
}
