//! From an agreed position to a solved cube, without a window or a disk.

use super::*;
use crate::scene::Turning;
use cube::Turn;
use cube::method::Stage as Goal;
use gameplay::physical::Operation;

/// Answers everything the page waits for, as the background would.
pub fn plan(workspace: &mut Workspace) {
    while let Some((id, wish)) = workspace.wish() {
        workspace.answered(id, wish.fulfil(&Cancellation::default()));
    }
}

/// A cube mixed like this in the usual colours and grip, ready for its first
/// turn.
pub fn started(turns: &str) -> Workspace {
    let cube = Cube::from_sequence(&parse_sequence(turns).unwrap());
    let mut workspace = entered(&letters(&cube, &Scheme::default()));
    press(&mut workspace, "Enter Enter");
    plan(&mut workspace);
    assert_eq!(solve(&workspace).phase(), Coaching::Waiting);
    workspace
}

pub fn solve(workspace: &Workspace) -> &Solve {
    workspace.current().unwrap().solving().unwrap()
}

/// The turns on display.
pub fn unit(workspace: &Workspace) -> Vec<Turn> {
    solve(workspace).coaching().instruction().unwrap().turns().to_vec()
}

/// The agreed cube as it looks. Nobody sees how a centre is twisted.
fn looks(workspace: &Workspace) -> [Face; 54] {
    workspace.agreed().unwrap().facelets()
}

/// A learner who does what the page says.
pub fn done(workspace: &mut Workspace, real: &mut Cube) -> Reply {
    real.apply_all(&unit(workspace));
    let ticket = solve(workspace).ticket();
    let reply = workspace.apply(Intent::Done(ticket));
    plan(workspace);
    assert_eq!(looks(workspace), real.facelets(), "both cubes have to stay the same");
    if let View::Finished(stage) = solve(workspace).view {
        assert_eq!(reply, Reply::Agreed, "{stage:?}");
        assert_eq!(press(workspace, "Space"), [Reply::Done]);
    }
    reply
}

pub fn title(workspace: &Workspace) -> String {
    let page = Page::new(workspace);
    let title = page.blocks.iter().find_map(|block| match block {
        Block::Title(title) => Some(title.clone()),
        _ => None,
    });
    title.expect("every page has a title")
}

fn label(workspace: &Workspace, action: Intent) -> Option<String> {
    let page = Page::new(workspace);
    let controls = page.controls();
    let found = controls.iter().find(|c| c.action == Action::MyCube(action) && c.enabled);
    found.map(|control| control.label.clone())
}

/// Every page of a solve, for the rules that hold everywhere.
pub fn pages() -> Vec<Workspace> {
    let after = |intents: &[Intent]| {
        let mut workspace = started(MIXED);
        let ticket = solve(&workspace).ticket();
        assert_ne!(workspace.apply(Intent::Done(ticket)), Reply::Ignored);
        plan(&mut workspace);
        for &intent in intents {
            assert_ne!(workspace.apply(intent), Reply::Ignored, "{intent:?}");
            if intent != Intent::Short {
                plan(&mut workspace);
            }
        }
        workspace
    };
    let mut short = after(&[Intent::Short]);
    plan(&mut short);
    let mut following = after(&[Intent::Short]);
    plan(&mut following);
    following.apply(Intent::Follow);
    let mut moved = after(&[Intent::Stuck, Intent::Moved]);
    moved.paste("R");
    moved.apply(Intent::Submit);
    let mut paused = after(&[Intent::Cancel]);
    let id = paused.newest().unwrap();
    let home = after(&[Intent::Cancel]);
    paused.apply(Intent::Resume(id));
    let mut solved = entered(&letters(&Cube::solved(), &Scheme::default()));
    press(&mut solved, "Enter Enter");
    let mut course = Workspace::default();
    course.apply(Intent::Course);
    let introduction = |chapter| {
        let mut workspace = Workspace::default();
        workspace.apply(Intent::Introduce(chapter));
        workspace
    };
    let mut finished = started(MIXED);
    let mut tries = 0..400;
    while !matches!(solve(&finished).view, View::Finished(_)) {
        tries.next().expect("this page has to come some time");
        let ticket = solve(&finished).ticket();
        assert_ne!(finished.apply(Intent::Done(ticket)), Reply::Ignored);
    }
    let mut pages: Vec<_> = ChapterId::ALL.into_iter().map(introduction).collect();
    pages.extend(vec![
        course,
        finished,
        after(&[]),
        after(&[Intent::Mode(Mode::Guide)]),
        after(&[Intent::Mode(Mode::Hint)]),
        after(&[Intent::Mode(Mode::Hint), Intent::Reveal(Reveal::Goal)]),
        after(&[Intent::Mode(Mode::Hint), Intent::Reveal(Reveal::Turns)]),
        after(&[Intent::Stuck]),
        after(&[Intent::Stuck, Intent::Moved]),
        after(&[Intent::Stuck, Intent::Rescan]),
        after(&[Intent::Study]),
        after(&[Intent::Study, Intent::Play]),
        after(&[Intent::Earlier]),
        after(&[Intent::Short]),
        after(&[Intent::Introduce(ChapterId::Stage(Goal::MiddleEdges))]),
        short,
        following,
        moved,
        paused,
        home,
        solved,
    ]);
    pages
}

