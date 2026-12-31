# 0025 · Coaching controls at arm’s length

Accepted for [My Cube](../my-cube.md) · MC-Q33, MC-Q36, MC-Q59, MC-Q60, MC-Q62, MC-Q63

Beads `RubicCube-9v9.5`, `RubicCube-9v9.6`, `RubicCube-9v9.8`, `RubicCube-9v9.13`

## Context

During a turn both hands can be occupied. A learner may read the next instruction from a distance, have difficulty distinguishing stickers or need to suppress animation.

## Decision

Offer large text and targets, full-screen view, high contrast, non-colour symbols and names, clear focus, keyboard navigation, adjustable speed and reduced motion. Show plain language alongside notation in the physical hold. Let the learner independently toggle arrows, highlights, previews and explanatory cues. Keep a static alternative. Changing control placement or handed layout never reverses a move.

| Physical coaching key | Action |
|---|---|
| Space or Return | Explicitly confirm the current eligible unit once |
| Left | Review without modifying the physical history |
| Right | Advance where permitted, respecting confirmation |
| R | Replay the demonstration |
| H | Request help |
| Escape | Pause or dismiss the active overlay |
| Command-Z | Undo the focused edit or open the appropriate recovery action |

Route input to the focused context first. Suppress repeats and cross-screen key presses. Keep Play bindings intact. Optional local speech uses available system voices and cancels outdated utterances. Always provide visible instructions. Voice commands require a separate later decision about recognition, permissions and accidental confirmation.

## Consequences and verification

Complete manual entry, mistake recovery, resume and solving with keyboard alone and audio disabled. Check both display scales, minimum window, fullscreen changes, focus traps and unavailable voices. A missing optional service must leave every physical step possible.
