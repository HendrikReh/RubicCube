//! One real cube being solved: what has been agreed, and what is on display.
//!
//! [Coaching] has the position and decides what an answer means for it. Here
//! are the ways to look at that: more or less help, what was done before and
//! what is still to come. None of them says anything about the cube.

use bevy::math::Vec2;
use cube::method::{Stage, Step};
use cube::{Cube, Face, Turn, Vec3i};
use gameplay::physical::{
    Checkpoint, Command, Event, Journal, Operation, Phase, Request, Response, Return,
    Session as Coaching, Ticket, Unit,
};

/// How much is explained, from most to least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// One turn at a time.
    #[default]
    Teach,
    /// All turns of a step at once.
    Guide,
    /// Only what to do. The turns come on request.
    Hint,
}

/// How much of a hint has been asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reveal {
    #[default]
    Cue,
    /// The cube as it should look afterwards.
    Goal,
    Turns,
}

/// What is on display while the cube waits.
#[derive(Default)]
pub enum View {
    /// The next thing to do.
    #[default]
    Now,
    Past(Past),
    Study(Study),
    Short(Short),
    /// This stage has just been finished, and the learner can see that.
    Finished(Stage),
}

/// Something that was confirmed before.
pub struct Past {
    /// Its place in the history.
    pub entry: usize,
    pub before: Cube,
    /// Nothing for a cube that was entered again.
    pub turns: Vec<Turn>,
}

/// All that is left of the lesson, to watch.
pub struct Study {
    pub start: Cube,
    pub steps: Vec<Step>,
    /// How many turns are done, and where to stop.
    pub at: usize,
    pub until: usize,
}

pub enum Short {
    Searching,
    Found(Vec<Turn>),
    /// The search has given up.
    Nothing,
}

impl Study {
    pub fn turns(&self) -> Vec<Turn> {
        self.steps.iter().flat_map(|step| step.turns.iter().copied()).collect()
    }
    pub fn len(&self) -> usize {
        self.steps.iter().map(|step| step.turns.len()).sum()
    }
    pub fn is_playing(&self) -> bool {
        self.at < self.until
    }
    /// The step on display. At the end, that is still the last one.
    pub fn step(&self) -> Option<&Step> {
        let mut end = 0;
        self.steps
            .iter()
            .find(|step| {
                end += step.turns.len();
                self.at < end
            })
            .or(self.steps.last())
    }
}

pub struct Solve {
    coaching: Coaching,
    pub mode: Mode,
    pub reveal: Reveal,
    pub view: View,
    /// Counts films, so that the same one can be shown again.
    pub runs: u32,
    /// The planner found no way from here.
    pub lost: bool,
}

impl Solve {
    /// The learner has just compared this cube with theirs.
    pub fn begin(cube: Cube) -> (Self, Box<Checkpoint>) {
        let mut solve = Self::with(Coaching::new(cube));
        let agreed = solve.agree().expect("a new cube is a change");
        (solve, agreed)
    }

    /// From an earlier day. A solved cube needs no second look.
    pub fn resume(journal: &Journal) -> Self {
        let mut solve = Self::with(Coaching::resume(journal));
        if journal.is_complete() {
            solve.agree();
        }
        solve
    }

    fn with(coaching: Coaching) -> Self {
        Self {
            coaching,
            mode: Mode::default(),
            reveal: Reveal::default(),
            view: View::default(),
            runs: 0,
            lost: false,
        }
    }

    pub fn phase(&self) -> Phase {
        self.coaching.phase()
    }
    pub fn ticket(&self) -> Ticket {
        self.coaching.ticket()
    }
    pub fn request(&self) -> Option<Request> {
        self.coaching.request()
    }
    pub fn coaching(&self) -> &Coaching {
        &self.coaching
    }

    /// The cube to compare with the real one, or as it was agreed on.
    pub fn position(&self) -> &Cube {
        self.coaching
            .comparison()
            .or(self.coaching.confirmed())
            .expect("a solve begins with an agreement")
    }

    /// The learner has said that the real cube looks different by now.
    pub fn is_changed(&self) -> bool {
        self.coaching.confirmed().map(Cube::facelets) != Some(self.position().facelets())
    }

    /// The learner is asked how the real cube looks.
    pub fn is_asking(&self) -> bool {
        matches!(self.phase(), Phase::Comparing | Phase::Recovering)
    }

