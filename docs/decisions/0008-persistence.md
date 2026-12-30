# 0008 · Save compatibility, single ownership and recovery

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q16, Q20, Q41, Q42, Q43, Q44, Q45

Beads `RubicCube-7vl.1`, `RubicCube-7vl.2`, `RubicCube-7vl.6`, `RubicCube-7vl.7`, `RubicCube-7vl.14`

## Context

The unversioned save contains a maximum chapter count and historical results with uncertain provenance. A read or rename error can currently be followed by writing defaults over the original.

## Decision

Retain JSON and the existing Application Support location. Use one top-level schema version, initially 2, with settings, tutorial progress and scores. Keep storage DTOs in app. Migrate unversioned files explicitly, preserving identifiers, settings, timestamps, board history and the visible chapter prefix. Mark old results and achievements as legacy. Never infer independent completion or verified eligibility from historical data.

Select an isolated automation path before any access to a personal save. For interactive use obtain exclusive writer ownership before recovery or mutation. Additional instances run visibly read-only. Distinguish missing, unreadable, malformed, unsupported and valid saves. Validate bounds and identifiers before accepting data. Preserve newer versions without rewriting.

Write a validated sibling temporary file and replace atomically. Retain two previous validated generations where available. Protect malformed input under unique recovery names. If recovery fails, preserve the original and disable unsafe writes. Show the user read-only status, errors and unsaved changes.

## Consequences and verification

A database adds unnecessary migration and distribution complexity at this scale. A single fixed backup is insufficient when successive loads fail. Test old fixtures, repeated migration, failed recovery and replacement, writer contention, interrupted writes and isolated script launches.
