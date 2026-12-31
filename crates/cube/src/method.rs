//! The layer-by-layer method, one explained step at a time.
//!
//! This is a solver that works the way a person does. It is not short, but every
//! step has a reason, names the piece it is about and uses one of a handful of
//! sequences worth remembering. The cube is held with yellow on top throughout.

use crate::geometry::{Axis, Face, Face::*, Rot, Vec3i, known_cell as cell_of};
use crate::spatial::{Cube, Cubie};
use crate::turn::{Layers, Turn, parse_sequence};
use crate::{Cancellation, SolveError};

const WHITE: Face = U;
const YELLOW: Face = D;

/// The four side colours in the order they follow each other around the cube.
const SIDES: [Face; 4] = [F, R, B, L];
/// Neighbouring side colours: the middle edges and, with white or yellow, the
/// corners.
const PAIRS: [[Face; 2]; 4] = [[F, R], [R, B], [B, L], [L, F]];

pub const CORNER_TRIGGER: &str = "R U R' U'";
pub const EDGE_TO_RIGHT: &str = "U R U' R' U' F' U F";
pub const EDGE_TO_LEFT: &str = "U' L' U L U F U' F'";
pub const YELLOW_CROSS: &str = "F R U R' U' F'";
pub const SWAP_EDGES: &str = "R U R' U R U2 R' U";
pub const CYCLE_CORNERS: &str = "U R U' L' U R' U' L";
pub const TWIST_CORNER: &str = "R' D' R D";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    WhiteCross,
    WhiteCorners,
    MiddleEdges,
    YellowCross,
    YellowEdges,
    PlaceCorners,
    TwistCorners,
}

impl Stage {
    pub const ALL: [Stage; 7] = [
        Stage::WhiteCross,
        Stage::WhiteCorners,
        Stage::MiddleEdges,
        Stage::YellowCross,
        Stage::YellowEdges,
        Stage::PlaceCorners,
        Stage::TwistCorners,
    ];

    pub const fn number(self) -> usize {
        self as usize + 1
    }

