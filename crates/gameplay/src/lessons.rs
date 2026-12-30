//! Tutorial chapters and Learn pages shared by the coach and the app.
//!
//! [ChapterId::ALL] determines presentation order. Persist [ChapterId::key]
//! and resolve an introductory task with [Chapter::task] after loading its
//! [StepId]. A step belonging to a different chapter will fail that lookup.
//! Each stage has its own chapter and Learn topic. They refer to the same
//! [Stage] as its practice button and the layer-by-layer planner.
//!
//! Use `cargo test -p gameplay` after editing this catalogue. The tests
//! check the keys, exercise the links and replay the demonstration turns.

use cube::method::{self, Stage};

// --- Tutorial ------------------------------------------------------------------

/// A chapter's identity does not depend on its position in the tutorial.
/// Stage keys also identify practice goals in their own collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChapterId {
    HandleTheCube,
    ReadTheMoves,
    FirstSequence,
    Stage(Stage),
}

impl ChapterId {
    pub const COUNT: usize = CHAPTERS.len() + Stage::ALL.len();
    /// Display order. Keep saved data keyed by identity instead of this offset.
    pub const ALL: [Self; Self::COUNT] = [
        Self::HandleTheCube,
        Self::ReadTheMoves,
        Self::FirstSequence,
        Self::Stage(Stage::WhiteCross),
        Self::Stage(Stage::WhiteCorners),
        Self::Stage(Stage::MiddleEdges),
        Self::Stage(Stage::YellowCross),
        Self::Stage(Stage::YellowEdges),
        Self::Stage(Stage::PlaceCorners),
        Self::Stage(Stage::TwistCorners),
    ];

    pub const fn for_stage(stage: Stage) -> Self {
        Self::Stage(stage)
    }
    pub const fn stage(self) -> Option<Stage> {
        match self {
            Self::Stage(stage) => Some(stage),
            _ => None,
        }
    }
    pub fn lesson(self) -> Option<&'static Chapter> {
        CHAPTERS.iter().find(|chapter| chapter.id == self)
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Stage(stage) => stage.title(),
            _ => self.lesson().expect("each introductory chapter has a lesson").title,
        }
    }
    pub fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&id| id == self).expect("all chapters are listed")
    }
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.key() == key)
    }
    pub const fn key(self) -> &'static str {
        match self {
            Self::HandleTheCube => "handle-the-cube",
            Self::ReadTheMoves => "read-the-moves",
            Self::FirstSequence => "first-sequence",
            Self::Stage(Stage::WhiteCross) => "white-cross",
            Self::Stage(Stage::WhiteCorners) => "white-corners",
            Self::Stage(Stage::MiddleEdges) => "middle-edges",
            Self::Stage(Stage::YellowCross) => "yellow-cross",
            Self::Stage(Stage::YellowEdges) => "yellow-edges",
            Self::Stage(Stage::PlaceCorners) => "place-corners",
            Self::Stage(Stage::TwistCorners) => "twist-corners",
        }
    }
}

/// A scripted task or demonstration. The constructor stays private so a
/// restored key can only refer to an instruction in the current catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StepId(&'static str);

impl StepId {
    pub const fn key(self) -> &'static str {
        self.0
    }

    pub fn parse(key: &str) -> Option<Self> {
        let tasks = CHAPTERS.iter().flat_map(|c| c.tasks).map(|t| t.id);
        let demos = TOPICS.iter().flat_map(|t| t.blocks).filter_map(|block| match block {
            Block::Demo { id, .. } => Some(*id),
            _ => None,
        });
        tasks.chain(demos).find(|id| id.key() == key)
    }
}

