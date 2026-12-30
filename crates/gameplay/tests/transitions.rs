//! Exercise the public session API without running a renderer or a search.
use cube::{Cube, method::Stage};
use gameplay::{BoardId, ChapterId, Method, Phase, Reason, Rejected, Session, Setup};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    New,
    Prepared,
    Ack,
    Ready,
    Inspect,
    Start,
    Expire,
    Player,
    Orient,
    Compute,
    Load,
    Move,
    Pause,
    Resume,
    Step,
    Finish,
    Unsolved,
    Hint,
    Undo,
    Interrupt,
    Stop,
    Reset,
    Lesson,
    Demo,
}

use Command::*;

const COMMANDS: &[Command] = &[
    New, Prepared, Ack, Ready, Inspect, Start, Expire, Player, Orient, Compute, Load, Move, Pause,
    Resume, Step, Finish, Unsolved, Hint, Undo, Interrupt, Stop, Reset, Lesson, Demo,
];

// A single R makes the setup acknowledgements easy to distinguish. Finish and
// Unsolved supply the actual-cube observation independently of the session.
fn apply(s: &mut Session, cmd: Command, now: Duration) -> Result<(), Rejected> {
    let r = || "R".parse().unwrap();
    let mixed = || Cube::from_sequence(&[r()]);
    match cmd {
        New => s.prepare(Setup::Random),
        Prepared => s.prepared(s.position(), &Cube::solved(), vec![r()])?,
        Ack => s.setup_turn(r())?,
        Ready | Inspect => s.mixed(&mixed(), now, cmd == Inspect)?,
        Start => s.tick(now, Some(now)),
        Expire => s.tick(now, None),
        Orient => s.uncounted_turn()?,
        Player => s.player_turn("R'".parse().unwrap())?,
        Compute => s.compute(Method::Shortest, now)?,
        Load => s.loaded(s.position())?,
        Move => s.playback_turn(1)?,
        Pause => s.pause(now)?,
        Resume => s.resume(now)?,
        Step => s.step(now)?,
        Finish => {
            s.finish(&Cube::solved(), now)?;
        }
        Unsolved => {
            s.finish(&mixed(), now)?;
        }
        Hint => s.deny(Reason::Hint),
        Undo => s.deny(Reason::Undo),
        Interrupt => s.deny(Reason::Interruption),
        Stop => s.stop(),
        Reset => s.reset(),
        Lesson => s.lesson(ChapterId::at(1).unwrap()),
        Demo => s.demo(),
    }
    Ok(())
}