    pub const fn title(self) -> &'static str {
        match self {
            Stage::WhiteCross => "White cross",
            Stage::WhiteCorners => "White corners",
            Stage::MiddleEdges => "Middle layer",
            Stage::YellowCross => "Yellow cross",
            Stage::YellowEdges => "Yellow edges",
            Stage::PlaceCorners => "Place the corners",
            Stage::TwistCorners => "Twist the corners",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub stage: Stage,
    /// What to do and why, in a sentence or two.
    pub text: String,
    /// Home cells of the pieces this step is about.
    pub focus: Vec<Vec3i>,
    /// Whole-cube rotations, if any, come first.
    pub turns: Vec<Turn>,
}

/// Every step from the given position to the solved cube.
pub fn plan(cube: &Cube, cancel: &Cancellation) -> Result<Vec<Step>, SolveError> {
    cancel.check()?;
    let mut planner = Planner { cube: cube.clone(), steps: Vec::new() };
    if cube.is_solved() {
        return Ok(Vec::new());
    }
    planner.hold_yellow_up();
    if let Some(turn_cube) = twisting_from(&planner.cube) {
        if let Some(turn) = whole(turn_cube) {
            let text = "Hold the cube the way you did when you started twisting the corners.";
            planner.push(Stage::TwistCorners, text, &[], [turn]);
        }
        planner.run(Stage::TwistCorners, cancel)?;
    } else {
        for stage in Stage::ALL {
            planner.run(stage, cancel)?;
        }
    }
    cancel.check()?;
    validate_plan(cube, &planner.steps)?;
    cancel.check()?;
    Ok(planner.steps)
}

/// Check the structure of the lesson and replay every step in the requested frame.
pub fn validate_plan(cube: &Cube, steps: &[Step]) -> Result<(), SolveError> {
    let mut trial = cube.clone();
    let mut previous = None;
    for step in steps {
        if step.turns.is_empty()
            || step.text.trim().is_empty()
            || step.focus.iter().any(|&cell| cube.cubie_at(cell).is_none())
            || step.turns.iter().skip_while(|t| t.is_whole_cube()).any(|t| t.is_whole_cube())
            || previous.is_some_and(|s| s > step.stage)
            || match previous {
                None => current_stage(&trial) != Some(step.stage),
                // A twisting round can temporarily disturb earlier layers. Within a
                // stage use the planner's own completion test, not the first gap.
                Some(stage) if stage == step.stage => is_done(&yellow_up(&trial), stage),
                // Building the layers can pass a position that looks like a twist
                // in progress. The plan has chosen its way by then.
                Some(_) => first_gap(&yellow_up(&trial)) != Some(step.stage),
            }
        {
            return Err(SolveError::InvalidPlan);
        }
        trial.apply_all(&step.turns);
        previous = Some(step.stage);
    }
    if !trial.is_solved() {
        return Err(SolveError::InvalidPlan);
    }
    Ok(())
}

/// The first stage that still needs work, or `None` for a solved cube.
pub fn current_stage(cube: &Cube) -> Option<Stage> {
    let cube = yellow_up(cube);
    if twisting_from(&cube).is_some() {
        return Some(Stage::TwistCorners);
    }
    first_gap(&cube)
}

fn first_gap(cube: &Cube) -> Option<Stage> {
    Stage::ALL.into_iter().find(|&stage| !is_done(cube, stage))
}

/// Recognises a cube in the middle of the last stage.
///
/// While the corners are being twisted the lower layers are mixed up, and going
/// by them alone the whole solve would start over. But every round of
/// [`TWIST_CORNER`] does the same to them, so doing the missing rounds to six
/// must bring them back. Returns how to hold the cube, as for [`whole`].
fn twisting_from(cube: &Cube) -> Option<i8> {
    let lower_layers = [Stage::WhiteCross, Stage::WhiteCorners, Stage::MiddleEdges];
    if lower_layers.iter().all(|&stage| is_done(cube, stage)) {
        return None;
    }
    let twist = sequence(TWIST_CORNER);
    [0, 1, -1, 2].into_iter().find(|&turn_cube| {
        let mut trial = cube.reoriented(&Rot::quarter_turns(Axis::Y, -turn_cube));
        (1..6).any(|_| {
            trial.apply_all(&twist);
            lower_layers.iter().all(|&stage| is_done(&trial, stage))
                && (0..4).any(|quarters| {
                    let mut lined_up = trial.clone();
                    lined_up.apply_all(top(quarters).as_slice());
                    [Stage::YellowCross, Stage::YellowEdges, Stage::PlaceCorners]
                        .iter()
                        .all(|&stage| is_done(&lined_up, stage))
                })
        })
    })
}

/// The cube picked up and put down with yellow on top.
pub fn yellow_up(cube: &Cube) -> Cube {
    match turn_to_yellow_up(cube) {
        Some(turn) => cube.reoriented(&turn.rotation()),
        None => cube.clone(),
    }
}

/// A random position in which `stage` is the next one to work on.
pub fn practice_position(
    stage: Stage,
    mut random_cube: impl FnMut() -> Result<Cube, SolveError>,
    cancel: &Cancellation,
) -> Result<Cube, SolveError> {
    // A caller can keep returning the same unsuitable position. Bound retries.
    for _ in 0..128 {
        cancel.check()?;
        let mut planner = Planner { cube: yellow_up(&random_cube()?), steps: Vec::new() };
        for earlier in Stage::ALL.into_iter().take_while(|&s| s < stage) {
            planner.run(earlier, cancel)?;
        }
        cancel.check()?;
        if current_stage(&planner.cube) == Some(stage) {
            return Ok(planner.cube);
        }
    }
    Err(SolveError::Exhausted)
}

fn turn_to_yellow_up(cube: &Cube) -> Option<Turn> {
    let yellow = cube.center_direction(YELLOW);
    if yellow == U {
        return None;
    }
    let ways = [(Axis::Z, 2), (Axis::X, 1), (Axis::X, -1), (Axis::Z, 1), (Axis::Z, -1)];
    ways.into_iter()
        .filter_map(|(axis, quarters)| Turn::new(axis, Layers::All, quarters))
        .find(|turn| turn.rotation().apply_face(yellow) == U)
}

fn is_done(cube: &Cube, stage: Stage) -> bool {
    let up = |colors: &[Face]| cube.known_piece(colors).direction_of(YELLOW) == U;
    match stage {
        Stage::WhiteCross => SIDES.iter().all(|&s| is_home(cube, &[WHITE, s])),
        Stage::WhiteCorners => PAIRS.iter().all(|&[a, b]| is_home(cube, &[WHITE, a, b])),
        Stage::MiddleEdges => PAIRS.iter().all(|pair| is_home(cube, pair)),
        Stage::YellowCross => SIDES.iter().all(|&s| up(&[YELLOW, s])),
        Stage::YellowEdges => SIDES.iter().all(|&s| is_home(cube, &[YELLOW, s])),
        Stage::PlaceCorners => PAIRS.iter().all(|&[a, b]| is_placed(cube, &[YELLOW, a, b])),
        Stage::TwistCorners => PAIRS.iter().all(|&[a, b]| is_home(cube, &[YELLOW, a, b])),
    }
}

/// Every side of the piece matches the centre next to it.
fn is_home(cube: &Cube, colors: &[Face]) -> bool {
    let piece = cube.known_piece(colors);
    colors.iter().all(|&c| piece.direction_of(c) == cube.center_direction(c))
}

/// The piece is in its slot, though perhaps twisted.
fn is_placed(cube: &Cube, colors: &[Face]) -> bool {
    let slot: Vec<Face> = colors.iter().map(|&c| cube.center_direction(c)).collect();
    cube.known_piece(colors).position() == cell_of(&slot)
}

/// The top layer turned clockwise by `quarters`, if that is a turn at all.
fn top(quarters: i8) -> Option<Turn> {
    Turn::face(U, quarters)
}

/// The whole cube turned the way `top` turns the top layer.
fn whole(quarters: i8) -> Option<Turn> {
    Turn::new(Axis::Y, Layers::All, -quarters)
}

/// How often to turn clockwise (seen from the top) for `done` to hold,
/// preferring the shortest way.
fn quarters_until(done: impl Fn(&Rot) -> bool) -> Option<i8> {
    [0, 1, -1, 2].into_iter().find(|&q| done(&Rot::quarter_turns(Axis::Y, -q)))
}

fn sequence(s: &str) -> Vec<Turn> {
    parse_sequence(s).expect("built-in sequences are valid")
}

fn piece_name(colors: &[Face]) -> String {
    let names: Vec<_> = colors.iter().map(|c| c.color_name()).collect();
    names.join("-")
}

const FRONT_RIGHT_TOP: Vec3i = [1, 1, 1];

struct Planner {
    cube: Cube,
    steps: Vec<Step>,
}

impl Planner {
    fn push(
        &mut self,
        stage: Stage,
        text: impl Into<String>,
        pieces: &[&[Face]],
        turns: impl IntoIterator<Item = Turn>,
    ) {
        let turns: Vec<Turn> = turns.into_iter().collect();
        self.cube.apply_all(&turns);
        let focus = pieces.iter().map(|colors| cell_of(colors)).collect();
        self.steps.push(Step { stage, text: text.into(), focus, turns });
    }