/// What finishes a task.
#[derive(Clone, Copy, Debug)]
pub enum Goal {
    /// Dragging the cube around for a while.
    LookAround,
    AnyTurn,
    /// Exactly these turns.
    Turns(&'static str),
}

pub struct Task {
    pub id: StepId,
    pub text: &'static str,
    pub goal: Goal,
}

pub struct Chapter {
    pub id: ChapterId,
    pub title: &'static str,
    pub tasks: &'static [Task],
}

impl Chapter {
    pub fn task(&self, id: StepId) -> Option<&'static Task> {
        self.tasks.iter().find(|task| task.id == id)
    }
}

/// The chapters before the seven stages of the solve.
pub const CHAPTERS: [Chapter; 3] = [
    Chapter {
        id: ChapterId::HandleTheCube,
        title: "Handle the cube",
        tasks: &[
            Task {
                id: StepId("look-around"),
                text: "Drag the background beside the cube to look at it from all sides. \
                       Let go and it swings back.",
                goal: Goal::LookAround,
            },
            Task {
                id: StepId("turn-a-layer"),
                text: "Now drag one of the coloured tiles. Its layer follows your pointer and \
                       clicks into place. Turn any layer you like.",
                goal: Goal::AnyTurn,
            },
        ],
    },
    Chapter {
        id: ChapterId::ReadTheMoves,
        title: "Read the moves",
        tasks: &[
            Task {
                id: StepId("right-quarter"),
                text: "Every side has a letter. R is the right side. A letter alone means a \
                       quarter turn clockwise, as if you were looking straight at that side. \
                       Turn it with the pointer or press R on the keyboard.",
                goal: Goal::Turns("R"),
            },
            Task {
                id: StepId("right-inverse"),
                text: "The mark after a letter means counterclockwise. R' takes your last turn \
                       back. On the keyboard, hold Shift.",
                goal: Goal::Turns("R'"),
            },
            Task {
                id: StepId("upper-half"),
                text: "U is the upper side. The 2 means a half turn, so turn it twice.",
                goal: Goal::Turns("U2"),
            },
            Task {
                id: StepId("front-quarter"),
                text: "F is the front, the side facing you on the left.",
                goal: Goal::Turns("F"),
            },
            Task {
                id: StepId("left-and-down"),
                text: "L, D and B are left, down and back. You cannot see them from here, so the \
                       keyboard helps. Try the left side, then the bottom.",
                goal: Goal::Turns("L D'"),
            },
        ],
    },
    Chapter {
        id: ChapterId::FirstSequence,
        title: "Your first sequence",
        tasks: &[
            Task {
                id: StepId("first-trigger"),
                text: "Solving is mostly a few short sequences done at the right moment. This is \
                       the one you will use most. Four turns: right, up, right back, up back.",
                goal: Goal::Turns("R U R' U'"),
            },
            Task {
                id: StepId("repeat-trigger"),
                text: "The cube looks mixed up, but nothing is lost. Do the same four turns five \
                       more times and watch it come back.",
                goal: Goal::Turns("R U R' U' R U R' U' R U R' U' R U R' U' R U R' U'"),
            },
        ],
    },
];

// --- Learn ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pieces {
    Centers,
    Edges,
    Corners,
}

pub enum Block {
    Text(&'static str),
    Heading(&'static str),
    /// Buttons that light up one kind of piece.
    PieceButtons,
    /// A button for every turn.
    TurnButtons,
    /// A sequence to watch. It starts from the position it solves.
    Demo {
        id: StepId,
        name: &'static str,
        sequence: &'static str,
        text: &'static str,
    },
    Practice(Stage),
    Keys(&'static [(&'static str, &'static str)]),
}

/// Learn navigation continues to point to the same content after reordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TopicId {
    Pieces,
    Notation,
    Stage(Stage),
    Sequences,
    Speed,
    Controls,
}

impl TopicId {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Pieces => "pieces",
            Self::Notation => "notation",
            Self::Stage(stage) => ChapterId::for_stage(stage).key(),
            Self::Sequences => "sequences",
            Self::Speed => "speed",
            Self::Controls => "controls",
        }
    }

    pub fn topic(self) -> &'static Topic {
        TOPICS.iter().find(|topic| topic.id == self).expect("each topic has a page")
    }
}

