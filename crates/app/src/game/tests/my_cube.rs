//! My Cube next to a running game: neither may touch the other.
use super::*;
use crate::actions::{Accepted, Screen, Tab};
use crate::my_cube::{Block, Intent, Page, Question, Search, Swatch, Workspace};
use crate::sound::Sound;
use crate::view::View;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::window::{CursorMoved, WindowEvent};
use cube::Face;

/// With the modifier held down around the key, as a keyboard sends it.
pub fn send(session: &mut Session, held: Option<KeyCode>, key: Key) {
    let mut write = |key_code, logical_key, state| {
        session.0.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    };
    if let Some(code) = held {
        write(
            code,
            Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            ButtonState::Pressed,
        );
    }
    write(KeyCode::F35, key.clone(), ButtonState::Pressed);
    write(KeyCode::F35, key, ButtonState::Released);
    if let Some(code) = held {
        write(
            code,
            Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            ButtonState::Released,
        );
    }
}

pub fn letter(session: &mut Session, held: Option<KeyCode>, letter: &str) {
    send(session, held, Key::Character(letter.into()));
}

fn key(session: &mut Session, key: Key) {
    send(session, None, key);
    session.frame(16);
}

pub const COMMAND: Option<KeyCode> = Some(KeyCode::SuperLeft);
pub const SHIFT: Option<KeyCode> = Some(KeyCode::ShiftLeft);

fn tab(session: &Session) -> Tab {
    session.get::<Screen>().tab
}

fn intent(session: &mut Session, intent: Intent) {
    session.act(Action::MyCube(intent));
}

fn stickers(session: &Session) -> String {
    session.get::<Workspace>().stickers().expect("a cube on display")
}

pub fn letters(cube: &Cube) -> String {
    let letter = |face: Face| {
        Swatch::ALL.into_iter().find(|s| s.name() == face.color_name()).unwrap().letter()
    };
    cube.facelets().into_iter().map(letter).collect()
}

fn mixed() -> String {
    letters(&Cube::from_sequence(&parse_sequence("R U2 F' L D B2 U' R2 F").unwrap()))
}

/// Around the cube, then top and bottom.
const ORDER: [Face; 6] = [Face::F, Face::R, Face::B, Face::L, Face::U, Face::D];

pub fn open_editor(session: &mut Session) {
    letter(session, COMMAND, "5");
    session.frame(16);
    key(session, Key::Enter);
    key(session, Key::Enter);
    assert_eq!(stickers(session).matches('.').count(), 48);
}

/// All letters of a side arrive in one frame.
pub fn type_cube(session: &mut Session, cube: &str) {
    for side in ORDER {
        for (i, c) in cube[9 * side.index()..][..9].char_indices() {
            if i != 4 {
                letter(session, None, &c.to_lowercase().to_string());
            }
        }
        send(session, SHIFT, Key::ArrowRight);
        session.frame(16);
    }
}

#[test]
fn a_fifth_destination_leaves_the_four_shortcuts_alone() {
    let names: Vec<_> = Tab::ALL.iter().map(|(_, name)| *name).collect();
    assert_eq!(names, ["Play", "My Cube", "Learn", "Tutorial", "Scores"]);
    let mut session = Session::new();
    for from in ["1", "5"] {
        for (digit, there) in [
            ("2", Tab::Learn),
            ("3", Tab::Tutorial),
            ("4", Tab::Scores),
            ("5", Tab::MyCube),
            ("1", Tab::Play),
        ] {
            letter(&mut session, COMMAND, from);
            letter(&mut session, COMMAND, digit);
            session.frame(16);
            assert_eq!(tab(&session), there);
        }
    }
}

