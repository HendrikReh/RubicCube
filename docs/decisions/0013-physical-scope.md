# 0013 · My Cube and its ownership boundaries

Accepted for [My Cube](../my-cube.md) · MC-Q1, MC-Q2, MC-Q3, MC-Q4, MC-Q9, MC-Q10, MC-Q11, MC-Q12, MC-Q13, MC-Q30, MC-Q40, MC-Q70, MC-Q81, MC-Q82, MC-Q83, MC-Q84, MC-Q85, MC-Q100, MC-Q116

Beads `RubicCube-9v9.2`, `RubicCube-9v9.5`, `RubicCube-9v9.6`, `RubicCube-9v9.9`, `RubicCube-9v9.10`, `RubicCube-9v9.11`, `RubicCube-9v9.13`, `RubicCube-9v9.16`

## Context

A learner has a scrambled physical 3×3×3 and usually has no scramble history. The app needs to explain a solve from the stickers they can see. Existing Play, Learn, Tutorial and Scores must remain usable.

## Decision

Add **My Cube** between Play and Learn, with its own start and resume actions. Preserve the existing four shortcuts. Offer a quick unnamed session or a named cube profile, a recent session and a way to manage saved cubes. Guard a switch away from unfinished work. Keep acquisition, correction, validation, final 3D comparison, instruction, recovery and summary in one workspace with a full-screen option.

Start with manual entry of all six faces. Allow replay of a known scramble from solved with an explicit initial hold and a final comparison. Offer photos, Mac or USB camera and a compatible iPhone through the system only when qualified. Manual use works offline with no account, phone, permission or network. Defer smart cubes, a companion app, other puzzle sizes and remote processing.

Default to **Teach me**. Offer Guide me, Hint, full playback for study and Short solution with its search budget and no optimality claim. All modes share a single confirmed physical history.

Extend [0002](0002-workspace.md). The portable `acquisition` crate depends on `cube`. A separate optional `vision` library works on pixels. The app owns device access, UI, jobs, persistence and the conversion from vision values to draft observations. Gameplay depends on cube and owns teaching policy. Exchange a validated position and grip at the boundary. Keep Bevy and Apple APIs outside all four portable crates.

## Consequences and verification

Run a complete unknown scramble with no camera available. Verify the four original routes, returning to a draft, switching profiles, shortcuts, capability visibility and the dependency tree. An unsupported acquisition option stays out of the shipped UI.
