//! What the panel says while a real cube is being solved. Where [Solve] is
//! decides the page, and every page has one thing to do next.

use super::page::{Block, Maker, Move, Turned, capitalised, cells};
use super::solve::{Mode, Reveal, Short, Solve, Study, View};
use super::wording::{self, translated};
use super::{Intent, Question, Session};
use crate::ui::Style;
use acquisition::Scheme;
use cube::method::{self, Stage, Step, yellow_up};
use cube::{Cube, Turn, format_sequence, inverse_sequence, move_count, parse_sequence};
use gameplay::ChapterId;
use gameplay::lessons::{self, Block as Content, StepId};
use gameplay::physical::Phase;

/// Which of its pages a solve is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Compare,
    Plan,
    Unit,
    Hint,
    Goal,
    Help,
    Finished,
    Past(usize),
    Study,
    Search,
    Short,
    Full,
    Solved,
}

pub fn sheet(session: &Session, solve: &Solve) -> Sheet {
    match (&solve.view, solve.phase()) {
        (View::Past(past), _) => Sheet::Past(past.entry),
        (View::Finished(_), _) => Sheet::Finished,
        (View::Study(_), _) => Sheet::Study,
        (View::Short(Short::Searching), _) => Sheet::Search,
        (View::Short(Short::Found(_) | Short::Nothing), _) => Sheet::Short,
        (_, Phase::Complete) => Sheet::Solved,
        // Before the learner makes a turn that has no room.
        (_, Phase::Waiting) if session.is_full() => Sheet::Full,
        (_, Phase::Comparing) if session.is_full() && solve.is_changed() => Sheet::Full,
        (_, Phase::Waiting | Phase::Instructing) => match solve.reveal {
            Reveal::Cue if solve.is_hinting() => Sheet::Hint,
            Reveal::Goal if solve.is_hinting() => Sheet::Goal,
            _ => Sheet::Unit,
        },
        (_, Phase::Planning) => Sheet::Plan,
        (_, Phase::Recovering) => Sheet::Help,
        (_, Phase::Comparing | Phase::Paused | Phase::Closed) => Sheet::Compare,
    }
}

pub fn pages(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    match sheet(session, solve) {
        Sheet::Compare => compare(make, session, solve),
        Sheet::Plan => wait(make, "Working out the next steps."),
        Sheet::Unit => unit(make, session, solve),
        Sheet::Hint => hint(make, session, solve),
        Sheet::Goal => goal(make, session, solve),
        Sheet::Help => help(make, session, solve),
        Sheet::Past(_) => past(make, session, solve),
        Sheet::Finished => match solve.view {
            View::Finished(stage) => finished(make, session, solve, stage),
            _ => Vec::new(),
        },
        Sheet::Study => match &solve.view {
            View::Study(study) => watch(make, session, study),
            _ => Vec::new(),
        },
        Sheet::Search => wait(make, "Looking for a short way."),
        Sheet::Short => match &solve.view {
            View::Short(Short::Found(turns)) => short(make, solve, turns),
            View::Short(Short::Nothing) => no_short(make),
            _ => Vec::new(),
        },
        Sheet::Full => full(make, session),
        Sheet::Solved => solved(make, session, solve),
    }
}

/// "White cross, 12 turns done", for the list of cubes.
pub fn progress(session: &Session, solve: &Solve) -> String {
    let turns = solve.coaching().face_turns();
    if solve.phase() == Phase::Complete {
        return if turns == 0 { "Solved".into() } else { format!("Solved in {}", count(turns)) };
    }
    if turns == 0 {
        return "Ready to solve".into();
    }
    if solve.coaching().is_rerouted() {
        return format!("Short way, {} done", count(turns));
    }
    let stage = translated(under_way(session, solve).title(), session.record.scheme());
    format!("{stage}, {} done", count(turns))
}