#[test]
fn the_first_cube_is_entered_and_confirmed_with_keys_alone() {
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    assert_eq!(stickers(&session), mixed());
    read(&mut session);
    key(&mut session, Key::Enter);
    read(&mut session);
    // Twice in the same frame, and once more later.
    send(&mut session, None, Key::Enter);
    send(&mut session, None, Key::Enter);
    session.frame(16);
    assert_eq!(letters(session.get::<Workspace>().agreed().unwrap()), mixed());
    assert_eq!(sounds(&session, Sound::Agreed), 1);
    intent(&mut session, Intent::Confirm);
    assert_eq!(letters(session.get::<Workspace>().agreed().unwrap()), mixed());
    // Only the cube in My Cube has changed.
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Save>().boards.is_empty());
    assert!(session.get::<Messages<Accepted>>().is_empty());
}

#[test]
fn stickers_and_a_live_solve_never_replace_each_other() {
    let mut session = Session::new();
    session.act(pattern("six-spots"));
    session.settle();
    session.turns("D U'");
    session.settle();
    let before = session.get::<Puzzle>().cube.clone();
    let elapsed = session.get::<Game>().reading();
    open_editor(&mut session);

    // The keys and buttons of Play, all in one go.
    for c in ["n", "h", "r", "l", "u", "d", "f", "b", "m", "e", "s", "x", "y", "z"] {
        letter(&mut session, None, c);
    }
    letter(&mut session, COMMAND, "z");
    for k in [Key::Backspace, Key::Space, Key::ArrowLeft, Key::ArrowRight] {
        send(&mut session, None, k);
    }
    session.turns("R U");
    for action in [
        Action::Setup(Setup::Random),
        Action::Reset,
        Action::Undo,
        Action::Stop,
        Action::Hint,
        Action::Solve(Method::Shortest),
        Action::Chapter(gameplay::ChapterId::HandleTheCube),
        Action::Demo { sequence: "R", yellow_up: false },
    ] {
        session.send(action);
    }
    session.frame(16);
    session.settle();
    assert_eq!(tab(&session), Tab::MyCube);
    assert_eq!(session.get::<Puzzle>().cube, before);
    assert_eq!(session.get::<Game>().phase(), Phase::Solving);
    assert_eq!(session.get::<Game>().session.moves(), 2);
    assert!(session.get::<Game>().reading() > elapsed, "the clock does not wait");
    let entered = stickers(&session);
    assert_ne!(entered.matches('.').count(), 48);

    // Back in Play, late edits stay out and the solve still counts.
    session.send(Action::Tab(Tab::Play));
    session.send(Action::MyCube(Intent::Clear));
    session.frame(16);
    session.turns("B F' L R' D U'");
    session.settle();
    assert!(matches!(session.get::<Game>().phase(), Phase::Done(_)));
    assert_eq!(session.get::<Save>().boards["six-spots"].human()[0].moves, 8);
    session.act(Action::Setup(Setup::Random));
    session.settle();
    letter(&mut session, COMMAND, "5");
    session.frame(16);
    assert_eq!(stickers(&session), entered);
}

/// A visit neither stops the computer nor costs it the score, whenever it starts.
#[test]
fn the_computer_goes_on_and_keeps_its_score_behind_my_cube() {
    for early in [true, false] {
        let mut session = Session::new();
        session.act(pattern("tetris"));
        session.settle();
        session.act(Action::Solve(Method::Shortest));
        while !early && session.get::<Playback>().turns_done() < 2 {
            session.run_jobs();
            session.frame(16);
        }
        let computing = matches!(session.get::<Game>().phase(), Phase::Computing(_));
        assert_eq!(computing, early);
        session.act(Action::Tab(Tab::MyCube));
        session.settle();
        assert_eq!(tab(&session), Tab::MyCube);
        assert!(session.get::<Puzzle>().cube.is_solved());
        assert!(matches!(session.get::<Game>().phase(), Phase::Done(_)));
        assert_eq!(session.get::<Save>().boards["tetris"].computer().len(), 1);
        // The solution is still there to step through.
        session.act(Action::Tab(Tab::Play));
        session.act(Action::Back);
        session.settle();
        assert!(!session.get::<Puzzle>().cube.is_solved());
    }
}

