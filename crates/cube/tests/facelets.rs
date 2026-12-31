use cube::{Axis, Cancellation, Cube, Face, Limits, Rot, Solver, method, parse_sequence};

// Fixed stickers read from outside in URFDLB order. Trace three clockwise
// turns on a paper net, then roll 180° around the front-to-back axis.
// The roll swaps U/D and R/L and reverses the cell order of all six faces.
const SOLVED: [&str; 6] =
    ["UUUUUUUUU", "RRRRRRRRR", "FFFFFFFFF", "DDDDDDDDD", "LLLLLLLLL", "BBBBBBBBB"];
const SCRAMBLED: [&str; 6] =
    ["UUUUUULLD", "FBBFRRFRR", "FFRFFRDDR", "RRUDDBDDB", "FFDLLDLLB", "LLLUBBUBB"];
const ROLLED: [&str; 6] =
    ["BDDBDDURR", "BLLDLLDFF", "RDDRFFRFF", "DLLUUUUUU", "RRFRRFBBF", "BBUBBULLL"];

fn stickers(faces: [&str; 6]) -> [Face; 54] {
    assert!(faces.iter().all(|face| face.len() == 9));
    std::array::from_fn(|i| {
        let letter = faces[i / 9].as_bytes()[i % 9] as char;
        Face::ALL.into_iter().find(|f| f.letter() == letter).unwrap()
    })
}

#[test]
fn reference_grids_match_the_recorded_turns() {
    let scrambled = Cube::from_sequence(&parse_sequence("R U F").unwrap());
    assert_eq!(scrambled.facelets(), stickers(SCRAMBLED));
    let rolled = scrambled.reoriented(&Rot::quarter_turns(Axis::Z, 2));
    assert_eq!(rolled.facelets(), stickers(ROLLED));
}

#[test]
fn import_preserves_the_visible_stickers_and_hold() {
    let roll = Rot::quarter_turns(Axis::Z, 2);
    for (grid, frame) in [(SOLVED, Rot::IDENTITY), (SCRAMBLED, Rot::IDENTITY), (ROLLED, roll)] {
        let input = stickers(grid);
        let imported = Cube::from_facelets(&input).unwrap();
        assert_eq!(imported.facelets(), input);
        assert_eq!(imported.orientation(), frame);
        assert_eq!(imported.is_solved(), grid == SOLVED);
    }
}

#[test]
fn both_solvers_replay_on_the_independently_turned_cube() {
    let held = Cube::from_sequence(&parse_sequence("R U F z2").unwrap());
    let imported = Cube::from_facelets(&stickers(ROLLED)).unwrap();
    let cancel = Cancellation::default();
    let solution = Solver::new().solve(&imported, Limits::default(), &cancel).unwrap();
    solution.validate(&held).unwrap();
    let lesson = method::plan(&imported, &cancel).unwrap();
    method::validate_plan(&held, &lesson).unwrap();
}

#[test]
fn reject_reflections_even_with_nine_of_each_colour() {
    let mut mirrored = SOLVED;
    mirrored.swap(1, 4); // Exchange left and right with U and F fixed.
    assert!(Cube::from_facelets(&stickers(mirrored)).is_err());

    let mut reflected_corner = stickers(SOLVED);
    reflected_corner.swap(9, 20); // URF corner with just R and F reversed.
    assert!(Cube::from_facelets(&reflected_corner).is_err());
}

#[test]
fn malformed_grids_are_rejected() {
    let mut input = stickers(SCRAMBLED).to_vec();
    assert!(Cube::from_facelets(&[]).is_err());
    assert!(Cube::from_facelets(&input[..53]).is_err());
    input[0] = Face::B;
    assert!(Cube::from_facelets(&input).is_err());
    input[0] = Face::U;
    input.push(Face::U);
    assert!(Cube::from_facelets(&input).is_err());
}

#[test]
fn report_conflicts_at_the_original_grid_offsets() {
    use cube::FaceletError::*;
    let solved = stickers(SOLVED);
    let reject = |i, j| {
        let mut grid = solved;
        grid.swap(i, j);
        Cube::from_facelets(&grid).unwrap_err()
    };
    assert_eq!(Cube::from_facelets(&solved[..53]), Err(Length { actual: 53 }));
    let mut overfilled = solved;
    overfilled[0] = Face::F;
    assert_eq!(Cube::from_facelets(&overfilled), Err(Count { colour: Face::F, actual: 10 }));
    assert_eq!(reject(31, 49), Centres); // positive axes unchanged
    assert_eq!(reject(9, 20), InvalidPiece { indices: vec![8, 9, 20] });
    assert_eq!(reject(19, 28), InvalidPiece { indices: vec![7, 19] }); // U and D
    assert_eq!(reject(10, 25), DuplicatePiece { first: vec![5, 10], second: vec![7, 19] });
}

#[test]
fn report_global_constraints_without_reorienting_the_learners_grid() {
    use cube::{FaceletError::Unreachable, InvalidState::*};
    let mut grid = stickers(SOLVED);
    grid.swap(10, 19); // swap UR and UF
    assert_eq!(
        Cube::from_facelets(&grid),
        Err(Unreachable { reason: Parity, indices: vec![5, 10, 7, 19] })
    );
    let mut grid = stickers(SOLVED);
    grid.swap(8, 9);
    grid.swap(9, 20);
    assert_eq!(
        Cube::from_facelets(&grid),
        Err(Unreachable { reason: Twist, indices: vec![8, 9, 20] })
    );
    let mut grid = Cube::solved().reoriented(&Rot::quarter_turns(Axis::Z, 2)).facelets();
    grid.swap(7, 19); // observed UF, normalised DF
    assert_eq!(Cube::from_facelets(&grid), Err(Unreachable { reason: Flip, indices: vec![7, 19] }));
}

#[test]
fn only_proper_solid_holds_pass_and_one_sticker_swap_always_fails() {
    fn visit(faces: &mut [Face; 6], start: usize) -> usize {
        if start < faces.len() {
            let mut count = 0;
            for i in start..faces.len() {
                faces.swap(start, i);
                count += visit(faces, start + 1);
                faces.swap(start, i);
            }
            return count;
        }

        let mut grid: [Face; 54] = std::array::from_fn(|i| faces[i / 9]);
        let Ok(cube) = Cube::from_facelets(&grid) else { return 0 };
        assert!(cube.is_solved());
        assert_eq!(cube.facelets(), grid);
        for i in 0..54 {
            for j in i + 1..54 {
                if grid[i] != grid[j] {
                    grid.swap(i, j);
                    assert!(Cube::from_facelets(&grid).is_err(), "{faces:?}, swap {i} and {j}");
                    grid.swap(i, j);
                }
            }
        }
        1
    }
    let mut faces = Face::ALL;
    assert_eq!(visit(&mut faces, 0), 24);
}

#[test]
fn a_contributing_flip_can_be_on_the_correctly_entered_edge() {
    // Two flipped edges are reachable. If UF is mistakenly copied as
    // unflipped, only UR contributes to the odd sum in the submitted grid.
    let mut grid = stickers(SOLVED);
    grid.swap(5, 10);
    grid.swap(7, 19);
    assert!(Cube::from_facelets(&grid).is_ok());
    grid.swap(7, 19);
    let error = Cube::from_facelets(&grid).unwrap_err();
    assert_eq!(
        error,
        cube::FaceletError::Unreachable { reason: cube::InvalidState::Flip, indices: vec![5, 10] }
    );
    assert!(error.to_string().contains("contributing offsets [5, 10]"));
}
