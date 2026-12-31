//! The 2D side: panel, timer, the turns being made and the About dialog.

mod about;
mod arrow;
mod hud;
pub mod my_cube;
mod panel;
mod widgets;

pub use about::Facts;
pub use widgets::Style;
#[cfg(test)]
pub(crate) use {
    hud::{Chips, spawn as spawn_hud, update_strip},
    my_cube::{
        Sticker, paint,
        stand_in::{
            centre as stand_in_centre, panel as stand_in_panel, sticker as stand_in_sticker,
        },
    },
    panel::{rebuild, spawn as spawn_panel},
    widgets::activate,
};

use crate::platform::FONT_FILE;
use bevy::camera::CameraOutputMode;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;

pub struct UiPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ProjectUi;

/// Keeps the font loaded.
///
/// Bevy finds system fonts by itself, but forgets their data as soon as no text
/// has changed for two frames, and then builds new glyph textures from the next
/// copy without freeing the old ones. That adds up to gigabytes within a minute.
/// An asset is loaded once and keeps its glyphs.
#[derive(Resource)]
struct InterfaceFont(#[expect(dead_code)] Handle<Font>);

fn load_font(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    match std::fs::read(FONT_FILE) {
        Ok(data) => commands.insert_resource(InterfaceFont(fonts.add(Font::from_bytes(data)))),
        Err(error) => warn!("{FONT_FILE}: {error}"),
    }
}

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(widgets::activate)
            .add_observer(widgets::scroll)
            .add_systems(
                Startup,
                (load_font, arrow::prepare, camera, hud::spawn, panel::spawn, about::prepare)
                    .chain(),
            )
            .add_systems(
                Update,
                (widgets::send_scroll, my_cube::paint).in_set(crate::frame::Frame::Pointer),
            )
            .configure_sets(
                PostUpdate,
                ProjectUi
                    // Bevy does not put Stack or visibility after Prepare.
                    // Flush new widgets before all three to avoid one-frame gaps.
                    .before(bevy::ui::UiSystems::Prepare)
                    .before(bevy::ui::UiSystems::Stack)
                    .before(VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(
                PostUpdate,
                (
                    panel::rebuild,
                    about::toggle,
                    (hud::update_strip, hud::update_timer, hud::update_labels).chain(),
                    hud::show_my_cube,
                )
                    .in_set(ProjectUi),
            )
            .add_systems(PostUpdate, widgets::paint.after(ProjectUi))
            .add_systems(
                PostUpdate,
                (hud::report_size.after(crate::scene::PlaceScene), my_cube::reveal_focus)
                    .after(bevy::ui::UiSystems::Layout),
            );
    }
}

/// Draws over the whole window, while the cube's camera leaves out the panel.
///
/// Text and boxes need no multisampling, so this layer has a texture of its own
/// that starts out transparent and is laid over the scene at the end.
fn camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        IsDefaultUiCamera,
        Msaa::Off,
    ));
}