/// The nine large stickers without a window, where the layout would put them.
fn with_stickers() -> Session {
    let mut session = Session::new();
    session
        .0
        .add_message::<WindowEvent>()
        .add_systems(Update, ui::paint.in_set(crate::frame::Frame::Pointer));
    open_editor(&mut session);
    session.0.world_mut().spawn(ui::stand_in_panel());
    session
}

fn centre(index: usize) -> Vec2 {
    ui::stand_in_centre(index % 9)
}

fn show_side(session: &mut Session, side: Face) {
    intent(session, Intent::Side(side));
    let world = session.0.world_mut();
    let old: Vec<_> = world.query_filtered::<Entity, With<ui::Sticker>>().iter(world).collect();
    for entity in old {
        world.despawn(entity);
    }
    for i in 0..9 {
        world.spawn(ui::stand_in_sticker(9 * side.index() + i));
    }
}

fn move_to(session: &mut Session, position: Vec2) {
    session.0.world_mut().write_message(WindowEvent::CursorMoved(CursorMoved {
        window: Entity::PLACEHOLDER,
        position,
        delta: None,
    }));
}

fn button(session: &mut Session, state: ButtonState) {
    session.0.world_mut().write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
        button: MouseButton::Left,
        state,
        window: Entity::PLACEHOLDER,
    }));
}

fn face(letter: char) -> Face {
    Face::ALL.into_iter().find(|face| face.color_name().to_uppercase().starts_with(letter)).unwrap()
}

#[test]
fn keys_clicks_and_strokes_enter_the_same_54_stickers() {
    let cube = mixed();
    let mut typed = Session::new();
    open_editor(&mut typed);
    type_cube(&mut typed, &cube);

    let mut clicked = with_stickers();
    for side in Face::ALL {
        show_side(&mut clicked, side);
        for (i, c) in cube[9 * side.index()..][..9].char_indices() {
            clicked.send(Action::MyCube(Intent::Brush(Some(face(c)))));
            move_to(&mut clicked, centre(i));
            button(&mut clicked, ButtonState::Pressed);
            button(&mut clicked, ButtonState::Released);
            clicked.frame(16);
        }
    }

    // Every colour in one stroke from its first to its last sticker, which
    // also crosses others. Those are painted over later.
    let mut dragged = with_stickers();
    for side in Face::ALL {
        show_side(&mut dragged, side);
        let wanted: Vec<char> = cube[9 * side.index()..][..9].chars().collect();
        for row in 0..3 {
            for (first, c) in wanted[3 * row..][..3].iter().enumerate() {
                dragged.send(Action::MyCube(Intent::Brush(Some(face(*c)))));
                move_to(&mut dragged, centre(3 * row + first));
                button(&mut dragged, ButtonState::Pressed);
                move_to(&mut dragged, centre(3 * row + 2));
                button(&mut dragged, ButtonState::Released);
                // The pointer moves on without painting.
                move_to(&mut dragged, centre(8 - 3 * row));
                dragged.frame(16);
            }
        }
    }
    for session in [&typed, &clicked, &dragged] {
        assert_eq!(stickers(session), cube);
    }
}

#[test]
fn a_stroke_stays_on_its_side_and_ends_with_the_button_or_the_focus() {
    let mut session = with_stickers();
    show_side(&mut session, Face::F);
    intent(&mut session, Intent::Brush(Some(Face::R)));
    move_to(&mut session, centre(0));
    button(&mut session, ButtonState::Pressed);
    session.frame(16);
    show_side(&mut session, Face::R);
    move_to(&mut session, centre(2));
    session.frame(16);
    assert_eq!(&stickers(&session)[9..27], "....R....R...G....");
    show_side(&mut session, Face::F);
    session.0.world_mut().write_message(WindowEvent::WindowFocused(bevy::window::WindowFocused {
        window: Entity::PLACEHOLDER,
        focused: false,
    }));
    move_to(&mut session, centre(8));
    session.frame(16);
    assert_eq!(&stickers(&session)[18..27], "R...G....");
    // The About dialog is in front of the stickers.
    session.act(Action::About(true));
    move_to(&mut session, centre(1));
    button(&mut session, ButtonState::Pressed);
    session.frame(16);
    assert_eq!(&stickers(&session)[18..27], "R...G....");
}

