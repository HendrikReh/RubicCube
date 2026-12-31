# 0019 · Diagnose disagreement without guessing a move

Accepted for [My Cube](../my-cube.md) · MC-Q8, MC-Q27, MC-Q28, MC-Q46, MC-Q47, MC-Q48, MC-Q49, MC-Q50

Beads `RubicCube-9v9.2`, `RubicCube-9v9.7`, `RubicCube-9v9.12`

## Context

The user can forget to confirm, confirm twice, rotate a face diagram, turn the wrong layer or lose their grip. Several explanations can give the same view.

## Decision

Pause and compare the last agreement, expected result and observations. Offer “I didn’t turn”, “I already did it”, “I turned something else” and “I’m lost”. Reviewing a step only moves the cursor. Repairing a mistaken confirmation changes the recorded history after agreement. Undoing a real move displays its inverse and waits for physical confirmation.

For capture errors check inventory and piece conflicts, then enumerate quarter rotations of affected faces with deduplication and a work limit. Show highlighted cells and a before/after preview. Ask the user to recheck the affected pieces and scheme before explaining a mechanically impossible arrangement. Never silently repaint, even for one legal candidate.

For a move error search no action, regrip, wrong face, direction or half-turn before expanding to two and three unexpected turns. Bound nodes and elapsed time, support cancellation, deduplicate equivalent states and rank by evidence. Request a sticker or view that separates remaining candidates. Offer correction, confirmed continuation, a return to a checkpoint or a full rescan. Revalidate and replan only after explicit agreement.

## Consequences and verification

Preserve the previous checkpoint on timeout, ambiguity, cancellation or device loss. Test every interruption of the final corner sequence, similar views, false confirmations, wrong grips and out-of-budget traces. Recovered sessions must either resume consistently or stay visibly paused.
