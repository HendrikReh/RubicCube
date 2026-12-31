# 0026 · Resource budgets on the priority M4 Pro

Accepted for [My Cube](../my-cube.md) · MC-Q68, MC-Q108, MC-Q109, MC-Q110

Beads `RubicCube-9v9.9`, `RubicCube-9v9.14`, `RubicCube-9v9.15`

## Context

[Milestone 9](../performance.md) measured the first production target and left a frame-pacing investigation open. Physical coaching adds image processing, checkpoint writes and recovery searches with different workloads.

## Decision

Use the local Mac16,11 M4 Pro, release builds, fixed seeds, explicitly selected features and isolated data. Run serially on a quiet machine. Compare the M9 baseline, an inactive My Cube build, manual teaching and each offered capture mode. Alternate run order. Separate cold and warm runs, rendering, presentation and end-to-end response. Record OS, toolchain, commit, display scale, power state, input sizes, warm-up, sample count, variability, median, P95 and P99.

Retain [0010](0010-performance.md) thresholds including startup under 2 s, idle CPU ≤ 3% of one core, warm short search P95 ≤ 150 ms and animation P95 ≤ 16.7 ms at 60 Hz. Keep `RubicCube-5vr` visible when comparing misses. Report what timing actually measures. Never infer compositor presentation from update intervals.

| Workload | Initial measurement target |
|---|---|
| Inactive feature | Zero active capture, analysis workers or retained frames |
| Edit, confirmation and validation | P95 visible feedback within 100 ms, writes off the UI thread |
| Recovery | Bound candidates and time, show progress by 250 ms, return a fallback at the work limit |
| Live preview | Target 30 fps, one pending frame, report drops and age |
| Stable observation | P95 classification and feedback within 250 ms of an eligible frame |
| Shutdown and endurance | Stop on exit, no sustained memory growth or background capture |

Treat additional interaction and capture timings as provisional engineering targets. Profile planning, cancellation, checkpoint durability, restart latency, resident and peak memory, energy and return to idle separately. Do not trade correctness or confirmation for throughput.

## Consequences and verification

Record paired evidence for changes and investigate regressions using 0010. Run 60 minutes each of teaching and enabled capture, 100 hardware cycles and saturation tests. Publish unresolved breaches and disposition by capability. Missing hardware leaves its claim open.