    /// Turn by turn, without a lesson.
    pub fn is_short(&self) -> bool {
        matches!(self.phase(), Phase::Instructing | Phase::Waiting)
            && self.coaching.step().is_none()
    }

    fn send(&mut self, command: Command) -> Option<Event> {
        self.coaching.dispatch(self.ticket(), command).ok()
    }

    /// There is always one thing to do on display.
    fn show(&mut self) {
        if self.phase() == Phase::Instructing {
            let unit = match self.mode {
                _ if self.is_short() => Unit::Turn,
                Mode::Teach => Unit::Turn,
                Mode::Guide | Mode::Hint => Unit::Group,
            };
            self.send(Command::Show(unit));
            self.runs += 1;
        }
    }

    /// The cube on display is the real one. Returns what that changes.
    pub fn agree(&mut self) -> Option<Box<Checkpoint>> {
        let event = self.send(Command::Accept)?;
        self.lost = false;
        self.show();
        match event {
            Event::Agreed(checkpoint) => Some(checkpoint),
            _ => None,
        }
    }

    pub fn deliver(&mut self, response: Response) -> bool {
        let Ok(event) = self.coaching.deliver(response) else { return false };
        self.lost = matches!(event, Event::PlanFailed(_));
        self.show();
        true
    }

    /// The learner has done what was on display when the ticket was issued.
    pub fn done(&mut self, ticket: Ticket) -> Option<Box<Checkpoint>> {
        if !matches!(self.view, View::Now) {
            return None;
        }
        let stage = |solve: &Self| solve.coaching.step().map(|step| step.stage);
        let before = stage(self);
        let Event::Committed(done) = self.coaching.dispatch(ticket, Command::Confirm).ok()? else {
            return None;
        };
        self.reveal = Reveal::default();
        self.show();
        // Also when a stage comes round again after a correction. Some have
        // nothing to do, so it is the one before the next that is finished.
        if let (Some(before), Some(next)) = (before, stage(self))
            && before.number() < next.number()
        {
            self.view = View::Finished(Stage::ALL[next.number() - 2]);
        }
        Some(done)
    }

    pub fn set_mode(&mut self, mode: Mode) -> bool {
        let known = mode == self.mode && matches!(self.view, View::Now) && !self.is_short();
        if known || self.phase() != Phase::Waiting {
            return false;
        }
        self.view = View::Now;
        self.reveal = Reveal::default();
        self.mode = mode;
        if self.is_short() {
            self.send(Command::Teach);
        } else {
            let unit = if mode == Mode::Teach { Unit::Turn } else { Unit::Group };
            self.send(Command::Show(unit));
            self.runs += 1;
        }
        self.show();
        true
    }

    /// Something is not as it should be.
    pub fn help(&mut self) -> bool {
        if !matches!(self.view, View::Now | View::Finished(_)) {
            return false;
        }
        self.view = View::Now;
        self.send(Command::Help).is_some()
    }

    /// Stop here. The next thing is to compare again.
    pub fn pause(&mut self) -> bool {
        self.view = View::Now;
        self.send(Command::Pause).is_some()
    }

    /// Back to a comparison with the last cube that was agreed on.
    pub fn compare(&mut self) -> bool {
        self.view = View::Now;
        match self.phase() {
            Phase::Comparing => return false,
            Phase::Paused => {}
            _ => _ = self.send(Command::Pause),
        }
        self.send(Command::Resume).is_some()
    }

    /// The learner says how the real cube differs. That shows the result for
    /// another comparison, except for a cube entered side by side with it.
    pub fn differs(&mut self, how: Return) -> bool {
        self.compare();
        let Ok(command) = self.coaching.returning(how) else { return false };
        self.send(command).is_some()
    }

    /// Forget what was said about the cube since the last agreement.
    pub fn take_back(&mut self) -> bool {
        let agreed = self.coaching.confirmed().expect("a solve begins with an agreement").clone();
        self.is_changed() && self.differs(Return::Rescanned(Box::new(agreed)))
    }

    // --- Looking around ------------------------------------------------------

    /// Can only be left by going back to now.
    fn is_free(&self) -> bool {
        self.phase() == Phase::Waiting
    }

