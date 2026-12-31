//! The turns in the picture. They only show what to do: when a film ends,
//! nothing has happened to anybody's cube.

use super::{Swatch, guide, swatch};
use crate::scene::{Preview, Sticker, Turning};
use acquisition::Scheme;
use bevy::prelude::*;
use cube::{Cube, Face, Turn, Vec3i};
use std::time::Duration;

/// Turns from a position, and how much of them to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Film {
    /// Another number starts another film, even with the same turns.
    pub id: (u32, u32),
    pub start: Cube,
    pub turns: Vec<Turn>,
    /// Begin after this many turns, and stop after that many.
    pub from: usize,
    pub until: usize,
    pub scheme: Scheme,
    /// Home cells of the pieces this is about, or none for the whole cube.
    pub focus: Vec<Vec3i>,
}

#[derive(Resource, Default)]
pub struct Projector {
    film: Option<Film>,
    /// The position after `at` turns.
    cube: Option<Cube>,
    at: usize,
    /// Since the last turn ended.
    time: Duration,
}

/// Time to see how it looks before anything moves.
const LEAD: Duration = Duration::from_millis(700);
const PAUSE: Duration = Duration::from_millis(350);
const QUARTER: Duration = Duration::from_millis(600);
/// More between two frames is a hitch. A turn must not be over unseen.
const FRAME: Duration = Duration::from_millis(100);

impl Projector {
    pub fn load(&mut self, film: Option<Film>) {
        let same = matches!((&self.film, &film), (Some(old), Some(new)) if old.id == new.id);
        if !same {
            self.at = film.as_ref().map_or(0, |film| film.from);
            self.time = Duration::ZERO;
            self.cube = film.as_ref().map(|film| {
                let mut cube = film.start.clone();
                cube.apply_all(&film.turns[..film.from]);
                cube
            });
        }
        self.film = film;
    }

    /// Whether anything is going to move.
    pub fn is_running(&self) -> bool {
        self.film.as_ref().is_some_and(|film| self.at < film.until)
    }

    /// The turn on its way and how much of it is done.
    fn turning(&self) -> Option<Turning> {
        let film = self.film.as_ref().filter(|film| self.at < film.until)?;
        let turn = film.turns[self.at];
        let wait = if self.at == film.from { LEAD } else { PAUSE };
        let t = self.time.saturating_sub(wait).as_secs_f32() / length(turn).as_secs_f32();
        let t = t.min(1.0);
        Some(Turning { turn, done: t * t * (3.0 - 2.0 * t) })
    }

    /// Returns how many turns are done when another one ends.
    pub fn advance(&mut self, delta: Duration) -> Option<usize> {
        let film = self.film.as_ref().filter(|film| self.at < film.until)?;
        let turn = film.turns[self.at];
        let wait = if self.at == film.from { LEAD } else { PAUSE };
        self.time += delta.min(FRAME);
        if self.time < wait + length(turn) {
            return None;
        }
        self.time = Duration::ZERO;
        self.at += 1;
        self.cube.as_mut().expect("a film has a position").apply(turn);
        Some(self.at)
    }

    pub fn is_loaded(&self) -> bool {
        self.film.is_some()
    }

    pub fn picture(&self) -> Preview {
        let (Some(film), Some(cube)) = (&self.film, &self.cube) else { return Preview::default() };
        Preview::moving(stickers(cube, &film.scheme, &film.focus), self.turning())
    }
}

fn length(turn: Turn) -> Duration {
    // Half a turn takes longer, but not twice as long.
    if turn.quarters() == 2 { QUARTER.mul_f32(1.5) } else { QUARTER }
}

/// What a cube looks like, with everything but these pieces and the centres
/// held back.
pub fn stickers(cube: &Cube, scheme: &Scheme, focus: &[Vec3i]) -> [Sticker; 54] {
    let mut stickers = [Sticker { swatch: None::<Swatch>, dimmed: false }; 54];
    for piece in cube.cubies() {
        let (cell, home) = (piece.position(), piece.home());
        let centre = home.iter().filter(|c| **c != 0).count() == 1;
        let dimmed = !focus.is_empty() && !centre && !focus.contains(&home);
        for side in Face::ALL {
            if cell[side.axis().index()] == side.sign() {
                stickers[guide::sticker_index(side, cell)] =
                    Sticker { swatch: Some(swatch(scheme, piece.color_towards(side))), dimmed };
            }
        }
    }
    stickers
}