    fn hold_yellow_up(&mut self) {
        if let Some(turn) = turn_to_yellow_up(&self.cube) {
            let stage = current_stage(&self.cube).unwrap_or(Stage::TwistCorners);
            let text = "Hold the cube with the yellow centre on top and white underneath.";
            self.push(stage, text, &[&[YELLOW]], [turn]);
        }
    }

    fn run(&mut self, stage: Stage, cancel: &Cancellation) -> Result<(), SolveError> {
        // Each round makes progress; the bound only guards against a mistake.
        for _ in 0..40 {
            cancel.check()?;
            if is_done(&self.cube, stage) {
                return Ok(());
            }
            match stage {
                Stage::WhiteCross => self.white_cross(cancel)?,
                Stage::WhiteCorners => self.white_corner(),
                Stage::MiddleEdges => self.middle_edge(),
                Stage::YellowCross => self.yellow_cross(),
                Stage::YellowEdges => self.yellow_edges(),
                Stage::PlaceCorners => self.place_corners(),
                Stage::TwistCorners => self.twist_corners(),
            }
        }
        Err(SolveError::Exhausted)
    }

    /// Turns the whole cube so that the slot between two centres is in front on
    /// the right.
    fn slot_to_front_right(&self, pair: &[Face; 2]) -> i8 {
        let slot = pair.map(|c| self.cube.center_direction(c));
        quarters_until(|r| cell_of(&slot.map(|f| r.apply_face(f))) == [1, 0, 1])
            .expect("side slots go around the vertical axis")
    }