#[test]
fn looking_around_in_my_cube_does_not_rename_the_puzzle() {
    let mut session = Session::new();
    session.turns("R F");
    session.settle();
    session.frame(1000);
    let puzzle = session.get::<Puzzle>().cube.clone();
    let seen = (session.get::<View>().yaw, session.get::<View>().pitch);
    open_editor(&mut session);
    for side in ORDER.into_iter().chain([Face::B]) {
        intent(&mut session, Intent::Side(side));
        session.frame(1000);
        assert_eq!(session.get::<Puzzle>().cube, puzzle);
    }
    assert!((session.get::<View>().yaw - seen.0).abs() > 1.0);
    session.act(Action::Tab(Tab::Play));
    let view = session.get::<View>();
    assert!(Vec2::new(view.yaw, view.pitch).distance(seen.into()) < 0.01);
    session.frame(1000);
    assert_eq!(session.get::<Puzzle>().cube, puzzle);
}

#[test]
fn the_picture_shows_the_stickers_and_gives_the_puzzle_back() {
    let mut session = Session::new();
    assert!(session.get::<scene::Preview>().stickers().is_none());
    open_editor(&mut session);
    letter(&mut session, None, "r");
    session.frame(16);
    let shown = session.get::<scene::Preview>().stickers().unwrap();
    assert_eq!(shown[18].swatch, Some(Swatch::Red));
    assert_eq!(shown.iter().filter(|s| s.swatch.is_some()).count(), 7);
    session.act(Action::Tab(Tab::Learn));
    assert!(session.get::<scene::Preview>().stickers().is_none());
}

#[test]
fn a_search_runs_beside_the_interface_and_stops_with_the_page() {
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    letter(&mut session, None, "t");
    session.frame(16);
    let turned = stickers(&session);
    read(&mut session);
    intent(&mut session, Intent::Check);
    session.act(Action::MyCube(Intent::Search));
    assert!(session.get::<Search>().is_busy());
    // Stopped before it could answer.
    intent(&mut session, Intent::Cancel);
    assert!(!session.get::<Search>().is_busy());
    session.run_jobs();
    session.frame(16);
    assert_eq!(stickers(&session), turned);

    intent(&mut session, Intent::Search);
    session.run_jobs();
    session.frame(16);
    assert!(!session.get::<Search>().is_busy());
    assert_eq!(stickers(&session), turned, "a suggestion changes nothing");
    read(&mut session);
    key(&mut session, Key::Enter);
    assert_eq!(stickers(&session), mixed());
}

pub fn title(session: &Session) -> String {
    let page = Page::new(session.get::<Workspace>());
    let mut titles = page.blocks.iter().filter_map(|block| match block {
        Block::Title(title) => Some(title.clone()),
        Block::Card(blocks) => blocks.iter().find_map(|block| match block {
            Block::Title(title) => Some(title.clone()),
            _ => None,
        }),
        _ => None,
    });
    titles.next_back().expect("every page has a title")
}

fn is_agreed(session: &Session) -> bool {
    session.get::<Workspace>().agreed().is_some()
}

/// How often it was heard in the last two frames.
fn sounds(session: &Session, sound: Sound) -> usize {
    let messages = session.get::<Messages<Sound>>();
    messages.get_cursor().read(messages).filter(|heard| **heard == sound).count()
}

/// Between the two presses of a slow double click
const HALF_A_LOOK: u64 = 300;

/// Long enough to read a page that has just come up
pub fn read(session: &mut Session) {
    session.frame(16);
    pass(session, 1000);
}

/// At ten frames a second, the slowest that counts in full.
fn pass(session: &mut Session, millis: u64) {
    for _ in 0..millis / 100 {
        session.frame(100);
    }
}

