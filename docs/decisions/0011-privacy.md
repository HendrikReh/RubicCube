# 0011 · Offline operation and diagnostics

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q16, Q17, Q29, Q48, Q49, Q79, Q81

Beads `RubicCube-7vl.2`, `RubicCube-7vl.10`, `RubicCube-7vl.11`, `RubicCube-7vl.13`

## Context

Scores, learning history and local paths belong to the user. Test automation, filesystem recovery, platform calls and diagnostic export cross boundaries that deserve explicit review.

## Decision

Keep normal operation offline. Bundle assets and exclude analytics, remote assets, accounts, remote crash reporting and automatic network update checks. Dependency checks and distribution tooling run outside gameplay.

Collect minimal local diagnostics with clear categories. Bound persistent logs if enabled. Export only on explicit request. Document included build, OS, chip and graphics fields. Omit personal paths, names, scores, private data and existing clipboard contents. Scripted runs must leave the real clipboard and personal save untouched.

Restrict unsafe code to reviewed boundaries, document safety conditions, validate FFI results and provide fallbacks. Treat malformed data as recoverable. Keep developer script and profiling capabilities outside distribution builds.

## Consequences and verification

Explicit copying limits automatic support information but gives the user control. Test redaction, offline startup, missing OS values, automation isolation and build feature selection. Run cargo-audit and cargo-deny for advisories, sources, licence compatibility and duplicates. Review exceptions and record database freshness.