/// The stage that comes next, also before there is a plan.
fn under_way(session: &Session, solve: &Solve) -> Stage {
    if let Some(step) = solve.coaching().step() {
        return step.stage;
    }
    // In the middle of a step the cube can look less finished than it is.
    let last = session.record.journal().and_then(|journal| journal.entries().last()?.stage);
    let looks = solve.coaching().confirmed().and_then(method::current_stage);
    let stages = [last, looks].into_iter().flatten();
    stages.max_by_key(|stage| stage.number()).unwrap_or(Stage::TwistCorners)
}

pub fn count(turns: usize) -> String {
    if turns == 1 { "1 turn".to_owned() } else { format!("{turns} turns") }
}

fn wait(make: &Maker, text: &str) -> Vec<Block> {
    vec![
        Block::Title("One moment".into()),
        Block::Text(text.into()),
        Block::Row(vec![make.button("Stop", Intent::Cancel, Style::Normal)]),
    ]
}

/// All six sides of the cube on display.
fn net(make: &Maker, session: &Session, solve: &Solve) -> Block {
    let colours = solve.position().facelets().map(Some);
    let cells = cells(session.record.scheme(), &colours, &[]);
    Block::Net(make.sides(cells, session.seen))
}

/// The ways to say how a cube differs from the one on display.
fn differences(make: &Maker) -> Block {
    Block::Row(vec![
        make.button("I made other turns", Intent::Moved, Style::Normal),
        make.button("Enter it again", Intent::Rescan, Style::Normal),
    ])
}

fn compare(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let changed = solve.is_changed();
    let grip = wording::grip(solve.position(), session.record.scheme());
    let (back, title) = if changed {
        ("Back", "Is this your cube now?")
    } else {
        ("All cubes", "Is this still your cube?")
    };
    vec![
        make.back(back),
        Block::Title(title.into()),
        Block::Text(format!("Hold yours with {grip} and compare all six sides.")),
        net(make, session, solve),
        Block::Row(vec![make.button("Yes, they match", Intent::Same, Style::Primary)]),
        differences(make),
        Block::Row(vec![make.button("Back to my grip", Intent::Look, Style::Normal)]),
    ]
}

fn help(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let grip = wording::grip(solve.position(), session.record.scheme());
    let (back, title, text) = if solve.lost {
        (
            "All cubes",
            "There is no way on from here",
            "RubicCube found no turns for this cube, which should not happen. Compare every \
             sticker, or enter your cube again."
                .to_owned(),
        )
    } else {
        (
            "Back to the turns",
            "Compare your cube",
            format!(
                "This is your cube after the last turns you marked as done. Hold it with {grip}."
            ),
        )
    };
    vec![
        make.back(back),
        Block::Title(title.into()),
        Block::Text(text),
        net(make, session, solve),
        Block::Row(vec![make.button("Mine looks like this", Intent::Same, Style::Primary)]),
        differences(make),
        Block::Row(vec![make.button("Back to my grip", Intent::Look, Style::Normal)]),
    ]
}

/// Where this is in the whole solve.
fn place(session: &Session, solve: &Solve) -> Block {
    let coaching = solve.coaching();
    let Some(step) = coaching.step() else {
        let left = move_count(&coaching.remaining());
        return Block::Note(format!("Short way · {} to go", count(left)));
    };
    let mut line = stage(step, session.record.scheme());
    // A new grip is not a turn.
    let (before, rest) = step.turns.split_at(coaching.ticket().cursor().offset);
    let all = move_count(&step.turns);
    if all > 1 && solve.mode == Mode::Teach && !rest[0].is_whole_cube() {
        line += &format!(" · turn {} of {all}", move_count(before) + 1);
    }
    Block::Note(line)
}

fn stage(step: &Step, scheme: &Scheme) -> String {
    let title = translated(step.stage.title(), scheme);
    format!("{title} · stage {} of 7", step.stage.number())
}