#[test]
fn turn_by_turn_to_a_solved_cube() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    let (mut stages, mut turns) = (0, 0);
    let reply = loop {
        let [turn] = unit(&workspace)[..] else { panic!("one turn at a time") };
        turns += usize::from(!turn.is_whole_cube());
        match done(&mut workspace, &mut real) {
            Reply::Done => {}
            Reply::Agreed => stages += 1,
            reply => break reply,
        }
        assert_eq!(looks(&workspace), real.facelets());
        assert!(turns < 400);
    };
    assert_eq!(reply, Reply::Solved);
    assert!(real.is_solved());
    assert!((4..=7).contains(&stages), "{stages}");
    assert_eq!(title(&workspace), "Solved");
    shows(&workspace, &format!("in {turns} turns"));
    assert!(workspace.current().unwrap().is_solved());
    // The list says the same, and solving it again starts from there.
    press(&mut workspace, "Escape");
    shows(&workspace, &format!("Solved in {turns} turns"));
    let id = workspace.newest().unwrap();
    workspace.apply(Intent::Resume(id));
    assert_eq!(title(&workspace), "Solved");
}

#[test]
fn a_whole_step_at_once_ends_in_the_same_place() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    assert_eq!(workspace.apply(Intent::Mode(Mode::Guide)), Reply::Done);
    let mut longest = 0;
    while !real.is_solved() {
        longest = longest.max(unit(&workspace).len());
        assert_ne!(done(&mut workspace, &mut real), Reply::Ignored);
        assert_eq!(looks(&workspace), real.facelets());
    }
    assert!(longest > 4, "{longest}");
    assert_eq!(title(&workspace), "Solved");
}

#[test]
fn a_second_done_does_not_answer_for_the_next_turn() {
    let mut workspace = started(MIXED);
    let ticket = solve(&workspace).ticket();
    let first = unit(&workspace);
    assert_eq!(workspace.apply(Intent::Done(ticket)), Reply::Done);
    let agreed = workspace.agreed().unwrap().clone();
    assert_eq!(workspace.apply(Intent::Done(ticket)), Reply::Ignored);
    assert_eq!(workspace.agreed().unwrap(), &agreed);
    let mut expected = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    expected.apply_all(&first);
    assert_eq!(agreed.facelets(), expected.facelets());
}

#[test]
fn space_and_return_confirm_with_both_hands_on_the_cube() {
    let mut workspace = started(MIXED);
    for key in ["Space", "Enter", "Space"] {
        let before = workspace.agreed().unwrap().clone();
        assert_ne!(press(&mut workspace, key), [Reply::Ignored]);
        plan(&mut workspace);
        assert_ne!(workspace.agreed().unwrap(), &before, "{key}");
    }
    // A hint does not say that anything has been done.
    workspace.apply(Intent::Mode(Mode::Hint));
    let before = workspace.agreed().unwrap().clone();
    press(&mut workspace, "r Space r");
    assert_eq!(title(&workspace), "Does it look like this?");
    assert_eq!(workspace.agreed().unwrap(), &before);
    assert_ne!(press(&mut workspace, "Enter"), [Reply::Ignored]);
    assert_ne!(workspace.agreed().unwrap(), &before);
}

#[test]
fn looking_around_says_nothing_about_the_cube() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    for _ in 0..4 {
        done(&mut workspace, &mut real);
    }
    let revision = workspace.current().unwrap().record.revision();
    let now = unit(&workspace);
    // Back to the first turn and on again
    press(&mut workspace, "Left Left Left Left");
    shows(&workspace, "1 of 4 behind you");
    assert_eq!(press(&mut workspace, "Left"), [Reply::Ignored]);
    let film = workspace.film().unwrap();
    let first = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    assert_eq!(film.start.facelets(), first.facelets());
    press(&mut workspace, "Right Right");
    shows(&workspace, "3 of 4 behind you");
    assert_eq!(press(&mut workspace, "Space"), [], "nothing to confirm in the past");
    press(&mut workspace, "Right Right");
    assert_eq!(unit(&workspace), now);
    // The rest of the solve, turn by turn, and back with Escape
    workspace.apply(Intent::Study);
    let film = workspace.film().unwrap();
    let mut end = film.start.clone();
    end.apply_all(&film.turns);
    assert!(end.is_solved(), "all of it is there to watch");
    press(&mut workspace, "Space Right Left r Escape");
    assert_eq!(unit(&workspace), now);
    for intent in [Intent::Replay, Intent::Mode(Mode::Guide), Intent::Mode(Mode::Teach)] {
        assert_eq!(workspace.apply(intent), Reply::Done, "{intent:?}");
    }
    assert_eq!(looks(&workspace), real.facelets());
    assert_eq!(workspace.current().unwrap().record.revision(), revision);
    assert!(workspace.orders.iter().all(|order| matches!(order, Order::Keep(_))));
}

