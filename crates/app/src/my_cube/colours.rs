//! Sticker colours a learner can choose from, each with a letter so that
//! nothing depends on telling two colours apart.

use crate::theme;
use bevy::prelude::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swatch {
    White,
    Yellow,
    Red,
    Orange,
    Green,
    Blue,
    Black,
    Pink,
    Violet,
}

impl Swatch {
    pub const ALL: [Swatch; 9] = [
        Swatch::White,
        Swatch::Yellow,
        Swatch::Red,
        Swatch::Orange,
        Swatch::Green,
        Swatch::Blue,
        Swatch::Black,
        Swatch::Pink,
        Swatch::Violet,
    ];

    /// The label in an [acquisition::Scheme].
    pub fn name(self) -> &'static str {
        match self {
            Swatch::White => "white",
            Swatch::Yellow => "yellow",
            Swatch::Red => "red",
            Swatch::Orange => "orange",
            Swatch::Green => "green",
            Swatch::Blue => "blue",
            Swatch::Black => "black",
            Swatch::Pink => "pink",
            Swatch::Violet => "violet",
        }
    }

    /// Written on the stickers and typed to paint. K is the usual short form of
    /// black, since B is blue.
    pub fn letter(self) -> char {
        match self {
            Swatch::White => 'W',
            Swatch::Yellow => 'Y',
            Swatch::Red => 'R',
            Swatch::Orange => 'O',
            Swatch::Green => 'G',
            Swatch::Blue => 'B',
            Swatch::Black => 'K',
            Swatch::Pink => 'P',
            Swatch::Violet => 'V',
        }
    }

    pub fn parse(label: &str) -> Option<Swatch> {
        Swatch::ALL.into_iter().find(|swatch| swatch.name() == label)
    }

    pub fn color(self) -> Color {
        use cube::Face;
        match self {
            Swatch::White => theme::sticker(Face::U),
            Swatch::Yellow => theme::sticker(Face::D),
            Swatch::Red => theme::sticker(Face::R),
            Swatch::Orange => theme::sticker(Face::L),
            Swatch::Green => theme::sticker(Face::F),
            Swatch::Blue => theme::sticker(Face::B),
            Swatch::Black => Color::srgb_u8(0x34, 0x33, 0x3A),
            Swatch::Pink => Color::srgb_u8(0xF2, 0x7F, 0xB8),
            Swatch::Violet => Color::srgb_u8(0x74, 0x3C, 0xBE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::color::Luminance;

    #[test]
    fn letters_are_unique_and_readable_on_their_sticker() {
        for (i, a) in Swatch::ALL.into_iter().enumerate() {
            assert_eq!(Swatch::parse(a.name()), Some(a));
            assert!(Swatch::ALL[..i].iter().all(|b| b.letter() != a.letter()));
            let [paper, ink] =
                [a.color(), theme::ink(a.color())].map(|c| c.to_linear().luminance() + 0.05);
            let contrast = paper.max(ink) / paper.min(ink);
            assert!(contrast >= 4.5, "{a:?} has a contrast of {contrast:.1}");
        }
    }
}
