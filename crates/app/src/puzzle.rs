//! The cube being played with: its state, the turns waiting to be made and the
//! one in motion.

use bevy::prelude::*;
use cube::{Axis, Cube, Layers, Rot, Turn};
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

/// Who asked for a turn. Decides how fast it is and what it counts as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Player,
    /// An inverse requested by Undo, or a turn already scheduled for reversal.
    Undo,
    /// Mixing up the cube before a solve.
    Setup,
    /// The computer solving, a demonstration, or the coach showing a step.
    Computer,
}

/// A turn has started to move.
#[derive(Message, Clone, Copy, Debug)]
pub struct TurnBegan {
    pub turn: Turn,
    pub by: By,
}

/// A turn has come to rest and is part of the cube's state.
#[derive(Message, Clone, Copy, Debug)]
pub struct TurnFinished {
    pub turn: Turn,
    pub by: By,
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    /// Follows the pointer.
    Held,
    /// Eases from one angle to another. `turn` is what it amounts to, if anything.
    Settling { from: f32, to: f32, time: f32, duration: f32, turn: Option<Turn> },
}

/// Layers on the move.
#[derive(Clone, Copy, Debug)]
pub struct Active {
    pub axis: Axis,
    pub layers: Layers,
    /// Radians about +axis.
    pub angle: f32,
    motion: Motion,
    by: By,
}

impl Active {
    pub fn contains(&self, position: [i8; 3]) -> bool {
        self.layers.contains(position[self.axis.index()])
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_axis_angle(axis_vector(self.axis), self.angle)
    }
}

pub fn axis_vector(axis: Axis) -> Vec3 {
    match axis {
        Axis::X => Vec3::X,
        Axis::Y => Vec3::Y,
        Axis::Z => Vec3::Z,
    }
}

#[derive(Resource, Default)]
pub struct Puzzle {
    /// State after every finished turn.
    pub cube: Cube,
    queue: VecDeque<(Turn, By)>,
    active: Option<Active>,
}

impl Puzzle {
    pub fn active(&self) -> Option<&Active> {
        self.active.as_ref()
    }

    /// Nothing is moving and nothing is waiting to move.
    pub fn is_idle(&self) -> bool {
        self.active.is_none() && self.queue.is_empty()
    }

    pub fn push(&mut self, turn: Turn, by: By) {
        self.queue.push_back((turn, by));
    }

    fn queued_player_turn(&self) -> Option<usize> {
        self.queue.iter().rposition(|(_, by)| *by == By::Player)
    }

    fn moving_player_turn(&self) -> Option<Turn> {
        match self.active? {
            Active { by: By::Player, motion: Motion::Settling { turn, .. }, .. } => turn,
            _ => None,
        }
    }

    pub fn is_held(&self) -> bool {
        self.active.is_some_and(|active| matches!(active.motion, Motion::Held))
    }

    pub fn has_pending_player_turn(&self) -> bool {
        self.queued_player_turn().is_some() || self.moving_player_turn().is_some()
    }

    /// Prefer the last key still waiting, then the turn already moving.
    pub fn undo_pending(&mut self) -> bool {
        if let Some(index) = self.queued_player_turn() {
            self.queue.remove(index);
            return true;
        }
        if let Some(turn) = self.moving_player_turn() {
            // Reserve both halves now so another Undo cannot pick either one.
            self.active.as_mut().expect("turn in motion").by = By::Undo;
            self.queue.push_front((turn.inverse(), By::Undo));
            return true;
        }
        false
    }

    /// Drops everything in motion and replaces the cube.
    pub fn reset(&mut self, cube: Cube) {
        self.queue.clear();
        self.active = None;
        self.cube = cube;
    }

    /// Forgets the turns that have not started yet.
    pub fn clear_queue(&mut self) {
        self.queue.clear();
    }

    /// Stop leaves the board in play. Finish reversals already taken out of history.
    pub fn stop_queue(&mut self) {
        self.queue.retain(|(_, by)| *by == By::Undo);
    }

    /// Takes hold of some layers. Fails while something else is moving.
    pub fn grab(&mut self, axis: Axis, layers: u8) -> bool {
        if !self.is_idle() {
            return false;
        }
        let Ok(layers) = Layers::try_from(layers) else { return false };
        self.active =
            Some(Active { axis, layers, angle: 0.0, motion: Motion::Held, by: By::Player });
        true
    }

    pub fn drag_to(&mut self, angle: f32) {
        if let Some(active) = &mut self.active
            && matches!(active.motion, Motion::Held)
        {
            active.angle = angle.clamp(-2.2 * FRAC_PI_2, 2.2 * FRAC_PI_2);
        }
    }

