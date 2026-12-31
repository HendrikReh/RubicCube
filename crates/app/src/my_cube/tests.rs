mod learner;
mod solving;

use super::*;
use acquisition::EditError;
use bevy::input::keyboard::Key as Logical;
use cube::{Cancellation, parse_sequence};

const MIXED: &str = "R U2 F' L D B2 U' R2 F";

/// Keys as a learner presses them: "Tab", "Shift-Tab", "Cmd-z" or a letter.
fn press(workspace: &mut Workspace, keys: &str) -> Vec<Reply> {
    let mut replies = Vec::new();
    for key in keys.split_whitespace() {
        let (shift, key) = key.strip_prefix("Shift-").map_or((false, key), |key| (true, key));
        let (command, key) = key.strip_prefix("Cmd-").map_or((false, key), |key| (true, key));
        let key = match key {
            "Tab" => Logical::Tab,
            "Enter" => Logical::Enter,
            "Space" => Logical::Space,
            "Escape" => Logical::Escape,
            "Backspace" => Logical::Backspace,
            "Left" => Logical::ArrowLeft,
            "Right" => Logical::ArrowRight,
            "Up" => Logical::ArrowUp,
            "Down" => Logical::ArrowDown,
            letter => Logical::Character(letter.into()),
        };
        let mut actions = Vec::new();
        let press = Press { key: &key, text: None, shift, command, repeat: false };
        translate(workspace, &press, |action| actions.push(action));
        for mut action in actions {
            if let Action::MyCube(Intent::Press { space }) = action {
                let Some(pressed) = workspace.pressed(space) else { continue };
                action = pressed;
            }
            let Action::MyCube(intent) = action else { panic!("{action:?}") };
            replies.push(workspace.apply(intent));
        }
    }
    replies
}

fn letters(cube: &Cube, scheme: &Scheme) -> String {
    cube.facelets().iter().map(|&face| swatch(scheme, face).letter()).collect()
}

/// Everything around the centres, side after side, by letters alone.
fn copy(workspace: &mut Workspace, stickers: &str) {
    for side in guide::ROUND {
        assert_eq!(workspace.current().unwrap().side, side);
        for (i, letter) in stickers[9 * side.index()..][..9].chars().enumerate() {
            if i != 4 {
                press(workspace, &letter.to_string());
            }
        }
        press(workspace, "Shift-Right");
    }
}

fn editing() -> Workspace {
    let mut workspace = Workspace::default();
    press(&mut workspace, "Enter Enter");
    assert!(matches!(workspace.current().unwrap().stage, Stage::Stickers));
    workspace
}

/// A cube entered with nothing but keys, before it is checked.
fn entered(stickers: &str) -> Workspace {
    let mut workspace = editing();
    copy(&mut workspace, stickers);
    assert_eq!(workspace.stickers().unwrap(), stickers);
    workspace
}

fn mixed() -> String {
    letters(&Cube::from_sequence(&parse_sequence(MIXED).unwrap()), &Scheme::default())
}

fn search(workspace: &mut Workspace) {
    assert_eq!(workspace.apply(Intent::Search), Reply::Done);
    let (id, stickers, sides) = workspace.wanted().unwrap();
    let result = stickers.diagnose(sides, 65_536, &Cancellation::default());
    workspace.found(id, result);
}

fn words(page: &Page) -> String {
    fn collect(blocks: &[Block], all: &mut String) {
        for block in blocks {
            match block {
                Block::Heading(text) => *all += text,
                Block::Title(text)
                | Block::Name(text)
                | Block::Text(text)
                | Block::Note(text)
                | Block::Warning(text)
                | Block::Prompt { text, .. } => *all += text,
                Block::Card(blocks) => collect(blocks, all),
                _ => {}
            }
            all.push('\n');
        }
    }
    let mut all = String::new();
    collect(&page.blocks, &mut all);
    for control in page.controls() {
        all += &control.label;
        all.push('\n');
    }
    all
}

fn shows(workspace: &Workspace, text: &str) {
    let words = words(&Page::new(workspace));
    assert!(words.contains(text), "{text:?} is missing from\n{words}");
}

#[test]
fn a_first_cube_needs_two_presses_and_no_name() {
    let mut workspace = Workspace::default();
    shows(&workspace, "Enter a cube");
    press(&mut workspace, "Enter");
    shows(&workspace, "How do you hold it?");
    press(&mut workspace, "Enter");
    shows(&workspace, "Front: green side");
    assert!(workspace.profiles.is_empty());
    assert_eq!(workspace.stickers().unwrap().matches('.').count(), 48);
}

#[test]
fn keys_alone_enter_correct_and_confirm_a_cube() {
    let cube = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    let mut workspace = entered(&mixed());
    // The last side is complete, so Return checks and then agrees.
    press(&mut workspace, "Enter");
    shows(&workspace, "Is this your cube?");
    assert!(workspace.agreed().is_none());
    assert_eq!(press(&mut workspace, "Space"), [], "agreeing takes Return");
    assert_eq!(press(&mut workspace, "Enter"), [Reply::Agreed]);
    assert_eq!(workspace.agreed().unwrap().facelets(), cube.facelets());
    assert_eq!(workspace.current().unwrap().record.scheme(), &Scheme::default());
}

