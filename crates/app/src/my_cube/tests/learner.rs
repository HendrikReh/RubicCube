//! Somebody with a real cube who presses whatever is there, also keys that the
//! page does not mention, and makes a wrong turn now and then. The one thing
//! they never do is say that something is done or right when it is not.

use super::solving::{plan, title, unit};
use super::*;
use cube::Turn;

struct Learner {
    rng: fastrand::Rng,
    workspace: Workspace,
    id: Id,
    /// The cube in their hands, the way they hold it.
    real: Cube,
    /// Wrong turns that nobody has been told about yet.
    slips: Vec<Turn>,
    trail: Vec<String>,
}

impl Learner {
    fn new(seed: u64, top: Face, front: Face) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut labels = Swatch::ALL.map(|swatch| swatch.name().to_owned()).to_vec();
        rng.shuffle(&mut labels);
        labels.truncate(6);
        let scheme = Scheme::new(labels.try_into().unwrap()).unwrap();
        let setup = Setup { scheme: scheme.clone(), top, front, ..default() };
        let turns: Vec<_> = (0..rng.usize(1..20)).map(|_| any_turn(&mut rng)).collect();
        let scramble = cube::format_sequence(&turns);
        let mut workspace = Workspace::default();
        workspace.open(&setup, Draft::from_scramble(scheme, setup.grip(), &scramble).unwrap());
        press(&mut workspace, "Enter Enter");
        plan(&mut workspace);
        let real = Cube::from_facelets(&workspace.agreed().unwrap().facelets()).unwrap();
        let id = workspace.newest().unwrap();
        Self { rng, workspace, id, real, slips: Vec::new(), trail: vec![scramble] }
    }

    fn solve(&self) -> &Solve {
        self.workspace.session(self.id).unwrap().solve.as_ref().unwrap()
    }

    fn agreed(&self) -> &Cube {
        self.solve().coaching().confirmed().unwrap()
    }

    fn does(&mut self, intent: Intent) -> Reply {
        let reply = self.workspace.apply(intent);
        self.trail.push(format!("{intent:?} {reply:?}: {}", title(&self.workspace)));
        reply
    }

    /// Anything, or what the page would like most.
    fn choice(&mut self, serious: bool) -> Intent {
        let page = Page::new(&self.workspace);
        let controls = page.controls();
        assert!(controls.iter().filter(|c| c.is_primary()).count() <= 1, "{page:?}");
        if matches!(self.workspace.place, Place::Home) {
            return Intent::Resume(self.id);
        }
        let primary = controls.iter().find(|control| control.is_primary());
        if serious {
            return match primary.map(|control| control.action) {
                Some(Action::MyCube(intent)) => intent,
                _ => Intent::Cancel,
            };
        }
        let unasked = [
            Intent::Stuck,
            Intent::Earlier,
            Intent::Later,
            Intent::Now,
            Intent::Replay,
            Intent::Study,
            Intent::Play,
            Intent::Step { forward: true },
            Intent::Step { forward: false },
            Intent::Short,
            Intent::Follow,
            Intent::Cancel,
            Intent::Rescan,
            Intent::Discard,
            Intent::Moved,
            Intent::Look,
            Intent::NextSide,
            Intent::Reveal(Reveal::Goal),
            Intent::Mode(Mode::Hint),
            Intent::Resume(self.id),
            Intent::Edit,
            Intent::Undo,
            Intent::Check,
        ];
        if self.rng.usize(..8) == 0 {
            return unasked[self.rng.usize(..unasked.len())];
        }
        let enabled: Vec<_> = controls.iter().filter(|control| control.enabled).collect();
        match enabled[self.rng.usize(..enabled.len())].action {
            // They only have this one cube.
            Action::MyCube(Intent::New | Intent::NameCube | Intent::Start(_) | Intent::Ask(_)) => {
                Intent::Cancel
            }
            Action::MyCube(intent) => intent,
            _ => Intent::Cancel,
        }
    }

    fn act(&mut self, serious: bool) {
        let stuck = Action::MyCube(Intent::Stuck);
        let page = Page::new(&self.workspace);
        let can_say_so = page.controls().iter().any(|control| control.action == stuck);
        if !serious && can_say_so && self.rng.usize(..60) == 0 {
            let turn = any_turn(&mut self.rng);
            self.real.apply(turn);
            self.slips.push(turn);
            self.trail.push(format!("slips {turn}"));
            self.does(Intent::Stuck);
            return;
        }
        let intent = self.choice(serious);
        match intent {
            Intent::Same if self.solve().position().facelets() != self.real.facelets() => {
                // What has been typed before counts, so they begin from there.
                let first = !self.solve().is_changed();
                let say = first && !self.slips.is_empty() && self.rng.bool();
                self.does(if say { Intent::Moved } else { Intent::Rescan });
            }
            Intent::Done(_) => {
                let turns = unit(&self.workspace);
                assert_ne!(self.does(intent), Reply::Ignored, "{:#?}", self.trail);
                self.real.apply_all(&turns);
            }
            _ => _ = self.does(intent),
        }
        if matches!(self.workspace.place, Place::Moved { .. }) {
            if self.solve().is_changed() || self.slips.is_empty() {
                self.does(Intent::Cancel);
            } else {
                self.workspace.paste(&cube::format_sequence(&self.slips));
                self.does(Intent::Submit);
            }
        }
        self.copy_stickers();
        plan(&mut self.workspace);
    }

    /// Holds the cube as the editor asks for and enters all of it.
    fn copy_stickers(&mut self) {
        let Some(session) = self.workspace.current() else { return };
        if !matches!(session.stage, Stage::Stickers) {
            return;
        }
        let wanted = session.draft.hold();
        let scheme = session.draft.scheme().clone();
        let by = wanted.after(&self.real.orientation().inverse());
        self.real = Cube::from_facelets(&self.real.reoriented(&by).facelets()).unwrap();
        copy(&mut self.workspace, &letters(&self.real, &scheme));
        press(&mut self.workspace, "Enter Enter");
        self.trail.push(format!("entered again: {}", title(&self.workspace)));
        assert!(self.workspace.current().unwrap().solving().is_some(), "{:#?}", self.trail);
        self.slips.clear();
    }

    /// RubicCube knows exactly what the learner has said, and it is true.
    fn check(&mut self) {
        let session = self.workspace.session(self.id).unwrap();
        let written = session.record.journal().unwrap().position().facelets();
        assert_eq!(written, self.agreed().facelets(), "{:#?}", self.trail);
        if self.agreed().facelets() == self.real.facelets() {
            self.slips.clear();
        } else {
            assert!(!self.slips.is_empty(), "{:#?}", self.trail);
            // Back at the turns by another button. They have to say it again.
            if self.solve().phase() == Coaching::Waiting {
                self.does(Intent::Resume(self.id));
                self.does(Intent::Now);
                self.does(Intent::Stuck);
            }
        }
    }

    /// After quitting at this moment, the next turn would be the same.
    fn check_a_restart(&self) {
        let solve = self.solve();
        if solve.phase() != Coaching::Waiting || solve.is_short() || !self.slips.is_empty() {
            return;
        }
        let session = self.workspace.session(self.id).unwrap();
        let mut restored = Session::restore(session.record.clone());
        let again = restored.solving_mut().unwrap();
        again.agree();
        while let Some(request) = again.request() {
            again.deliver(request.run());
        }
        assert_eq!(again.coaching().remaining(), solve.coaching().remaining(), "{:#?}", self.trail);
    }
}

fn any_turn(rng: &mut fastrand::Rng) -> Turn {
    Turn::face(Face::ALL[rng.usize(..6)], rng.i8(1..=3)).unwrap()
}

#[test]
fn an_honest_learner_can_press_anything_and_still_gets_there() {
    let grips = Face::ALL.into_iter().flat_map(|top| Face::ALL.map(|front| (top, front)));
    let grips = grips.filter(|&(top, front)| hold(top, front).is_ok());
    let mut slips = 0;
    for (seed, (top, front)) in grips.enumerate() {
        let mut learner = Learner::new(seed as u64, top, front);
        for step in 0..1200 {
            let serious = step > 200;
            learner.act(serious);
            learner.check();
            if step % 9 == 0 {
                learner.check_a_restart();
            }
            if serious && learner.solve().phase() == Coaching::Complete {
                break;
            }
        }
        assert!(learner.real.is_solved(), "{:#?}", learner.trail);
        assert!(learner.workspace.session(learner.id).unwrap().is_solved());
        slips += learner.trail.iter().filter(|line| line.starts_with("slips")).count();
    }
    assert!(slips > 10, "only {slips} wrong turns");
}
