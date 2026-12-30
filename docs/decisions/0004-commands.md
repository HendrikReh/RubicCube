# 0004 · Commands, events and turn history

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q11, Q21, Q39, Q46, Q56

Beads `RubicCube-7vl.1`, `RubicCube-7vl.4`, `RubicCube-7vl.5`, `RubicCube-7vl.8`

## Context

Keyboard input can currently append directly to the animation queue. A counter for pending undos can then suppress the wrong completion. Playback can also announce the next turn too early.

## Decision

Map buttons, shortcuts, scripted actions and committed gestures to typed gameplay commands. Keep camera movement and pointer interpolation in app. Gameplay accepts or rejects each intent and emits events for motion, presentation, sound and persistence. Separate intent, start and settlement. Give completions enough identity to associate them with their command and session exactly once.

Undo removes the most recent pending player turn first. Otherwise let an active player turn settle and reverse it, or reverse the last committed player turn. Reserve each reversal once, including under repeated Undo. Reject Undo with no player intent. An accepted Undo disqualifies immediately. Setup, demonstrations and coach moves never become ordinary player history.

Keep fast keyboard buffering. Playback distinguishes scheduled, active and completed turns. Only settlement advances the displayed completed count. Keep the active group, text and highlighted pieces consistent through pause, reverse and group boundaries.

## Consequences and verification

Direct queue manipulation would be shorter but allows input paths to disagree. Compare equivalent command traces across devices. Test R followed by U and Undo before U settles, a burst crossing a chapter boundary, and two completions in one frame.
