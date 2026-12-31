//! The arrow around a side that is about to turn, seen straight on. Drawn here
//! rather than taken from the font, which may not have one.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::math::Vec2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

/// Clockwise. Mirrored, it shows the other direction.
pub const QUARTER: Handle<Image> = uuid_handle!("5f2f7a3c-0a55-4ef0-9a55-1b7a35f0c1d1");
pub const HALF: Handle<Image> = uuid_handle!("8c1f0f6e-6f0d-4a86-9b1e-61f2ab3f7a42");

/// Twice as many pixels as points, for Retina displays.
const PIXELS: u32 = 200;

pub fn prepare(mut images: ResMut<Assets<Image>>) {
    for (handle, sweep) in [(QUARTER, FRAC_PI_4), (HALF, FRAC_PI_2)] {
        images.insert(&handle, image(sweep)).expect("a fixed handle is always valid");
    }
}

/// Whether the arrow covers this point, with the middle at zero, down as +y
/// and the edges at ±1. It goes this far to both sides of the top.
fn covers(at: Vec2, sweep: f32) -> bool {
    const RADIUS: f32 = 0.88;
    const HALF_WIDTH: f32 = 0.055;
    const HEAD: Vec2 = Vec2::new(0.13, 0.24);
    // The head takes up the last part of the way.
    let end = sweep - HEAD.y / RADIUS;
    let angle = at.x.atan2(-at.y);
    let on_line = (at.length() - RADIUS).abs() <= HALF_WIDTH && (-sweep..=end).contains(&angle);
    let outwards = Vec2::new(end.sin(), -end.cos());
    let onwards = Vec2::new(end.cos(), end.sin());
    let from = at - outwards * RADIUS;
    let (along, across) = (from.dot(onwards), from.dot(outwards).abs());
    let in_head = (0.0..=HEAD.y).contains(&along) && across <= HEAD.x * (1.0 - along / HEAD.y);
    on_line || in_head
}

fn image(sweep: f32) -> Image {
    const PARTS: u32 = 4;
    let place = |pixel: u32, part: u32| {
        let at = pixel as f32 + (part as f32 + 0.5) / PARTS as f32;
        at / PIXELS as f32 * 2.0 - 1.0
    };
    let mut data = Vec::with_capacity((PIXELS * PIXELS * 4) as usize);
    for (y, x) in (0..PIXELS).flat_map(|y| (0..PIXELS).map(move |x| (y, x))) {
        let inside = (0..PARTS * PARTS)
            .filter(|i| covers(Vec2::new(place(x, i % PARTS), place(y, i / PARTS)), sweep))
            .count();
        let alpha = (inside * 255 / (PARTS * PARTS) as usize) as u8;
        data.extend([255, 255, 255, alpha]);
    }
    let size = Extent3d { width: PIXELS, height: PIXELS, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8UnormSrgb;
    Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_points_clockwise_and_stays_clear_of_the_side() {
        for sweep in [FRAC_PI_4, FRAC_PI_2] {
            let tip = Vec2::new(sweep.sin(), -sweep.cos()) * 0.88;
            let near = |at: Vec2| {
                (-4..=4).any(|x| {
                    (-4..=4).any(|y| covers(at + Vec2::new(x as f32, y as f32) * 0.02, sweep))
                })
            };
            assert!(near(tip), "the tip is where the turn ends");
            assert!(covers(Vec2::new(0.0, -0.88), sweep), "over the top");
            // The head is wider than the line, and only at one end.
            let wide = |x: f32| {
                let points = (0..200).map(|i| Vec2::new(x, i as f32 / 100.0 - 1.0));
                points.filter(|&at| covers(at, sweep)).count()
            };
            let x = sweep.sin() * 0.8;
            assert!(wide(x) != wide(-x));
            // The side in the middle reaches this far.
            for i in -10..=10 {
                for j in -10..=10 {
                    let at = Vec2::new(i as f32, j as f32) * 0.056;
                    assert!(!covers(at, sweep), "{at}");
                }
            }
        }
        assert!(!covers(Vec2::new(-0.88, 0.05), FRAC_PI_4), "a quarter is shorter");
    }
}