/// The next page can have a button where the last one had another.
#[test]
fn a_second_press_answers_nothing_that_nobody_has_seen() {
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    read(&mut session);
    // A double click on Check
    let mut redraws = session.get::<Messages<bevy::window::RequestRedraw>>().get_cursor_current();
    intent(&mut session, Intent::Check);
    let redraws = redraws.read(session.get::<Messages<bevy::window::RequestRedraw>>()).count();
    assert_eq!(redraws, 1, "the time to read starts at once");
    pass(&mut session, HALF_A_LOOK);
    intent(&mut session, Intent::Confirm);
    assert_eq!((title(&session).as_str(), is_agreed(&session)), ("Is this your cube?", false));
    // and back again
    intent(&mut session, Intent::Edit);
    assert_eq!(title(&session), "Is this your cube?");
    read(&mut session);
    intent(&mut session, Intent::Edit);
    read(&mut session);
    // Return, Return
    key(&mut session, Key::Enter);
    pass(&mut session, HALF_A_LOOK);
    key(&mut session, Key::Enter);
    assert_eq!((title(&session).as_str(), is_agreed(&session)), ("Is this your cube?", false));
    read(&mut session);
    key(&mut session, Key::Enter);
    assert_eq!((title(&session).as_str(), is_agreed(&session)), ("One moment", true));

    // A slow frame does not count as time to read, whether or not others came
    // before it.
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    read(&mut session);
    intent(&mut session, Intent::Check);
    for quick in 0..5 {
        read(&mut session);
        intent(&mut session, Intent::Edit);
        read(&mut session);
        intent(&mut session, Intent::Check);
        (0..quick).for_each(|_| session.frame(16));
        session.send(Action::MyCube(Intent::Confirm));
        session.frame(2000);
        assert_eq!(title(&session), "Is this your cube?", "{quick}");
    }
    // Neither does the time behind the About dialog or another tab.
    for (away, back) in [
        (Action::About(true), Action::About(false)),
        (Action::Tab(Tab::Play), Action::Tab(Tab::MyCube)),
    ] {
        session.act(away);
        read(&mut session);
        session.act(back);
        pass(&mut session, HALF_A_LOOK);
        intent(&mut session, Intent::Confirm);
        assert_eq!(title(&session), "Is this your cube?");
    }
}

/// Telling somebody that a cube cannot be solved takes a second look.
#[test]
fn a_double_click_does_not_count_as_looking_again() {
    let mut session = Session::new();
    open_editor(&mut session);
    let solved = letters(&Cube::solved());
    let mut flipped: Vec<char> = solved.chars().collect();
    flipped.swap(7, 19);
    type_cube(&mut session, &flipped.into_iter().collect::<String>());
    read(&mut session);
    intent(&mut session, Intent::Check);
    let problem = title(&session);
    pass(&mut session, HALF_A_LOOK);
    intent(&mut session, Intent::Edit);
    assert_eq!(title(&session), problem, "a double click on Check");
    read(&mut session);
    intent(&mut session, Intent::Edit);
    pass(&mut session, HALF_A_LOOK);
    intent(&mut session, Intent::Check);
    assert_eq!(title(&session), "Top: white side");
    read(&mut session);
    intent(&mut session, Intent::Check);
    assert_eq!(title(&session), "An edge is flipped");
}

#[test]
fn a_double_click_on_delete_does_not_answer_the_question() {
    let mut session = Session::new();
    open_editor(&mut session);
    letter(&mut session, None, "w");
    key(&mut session, Key::Escape);
    let id = session.get::<Workspace>().newest().unwrap();
    read(&mut session);
    intent(&mut session, Intent::Ask(Question::Delete(id)));
    pass(&mut session, HALF_A_LOOK);
    intent(&mut session, Intent::Yes);
    assert_eq!(title(&session), "Delete “Quick cube 1”?");
    read(&mut session);
    intent(&mut session, Intent::Yes);
    assert!(session.get::<Workspace>().newest().is_none());
}