#[test]
fn every_grip_and_other_colours_survive_until_the_solve() {
    let labels = ["blue", "pink", "white", "green", "violet", "black"].map(String::from);
    let scheme = Scheme::new(labels).unwrap();
    for top in Face::ALL {
        for front in Face::ALL {
            let Ok(grip) = hold(top, front) else { continue };
            let mut workspace = Workspace::default();
            press(&mut workspace, "Enter");
            for (face, swatch) in [
                (Face::U, Swatch::Blue),
                (Face::R, Swatch::Pink),
                (Face::F, Swatch::White),
                (Face::D, Swatch::Green),
                (Face::L, Swatch::Violet),
                (Face::B, Swatch::Black),
            ] {
                workspace.apply(Intent::Centre(Some(face)));
                workspace.apply(Intent::Recolour(swatch));
            }
            workspace.apply(Intent::Centre(None));
            workspace.apply(Intent::Top(top));
            workspace.apply(Intent::Front(front));
            workspace.apply(Intent::Enter);
            let mut cube = Cube::solved().reoriented(&grip);
            cube.apply_all(&parse_sequence(MIXED).unwrap());
            copy(&mut workspace, &letters(&cube, &scheme));
            press(&mut workspace, "Enter Enter");
            let agreed = workspace.agreed().unwrap();
            assert_eq!(workspace.current().unwrap().record.scheme(), &scheme);
            assert_eq!(agreed.facelets(), cube.facelets());
            assert_eq!(agreed.orientation(), grip);
        }
    }
}

#[test]
fn undo_redo_clear_and_turning_a_side_keep_the_change_in_sight() {
    let mut workspace = editing();
    press(&mut workspace, "w y r o g b w y");
    let front = |workspace: &Workspace| workspace.stickers().unwrap()[18..27].to_owned();
    assert_eq!(front(&workspace), "WYROGGBWY");
    press(&mut workspace, "t");
    assert_eq!(front(&workspace), "BOWWGYYGR");
    press(&mut workspace, "Shift-t");
    assert_eq!(front(&workspace), "WYROGGBWY");
    press(&mut workspace, "Cmd-z Cmd-z Shift-Right r");
    // A new edit ends Redo. Undo shows the side it changes.
    assert_eq!(workspace.current().unwrap().side, Face::R);
    assert_eq!(press(&mut workspace, "Shift-Cmd-z"), [Reply::Ignored]);
    press(&mut workspace, "Cmd-z Cmd-z");
    let session = workspace.current().unwrap();
    assert_eq!((session.side, session.cell), (Face::F, 8));
    assert_eq!(front(&workspace), "WYROGGBW.");
    press(&mut workspace, "Shift-Cmd-z");
    assert_eq!(front(&workspace), "WYROGGBWY");
    workspace.apply(Intent::Clear);
    assert_eq!(workspace.current().unwrap().entered(), 0);
    assert_eq!(workspace.apply(Intent::Clear), Reply::Ignored);
    press(&mut workspace, "Cmd-z");
    assert_eq!(front(&workspace), "WYROGGBWY");
}

#[test]
fn erasing_steps_back_like_in_text() {
    let mut workspace = editing();
    press(&mut workspace, "w w w w w w w w");
    for left in (0..8).rev() {
        press(&mut workspace, "Backspace");
        assert_eq!(workspace.current().unwrap().entered(), left);
    }
    assert_eq!(press(&mut workspace, "Backspace"), [Reply::Ignored]);
    // The centre is not a place to paint, from the keyboard or with the brush.
    press(&mut workspace, "Right Down Space Backspace");
    assert_eq!(workspace.current().unwrap().entered(), 0);
    assert_eq!(workspace.current().unwrap().cell, 3);
    press(&mut workspace, "Right r");
    assert_eq!(&workspace.stickers().unwrap()[18..27], "....GR...");
}

#[test]
fn painting_the_same_colour_again_is_not_an_edit() {
    let mut workspace = editing();
    workspace.apply(Intent::Brush(Some(Face::R)));
    assert_eq!(workspace.apply(Intent::Cell(18)), Reply::Done);
    assert_eq!(workspace.apply(Intent::Stroke(18)), Reply::Ignored);
    for foreign in [0, 22, 27, 54, usize::MAX] {
        assert_eq!(workspace.apply(Intent::Stroke(foreign)), Reply::Ignored, "{foreign}");
    }
    workspace.apply(Intent::Undo);
    assert!(!workspace.current().unwrap().draft.can_undo());
}

#[test]
fn a_side_entered_turned_is_found_and_only_changed_on_request() {
    let right = mixed();
    let mut workspace = entered(&right);
    press(&mut workspace, "t");
    let turned = workspace.stickers().unwrap();
    assert_ne!(turned, right);
    workspace.apply(Intent::Check);
    shows(&workspace, "Look for a turned side");
    search(&mut workspace);
    shows(&workspace, "Is the green side turned?");
    shows(&workspace, "a quarter to the left");
    assert_eq!(workspace.stickers().unwrap(), turned, "nothing is repainted unasked");
    assert_eq!(workspace.apply(Intent::Confirm), Reply::Ignored);
    // Keeping them is a way out, and leads back to the same question.
    workspace.apply(Intent::Edit);
    assert_eq!(workspace.stickers().unwrap(), turned);
    workspace.apply(Intent::Check);
    search(&mut workspace);
    workspace.apply(Intent::Accept);
    shows(&workspace, "Is this your cube?");
    assert_eq!(workspace.stickers().unwrap(), right);
    press(&mut workspace, "Cmd-z");
    assert_eq!(workspace.stickers().unwrap(), turned);
}

#[test]
fn an_ambiguous_correction_is_refused() {
    // Four empty places on two neighbouring edges of a solved cube. Both may
    // be flipped, and the stickers cannot tell.
    let mut workspace = entered(&letters(&Cube::solved(), &Scheme::default()));
    for index in [5, 10, 7, 19] {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(None));
        workspace.apply(Intent::Cell(index));
    }
    let before = workspace.stickers().unwrap();
    workspace.apply(Intent::Check);
    shows(&workspace, "4 stickers are missing");
    search(&mut workspace);
    shows(&workspace, "Only your cube can tell");
    assert_eq!(workspace.apply(Intent::Accept), Reply::Ignored);
    assert_eq!(workspace.apply(Intent::Confirm), Reply::Ignored);
    assert_eq!(workspace.stickers().unwrap(), before);
    let marked = workspace.current().unwrap().marks();
    assert!(!marked.is_empty() && marked.iter().all(|i| [5, 10, 7, 19].contains(i)));
}

