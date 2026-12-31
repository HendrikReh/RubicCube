# 0028 · One candidate with independently qualified capabilities

Accepted for [My Cube](../my-cube.md) · MC-Q117, MC-Q118, MC-Q119, MC-Q120

Beads `RubicCube-9v9.15`, `RubicCube-9v9.16`

## Context

RubicCube already has compatibility, upgrade, documentation, bundle and readiness checks. A second release process would allow different builds to pass different halves of the journey.

## Decision

Make the complete offline manual path a 1.0 requirement under [the existing programme](../programme.md). Use one candidate identity, dependency lock, local feature manifest and evidence set. Keep development tools, automation, fixtures and disabled integrations out of ordinary distribution. A learner must be able to enter, correct, confirm, learn, recover, resume and finish without granting camera or microphone access.

| Capability in the candidate | Evidence required in Beads |
|---|---|
| Manual teaching, storage, accessibility and learning | MC15 core `RubicCube-9v9.15.5` and MC16 handoff `RubicCube-9v9.16.4` |
| Live camera import | `RubicCube-9v9.15.6` for the supported device set |
| Photograph import | `RubicCube-9v9.15.7` independently of live capture |
| Camera verification | `RubicCube-9v9.15.8` including live camera qualification |
| Spoken prompts | `RubicCube-9v9.13.4` with local silent fallback |
| Voice commands | Future feasibility only under `RubicCube-9v9.13.5`. Exclude from this candidate. |

At MC16 record enabled, excluded and deferred capabilities, evidence IDs, tested hardware, permissions and limitations. Verify binary, UI, local help and packaging agree. Review selected evidence at E14.3 and record the 1.0 decision at E14.4. Hold if required or selected evidence is missing. Removing a feature requires rechecking the changed candidate.

## Consequences and verification

Use task dependencies for mandatory checks and related links for selectable capabilities. The parent epic can stay open after manual acceptance. Require the documentation audit, package rehearsal, upgrade tests and integrated solve on the same revision. A readiness decision grants no authority to publish, sign for distribution, sync or merge.