    pub fn look_back(&mut self, journal: &Journal, entry: usize) -> bool {
        let known = matches!(self.view, View::Now | View::Past(_))
            && matches!(self.phase(), Phase::Waiting | Phase::Complete);
        let Some(chosen) = journal.entries().get(entry).filter(|_| known) else { return false };
        let mut before = journal.start().clone();
        for entry in &journal.entries()[..entry] {
            match &entry.operation {
                Operation::Turns(turns) => before.apply_all(turns),
                Operation::Corrected(cube) => before.clone_from(cube),
            }
        }
        let turns = match &chosen.operation {
            Operation::Turns(turns) => turns.clone(),
            Operation::Corrected(cube) => {
                before.clone_from(cube);
                Vec::new()
            }
        };
        self.view = View::Past(Past { entry, before, turns });
        self.runs += 1;
        true
    }

    pub fn study(&mut self) -> bool {
        let steps = self.coaching.ahead();
        if !matches!(self.view, View::Now) || !self.is_free() || self.is_short() {
            return false;
        }
        let mut study = Study { start: self.position().clone(), steps, at: 0, until: 0 };
        study.until = study.len();
        self.view = View::Study(study);
        self.runs += 1;
        true
    }

    pub fn play(&mut self) -> bool {
        let View::Study(study) = &mut self.view else { return false };
        if study.is_playing() {
            // The turn on its way ends first.
            study.until = study.at + 1;
        } else {
            if study.at == study.len() {
                study.at = 0;
                self.runs += 1;
            }
            study.until = study.len();
        }
        true
    }

    /// One turn on, or one back without showing it.
    pub fn step(&mut self, forward: bool) -> bool {
        let View::Study(study) = &mut self.view else { return false };
        if forward {
            let next = study.at + 1;
            if next > study.len() || study.until == next {
                return false;
            }
            study.until = next;
        } else {
            let Some(at) = study.at.checked_sub(1) else { return false };
            (study.at, study.until) = (at, at);
            self.runs += 1;
        }
        true
    }

    /// The film has got as far as this.
    pub fn watched(&mut self, at: usize) -> bool {
        let View::Study(study) = &mut self.view else { return false };
        std::mem::replace(&mut study.at, at) != at
    }

    pub fn find_short(&mut self) -> bool {
        let free = matches!(self.view, View::Now) && self.is_free() && !self.is_short();
        if free {
            self.view = View::Short(Short::Searching);
        }
        free
    }

    /// The position to find a short solution for, while someone waits.
    pub fn wants_short(&self) -> Option<&Cube> {
        matches!(self.view, View::Short(Short::Searching)).then(|| self.position())
    }

    pub fn found_short(&mut self, turns: Option<Vec<Turn>>) {
        if self.wants_short().is_some() {
            self.view = View::Short(turns.map_or(Short::Nothing, Short::Found));
        }
    }

    pub fn follow(&mut self) -> bool {
        let View::Short(Short::Found(turns)) = &self.view else { return false };
        let turns = turns.clone();
        self.view = View::Now;
        self.send(Command::Follow(turns)).is_some_and(|_| {
            self.show();
            true
        })
    }

    /// Show the turns once more.
    pub fn replay(&mut self) -> bool {
        if let View::Study(study) = &mut self.view {
            (study.at, study.until) = (0, study.len());
        }
        self.runs += 1;
        self.phase() == Phase::Waiting
    }

    /// One step out, or `false` if there is nothing left to step out of.
    pub fn step_back(&mut self) -> bool {
        // That page has a button to go on, and this is the one to pause.
        if matches!(self.view, View::Finished(_)) {
            return false;
        }
        if self.now() {
            return true;
        }
        match self.phase() {
            // Nothing was wrong after all.
            Phase::Recovering if !self.lost => {
                self.compare();
                self.agree();
                true
            }
            Phase::Comparing => self.take_back(),
            _ => false,
        }
    }

    /// The picture: a position, the turns to show from there and the pieces
    /// they are about.
    pub fn shown(&self) -> (&Cube, Vec<Turn>, Vec<Vec3i>) {
        match &self.view {
            View::Past(past) => (&past.before, past.turns.clone(), Vec::new()),
            View::Study(study) => {
                let focus = study.step().map_or_else(Vec::new, |step| step.focus.clone());
                (&study.start, study.turns(), focus)
            }
            View::Short(_) | View::Finished(_) => (self.position(), Vec::new(), Vec::new()),
            View::Now => {
                let Some(unit) = self.coaching.instruction() else {
                    return (self.position(), Vec::new(), Vec::new());
                };
                let focus = self.coaching.step().map_or_else(Vec::new, |step| step.focus.clone());
                match self.reveal {
                    Reveal::Cue if self.is_hinting() => (self.position(), Vec::new(), focus),
                    Reveal::Goal if self.is_hinting() => (unit.expected(), Vec::new(), Vec::new()),
                    _ => (self.position(), unit.turns().to_vec(), focus),
                }
            }
        }
    }