    // --- 1. White cross ------------------------------------------------------

    /// Collect the white edges around the yellow centre, then drop them down.
    fn white_cross(&mut self, cancel: &Cancellation) -> Result<(), SolveError> {
        let raised = |cube: &Cube, side| cube.known_piece(&[WHITE, side]).direction_of(WHITE) == U;
        let waiting = SIDES
            .into_iter()
            .find(|&s| !raised(&self.cube, s) && !is_home(&self.cube, &[WHITE, s]));
        if waiting.is_some() {
            return self.raise_white_edge(cancel);
        }

        let (side, to_centre) = SIDES
            .into_iter()
            .filter(|&s| raised(&self.cube, s))
            .map(|s| {
                let from = self.cube.known_piece(&[WHITE, s]).direction_of(s);
                let to = self.cube.center_direction(s);
                let quarters = quarters_until(|r| r.apply_face(from) == to);
                (s, quarters.expect("both are side faces"))
            })
            .min_by_key(|(_, q)| q.abs())
            .expect("an unfinished cross with nothing waiting has a raised edge");
        let centre = self.cube.center_direction(side);
        let turn_cube = quarters_until(|r| r.apply_face(centre) == F).expect("side face");

        let color = side.color_name();
        let text = if to_centre == 0 {
            format!(
                "The {color} side of this edge already meets the {color} centre. \
                 Turn that side twice to drop the edge into the white cross."
            )
        } else {
            format!(
                "Turn the top until the {color} side of the white-{color} edge meets the \
                 {color} centre. Then turn that side twice to drop it into the white cross."
            )
        };
        let turns = [whole(turn_cube), top(to_centre), Turn::face(F, 2)];
        self.push(Stage::WhiteCross, text, &[&[WHITE, side]], turns.into_iter().flatten());
        Ok(())
    }