#[test]
fn whoever_comes_back_compares_first() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    while solve(&workspace).coaching().face_turns() == 0 {
        done(&mut workspace, &mut real);
    }
    let next = unit(&workspace);
    press(&mut workspace, "Escape");
    shows(&workspace, "1 turn done");
    press(&mut workspace, "Enter");
    assert_eq!(title(&workspace), "Is this still your cube?");
    let entries = |workspace: &Workspace| {
        workspace.current().unwrap().record.journal().unwrap().entries().len()
    };
    let before = entries(&workspace);
    assert_eq!(press(&mut workspace, "Enter"), [Reply::Agreed]);
    plan(&mut workspace);
    assert_eq!(unit(&workspace), next);
    assert_eq!(entries(&workspace), before, "nothing has changed");
}

#[test]
fn other_turns_lead_to_a_new_way() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    done(&mut workspace, &mut real);
    press(&mut workspace, "h");
    assert_eq!(title(&workspace), "Compare your cube");
    workspace.apply(Intent::Moved);
    press(&mut workspace, "Enter");
    shows(&workspace, "Type the turns first.");
    workspace.paste("R2 Y");
    press(&mut workspace, "Enter");
    shows(&workspace, "“Y” is not a turn");
    press(&mut workspace, "Cmd-Backspace");
    workspace.paste("R2 y");
    press(&mut workspace, "Enter");
    assert_eq!(title(&workspace), "Is this your cube now?");
    assert_eq!(looks(&workspace), real.facelets(), "only an answer changes that");
    real.apply_all(&parse_sequence("R2 y").unwrap());
    assert_eq!(solve(&workspace).position().facelets(), real.facelets());
    // Back takes it back.
    press(&mut workspace, "Escape");
    assert_eq!(title(&workspace), "Is this still your cube?");
    workspace.apply(Intent::Moved);
    workspace.paste("R2 y");
    press(&mut workspace, "Enter Enter");
    plan(&mut workspace);
    assert_eq!(looks(&workspace), real.facelets());
    while !real.is_solved() {
        assert_ne!(done(&mut workspace, &mut real), Reply::Ignored);
    }
    assert_eq!(title(&workspace), "Solved");
}

#[test]
fn stickers_entered_again_replace_the_position() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    done(&mut workspace, &mut real);
    let agreed = workspace.agreed().unwrap().clone();
    workspace.apply(Intent::Stuck);
    workspace.apply(Intent::Rescan);
    press(&mut workspace, "r r");
    assert!(workspace.agreed().is_none(), "stickers are on display");
    press(&mut workspace, "Escape");
    shows(&workspace, "Entering it again, 2 of 48 stickers");
    // Never mind
    press(&mut workspace, "Enter");
    assert_eq!(workspace.apply(Intent::Discard), Reply::Done);
    assert_eq!(title(&workspace), "Is this still your cube?");
    assert_eq!(workspace.agreed().unwrap(), &agreed);
    // This time for real
    workspace.apply(Intent::Rescan);
    real.apply_all(&parse_sequence("B D2").unwrap());
    copy(&mut workspace, &letters(&real, &Scheme::default()));
    press(&mut workspace, "Enter");
    assert_eq!(press(&mut workspace, "Enter"), [Reply::Agreed]);
    plan(&mut workspace);
    assert_eq!(looks(&workspace), real.facelets());
    let journal = workspace.current().unwrap().record.journal().unwrap();
    assert!(matches!(journal.entries().last().unwrap().operation, Operation::Corrected(_)));
}

#[test]
fn a_short_way_solves_the_cube_and_promises_no_more() {
    let mut workspace = started("R U F'");
    let mut real = Cube::from_sequence(&parse_sequence("R U F'").unwrap());
    let lesson = unit(&workspace);
    workspace.apply(Intent::Short);
    assert_eq!(title(&workspace), "One moment");
    plan(&mut workspace);
    shows(&workspace, "There may be an even shorter way");
    // Escape leaves the lesson as it was.
    press(&mut workspace, "Escape");
    assert_eq!(unit(&workspace), lesson);
    workspace.apply(Intent::Short);
    plan(&mut workspace);
    press(&mut workspace, "Enter");
    shows(&workspace, "Short way · 3 turns to go");
    done(&mut workspace, &mut real);
    // The lesson goes on from wherever this is.
    assert_eq!(workspace.apply(Intent::Mode(Mode::Teach)), Reply::Done);
    plan(&mut workspace);
    assert!(solve(&workspace).coaching().step().is_some());
    workspace.apply(Intent::Short);
    plan(&mut workspace);
    workspace.apply(Intent::Follow);
    for _ in 0..2 {
        done(&mut workspace, &mut real);
    }
    assert!(real.is_solved());
    assert_eq!(title(&workspace), "Solved");
}

#[test]
fn a_solved_cube_needs_no_turn() {
    let mut workspace = entered(&letters(&Cube::solved(), &Scheme::default()));
    press(&mut workspace, "Enter Enter");
    assert_eq!(title(&workspace), "It is solved already");
    assert!(workspace.wish().is_none());
    assert_eq!(workspace.apply(Intent::Earlier), Reply::Ignored);
    // It does not count as unfinished.
    press(&mut workspace, "Escape");
    assert_eq!(workspace.unfinished(), 0);
}

