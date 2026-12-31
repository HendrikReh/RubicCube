//! Shared between the window and headless replays. Only the pointer needs a
//! projected camera and a cube mesh, so install its adapter separately.

use crate::{actions, coach, game, input, my_cube, puzzle, sound, view};
use bevy::prelude::*;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Frame {
    Interrupt,
    Pointer,
    Keyboard,
    Commands,
    Feedback,
    Jobs,
    Playback,
    Demonstration,
    Animation,
    Completion,
    Coaching,
    View,
    Presentation,
}

pub struct FramePlugin;

impl Plugin for FramePlugin {
    fn build(&self, app: &mut App) {
        use Frame::*;
        app.configure_sets(
            Update,
            (
                // Cancel a lost drag before a synthetic release. Real releases
                // enter the same command batch as keys, ahead of those keys.
                Interrupt,
                Pointer,
                Keyboard,
                Commands,
                Feedback,
                // Stop and replacement commands invalidate ready work first.
                Jobs,
                Playback,
                Demonstration,
                // Even a single frame can contain several starts and finishes.
                Animation,
                Completion,
                Coaching,
                // View can rename an idle cube. Project its final orientation.
                View,
                Presentation,
            )
                .chain(),
        )
        .add_plugins((
            input::InputPlugin,
            actions::CommandPlugin,
            sound::FeedbackPlugin,
            game::SessionPlugin,
            coach::CoachPlugin,
            puzzle::AnimationPlugin,
            view::ViewPlugin,
            my_cube::MyCubePlugin,
        ));
    }
}