    fn raise_white_edge(&mut self, cancel: &Cancellation) -> Result<(), SolveError> {
        let edges = SIDES.map(|s| *self.cube.known_piece(&[WHITE, s]));
        let centres = SIDES.map(|s| self.cube.center_direction(s));
        let settled = |edges: &[Cubie; 4]| -> [bool; 4] {
            std::array::from_fn(|i| match edges[i].direction_of(WHITE) {
                U => true,
                D => edges[i].direction_of(SIDES[i]) == centres[i],
                _ => false,
            })
        };
        let before = settled(&edges);
        let goal = |edges: &[Cubie; 4]| {
            let now = settled(edges);
            (0..4).all(|i| now[i] || !before[i]) && now != before
        };
        let mut path = Vec::new();
        for depth in 1..=7 {
            if search_edges(&edges, depth, &goal, &mut path, cancel)? {
                break;
            }
        }
        if path.is_empty() {
            return Err(SolveError::Exhausted);
        }

        let mut after = edges;
        for turn in &path {
            after.iter_mut().for_each(|e| e.apply(*turn));
        }
        let now = settled(&after);
        let side = SIDES[(0..4).find(|&i| now[i] && !before[i]).expect("goal reached")];

        // Turn the whole cube first if that keeps the work on the visible sides.
        let hidden = |quarters: i8| {
            let rotation = Rot::quarter_turns(Axis::Y, -quarters);
            path.iter()
                .map(|t| t.rotated(&rotation))
                .filter(|t| t.axis() != Axis::Y && t.layers() == Layers::Negative)
                .count()
        };
        let turn_cube = [0, 1, -1, 2].into_iter().min_by_key(|&q| hidden(q)).unwrap_or(0);
        let rotation = Rot::quarter_turns(Axis::Y, -turn_cube);
        let turns: Vec<Turn> =
            whole(turn_cube).into_iter().chain(path.iter().map(|t| t.rotated(&rotation))).collect();

        let color = side.color_name();
        let text = if after.iter().zip(SIDES).any(|(e, s)| s == side && e.direction_of(WHITE) == U)
        {
            format!(
                "Bring the white-{color} edge up beside the yellow centre, \
                 with its white side on top."
            )
        } else {
            format!("Bring the white-{color} edge straight to its place next to the white centre.")
        };
        self.push(Stage::WhiteCross, text, &[&[WHITE, side]], turns);
        Ok(())
    }

    // --- 2. White corners ----------------------------------------------------

    fn white_corner(&mut self) {
        let stage = Stage::WhiteCorners;
        let unsolved = PAIRS.into_iter().filter(|&[a, b]| !is_home(&self.cube, &[WHITE, a, b]));

        let on_top = unsolved
            .clone()
            .filter(|&[a, b]| self.cube.known_piece(&[WHITE, a, b]).position()[1] == 1)
            .map(|pair| {
                let turn_cube = self.slot_to_front_right(&pair);
                let turned = Rot::quarter_turns(Axis::Y, -turn_cube);
                let position =
                    turned.apply(self.cube.known_piece(&[WHITE, pair[0], pair[1]]).position());
                let turn_top = quarters_until(|r| r.apply(position) == FRONT_RIGHT_TOP)
                    .expect("top corners go around the vertical axis");
                (pair, turn_cube, turn_top)
            })
            .min_by_key(|(_, c, t)| 2 * t.abs() + c.abs());

        if let Some((pair, turn_cube, turn_top)) = on_top {
            let [a, b] = pair;
            let colors = [WHITE, a, b];
            let (name, gap) = (piece_name(&colors), [a.color_name(), b.color_name()]);
            let setup = [whole(turn_cube), top(turn_top)];
            let above = if turn_top == 0 {
                "It already sits right above that gap."
            } else {
                "Turn the top until it sits right above that gap."
            };
            let text = format!(
                "The {name} corner belongs between the {} and {} centres. {above}",
                gap[0], gap[1]
            );
            if setup.iter().any(Option::is_some) {
                self.push(stage, text, &[&colors], setup.into_iter().flatten());
            }

            let trigger = sequence(CORNER_TRIGGER);
            let mut trial = self.cube.clone();
            let mut turns = Vec::new();
            for _ in 0..6 {
                trial.apply_all(&trigger);
                turns.extend(&trigger);
                if is_home(&trial, &colors) {
                    break;
                }
            }
            let rounds = turns.len() / trigger.len();
            let text = match rounds {
                1 => format!("{CORNER_TRIGGER} drops the corner in with white underneath."),
                n => format!(
                    "Repeat {CORNER_TRIGGER} until the corner drops in with white underneath. \
                     This one takes {n} rounds."
                ),
            };
            self.push(stage, text, &[&colors], turns);
            return;
        }

        let pair = unsolved
            .min_by_key(|pair| self.slot_to_front_right(pair).abs())
            .expect("the stage is not done");
        let turn_cube = self.slot_to_front_right(&pair);
        let slot = self.cube.at({
            let [a, b] = pair.map(|c| self.cube.center_direction(c));
            cell_of(&[D, a, b])
        });
        let stuck = *slot;
        let text = format!(
            "This white corner is in the bottom layer, but in the wrong place or twisted. \
             Do {CORNER_TRIGGER} once to lift it to the top."
        );
        let turns = whole(turn_cube).into_iter().chain(sequence(CORNER_TRIGGER));
        self.push(stage, text, &[], turns);
        self.steps.last_mut().expect("just pushed").focus = vec![stuck.home()];
    }

