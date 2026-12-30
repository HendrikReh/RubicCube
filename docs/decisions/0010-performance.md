# 0010 · Measurement and performance budgets

Accepted for the [RubicCube 1.0 programme](../programme.md) · Q5, Q13, Q14, Q15, Q73, Q74, Q75

Beads `RubicCube-7vl.3`, `RubicCube-7vl.9`, `RubicCube-7vl.11`, `RubicCube-7vl.14`

## Context

The 200-position release benchmark at daeb868 averaged 18.77 moves at 100 ms and 18.69 at 250 ms. Search P95 was 105.0 and 290.4 ms respectively. These are one review run, with no established GPU or M1 baseline.

## Decision

Run first-release measurements locally on the [Mac16,11 with Apple M4 Pro](../performance.md). Report M1 measurements separately when available. Report exact device, macOS, toolchain, revision, flags, seeds, sample size, warm-up and variability. Compare like hardware. Measure cold and warm startup, both solver budgets, random and practice generation, frame-time distribution, memory, idle energy, UI rebuilds and cancellation latency. Record median, P95 and P99 where meaningful.

| Measure | Initial objective |
|---|---|
| Animation | Stable 60 fps with P95 ≤ 16.7 ms, 120 fps where sustainable |
| Interactive startup | Under 2 seconds |
| Warm short search | P95 ≤ 150 ms |
| Idle CPU | At most 3% of one core |
| Extended playback | No sustained memory growth |

Investigate increases above 10% for search latency, startup or resident memory, 5% for frame time, one percentage point for idle CPU and 0.25 moves for mean solution length. Account for variance and document any accepted trade-off.

## Consequences and verification

Opt-in instrumentation can record frame times, nodes, transitions, worker counts, rebuilds and bounded memory observations in machine-readable form. Keep it out of ordinary distribution. Require measured benefit before a worker pool, SIMD, additional unsafe code, allocation schemes or rendering changes. Rerun after tuning.
