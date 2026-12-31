# 0015 · Editable evidence before a confirmed position

Accepted for [My Cube](../my-cube.md) · MC-Q16, MC-Q17, MC-Q18, MC-Q19, MC-Q25, MC-Q99, MC-Q101

Beads `RubicCube-9v9.2`, `RubicCube-9v9.5`, `RubicCube-9v9.11`

## Context

An incomplete face can be useful evidence. Rendering it as a valid engine cube would let an unfinished edit reach the planner.

## Decision

Use a portable acquisition draft with six oriented face grids, a centre-to-colour map, source and face revisions. Represent unknown cells explicitly. For each value retain observed, inferred or user-confirmed provenance, confidence and source. Keep a confirmed draft revision distinct from a validated candidate. Only the current confirmed candidate may start a physical session.

Choose top and front references and establish the six centre labels, including custom schemes. Lock centres during painting. Show remaining colour counts, current face and orientation, a rotatable preview and an unfolded review. Support keyboard and pointer entry, paint and drag, erase, clear, undo and redo, face rotation, retake and return to a face. Warn before invalidating edits. A retake replaces only the selected evidence. Confirm before discarding manual overrides.

Use the same draft for known sequences, photos and live observations. Parse notation completely and display errors at the input. Check inventory and partial pieces after edits, then run [0014](0014-facelet-import.md) on complete candidates. Retain the source observations through suggested repairs.

## Consequences and verification

Changing a scheme or affected face invalidates old validation results. Test source changes, interrupted entry, overfilled colours, swapped schemes, missing cells and isolated retakes. Verify that every route ends with a learner comparing the real cube with the preview.