#[test]
fn the_only_possible_stickers_are_marked_as_not_entered() {
    let right = mixed();
    let mut workspace = entered(&right);
    workspace.apply(Intent::Side(Face::U));
    workspace.apply(Intent::Brush(None));
    workspace.apply(Intent::Cell(0));
    workspace.apply(Intent::Check);
    search(&mut workspace);
    shows(&workspace, "Only one way fits");
    workspace.apply(Intent::Accept);
    assert_eq!(workspace.stickers().unwrap(), right);
    shows(&workspace, "you did not enter them");
    let page = Page::new(&workspace);
    let marks = page.blocks.iter().find_map(|block| match block {
        Block::Net(net) => Some(net.cells.iter().filter(|cell| cell.marked).count()),
        _ => None,
    });
    assert_eq!(marks, Some(1));
}

/// Stickers with some places exchanged.
fn swapped(stickers: &str, pairs: &[(usize, usize)]) -> String {
    let mut stickers: Vec<char> = stickers.chars().collect();
    for &(a, b) in pairs {
        stickers.swap(a, b);
    }
    stickers.into_iter().collect()
}

#[test]
fn impossible_cubes_are_explained_only_after_another_look() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    // Two edges on top change places, one edge is flipped, one corner twisted.
    let cases = [
        (vec![(19, 10)], "Two pieces have swapped places"),
        (vec![(7, 19)], "An edge is flipped"),
        (vec![(8, 9), (9, 20)], "A corner is twisted"),
    ];
    for (pairs, explanation) in cases {
        let mut workspace = entered(&swapped(&solved, &pairs));
        press(&mut workspace, "Enter");
        shows(&workspace, "This cannot be solved yet");
        search(&mut workspace);
        shows(&workspace, "It is not a turned side");
        assert_eq!(workspace.apply(Intent::Confirm), Reply::Ignored);
        // Return leads back to the stickers. The same ones fail again.
        press(&mut workspace, "Enter");
        assert!(matches!(workspace.current().unwrap().stage, Stage::Stickers));
        workspace.apply(Intent::Check);
        shows(&workspace, explanation);
        assert!(workspace.agreed().is_none());
        // Other stickers deserve another look before that.
        press(&mut workspace, "Enter");
        workspace.apply(Intent::Side(Face::F));
        assert_eq!(workspace.apply(Intent::TurnSide { clockwise: 1 }), Reply::Done);
        workspace.apply(Intent::Check);
        let words = words(&Page::new(&workspace));
        assert!(!words.contains(explanation), "{words}");
    }
}

#[test]
fn conflicts_name_the_colours_and_mark_the_stickers() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    // White and yellow on one edge.
    let mut workspace = editing();
    workspace.apply(Intent::Side(Face::U));
    press(&mut workspace, "Down Down Right y");
    workspace.apply(Intent::Side(Face::F));
    press(&mut workspace, "Up Up Left Left Right w");
    shows(&workspace, "The marked stickers cannot be on one cube");
    workspace.apply(Intent::Check);
    shows(&workspace, "No piece has yellow and white like this");
    assert_eq!(workspace.current().unwrap().marks(), [7, 19]);

    // White and green on two edges.
    let mut workspace = editing();
    for (index, face) in [(5, Face::U), (10, Face::F), (7, Face::U), (19, Face::F)] {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(Some(face)));
        workspace.apply(Intent::Cell(index));
    }
    workspace.apply(Intent::Check);
    shows(&workspace, "One piece is there twice");
    shows(&workspace, "Both marked pieces have white and green");
    let mut many = solved.clone();
    many.replace_range(0..1, "R");
    let mut workspace = entered(&many);
    shows(&workspace, "1 over");
    workspace.apply(Intent::Check);
    shows(&workspace, "Too much red");
    shows(&workspace, "10 red stickers");
    assert_eq!(workspace.current().unwrap().marks().len(), 9, "all but the one in the middle");
    assert_eq!(workspace.apply(Intent::Search), Reply::Ignored, "no search can help");
}

#[test]
fn a_possible_cube_that_is_not_the_real_one_can_still_be_corrected() {
    // The learner mixed up two turns' worth of stickers. Every check passes.
    let real = mixed();
    let other = letters(
        &Cube::from_sequence(&parse_sequence(&format!("{MIXED} R")).unwrap()),
        &Scheme::default(),
    );
    let mut workspace = entered(&other);
    press(&mut workspace, "Enter");
    shows(&workspace, "a sticker may still be wrong");
    workspace.apply(Intent::Edit);
    let (old, new): (Vec<_>, Vec<_>) = (other.chars().collect(), real.chars().collect());
    for index in (0..54).filter(|&i| old[i] != new[i]) {
        let face = Scheme::default()
            .colour(Swatch::ALL.into_iter().find(|s| s.letter() == new[index]).unwrap().name());
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(face));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
    }
    workspace.apply(Intent::Check);
    assert_eq!(workspace.apply(Intent::Confirm), Reply::Agreed);
    assert_eq!(letters(workspace.agreed().unwrap(), &Scheme::default()), real);
}

#[test]
fn agreeing_twice_begins_one_solve() {
    let mut workspace = entered(&mixed());
    workspace.apply(Intent::Check);
    assert_eq!(workspace.apply(Intent::Confirm), Reply::Agreed);
    let revision = |workspace: &Workspace| workspace.current().unwrap().record.revision();
    let before = revision(&workspace);
    for late in [Intent::Confirm, Intent::Undo, Intent::Edit, Intent::Clear, Intent::Accept] {
        assert_eq!(workspace.apply(late), Reply::Ignored, "{late:?}");
    }
    assert_eq!(revision(&workspace), before);
    assert_eq!(letters(workspace.agreed().unwrap(), &Scheme::default()), mixed());
}