/// Names that no colour has, so nothing can fall back on the usual ones.
#[test]
fn every_text_of_a_solve_uses_the_learners_colours() {
    let labels = ["blue", "pink", "gold", "violet", "black", "silver"].map(String::from);
    let scheme = Scheme::new(labels).unwrap();
    let setup = Setup { scheme: scheme.clone(), top: Face::D, front: Face::R, ..default() };
    let mut real = Cube::solved().reoriented(&setup.grip());
    real.apply_all(&parse_sequence(MIXED).unwrap());
    let mut workspace = Workspace::default();
    let draft = Draft::from_scramble(scheme.clone(), setup.grip(), MIXED).unwrap();
    workspace.open(&setup, draft);
    press(&mut workspace, "Enter");
    plan(&mut workspace);
    assert_eq!(looks(&workspace), real.facelets());
    let mut regrips = 0;
    while !real.is_solved() {
        let text = words(&Page::new(&workspace)).to_lowercase();
        for usual in ["white", "yellow", "red", "orange", "green"] {
            let known = text.split(|c: char| !c.is_alphabetic()).any(|word| word == usual);
            assert!(!known, "{usual} in\n{text}");
        }
        regrips += usize::from(unit(&workspace)[0].is_whole_cube());
        done(&mut workspace, &mut real);
        let shown = workspace.film().map(|film| film.scheme);
        assert!(shown.is_none_or(|shown| shown == scheme));
    }
    assert!(regrips > 0, "the lesson starts on another side");
}

/// The picture plays exactly the turns on the page, from the learner's cube.
#[test]
fn the_picture_shows_the_turns_on_the_page() {
    let mut workspace = started(MIXED);
    for mode in [Mode::Guide, Mode::Teach] {
        workspace.apply(Intent::Mode(mode));
        let film = workspace.film().unwrap();
        assert_eq!((film.from, film.until), (0, film.turns.len()));
        assert_eq!(film.turns, unit(&workspace));
        assert_eq!(&film.start, workspace.agreed().unwrap());
        let mut projector = Projector::default();
        projector.load(Some(film.clone()));
        let mut seen = Vec::new();
        for _ in 0..2000 {
            projector.advance(Duration::from_millis(16));
            if let Some(Turning { turn, .. }) = projector.picture().turning()
                && seen.last() != Some(&turn)
            {
                seen.push(turn);
            }
            if !projector.is_running() {
                break;
            }
        }
        assert_eq!(seen, film.turns);
    }
    // Another film for the same turns, so that they start over.
    let before = workspace.film().unwrap().id;
    press(&mut workspace, "r");
    assert_ne!(workspace.film().unwrap().id, before);
}

#[test]
fn a_question_and_the_list_stop_the_picture() {
    let mut workspace = started(MIXED);
    let id = workspace.current().unwrap().id();
    assert!(workspace.film().is_some());
    workspace.apply(Intent::Ask(Question::Delete(id)));
    assert!(workspace.film().is_none());
    workspace.apply(Intent::Cancel);
    press(&mut workspace, "Escape");
    assert!(workspace.film().is_none());
    assert!(workspace.preview().stickers().is_some());
}

/// Every step is written down once, and only what has been agreed.
#[test]
fn each_answer_goes_to_the_disk_and_nothing_else() {
    let mut workspace = started(MIXED);
    workspace.orders.clear();
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    for _ in 0..3 {
        done(&mut workspace, &mut real);
        let [Order::Keep(kept)] = &workspace.orders[..] else { panic!("{:?}", workspace.orders) };
        assert_eq!(kept.journal().unwrap().position().facelets(), real.facelets());
        workspace.orders.clear();
    }
    press(&mut workspace, "r Left Right h Escape Escape Enter");
    assert!(workspace.orders.is_empty(), "{:?}", workspace.orders);
}

/// Back from the disk, the solve goes on where it was.
#[test]
fn a_restored_solve_goes_on_with_the_same_turn() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    for turns in 0..60 {
        let record = workspace.current().unwrap().record.clone();
        let mut later = Workspace::default();
        later.sessions.push(Session::restore(record));
        let id = later.newest().unwrap();
        later.apply(Intent::Resume(id));
        assert_eq!(title(&later), "Is this still your cube?", "after {turns}");
        press(&mut later, "Enter");
        plan(&mut later);
        assert_eq!(unit(&later), unit(&workspace), "after {turns}");
        done(&mut workspace, &mut real);
    }
}

#[test]
fn the_list_counts_turns_and_names_the_stage() {
    let mut workspace = started(MIXED);
    press(&mut workspace, "Escape");
    shows(&workspace, "Ready to solve");
    press(&mut workspace, "Enter Enter");
    plan(&mut workspace);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    while solve(&workspace).coaching().completed_stages() < 2 {
        done(&mut workspace, &mut real);
    }
    let turns = solve(&workspace).coaching().face_turns();
    press(&mut workspace, "Escape");
    shows(&workspace, &format!("{turns} turns done"));
}

