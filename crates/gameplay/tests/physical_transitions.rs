//! The physical coach is driven through its public API. Every probe has its
//! own session, even when two probes start in the same phase.
use cube::{Cube, inverse_sequence, parse_sequence};
use gameplay::physical::{Command, Evidence, Phase, Session, Unit};

fn scrambled() -> Cube {
    Cube::from_sequence(&parse_sequence("R U F").unwrap())
}

fn send(s: &mut Session, command: Command) {
    s.dispatch(s.ticket(), command).unwrap();
}

fn reach(s: &mut Session, phase: Phase) {
    use Phase::*;
    match phase {
        Comparing => {}
        Planning => send(s, Command::Accept),
        Instructing => {
            reach(s, Planning);
            let result = s.request().unwrap().run();
            s.deliver(result).unwrap();
        }
        Waiting => {
            reach(s, Instructing);
            send(s, Command::Show(Unit::Turn));
        }
        Recovering => {
            reach(s, Waiting);
            send(s, Command::Help);
        }
        Paused => {
            reach(s, Waiting);
            send(s, Command::Pause);
        }
        Complete => {
            send(s, Command::Replace(Box::new(Cube::solved())));
            send(s, Command::Accept);
        }
        Closed => send(s, Command::Exit),
    }
    assert_eq!(s.phase(), phase);
}

#[derive(Clone, Copy, Debug)]
enum Probe {
    Accept,
    ShowTurn,
    ShowGroup,
    Follow,
    Teach,
    Rewind,
    Preview,
    Partial,
    Uncertain,
    Match,
    Mismatch,
    Contradiction,
    Help,
    Confirm,
    Correct,
    Pause,
    Resume,
    Replace,
    Exit,
}

use Probe::*;

impl Probe {
    fn command(self) -> Command {
        match self {
            Accept => Command::Accept,
            ShowTurn => Command::Show(Unit::Turn),
            ShowGroup => Command::Show(Unit::Group),
            Follow => Command::Follow(inverse_sequence(&parse_sequence("R U F").unwrap())),
            Teach => Command::Teach,
            Rewind => Command::Preview(0),
            Preview => Command::Preview(1),
            Partial => Command::Observe(Evidence::Partial),
            Uncertain => Command::Observe(Evidence::Uncertain),
            Match => {
                // Starting with white up, the planner first rolls the cube to yellow up.
                let held = Cube::from_sequence(&parse_sequence("R U F z2").unwrap());
                Command::Observe(Evidence::Full(Box::new(held)))
            }
            Mismatch => Command::Observe(Evidence::Full(Box::new(Cube::solved()))),
            Contradiction => Command::Observe(Evidence::Contradiction),
            Help => Command::Help,
            Confirm => Command::Confirm,
            Correct => Command::Correct(Box::new(Cube::solved())),
            Pause => Command::Pause,
            Resume => Command::Resume,
            Replace => Command::Replace(Box::new(Cube::solved())),
            Exit => Command::Exit,
        }
    }

    fn destination(self, phase: Phase) -> Option<Phase> {
        use Phase::*;
        Some(match (phase, self) {
            (Closed, _) => return None,
            (_, Replace) => Comparing,
            (_, Exit) => Closed,
            (Comparing | Planning | Instructing | Waiting | Recovering, Pause) => Paused,
            (Paused, Resume) | (Comparing | Planning | Recovering, Correct) => Comparing,
            (Comparing, Accept) => Planning,
            (Instructing | Waiting, ShowTurn | ShowGroup) => Waiting,
            // Teach only leads back from a short way.
            (Instructing | Waiting, Follow) => Instructing,
            (Waiting, Rewind | Preview | Partial | Uncertain | Match) => Waiting,
            (Waiting, Mismatch | Contradiction | Help) => Recovering,
            (Waiting, Confirm) => Instructing,
            _ => return None,
        })
    }
}

#[test]
fn physical_transition_matrix() {
    use Phase::*;
    let phases = [Comparing, Planning, Instructing, Waiting, Recovering, Paused, Complete, Closed];
    let probes = [
        Accept,
        ShowTurn,
        ShowGroup,
        Follow,
        Teach,
        Rewind,
        Preview,
        Partial,
        Uncertain,
        Match,
        Mismatch,
        Contradiction,
        Help,
        Confirm,
        Correct,
        Pause,
        Resume,
        Replace,
        Exit,
    ];
    for phase in phases {
        for probe in probes {
            for stale in [false, true] {
                let mut s = Session::new(scrambled());
                let old = s.ticket();
                // Replacing even an identical position must invalidate prior commands.
                send(&mut s, Command::Replace(Box::new(scrambled())));
                reach(&mut s, phase);
                let before = s.ticket();
                let confirmed = s.confirmed().cloned();
                let expected = s.expected().cloned();
                let demo = s.demonstration().cloned();
                let count = s.face_turns();
                let destination = if stale { None } else { probe.destination(phase) };
                let result = s.dispatch(if stale { old } else { before }, probe.command());
                assert_eq!(
                    result.is_ok(),
                    destination.is_some(),
                    "{phase:?} {probe:?} stale={stale}"
                );
                assert_eq!(s.phase(), destination.unwrap_or(phase), "{phase:?} {probe:?}");
                if result.is_err() {
                    assert_eq!(s.ticket(), before);
                    assert_eq!(s.expected(), expected.as_ref());
                    assert_eq!(s.demonstration(), demo.as_ref());
                }
                if result.is_err() || !matches!(probe, Accept | Confirm | Replace | Exit) {
                    assert_eq!(s.confirmed(), confirmed.as_ref(), "{phase:?} {probe:?}");
                    assert_eq!(s.face_turns(), count);
                }
                if result.is_ok() && matches!(probe, Confirm) {
                    assert_eq!(s.confirmed(), expected.as_ref());
                    assert_eq!(s.face_turns(), 0, "the initial regrip is a whole-cube turn");
                }
            }
        }
    }
}