#[test]
fn a_scramble_is_read_whole_and_compared_like_any_other_cube() {
    let mut workspace = Workspace::default();
    press(&mut workspace, "Enter");
    workspace.apply(Intent::Top(Face::D));
    workspace.apply(Intent::Front(Face::B));
    workspace.apply(Intent::Scramble);
    press(&mut workspace, "Enter");
    shows(&workspace, "Type the turns first.");
    workspace.paste("R U2 Q’ L");
    press(&mut workspace, "Enter");
    shows(&workspace, "“Q'” is not a turn");
    assert!(workspace.sessions.is_empty(), "nothing is read halfway");
    press(&mut workspace, "Cmd-Backspace Shift-r Space Shift-u 2 Space Shift-f '");
    press(&mut workspace, "Enter");
    shows(&workspace, "Is this your cube?");
    let mut cube = Cube::solved().reoriented(&hold(Face::D, Face::B).unwrap());
    cube.apply_all(&parse_sequence("R U2 F'").unwrap());
    press(&mut workspace, "Enter");
    assert_eq!(workspace.agreed().unwrap().facelets(), cube.facelets());
}

#[test]
fn leaving_keeps_every_cube_and_only_a_second_answer_deletes() {
    let mut workspace = editing();
    press(&mut workspace, "w y Escape");
    shows(&workspace, "2 of 48 stickers");
    shows(&workspace, "Go on");
    workspace.apply(Intent::New);
    workspace.apply(Intent::Enter);
    press(&mut workspace, "r Escape");
    assert_eq!(workspace.sessions.len(), 2);
    let first = workspace.sessions[0].id();
    workspace.apply(Intent::Resume(first));
    assert_eq!(&workspace.stickers().unwrap()[18..20], "WY");
    press(&mut workspace, "Escape");
    workspace.apply(Intent::Ask(Question::Delete(first)));
    shows(&workspace, "Delete “Quick cube 1”?");
    assert_eq!(press(&mut workspace, "Enter"), [], "Return alone must not delete");
    assert_eq!(workspace.apply(Intent::New), Reply::Ignored);
    press(&mut workspace, "Escape");
    assert!(workspace.session(first).is_some());
    workspace.apply(Intent::Ask(Question::Delete(first)));
    press(&mut workspace, "Tab Tab Enter");
    assert!(workspace.session(first).is_none());
    assert_eq!(workspace.sessions.len(), 1);
}

#[test]
fn another_grip_asks_before_it_drops_stickers() {
    let mut workspace = editing();
    let id = workspace.current().unwrap().id();
    // Nothing to lose yet.
    workspace.apply(Intent::Ask(Question::Restart(id)));
    shows(&workspace, "How do you hold it?");
    press(&mut workspace, "Enter w");
    let id = workspace.current().unwrap().id();
    workspace.apply(Intent::Ask(Question::Restart(id)));
    shows(&workspace, "The sticker you entered will be gone");
    press(&mut workspace, "Escape");
    assert_eq!(workspace.current().unwrap().entered(), 1);
    workspace.apply(Intent::Ask(Question::Restart(id)));
    workspace.apply(Intent::Yes);
    assert!(workspace.sessions.is_empty());
    shows(&workspace, "How do you hold it?");
}

#[test]
fn a_named_cube_brings_its_colours_and_grip_back() {
    let mut workspace = Workspace::default();
    workspace.apply(Intent::NameCube);
    press(&mut workspace, "Enter");
    shows(&workspace, "Type a name first.");
    press(&mut workspace, "Shift-m i n i Enter");
    workspace.apply(Intent::Centre(Some(Face::D)));
    workspace.apply(Intent::Recolour(Swatch::Black));
    workspace.apply(Intent::Centre(None));
    workspace.apply(Intent::Top(Face::R));
    press(&mut workspace, "Enter");
    assert_eq!(workspace.heading().0, "Mini");
    press(&mut workspace, "k Escape");
    let id = workspace.profiles[0].id;
    workspace.apply(Intent::Start(id));
    let Place::Grip(setup) = &workspace.place else { panic!() };
    assert_eq!((setup.top, setup.scheme.label(Face::D)), (Face::R, "black"));
    press(&mut workspace, "Escape");

    // Two cubes cannot have the same name, in whatever case.
    workspace.apply(Intent::NameCube);
    press(&mut workspace, "m i n i Enter");
    shows(&workspace, "Another cube has this name.");
    press(&mut workspace, "Escape");
    workspace.apply(Intent::Rename(id));
    press(&mut workspace, "Cmd-Backspace Shift-m a x Enter");
    assert_eq!(workspace.profiles[0].name.as_str(), "Max");
    assert_eq!(workspace.title(&workspace.sessions[0]), "Max");
    assert_eq!(workspace.profiles[0].id, id);

    // Its stickers do not depend on the name.
    workspace.apply(Intent::Ask(Question::Delete(id)));
    workspace.apply(Intent::Yes);
    assert!(workspace.profiles.is_empty());
    assert_eq!(workspace.sessions[0].entered(), 1);
}

#[test]
fn a_full_list_says_so_instead_of_dropping_a_cube() {
    let mut workspace = entered(&mixed());
    press(&mut workspace, "Enter Enter Escape");
    let ready = workspace.sessions[0].id();
    for _ in 1..MAX_ACTIVE {
        workspace.apply(Intent::New);
        workspace.apply(Intent::Enter);
        press(&mut workspace, "Escape");
    }
    assert_eq!(workspace.apply(Intent::New), Reply::Ignored);
    shows(&workspace, "8 cubes are unfinished");
    // The others are still there to go on with, and one less makes room.
    workspace.apply(Intent::Resume(ready));
    assert!(workspace.agreed().is_some());
    press(&mut workspace, "Escape");
    workspace.apply(Intent::Ask(Question::Delete(ready)));
    workspace.apply(Intent::Yes);
    assert_eq!(workspace.apply(Intent::New), Reply::Done);
}