/// The page says how to do every turn that a lesson can ask for.
#[test]
fn every_turn_has_words_and_large_letters() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    while !real.is_solved() {
        let turn = unit(&workspace)[0];
        let page = Page::new(&workspace);
        let moves = page.blocks.iter().find_map(|block| match block {
            Block::Card(blocks) => blocks.iter().find_map(|block| match block {
                Block::Moves(moves) => Some(moves.clone()),
                _ => None,
            }),
            _ => None,
        });
        if turn.is_whole_cube() {
            assert!(moves.is_none());
        } else {
            let moves = moves.unwrap();
            let [Move { notation, text, side }] = &moves[..] else { panic!("one turn") };
            assert_eq!(*notation, turn.to_string());
            assert!(text.contains("in the middle."), "{text}");
            // The arrow goes round the side that the notation names.
            let side = side.as_ref().unwrap();
            let face = Face::ALL
                .into_iter()
                .find(|f| Turn::face(*f, side.clockwise).is_some_and(|known| known == turn));
            let centre = Scheme::default();
            let centre = swatch(&centre, real.center_color(face.unwrap()));
            assert_eq!(side.cells[4].swatch, Some(centre));
        }
        let ticket = solve(&workspace).ticket();
        assert_eq!(label(&workspace, Intent::Done(ticket)).as_deref(), Some("Done"));
        done(&mut workspace, &mut real);
    }
}

#[test]
fn a_group_never_shows_less_than_it_asks_for() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    workspace.apply(Intent::Mode(Mode::Guide));
    let mut repeated = 0;
    while !real.is_solved() {
        let turns = unit(&workspace);
        let page = Page::new(&workspace);
        let card = page.blocks.iter().find_map(|block| match block {
            Block::Card(blocks) => Some(blocks.clone()),
            _ => None,
        });
        if let Some(card) = card.filter(|_| turns.len() > 1) {
            let Block::Moves(moves) = &card[0] else { panic!("{card:?}") };
            let rounds = match card.get(1) {
                Some(Block::Name(text)) => text.split(' ').next().unwrap().parse().unwrap(),
                _ => 1,
            };
            let said: Vec<_> = moves.iter().map(|m| m.notation.clone()).collect();
            let all: Vec<_> = turns.iter().map(ToString::to_string).collect();
            assert_eq!(vec![said; rounds].concat(), all);
            repeated += usize::from(rounds > 1);
        }
        done(&mut workspace, &mut real);
    }
    assert!(repeated > 0);
}

/// The page after a stage makes claims about the cube. Check them with the
/// stickers alone, the way the learner does.
#[test]
fn a_finished_stage_looks_the_way_the_page_says() {
    use Face::{B, D, F, L, R, U};
    let sides = [F, R, B, L];
    let mut seen = Vec::new();
    for turns in [MIXED, "F2 L U2 B' D R' F U L2 D2 B R", "D' R2 B U F' L2 U' R D2 F"] {
        let mut workspace = started(turns);
        let mut real = Cube::from_sequence(&parse_sequence(turns).unwrap());
        while !real.is_solved() {
            real.apply_all(&unit(&workspace));
            let ticket = solve(&workspace).ticket();
            workspace.apply(Intent::Done(ticket));
            plan(&mut workspace);
            let View::Finished(stage) = solve(&workspace).view else { continue };
            seen.push(stage);
            let stickers = real.facelets();
            let at = |side: Face, cell: usize| stickers[9 * side.index() + cell];
            let row = |side: Face, cells: &[usize]| {
                cells.iter().all(|&cell| at(side, cell) == at(side, 4))
            };
            assert_eq!(at(D, 4), U, "white is below");
            let below = sides.iter().all(|&side| row(side, &[7]));
            assert!(row(D, &[1, 3, 5, 7]) && below, "{stage:?}");
            if stage >= Goal::WhiteCorners {
                let all = [0, 1, 2, 3, 5, 6, 7, 8];
                assert!(row(D, &all) && sides.iter().all(|&side| row(side, &[6, 7, 8])));
            }
            if stage >= Goal::MiddleEdges {
                assert!(sides.iter().all(|&side| row(side, &[3, 5])));
            }
            if stage >= Goal::YellowCross {
                assert!(row(U, &[1, 3, 5, 7]));
            }
            if stage >= Goal::YellowEdges {
                assert!(sides.iter().all(|&side| row(side, &[1])));
            }
            if stage >= Goal::PlaceCorners {
                for (top, right, left, front, side) in
                    [(8, 0, 2, F, R), (2, 0, 2, R, B), (0, 0, 2, B, L), (6, 0, 2, L, F)]
                {
                    let mut corner = [at(U, top), at(side, right), at(front, left)];
                    let mut centres = [at(U, 4), at(side, 4), at(front, 4)];
                    corner.sort_unstable_by_key(|face| face.index());
                    centres.sort_unstable_by_key(|face| face.index());
                    assert_eq!(corner, centres);
                }
                shows(&workspace, "They come back with the last corner");
            }
            shows(&workspace, "Go on");
            // Whatever is pressed now is not about a turn.
            let agreed = workspace.agreed().unwrap().clone();
            press(&mut workspace, "Enter");
            assert_eq!(workspace.agreed().unwrap(), &agreed);
            assert!(matches!(solve(&workspace).view, View::Now));
        }
    }
    for stage in &Goal::ALL[..6] {
        assert!(seen.contains(stage), "{stage:?} was never shown");
    }
}