#[test]
fn keys_in_one_frame_act_on_the_page_they_reach() {
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    read(&mut session);
    key(&mut session, Key::Enter);
    read(&mut session);
    let page = Page::new(session.get::<Workspace>());
    let change = page.controls().iter().position(|c| c.label == "Change a sticker").unwrap();
    for _ in 0..=change {
        send(&mut session, None, Key::Tab);
    }
    send(&mut session, None, Key::Enter);
    session.frame(16);
    assert_eq!((title(&session).as_str(), is_agreed(&session)), ("Front: green side", false));
}

#[test]
fn a_running_clock_in_play_does_not_move_the_grid() {
    let mut session = Session::new();
    session.act(Action::ToggleInspection);
    if !session.get::<Save>().settings.inspection {
        session.act(Action::ToggleInspection);
    }
    session.act(Action::Setup(Setup::Random));
    open_editor(&mut session);
    let editor = |session: &Session| {
        let page = Page::new(session.get::<Workspace>());
        page.blocks.iter().position(|block| matches!(block, Block::Editor(_))).unwrap()
    };
    assert!(!session.get::<Game>().clock_runs());
    let before = editor(&session);
    for _ in 0..10_000 {
        session.run_jobs();
        session.frame(16);
        if matches!(session.get::<Game>().phase(), Phase::Inspecting { .. }) {
            break;
        }
    }
    assert!(matches!(session.get::<Game>().phase(), Phase::Inspecting { .. }));
    session.frame(16);
    assert_eq!(editor(&session), before);
    // The next page has room for it.
    key(&mut session, Key::Escape);
    let words = format!("{:?}", Page::new(session.get::<Workspace>()));
    assert!(words.contains("still on the clock"), "{words}");
}

#[test]
fn a_drag_and_the_zoom_stay_in_my_cube() {
    use crate::input::Hand;
    let mut session = Session::new();
    session.frame(5000);
    let distance = session.get::<View>().distance;
    session.act(Action::Tab(Tab::MyCube));
    *session.0.world_mut().resource_mut::<Hand>() = Hand::LookingAround { last: Vec2::ZERO };
    session.0.world_mut().resource_mut::<View>().zoom_by(5.0);
    for _ in 0..200 {
        session.frame(16);
    }
    assert!((session.get::<View>().distance - distance).abs() > 1.0);
    session.act(Action::Tab(Tab::Play));
    assert!(matches!(session.get::<Hand>(), Hand::Free));
    for _ in 0..200 {
        session.frame(16);
    }
    assert!((session.get::<View>().distance - distance).abs() < 0.05);
}

#[test]
fn layers_that_nobody_sees_are_silent() {
    let mut session = Session::new();
    crate::sound::test_output(&mut session.0);
    let players = |session: &mut Session| {
        let world = session.0.world_mut();
        world.query::<&AudioPlayer>().iter(world).count()
    };
    session.turns("R U F");
    session.act(Action::Tab(Tab::MyCube));
    session.settle();
    assert_eq!(session.get::<Game>().session.moves(), 3);
    assert_eq!(players(&mut session), 1, "only the tap for the tab");
}

/// Escape always leads back, but not everybody who presses it has read the page.
#[test]
fn leaving_a_page_at_once_does_not_count_as_looking_again() {
    let mut session = Session::new();
    open_editor(&mut session);
    let mut flipped: Vec<char> = letters(&Cube::solved()).chars().collect();
    flipped.swap(7, 19);
    type_cube(&mut session, &flipped.into_iter().collect::<String>());
    read(&mut session);
    key(&mut session, Key::Enter);
    let first = title(&session);
    for (wait, last) in [(0, first.as_str()), (100, &first), (1000, "An edge is flipped")] {
        pass(&mut session, wait);
        key(&mut session, Key::Escape);
        assert_eq!(title(&session), "Top: white side");
        read(&mut session);
        key(&mut session, Key::Enter);
        assert_eq!(title(&session), last, "after {wait} ms");
    }
    // That much has been read, and going back at once does not undo it.
    key(&mut session, Key::Escape);
    read(&mut session);
    key(&mut session, Key::Enter);
    assert_eq!(title(&session), "An edge is flipped");
}