// The rows are reachable prefixes and the columns are the expected *accepted*
// fallible commands. Probe each cell on a fresh copy. Rejected calls have to
// preserve the complete session, including deadlines, identity and prior disqualifications.
#[test]
fn transition_matrix() {
    let rows: &[(&[Command], &[Command])] = &[
        (&[], &[Orient, Player, Compute]),
        (&[New], &[Prepared]),
        (&[New, Prepared], &[Ack]),
        (&[New, Prepared, Ack], &[Ready, Inspect]),
        (&[New, Prepared, Ack, Ready], &[Orient, Compute]),
        (&[New, Prepared, Ack, Inspect], &[Orient, Compute]),
        (&[New, Prepared, Ack, Ready, Start, Player], &[Orient, Player, Compute, Finish]),
        (&[Compute], &[Player, Load]),
        (&[Compute, Load, Move], &[Orient, Move, Pause, Step, Finish]),
        (&[Compute, Load, Move, Pause], &[Orient, Move, Resume, Step, Finish]),
        (&[Compute, Load, Move, Finish], &[Orient, Player, Compute, Step]),
        (&[New, Prepared, Ack, Ready, Start, Player, Finish], &[Orient, Player, Compute]),
        (&[Lesson], &[Orient, Player]),
        (&[Demo], &[Orient, Move, Pause, Step]),
        (&[Demo, Pause], &[Orient, Move, Resume, Step]),
    ];
    let now = Duration::from_secs(1);
    for &(prefix, accepted) in rows {
        let mut source = Session::default();
        for &cmd in prefix {
            apply(&mut source, cmd, now).unwrap();
        }
        for &cmd in COMMANDS {
            let mut session = source.clone();
            let position = source.position();
            let result = apply(&mut session, cmd, now);
            let universal = matches!(
                cmd,
                Start | Expire | Hint | Undo | Interrupt | New | Reset | Stop | Demo | Lesson
            );
            assert_eq!(result.is_ok(), universal || accepted.contains(&cmd), "{prefix:?} {cmd:?}");
            if result.is_err() {
                assert_eq!(session, source, "{prefix:?} {cmd:?}");
                continue;
            }
            let expected = match (source.phase(), cmd) {
                (_, New) => Phase::Preparing,
                (_, Prepared) => Phase::Mixing { next: 0 },
                (_, Ack) => Phase::Mixing { next: 1 },
                (_, Ready) => Phase::Ready,
                (_, Inspect) => Phase::Inspecting { deadline: now + Duration::from_secs(15) },
                (Phase::Ready | Phase::Inspecting { .. }, Start) => Phase::Solving,
                (_, Compute) => Phase::Computing(Method::Shortest),
                (_, Load) => Phase::Playing(Method::Shortest),
                (Phase::Demo { .. }, Pause | Step) => Phase::Demo { paused: true },
                (Phase::Demo { .. }, Resume) => Phase::Demo { paused: false },
                (_, Pause | Step) => Phase::Paused(Method::Shortest),
                (_, Resume) => Phase::Playing(Method::Shortest),
                (_, Finish) => {
                    assert!(matches!(session.phase(), Phase::Done(_)));
                    continue;
                }
                (Phase::Done(_), Player) | (_, Reset | Stop) => Phase::Idle,
                (_, Demo) => Phase::Demo { paused: false },
                (_, Lesson) => Phase::Tutorial(ChapterId::at(1).unwrap()),
                (phase, _) => phase,
            };
            assert_eq!(session.phase(), expected, "{prefix:?} {cmd:?}");
            if matches!(cmd, New | Reset | Stop | Lesson | Demo) {
                assert_ne!(session.position().session(), position.session());
                assert_eq!(session.moves(), 0);
                assert!(session.scramble().is_empty());
                assert!(!session.running());
                let before = session.clone();
                assert!(
                    session
                        .prepared(position, &Cube::solved(), vec!["R".parse().unwrap()])
                        .is_err()
                );
                assert!(session.loaded(position).is_err());
                assert_eq!(session, before);
            }
        }
    }
}

#[test]
fn setup_destinations_and_expiry() {
    for stage in Stage::ALL {
        let mut s = Session::default();
        s.prepare(Setup::Practice { stage, only: true });
        let start = Cube::solved();
        s.prepared(s.position(), &start, vec![]).unwrap();
        s.mixed(&start, Duration::ZERO, true).unwrap();
        assert_eq!(s.phase(), Phase::Tutorial(ChapterId::for_stage(stage)));
        assert!(s.setup().board().is_none());
    }
    let mut s = Session::default();
    s.prepare(Setup::Free);
    s.prepared(s.position(), &Cube::solved(), vec![]).unwrap();
    s.mixed(&Cube::solved(), Duration::ZERO, true).unwrap();
    assert_eq!(s.phase(), Phase::Idle);
    for cmd in [New, Prepared, Ack, Inspect] {
        apply(&mut s, cmd, Duration::ZERO).unwrap();
    }
    assert_eq!(s.phase(), Phase::Inspecting { deadline: Duration::from_secs(15) });
    for cmd in [Start, Expire] {
        let mut trial = s.clone();
        let at = Duration::from_secs(if cmd == Start { 1 } else { 15 });
        apply(&mut trial, cmd, at).unwrap();
        assert_eq!(trial.phase(), Phase::Solving);
        assert!(trial.running());
        assert_eq!(trial.elapsed(at), Duration::ZERO);
    }
}

fn check(commands: &[Command]) -> Result<(), &'static str> {
    let mut session = Session::default();
    let mut now = Duration::ZERO;
    for &cmd in commands {
        now += if cmd == Expire { Duration::from_secs(16) } else { Duration::from_millis(17) };
        let before = session.clone();
        if apply(&mut session, cmd, now).is_err() {
            if before != session {
                return Err("mutation on rejection");
            }
            continue;
        }
        let same_attempt = session.position().session() == before.position().session();
        if same_attempt {
            for reason in [
                Reason::Hint,
                Reason::Undo,
                Reason::Takeover,
                Reason::Pause,
                Reason::Step,
                Reason::Interruption,
            ] {
                if before.denied(reason) && !session.denied(reason) {
                    return Err("denial disappeared");
                }
            }
        }
        if matches!(cmd, Player | Move | Ack | Orient) && before.position() == session.position() {
            return Err("settlement kept stale identity");
        }
        if cmd == Unsolved {
            return Err("unsolved completion");
        }
        if cmd == Finish {
            let Phase::Done(result) = session.phase() else { return Err("finish phase") };
            if result.elapsed != before.elapsed(now) || session.running() {
                return Err("finish time");
            }
            if result.board.is_some()
                && (session.assisted() || session.setup().board() != result.board)
            {
                return Err("unearned record");
            }
        }
    }
    Ok(())
}

