# 0020 · Private sessions, durable checkpoints and exchange

Accepted for [My Cube](../my-cube.md) · MC-Q37, MC-Q38, MC-Q72, MC-Q73, MC-Q74, MC-Q103, MC-Q104, MC-Q105

Beads `RubicCube-9v9.4`, `RubicCube-9v9.8`, `RubicCube-9v9.15`

## Context

A learner can put a cube down for days, move it while the app is closed, or own several cubes. A damaged draft must leave the [version 4 save](../persistence.md) and other sessions usable.

## Decision

Under the app data root use independently versioned `physical/index.json`, `physical/sessions/<id>.json` and `physical/calibration/<id>.json`. Keep profiles and active, completed and archived membership in the index with recoverable session metadata. Use opaque IDs independent of display names. Rebuild a missing index from validated records. Preserve incompatible versions for recovery.

Persist each acquisition stage and confirmed turn, group, grip, correction or objective. Include source revision, scheme, draft or initial position, confirmed history and position, checkpoint, stable teaching IDs, protected sequence context, assistance and learning history. Discard demonstration cursors and outstanding jobs. Order writes by revision. Reuse [0008](0008-persistence.md) locking, bounded parsing, same-directory replacement, backup and recovery. Show failed writes and retain dirty state for retry.

On resume show the expected cube and grip. Offer a match, entry of extra moves, rescan or a new session. Check replay before activation. Allow separate deletion of profiles, history, sessions and calibration with clear backup consequences. Support explicit versioned `.rubiccube` documents containing scheme, position and confirmed history. Validate imports into a new local identity before any replacement. Exclude source media, paths and device IDs.

## Consequences and verification

Start with provisional caps of 32 profiles, 64 calibrations, 100 saved sessions including eight active, 2 MiB per session, 256 KiB per calibration and 10,000 confirmed operations per session. Warn before limits and offer export or deliberate cleanup. Never silently evict. Test corruption, oversized input, traversal, replay mismatch, redirected writes, interrupted replacement, disk failures and concurrent owners with disposable fixtures.