    /// Where to look from: the side on which most turns of this step happen.
    pub fn side(&self) -> Vec2 {
        let step = match &self.view {
            View::Study(study) => study.step(),
            _ => self.coaching.step(),
        };
        let turns = |face| {
            let on_side = |turn: &&Turn| turn.same_layers(Turn::face(face, 1).expect("a turn"));
            step.map_or(0, |step| step.turns.iter().filter(on_side).count())
        };
        if turns(Face::L) > turns(Face::R) {
            crate::view::View::LEFT
        } else {
            crate::view::View::RIGHT
        }
    }

    /// Back to the next thing to do.
    pub fn now(&mut self) -> bool {
        let away = !matches!(self.view, View::Now);
        self.view = View::Now;
        self.runs += u32::from(away);
        away
    }

    pub fn reveal(&mut self, reveal: Reveal) -> bool {
        let hinting = self.is_hinting() && self.reveal != reveal;
        if hinting {
            self.reveal = reveal;
            self.runs += 1;
        }
        hinting
    }

    /// Whether the turns are kept back. A regrip is no riddle, it is how the
    /// cube has to be held for everything that follows.
    pub fn is_hinting(&self) -> bool {
        self.mode == Mode::Hint
            && !self.is_short()
            && self.coaching.instruction().is_some_and(|unit| !unit.turns()[0].is_whole_cube())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{inverse_sequence, parse_sequence};

    const MIXED: &str = "R U2 F' L D B2 U' R2 F";

    fn turns(notation: &str) -> Vec<Turn> {
        parse_sequence(notation).unwrap()
    }

    fn begin() -> (Solve, Journal) {
        let mixed = Cube::from_sequence(&turns(MIXED));
        let (mut solve, agreed) = Solve::begin(Cube::from_facelets(&mixed.facelets()).unwrap());
        let journal = Journal::begin(&agreed).unwrap();
        plan(&mut solve);
        (solve, journal)
    }

    fn plan(solve: &mut Solve) {
        assert_eq!(solve.phase(), Phase::Planning);
        assert!(solve.deliver(solve.request().unwrap().run()));
        assert_eq!(solve.phase(), Phase::Waiting, "the first turn is on display");
    }

    fn done(solve: &mut Solve, journal: &mut Journal) {
        journal.record(&solve.done(solve.ticket()).unwrap()).unwrap();
        if matches!(solve.view, View::Finished(_)) {
            assert!(solve.done(solve.ticket()).is_none(), "nothing to do on that page");
            solve.now();
        }
    }

    fn shown(solve: &Solve) -> Vec<Turn> {
        solve.coaching().instruction().unwrap().turns().to_vec()
    }

    #[test]
    fn a_unit_counts_once_and_only_while_it_is_on_display() {
        let (mut solve, mut journal) = begin();
        let ticket = solve.ticket();
        assert!(solve.study());
        assert!(solve.done(ticket).is_none(), "watching is not doing");
        assert!(solve.now());
        journal.record(&solve.done(ticket).unwrap()).unwrap();
        assert!(solve.done(ticket).is_none());
        // Other help replaces what is on display, and with it the answer.
        let one = solve.ticket();
        assert!(solve.set_mode(Mode::Guide));
        assert!(solve.done(one).is_none());
        assert!(!solve.set_mode(Mode::Guide), "nothing to change");
        done(&mut solve, &mut journal);
        assert_eq!(journal.entries().len(), 2);
    }

    #[test]
    fn looking_around_leaves_the_cube_and_the_history_alone() {
        let (mut solve, mut journal) = begin();
        for _ in 0..4 {
            done(&mut solve, &mut journal);
        }
        let (position, ticket, next) = (solve.position().clone(), solve.ticket(), shown(&solve));
        assert!(!solve.look_back(&journal, 4));
        for entry in [3, 0, 2] {
            assert!(solve.look_back(&journal, entry));
            let View::Past(past) = &solve.view else { panic!() };
            let mut cube = past.before.clone();
            cube.apply_all(&past.turns);
            for later in &journal.entries()[entry + 1..] {
                let Operation::Turns(turns) = &later.operation else { panic!() };
                cube.apply_all(turns);
            }
            assert_eq!(cube, position);
        }
        assert!(!solve.study(), "one thing at a time");
        assert!(solve.now() && !solve.now());

        assert!(solve.study());
        let View::Study(study) = &solve.view else { panic!() };
        let mut cube = position.clone();
        cube.apply_all(&study.turns());
        assert!(cube.is_solved());
        assert!(solve.step(true) && !solve.step(true), "one turn at a time");
        assert!(solve.watched(1));
        assert!(solve.step(false) && !solve.step(false));
        assert!(solve.play());
        let View::Study(study) = &solve.view else { panic!() };
        let (steps, len) = (study.steps.len(), study.len());
        assert!(study.is_playing() && steps > 3);
        assert_eq!(study.step(), study.steps.first());
        solve.watched(len);
        let View::Study(study) = &solve.view else { panic!() };
        assert_eq!(study.step(), study.steps.last());
        assert!(!study.is_playing() && !solve.step(true));
        solve.now();

        assert!(solve.find_short());
        assert_eq!(solve.wants_short(), Some(&position));
        solve.found_short(None);
        assert!(matches!(solve.view, View::Short(Short::Nothing)));
        solve.now();
        assert_eq!((solve.position(), solve.ticket(), shown(&solve)), (&position, ticket, next));
    }

    #[test]
    fn a_short_way_can_be_followed_and_left_again() {
        let (mut solve, mut journal) = begin();
        let way = inverse_sequence(&turns(MIXED));
        solve.find_short();
        solve.found_short(Some(way.clone()));
        solve.set_mode(Mode::Guide);
        assert!(!solve.is_short(), "choosing help is a no");
        solve.find_short();
        solve.found_short(Some(way.clone()));
        assert!(solve.follow() && solve.is_short() && !solve.follow());
        for &turn in &way[..3] {
            assert_eq!(shown(&solve), [turn]);
            done(&mut solve, &mut journal);
        }
        assert!(solve.set_mode(Mode::Guide), "back to the same help as before");
        plan(&mut solve);
        assert!(!solve.is_short());
        // To the end from here, and never a page without something to do.
        while solve.phase() != Phase::Complete {
            done(&mut solve, &mut journal);
        }
        assert!(journal.is_complete());
        assert_eq!(Solve::resume(&journal).phase(), Phase::Complete);
    }

    #[test]
    fn hints_keep_back_the_turns_but_not_how_to_hold_the_cube() {
        let (mut solve, mut journal) = begin();
        assert!(shown(&solve)[0].is_whole_cube());
        solve.set_mode(Mode::Hint);
        assert!(!solve.is_hinting() && !solve.reveal(Reveal::Turns));
        done(&mut solve, &mut journal);
        assert!(solve.is_hinting());
        assert!(solve.reveal(Reveal::Goal) && solve.reveal(Reveal::Turns));
        assert!(!solve.reveal(Reveal::Turns));
        done(&mut solve, &mut journal);
        assert_eq!(solve.reveal, Reveal::Cue, "the next hint starts over");
    }

    #[test]
    fn a_different_cube_is_shown_before_it_counts() {
        let (mut solve, mut journal) = begin();
        done(&mut solve, &mut journal);
        let before = solve.position().clone();
        assert!(solve.help());
        assert_eq!(solve.phase(), Phase::Recovering);
        // Nothing was wrong after all.
        let next = {
            solve.compare();
            assert!(solve.agree().is_none(), "no change, nothing to write");
            shown(&solve)
        };
        solve.help();
        assert!(solve.differs(Return::Moved(turns("R"))));
        assert_eq!(solve.phase(), Phase::Comparing);
        let mut moved = before.clone();
        moved.apply_all(&turns("R"));
        assert_eq!(solve.position(), &moved);
        // Once more from there, since that was only half of it
        assert!(solve.differs(Return::Moved(turns("R'"))));
        assert_eq!(solve.position(), &before);
        assert!(solve.agree().is_none());
        assert_eq!(shown(&solve), next);
        solve.help();
        solve.differs(Return::Moved(turns("F")));
        assert!(solve.take_back() && !solve.take_back());
        assert_eq!(solve.position(), &before);
        solve.differs(Return::Moved(turns("R U")));
        journal.record(&solve.agree().unwrap()).unwrap();
        plan(&mut solve);
        assert_eq!(journal.entries().len(), 2);
        assert!(solve.pause());
        assert!(solve.compare() && !solve.compare());
    }
}