fn unit(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let Some(unit) = solve.coaching().instruction() else { return Vec::new() };
    let (turns, scheme) = (unit.turns(), session.record.scheme());
    let mut blocks = vec![make.back("Pause"), place(session, solve)];
    let step = solve.coaching().step();
    let why = step.map(|step| Block::Text(translated(&step.text, scheme)));
    match turns {
        [turn] => {
            blocks.push(Block::Title(wording::title(*turn)));
            if turn.is_whole_cube() {
                blocks.push(Block::Text(wording::regrip(*turn, solve.position(), scheme)));
                // Only the rest of the step has a reason worth reading. The
                // reason for a new grip on its own says the same once more.
                if step.is_some_and(|step| step.turns.len() > 1) {
                    blocks.extend(why);
                }
            } else {
                blocks.extend(why);
                blocks.push(Block::Card(vec![Block::Moves(vec![Move {
                    notation: turn.to_string(),
                    side: straight_on(*turn, solve.position(), scheme),
                    text: [wording::centre(*turn, solve.position(), scheme), wording::cue(*turn)]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" "),
                }])]));
            }
        }
        _ => {
            blocks.push(Block::Title(format!("Do these {}", count(turns.len()))));
            blocks.extend(why);
            blocks.push(Block::Card(moves(turns)));
        }
    }
    blocks.push(Block::Row(vec![make.button(
        "Done",
        Intent::Done(solve.ticket()),
        Style::Primary,
    )]));
    blocks.push(Block::Row(vec![
        make.button("Show again", Intent::Replay, Style::Normal),
        make.button("It looks different", Intent::Stuck, Style::Normal),
    ]));
    blocks.extend(choices(make, session, solve));
    blocks
}

fn straight_on(turn: Turn, cube: &Cube, scheme: &Scheme) -> Option<Turned> {
    let (side, clockwise) = wording::side(turn)?;
    let all = cells(scheme, &cube.facelets().map(Some), &[]);
    let start = 9 * side.index();
    Some(Turned { cells: std::array::from_fn(|i| all[start + i]), clockwise })
}

/// A sequence line by line. Rounds are said once.
fn moves(turns: &[Turn]) -> Vec<Block> {
    let round = (1..=turns.len())
        .find(|&n| {
            turns.len().is_multiple_of(n) && turns.chunks(n).all(|chunk| chunk == &turns[..n])
        })
        .unwrap_or(turns.len());
    let rounds = turns.len() / round;
    let line =
        |turn: &Turn| Move { notation: turn.to_string(), text: wording::line(*turn), side: None };
    let mut blocks = vec![Block::Moves(turns[..round].iter().map(line).collect())];
    if rounds > 1 {
        blocks.push(Block::Name(format!("{rounds} times in a row")));
    }
    blocks
}

/// More or less help, and other ways to the solved cube.
fn choices(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let past = session.record.journal().is_some_and(|journal| !journal.entries().is_empty());
    if solve.is_short() {
        return vec![Block::Row(vec![
            make.button("Back to the lesson", Intent::Mode(solve.mode), Style::Normal),
            make.button_if("Look back", Intent::Earlier, Style::Normal, past),
        ])];
    }
    let mode = |label, mode| {
        let style = if solve.mode == mode { Style::Selected } else { Style::Normal };
        make.button(label, Intent::Mode(mode), style)
    };
    let about = solve.coaching().step().map(|step| {
        let chapter = Intent::Introduce(ChapterId::for_stage(step.stage));
        Block::Row(vec![make.button("About this stage", chapter, Style::Normal)])
    });
    let mut blocks = vec![
        Block::Heading("Help".into()),
        Block::Row(vec![
            mode("Teach me", Mode::Teach),
            mode("Guide me", Mode::Guide),
            mode("Hint", Mode::Hint),
        ]),
        Block::Note(
            match solve.mode {
                Mode::Teach => "One turn at a time, and why.",
                Mode::Guide => "All turns of a step at once.",
                Mode::Hint => "What to do next. You find the turns.",
            }
            .into(),
        ),
        Block::Row(vec![
            make.button("Watch the rest", Intent::Study, Style::Normal),
            make.button("Short way", Intent::Short, Style::Normal),
            make.button_if("Look back", Intent::Earlier, Style::Normal, past),
        ]),
    ];
    blocks.extend(about);
    let again = match solve.reveal {
        Reveal::Cue | Reveal::Goal if solve.is_hinting() => "",
        _ => "R to see it again, ",
    };
    blocks.push(Block::Note(format!(
        "Keys: Space when it is done, {again}H if it looks different, arrows to look back."
    )));
    blocks
}

