//! My Cube after quitting: what is there again, and what went wrong.
use super::my_cube::{open_editor, read, title, type_cube};
use super::*;
use crate::my_cube::{Block, Intent, Mode, Page, Question, Reveal, Shelf, Workspace};
use crate::sound::Sound;
use bevy::window::WindowFocused;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("rubiccube-keeping-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    /// The app, started in this folder.
    fn start(&self) -> Session {
        let mut session = Session::new();
        session.0.insert_resource(Shelf::at(Some(self.0.clone())));
        letter(&mut session, "5");
        assert_eq!(title(&session), "My Cube");
        assert!(words(&session).contains("Opening your cubes"));
        done(&mut session);
        assert!(words(&session).contains("Enter a cube"));
        session
    }
    fn sessions(&self) -> PathBuf {
        self.0.join("physical/sessions")
    }
    fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<_> =
            fs::read_dir(self.sessions()).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        files
    }
    fn lock(&self, locked: bool) {
        let mode = if locked { 0o500 } else { 0o700 };
        fs::set_permissions(self.sessions(), fs::Permissions::from_mode(mode)).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if self.sessions().exists() {
            self.lock(false);
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Cmd and this letter.
fn letter(session: &mut Session, digit: &str) {
    let tab = match digit {
        "5" => crate::actions::Tab::MyCube,
        _ => crate::actions::Tab::Play,
    };
    session.act(Action::Tab(tab));
}

/// Everything in the background is finished, on the disk as well.
fn done(session: &mut Session) {
    for _ in 0..1000 {
        session.run_jobs();
        session.frame(16);
        let idle = !session.get::<Shelf>().is_busy()
            && !session.get::<crate::my_cube::Planner>().is_busy();
        if idle {
            return;
        }
    }
    panic!("the background never rests");
}

fn words(session: &Session) -> String {
    format!("{:?}", Page::new(session.get::<Workspace>()))
}

fn ask(session: &mut Session, intent: Intent) {
    read(session);
    session.act(Action::MyCube(intent));
    done(session);
}

fn newest(session: &Session) -> crate::my_cube::Id {
    session.get::<Workspace>().newest().expect("a cube")
}

/// The button to say that the turns on display are done, past the pages that
/// only look back at a finished stage.
fn confirm(session: &mut Session) {
    if title(session).ends_with(" is done") {
        ask(session, Intent::Now);
    }
    let page = Page::new(session.get::<Workspace>());
    let action = page.controls().iter().find(|c| c.label == "Done").expect("a turn to do").action;
    read(session);
    session.act(action);
}

fn mixed() -> Cube {
    Cube::from_sequence(&parse_sequence("R U2 F' L D B2 U' R2 F").unwrap())
}

fn enter(session: &mut Session, cube: &Cube) {
    open_editor(session);
    type_cube(session, &super::my_cube::letters(cube));
}

fn agree(session: &mut Session) {
    ask(session, Intent::Check);
    ask(session, Intent::Confirm);
}

fn agreed(session: &Session) -> [cube::Face; 54] {
    session.get::<Workspace>().agreed().expect("an agreed cube").facelets()
}

/// What the page says to do next.
fn moves(session: &Session) -> Vec<Block> {
    let says = |block: &Block| matches!(block, Block::Title(_) | Block::Text(_) | Block::Card(_));
    Page::new(session.get::<Workspace>()).blocks.into_iter().filter(says).collect()
}

#[test]
fn stickers_are_still_there_after_quitting() {
    let folder = Folder::new("stickers");
    let mut session = folder.start();
    open_editor(&mut session);
    assert!(session.get::<Workspace>().newest().is_some());
    done(&mut session);
    assert!(folder.files().is_empty(), "nobody would miss an empty cube");
    for c in ["w", "y", "r"] {
        super::my_cube::letter(&mut session, None, c);
        session.frame(16);
    }
    let before = session.get::<Workspace>().stickers().unwrap();
    // Quit at once. The last sticker is not on the disk yet.
    drop(session);
    let mut session = folder.start();
    assert!(words(&session).contains("3 of 48 stickers"));
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    assert_eq!(session.get::<Workspace>().stickers().unwrap(), before);
}

#[test]
fn a_solve_goes_on_after_quitting_in_the_middle_of_it() {
    let folder = Folder::new("solve");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    for _ in 0..12 {
        confirm(&mut session);
        done(&mut session);
    }
    // The thirteenth turn is written while the app closes.
    confirm(&mut session);
    let before = agreed(&session);
    drop(session);

    let mut session = folder.start();
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    assert_eq!(title(&session), "Is this still your cube?");
    assert_eq!(agreed(&session), before);
    ask(&mut session, Intent::Same);
    let next = moves(&session);
    // And once more, without doing anything.
    drop(session);
    let mut session = folder.start();
    ask(&mut session, Intent::Resume(id));
    ask(&mut session, Intent::Same);
    assert_eq!(moves(&session), next);
}

#[test]
fn a_solved_cube_waits_on_the_disk_until_someone_opens_it() {
    let folder = Folder::new("solved");
    let mut session = folder.start();
    enter(&mut session, &Cube::from_sequence(&parse_sequence("R").unwrap()));
    agree(&mut session);
    let mut heard = session.get::<Messages<Sound>>().get_cursor_current();
    let mut sounds = Vec::new();
    let mut tries = 0..400;
    while title(&session) != "Solved" {
        tries.next().expect("this page has to come some time");
        confirm(&mut session);
        sounds.extend(heard.read(session.get::<Messages<Sound>>()).copied());
        done(&mut session);
    }
    assert_eq!(sounds.iter().filter(|sound| **sound == Sound::Finished).count(), 1);
    let id = newest(&session);
    drop(session);

    let mut session = folder.start();
    assert!(session.get::<Workspace>().newest().is_none(), "not read yet");
    assert!(words(&session).contains("Quick cube 1"));
    ask(&mut session, Intent::Resume(id));
    assert_eq!(title(&session), "Solved");
    // The next quick cube has a name of its own.
    ask(&mut session, Intent::Cancel);
    ask(&mut session, Intent::New);
    ask(&mut session, Intent::Enter);
    assert_eq!(session.get::<Workspace>().heading().0, "Quick cube 2");
}

#[test]
fn opening_a_cube_twice_keeps_what_was_done_in_between() {
    let folder = Folder::new("twice");
    let mut session = folder.start();
    enter(&mut session, &Cube::from_sequence(&parse_sequence("R").unwrap()));
    agree(&mut session);
    let mut tries = 0..400;
    while title(&session) != "Solved" {
        tries.next().expect("this page has to come some time");
        confirm(&mut session);
        done(&mut session);
    }
    let id = newest(&session);
    drop(session);
    let mut session = folder.start();
    // Open, back, open again, before the disk has answered
    for intent in [Intent::Resume(id), Intent::Cancel, Intent::Resume(id)] {
        session.act(Action::MyCube(intent));
    }
    assert_eq!(title(&session), "One moment");
    done(&mut session);
    assert_eq!(title(&session), "Solved");
    assert!(session.get::<Workspace>().newest().is_some());
}

#[test]
fn names_colours_and_grips_are_remembered() {
    let folder = Folder::new("names");
    let mut session = folder.start();
    ask(&mut session, Intent::NameCube);
    session.0.world_mut().resource_mut::<Workspace>().paste("Travel cube");
    ask(&mut session, Intent::Submit);
    ask(&mut session, Intent::Top(cube::Face::L));
    ask(&mut session, Intent::Centre(Some(cube::Face::U)));
    ask(&mut session, Intent::Recolour(crate::my_cube::Swatch::Black));
    ask(&mut session, Intent::Centre(None));
    ask(&mut session, Intent::Enter);
    super::my_cube::letter(&mut session, None, "r");
    session.frame(16);
    drop(session);

    let mut session = folder.start();
    let page = words(&session);
    assert!(page.contains("Travel cube"), "{page}");
    assert!(page.contains("Orange on top"), "{page}");
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    assert_eq!(session.get::<Workspace>().heading().0, "Travel cube");
    // Without the name, the cube is still there.
    ask(&mut session, Intent::Cancel);
    let page = Page::new(session.get::<Workspace>());
    let delete = page.controls().iter().rev().find(|c| c.label == "Delete").unwrap().action;
    read(&mut session);
    session.act(delete);
    ask(&mut session, Intent::Yes);
    drop(session);
    let session = folder.start();
    assert!(!words(&session).contains("Orange on top"));
    assert!(words(&session).contains("1 of 48 stickers"));
}

#[test]
fn a_deleted_cube_leaves_nothing_behind() {
    let folder = Folder::new("deleted");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    done(&mut session);
    assert!(!folder.files().is_empty());
    let id = newest(&session);
    ask(&mut session, Intent::Cancel);
    ask(&mut session, Intent::Ask(Question::Delete(id)));
    ask(&mut session, Intent::Yes);
    assert!(folder.files().is_empty(), "{:?}", folder.files());
    drop(session);
    let session = folder.start();
    assert!(session.get::<Workspace>().newest().is_none());
    assert!(!words(&session).contains("Quick cube"));
}

#[test]
fn a_second_copy_of_the_app_looks_and_changes_nothing() {
    let folder = Folder::new("second");
    let mut first = folder.start();
    enter(&mut first, &mixed());
    done(&mut first);
    let mut second = folder.start();
    assert!(words(&second).contains("Another copy of RubicCube has your cubes open"));
    let id = newest(&second);
    ask(&mut second, Intent::Resume(id));
    super::my_cube::letter(&mut second, None, "w");
    second.frame(16);
    done(&mut second);
    for intent in [Intent::Cancel, Intent::Resume(id), Intent::Cancel] {
        ask(&mut second, intent);
        let page = words(&second);
        assert!(!page.contains("not saved yet"), "one warning is enough: {page}");
    }
    let before = first.get::<Workspace>().stickers().unwrap();
    drop(second);
    // The first one goes on as if nothing had been there.
    agree(&mut first);
    confirm(&mut first);
    drop(first);
    let mut session = folder.start();
    ask(&mut session, Intent::Resume(id));
    let agreed = session.get::<Workspace>().agreed().is_some();
    assert!(agreed && before == super::my_cube::letters(&mixed()));
}

#[test]
fn a_full_disk_is_reported_and_loses_nothing() {
    let folder = Folder::new("failure");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    folder.lock(true);
    confirm(&mut session);
    done(&mut session);
    confirm(&mut session);
    done(&mut session);
    let before = agreed(&session);
    assert!(words(&session).contains("not saved yet"));
    // Still no room
    ask(&mut session, Intent::Retry);
    ask(&mut session, Intent::Cancel);
    assert!(words(&session).contains("not saved yet"));
    folder.lock(false);
    ask(&mut session, Intent::Retry);
    assert!(!words(&session).contains("not saved yet"));
    let id = newest(&session);
    drop(session);
    let mut session = folder.start();
    ask(&mut session, Intent::Resume(id));
    assert_eq!(agreed(&session), before);
}

/// Quitting is the last chance, so it tries once more.
#[test]
fn quitting_writes_what_could_not_be_written_before() {
    let folder = Folder::new("quit");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    folder.lock(true);
    confirm(&mut session);
    done(&mut session);
    let (before, id) = (agreed(&session), newest(&session));
    folder.lock(false);
    drop(session);
    let mut session = folder.start();
    ask(&mut session, Intent::Resume(id));
    assert_eq!(agreed(&session), before);
}

#[test]
fn a_damaged_file_is_named_and_can_be_deleted() {
    let folder = Folder::new("damaged");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    done(&mut session);
    let id = newest(&session);
    drop(session);
    for file in folder.files() {
        fs::write(file, "{").unwrap();
    }
    let mut session = folder.start();
    let page = words(&session);
    assert!(page.contains("Its file is damaged"), "{page}");
    assert!(page.contains("Quick cube 1"), "{page}");
    ask(&mut session, Intent::Ask(Question::Delete(id)));
    assert_eq!(title(&session), "Delete “Quick cube 1”?");
    ask(&mut session, Intent::Yes);
    assert!(!words(&session).contains("Quick cube 1"));
    assert!(folder.files().is_empty(), "{:?}", folder.files());
}

/// Coming back to the window with a click is no answer.
#[test]
fn a_window_that_comes_to_the_front_has_to_be_read_again() {
    let mut session = Session::new();
    enter(&mut session, &mixed());
    agree(&mut session);
    let before = agreed(&session);
    read(&mut session);
    let focus = |focused| WindowFocused { window: Entity::PLACEHOLDER, focused };
    session.0.world_mut().write_message(focus(false));
    session.frame(16);
    session.0.world_mut().write_message(focus(true));
    let page = Page::new(session.get::<Workspace>());
    let action = page.controls().iter().find(|c| c.label == "Done").unwrap().action;
    session.frame(16);
    session.act(action);
    assert_eq!(agreed(&session), before);
    confirm(&mut session);
    let page = Page::new(session.get::<Workspace>());
    let next = page.controls().iter().find(|c| c.label == "Done").map(|c| c.action);
    assert_ne!(next, Some(action), "and then it counts");
}

#[test]
fn a_solve_by_hand_leaves_play_and_the_tutorial_alone() {
    let mut session = Session::new();
    session.turns("R F");
    session.settle();
    let state = |session: &Session| {
        let (save, phase) = (session.get::<Save>(), session.get::<Game>().phase());
        format!("{:?} {:?} {phase:?}", save.boards, save.progress)
    };
    let (cube, before) = (session.get::<Puzzle>().cube.clone(), state(&session));
    enter(&mut session, &mixed());
    agree(&mut session);
    for intent in [
        Intent::Study,
        Intent::Play,
        Intent::Now,
        Intent::Short,
        Intent::Now,
        Intent::Mode(Mode::Hint),
        Intent::Reveal(Reveal::Goal),
        Intent::Stuck,
        Intent::Same,
        Intent::Mode(Mode::Teach),
    ] {
        ask(&mut session, intent);
    }
    for chapter in gameplay::ChapterId::ALL {
        ask(&mut session, Intent::Introduce(chapter));
        let page = Page::new(session.get::<Workspace>());
        let show = page.controls().iter().find(|c| c.label == "Show it").map(|c| c.action);
        if let Some(show) = show {
            read(&mut session);
            session.act(show);
            read(&mut session);
        }
        ask(&mut session, Intent::Cancel);
    }
    let mut tries = 0..400;
    while title(&session) != "Solved" {
        tries.next().expect("this page has to come some time");
        confirm(&mut session);
        done(&mut session);
    }
    assert_eq!(session.get::<Puzzle>().cube, cube);
    assert_eq!(state(&session), before);
    letter(&mut session, "1");
    assert_eq!(session.get::<Puzzle>().cube, cube);
}

/// After ten thousand steps the learner has to give up looking back at them.
#[test]
fn a_full_history_can_be_forgotten_to_go_on() {
    use crate::physical::{MAX_OPERATIONS, store::Store, tests::documents::long};
    let folder = Folder::new("full");
    let record = long(MAX_OPERATIONS);
    let position = record.journal().unwrap().position().facelets();
    Store::open(&folder.0).create(&record).unwrap();
    let mut session = folder.start();
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    ask(&mut session, Intent::Same);
    assert_eq!(title(&session), "There is no room for more turns");
    // Not even with other turns, which would have to be written down as well.
    ask(&mut session, Intent::Cancel);
    ask(&mut session, Intent::Resume(id));
    ask(&mut session, Intent::Moved);
    session.0.world_mut().resource_mut::<Workspace>().paste("R");
    ask(&mut session, Intent::Submit);
    assert_eq!(title(&session), "There is no room for more turns");
    ask(&mut session, Intent::Ask(Question::Forget(id)));
    ask(&mut session, Intent::Yes);
    assert_eq!(title(&session), "Is this still your cube?");
    assert_eq!(agreed(&session), position);
    ask(&mut session, Intent::Same);
    for _ in 0..3 {
        confirm(&mut session);
        done(&mut session);
    }
    let before = agreed(&session);
    drop(session);
    let mut session = folder.start();
    ask(&mut session, Intent::Resume(id));
    assert_eq!(agreed(&session), before);
}

/// A cube that is new when the folder cannot be written to has no file to fall
/// back on. It waits in the shelf until there is one.
#[test]
fn a_new_cube_waits_for_a_folder_that_can_be_written_to() {
    let folder = Folder::new("new");
    let mut session = folder.start();
    // Nothing of it can be stored, not even its name.
    let physical = folder.0.join("physical");
    let mode = |mode| fs::set_permissions(&physical, fs::Permissions::from_mode(mode)).unwrap();
    folder.lock(true);
    mode(0o500);
    enter(&mut session, &mixed());
    done(&mut session);
    let before = session.get::<Workspace>().stickers().unwrap();
    ask(&mut session, Intent::Cancel);
    assert!(words(&session).contains("not saved yet"), "{}", words(&session));
    mode(0o700);
    folder.lock(false);
    ask(&mut session, Intent::Retry);
    assert!(!words(&session).contains("not saved yet"));
    drop(session);
    let mut session = folder.start();
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    assert_eq!(session.get::<Workspace>().stickers().unwrap(), before);
}

#[test]
fn a_name_waits_as_well_and_is_not_forgotten() {
    let folder = Folder::new("name");
    let mut session = folder.start();
    let physical = folder.0.join("physical");
    let mode = |mode| fs::set_permissions(&physical, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    ask(&mut session, Intent::NameCube);
    session.0.world_mut().resource_mut::<Workspace>().paste("Travel cube");
    ask(&mut session, Intent::Submit);
    ask(&mut session, Intent::Cancel);
    assert!(words(&session).contains("not saved yet"), "{}", words(&session));
    mode(0o700);
    // Whatever is written next takes the name along.
    ask(&mut session, Intent::New);
    ask(&mut session, Intent::Enter);
    super::my_cube::letter(&mut session, None, "w");
    session.frame(16);
    done(&mut session);
    ask(&mut session, Intent::Cancel);
    assert!(!words(&session).contains("not saved yet"), "{}", words(&session));
    drop(session);
    assert!(words(&folder.start()).contains("Travel cube"));
}

/// Named while the disk refuses, and then thought better of.
#[test]
fn a_deleted_name_does_not_come_back() {
    let folder = Folder::new("gone");
    let mut session = folder.start();
    let physical = folder.0.join("physical");
    let mode = |mode| fs::set_permissions(&physical, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    ask(&mut session, Intent::NameCube);
    session.0.world_mut().resource_mut::<Workspace>().paste("Travel cube");
    ask(&mut session, Intent::Submit);
    ask(&mut session, Intent::Cancel);
    assert!(words(&session).contains("Travel cube"));
    let page = Page::new(session.get::<Workspace>());
    let delete = page.controls().iter().rev().find(|c| c.label == "Delete").unwrap().action;
    read(&mut session);
    session.act(delete);
    ask(&mut session, Intent::Yes);
    mode(0o700);
    drop(session);
    assert!(!words(&folder.start()).contains("Travel cube"));
}

/// The first name is tried again together with the second one, and fails again.
#[test]
fn an_older_name_never_replaces_a_newer_one() {
    use crate::storage::{FAIL, Point};
    let folder = Folder::new("renamed");
    let mut session = folder.start();
    ask(&mut session, Intent::NameCube);
    session.0.world_mut().resource_mut::<Workspace>().paste("First");
    FAIL.set(Some(Point::Write));
    ask(&mut session, Intent::Submit);
    ask(&mut session, Intent::Cancel);
    let page = Page::new(session.get::<Workspace>());
    let rename = page.controls().iter().find(|c| c.label == "Rename").unwrap().action;
    session.act(rename);
    for _ in 0..5 {
        session.act(Action::MyCube(Intent::Type(crate::my_cube::Key::Backspace)));
    }
    session.0.world_mut().resource_mut::<Workspace>().paste("Second");
    FAIL.set(Some(Point::Write));
    ask(&mut session, Intent::Submit);
    drop(session);
    let page = words(&folder.start());
    assert!(page.contains("Second") && !page.contains("First"), "{page}");
}

#[test]
fn a_warning_stays_until_everything_is_saved() {
    let folder = Folder::new("still");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    folder.lock(true);
    confirm(&mut session);
    done(&mut session);
    // Not one page later, since the last turn of a solve has none after it.
    assert!(words(&session).contains("not saved yet"));
    ask(&mut session, Intent::Retry);
    read(&mut session);
    assert!(words(&session).contains("not saved yet"), "nothing has changed");
    folder.lock(false);
    ask(&mut session, Intent::Retry);
    assert!(!words(&session).contains("not saved yet"));
}

/// The warning pushes the buttons down, away from where they have been read.
#[test]
fn a_page_that_moves_has_to_be_read_again() {
    let folder = Folder::new("moves");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    folder.lock(true);
    confirm(&mut session);
    for _ in 0..20 {
        session.frame(100);
    }
    assert!(!words(&session).contains("not saved yet"), "nobody has let the disk answer");
    let before = agreed(&session);
    session.run_jobs();
    session.frame(16);
    session.frame(16);
    assert!(words(&session).contains("not saved yet"));
    let page = Page::new(session.get::<Workspace>());
    let button = page.controls().iter().find(|c| c.is_primary()).unwrap().action;
    session.act(button);
    assert_eq!(agreed(&session), before, "too early");
    read(&mut session);
    session.act(button);
    assert_ne!(agreed(&session), before);
}

/// A stroke across the stickers must not end on others than it began on.
#[test]
fn a_warning_waits_while_stickers_are_entered() {
    let folder = Folder::new("grid");
    let mut session = folder.start();
    open_editor(&mut session);
    done(&mut session);
    folder.lock(true);
    super::my_cube::letter(&mut session, None, "w");
    done(&mut session);
    read(&mut session);
    assert!(!words(&session).contains("not saved yet"));
    ask(&mut session, Intent::Cancel);
    assert!(words(&session).contains("not saved yet"));
}

/// Neither when it comes nor when it goes, unless they have asked for it.
#[test]
fn the_grid_stays_where_it_is_after_trying_again() {
    let folder = Folder::new("again");
    let mut session = folder.start();
    open_editor(&mut session);
    done(&mut session);
    folder.lock(true);
    super::my_cube::letter(&mut session, None, "w");
    done(&mut session);
    let id = newest(&session);
    ask(&mut session, Intent::Cancel);
    ask(&mut session, Intent::Resume(id));
    assert!(words(&session).contains("not saved yet"));
    ask(&mut session, Intent::Retry);
    assert!(words(&session).contains("not saved yet"), "it has failed again");
    folder.lock(false);
    super::my_cube::letter(&mut session, None, "r");
    done(&mut session);
    assert!(words(&session).contains("not saved yet"), "nobody has asked for that");
    ask(&mut session, Intent::Retry);
    assert!(!words(&session).contains("not saved yet"));
}

/// Nothing can be confirmed from there, so nothing has to be compared either.
#[test]
fn a_look_at_another_tab_leaves_the_turn_waiting() {
    let mut session = Session::new();
    enter(&mut session, &mixed());
    agree(&mut session);
    confirm(&mut session);
    done(&mut session);
    read(&mut session);
    let (before, page) = (agreed(&session), Page::new(session.get::<Workspace>()));
    let action = page.controls().iter().find(|c| c.label == "Done").unwrap().action;
    letter(&mut session, "1");
    session.act(action);
    assert_eq!(agreed(&session), before);
    letter(&mut session, "5");
    assert_eq!(Page::new(session.get::<Workspace>()), page);
    session.act(action);
    assert_eq!(agreed(&session), before, "nobody has read it yet");
    read(&mut session);
    session.act(action);
    assert_ne!(agreed(&session), before);
}

#[test]
fn the_last_turn_can_fail_to_be_saved_as_well() {
    let folder = Folder::new("last");
    let mut session = folder.start();
    // A short way ends with the last turn, without the page of a stage.
    enter(&mut session, &Cube::from_sequence(&parse_sequence("R F").unwrap()));
    agree(&mut session);
    ask(&mut session, Intent::Short);
    ask(&mut session, Intent::Follow);
    confirm(&mut session);
    done(&mut session);
    folder.lock(true);
    confirm(&mut session);
    done(&mut session);
    read(&mut session);
    assert_eq!(title(&session), "Solved");
    assert!(words(&session).contains("not saved yet"));
}

/// Somebody clears out the folder, or another copy takes it over.
#[test]
fn losing_the_folder_in_the_middle_is_said_on_every_page() {
    let folder = Folder::new("lost");
    let mut session = folder.start();
    enter(&mut session, &mixed());
    agree(&mut session);
    done(&mut session);
    fs::remove_file(folder.0.join("physical/index.json.lock")).unwrap();
    for _ in 0..3 {
        confirm(&mut session);
        done(&mut session);
        let page = words(&session);
        assert_eq!(page.matches("gone when you quit").count(), 1, "{page}");
        assert!(!page.contains("Try again"), "it would not help: {page}");
    }
    ask(&mut session, Intent::Cancel);
    assert_eq!(words(&session).matches("gone when you quit").count(), 1);
}

/// On the last turn of a stage, and once more before anybody can have seen
/// what the page says about the next one.
#[test]
fn two_quick_presses_do_not_skip_the_check_of_a_stage() {
    use super::my_cube::send;
    use bevy::input::keyboard::Key;
    let mut session = Session::new();
    enter(&mut session, &mixed());
    agree(&mut session);
    let space = |session: &mut Session| {
        send(session, None, Key::Space);
        session.frame(16);
    };
    let mut tries = 0..400;
    while !title(&session).ends_with(" is done") {
        tries.next().expect("this page has to come some time");
        done(&mut session);
        read(&mut session);
        space(&mut session);
    }
    let check = title(&session);
    space(&mut session);
    assert_eq!(title(&session), check);
    read(&mut session);
    space(&mut session);
    assert_ne!(title(&session), check);
}

/// Another cube than before does not fit in either. The page has to say so
/// instead of going back to the old one.
#[test]
fn a_full_history_has_no_room_for_another_cube() {
    use crate::physical::{MAX_OPERATIONS, store::Store, tests::documents::long};
    let folder = Folder::new("crowded");
    Store::open(&folder.0).create(&long(MAX_OPERATIONS)).unwrap();
    let mut session = folder.start();
    let id = newest(&session);
    ask(&mut session, Intent::Resume(id));
    ask(&mut session, Intent::Rescan);
    type_cube(&mut session, &super::my_cube::letters(&mixed()));
    ask(&mut session, Intent::Check);
    ask(&mut session, Intent::Confirm);
    assert_eq!(title(&session), "There is no room for more turns");
    ask(&mut session, Intent::Cancel);
    ask(&mut session, Intent::Cancel);
    assert!(!words(&session).contains("not saved yet"), "{}", words(&session));
}

#[test]
fn eight_cubes_can_be_unfinished_and_no_more() {
    let folder = Folder::new("eight");
    let mut session = folder.start();
    let enter_one = |session: &mut Session| {
        ask(session, Intent::New);
        ask(session, Intent::Enter);
        super::my_cube::letter(session, None, "w");
        session.frame(16);
        ask(session, Intent::Cancel);
    };
    for i in 0..8 {
        assert!(!words(&session).contains("8 cubes are unfinished"), "{i}");
        enter_one(&mut session);
    }
    assert!(words(&session).contains("8 cubes are unfinished"));
    // While nothing can be written, one goes and another one comes.
    folder.lock(true);
    let id = newest(&session);
    ask(&mut session, Intent::Ask(Question::Delete(id)));
    ask(&mut session, Intent::Yes);
    enter_one(&mut session);
    folder.lock(false);
    ask(&mut session, Intent::Retry);
    assert!(!words(&session).contains("not saved yet"));
    drop(session);
    let session = folder.start();
    assert!(words(&session).contains("8 cubes are unfinished"));
    assert!(session.get::<Workspace>().session(id).is_none());
}