#[cfg(test)]
mod tests {
    use super::*;
    use cube::parse_sequence;

    fn film(id: u32, turns: &str) -> Film {
        let turns = parse_sequence(turns).unwrap();
        Film {
            id: (id, 0),
            start: Cube::from_sequence(&parse_sequence("F U").unwrap()),
            from: 0,
            until: turns.len(),
            turns,
            scheme: Scheme::default(),
            focus: Vec::new(),
        }
    }

    fn colours(projector: &Projector) -> Vec<Option<Swatch>> {
        projector.picture().stickers().unwrap().iter().map(|s| s.swatch).collect()
    }

    /// All frames at once, however few or many.
    fn play(projector: &mut Projector, millis: u64) -> Vec<usize> {
        let mut ended = Vec::new();
        for _ in 0..10_000 {
            ended.extend(projector.advance(Duration::from_millis(millis)));
            if !projector.is_running() {
                return ended;
            }
        }
        panic!("the film does not end");
    }

    #[test]
    fn a_film_begins_at_rest_and_ends_at_the_result() {
        let film = film(1, "R U2 F'");
        let mut projector = Projector::default();
        assert!(!projector.is_running() && projector.picture().stickers().is_none());
        projector.load(Some(film.clone()));
        let start = colours(&projector);
        assert_eq!(projector.turning().unwrap().done, 0.0);
        projector.advance(Duration::from_millis(50));
        assert_eq!((projector.turning().unwrap().done, colours(&projector)), (0.0, start.clone()));
        for millis in [1, 16, 100, 5000] {
            projector.load(None);
            projector.load(Some(film.clone()));
            assert_eq!(play(&mut projector, millis), [1, 2, 3]);
            let mut end = film.start.clone();
            end.apply_all(&film.turns);
            let expected: Vec<_> =
                end.facelets().iter().map(|&face| Some(swatch(&film.scheme, face))).collect();
            assert_eq!(colours(&projector), expected);
            assert_eq!(projector.advance(Duration::from_secs(1)), None);
        }
        // The same film again does not start over, a new number does.
        projector.load(Some(film.clone()));
        assert!(!projector.is_running());
        projector.load(Some(Film { id: (1, 1), ..film }));
        assert_eq!(colours(&projector), start);
        assert!(projector.is_running());
    }

    #[test]
    fn a_film_can_stop_and_go_on_in_the_middle() {
        let whole = film(1, "R U F D");
        let mut projector = Projector::default();
        projector.load(Some(Film { until: 2, ..whole.clone() }));
        assert_eq!(play(&mut projector, 16), [1, 2]);
        projector.load(Some(whole.clone()));
        assert_eq!(play(&mut projector, 16), [3, 4]);
        // From a place further on
        projector.load(Some(Film { id: (2, 0), from: 3, until: 3, ..whole.clone() }));
        let mut cube = whole.start.clone();
        cube.apply_all(&whole.turns[..3]);
        assert_eq!(colours(&projector)[4], Some(swatch(&whole.scheme, cube.center_color(Face::U))));
        assert!(!projector.is_running());
    }

    #[test]
    fn only_the_pieces_in_question_stay_bright() {
        let cube = Cube::from_sequence(&parse_sequence("R U").unwrap());
        let home = cube.cubie_at([1, 1, 1]).unwrap().home();
        let shown = stickers(&cube, &Scheme::default(), &[home]);
        let bright: Vec<_> = (0..54).filter(|&i| !shown[i].dimmed).collect();
        assert_eq!(bright.len(), 6 + 3);
        for side in [Face::U, Face::R, Face::F] {
            assert!(bright.contains(&guide::sticker_index(side, [1, 1, 1])));
        }
        assert!(stickers(&cube, &Scheme::default(), &[]).iter().all(|s| !s.dimmed));
    }
}
