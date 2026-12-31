//! Turns of a real cube in words. Everything is said from where the learner
//! sits: the cube in both hands, one side towards them.

use super::{colour, page::capitalised};
use acquisition::Scheme;
use cube::{Axis, Cube, Face, Turn};

/// The side that moves, and how often it goes clockwise seen from outside.
pub fn side(turn: Turn) -> Option<(Face, i8)> {
    Face::ALL.into_iter().find_map(|face| {
        (1..=3).find(|&n| Turn::face(face, n) == Some(turn)).map(|clockwise| (face, clockwise))
    })
}

/// As the learner says it: "the left side".
fn place(side: Face) -> &'static str {
    match side {
        Face::U => "top",
        Face::R => "right side",
        Face::F => "front",
        Face::D => "bottom",
        Face::L => "left side",
        Face::B => "back",
    }
}

/// "Turn the right side clockwise"
pub fn title(turn: Turn) -> String {
    match side(turn) {
        Some((face, 1)) => format!("Turn the {} clockwise", place(face)),
        Some((face, 3)) => format!("Turn the {} counterclockwise", place(face)),
        Some((face, _)) => format!("Turn the {} half way round", place(face)),
        None if turn.is_whole_cube() => "Turn the whole cube".to_owned(),
        None => format!("Do {turn}"),
    }
}

/// Which way an edge goes that is in sight while the cube stays as it is.
/// "Clockwise" alone is hard to tell on a side that faces away.
pub fn cue(turn: Turn) -> Option<String> {
    let (side, clockwise) = side(turn)?;
    if clockwise == 2 {
        return Some("Two quarter turns. Either way ends up the same.".to_owned());
    }
    let (edge, from) = if side.axis() == Axis::Z { ("top", Face::U) } else { ("front", Face::F) };
    let way = match turn.rotation().apply_face(from) {
        Face::U => "up",
        Face::D => "down",
        Face::L => "to the left",
        Face::R => "to the right",
        Face::F => "towards you",
        Face::B => "away from you",
    };
    Some(format!("A quarter turn: its {edge} edge goes {way}."))
}

/// The same in one short line, for a list of turns.
pub fn line(turn: Turn) -> String {
    let Some((face, clockwise)) = side(turn) else {
        let way = match (turn.is_whole_cube(), turn.axis(), turn.quarters()) {
            (false, ..) => return title(turn),
            (_, _, 2) => "half way round",
            (_, Axis::Y, 1) => "to the right",
            (_, Axis::Y, _) => "to the left",
            (_, Axis::X, 1) => "towards you",
            (_, Axis::X, _) => "away from you",
            (_, Axis::Z, 1) => "roll to the left",
            (_, Axis::Z, _) => "roll to the right",
        };
        return format!("Whole cube: {way}");
    };
    let place = capitalised(place(face));
    match cue(turn).filter(|_| clockwise != 2) {
        Some(cue) => {
            let cue = cue.trim_start_matches("A quarter turn: its ").trim_end_matches('.');
            format!("{place}: {cue}")
        }
        None => format!("{place}: half way round"),
    }
}

/// The side by the colour that never moves, for whoever has lost the hold.
pub fn centre(turn: Turn, cube: &Cube, scheme: &Scheme) -> Option<String> {
    let (side, _) = side(turn)?;
    let name = colour(scheme, cube.center_color(side));
    Some(format!("The side with {name} in the middle."))
}

/// "yellow on top, green facing you"
pub fn grip(cube: &Cube, scheme: &Scheme) -> String {
    let name = |side| colour(scheme, cube.center_color(side));
    format!("{} on top, {} facing you", name(Face::U), name(Face::F))
}

/// How to turn the whole cube, and how it is held after that. The side that
/// stays where it is comes first.
pub fn regrip(turn: Turn, before: &Cube, scheme: &Scheme) -> String {
    let mut after = before.clone();
    after.apply(turn);
    let name = |cube: &Cube, side| colour(scheme, cube.center_color(side)).to_owned();
    let half = turn.quarters() == 2;
    let how = match turn.axis() {
        Axis::Y => format!(
            "Keep {} on top and turn the whole cube {} until {} faces you.",
            name(before, Face::U),
            match (half, turn.quarters()) {
                (true, _) => "half way round",
                // Counted by the right-hand rule about the axis pointing up.
                (_, 1) => "to the right",
                _ => "to the left",
            },
            name(&after, Face::F),
        ),
        Axis::Z => format!(
            "Keep {} facing you and roll the whole cube {} until {} is on top.",
            name(before, Face::F),
            match (half, turn.quarters()) {
                (true, _) => "half way round",
                (_, 1) => "to the left",
                _ => "to the right",
            },
            name(&after, Face::U),
        ),
        Axis::X => format!(
            "Keep {} on the right and tip the whole cube {} until {} is on top.",
            name(before, Face::R),
            match (half, turn.quarters()) {
                (true, _) => "half way round",
                (_, 1) => "towards you",
                _ => "away from you",
            },
            name(&after, Face::U),
        ),
    };
    format!("{how} Then you hold it with {}.", grip(&after, scheme))
}

