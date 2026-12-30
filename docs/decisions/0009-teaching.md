# 0009 · Lessons, coaching and progress

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q4, Q30, Q33, Q34, Q42, Q57

Beads `RubicCube-7vl.1`, `RubicCube-7vl.7`, `RubicCube-7vl.12`

## Context

The user can enter any chapter, yet a single counter implies that every earlier chapter is complete. A queued turn can arrive as a lesson changes task.

## Decision

Keep compile-time checked Rust content organised by topic and chapter. Give chapters, practice stages and instructional steps stable identifiers. Keep task evaluation, mistake recovery, replanning and progression inside gameplay. Render explanations, active turns and highlights in app. Guard completed or pending transitions before indexing the next task. H and Show me can start only an executable demonstration.

Track availability, in-progress work and assisted or independent completion for each chapter and practice stage. Permit arbitrary entry and reordering. Preserve independent achievement on subsequent assisted attempts. Keep legacy progress visible without guessing how earlier chapters were completed.

Keep ten chapters, seven stages, the existing Learn topics and current teaching content. Validate sequences and stage transitions independently of rendering.

## Consequences and verification

External content loaders and localisation would add parsing and compatibility work. Defer them until needed. Test a fresh chapter 3 completion, early extra turns, empty goals, incorrect half turns, step boundaries and resumption after a save.