fn hint(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let Some(step) = solve.coaching().step() else { return Vec::new() };
    let mut blocks = vec![
        make.back("Pause"),
        place(session, solve),
        Block::Title("Find the turns".into()),
        Block::Text(translated(&step.text, session.record.scheme())),
        Block::Row(vec![make.button("I did it", Intent::Reveal(Reveal::Goal), Style::Primary)]),
        Block::Row(vec![
            make.button("Show the turns", Intent::Reveal(Reveal::Turns), Style::Normal),
            make.button("It looks different", Intent::Stuck, Style::Normal),
        ]),
    ];
    blocks.extend(choices(make, session, solve));
    blocks
}

fn goal(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let mut blocks = vec![
        make.back("Pause"),
        place(session, solve),
        Block::Title("Does it look like this?".into()),
        Block::Text("The picture shows your cube after this step. Compare every side.".into()),
        Block::Row(vec![make.button(
            "Yes, the same",
            Intent::Done(solve.ticket()),
            Style::Primary,
        )]),
        Block::Row(vec![
            make.button("Show the turns", Intent::Reveal(Reveal::Turns), Style::Normal),
            make.button("It looks different", Intent::Stuck, Style::Normal),
        ]),
    ];
    blocks.extend(choices(make, session, solve));
    blocks
}

/// A look at the real cube, and what comes next.
fn finished(make: &Maker, session: &Session, solve: &Solve, stage: Stage) -> Vec<Block> {
    let scheme = session.record.scheme();
    let mut blocks = vec![
        make.back("Pause"),
        Block::Note(format!(
            "{} · stage {} of 7",
            translated(stage.title(), scheme),
            stage.number()
        )),
        Block::Title(format!("Stage {} is done", stage.number())),
        Block::Text(translated(lessons::finished(stage), scheme)),
        Block::Row(vec![make.button("Go on", Intent::Now, Style::Primary)]),
        Block::Row(vec![make.button("It looks different", Intent::Stuck, Style::Normal)]),
    ];
    if let Some(step) = solve.coaching().step() {
        blocks.push(Block::Heading("What comes next".into()));
        blocks.push(Block::Name(translated(step.stage.title(), scheme)));
        if step.stage == Stage::TwistCorners {
            blocks.push(Block::Text(
                "The lower layers fall apart while you do this, and that is how it should be. \
                 They come back with the last corner. Keep holding the cube the same way, and \
                 always finish what the page says."
                    .into(),
            ));
        }
        let about = Intent::Introduce(ChapterId::for_stage(step.stage));
        blocks.push(Block::Row(vec![make.button("How it works", about, Style::Normal)]));
    }
    blocks
}

fn lower(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |c| c.to_lowercase().chain(letters).collect())
}

// --- Introductions -------------------------------------------------------------

/// The demonstrations of a chapter and their turns.
pub fn demos(chapter: ChapterId) -> impl Iterator<Item = (StepId, &'static str)> {
    chapter.hands_on().iter().filter_map(|block| match block {
        Content::Demo { id, sequence, .. } => Some((*id, *sequence)),
        _ => None,
    })
}

/// The cube that these turns solve, yellow side up as in the lesson, and the
/// turns themselves.
pub fn demonstration(chapter: ChapterId, id: StepId) -> Option<(Cube, Vec<Turn>)> {
    let (_, sequence) = demos(chapter).find(|(known, _)| *known == id)?;
    let turns = parse_sequence(sequence).expect("the catalogue is tested");
    let mut start = Cube::solved();
    if chapter.stage().is_some() {
        start = yellow_up(&start);
    }
    start.apply_all(&inverse_sequence(&turns));
    Some((start, turns))
}

