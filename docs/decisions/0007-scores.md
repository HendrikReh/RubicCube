# 0007 · Timing, scoring and history

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q6, Q19, Q20, Q35, Q36, Q37, Q38, Q39, Q40, Q45

Beads `RubicCube-7vl.1`, `RubicCube-7vl.4`, `RubicCube-7vl.6`

## Context

The current display truncates times to hundredths of a second. Comparing floating display values loses precision. A resettable assistance flag also allows helped attempts to become eligible again.

## Decision

Consume monotonic timestamps through an injectable clock. Compare exact durations and truncate to hundredths only for display. Start with the first intentional layer movement. Preserve the start timestamp for a committed drag and discard a cancelled drag. Stop at settlement of the final solving turn. Whole-cube rotation does not start the timer. Optional inspection defaults off, ticks over the last three seconds and starts the clock after 15 seconds or on an earlier intentional move. Omit formal competition penalties.

Focus loss leaves a manual clock running. Mark significant suspension as an interruption. Determine and test a reliable signal before choosing a cutoff. Lessons and demonstrations may pause safely.

Require a fully applied starting board, an eligible uninterrupted attempt and verified completion. Preserve disqualification reasons until a fresh setup. Reject records after any accepted Undo, hint, demonstration, takeover of human play, pause, manual playback step or interruption. Tutorials, practice, free play and incomplete setups never qualify. Camera and whole-cube rotations are allowed.

Store the best ten separately from up to 1,000 recent valid human solves per board. Trim the best and worst of the last 5 or 12 for averages. Keep legacy history visible and separate. For computer scores retain method, speed, moves, search, playback and total durations. Compare equivalent configurations and distinguish changes of speed within an attempt.

## Consequences and verification

This keeps the friendly timer while making eligibility testable. It does not certify local files against deliberate editing. Check exact ties, inspection boundaries, interruption, every disqualification path, record retention beyond 1,000 solves and reload.