// Keep the original failure category while deleting irrelevant commands.
fn shrink(mut commands: Vec<Command>, fails: impl Fn(&[Command]) -> bool) -> Vec<Command> {
    loop {
        let n = commands.len();
        for i in (0..n).rev() {
            let cmd = commands.remove(i);
            if !fails(&commands) {
                commands.insert(i, cmd);
            }
        }
        if commands.len() == n {
            return commands;
        }
    }
}

#[test]
fn minimisation_keeps_the_trigger_in_order() {
    let reduced = shrink(vec![Lesson, New, Prepared, Ack, Stop, Reset], |trace| {
        trace.contains(&New) && trace.contains(&Stop)
    });
    assert_eq!(reduced, [New, Stop]);
}

// Interleave valid fragments with arbitrary commands, so runs reach later
// phases frequently while still allowing interruption at any point.
fn generate(mut seed: u64) -> Vec<Command> {
    let mut draw = |len| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % len
    };
    let paths: &[&[Command]] = &[
        &[New, Prepared, Ack, Ready, Start, Player, Finish],
        &[New, Prepared, Ack, Inspect, Expire, Player, Finish],
        &[New, Prepared, Ack, Ready, Hint, Compute, Load, Move, Finish],
        &[New, Prepared, Ack, Inspect, Compute, Load, Pause, Step, Resume, Move, Finish],
        &[Demo, Pause, Step, Resume, Move, Stop],
        &[Lesson, Player, Reset],
    ];
    let mut result = Vec::new();
    while result.len() < 100 {
        for &cmd in paths[draw(paths.len())] {
            if draw(3) == 0 {
                result.push(COMMANDS[draw(COMMANDS.len())]);
            }
            result.push(cmd);
        }
    }
    result.truncate(100);
    result
}

#[test]
fn generated_transitions() {
    if let Ok(trace) = std::env::var("RUBIC_SESSION_TRACE") {
        let commands: Vec<_> = trace
            .split_whitespace()
            .map(|name| {
                COMMANDS
                    .iter()
                    .copied()
                    .find(|c| format!("{c:?}") == name)
                    .expect("unknown command")
            })
            .collect();
        assert!(!commands.is_empty());
        check(&commands).unwrap();
        return;
    }
    let seed =
        std::env::var("RUBIC_SESSION_SEED").ok().map(|s| s.parse::<u64>().expect("u64 seed"));
    for i in 0..if seed.is_some() { 1 } else { 1000 } {
        let seed = seed.unwrap_or(i);
        let commands = generate(seed);
        if let Err(reason) = check(&commands) {
            let reduced = shrink(commands, |trace| check(trace) == Err(reason));
            let trace = reduced.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(" ");
            panic!("{reason}, RUBIC_SESSION_SEED={seed}, RUBIC_SESSION_TRACE='{trace}'");
        }
    }
}

#[test]
fn disqualifiers_survive_to_completion_and_a_fresh_board_clears_them() {
    let now = Duration::from_millis(15);
    for cmd in [Undo, Hint, Interrupt, Pause, Step, Start] {
        let mut s = Session::default();
        for action in [New, Prepared, Ack, Ready] {
            apply(&mut s, action, now).unwrap();
        }
        let during_playback = matches!(cmd, Pause | Step);
        if !during_playback {
            apply(&mut s, cmd, now).unwrap();
        }
        for action in [Compute, Load] {
            apply(&mut s, action, now).unwrap();
        }
        if during_playback {
            apply(&mut s, cmd, now).unwrap();
            apply(&mut s, Resume, now).unwrap();
        }
        apply(&mut s, Move, now).unwrap();
        assert_eq!(s.finish(&Cube::solved(), now).unwrap().board, None, "{cmd:?}");
        for action in [New, Prepared, Ack, Ready, Start, Player] {
            apply(&mut s, action, now).unwrap();
        }
        assert_eq!(s.finish(&Cube::solved(), now).unwrap().board, Some(BoardId::RANDOM));
    }
}