/// Every page a learner can reach, for rules that hold everywhere.
fn pages() -> Vec<Workspace> {
    let solved = letters(&Cube::solved(), &Scheme::default());
    let at = |intents: &[Intent]| {
        let mut workspace = entered(&mixed());
        for &intent in intents {
            assert_ne!(workspace.apply(intent), Reply::Ignored, "{intent:?}");
        }
        workspace
    };
    let parity = || {
        let mut workspace = entered(&swapped(&solved, &[(19, 10)]));
        workspace.apply(Intent::Check);
        workspace
    };
    let mut searching = parity();
    searching.apply(Intent::Search);
    let mut verdict = parity();
    search(&mut verdict);
    let mut turned = at(&[Intent::TurnSide { clockwise: 1 }, Intent::Check]);
    search(&mut turned);
    let mut live = editing();
    live.live = true;
    let mut restart = at(&[]);
    let id = restart.current().unwrap().id();
    restart.apply(Intent::Ask(Question::Restart(id)));
    vec![
        Workspace::default(),
        at(&[Intent::Cancel]),
        at(&[Intent::Cancel, Intent::New]),
        at(&[Intent::Cancel, Intent::New, Intent::Centre(Some(Face::L))]),
        at(&[Intent::Cancel, Intent::New, Intent::Scramble]),
        at(&[Intent::Cancel, Intent::NameCube]),
        editing(),
        at(&[]),
        at(&[Intent::Check]),
        at(&[Intent::Check, Intent::Confirm]),
        at(&[Intent::Check, Intent::Confirm, Intent::Cancel]),
        restart,
        turned,
        parity(),
        searching,
        verdict,
        live,
    ]
    .into_iter()
    .chain(solving::pages())
    .collect()
}

#[test]
fn tab_reaches_every_control_on_every_page_and_one_at_most_is_yellow() {
    for mut workspace in pages() {
        let page = Page::new(&workspace);
        let actions: Vec<_> = page.controls().iter().map(|control| control.action).collect();
        assert!(page.controls().iter().filter(|c| c.is_primary()).count() <= 1, "{page:?}");
        assert!(!actions.is_empty());
        let focus = |workspace: &Workspace| {
            let page = Page::new(workspace);
            let focused: Vec<_> =
                page.controls().iter().filter(|c| c.focused).map(|c| c.action).collect();
            assert!(!focused.is_empty(), "the focus is visible");
            focused[0]
        };
        let forward: Vec<_> = actions
            .iter()
            .map(|_| {
                workspace.apply(Intent::Focus { back: false });
                focus(&workspace)
            })
            .collect();
        assert_eq!(forward, actions);
        workspace.apply(Intent::Focus { back: false });
        assert_eq!(focus(&workspace), actions[0], "round and round, never stuck");
        workspace.apply(Intent::Focus { back: true });
        assert_eq!(focus(&workspace), *actions.last().unwrap());
    }
}

#[test]
fn no_page_offers_or_promises_what_is_not_there() {
    for workspace in pages() {
        let words = words(&Page::new(&workspace)).to_lowercase();
        for missing in ["camera", "photo", "scan", "iphone", "shortest", "optimal"] {
            assert!(!words.contains(missing), "{missing}:\n{words}");
        }
    }
    shows(&Workspace::default(), "until you quit RubicCube");
}

#[test]
fn one_wrong_press_cannot_act_on_the_next_page() {
    let mut workspace = entered(&mixed());
    let twice = Intent::Check;
    assert_eq!(workspace.apply(twice), Reply::Done);
    assert_eq!(workspace.apply(twice), Reply::Ignored);
    assert!(matches!(workspace.current().unwrap().stage, Stage::Compare(_)));
    // A key that is held down does not run through the pages either.
    let press =
        Press { key: &Logical::Enter, text: None, shift: false, command: false, repeat: true };
    translate(&workspace, &press, |action| panic!("{action:?}"));
}

#[test]
fn a_late_result_for_other_stickers_is_dropped() {
    let mut workspace = entered(&mixed());
    press(&mut workspace, "t");
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Search);
    let (id, stickers, sides) = workspace.wanted().unwrap();
    let late = stickers.diagnose(sides, 65_536, &Cancellation::default());
    let Diagnosis::Unique(candidate) = &late else { panic!("{late:?}") };
    let candidate = candidate.clone();
    workspace.apply(Intent::Cancel);
    assert!(workspace.wanted().is_none());
    workspace.apply(Intent::Edit);
    press(&mut workspace, "Cmd-z");
    let before = workspace.stickers();
    workspace.found(id, late);
    assert!(matches!(workspace.current().unwrap().stage, Stage::Stickers));
    assert_eq!(workspace.stickers(), before);
    // Even past that guard, the draft knows its revision.
    let session = workspace.current_mut().unwrap();
    assert_eq!(session.draft.accept(&candidate), Err(EditError::Stale));
}

fn marked(workspace: &Workspace) -> Vec<usize> {
    let page = Page::new(workspace);
    let net = page.blocks.iter().find_map(|block| match block {
        Block::Editor(editor) => Some(&editor.net),
        Block::Net(net) => Some(net),
        _ => None,
    });
    (0..54).filter(|&i| net.unwrap().cells[i].marked).collect()
}

/// The page says that the marked stickers cannot be on one cube.
#[test]
fn marks_end_with_the_conflict_they_belong_to() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    // One red too many, then the right colour in its place.
    let mut many = solved.clone();
    many.replace_range(0..1, "R");
    let mut workspace = entered(&many);
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    assert_eq!(marked(&workspace).len(), 9);
    workspace.apply(Intent::Brush(Some(Face::U)));
    assert_eq!(workspace.apply(Intent::Cell(0)), Reply::Done);
    assert_eq!(marked(&workspace), [0; 0]);

    // Undo corrects as well.
    let mut workspace = entered(&solved);
    workspace.apply(Intent::Side(Face::U));
    workspace.apply(Intent::Brush(Some(Face::R)));
    workspace.apply(Intent::Cell(0));
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    assert_eq!(marked(&workspace).len(), 9);
    workspace.apply(Intent::Undo);
    assert_eq!(marked(&workspace), [0; 0]);

    // Two too many: the others stay in question.
    many.replace_range(1..2, "R");
    let mut workspace = entered(&many);
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    workspace.apply(Intent::Brush(Some(Face::U)));
    workspace.apply(Intent::Cell(0));
    assert_eq!(marked(&workspace).len(), 9);
    assert!(!marked(&workspace).contains(&0));

    // A later conflict is about other stickers.
    let mut workspace = entered(&many);
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    for (index, colour) in [(0, Some(Face::U)), (1, Some(Face::U)), (28, None), (19, Some(Face::D))]
    {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(colour));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
    }
    shows(&workspace, "The marked stickers cannot be on one cube");
    assert_eq!(marked(&workspace), [7, 19]);
}

