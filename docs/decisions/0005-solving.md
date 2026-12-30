# 0005 · Solver requests, cancellation and result validation

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q5, Q12, Q13, Q15, Q30, Q31

Beads `RubicCube-7vl.1`, `RubicCube-7vl.3`, `RubicCube-7vl.5`, `RubicCube-7vl.9`

## Context

A solver result is expressed in the input orientation. The view can rename the cube during search. The 250 ms search also buys little average improvement on the reviewed sample.

## Decision

Define a narrow request and validated result for search. Keep instructional planning separate, with explanations and piece focus. Share limits, cancellation and errors where their semantics match. Keep the current two algorithms. Defer additional methods until there is a consumer.

Capture the session, relevant cube revision, orientation and request identity. Invalidate superseded work immediately and support cooperative cancellation within both phases. Preserve the requested coordinate frame or explicitly transform a matching result into the current frame. Discard stale completions and late errors. Validate the full plan on a copy before playback. Test the live cube again before completion and scoring.

Use **Short solution** for the best result found with a 100 ms soft search budget and target zero. Retain the existing persisted identifier and the 250 ms benchmark. The budget limits optimisation effort. Cancellation is a separate outcome. Never claim optimality or substitute an unverified empty result.

## Consequences and verification

Freezing logical renaming during search is simpler than remapping every result. Either implementation must allow visual inspection and pass a delayed Tetris search across a corner. Reusable workers require profiling evidence. See ADR 0010.
