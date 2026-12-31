//! Deterministic sticker round trips. Pass a decimal seed and optionally a
//! zero-based case index to replay an individual input, including in release.
use cube::{Axis, Cube, CubieCube, Face, Layers, Rot, Turn};
use std::sync::atomic::{AtomicUsize, Ordering};

const SEED: u64 = 42;
const LEGAL: usize = 100_000;
const INVALID: usize = 10_000;

fn holds() -> Vec<Rot> {
    let normals = Face::ALL.map(Face::normal);
    let mut holds = Vec::new();
    for x in normals {
        for y in normals {
            for z in normals {
                if let Ok(hold) = Rot::try_from([x, y, z]) {
                    holds.push(hold);
                }
            }
        }
    }
    assert_eq!(holds.len(), 24);
    holds
}

// These fixed URFDLB slots always contain complete pieces, irrespective
// of their colours. Every fault preserves nine of each colour.
fn damage(grid: &mut [Face; 54], case: usize) {
    // Five is coprime to 24, so every fault visits every hold in 120 cases.
    match case % 5 {
        0 => grid.swap(7, 19), // flip UF
        1 => {
            grid.swap(8, 9); // twist URF
            grid.swap(9, 20);
        }
        2 => grid.swap(9, 20), // reflect URF
        3 => {
            grid.swap(7, 5); // exchange the entire UF and UR edges
            grid.swap(19, 10);
        }
        _ => grid.swap(13, 40), // reflect the centre frame across R/L
    }
}

fn check(seed: u64, index: usize, holds: &[Rot]) {
    let mut rng = fastrand::Rng::with_seed(seed.wrapping_add(index as u64));
    let mut source = Cube::solved();
    for _ in 0..40 {
        let axis = Axis::ALL[rng.usize(..3)];
        let layers = Layers::ALL[rng.usize(..6)];
        source.apply(Turn::new(axis, layers, rng.i8(1..=3)).unwrap());
    }
    // Slice and wide turns can change the centre frame during scrambling.
    let hold = holds[index % holds.len()];
    let mut grid = source.normalized().reoriented(&hold).facelets();
    if index < LEGAL {
        let imported = Cube::from_facelets(&grid).expect("legal position rejected");
        assert_eq!(imported.facelets(), grid);
        assert_eq!(imported.orientation(), hold);
        assert_eq!(CubieCube::from_cube(&imported), CubieCube::from_cube(&source));
    } else {
        damage(&mut grid, index - LEGAL);
        assert!(Cube::from_facelets(&grid).is_err(), "impossible position accepted");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let seed = args.next().map(|s| s.parse::<u64>()).transpose()?.unwrap_or(SEED);
    let replay = args.next().map(|s| s.parse::<usize>()).transpose()?;
    if args.next().is_some() || replay.is_some_and(|i| i >= LEGAL + INVALID) {
        return Err("usage: facelet_check [seed [index 0..109999]]".into());
    }
    let holds = holds();
    // The release profile aborts on panic, so report the input before abort.
    static CURRENT: AtomicUsize = AtomicUsize::new(0);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let index = CURRENT.load(Ordering::Relaxed);
        eprintln!("Replay: cargo run --locked -p cube --example facelet_check -- {seed} {index}");
        previous(info);
    }));
    if let Some(index) = replay {
        CURRENT.store(index, Ordering::Relaxed);
        check(seed, index, &holds);
        println!("Passed seed={seed} index={index}");
    } else {
        for index in 0..LEGAL + INVALID {
            CURRENT.store(index, Ordering::Relaxed);
            check(seed, index, &holds);
        }
        println!("Passed seed={seed} legal={LEGAL} invalid={INVALID} holds={}", holds.len());
    }
    Ok(())
}

#[test]
fn smoke_all_holds_and_faults() {
    let holds = holds();
    for index in (0..24).chain(LEGAL..LEGAL + 120) {
        check(SEED, index, &holds);
    }
}