#[test]
fn marks_do_not_stay_behind_when_a_side_turns() {
    let mut workspace = editing();
    press(&mut workspace, "w");
    workspace.apply(Intent::Side(Face::U));
    workspace.apply(Intent::Brush(Some(Face::D)));
    workspace.apply(Intent::Cell(6));
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    assert!(!marked(&workspace).is_empty());
    workspace.apply(Intent::Side(Face::U));
    workspace.apply(Intent::TurnSide { clockwise: 1 });
    let grid = workspace.stickers().unwrap();
    for index in marked(&workspace) {
        assert_ne!(grid.as_bytes()[index], b'.', "a mark on an empty place: {index}");
    }
}

#[test]
fn the_middle_stickers_are_never_in_question() {
    let mut many = letters(&Cube::solved(), &Scheme::default());
    many.replace_range(0..1, "G");
    let mut workspace = entered(&many);
    workspace.apply(Intent::Check);
    shows(&workspace, "Too much green");
    assert!(marked(&workspace).iter().all(|i| i % 9 != 4));
    workspace.apply(Intent::Edit);
    assert_ne!(workspace.current().unwrap().cell, 4);
}

#[test]
fn a_button_that_has_nothing_left_to_do_keeps_the_focus() {
    let mut workspace = editing();
    press(&mut workspace, "w r");
    while !matches!(workspace.focus, Some(Action::MyCube(Intent::Undo))) {
        press(&mut workspace, "Tab");
    }
    press(&mut workspace, "Space Space");
    assert_eq!(workspace.current().unwrap().entered(), 0);
    let side = workspace.current().unwrap().side;
    press(&mut workspace, "Space Enter Space");
    assert_eq!(workspace.current().unwrap().entered(), 0, "the space bar paints nothing");
    assert_eq!(workspace.current().unwrap().side, side, "Return does not go on");
    assert!(workspace.current().unwrap().draft.can_redo());
    // Tab goes on from there.
    press(&mut workspace, "Tab Space");
    assert_eq!(workspace.current().unwrap().entered(), 1, "Redo comes after Undo");
}

#[test]
fn deleting_what_is_gone_asks_nothing() {
    let mut workspace = editing();
    let id = workspace.current().unwrap().id();
    press(&mut workspace, "Escape");
    workspace.apply(Intent::Ask(Question::Delete(id)));
    workspace.apply(Intent::Ask(Question::Delete(id)));
    workspace.apply(Intent::Ask(Question::Restart(id)));
    assert!(!Page::new(&workspace).controls().is_empty());
    shows(&workspace, "Enter a cube");
}

#[test]
fn the_grip_survives_a_look_at_the_colours() {
    let mut workspace = Workspace::default();
    workspace.apply(Intent::New);
    workspace.apply(Intent::Top(Face::R));
    workspace.apply(Intent::Front(Face::D));
    workspace.apply(Intent::Centre(Some(Face::U)));
    // The six sides have their places in the usual hold here.
    let shown = workspace.preview();
    assert_eq!(shown.stickers().unwrap()[4].swatch, Some(Swatch::White));
    workspace.apply(Intent::Cancel);
    let Place::Grip(setup) = &workspace.place else { panic!() };
    assert_eq!((setup.top, setup.front), (Face::R, Face::D));
}

#[test]
fn a_small_letter_in_a_scramble_is_questioned() {
    let mut workspace = Workspace::default();
    workspace.apply(Intent::New);
    workspace.apply(Intent::Scramble);
    workspace.paste("R u R'");
    workspace.apply(Intent::Submit);
    shows(&workspace, "Write U for one layer or Uw for two");
    press(&mut workspace, "Cmd-Backspace");
    workspace.paste("R Uw R' x");
    workspace.apply(Intent::Submit);
    shows(&workspace, "Is this your cube?");
}

#[test]
fn painting_a_worked_out_sticker_confirms_it() {
    let mut workspace = entered(&mixed());
    workspace.apply(Intent::Side(Face::U));
    let colour = workspace.current().unwrap().grid()[0];
    workspace.apply(Intent::Brush(None));
    workspace.apply(Intent::Cell(0));
    workspace.apply(Intent::Check);
    search(&mut workspace);
    workspace.apply(Intent::Accept);
    shows(&workspace, "you did not enter them");
    workspace.apply(Intent::Edit);
    workspace.apply(Intent::Side(Face::U));
    workspace.apply(Intent::Brush(colour));
    assert_eq!(workspace.apply(Intent::Cell(0)), Reply::Done);
    assert_eq!(workspace.apply(Intent::Stroke(0)), Reply::Ignored);
    workspace.apply(Intent::Check);
    assert!(!words(&Page::new(&workspace)).contains("you did not enter them"));
}

#[test]
fn a_name_has_to_be_visible() {
    let mut workspace = Workspace::default();
    workspace.apply(Intent::NameCube);
    workspace.paste("\u{200b}\u{2060} \u{feff}");
    workspace.apply(Intent::Submit);
    shows(&workspace, "Type a name first.");
    assert!(workspace.profiles.is_empty());
}

