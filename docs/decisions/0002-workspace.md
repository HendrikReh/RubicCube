# 0002 · Three internal Rust crates

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q3, Q8, Q9, Q28, Q46, Q47, Q56, Q57, Q58

Beads `RubicCube-7vl.4`, `RubicCube-7vl.8`, `RubicCube-7vl.12`

## Context

At daeb868, cube has no graphics dependencies. The Bevy app owns both gameplay policy and presentation. Testing their interaction currently requires application resources.

## Decision

Keep cube responsible for legal positions, moves, patterns, solving and teaching algorithms. Introduce gameplay for session state, clocks, history, rules, coaching and score decisions. Keep app responsible for Bevy, platform services, rendering, audio, input, task execution and storage. It may read cube types for presentation. Use private internals and a small documented API. All crates remain internal.

Extract identifiers first, then timing and eligibility, lifecycle, history, jobs, playback, coaching and final command integration. Keep each step buildable and remove the previous owner when switching. Keep major dependency upgrades separate.

Use focused plugins with named system sets. Split panel projections along change boundaries. A clock tick should leave navigation, scroll and unrelated widgets intact. Preserve the loaded font handle, window lifetime workaround and UI ordering until replacements pass targeted tests.

## Consequences and verification

A fourth services crate or a crate per plugin would increase coordination without a current consumer. A single app crate would leave policy coupled to Bevy. Verify the dependency direction with cargo tree, compare event traces and repeat deterministic visual scenarios.
