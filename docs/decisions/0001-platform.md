# 0001 · Apple silicon and macOS

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q1, Q2, Q4, Q18, Q48, Q79, Q80

Beads `RubicCube-7vl.10`, `RubicCube-7vl.13`, `RubicCube-7vl.14`

## Context

The desktop app relies on Metal, macOS system fonts and window behaviour. The mathematical engine is also useful in headless tests. A wider platform matrix would consume time needed to validate a public release.

## Decision

Target a polished, offline 3×3×3 app for Apple silicon Macs. Prioritise the local Mac16,11 with Apple M4 Pro for the first production release. Retain the M1 compiler target for compatibility. Test the minimum OS claimed by the bundle before distribution. Keep the existing visual identity. Future training modes and timed challenges use the same cube model.

Confine paths, clipboard, fonts, system information, lifecycle and power management to app adapters. Keep the scheduler hint behind a small platform boundary. It requests a preference and cannot promise a particular CPU core. Make unsafe preconditions and failure paths reviewable. The portable crates must build without macOS frameworks.

Separate developer, isolated automation and distribution builds. Local builds require no distribution credentials. Public binaries require Developer ID signing, notarisation and verification. Keep secrets outside the repository.

## Consequences and verification

Defer cross-platform UI, arbitrary cube sizes, a plugin API and App Store distribution. Extra isolation costs some adapter code. It permits portable domain tests and a focused macOS release matrix. Exercise startup, repeated shutdown, missing system information and the real minimum OS. See ADR 0012 for release evidence.