    // --- 3. Middle layer -----------------------------------------------------

    fn middle_edge(&mut self) {
        let stage = Stage::MiddleEdges;
        let on_top = PAIRS
            .into_iter()
            .filter(|pair| self.cube.known_piece(pair).position()[1] == 1)
            .map(|pair| {
                let edge = self.cube.known_piece(&pair);
                let [side, above] =
                    if edge.direction_of(pair[0]) == U { [pair[1], pair[0]] } else { pair };
                let centre = self.cube.center_direction(side);
                let turn_cube = quarters_until(|r| r.apply_face(centre) == F).expect("side");
                let from = edge.direction_of(side);
                let turn_top = quarters_until(|r| r.apply_face(from) == centre).expect("side");
                (pair, side, above, turn_cube, turn_top)
            })
            .min_by_key(|(.., c, t)| 2 * t.abs() + c.abs());

        if let Some((pair, side, above, turn_cube, turn_top)) = on_top {
            let (side_name, above_name) = (side.color_name(), above.color_name());
            let setup = [whole(turn_cube), top(turn_top)];
            if setup.iter().any(Option::is_some) {
                let text = if turn_top == 0 {
                    format!(
                        "The {side_name} side of the {} edge meets the {side_name} centre. \
                         Look at it from the front.",
                        piece_name(&pair)
                    )
                } else {
                    format!(
                        "Turn the top until the {side_name} side of the {} edge meets the \
                         {side_name} centre.",
                        piece_name(&pair)
                    )
                };
                self.push(stage, text, &[&pair], setup.into_iter().flatten());
            }
            let to_right = self.cube.center_direction(above) == R;
            let (way, algorithm) =
                if to_right { ("right", EDGE_TO_RIGHT) } else { ("left", EDGE_TO_LEFT) };
            let text = format!(
                "The colour on top of this edge is {above_name}, and the {above_name} centre is \
                 on the {way}. This sequence sends the edge down to the {way}."
            );
            self.push(stage, text, &[&pair], sequence(algorithm));
            return;
        }

        let pair = PAIRS
            .into_iter()
            .filter(|pair| !is_home(&self.cube, pair))
            .min_by_key(|pair| self.slot_to_front_right(pair).abs())
            .expect("the stage is not done");
        let turn_cube = self.slot_to_front_right(&pair);
        let stuck = {
            let slot = pair.map(|c| self.cube.center_direction(c));
            self.cube.at(cell_of(&slot)).home()
        };
        let text = "Every edge on top has yellow on it, so one is stuck in the middle layer. \
                    The same sequence kicks it out to the top.";
        let turns = whole(turn_cube).into_iter().chain(sequence(EDGE_TO_RIGHT));
        self.push(stage, text, &[], turns);
        self.steps.last_mut().expect("just pushed").focus = vec![stuck];
    }

    // --- 4. Yellow cross -----------------------------------------------------