    /// Lets go of the held layers, which settle on a quarter turn. `speed` is in
    /// radians per second. Returns the turn this will amount to.
    pub fn release(&mut self, speed: f32) -> Option<Turn> {
        let active = self.active.as_mut()?;
        if !matches!(active.motion, Motion::Held) {
            return None;
        }
        let quarters = quarters_for(active.angle, speed);
        let to = quarters as f32 * FRAC_PI_2;
        let turn = Turn::new(active.axis, active.layers, quarters);
        let distance = (to - active.angle).abs() / FRAC_PI_2;
        active.motion = Motion::Settling {
            from: active.angle,
            to,
            time: 0.0,
            duration: 0.05 + 0.09 * distance,
            turn,
        };
        turn
    }

    /// The same cube seen after walking around it: every name changes, nothing
    /// moves. Only possible while idle.
    pub fn rename(&mut self, by: &Rot) {
        debug_assert!(self.is_idle());
        self.cube = self.cube.reoriented(by);
    }
}

/// How many quarter turns a layer let go at `angle` should settle on.
fn quarters_for(angle: f32, speed: f32) -> i8 {
    let coasting = angle + (speed * 0.10).clamp(-0.7, 0.7);
    // A third of a quarter turn is enough to go for the next one.
    let quarters = (coasting.abs() / FRAC_PI_2 + 0.67).floor();
    (quarters * coasting.signum()).clamp(-2.0, 2.0) as i8
}

/// Seconds per quarter turn of the computer's and the player's turns.
#[derive(Resource)]
pub struct Pace {
    pub computer: f32,
}

fn duration(turn: Turn, by: By, waiting: usize, pace: &Pace) -> f32 {
    let quarters = turn.quarters().unsigned_abs() as f32;
    // A half turn takes less time than two quarter turns.
    let size = if quarters > 1.0 { 1.5 } else { 1.0 };
    match by {
        By::Setup => 0.055 * size,
        By::Computer if turn.is_whole_cube() => (pace.computer * 1.3).max(0.25) * size,
        By::Computer => pace.computer * size,
        By::Player | By::Undo if turn.is_whole_cube() => 0.22 * size,
        // Catch up when keys come in faster than the layers move.
        By::Player | By::Undo => 0.11 * size / (1 + waiting) as f32,
    }
}

/// Moves the active layers and starts the next waiting turn.
pub fn advance(
    time: Res<Time>,
    pace: Res<Pace>,
    mut puzzle: ResMut<Puzzle>,
    mut began: MessageWriter<TurnBegan>,
    mut finished: MessageWriter<TurnFinished>,
) {
    if puzzle.is_idle() {
        return;
    }
    let puzzle = &mut *puzzle;
    let mut left = time.delta_secs();
    // More than one short turn can fit into a frame.
    loop {
        if puzzle.active.is_none() {
            let Some((turn, by)) = puzzle.queue.pop_front() else { return };
            puzzle.active = Some(Active {
                axis: turn.axis(),
                layers: turn.layers(),
                angle: 0.0,
                motion: Motion::Settling {
                    from: 0.0,
                    to: turn.quarters() as f32 * FRAC_PI_2,
                    time: 0.0,
                    duration: duration(turn, by, puzzle.queue.len(), &pace),
                    turn: Some(turn),
                },
                by,
            });
            began.write(TurnBegan { turn, by });
        }
        let active = puzzle.active.as_mut().expect("set above");
        let Motion::Settling { from, to, time, duration, turn } = &mut active.motion else {
            return;
        };
        *time += left;
        if *time < *duration {
            let t = *time / *duration;
            let eased = t * t * (3.0 - 2.0 * t);
            active.angle = from.lerp(*to, eased);
            return;
        }
        left = *time - *duration;
        let (turn, by) = (*turn, active.by);
        puzzle.active = None;
        if let Some(turn) = turn {
            puzzle.cube.apply(turn);
            finished.write(TurnFinished { turn, by });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_drags_and_invalid_layers_do_not_create_turns() {
        let mut puzzle = Puzzle::default();
        for mask in [0, 5, 8, 255] {
            assert!(!puzzle.grab(Axis::X, mask));
        }
        assert!(puzzle.grab(Axis::Y, 2));
        assert_eq!(puzzle.release(0.0), None);
    }

    #[test]
    fn letting_go_settles_on_the_nearest_sensible_turn() {
        assert_eq!(quarters_for(0.1, 0.0), 0);
        assert_eq!(quarters_for(0.6, 0.0), 1);
        assert_eq!(quarters_for(-0.6, 0.0), -1);
        assert_eq!(quarters_for(FRAC_PI_2, 0.0), 1);
        assert_eq!(quarters_for(2.2, 0.0), 2);
        assert_eq!(quarters_for(0.2, 6.0), 1, "a flick carries on");
        assert_eq!(quarters_for(0.5, -6.0), 0, "a flick back cancels");
    }
}