pub struct Topic {
    pub id: TopicId,
    pub title: &'static str,
    pub summary: &'static str,
    /// The solve is explained with yellow on top.
    pub yellow_up: bool,
    pub blocks: &'static [Block],
}

use Block::*;

pub const TOPICS: [Topic; 12] = [
    Topic {
        id: TopicId::Pieces,
        title: "How the cube works",
        summary: "Three kinds of pieces, and why centres matter",
        yellow_up: false,
        blocks: &[
            Text("The cube has 26 pieces of three kinds. Light them up to see where they are."),
            PieceButtons,
            Heading("Centres"),
            Text(
                "Six pieces with one colour each. They never change places, so the centre tells \
                 you which colour its side will have. White is always opposite yellow, red \
                 opposite orange, and green opposite blue.",
            ),
            Heading("Edges"),
            Text("Twelve pieces with two colours. An edge can only ever go where an edge was."),
            Heading("Corners"),
            Text("Eight pieces with three colours. They only trade places with other corners."),
            Heading("Think in pieces"),
            Text(
                "A side is not solved just because it has one colour. Each piece also has to sit \
                 between the right centres. That is why the method works in layers, not sides.",
            ),
        ],
    },
    Topic {
        id: TopicId::Notation,
        title: "Reading the moves",
        summary: "What R, U' and F2 mean",
        yellow_up: false,
        blocks: &[
            Text(
                "Six letters name the sides as you hold the cube: right, left, up, down, front \
                 and back. In this app the front is the side facing you on the left.",
            ),
            Text(
                "A letter alone is a quarter turn clockwise, looking straight at that side. \
                 A mark (') means counterclockwise and a 2 means a half turn.",
            ),
            TurnButtons,
            Heading("Middle layers"),
            Text(
                "M is the layer between left and right and turns like L. E lies between up and \
                 down and turns like D. S lies between front and back and turns like F.",
            ),
            Heading("The whole cube"),
            Text("x, y and z turn the whole cube the way R, U and F would."),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::WhiteCross),
        title: "1. White cross",
        summary: "Four edges around the white centre",
        yellow_up: true,
        blocks: &[
            Text(
                "Hold the cube with the yellow centre on top. First collect the four white edges \
                 around the yellow centre, white side up. It looks like a daisy.",
            ),
            Text(
                "Then take one petal at a time. Turn the top until the petal's other colour meets \
                 the centre of the same colour, and turn that side twice. The edge lands next to \
                 the white centre at the bottom.",
            ),
            Demo {
                id: StepId("drop-petal"),
                name: "Drop a petal",
                sequence: "U F2",
                text: "Line up the side colour with its centre, then turn that side twice.",
            },
            Heading("Watch out"),
            Text(
                "Both colours have to match. A white cross whose side colours do not meet their \
                 centres will not work later.",
            ),
            Practice(Stage::WhiteCross),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::WhiteCorners),
        title: "2. White corners",
        summary: "Finish the bottom layer",
        yellow_up: true,
        blocks: &[
            Text(
                "Find a corner with white on it in the top layer. Its other two colours tell you \
                 which two centres it belongs between. Turn the top until it is above that gap, \
                 and hold the gap in front on the right.",
            ),
            Demo {
                id: StepId("corner-trigger"),
                name: "Corner trigger",
                sequence: method::CORNER_TRIGGER,
                text: "Repeat it until the corner drops in with white underneath. That takes one, \
                       three or five rounds.",
            },
            Heading("No white corner on top?"),
            Text(
                "Then one is in the bottom layer in the wrong place or twisted. Hold it in front \
                 on the right and do the trigger once to lift it out.",
            ),
            Practice(Stage::WhiteCorners),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::MiddleEdges),
        title: "3. Middle layer",
        summary: "Four edges, two mirrored sequences",
        yellow_up: true,
        blocks: &[
            Text(
                "Find an edge in the top layer without yellow. Turn the top until its side colour \
                 meets the centre of the same colour, and look at it from the front. The colour on \
                 top tells you whether it goes down to the right or to the left.",
            ),
            Demo {
                id: StepId("edge-right"),
                name: "Down to the right",
                sequence: method::EDGE_TO_RIGHT,
                text: "First turn the top away from where the edge has to go.",
            },
            Demo {
                id: StepId("edge-left"),
                name: "Down to the left",
                sequence: method::EDGE_TO_LEFT,
                text: "The mirror image of the other one.",
            },
            Heading("Every top edge has yellow?"),
            Text(
                "Then an edge is stuck in the middle layer. Hold it in front on the right and do \
                 the first sequence once to bring it up.",
            ),
            Practice(Stage::MiddleEdges),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::YellowCross),
        title: "4. Yellow cross",
        summary: "From dot to corner to line to cross",
        yellow_up: true,
        blocks: &[
            Text(
                "Look only at the yellow edges on top and ignore the corners. You will see a dot, \
                 a corner shape, a line or the finished cross. The same sequence takes you from \
                 each one to the next.",
            ),
            Demo {
                id: StepId("next-shape"),
                name: "Next shape",
                sequence: method::YELLOW_CROSS,
                text: "Hold a corner shape at the back and left. Hold a line from left to right.",
            },
            Practice(Stage::YellowCross),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::YellowEdges),
        title: "5. Yellow edges",
        summary: "Match the cross with the side centres",
        yellow_up: true,
        blocks: &[
            Text(
                "Turn the top until at least two edges of the cross match the centres below them. \
                 If those two are neighbours, hold them at the back and on the right.",
            ),
            Demo {
                id: StepId("swap-edges"),
                name: "Swap two edges",
                sequence: method::SWAP_EDGES,
                text: "Swaps the edge in front with the one on the left.",
            },
            Text(
                "If the two that match are opposite each other, do the sequence once from any \
                 side. After that two neighbours match.",
            ),
            Practice(Stage::YellowEdges),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::PlaceCorners),
        title: "6. Place the corners",
        summary: "Right place first, twist later",
        yellow_up: true,
        blocks: &[
            Text(
                "Look for a corner whose three colours are the same as the three centres around \
                 it. It may be twisted. Hold that corner in front on the right.",
            ),
            Demo {
                id: StepId("cycle-corners"),
                name: "Cycle three corners",
                sequence: method::CYCLE_CORNERS,
                text: "Moves the other three corners around. Do it once or twice.",
            },
            Text("If no corner is in its place, do the sequence once and one will be."),
            Practice(Stage::PlaceCorners),
        ],
    },
    Topic {
        id: TopicId::Stage(Stage::TwistCorners),
        title: "7. Twist the corners",
        summary: "The last step, and the one that needs nerve",
        yellow_up: true,
        blocks: &[
            Text(
                "Hold a twisted corner in front on the right and repeat the sequence until it \
                 shows yellow on top. That takes two or four rounds.",
            ),
            Demo {
                id: StepId("twist-corner"),
                name: "Twist one corner",
                sequence: "R' D' R D R' D' R D",
                text: "Two rounds twist the corner once. Always finish the last round.",
            },
            Text(
                "Then turn only the top to bring the next twisted corner to the same spot, and go \
                 on. Do not turn the whole cube.",
            ),
            Heading("Do not panic"),
            Text(
                "The lower layers fall apart while you do this. They come back with the last \
                 corner. Then turn the top until everything lines up.",
            ),
            Practice(Stage::TwistCorners),
        ],
    },
    Topic {
        id: TopicId::Sequences,
        title: "Handy sequences",
        summary: "Useful once the method feels easy",
        yellow_up: true,
        blocks: &[
            Text("Each one starts from the position it solves, so you see what it is for."),
            Demo {
                id: StepId("sledgehammer"),
                name: "Sledgehammer",
                sequence: "R' F R F'",
                text: "Another way to put in a corner and its edge.",
            },
            Demo {
                id: StepId("sune"),
                name: "Sune",
                sequence: "R U R' U R U2 R'",
                text: "Turns three yellow corners when one already shows yellow on top.",
            },
            Demo {
                id: StepId("corner-cross"),
                name: "Corner shape to cross",
                sequence: "F U R U' R' F'",
                text: "Gets you from the corner shape to the yellow cross in one go.",
            },
            Demo {
                id: StepId("three-edges"),
                name: "Three edges",
                sequence: "R U' R U R U R U' R' U' R2",
                text: "Cycles three top edges and leaves the corners alone.",
            },
            Demo {
                id: StepId("two-and-two"),
                name: "Two and two",
                sequence: "R U R' U' R' F R2 U' R' U' R U R' F'",
                text: "Swaps two corners and two edges. Known as the T permutation.",
            },
        ],
    },
    Topic {
        id: TopicId::Speed,
        title: "Getting faster",
        summary: "What to work on after the first solve",
        yellow_up: false,
        blocks: &[
            Heading("Slow down to speed up"),
            Text(
                "Most time is lost between sequences, not in them. Turn a little slower and look \
                 for the next piece while your hands finish the current one.",
            ),
            Heading("Plan the cross"),
            Text(
                "Turn on inspection in the Play tab. Use the 15 seconds to find all four white \
                 edges before you start.",
            ),
            Heading("Watch your averages"),
            Text(
                "Single times depend on luck. The average of 5 drops your best and worst solve \
                 and shows whether you are really getting faster.",
            ),
            Heading("Learn from the computer"),
            Text(
                "In the Play tab, let the computer solve layer by layer and step through it. Then \
                 try Short solution. It usually takes about 19 turns, with no layer in sight until the end.",
            ),
        ],
    },
    Topic {
        id: TopicId::Controls,
        title: "Controls",
        summary: "Pointer and keyboard",
        yellow_up: false,
        blocks: &[
            Heading("Pointer"),
            Keys(&[
                ("Drag a tile", "Turn its layer"),
                ("Drag beside the cube", "Look at another side"),
                ("Scroll", "Zoom"),
            ]),
            Heading("Turns"),
            Keys(&[
                ("R L U D F B", "Turn a side clockwise"),
                ("M E S", "Turn a middle layer"),
                ("X Y Z", "Turn the whole cube"),
                ("Shift + letter", "The other way round"),
                ("Backspace", "Undo"),
            ]),
            Heading("Everything else"),
            Keys(&[
                ("N", "New random cube"),
                ("H", "Hint"),
                ("Space", "Pause or continue the computer"),
                ("Left and right arrow", "Step through a solution"),
                ("Esc", "Stop the computer or the coach"),
            ]),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{Cube, inverse_sequence, parse_sequence};

    #[test]
    fn every_demo_and_task_is_a_valid_sequence() {
        for topic in &TOPICS {
            for block in topic.blocks {
                if let Demo { name, sequence, .. } = block {
                    let turns = parse_sequence(sequence).expect(name);
                    assert!(!turns.is_empty(), "{name}");
                    let mut cube = Cube::from_sequence(&inverse_sequence(&turns));
                    cube.apply_all(&turns);
                    assert!(cube.is_solved());
                }
            }
        }
        for task in CHAPTERS.iter().flat_map(|c| c.tasks) {
            if let Goal::Turns(sequence) = task.goal {
                assert!(!parse_sequence(sequence).unwrap().is_empty());
            }
        }
    }

    #[test]
    fn six_rounds_of_the_first_sequence_bring_the_cube_back() {
        let all: Vec<_> = ChapterId::FirstSequence
            .lesson()
            .unwrap()
            .tasks
            .iter()
            .filter_map(|task| match task.goal {
                Goal::Turns(s) => Some(parse_sequence(s).unwrap()),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(Cube::from_sequence(&all).is_solved());
    }
}
