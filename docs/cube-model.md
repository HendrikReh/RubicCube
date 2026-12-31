# Cube coordinates and reachability

The [spatial model](../crates/cube/src/spatial.rs) names each of 26 pieces by
its home cell. Each coordinate is −1, 0 or 1. The core is absent. The positive
axes point right, up and towards the front. A cubie's rotation maps its home
cell and sticker normals to their current directions.

## Legal operations

Start with `Cube::solved()` or `Cube::from_sequence`. Use `apply` or `apply_all`
to change the cube. Rendering reads `cubies()`, `home()` and `rotation()`.
The slice stays in lexicographic home order, even after conjugation.
Queries for a missing piece, invalid cell, facelet or normal return `None`.
A valid rotation has three signed unit rows. The third is the cross product
of the first two, excluding reflections. `Rot::try_from` checks this before
exposing a matrix to the engine.

[Turns](../crates/cube/src/turn.rs) use a positive-axis right-hand convention.
R is −1 about X. A layer mask identifies coordinates −1, 0 and +1 from the
low bit upwards. The six contiguous sets correspond to the two outer layers,
middle layer, two wide moves and whole cube. A disconnected pair of outer
layers takes two moves. Both signs of a half turn give the same logical turn.
The renderer keeps the sign of a drag for its settling animation.
A multiple of four quarter turns gives no turn.

```rust
use cube::{Axis, Cube, CubieCube, Layers, Turn, parse_sequence};
let wide = Layers::try_from(0b110).unwrap();
assert_eq!(Turn::new(Axis::X, wide, -2).unwrap().to_string(), "Rw2");
let held = Cube::from_sequence(&parse_sequence("M x Rw U2").unwrap());
assert_eq!(CubieCube::from_cube(&held), CubieCube::from_cube(&held.normalized()));
```

The renderer and the search engine read the same legal spatial position.
Only the compact conversion removes the centre frame.

```mermaid
flowchart LR
    Notation -->|Parse| Turn
    Gesture -->|Valid release| Turn
    Grid[54 home colours] -->|Check pieces and reachability| Cube
    Turn -->|Apply| Cube[Spatial cube]
    Cube -->|Read piece transforms| Renderer
    Cube -->|Normalise centres| Compact[Compact coordinates]
    Parts[Permutation and orientation arrays] -->|Validate| Compact
    Compact --> Search
```

## Importing physical stickers

Use `Cube::from_facelets(&stickers)` after mapping the six physical colours to
`Face` identities. Each identity names a **home colour** throughout the scan,
even if the learner changes their grip. Keep uncertain colours and incomplete
edits in the acquisition layer. The engine accepts only typed face identities.

Supply exactly 54 stickers in **U R F D L B** order. Look straight at the
outside of each face. Read left to right, then top to bottom. Hold the
neighbour in the last column above the face. The back is seen from behind.

| Face | Outward | Right | Down | Top neighbour |
| --- | --- | --- | --- | --- |
| U | +Y | +X | +Z | B |
| R | +X | −Z | −Y | U |
| F | +Z | +X | −Y | U |
| D | −Y | +X | −Z | F |
| L | −X | +Z | −Y | U |
| B | −Z | −X | −Y | U |

For zero-based row and column, the offset is `9 * face.index() + 3 * row + column`.
Its spatial cell is outward + (column − 1) × right + (row − 1) × down.
For example, the upper front right corner occupies offsets 8, 9 and 20.
The centres at offsets 4, 13, 22, 31, 40 and 49 must describe one of the
24 proper rotations. A 180° roll around the front axis keeps F in front,
places D on top and moves R to the left.

The [constructor](../crates/cube/src/spatial/facelets.rs) reads the slots
in the fixed centre frame while projecting their sticker offsets into the
original grids. Each sticker fixes one signed row in the piece rotation.
For an edge, the cross product supplies the third row. A reflected corner
cannot form a proper rotation. Once every piece appears exactly once,
the compact validator checks the orientation sums and permutation parity.
The constructor restores the hold and compares every sticker before returning.

`FaceletError` distinguishes a wrong length, an overrepresented home colour,
inconsistent centres, an impossible or duplicate piece, unreachable compact
coordinates and a failed final comparison. Offsets refer to the supplied
grids. For global errors they identify pieces with nonzero orientation or
a displaced position. The actual transcription mistake may lie elsewhere.
For example, if two edges are flipped and one is entered as unflipped,
the remaining visible flip is on the correctly entered edge. Never use
these offsets alone to repair a grid. A legal scramble can also be wrong,
so compare the model with the real cube before starting a lesson.

A plain centre does not show rotation about its own normal. The importer
assigns it the frame rotation. Compare `facelets()`, `orientation()` and
`CubieCube::from_cube` for round trips. Raw `Cube` equality includes hidden
centre spin. The [fixed grids](../crates/cube/tests/facelets.rs) and
[generated checks](testing.md#physical-sticker-import) exercise this boundary.

## Compact coordinates

[Compact conversion](../crates/cube/src/cubie.rs) first returns the six centres
to their home directions. This matters for slices, wide turns and rotations.
Permutation arrays give the piece at each slot. The first face in the slot
defines the reference sticker. The orientation gives the index where the
piece's first sticker now sits.

| Pieces | Slot order |
| --- | --- |
| Corners | URF UFL ULB UBR DFR DLF DBL DRB |
| Edges | UR UF UL UB DR DF DL DB FR FL BL BR |

`CubieCube::try_from_parts` requires each piece exactly once. Corner twists
range from 0 to 2 with sum divisible by three. Edge flips are 0 or 1 with
even sum. The two permutations must have the same parity. The search builds
partial coordinate tables privately. Their representatives never become
public cube inputs. [Boundary tests](../crates/cube/tests/boundaries.rs)
check the constraints and enumerate all 19,683 ternary matrices.

## Counting moves

`cube::move_count` counts R, R2, M and Rw as one each. The rotations x, y and z
cost zero. This agrees with slice-turn metric (STM) on these moves.
Half-turn metric (HTM) counts a middle slice as two outer face turns up to
reorientation. Quarter-turn metric (QTM) also charges two for R2.
Playback, recorded scores and the benchmark use the app convention.