/// A fanfare while the learner compares a cube would seem to be about that cube.
#[test]
fn the_computer_finishes_without_a_fanfare_behind_my_cube() {
    for away in [true, false] {
        let mut session = Session::new();
        session.turns("R U F");
        session.settle();
        session.act(Action::Solve(Method::Shortest));
        if away {
            session.act(Action::Tab(Tab::MyCube));
        }
        let mut heard = session.get::<Messages<Sound>>().get_cursor_current();
        crate::sound::test_output(&mut session.0);
        session.frame(16);
        let players = |session: &mut Session| {
            let world = session.0.world_mut();
            world.query::<&AudioPlayer>().iter(world).count()
        };
        let before = players(&mut session);
        let mut finished = 0;
        for _ in 0..5000 {
            session.run_jobs();
            session.frame(16);
            finished += heard
                .read(session.get::<Messages<Sound>>())
                .filter(|sound| matches!(sound, Sound::Solved))
                .count();
        }
        assert_eq!(finished, 1);
        // Three turns and the fanfare, unless nobody sees them.
        assert_eq!(players(&mut session) - before, if away { 0 } else { 4 });
    }
}

/// Frames keep coming until a page has been read, and not one longer.
#[test]
fn a_page_that_has_been_read_or_is_out_of_sight_draws_no_frames() {
    let mut session = Session::new();
    open_editor(&mut session);
    let mut cursor = session.get::<Messages<bevy::window::RequestRedraw>>().get_cursor_current();
    let mut wanted = |session: &mut Session| {
        cursor.clear(session.get::<Messages<bevy::window::RequestRedraw>>());
        session.frame(100);
        cursor.read(session.get::<Messages<bevy::window::RequestRedraw>>()).count() > 0
    };
    intent(&mut session, Intent::Cancel);
    assert!(wanted(&mut session));
    read(&mut session);
    assert!(!wanted(&mut session), "read");
    intent(&mut session, Intent::New);
    assert!(wanted(&mut session));
    session.act(Action::About(true));
    assert!(!wanted(&mut session), "behind the About dialog");
    session.act(Action::About(false));
    assert!(wanted(&mut session));
    session.act(Action::Tab(Tab::Play));
    assert!(!wanted(&mut session), "in another tab");
}

/// The step of a demonstration in the tutorial, for example.
#[test]
fn only_my_cube_is_heard_in_my_cube() {
    for (tab, sound, heard) in [
        (Tab::Tutorial, Sound::Step, 1),
        (Tab::MyCube, Sound::Step, 0),
        (Tab::MyCube, Sound::Wrong, 0),
        (Tab::MyCube, Sound::Tap, 1),
        (Tab::MyCube, Sound::Agreed, 1),
        // The time to look at the cube is running out.
        (Tab::MyCube, Sound::Tick, 1),
    ] {
        let mut session = Session::new();
        crate::sound::test_output(&mut session.0);
        session.act(Action::Tab(tab));
        let players = |session: &mut Session| {
            let world = session.0.world_mut();
            world.query::<&AudioPlayer>().iter(world).count()
        };
        let before = players(&mut session);
        session.0.world_mut().write_message(sound);
        session.frame(16);
        assert_eq!(players(&mut session) - before, heard, "{tab:?} {sound:?}");
    }
}

#[test]
fn confirming_a_cube_can_be_heard() {
    let mut session = Session::new();
    open_editor(&mut session);
    type_cube(&mut session, &mixed());
    read(&mut session);
    key(&mut session, Key::Enter);
    read(&mut session);
    let mut heard = session.get::<Messages<Sound>>().get_cursor_current();
    key(&mut session, Key::Enter);
    assert_eq!(title(&session), "One moment");
    let heard: Vec<_> = heard.read(session.get::<Messages<Sound>>()).copied().collect();
    assert_eq!(heard, [Sound::Agreed]);
}
