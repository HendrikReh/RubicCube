# Gameplay

The `gameplay` crate depends on `cube`. It has no graphics, storage or system
clock dependency. The Bevy adapter in [game.rs](../crates/app/src/game.rs)
supplies monotonic time and executes asynchronous work. The app owns the
camera, interpolation, input, sound and the persisted score format.

## Identifiers

[BoardId and ChapterId](../crates/gameplay/src/lib.rs) validate keys at the
boundary. The board named `random` and the twelve built-in pattern IDs retain
their saved names. Free play and practice have no board. A chapter's key is
independent of its displayed title. The schema 2 progress prefix still uses
the existing ten-chapter order.

A `PositionId` combines the session and the position revision. Replacement
starts a new session even if the puzzle looks identical. A settled turn
changes its revision. An app job captures the pair before starting work.
A late completion for a different pair has no authority over the current cube.