    fn yellow_cross(&mut self) {
        let stage = Stage::YellowCross;
        let edges = SIDES.map(|s| [YELLOW, s]);
        let focus: Vec<&[Face]> = edges.iter().map(|e| e.as_slice()).collect();
        let up: Vec<Face> = SIDES
            .into_iter()
            .map(|s| (s, self.cube.known_piece(&[YELLOW, s])))
            .filter(|(_, edge)| edge.direction_of(YELLOW) == U)
            .map(|(s, edge)| edge.direction_of(s))
            .collect();

        let (setup, setup_text, text) = match up[..] {
            [a, b] if a.axis() == b.axis() => (
                quarters_until(|r| r.apply_face(a).axis() == Axis::X),
                "Two yellow edges make a line. Turn the top until the line runs from left to \
                 right.",
                "With the line running from left to right, this sequence completes the cross.",
            ),
            [a, b] => (
                quarters_until(|r| cell_of(&[r.apply_face(a), r.apply_face(b)]) == [-1, 0, -1]),
                "Two yellow edges make a corner shape. Turn the top until they point to the back \
                 and to the left.",
                "From the corner shape, this sequence makes a line.",
            ),
            _ => (
                Some(0),
                "",
                "No edge shows yellow on top yet. Do this sequence from any side to get two of \
                 them.",
            ),
        };
        if let Some(turn) = setup.and_then(top) {
            self.push(stage, setup_text, &focus, [turn]);
        }
        self.push(stage, text, &focus, sequence(YELLOW_CROSS));
    }

    // --- 5. Yellow edges -----------------------------------------------------

    fn yellow_edges(&mut self) {
        let stage = Stage::YellowEdges;
        let edges = SIDES.map(|s| [YELLOW, s]);
        let focus: Vec<&[Face]> = edges.iter().map(|e| e.as_slice()).collect();
        // Side faces whose edge would match its centre after turning the top.
        let matching = |quarters: i8| -> Vec<Face> {
            let rotation = Rot::quarter_turns(Axis::Y, -quarters);
            SIDES
                .into_iter()
                .filter(|&s| {
                    let edge = self.cube.known_piece(&[YELLOW, s]).direction_of(s);
                    rotation.apply_face(edge) == self.cube.center_direction(s)
                })
                .map(|s| self.cube.center_direction(s))
                .collect()
        };
        let turn_top = [0, 1, -1, 2]
            .into_iter()
            .max_by_key(|&q| (matching(q).len(), -q.abs()))
            .expect("four candidates");
        let matched = matching(turn_top);

        if matched.len() == 4 {
            let text = "Turn the top until all four edges match the centres.";
            return self.push(stage, text, &focus, top(turn_top));
        }
        let adjacent = matched.len() == 2 && matched[0].axis() != matched[1].axis();
        let turn_cube = if adjacent {
            quarters_until(|r| {
                cell_of(&[r.apply_face(matched[0]), r.apply_face(matched[1])]) == [1, 0, -1]
            })
            .expect("neighbouring sides")
        } else {
            0
        };
        let setup = [whole(turn_cube), top(turn_top)];
        if setup.iter().any(Option::is_some) {
            let text = if adjacent {
                "Turn the top until two edges match their centres. Hold the cube so that those \
                 two are at the back and on the right."
            } else {
                "Turn the top until two edges match their centres. Here they are opposite each \
                 other."
            };
            self.push(stage, text, &focus, setup.into_iter().flatten());
        }
        let text = if adjacent {
            "This sequence swaps the edges in front and on the left, so all four match."
        } else {
            "The two matching edges are opposite each other. Do the sequence once from here and \
             they will end up side by side."
        };
        self.push(stage, text, &focus, sequence(SWAP_EDGES));
    }

    // --- 6. Place the corners ------------------------------------------------

