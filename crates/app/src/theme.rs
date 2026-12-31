//! Colours and type.
//!
//! Purple is the one hue that is not on the cube, so the studio and the panel
//! are aubergine and all six sticker colours stand out against them.

use bevy::color::Luminance;
use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, LineHeight};
use cube::Face;

pub const PANEL_WIDTH: f32 = 392.0;

const FONT_FAMILY: &str = "Avenir Next";

pub const BACKDROP: Color = Color::srgb(0.420, 0.345, 0.510);
pub const PLASTIC: Color = Color::srgb(0.055, 0.047, 0.066);

pub const PANEL: Color = Color::srgb(0.125, 0.094, 0.169);
pub const CARD: Color = Color::srgb(0.184, 0.145, 0.243);
pub const CARD_HOVER: Color = Color::srgb(0.243, 0.196, 0.320);
pub const CARD_PRESSED: Color = Color::srgb(0.290, 0.235, 0.376);
pub const LINE: Color = Color::srgb(0.271, 0.220, 0.349);
pub const TEXT: Color = Color::srgb(0.945, 0.918, 0.973);
pub const MUTED: Color = Color::srgb(0.702, 0.643, 0.776);
/// The yellow sticker, used only for the next thing to do.
pub const ACCENT: Color = Color::srgb(1.0, 0.827, 0.102);
pub const ACCENT_HOVER: Color = Color::srgb(1.0, 0.886, 0.380);
pub const ON_ACCENT: Color = Color::srgb(0.125, 0.094, 0.169);
pub const GOOD: Color = Color::srgb(0.404, 0.847, 0.541);
pub const BAD: Color = Color::srgb(1.0, 0.557, 0.478);

/// The timer looks like the display of a competition timer.
pub const LCD_CASE: Color = Color::srgb(0.106, 0.090, 0.129);
pub const LCD: Color = Color::srgb(0.722, 0.769, 0.698);
pub const LCD_ON: Color = Color::srgb(0.090, 0.102, 0.086);
pub const LCD_OFF: Color = Color::srgba(0.090, 0.102, 0.086, 0.055);

pub fn sticker(face: Face) -> Color {
    match face {
        Face::U => Color::srgb_u8(0xF5, 0xF3, 0xEE),
        Face::R => Color::srgb_u8(0xCC, 0x1B, 0x2C),
        Face::F => Color::srgb_u8(0x0F, 0xA0, 0x4C),
        Face::D => Color::srgb_u8(0xFF, 0xD3, 0x1A),
        Face::L => Color::srgb_u8(0xFF, 0x75, 0x12),
        Face::B => Color::srgb_u8(0x15, 0x53, 0xD1),
    }
}

/// The same colour, still recognisable but stepping back.
pub fn dimmed(color: Color) -> Color {
    let c = color.to_srgba();
    let grey = 0.35 * c.red + 0.5 * c.green + 0.15 * c.blue;
    let mix = |v: f32| (v * 0.38 + grey * 0.62) * 0.36 + 0.035;
    Color::srgb(mix(c.red), mix(c.green), mix(c.blue))
}

/// A place whose sticker is not known yet.
pub const UNKNOWN: Color = Color::srgb(0.247, 0.216, 0.294);

/// For letters on a sticker, whichever is easier to read.
pub fn ink(paper: Color) -> Color {
    if paper.to_linear().luminance() > 0.2 { ON_ACCENT } else { Color::WHITE }
}

/// Avenir Next ships with every Mac.
pub fn font(size: f32, weight: u16) -> TextFont {
    TextFont {
        font: FONT_FAMILY.into(),
        font_size: FontSize::Px(size),
        weight: FontWeight(weight),
        ..default()
    }
}

pub fn title() -> (TextFont, TextColor) {
    (font(22.0, 700), TextColor(TEXT))
}

/// For names that people make up. A word longer than its line goes on in the
/// next one instead of running out of its box.
pub fn long_words() -> TextLayout {
    TextLayout::linebreak(LineBreak::WordOrCharacter)
}

pub fn heading() -> (TextFont, TextColor) {
    (font(15.0, 700), TextColor(TEXT))
}

pub fn body() -> (TextFont, TextColor, LineHeight) {
    (font(15.0, 500), TextColor(TEXT), LineHeight::RelativeToFont(1.42))
}

pub fn note() -> (TextFont, TextColor, LineHeight) {
    (font(13.0, 500), TextColor(MUTED), LineHeight::RelativeToFont(1.38))
}