pub fn course(make: &Maker) -> Vec<Block> {
    let line = |chapter: ChapterId| {
        let name = format!("{}. {}", chapter.index() + 1, chapter.title());
        Block::Row(vec![make.button(&name, Intent::Introduce(chapter), Style::Normal)])
    };
    let mut blocks = vec![
        make.back("All cubes"),
        Block::Title("Introductions".into()),
        Block::Text("Read them in any order, or leave them out. A solve explains itself.".into()),
        Block::Heading("Before you start".into()),
    ];
    let (stages, before): (Vec<_>, Vec<_>) =
        ChapterId::ALL.into_iter().partition(|chapter| chapter.stage().is_some());
    blocks.extend(before.into_iter().map(line));
    blocks.push(Block::Heading("The seven stages of a solve".into()));
    blocks.extend(stages.into_iter().map(line));
    blocks
}

pub fn introduction(
    make: &Maker,
    chapter: ChapterId,
    shown: StepId,
    session: Option<&Session>,
) -> Vec<Block> {
    let usual = Scheme::default();
    let scheme = session.map_or(&usual, |session| session.record.scheme());
    let back = if session.is_some() { "Back to your cube" } else { "Introductions" };
    let mut blocks = vec![
        make.back(back),
        Block::Note(format!("{} of {}", chapter.index() + 1, ChapterId::COUNT)),
        Block::Title(translated(chapter.title(), scheme)),
    ];
    for block in chapter.hands_on() {
        match block {
            Content::Text(text) => blocks.push(Block::Text(translated(text, scheme))),
            Content::Heading(text) => blocks.push(Block::Heading(translated(text, scheme))),
            Content::Demo { id, name, sequence, text } => {
                let turns = parse_sequence(sequence).expect("the catalogue is tested");
                let label = if *id == shown { "Show again" } else { "Show it" };
                let mut card = vec![Block::Name(translated(name, scheme))];
                card.extend(moves(&turns));
                card.push(Block::Text(translated(text, scheme)));
                card.push(Block::Row(vec![make.button(label, Intent::Demo(*id), Style::Raised)]));
                blocks.push(Block::Card(card));
            }
            // Those belong to the cube in Play.
            Content::Practice(_)
            | Content::PieceButtons
            | Content::TurnButtons
            | Content::Keys(_) => {}
        }
    }
    let next = ChapterId::at(chapter.index() + 1);
    blocks.push(Block::Row(vec![match (session, next) {
        (Some(_), _) => make.button("Back to your cube", Intent::Now, Style::Primary),
        (None, Some(next)) => {
            let label = format!("Next: {}", lower(next.title()));
            make.button(&label, Intent::Introduce(next), Style::Primary)
        }
        (None, None) => {
            make.button_if("Enter a cube", Intent::New, Style::Primary, make.has_room())
        }
    }]));
    blocks
}

fn past(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let View::Past(past) = &solve.view else { return Vec::new() };
    let all = session.record.journal().map_or(0, |journal| journal.entries().len());
    let mut blocks = vec![
        make.back("Back"),
        Block::Note(format!("{} of {all} behind you", past.entry + 1)),
        Block::Title("You did this".into()),
    ];
    // Above the text, which is longer for some turns than for others.
    blocks.push(Block::Row(vec![
        make.button_if("Earlier", Intent::Earlier, Style::Normal, past.entry > 0),
        make.button_if("Later", Intent::Later, Style::Normal, past.entry + 1 < all),
        make.button_if("Show again", Intent::Replay, Style::Normal, !past.turns.is_empty()),
    ]));
    blocks.push(Block::Row(vec![make.button("Back to now", Intent::Now, Style::Primary)]));
    blocks.push(match past.turns[..] {
        [] => Block::Text("Here you said how your cube really looked.".into()),
        [turn] if turn.is_whole_cube() => {
            Block::Text(wording::regrip(turn, &past.before, session.record.scheme()))
        }
        _ => Block::Card(moves(&past.turns)),
    });
    blocks
}