#[test]
fn the_focus_moves_on_when_its_button_goes() {
    let mut workspace = entered(&mixed());
    // One place on the right is empty, and the front is on display.
    workspace.apply(Intent::Side(Face::R));
    workspace.apply(Intent::Brush(None));
    workspace.apply(Intent::Cell(9));
    workspace.apply(Intent::Side(Face::F));
    while workspace.focus != Some(Action::MyCube(Intent::Onward)) {
        press(&mut workspace, "Tab");
    }
    press(&mut workspace, "Space");
    assert_eq!(workspace.current().unwrap().side, Face::R);
    assert_eq!(workspace.focus, Some(Action::MyCube(Intent::Check)));
    // A click goes back to the stickers, where the space bar paints.
    workspace.apply(Intent::Cell(9));
    assert_eq!(workspace.focus, None);
    press(&mut workspace, "Tab");
    workspace.apply(Intent::Stroke(10));
    assert_eq!(workspace.focus, None);
}

#[test]
fn a_corrected_sticker_loses_its_mark_and_the_others_keep_theirs() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    let wrong = |pairs: &[(usize, usize)]| {
        let mut workspace = entered(&swapped(&solved, pairs));
        workspace.apply(Intent::Check);
        workspace.apply(Intent::Edit);
        workspace
    };
    let paint = |workspace: &mut Workspace, index: usize, colour| {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(colour));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
    };
    // A flipped edge
    let mut workspace = wrong(&[(7, 19)]);
    assert_eq!(marked(&workspace), [7, 19]);
    paint(&mut workspace, 7, Some(Face::U));
    assert_eq!(marked(&workspace), [19]);
    workspace.apply(Intent::Undo);
    assert_eq!(marked(&workspace), [7, 19], "wrong again");
    paint(&mut workspace, 7, None);
    assert_eq!(marked(&workspace), [19], "an empty place is plain to see");
    workspace.apply(Intent::Undo);
    assert_eq!(marked(&workspace), [7, 19]);
    paint(&mut workspace, 7, Some(Face::U));
    paint(&mut workspace, 19, Some(Face::F));
    assert_eq!(marked(&workspace), [0; 0]);

    // Two stickers of a corner. The third one is right, but who knows that?
    let mut workspace = wrong(&[(2, 11)]);
    assert_eq!(marked(&workspace), [2, 11, 45]);
    paint(&mut workspace, 2, Some(Face::U));
    assert_eq!(marked(&workspace), [11, 45]);
    paint(&mut workspace, 11, None);
    assert_eq!(marked(&workspace), [45]);
    paint(&mut workspace, 11, Some(Face::R));
    assert_eq!(marked(&workspace), [0; 0]);
}

#[test]
fn no_mark_is_lost_before_its_sticker_can_be_right() {
    let mut rng = fastrand::Rng::with_seed(5);
    let mut kept = 0;
    for _ in 0..150 {
        let turns: Vec<_> = (0..25)
            .map(|_| {
                cube::Turn::face(Face::ALL[rng.usize(..6)], [-1, 1, 2][rng.usize(..3)]).unwrap()
            })
            .collect();
        let right = letters(&Cube::from_sequence(&turns), &Scheme::default());
        let (a, b) = (rng.usize(..54), rng.usize(..54));
        let bad = swapped(&right, &[(a, b)]);
        if a % 9 == 4 || b % 9 == 4 || bad == right {
            continue;
        }
        let mut workspace = entered(&bad);
        workspace.apply(Intent::Check);
        if matches!(workspace.current().unwrap().stage, Stage::Compare(_)) {
            continue;
        }
        workspace.apply(Intent::Edit);
        let before = marked(&workspace);
        let colour = |index: usize| {
            let letter = right[index..].chars().next().unwrap();
            Face::ALL.into_iter().find(|&f| swatch(&Scheme::default(), f).letter() == letter)
        };
        for (first, second) in [(a, b), (b, a)] {
            if !before.contains(&first) {
                continue;
            }
            workspace.apply(Intent::Side(Face::ALL[first / 9]));
            workspace.apply(Intent::Brush(colour(first)));
            workspace.apply(Intent::Cell(first));
            let after = marked(&workspace);
            assert!(!after.contains(&first), "{bad}: {first}");
            if before.contains(&second) {
                // Without a mark only if the pieces in question are possible now.
                assert!(after.contains(&second) || after.is_empty(), "{bad}: {second}");
                kept += usize::from(after.contains(&second));
            }
            workspace.apply(Intent::Undo);
            assert_eq!(marked(&workspace), before);
        }
    }
    assert!(kept >= 10, "only {kept}");
}

#[test]
fn an_undecided_search_leaves_its_marks_in_the_editor() {
    let mut workspace = entered("YWOBWWGYBWBRYRYBBOBWRRGGOGWWWROYRROWGROYOGGBGYOYOBRBGY");
    workspace.apply(Intent::Check);
    search(&mut workspace);
    shows(&workspace, "Only your cube can tell");
    let found = marked(&workspace);
    assert_eq!(found, [28, 30, 32, 34]);
    workspace.apply(Intent::Edit);
    assert_eq!(marked(&workspace), found);
    assert_eq!(workspace.current().unwrap().cursor(), 28);
}

/// The learner has corrected what the marks were about. Another mistake
/// elsewhere has marks of its own.
#[test]
fn marks_do_not_wait_for_a_mistake_elsewhere() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    let mut workspace = entered(&swapped(&solved, &[(2, 11), (6, 18)]));
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    let (first, other) = ([6, 18, 38], [2, 11, 45]);
    assert_eq!(marked(&workspace), first);
    for (index, colour) in [(6, Face::U), (18, Face::F)] {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(Some(colour)));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
    }
    assert_eq!(marked(&workspace), [0; 0]);
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    assert_eq!(marked(&workspace), other);
}