#[test]
fn every_introduction_can_be_left_out_and_seen_again() {
    let mut workspace = Workspace::default();
    workspace.apply(Intent::Course);
    let page = Page::new(&workspace);
    for chapter in ChapterId::ALL {
        let intent = Action::MyCube(Intent::Introduce(chapter));
        assert!(page.controls().iter().any(|control| control.action == intent), "{chapter:?}");
    }
    // One after the other with Return, and every film shows what it is for.
    workspace.apply(Intent::Introduce(ChapterId::HandleTheCube));
    for chapter in ChapterId::ALL {
        assert_eq!(title(&workspace), chapter.title());
        for (id, _) in lesson::demos(chapter) {
            assert_eq!(workspace.apply(Intent::Demo(id)), Reply::Done);
            let film = workspace.film().unwrap();
            assert!(!film.turns.is_empty());
            let mut end = film.start.clone();
            end.apply_all(&film.turns);
            assert!(end.is_solved());
            let yellow = film.start.center_color(Face::U) == Face::D;
            assert_eq!(yellow, chapter.stage().is_some(), "{chapter:?}");
            assert_eq!(press(&mut workspace, "r"), [Reply::Done]);
            assert_ne!(workspace.film().unwrap().id, film.id, "from the start again");
        }
        press(&mut workspace, "Enter");
    }
    shows(&workspace, "How do you hold it?");
    // And out again at any point
    workspace.apply(Intent::Cancel);
    workspace.apply(Intent::Introduce(ChapterId::FirstSequence));
    press(&mut workspace, "Escape Escape");
    shows(&workspace, "Copy the stickers of a real cube");
    assert!(workspace.orders.is_empty() && workspace.sessions.is_empty());
}

#[test]
fn an_introduction_during_a_solve_leads_back_to_the_same_turn() {
    let labels = ["blue", "pink", "gold", "violet", "black", "silver"].map(String::from);
    let scheme = Scheme::new(labels).unwrap();
    let setup = Setup { scheme: scheme.clone(), ..default() };
    let mut workspace = Workspace::default();
    workspace.open(&setup, Draft::from_scramble(scheme.clone(), setup.grip(), MIXED).unwrap());
    press(&mut workspace, "Enter");
    plan(&mut workspace);
    let before = (unit(&workspace), workspace.agreed().cloned());
    for back in ["Escape", "Enter"] {
        let chapter = ChapterId::for_stage(Goal::WhiteCross);
        assert!(label(&workspace, Intent::Introduce(chapter)).is_some());
        workspace.apply(Intent::Introduce(chapter));
        assert_eq!(title(&workspace), "Blue cross");
        assert_eq!(workspace.film().unwrap().scheme, scheme);
        assert!(!words(&Page::new(&workspace)).to_lowercase().contains("white"));
        press(&mut workspace, back);
        assert_eq!((unit(&workspace), workspace.agreed().cloned()), before);
    }
}

/// The disk answers late. What the learner has done since then stays.
#[test]
fn an_older_copy_from_the_disk_replaces_nothing() {
    let mut workspace = started(MIXED);
    let older = workspace.current().unwrap().record.clone();
    let id = older.id();
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    done(&mut workspace, &mut real);
    let next = unit(&workspace);
    let report = Report {
        status: Status::Ready,
        unsaved: false,
        entries: Vec::new(),
        opened: None,
        loaded: vec![(id, Ok(older))],
    };
    workspace.receive(report);
    assert_eq!(unit(&workspace), next);
    assert_eq!(looks(&workspace), real.facelets());
}

// --- Found by an independent review --------------------------------------------

/// Ready for its first real turn: the cube is held yellow side up by now.
fn turned_over() -> (Workspace, Cube) {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    done(&mut workspace, &mut real);
    (workspace, real)
}

fn until(workspace: &mut Workspace, real: &mut Cube, there: impl Fn(&Workspace) -> bool) {
    while !there(workspace) {
        done(workspace, real);
    }
}

fn says(workspace: &Workspace, line: &str) -> bool {
    words(&Page::new(workspace)).contains(line)
}

#[test]
fn a_side_is_named_the_way_the_cube_is_held_by_now() {
    let (mut workspace, _) = turned_over();
    press(&mut workspace, "Escape Enter");
    assert_eq!(title(&workspace), "Is this still your cube?");
    for side in Face::ALL {
        workspace.apply(Intent::Side(side));
        let cube = solve(&workspace).position();
        let name = |side| cube.center_color(side).color_name();
        let said = format!("{} side, with {} above it", name(side), name(guide::above(side)));
        assert_eq!(workspace.heading().1.to_lowercase(), said);
    }
}

#[test]
fn pause_means_pause_on_the_page_of_a_finished_stage() {
    let mut workspace = started(MIXED);
    let mut tries = 0..400;
    while !matches!(solve(&workspace).view, View::Finished(_)) {
        tries.next().expect("this page has to come some time");
        let ticket = solve(&workspace).ticket();
        workspace.apply(Intent::Done(ticket));
    }
    assert_eq!(label(&workspace, Intent::Cancel).as_deref(), Some("Pause"));
    workspace.apply(Intent::Cancel);
    assert!(matches!(workspace.place, Place::Home));
}

