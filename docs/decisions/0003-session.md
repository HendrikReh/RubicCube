# 0003 · Gameplay state and replacement

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q6, Q10, Q21, Q55, Q56

Beads `RubicCube-7vl.1`, `RubicCube-7vl.4`, `RubicCube-7vl.5`

## Context

A cleared setup queue can currently turn a partial scramble into a qualifying attempt. Independent flags also permit a tutorial, playback and an unrelated setup to compete for the same cube.

## Decision

Represent the lifecycle with Rust enums whose variants hold their own required data. Settings remain orthogonal. Entry into Ready or Inspecting needs confirmation that the requested setup was applied in full. An empty queue alone proves only that no turns remain.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Preparing
    Preparing --> Mixing
    Mixing --> Ready
    Mixing --> Inspecting
    Mixing --> Tutorial
    Idle --> Tutorial
    Inspecting --> Solving
    Ready --> Solving
    Idle --> Computing
    Ready --> Computing
    Inspecting --> Computing
    Solving --> Computing
    Computing --> Playback
    Playback --> Paused
    Paused --> Playback
    Solving --> Completed
    Playback --> Completed
    Tutorial --> Idle
    Completed --> Idle
```

The diagram shows principal paths. From any applicable state Reset clears pending work and returns a solved, untimed cube. A new setup supersedes the session. Stop during setup abandons the board. Stop during a solve returns to untimed free play. Hiding a hint keeps the current attempt ineligible. A lesson or demo owns an untimed session. Reject invalid transitions without side effects.

## Consequences and verification

This requires explicit transition tests, including exceptional exits, in place of scattered boolean checks. Fix the original eight failures in the existing design first. Replay those scenarios against the extracted session and cover every defined edge.