/// Whoever enters a cube again has looked at every sticker.
#[test]
fn stickers_entered_again_are_not_in_question() {
    let right = mixed();
    // Two edges in each other's place, a flipped edge and an impossible corner
    for pairs in [[(1, 3), (46, 37)], [(7, 19), (7, 7)], [(2, 11), (2, 2)]] {
        let mut workspace = entered(&swapped(&right, &pairs));
        workspace.apply(Intent::Check);
        workspace.apply(Intent::Edit);
        let before = marked(&workspace);
        assert!(!before.is_empty());
        assert_eq!(workspace.apply(Intent::Clear), Reply::Done);
        assert_eq!(marked(&workspace), [0; 0]);
        workspace.apply(Intent::Undo);
        assert_eq!(marked(&workspace), before);
        workspace.apply(Intent::Redo);
        for (i, letter) in right.char_indices().filter(|(i, _)| i % 9 != 4) {
            let colour = |&f: &Face| swatch(&Scheme::default(), f).letter() == letter;
            workspace.apply(Intent::Side(Face::ALL[i / 9]));
            workspace.apply(Intent::Brush(Face::ALL.into_iter().find(colour)));
            assert_eq!(workspace.apply(Intent::Cell(i)), Reply::Done);
            assert_eq!(marked(&workspace), [0; 0], "after {i}");
        }
    }
    // One sticker that was right after all
    let mut workspace = entered(&swapped(&right, &[(7, 19)]));
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    let before = marked(&workspace);
    let index = workspace.current().unwrap().cursor();
    let colour = workspace.current().unwrap().grid()[index];
    assert!(before.contains(&index));
    workspace.apply(Intent::Erase);
    workspace.apply(Intent::Brush(colour));
    workspace.apply(Intent::Cell(index));
    assert!(!marked(&workspace).contains(&index));
    assert_eq!(marked(&workspace).len(), before.len() - 1);
}

/// "The marked stickers cannot be on one cube" is about these and no others.
#[test]
fn a_warning_marks_only_the_stickers_it_is_about() {
    let solved = letters(&Cube::solved(), &Scheme::default());
    // Two edges in each other's place
    let mut workspace = entered(&swapped(&solved, &[(10, 19)]));
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    let before = marked(&workspace);
    assert_eq!(before, [5, 7, 10, 19]);
    // An empty place, and a corner with a colour that is there twice
    for (index, colour) in [(33, None), (2, Some(Face::R))] {
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(colour));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
    }
    let conflict = workspace.current().unwrap().draft.validate().unwrap_err();
    if matches!(conflict, Conflict::Overfilled { .. }) {
        workspace.apply(Intent::Side(Face::R));
        workspace.apply(Intent::Brush(None));
        workspace.apply(Intent::Cell(17));
    }
    shows(&workspace, "The marked stickers cannot be on one cube");
    let conflict = workspace.current().unwrap().draft.validate().unwrap_err();
    let mut about = page::affected(&conflict);
    about.sort_unstable();
    assert_eq!(marked(&workspace), about);
    assert!(!marked(&workspace).iter().any(|index| before.contains(index)));
    workspace.apply(Intent::Undo);
    workspace.apply(Intent::Undo);
    workspace.apply(Intent::Undo);
    assert_eq!(marked(&workspace), before, "and the others are still in question");
}

#[test]
fn undo_leaves_the_marks_of_a_suggestion_behind() {
    let mut turned: Vec<char> = mixed().chars().collect();
    let side: Vec<char> = (0..9).map(|i| turned[18 + [6, 3, 0, 7, 4, 1, 8, 5, 2][i]]).collect();
    turned.splice(18..27, side);
    let mut workspace = entered(&turned.into_iter().collect::<String>());
    workspace.apply(Intent::Check);
    search(&mut workspace);
    assert!(matches!(workspace.current().unwrap().stage, Stage::Suggestion(_)));
    assert!(!workspace.current().unwrap().marks().is_empty());
    assert_eq!(workspace.apply(Intent::Undo), Reply::Done);
    assert_eq!(workspace.current().unwrap().marks(), [0; 0]);
}

#[test]
fn a_double_click_is_two_presses_close_in_place_and_time() {
    let ms = std::time::Duration::from_millis;
    let at = Vec2::new(100.0, 100.0);
    let mut reading = Reading::default();
    reading.look(Some(1), ms(16));
    reading.press(at, Some(1));
    assert!(!reading.repeats(at, Some(1)), "nothing has happened yet");
    // The frame of the press may be the first one for a minute.
    reading.look(Some(1), ms(60_000));
    assert!(reading.repeats(at, Some(2)));
    // Nor does a hitch make it a long time ago.
    reading.look(Some(2), ms(5000));
    assert!(reading.repeats(at, Some(2)));
    // The third of three quick presses is not meant either.
    reading.press(at, Some(2));
    assert!(reading.repeats(at, Some(2)));
    assert!(!reading.repeats(at + 20.0, Some(2)));
    for _ in 0..5 {
        assert!(reading.repeats(at, Some(2)));
        reading.look(Some(2), ms(100));
    }
    assert!(!reading.repeats(at, Some(2)));
}

/// The learner has looked, and the sticker really has that colour.
#[test]
fn painting_a_marked_sticker_in_its_own_colour_confirms_it() {
    let bad = swapped(&mixed(), &[(7, 19)]);
    let mut workspace = entered(&bad);
    workspace.apply(Intent::Check);
    workspace.apply(Intent::Edit);
    let before = marked(&workspace);
    let mut left = before.clone();
    for &index in &before {
        let colour = workspace.current().unwrap().grid()[index];
        workspace.apply(Intent::Side(Face::ALL[index / 9]));
        workspace.apply(Intent::Brush(colour));
        assert_eq!(workspace.apply(Intent::Cell(index)), Reply::Done);
        left.retain(|&i| i != index);
        assert_eq!(marked(&workspace), left);
        // Only once, or a drag would fill the history.
        assert_eq!(workspace.apply(Intent::Stroke(index)), Reply::Ignored);
    }
    assert_eq!(workspace.stickers().unwrap(), bad);
    workspace.apply(Intent::Undo);
    assert_eq!(marked(&workspace), before[before.len() - 1..]);
    // The same stickers again, and somebody has looked.
    workspace.apply(Intent::Redo);
    workspace.apply(Intent::Check);
    assert!(matches!(workspace.current().unwrap().stage, Stage::Problem(_)));
    assert!(workspace.current().unwrap().rechecked());
}