fn watch(make: &Maker, session: &Session, study: &Study) -> Vec<Block> {
    let scheme = session.record.scheme();
    let (at, all) = (study.at, study.len());
    let turns = study.turns();
    let mut blocks = vec![make.back("Back")];
    blocks.push(Block::Title("The rest of the solve".into()));
    blocks.push(Block::Text("Only the picture moves. Your cube waits as it is.".into()));
    let shown = move_count(&turns[..at]);
    blocks.push(Block::Note(format!("{shown} of {} shown", count(move_count(&turns)))));
    let play = match study.is_playing() {
        true => "Stop",
        false if at == all => "From the start",
        false => "Play",
    };
    blocks.push(Block::Row(vec![
        make.button_if("One back", Intent::Step { forward: false }, Style::Normal, at > 0),
        make.button(play, Intent::Play, Style::Normal),
        make.button_if("One on", Intent::Step { forward: true }, Style::Normal, at < all),
    ]));
    blocks.push(Block::Row(vec![make.button("Back to my cube", Intent::Now, Style::Primary)]));
    // Below the buttons. Its length changes while somebody reaches for them.
    if let Some(step) = study.step() {
        blocks.push(Block::Card(vec![
            Block::Note(stage(step, scheme)),
            Block::Text(translated(&step.text, scheme)),
            Block::Name(format_sequence(&step.turns)),
        ]));
    }
    blocks
}

fn short(make: &Maker, solve: &Solve, turns: &[Turn]) -> Vec<Block> {
    let lesson = move_count(&solve.coaching().remaining());
    vec![
        make.back("Back"),
        Block::Title("A short way".into()),
        Block::Text(format!(
            "It solves your cube in {}. The lesson takes {lesson}, but it says why. There may be \
             an even shorter way.",
            count(turns.len()),
        )),
        Block::Card(vec![Block::Name(format_sequence(turns))]),
        Block::Row(vec![
            make.button("Follow it", Intent::Follow, Style::Primary),
            make.button("Keep learning", Intent::Now, Style::Normal),
        ]),
        Block::Note("You can go back to the lesson at any time.".into()),
    ]
}

fn no_short(make: &Maker) -> Vec<Block> {
    vec![
        make.back("Back"),
        Block::Title("No short way found".into()),
        Block::Text("RubicCube stopped looking after a while. The lesson leads on.".into()),
        Block::Row(vec![make.button("Keep learning", Intent::Now, Style::Primary)]),
    ]
}

fn full(make: &Maker, session: &Session) -> Vec<Block> {
    let used = session.record.operations().used;
    vec![
        make.back("All cubes"),
        Block::Title("There is no room for more turns".into()),
        Block::Text(format!(
            "RubicCube remembers {used} steps of this cube. Forget them to go on. Your cube stays \
             as it is."
        )),
        Block::Row(vec![make.button(
            "Forget them",
            Intent::Ask(Question::Forget(session.id())),
            Style::Primary,
        )]),
    ]
}

fn solved(make: &Maker, session: &Session, solve: &Solve) -> Vec<Block> {
    let turns = solve.coaching().face_turns();
    let (title, text) = if turns == 0 {
        ("It is solved already", "Mix it up and enter it again.".to_owned())
    } else {
        ("Solved", format!("You solved {} in {}.", make.name(session), count(turns)))
    };
    let next =
        session.record.profile().filter(|&id| make.knows(id)).map_or(Intent::New, Intent::Start);
    vec![
        make.back("All cubes"),
        Block::Title(title.into()),
        Block::Text(text),
        net(make, session, solve),
        Block::Row(vec![
            make.button_if("Enter it mixed up", next, Style::Primary, make.has_room()),
            make.button_if("Look back", Intent::Earlier, Style::Normal, turns > 0),
        ]),
    ]
}

/// What pausing looks like in the list of cubes.
pub fn card(session: &Session) -> String {
    match &session.solve {
        Some(solve) if session.solving().is_some() => progress(session, solve),
        Some(_) => format!("Entering it again, {} of 48 stickers", session.entered()),
        None => capitalised(&format!("{} of 48 stickers", session.entered())),
    }
}
