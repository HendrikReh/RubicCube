# 0017 · Confirmation owns physical progress

Accepted for [My Cube](../my-cube.md) · MC-Q7, MC-Q34, MC-Q35, MC-Q41, MC-Q42, MC-Q45, MC-Q71, MC-Q102

Beads `RubicCube-9v9.3`, `RubicCube-9v9.6`, `RubicCube-9v9.7`, `RubicCube-9v9.12`

## Context

The app can finish a demonstration while the real cube sits untouched. Advancing on animation completion would silently corrupt the next lesson.

## Decision

Gameplay owns the last confirmed position and grip, a pending instruction with its expected result, and an independent demonstration cursor. Render previews from copies. Store evidence scope separately as verified, partially verified, user-confirmed, uncertain or desynchronized. A manual confirmation is valid without sensors. A known contradiction suspends advancement.

```mermaid
stateDiagram-v2
    [*] --> Comparing
    Comparing --> Planning: accept legal position
    Planning --> Instructing: matched plan
    Instructing --> Waiting: show turn or regrip
    Waiting --> Waiting: replay or inspect
    Waiting --> Instructing: confirm unit and continue
    Waiting --> Recovering: mismatch or help
    Recovering --> Planning: agree on corrected position
    Waiting --> Paused: suspend
    Paused --> Comparing: resume
    Waiting --> Complete: confirm solved
    Comparing --> Complete: agree already solved
```

Allow pause or safe exit from every active phase. Resume with a comparison. Default to one turn per confirmation. Offer clearly delimited groups with a visible endpoint. Recheck session, revision, request and step identifiers on delivery and confirmation. Consume a pending unit once, emit one commit event and queue one checkpoint. A changed draft, correction, replacement, cancellation or suspension invalidates outstanding work. Loss of focus suppresses input and suspends capture.

## Consequences and verification

Follow [0004](0004-commands.md) and [0005](0005-solving.md). Test accepted and rejected transitions, late results, held keys, solved input, interrupted groups and resumed lessons. Replaying a demonstration, viewing history or partial evidence alone cannot earn progress. Physical attempts never enter virtual rankings.