    fn place_corners(&mut self) {
        let stage = Stage::PlaceCorners;
        let corners = PAIRS.map(|[a, b]| [YELLOW, a, b]);
        let focus: Vec<&[Face]> = corners.iter().map(|c| c.as_slice()).collect();
        let placed = corners.iter().find(|c| is_placed(&self.cube, *c));

        let Some(placed) = placed else {
            let text = "No corner is in its place yet. Do this sequence from any side and one \
                        will be.";
            return self.push(stage, text, &focus, sequence(CYCLE_CORNERS));
        };
        let position = self.cube.known_piece(placed).position();
        let turn_cube = quarters_until(|r| r.apply(position) == FRONT_RIGHT_TOP).expect("on top");
        let name = piece_name(placed);
        if let Some(turn) = whole(turn_cube) {
            let text = format!(
                "The {name} corner is already in its place, even if it is twisted. Hold the cube \
                 with that corner in front on the right."
            );
            self.push(stage, text, &[placed], [turn]);
        }
        let cycle = sequence(CYCLE_CORNERS);
        let mut trial = self.cube.clone();
        let mut turns = Vec::new();
        for _ in 0..2 {
            trial.apply_all(&cycle);
            turns.extend(&cycle);
            if is_done(&trial, stage) {
                break;
            }
        }
        let twice = if turns.len() > cycle.len() { " Here it takes two rounds." } else { "" };
        let text = format!(
            "The {name} corner stays where it is while this sequence moves the other three \
             around.{twice}"
        );
        self.push(stage, text, &focus, turns);
    }

    // --- 7. Twist the corners ------------------------------------------------

    fn twist_corners(&mut self) {
        let stage = Stage::TwistCorners;
        // Whether the top corner that `quarters` would bring to the front right
        // still has to be twisted.
        let next = PAIRS
            .into_iter()
            .map(|[a, b]| [YELLOW, a, b])
            .filter(|c| self.cube.known_piece(c).direction_of(YELLOW) != U)
            .map(|c| {
                let position = self.cube.known_piece(&c).position();
                // After an odd number of rounds the corner is at the bottom,
                // below the place it is being twisted in.
                let turn_top = quarters_until(|r| r.apply(position) == FRONT_RIGHT_TOP);
                (c, turn_top.unwrap_or(0))
            })
            .min_by_key(|(_, q)| q.abs());

        let Some((colors, turn_top)) = next else {
            let turn = quarters_until(|r| {
                let front = self.cube.known_piece(&[YELLOW, F]).direction_of(F);
                r.apply_face(front) == self.cube.center_direction(F)
            });
            let text = "All corners show yellow on top. Turn the top until everything lines up.";
            return self.push(stage, text, &[], turn.and_then(top));
        };

        let name = piece_name(&colors);
        if let Some(turn) = top(turn_top) {
            let text = format!(
                "Turn only the top until the {name} corner is in front on the right. \
                 Do not turn the whole cube during this stage."
            );
            self.push(stage, text, &[&colors], [turn]);
        }
        let twist = sequence(TWIST_CORNER);
        let mut trial = self.cube.clone();
        let mut turns = Vec::new();
        while trial.known_piece(&colors).direction_of(YELLOW) != U && turns.len() < 6 * twist.len()
        {
            trial.apply_all(&twist);
            turns.extend(&twist);
        }
        let rounds = turns.len() / twist.len();
        let text = format!(
            "Repeat {TWIST_CORNER} until this corner shows yellow on top: {rounds} rounds. \
             The lower layers get mixed up for now and come back with the last corner."
        );
        self.push(stage, text, &[&colors], turns);
    }
}

/// Depth-first search over face turns, trying the visible sides first.
fn search_edges(
    edges: &[Cubie; 4],
    left: usize,
    goal: &impl Fn(&[Cubie; 4]) -> bool,
    path: &mut Vec<Turn>,
    cancel: &Cancellation,
) -> Result<bool, SolveError> {
    cancel.check()?;
    if left == 0 {
        return Ok(goal(edges));
    }
    for face in [F, R, U, D, L, B] {
        let layer = Turn::face(face, 1).expect("quarter turn");
        if path.last().is_some_and(|last| last.same_layers(layer)) {
            continue;
        }
        for quarters in [1, -1, 2] {
            let turn = Turn::face(face, quarters).expect("nonzero face turn");
            let mut next = *edges;
            next.iter_mut().for_each(|edge| edge.apply(turn));
            if next == *edges {
                continue;
            }
            path.push(turn);
            if search_edges(&next, left - 1, goal, path, cancel)? {
                return Ok(true);
            }
            path.pop();
        }
    }
    Ok(false)
}
