//! Integer geometry. The frame is right-handed: +x is R, +y is U, +z is F.

pub type Vec3i = [i8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// The six faces, in the order the solver uses (URFDLB).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Face {
    U,
    R,
    F,
    D,
    L,
    B,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::U, Face::R, Face::F, Face::D, Face::L, Face::B];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn normal(self) -> Vec3i {
        match self {
            Face::U => [0, 1, 0],
            Face::R => [1, 0, 0],
            Face::F => [0, 0, 1],
            Face::D => [0, -1, 0],
            Face::L => [-1, 0, 0],
            Face::B => [0, 0, -1],
        }
    }

    /// The face a unit axis vector points at. Panics on anything else.
    pub fn from_normal(n: Vec3i) -> Face {
        *Face::ALL.iter().find(|f| f.normal() == n).expect("normal must be a unit axis vector")
    }

    pub const fn axis(self) -> Axis {
        match self {
            Face::U | Face::D => Axis::Y,
            Face::R | Face::L => Axis::X,
            Face::F | Face::B => Axis::Z,
        }
    }

    /// +1 for U, R and F; -1 for D, L and B.
    pub const fn sign(self) -> i8 {
        match self {
            Face::U | Face::R | Face::F => 1,
            _ => -1,
        }
    }

    pub const fn letter(self) -> char {
        match self {
            Face::U => 'U',
            Face::R => 'R',
            Face::F => 'F',
            Face::D => 'D',
            Face::L => 'L',
            Face::B => 'B',
        }
    }

    /// Name of the colour this face has on a solved cube (western scheme).
    pub const fn color_name(self) -> &'static str {
        match self {
            Face::U => "white",
            Face::R => "red",
            Face::F => "green",
            Face::D => "yellow",
            Face::L => "orange",
            Face::B => "blue",
        }
    }
}

/// The cell touched by all the given faces, for example `[U, R]` for an edge.
pub fn cell_of(faces: &[Face]) -> Vec3i {
    std::array::from_fn(|k| faces.iter().map(|f| f.normal()[k]).sum())
}

/// One of the 24 rotations of the cube, as a row-major integer matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rot(pub [[i8; 3]; 3]);

impl Rot {
    pub const IDENTITY: Rot = Rot([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);

    /// Rotation by `quarters` × 90° about +`axis`, following the right-hand rule.
    pub fn quarter_turns(axis: Axis, quarters: i8) -> Rot {
        let (s, c) = match quarters.rem_euclid(4) {
            0 => (0, 1),
            1 => (1, 0),
            2 => (0, -1),
            _ => (-1, 0),
        };
        Rot(match axis {
            Axis::X => [[1, 0, 0], [0, c, -s], [0, s, c]],
            Axis::Y => [[c, 0, s], [0, 1, 0], [-s, 0, c]],
            Axis::Z => [[c, -s, 0], [s, c, 0], [0, 0, 1]],
        })
    }

    pub fn apply(&self, v: Vec3i) -> Vec3i {
        std::array::from_fn(|r| (0..3).map(|c| self.0[r][c] * v[c]).sum())
    }

    /// The matrix product `self · rhs`: `rhs` acts first, then `self`.
    pub fn after(&self, rhs: &Rot) -> Rot {
        Rot(std::array::from_fn(|r| {
            std::array::from_fn(|c| (0..3).map(|k| self.0[r][k] * rhs.0[k][c]).sum())
        }))
    }

    pub fn inverse(&self) -> Rot {
        Rot(std::array::from_fn(|r| std::array::from_fn(|c| self.0[c][r])))
    }

    pub fn apply_face(&self, face: Face) -> Face {
        Face::from_normal(self.apply(face.normal()))
    }
}
