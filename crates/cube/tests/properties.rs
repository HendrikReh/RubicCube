//! Reproducible mixed-layer sequences against the public cube API.

use cube::{
    Axis, Cube, CubieCube, Rot, Turn, format_sequence, inverse_sequence, parse_sequence, patterns,
};
use std::io::Write;
use std::sync::LazyLock;

static FRAMES: LazyLock<Vec<Rot>> = LazyLock::new(|| {
    let mut frames = vec![Rot::IDENTITY];
    let mut i = 0;
    while i < frames.len() {
        for axis in Axis::ALL {
            let next = Rot::quarter_turns(axis, 1).after(&frames[i]);
            if !frames.contains(&next) {
                frames.push(next);
            }
        }
        i += 1;
    }
    assert_eq!(frames.len(), 24);
    frames
});

fn moves() -> Vec<Turn> {
    let mut all = Vec::new();
    for symbol in "R L U D F B M E S Rw Lw Uw Dw Fw Bw x y z".split_whitespace() {
        for suffix in ["", "'", "2"] {
            all.push(format!("{symbol}{suffix}").parse().unwrap());
        }
    }
    all
}

#[test]
fn rotations_form_a_group_and_preserve_turn_orders() {
    for frame in FRAMES.iter() {
        assert_eq!(frame.after(&frame.inverse()), Rot::IDENTITY);
        for other in FRAMES.iter() {
            assert!(FRAMES.contains(&frame.after(other)));
        }
        for turn in moves() {
            let renamed = turn.rotated(frame);
            assert_eq!(renamed.rotated(&frame.inverse()), turn);
            assert_eq!(renamed.inverse(), turn.inverse().rotated(frame));
            let original = Cube::solved().reoriented(frame);
            let mut cube = original.clone();
            let order = if turn == turn.inverse() { 2 } else { 4 };
            for i in 1..=order {
                cube.apply(renamed);
                assert_eq!(cube == original, i == order, "{turn}, frame {frame:?}");
            }
        }
    }
}

// Compose one fixed-frame transformation at a time. Middle layers can move
// the centres, changing the coordinates of the very next turn.
fn check(turns: &[Turn]) -> Result<(), &'static str> {
    if parse_sequence(&format_sequence(turns)).as_deref() != Ok(turns) {
        return Err("notation");
    }
    let mut spatial = Cube::solved();
    let mut compact = CubieCube::SOLVED;
    let mut frame = Rot::IDENTITY;
    for &turn in turns {
        let local = Cube::from_sequence(&[turn.rotated(&frame.inverse())]);
        compact = compact.then(&CubieCube::from_cube(&local.normalized()));
        frame = frame.after(&local.orientation());
        spatial.apply(turn);
        if frame != spatial.orientation() || compact != CubieCube::from_cube(&spatial.normalized())
        {
            return Err("compact composition");
        }
    }
    if compact.then(&compact.inverse()) != CubieCube::SOLVED {
        return Err("compact inverse");
    }
    for by in FRAMES.iter() {
        let mut held = Cube::solved().reoriented(by);
        for turn in turns {
            held.apply(turn.rotated(by));
        }
        if held != spatial.reoriented(by) || CubieCube::from_cube(&held) != compact {
            return Err("frame change");
        }
    }
    spatial.apply_all(&inverse_sequence(turns));
    if spatial != Cube::solved() {
        return Err("spatial inverse");
    }
    Ok(())
}

#[test]
fn imported_positions_support_both_methods_in_every_hold() {
    use cube::{Cancellation, Limits, Solver, method};

    let solver = Solver::new();
    let cancel = Cancellation::default();
    let source = Cube::from_sequence(&parse_sequence("M Rw F' B U2 L").unwrap());
    for frame in FRAMES.iter() {
        let held = source.reoriented(frame);
        let imported = Cube::from_facelets(&held.facelets()).unwrap();
        assert_eq!(imported.orientation(), held.orientation());
        assert_eq!(CubieCube::from_cube(&imported), CubieCube::from_cube(&held));
        let short = solver.solve(&imported, Limits::default(), &cancel).unwrap();
        short.validate(&held).unwrap();
        let steps = method::plan(&imported, &cancel).unwrap();
        method::validate_plan(&held, &steps).unwrap();
    }
}

#[test]
fn patterns_are_distinct_and_reversible_in_every_frame() {
    let mut seen = Vec::new();
    for pattern in patterns::PATTERNS {
        let turns = pattern.turns();
        assert_eq!(check(&turns), Ok(()), "{}", pattern.id);
        let compact = CubieCube::from_cube(&Cube::from_sequence(&turns).normalized());
        assert_ne!(compact, CubieCube::SOLVED, "{}", pattern.id);
        assert!(!seen.contains(&compact), "{}", pattern.id);
        seen.push(compact);
    }
}

fn shrink(mut turns: Vec<Turn>, fails: impl Fn(&[Turn]) -> bool) -> Vec<Turn> {
    loop {
        let mut shorter = false;
        for i in 0..turns.len() {
            let turn = turns.remove(i);
            if fails(&turns) {
                shorter = true;
                break;
            }
            turns.insert(i, turn);
        }
        if !shorter {
            return turns;
        }
    }
}

#[test]
fn shrinking_keeps_the_trigger_and_discards_irrelevant_turns() {
    let trigger = parse_sequence("Rw M").unwrap();
    let sample = parse_sequence("B U Rw S M x").unwrap();
    assert_eq!(shrink(sample, |s| s.contains(&trigger[0]) && s.contains(&trigger[1])), trigger);
}

const SEEDS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/property-seeds.txt");

#[test]
fn generated_sequences() {
    let saved = std::fs::read_to_string(SEEDS).unwrap();
    let mut seeds: Vec<u64> = saved
        .lines()
        .map(|line| line.split('#').next().unwrap().trim())
        .filter(|value| !value.is_empty())
        .map(|value| value.parse().expect("invalid property seed"))
        .collect();
    if let Ok(seed) = std::env::var("RUBIC_SEED") {
        seeds = vec![seed.parse().expect("RUBIC_SEED must be a u64")];
    } else {
        seeds.extend(0..64);
    }
    let all = moves();
    for seed in seeds {
        let mut rng = fastrand::Rng::with_seed(seed);
        let turns: Vec<_> = (0..rng.usize(1..=48)).map(|_| all[rng.usize(..all.len())]).collect();
        let failure = |s: &[Turn]| std::panic::catch_unwind(|| check(s)).unwrap_or(Err("panic"));
        if let Err(reason) = failure(&turns) {
            let minimal = shrink(turns, |s| failure(s) == Err(reason));
            let replay = format!("{seed} # {reason}: {}", format_sequence(&minimal));
            if !saved.lines().any(|line| line == replay)
                && let Err(error) = std::fs::OpenOptions::new()
                    .append(true)
                    .open(SEEDS)
                    .and_then(|mut file| writeln!(file, "{replay}"))
            {
                eprintln!(
                    "Could not save regression seed ({error}). Append this line manually: {replay}"
                );
            }
            panic!("RUBIC_SEED={replay}");
        }
    }
}
