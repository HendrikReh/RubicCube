//! The cube as 26 rigid bodies in space.

use crate::geometry::{Face, Rot, Vec3i, cell_of};
use crate::turn::Turn;

/// One small cube. Its stickers are on the faces its home cell touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cubie {
    home: Vec3i,
    rot: Rot,
}

impl Cubie {
    pub fn home(&self) -> Vec3i {
        self.home
    }
    pub fn rotation(&self) -> &Rot {
        &self.rot
    }

    pub fn position(&self) -> Vec3i {
        self.rot.apply(self.home)
    }

    /// Colour (named by home face) of the side now pointing towards `direction`.
    pub fn color_towards(&self, direction: Face) -> Face {
        self.rot.inverse().apply_face(direction)
    }

    /// Where the side of the given colour points now.
    pub fn direction_of(&self, color: Face) -> Face {
        self.rot.apply_face(color)
    }

    pub(crate) fn apply(&mut self, turn: Turn) {
        if turn.contains_layer(self.position()[turn.axis().index()]) {
            self.rot = turn.rotation().after(&self.rot);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cube {
    /// Always in the same order, so an index identifies a piece for good.
    cubies: [Cubie; 26],
}

impl Default for Cube {
    fn default() -> Self {
        Cube::solved()
    }
}

impl Cube {
    /// Stable rendering order, including after relabelling the cube.
    pub fn cubies(&self) -> &[Cubie; 26] {
        &self.cubies
    }

    pub fn solved() -> Cube {
        let mut cubies = Vec::with_capacity(26);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if [x, y, z] != [0, 0, 0] {
                        cubies.push(Cubie { home: [x, y, z], rot: Rot::IDENTITY });
                    }
                }
            }
        }
        Cube { cubies: cubies.try_into().expect("26 cubies") }
    }

    pub fn from_sequence(turns: &[Turn]) -> Cube {
        let mut cube = Cube::solved();
        cube.apply_all(turns);
        cube
    }

    pub fn apply(&mut self, turn: Turn) {
        for cubie in &mut self.cubies {
            cubie.apply(turn);
        }
    }

    pub fn apply_all(&mut self, turns: &[Turn]) {
        for &turn in turns {
            self.apply(turn);
        }
    }

    pub fn cubie_at(&self, position: Vec3i) -> Option<&Cubie> {
        self.cubies.iter().find(|c| c.position() == position)
    }

    pub(crate) fn at(&self, position: Vec3i) -> &Cubie {
        self.cubie_at(position).expect("every non-core cell holds a cubie")
    }

    /// The piece carrying exactly these colours.
    pub fn piece(&self, colors: &[Face]) -> Option<&Cubie> {
        let home = cell_of(colors)?;
        self.cubies.iter().find(|c| c.home == home)
    }

    pub(crate) fn known_piece(&self, colors: &[Face]) -> &Cubie {
        self.piece(colors).expect("colours name a physical piece")
    }

    /// Colour of the centre now on `face`.
    pub fn center_color(&self, face: Face) -> Face {
        self.at(face.normal()).color_towards(face)
    }

    /// Which way the centre of the given colour points now.
    pub fn center_direction(&self, color: Face) -> Face {
        self.known_piece(&[color]).direction_of(color)
    }

    /// Colour (named by home face) of every facelet. Faces are in URFDLB order,
    /// each read row by row as seen from outside in the usual unfolded net.
    pub fn facelets(&self) -> [Face; 54] {
        std::array::from_fn(|i| self.sticker(Face::ALL[i / 9], (i % 9) / 3, i % 3))
    }

    pub fn facelet(&self, face: Face, row: usize, col: usize) -> Option<Face> {
        (row < 3 && col < 3).then(|| self.sticker(face, row, col))
    }

    fn sticker(&self, face: Face, row: usize, col: usize) -> Face {
        // Directions of increasing column and row for each face of the net.
        let (right, down): (Vec3i, Vec3i) = match face {
            Face::U => ([1, 0, 0], [0, 0, 1]),
            Face::R => ([0, 0, -1], [0, -1, 0]),
            Face::F => ([1, 0, 0], [0, -1, 0]),
            Face::D => ([1, 0, 0], [0, 0, -1]),
            Face::L => ([0, 0, 1], [0, -1, 0]),
            Face::B => ([-1, 0, 0], [0, -1, 0]),
        };
        let n = face.normal();
        let (r, c) = (row as i8 - 1, col as i8 - 1);
        let cell = std::array::from_fn(|k| n[k] + right[k] * c + down[k] * r);
        self.at(cell).color_towards(face)
    }

    /// Solved in any orientation: every face shows a single colour.
    pub fn is_solved(&self) -> bool {
        self.facelets().as_chunks::<9>().0.iter().all(|face| face.iter().all(|&c| c == face[4]))
    }

    /// How the centres, and with them the whole cube, are rotated from home.
    pub fn orientation(&self) -> Rot {
        let [x, y, z] = [Face::R, Face::U, Face::F].map(|f| self.center_direction(f).normal());
        Rot::try_from(std::array::from_fn(|r| [x[r], y[r], z[r]]))
            .expect("legal turns preserve the centre frame")
    }

    /// The whole cube turned by `by`, as if picked up and put down again.
    pub fn reoriented(&self, by: &Rot) -> Cube {
        let mut cube = self.clone();
        for cubie in &mut cube.cubies {
            cubie.rot = by.after(&cubie.rot);
        }
        cube
    }

    /// The same position turned so that every centre is at home.
    pub fn normalized(&self) -> Cube {
        self.reoriented(&self.orientation().inverse())
    }

    /// The position relabelled by a rotation: `by · self · by⁻¹`.
    pub fn conjugated(&self, by: &Rot) -> Cube {
        let undo = by.inverse();
        let mut cube = self.clone();
        for cubie in &mut cube.cubies {
            cubie.home = by.apply(cubie.home);
            cubie.rot = by.after(&cubie.rot).after(&undo);
        }
        cube.cubies.sort_unstable_by_key(Cubie::home);
        cube
    }
}

impl std::fmt::Display for Cube {
    /// The unfolded net, for debugging and tests.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let row = |face, r: usize| -> String {
            (0..3).map(|c| self.sticker(face, r, c).letter()).collect()
        };
        for r in 0..3 {
            writeln!(f, "    {}", row(Face::U, r))?;
        }
        for r in 0..3 {
            let middle = [Face::L, Face::F, Face::R, Face::B].map(|face| row(face, r));
            writeln!(f, "{}", middle.join(" "))?;
        }
        for r in 0..3 {
            writeln!(f, "    {}", row(Face::D, r))?;
        }
        Ok(())
    }
}
