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

    /// The face a unit axis vector points at.
    pub fn from_normal(n: Vec3i) -> Option<Face> {
        Face::ALL.into_iter().find(|f| f.normal() == n)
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
pub fn cell_of(faces: &[Face]) -> Option<Vec3i> {
    if !(1..=3).contains(&faces.len()) {
        return None;
    }
    let mut cell = [0; 3];
    for face in faces {
        let c = &mut cell[face.axis().index()];
        if *c != 0 {
            return None;
        }
        *c = face.sign();
    }
    Some(cell)
}

pub(crate) fn known_cell(faces: &[Face]) -> Vec3i {
    cell_of(faces).expect("one face per axis for a physical piece")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidRotation;
impl std::fmt::Display for InvalidRotation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("expected a right-handed signed permutation matrix")
    }
}
impl std::error::Error for InvalidRotation {}

/// Cross product of two unit normals.
pub(crate) fn cross(a: Vec3i, b: Vec3i) -> Vec3i {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// One of the 24 rotations of the cube, as a row-major integer matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rot([[i8; 3]; 3]);

impl TryFrom<[Vec3i; 3]> for Rot {
    type Error = InvalidRotation;

    fn try_from(rows: [Vec3i; 3]) -> Result<Self, Self::Error> {
        // Unit rows first, so even extreme input cannot overflow the cross product.
        if rows.iter().any(|&v| Face::from_normal(v).is_none()) {
            return Err(InvalidRotation);
        }
        let [a, b, c] = rows;
        if cross(a, b) != c {
            return Err(InvalidRotation);
        }
        Ok(Self(rows))
    }
}

impl Rot {
    pub const IDENTITY: Rot = Rot([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);

    pub fn rows(&self) -> &[Vec3i; 3] {
        &self.0
    }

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

    pub(crate) fn apply(&self, v: Vec3i) -> Vec3i {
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
        Face::from_normal(self.apply(face.normal())).expect("rotations preserve unit normals")
    }
}
