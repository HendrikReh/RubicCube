# Solver orientation and validation

The two-phase solver returns turns in the orientation it received. The
layer-by-layer planner also names faces relative to its starting cube.
Moving the camera view across a corner normally renames the cube, queued
playback and player history together. A worker cannot see those changes.

During computation the view can move, but logical renaming waits until the
result has been collected. Before playback, the app applies all the returned
turns to a copy of the current cube. An invalid solution leaves the original
cube in untimed free play. After loading, the view can rename the cube and
playback together again whenever the puzzle is at rest.

A second check tests the live cube at the end of playback. Finishing the list
of moves alone cannot earn a score. The [regression cases](../crates/app/src/game/tests/solving.rs)
cover both methods across a corner, an invalid response and truncated playback.