#[test]
fn a_cube_to_compare_shows_all_of_its_stickers() {
    let (mut workspace, _) = turned_over();
    workspace.apply(Intent::Mode(Mode::Hint));
    workspace.apply(Intent::Reveal(Reveal::Goal));
    assert!(says(&workspace, "Compare every side"));
    let mut projector = Projector::default();
    projector.load(workspace.film());
    assert!(projector.picture().stickers().unwrap().iter().all(|sticker| !sticker.dimmed));
}

/// Both hands are on the cube, so a key is pressed without looking. It must
/// not lead anywhere that the page does not mention.
#[test]
fn keys_do_only_what_the_page_offers() {
    for (key, intent) in [("h", Intent::Stuck), ("Left", Intent::Earlier)] {
        for mut workspace in pages() {
            if workspace.current().and_then(Session::solving).is_none() {
                continue;
            }
            // There the arrows go through the film, and the page has buttons for it.
            let studying = matches!(solve(&workspace).view, View::Study(_)) && key == "Left";
            if label(&workspace, intent).is_some() || studying {
                continue;
            }
            let (page, name) = (page::location(&workspace), title(&workspace));
            press(&mut workspace, key);
            assert_eq!(page::location(&workspace), page, "{key} on {name}");
        }
    }
    let mut workspace = started("R");
    let mut real = Cube::from_sequence(&parse_sequence("R").unwrap());
    until(&mut workspace, &mut real, |workspace| solve(workspace).phase() == Coaching::Complete);
    press(&mut workspace, "Left h");
    assert_eq!(title(&workspace), "You did this");
}

#[test]
fn the_space_bar_does_what_the_hint_page_says() {
    let (mut workspace, _) = turned_over();
    workspace.apply(Intent::Mode(Mode::Hint));
    assert!(says(&workspace, "Space when it is done"));
    assert!(!says(&workspace, "to see it again"), "nothing has been shown");
    press(&mut workspace, "Space");
    assert_eq!(title(&workspace), "Does it look like this?");
    let before = solve(&workspace).ticket().position();
    press(&mut workspace, "Space");
    assert_ne!(solve(&workspace).ticket().position(), before);
}

#[test]
fn a_look_back_from_the_short_way_leads_back_to_it() {
    let (mut workspace, mut real) = turned_over();
    workspace.apply(Intent::Short);
    plan(&mut workspace);
    workspace.apply(Intent::Follow);
    done(&mut workspace, &mut real);
    let next = unit(&workspace);
    for way in ["Left Right", "Left Escape", "h Escape", "h Enter", "Escape Enter Enter"] {
        press(&mut workspace, way);
        plan(&mut workspace);
        assert!(solve(&workspace).is_short(), "{way}");
        assert_eq!(unit(&workspace), next, "{way}");
    }
    press(&mut workspace, "Escape");
    assert!(says(&workspace, "Short way, 1 turn done"));
}

/// Back at the beginning, with three to five stages done before.
#[test]
fn stages_that_come_round_again_are_checked_again() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    let stage = |workspace: &Workspace| solve(workspace).coaching().step().map(|step| step.stage);
    until(&mut workspace, &mut real, |workspace| stage(workspace) == Some(Goal::YellowEdges));
    press(&mut workspace, "h");
    workspace.apply(Intent::Moved);
    workspace.paste("R U F' D2 L B");
    press(&mut workspace, "Enter Enter");
    plan(&mut workspace);
    real.apply_all(&parse_sequence("R U F' D2 L B").unwrap());
    assert_eq!(stage(&workspace), Some(Goal::WhiteCross));
    let session = workspace.current().unwrap();
    assert!(lesson::card(session).starts_with("White cross, "), "{}", lesson::card(session));
    let mut checked = Vec::new();
    while !real.is_solved() {
        let before = stage(&workspace);
        real.apply_all(&unit(&workspace));
        let ticket = solve(&workspace).ticket();
        workspace.apply(Intent::Done(ticket));
        plan(&mut workspace);
        let next = stage(&workspace);
        if let View::Finished(stage) = solve(&workspace).view {
            assert_ne!(before, next);
            checked.push(stage);
            press(&mut workspace, "Space");
        } else if next.is_some() {
            assert_eq!(before, next, "nobody was asked to check");
        }
    }
    assert!(checked.starts_with(&[Goal::WhiteCross]), "{checked:?}");
    assert!(checked.is_sorted_by_key(|stage| stage.number()), "{checked:?}");
}

/// The list has to say the same as the page, also right after a restart.
#[test]
fn the_list_knows_the_stage_without_a_plan() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    let (mut same, mut all) = (0, 0);
    while !real.is_solved() {
        let session = workspace.current().unwrap();
        let mut restored = Session::restore(session.record.clone());
        let shown = lesson::card(session);
        restored.solving_mut().unwrap().compare();
        // The last turn of a step can come after its stage looks finished.
        let stage = solve(&workspace).coaching().step().unwrap().stage;
        let looks = cube::method::current_stage(&real).unwrap();
        if looks.number() <= stage.number() {
            assert_eq!(lesson::card(&restored), shown, "before {:?}", unit(&workspace));
            same += 1;
        }
        all += 1;
        done(&mut workspace, &mut real);
    }
    assert!(10 * same > 9 * all, "{same} of {all}");
}

