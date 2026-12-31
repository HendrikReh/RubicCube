# Engine profiling

Compare worker counts, first solutions, replay costs and cancellation alongside
the [ordinary release benchmark](performance.md). The optional `cube/profiling`
feature adds a request-local `cube::profiling::Search` over the same immutable
solver tables. Keep one search per request and reuse it during practice retries.
Read its fixed-size `stats` field after the operation returns. Default builds
omit these counters, experimental controls, notifications and the example.
The solver never writes output. Only the example prints JSON Lines on stdout.
It reads no saves or player data and makes no network requests.

## Local protocol

Use a quiet machine. Record the model, OS, compiler, revision, build flags,
binary digest and sample counts alongside the output. Use the same locked
release profile for both commands, with a worktree-specific target directory.

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo run --locked --release -p cube --example bench
cargo run --locked --release -p cube --features profiling --example engine_profile -- 200 30 20 > "$CARGO_TARGET_DIR/engine.jsonl"
```

The optional arguments default to 200 random positions (1–1,000), 30 complete
practice cycles (0–1,000) and 20 cancellations per scenario (0–1,000).
Use `1 1 1` for a 34-line smoke check. A complete capture contains
`1 + 7 × positions + 14 × cycles + 12 × cancellations` records.
Discard partial captures after any error, panic, timeout or failed replay.

The profile example builds tables once, then follows the
[distribution input stream](../scripts/baseline/distribution.rs) with seed 42.
Random generation and practice warm the solver before the target-zero searches.
Practice visits stages 1–7 in order, continuing the same stream. A cloned RNG
feeds the paired policy for each input. Both policies must produce matching
facelets and retry counts. Each setup uses target 21 and 100 ms. Practice
includes the final solve and inverse setup, checked against the requested stage.
The planner and both target-zero budgets (100 and 250 ms) use the original
positions. The paired order alternates by sample. The ordinary `bench` example
also warms up with two additional target sweeps. Keep the two protocols separate.

| Policy | Solve workers | Random workers | Views |
| --- | ---: | ---: | --- |
| 6 | 6 | 2 | Production forward and inverse |
| 3 | 3 | 1 | Experimental forward only |

Both policies retain three solve axes and identical validation, pruning and
soft-budget rules. Removing inverse views changes the search space explored
during a fixed budget. Compare solution length as well as time and nodes.
The feature adds clock reads and atomics at worker boundaries. The standalone
engine inherits OS scheduling and excludes Bevy job queues and animation.
Use repeated quiet runs and the [performance decision](decisions/0010-performance.md)
before changing production policy.

## Cancellation

An isolated cancellation waits for the first search worker to enter, sleeps
2 ms and signals its token. In the overlap case a second request for the same
input starts with a fresh token before that delay. Both requests must have
entered worker code. The older request must return `Cancelled` and the surviving
replacement must solve and pass replay. The sleep is a scheduling hint.
A five-second timeout detects a missing worker entry. Each policy and budget
gets both scenarios, cycling through the prepared cubes if necessary.

## Schema 1

Each record contains the same keys. Durations use integer nanoseconds except
`budget_ms`. Inapplicable numeric fields are zero unless marked nullable.
Search metrics sum across every component search in a practice request.
Timing intervals overlap and must not be added together.

| Field | Meaning |
| --- | --- |
| `schema`, `seed` | Format version 1 and seed 42 |
| `kind` | `tables`, `random`, `practice`, `plan`, `search`, `cancel`, `overlap` or `replacement` |
| `sample`, `stage` | Zero-based input or cycle index and one-based practice stage |
| `policy`, `budget_ms` | Configuration above and soft limit per search |
| `searches`, `retries` | Search invocations and extra random draws beyond the first in practice |
| `workers`, `nodes` | Actual search thread entries and recursive visits across both phases, excluding table builders |
| `moves` | Face-turn count of the returned setup, solution or plan, excluding whole-cube rotations |
| `elapsed_ns` | End-to-end operation including internal validation, excluding subsequent independent checks and output |
| `solution_ns` | Solver's `Solution.elapsed` through search completion, including view preparation, before final frame conversion and replay |
| `search_ns`, `dispatch_ns` | Search start to scope exit and to last worker entry respectively |
| `first_ns`, `overruns` | Search start to first accepted candidate, null if none, and count of first candidates later than the soft budget |
| `drain_ns`, `join_ns` | First target or budget stop to scope exit, and last worker calculation end to scope exit including thread teardown |
| `validation_ns` | Internal result validation. For `plan`, an independent timed `validate_plan` after the internally validated plan returns |
| `cancel_ns` | Signal to cancelled solver return, including worker teardown, null for all other requests |

Group by kind, policy, budget and stage. Report sample size, median, P95 and
P99 using sorted one-based rank `ceil(n × p / 100)` alongside mean moves.
For small samples high percentiles can both equal the maximum. Use
`solution_ns` for comparisons with the original solver's search clock and
`elapsed_ns` for end-to-end comparisons. Use `cancel_ns` for interruption
latency. Match overlap and replacement rows by policy, budget and sample.
