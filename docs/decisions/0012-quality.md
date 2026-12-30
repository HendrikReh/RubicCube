# 0012 · Testing, delivery and release gates

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q7, Q22, Q23, Q25, Q50, Q52, Q53, Q54, Q68, Q69, Q70, Q71, Q72, Q78, Q79, Q80, Q81, Q82, Q83, Q84, Q85

Beads `RubicCube-7vl.1`, `RubicCube-7vl.11`, `RubicCube-7vl.12`, `RubicCube-7vl.13`, `RubicCube-7vl.14`

## Context

The baseline had 34 passing tests but missed eight cross-system defects. A successful build alone cannot establish gameplay correctness, data safety or release readiness.

## Decision

Write failing tests first for gameplay changes and confirmed defects, verify the expected failure, make the tests pass and then refactor. On every pull request run formatting, strict Clippy, locked tests, Rustdoc, minimum Rust, dependency checks and documentation validation. Require typed errors for recoverable failures across layers. Reserve production unwraps and panics for justified internal invariants. Run portable suites on Linux and app integration and release builds on macOS. Pin CI actions and use least privilege. Test workflows without publishing secrets. Keep Cargo commands available alongside just recipes.

Measure coverage before enforcing thresholds. Aim for 90% line coverage in cube, gameplay and persistence. Exercise every defined transition and all confirmed defects. Use deterministic clocks, seeds and isolated file fixtures. Capture solved, scrambled, moving, hinted, playback, tutorial, mistake, scores, About and minimum-size views at representative Retina scales. Review differences with documented tolerances.

Run long checks separately. Include 10,000 search solves, 10,000 teaching solves, 100,000 gameplay commands, 1,000 save cycles and 1,000 rapid setup cancellations, plus 60 minutes of graphical playback and 100 launch/quit cycles.

Release requires passing gates, zero critical or high correctness defects, migration and compatibility evidence, investigated performance changes, verified supported systems and bundle, and matching docs. Public distribution additionally requires signed, notarised and verified artefacts. Prepare the versioned archive, SHA-256 checksum, release notes, licence, acknowledgements, minimum OS and provenance.

## Consequences and verification

Use incremental local milestones and independent reviews instead of a single rewrite. Report unrun gates as pending and keep blocking issues open. A verified local bundle is useful for rehearsal. Public release remains a separate decision. See the programme for authority, issue closure and reporting.