fn twisting() -> (Workspace, Cube) {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    until(&mut workspace, &mut real, |workspace| {
        let coaching = solve(workspace).coaching();
        coaching.protection().is_some() && coaching.ticket().cursor().offset == 2
    });
    (workspace, real)
}

#[test]
fn a_new_grip_among_the_twists_is_refused_in_words() {
    let (mut workspace, _) = twisting();
    let next = unit(&workspace);
    press(&mut workspace, "h");
    workspace.apply(Intent::Moved);
    workspace.paste("y");
    press(&mut workspace, "Enter");
    assert!(says(&workspace, "Hold it as before"), "{}", words(&Page::new(&workspace)));
    press(&mut workspace, "Escape");
    workspace.apply(Intent::Same);
    plan(&mut workspace);
    assert_eq!(unit(&workspace), next);
}

/// The editor asks for the one grip in which the twists can go on.
#[test]
fn entering_the_cube_again_among_the_twists_leads_on() {
    let (mut workspace, real) = twisting();
    let next = unit(&workspace);
    press(&mut workspace, "h");
    workspace.apply(Intent::Moved);
    workspace.paste("R y");
    press(&mut workspace, "Enter");
    workspace.apply(Intent::Rescan);
    assert_eq!(workspace.current().unwrap().draft.hold(), real.orientation());
    copy(&mut workspace, &letters(&real, &Scheme::default()));
    press(&mut workspace, "Enter Enter");
    plan(&mut workspace);
    assert_eq!(unit(&workspace), next);
}

/// Turning the whole cube is not a turn, here as little as in the total.
#[test]
fn a_new_grip_does_not_count_as_a_turn() {
    let mut workspace = started(MIXED);
    let mut real = Cube::from_sequence(&parse_sequence(MIXED).unwrap());
    workspace.apply(Intent::Study);
    let all = cube::move_count(&solve(&workspace).coaching().remaining());
    assert!(says(&workspace, &format!("0 of {all} turns shown")));
    workspace.apply(Intent::Now);
    let mut grips = 0;
    while !real.is_solved() {
        let step = solve(&workspace).coaching().step().unwrap().clone();
        let offset = solve(&workspace).coaching().ticket().cursor().offset;
        let (turn, count) = (step.turns[offset], cube::move_count(&step.turns));
        let at = cube::move_count(&step.turns[..offset]) + 1;
        assert_eq!(
            says(&workspace, &format!("turn {at} of {count}")),
            count > 1 && !turn.is_whole_cube(),
            "{turn} in {:?}",
            step.turns
        );
        grips += usize::from(count > 1 && turn.is_whole_cube());
        done(&mut workspace, &mut real);
    }
    assert!(grips > 0);
}

#[test]
fn a_search_without_a_result_says_so() {
    let (mut workspace, _) = turned_over();
    workspace.apply(Intent::Short);
    let id = workspace.newest().unwrap();
    let session = workspace.session_mut(id).unwrap();
    session.solving_mut().unwrap().found_short(None);
    assert_eq!(title(&workspace), "No short way found");
    press(&mut workspace, "Enter");
    assert!(matches!(solve(&workspace).view, View::Now));
}

#[test]
fn tab_follows_the_unfolded_cube() {
    let (mut workspace, _) = turned_over();
    press(&mut workspace, "h");
    let page = Page::new(&workspace);
    let sides: Vec<_> = page
        .all_controls()
        .iter()
        .filter(|control| matches!(control.action, Action::MyCube(Intent::Side(_))))
        .map(|control| control.label.clone())
        .collect();
    assert_eq!(sides, ["Top", "Left", "Front", "Right", "Back", "Bottom"]);
}

#[test]
fn introductions_use_the_learners_colours_too() {
    let labels = ["blue", "pink", "gold", "violet", "black", "silver"].map(String::from);
    let scheme = Scheme::new(labels).unwrap();
    let setup = Setup { scheme: scheme.clone(), ..default() };
    let mut workspace = Workspace::default();
    workspace.open(&setup, Draft::from_scramble(scheme, setup.grip(), MIXED).unwrap());
    press(&mut workspace, "Enter");
    plan(&mut workspace);
    for chapter in ChapterId::ALL {
        workspace.apply(Intent::Introduce(chapter));
        let text = words(&Page::new(&workspace)).to_lowercase();
        for usual in ["white", "yellow", "red", "orange", "green"] {
            let known = text.split(|c: char| !c.is_alphabetic()).any(|word| word == usual);
            assert!(!known, "{usual} in\n{text}");
        }
        press(&mut workspace, "Escape");
    }
}

/// The page says "held the same way", so the heading has to say which way.
#[test]
fn whoever_types_the_turns_can_see_how_to_hold_the_cube() {
    let (mut workspace, _) = turned_over();
    press(&mut workspace, "h");
    let heading = workspace.heading();
    assert!(heading.1.starts_with("Yellow on top"), "{heading:?}");
    workspace.apply(Intent::Moved);
    assert!(says(&workspace, "held the same way"));
    assert_eq!(workspace.heading(), heading);
}