/// The lessons say "white" for the first colour. Put in what the learner calls
/// it. One pass, so that two colours can trade names.
pub fn translated(text: &str, scheme: &Scheme) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end =
            rest.char_indices().find(|(_, c)| !c.is_alphabetic()).map_or(rest.len(), |(at, _)| at);
        let (word, tail) = rest.split_at(end);
        let known = Face::ALL.into_iter().find(|f| f.color_name() == word.to_lowercase());
        match known {
            Some(face) if word.starts_with(char::is_uppercase) => {
                result += &capitalised(colour(scheme, face));
            }
            Some(face) => result += colour(scheme, face),
            None => result += word,
        }
        let gap = tail.find(char::is_alphabetic).unwrap_or(tail.len());
        result += &tail[..gap];
        rest = &tail[gap..];
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::{Cancellation, Layers, method, parse_sequence};

    fn turn(notation: &str) -> Turn {
        parse_sequence(notation).unwrap()[0]
    }

    fn renamed() -> Scheme {
        Scheme::new(["mint", "plum", "sand", "coal", "rust", "teal"].map(String::from)).unwrap()
    }

    #[test]
    fn every_quarter_says_which_way_a_visible_edge_goes() {
        for (notation, words) in [
            ("R", "front edge goes up"),
            ("R'", "front edge goes down"),
            ("L", "front edge goes down"),
            ("L'", "front edge goes up"),
            ("U", "front edge goes to the left"),
            ("U'", "front edge goes to the right"),
            ("D", "front edge goes to the right"),
            ("D'", "front edge goes to the left"),
            ("F", "top edge goes to the right"),
            ("F'", "top edge goes to the left"),
            ("B", "top edge goes to the left"),
            ("B'", "top edge goes to the right"),
            ("L2", "Either way"),
        ] {
            let cue = cue(turn(notation)).unwrap();
            assert!(cue.contains(words), "{notation}: {cue}");
        }
        assert_eq!(title(turn("R")), "Turn the right side clockwise");
        assert_eq!(title(turn("B'")), "Turn the back counterclockwise");
        assert_eq!(title(turn("U2")), "Turn the top half way round");
        assert_eq!(title(turn("y")), "Turn the whole cube");
        assert_eq!(cue(turn("x")), None);
        assert_eq!(line(turn("R'")), "Right side: front edge goes down");
        assert_eq!(line(turn("F2")), "Front: half way round");
        assert_eq!(line(turn("y")), "Whole cube: to the left");
        assert_eq!(line(turn("y'")), "Whole cube: to the right");
        assert_eq!(line(turn("x'")), "Whole cube: towards you");
        assert_eq!(line(turn("z")), "Whole cube: roll to the right");
        assert_eq!(line(turn("z2")), "Whole cube: half way round");
    }

    /// The words are followed with the hands here, not with the turn they were
    /// made from.
    #[test]
    fn following_a_regrip_ends_in_the_grip_it_names() {
        let scheme = renamed();
        for top in Face::ALL {
            for front in Face::ALL {
                let Ok(hold) = acquisition::hold(top, front) else { continue };
                let before = Cube::solved().reoriented(&hold);
                for axis in Axis::ALL {
                    for quarters in [-1, 1, 2] {
                        let turn = Turn::new(axis, Layers::All, quarters).unwrap();
                        let text = regrip(turn, &before, &scheme);
                        // Which side comes to the top or to the front
                        let (here, from) = match () {
                            () if text.contains("half way round") => match axis {
                                Axis::Y => (Face::F, Face::B),
                                _ => (Face::U, Face::D),
                            },
                            () if text.contains("cube to the left until") => match axis {
                                Axis::Y => (Face::F, Face::R),
                                _ => (Face::U, Face::R),
                            },
                            () if text.contains("cube to the right until") => match axis {
                                Axis::Y => (Face::F, Face::L),
                                _ => (Face::U, Face::L),
                            },
                            () if text.contains("towards you until") => (Face::U, Face::B),
                            () if text.contains("away from you until") => (Face::U, Face::F),
                            () => panic!("{text}"),
                        };
                        let name =
                            |cube: &Cube, side| scheme.label(cube.center_color(side)).to_owned();
                        let mut after = before.clone();
                        after.apply(turn);
                        let arrives = match here {
                            Face::F => format!("until {} faces you.", name(&before, from)),
                            _ => format!("until {} is on top.", name(&before, from)),
                        };
                        assert!(text.contains(&arrives), "{turn}: {text}");
                        let still = match axis {
                            Axis::X => format!("Keep {} on the right", name(&after, Face::R)),
                            Axis::Y => format!("Keep {} on top", name(&after, Face::U)),
                            Axis::Z => format!("Keep {} facing you", name(&after, Face::F)),
                        };
                        assert!(text.starts_with(&still), "{turn}: {text}");
                        let end = format!(
                            "Then you hold it with {} on top, {} facing you.",
                            name(&after, Face::U),
                            name(&after, Face::F)
                        );
                        assert!(text.ends_with(&end), "{turn}: {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn lessons_use_the_learners_own_colours() {
        assert_eq!(
            translated("Yellow cross: the white-red edge, reddish.", &renamed()),
            "Coal cross: the mint-plum edge, reddish."
        );
        // Two colours can trade names.
        let labels = ["yellow", "red", "green", "white", "orange", "blue"].map(String::from);
        let swapped = Scheme::new(labels).unwrap();
        assert_eq!(translated("white on yellow", &swapped), "yellow on white");
        // No usual name is left in any text of a whole lesson.
        let cancel = Cancellation::default();
        let mut rng = fastrand::Rng::with_seed(6);
        for _ in 0..20 {
            let turns: Vec<_> = (0..30)
                .map(|_| Turn::face(Face::ALL[rng.usize(..6)], rng.i8(1..=3)).unwrap())
                .collect();
            for step in method::plan(&Cube::from_sequence(&turns), &cancel).unwrap() {
                for text in [step.text.as_str(), step.stage.title()] {
                    let text = translated(text, &renamed()).to_lowercase();
                    let mut words = text.split(|c: char| !c.is_alphabetic());
                    assert!(
                        !words.any(|word| Face::ALL.iter().any(|f| f.color_name() == word)),
                        "{text}"
                    );
                }
            }
        }
    }
}
