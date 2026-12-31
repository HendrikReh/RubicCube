# 0027 · Independent evidence for learning and recognition

Accepted for [My Cube](../my-cube.md) · MC-Q77, MC-Q78, MC-Q79, MC-Q111, MC-Q112, MC-Q113, MC-Q114, MC-Q115

Beads `RubicCube-9v9.1`, `RubicCube-9v9.10`, `RubicCube-9v9.12`, `RubicCube-9v9.14`, `RubicCube-9v9.15`, `RubicCube-9v9.16`

## Context

A test that copies the expected cube into the observed cube cannot reveal a mistaken instruction. A high per-sticker success rate can also conceal a poor six-face capture rate.

## Decision

Use replayable seeds and a separately maintained simulated physical cube. Exercise wrong moves, wrong grips, interruptions and stale confirmations. Retain minimized failing traces with the build identity. Use independent ground truth and report rejected and abandoned attempts.

| Evidence | Minimum and verdict |
|---|---|
| Sticker boundary | 100,000 legal and 10,000 known-invalid cases across all 24 holds. Require exact legal round trips, zero known-invalid acceptance and zero panics. |
| Physical simulation | 100,000 commands, 10,000 guided solves and 10,000 recovery scenarios. Every mismatch must be resolved correctly or safely suspended. |
| Durability | 1,000 save/restore cycles and 60 minutes of teaching. No lost confirmed progress after acknowledged durable writes or cross-session corruption. |
| Physical use | At least 30 real solves including the owner’s cube. Include beginners, partial starts, patterns, errors, pause, help and independent work. Record clarity, confusion, completion and failures. Require 100% agreement for correctly entered manual positions. |
| Enabled capture | 1,000 simulated and 100 hardware start/stop cycles, 60 minutes of live capture. No stale commits, retained camera or unbounded growth. |
| Recognition per offered source | ≥ 99.5% correct individual stickers, ≥ 90% exact complete first attempts and ≥ 99% exact after guided correction. Zero silent corrections or accepted known-invalid positions. |

Separate development, calibration, validation, held-out and regression groups by physical cube, device and session. Freeze the classifier before held-out evaluation. Obtain consent, strip unnecessary metadata and keep personal images out of source control. Include stickerless and stickered cubes, different finishes, glare, occlusion, rotations, backgrounds and lighting. Report denominators, confidence, failures and coverage gaps by supported configuration. Count rejected cells and failed attempts in end-to-end rates. Separate manual repairs from recognition accuracy.

## Consequences and verification

Capture deterministic references before UI migration and compare at 1× and 2×. Cover start, profile, entry, unfolded review, invalid input, correction, confirmation, instruction, regrip, final twist, recovery, pause, resume, progress and summary. Add each selected optional screen. Exercise small windows, symbols and reduced motion. Log incomplete runs including [the existing navigation issue](../performance.md) `RubicCube-b9q`. Simulation, screenshots and hardware trials each need their own verdict.
