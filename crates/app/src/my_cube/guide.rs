//! How to hold a real cube to look straight at each side, in words and as an
//! angle for the picture of it.

use super::colour;
use crate::view::View;
use acquisition::Snapshot;
use bevy::math::Vec2;
use cube::{Face, Vec3i};
use std::f32::consts::FRAC_PI_2;

/// Around the cube, then the top and the bottom, so that only the last two
/// sides need a tip instead of a quarter turn of the whole cube.
pub const ROUND: [Face; 6] = [Face::F, Face::R, Face::B, Face::L, Face::U, Face::D];

/// The cube unfolded, row by row, as the page draws it. Tab goes the same way.
pub const UNFOLDED: [Face; 6] = [Face::U, Face::L, Face::F, Face::R, Face::B, Face::D];

pub fn position_name(side: Face) -> &'static str {
    match side {
        Face::U => "Top",
        Face::R => "Right",
        Face::F => "Front",
        Face::D => "Bottom",
        Face::L => "Left",
        Face::B => "Back",
    }
}

/// The neighbour above a side when looking straight at it. The six grids of a
/// draft are read this way up.
pub fn above(side: Face) -> Face {
    match side {
        Face::U => Face::B,
        Face::D => Face::F,
        _ => Face::U,
    }
}

/// Colour of the centre on `side` in the return grip.
pub fn centre(draft: &Snapshot, side: Face) -> Face {
    draft.cells()[9 * side.index() + 4].colour.expect("centres are locked")
}

/// "red side", which stays true however the cube is held.
pub fn side_name(draft: &Snapshot, side: Face) -> String {
    format!("{} side", colour(draft.scheme(), centre(draft, side)))
}

/// "white on top, green facing you"
pub fn grip(draft: &Snapshot) -> String {
    let name = |side| colour(draft.scheme(), centre(draft, side));
    format!("{} on top, {} facing you", name(Face::U), name(Face::F))
}

/// What to do with the whole cube to get this side in front. Each step names
/// where it starts, so it is also right for someone who jumped here.
pub fn regrip(draft: &Snapshot, side: Face) -> String {
    let name = |side| colour(draft.scheme(), centre(draft, side));
    let (this, over) = (name(side), name(above(side)));
    let (from, how) = match side {
        Face::F => return format!("Hold the cube with {over} on top and {this} facing you."),
        Face::R => (Face::F, "turn the whole cube a quarter to the left"),
        Face::B => (Face::R, "turn the whole cube a quarter to the left"),
        Face::L => (Face::B, "turn the whole cube a quarter to the left"),
        Face::U => (Face::F, "tip the top of the cube towards you"),
        Face::D => (Face::F, "tip the top of the cube away from you"),
    };
    format!("With {} in front, {how}. Now {this} faces you, with {over} on top.", name(from))
}

/// Almost straight at a side, with enough of its neighbours to stay solid.
pub fn look(side: Face) -> Vec2 {
    const ASIDE: f32 = -0.32;
    const RAISED: f32 = 0.30;
    const TIPPED: f32 = 1.18;
    match side {
        Face::F => Vec2::new(ASIDE, RAISED),
        Face::R => Vec2::new(ASIDE - FRAC_PI_2, RAISED),
        Face::B => Vec2::new(ASIDE - 2.0 * FRAC_PI_2, RAISED),
        Face::L => Vec2::new(ASIDE + FRAC_PI_2, RAISED),
        Face::U => Vec2::new(ASIDE / 2.0, TIPPED),
        Face::D => Vec2::new(ASIDE / 2.0, -TIPPED),
    }
}

/// The return grip, seen from the corner that shows three sides.
pub fn overview() -> Vec2 {
    View::RIGHT
}

/// Directions of increasing column and row, as seen from outside.
fn axes(side: Face) -> (Face, Face) {
    use Face::*;
    match side {
        U => (R, F),
        R => (B, D),
        F => (R, D),
        D => (R, B),
        L => (F, D),
        B => (L, D),
    }
}

/// Place in the 54 stickers of the tile on `side` of the piece in `cell`.
pub fn sticker_index(side: Face, cell: Vec3i) -> usize {
    let along = |direction: Face| {
        (1 + direction.sign() * cell[direction.axis().index()]) as usize // 0 to 2
    };
    let (right, down) = axes(side);
    9 * side.index() + 3 * along(down) + along(right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use acquisition::{Draft, Scheme, hold};
    use cube::{Cube, parse_sequence};

    #[test]
    fn tiles_and_stickers_agree_on_an_asymmetric_cube_in_every_hold() {
        let turns = parse_sequence("R U2 F' L D B2 M x").unwrap();
        for top in Face::ALL {
            for front in Face::ALL {
                let Ok(grip) = hold(top, front) else { continue };
                let cube = Cube::from_sequence(&turns).reoriented(&grip);
                let stickers = cube.facelets();
                for piece in cube.cubies() {
                    let cell = piece.position();
                    for side in Face::ALL {
                        if cell[side.axis().index()] == side.sign() {
                            let index = sticker_index(side, cell);
                            assert_eq!(stickers[index], piece.color_towards(side), "{index}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_prompt_reads_the_grid_the_right_way_up() {
        // Acquisition derives the same view independently. No grid may need a
        // correction when the learner follows the prompt.
        for top in Face::ALL {
            for front in Face::ALL {
                let Ok(grip) = hold(top, front) else { continue };
                let draft = Draft::new(Scheme::default(), grip);
                assert_eq!((centre(&draft, Face::U), centre(&draft, Face::F)), (top, front));
                for side in Face::ALL {
                    let view =
                        draft.view(centre(&draft, above(side)), centre(&draft, side)).unwrap();
                    assert_eq!((view.face(), view.clockwise()), (side, 0));
                }
            }
        }
    }

    #[test]
    fn prompts_name_the_actual_colours() {
        let labels = ["blue", "red", "white", "green", "orange", "black"].map(String::from);
        let draft = Draft::new(Scheme::new(labels).unwrap(), hold(Face::B, Face::U).unwrap());
        assert_eq!(grip(&draft), "black on top, blue facing you");
        assert_eq!(side_name(&draft, Face::D), "white side");
        let bottom = regrip(&draft, Face::D);
        assert!(bottom.contains("white faces you, with blue on top"), "{bottom}");
    }
}
