# Performance baseline

The original revision is `daeb8687327ad30f6740d5145aa35d4139e8f22f`.
The measurement host was a Mac16,11 with an Apple M4 Pro, ten performance
cores, four efficiency cores, 20 GPU cores and 64 GiB of memory. It ran
macOS 27.3 (26C62) with Metal 4 on a 3840 × 2160 display at 60 Hz.
This Mac is the priority test target for the first production release.
Run the [performance checks](decisions/0010-performance.md) locally on a quiet
machine. The M1 compiler target remains in place. M1 performance is unverified.

All builds used native arm64 Homebrew rustc 1.100.1 (20ddd0171), LLVM 23.1.8
and Cargo 1.100.1 (3acc79c0c). The locked release profile uses opt-level 3,
thin LTO, one codegen unit, abort on panic and stripping. The repository's
`.cargo/config.toml` selects `target-cpu=apple-m1`. Build caches were local to
each worktree. The review machine also ran other development work. In
particular, the distribution run overlapped release linking.

## Engine

The original `bench` example built solver tables in 80.0 ms and prepared 200
positions with a single seeded `fastrand` stream (seed 42). It warmed the
solver with target 21 and 20 sweeps, then requested target zero at both soft
limits. It reports the sorted element at zero-based index `n * p / 100`.
Only the two target-zero runs are compared here. All search moves are face
turns, including half turns counted once.

| Budget | Searches | Mean moves | Median | P95 |
| --- | ---: | ---: | ---: | ---: |
| 100 ms | 200 | 18.73 | 100.0 ms | 100.9 ms |
| 250 ms | 200 | 18.64 | 251.1 ms | 302.9 ms |

The extra 150 ms saved 0.09 moves on average in this run. Neither limit
guarantees an optimal solution or a hard response time. The baseline
layer-by-layer planner averaged 160.1 moves and 213.11 µs per position.

The [distribution harness](../scripts/baseline/distribution.rs) measures a
separate run against the same source revision. It uses nearest-rank percentiles.
After table creation it times random generation on 200 positions from seed 42,
then cycles through the seven practice stages 30 times, continuing that RNG
stream. Practice includes generating a position, solving with target 21 and
a 100 ms budget and building the inverse setup. It excludes on-screen
animation. The search rows reuse the initial positions in order. All practice
setups and search results were replayed and checked outside timed sections.

| Operation | n | Median | P95 | P99 |
| --- | ---: | ---: | ---: | ---: |
| Random setup | 200 | 2.935 ms | 12.009 ms | 26.519 ms |
| Practice setup | 210 | 4.226 ms | 17.422 ms | 30.077 ms |
| Search, 100 ms | 200 | 114.453 ms | 154.173 ms | 209.120 ms |
| Search, 250 ms | 200 | 266.849 ms | 320.586 ms | 365.396 ms |

Mean lengths in this run were 18.855 and 18.765 moves respectively. The
100 ms search exceeded the initial 150 ms P95 objective under load. Run
order, compiler activity and worker scheduling varied between samples.
The seed reproduces the positions. It does not fix wall time or guarantee
that parallel workers return the same sequence.

## Milestone 3 comparison

The same M4 Pro ran the full release benchmark at `cb68b03` after result
validation and cancellation were added. It used the original flags, seed,
warm-up, 200 positions and percentile convention. Both runs use target zero.

| Budget | Mean moves | Median | P95 |
| --- | ---: | ---: | ---: |
| 100 ms | 18.79 | 120.3 ms | 163.3 ms |
| 250 ms | 18.75 | 273.5 ms | 349.2 ms |

Table construction took 81.7 ms. The teaching planner averaged 160.1 moves
and 243.75 µs per position including validation. The extra 150 ms saved 0.04
moves on average. Play uses 100 ms and the benchmark retains both limits.

To investigate the P95 increase, we built one archive per revision, each
with its own Cargo target directory. We checked the executables differed
and ran the same warm-up and 100 ms sweep twice in opposite orders, omitting
only the subsequent 250 ms sweep. Each row represents 200 searches.

| Order | Revision | Mean moves | Median | P95 |
| --- | --- | ---: | ---: | ---: |
| First | daeb868 | 18.84 | 115.5 ms | 154.1 ms |
| Second | cb68b03 | 18.88 | 117.2 ms | 200.8 ms |
| Third | cb68b03 | 19.05 | 134.9 ms | 317.5 ms |
| Fourth | daeb868 | 18.82 | 116.1 ms | 175.3 ms |

Both revisions missed the 150 ms P95 objective during concurrent builds.
The revised engine was slower in both comparisons. System load varied
substantially. Even solver table construction varied from 91.3 to 290.0 ms.
These runs cannot isolate the cost of the new checks. Search timing includes
waiting for workers to finish. Final replay happens outside that timer.
Beads `RubicCube-7vl.9.3` and `RubicCube-7vl.9.5` track quiet comparisons,
worker timing and confirmation on reference hardware.

## Scripted release

The native script window was 1280 × 820 logical pixels, unfocused with
automatic vsync. Each sample starts a new process. Startup measures elapsed
wall time from launch to the first logged script command, polling every
2 ms. The first launch used an empty temporary home. Warm launches reused
that home. This measures entry into the update loop. Visible rendering,
asset readiness and interactivity may follow later. macOS caches were not
flushed. With only ten samples P95 and P99 both select the maximum.

| Measurement | n | Median | P95 | P99 |
| --- | ---: | ---: | ---: | ---: |
| First launch | 1 | 1,686.25 ms | — | — |
| Warm launch | 10 | 587.964 ms | 930.128 ms | 930.128 ms |
| Idle CPU, one core | 10 | 2.340% | 2.531% | 2.531% |
| Process energy rate | 10 | 26.506 mW | 39.006 mW | 39.006 mW |
| Resident memory | 11 | 278.156 MiB | 278.359 MiB | 278.359 MiB |
| Physical footprint | 11 | 565.626 MiB | 565.829 MiB | 565.829 MiB |

A separate launch waited five seconds, then allowed the app to enter its
low-power mode for 14 seconds. The sampler took eleven `proc_pid_rusage`
snapshots one second apart starting seven seconds after the first command.
CPU uses the change in user plus system Mach time divided by wall time.
Power is the change in the kernel's per-process `ri_energy_nj` divided by
wall time. It excludes other processes and is unsuitable for predicting
battery life. This short interval cannot establish memory stability.
The machine was compiling a second build, and the startup sequence overlapped
a development trace. Treat these numbers as observations on a busy machine.

## Frame and Stop trace

A second build from the same commit included measurement points in the script
loop, panel rebuild and solver job. The trace waited five seconds, requested
five seconds of low-power idle, then sent ten repetitions of
`R U F2 D' L B2 F U'` at 120 ms intervals. It recorded 80 turns in all.
A panel rebuild was counted only when the rendered state changed and the
system proceeded past its early return. These are counts of rebuilds of the
right-hand panel, excluding other UI elements.

The probe then requested 30 searches on that same cube. It sent Stop on
the next script command (nominally 50 ms later), then waited another 700 ms
before repeating. Each request ran the original 250 ms budget with target
zero. Both timers start when the app handles Stop. One ends just before
the gameplay system drops the task handle. The other ends when the
background call to `Solver::solve` returns. The latter includes any remaining
time spent by the six search workers. A task handle can still exist after
the worker finishes.
We therefore count Stop events and observed post-Stop returns separately.
A preliminary run at 400 ms spacing had 464 active intervals and P95 of
59.663 ms. At 700 ms spacing a second run had 528 active intervals and P95
of 41.331 ms with 28 worker samples for 30 handles. The table shows a fresh
700 ms run with separate counts. The original trace used a single timestamp
and recorded all 30 pairs. The reproduction helper now uses one timestamp
per request so a late worker cannot take another request's sample.

| Trace | Samples | Median | P95 | P99 |
| --- | ---: | ---: | ---: | ---: |
| Active frame interval | 406 | 20.048 ms | 79.674 ms | 111.380 ms |
| Stop to dropping the task | 30 | 0.002 ms | 0.029 ms | 0.065 ms |
| Stop to worker return | 30 | 184.727 ms | 198.251 ms | 198.471 ms |

The panel rebuilt zero times across 15 idle intervals and once during the
turn sequence. The frame intervals are
Bevy real-time update deltas, with a script command at each end. They do
not measure GPU presentation. The active P95 exceeded the 16.7 ms objective in this
scripted window. The app discarded cancelled results quickly
while the original worker continued consuming CPU. This is the reference
for comparing cooperative cancellation.

## Reproducing the baseline

Use a fresh build directory on a Mac with a visible display. Run from the
repository root with the original commit available locally. These probes are
specific to that historical source. They use a disposable archive under
`target` and leave the current engine and app unchanged. Keep compiler
jobs and other heavy workloads out of a comparison run.

```sh
set -eu
mkdir -p target
export CARGO_TARGET_DIR="$(mktemp -d "$PWD/target/baseline.XXXXXXXX")"
snapshot="$CARGO_TARGET_DIR/measurement-repo"
mkdir "$snapshot"
git archive daeb868 Cargo.toml Cargo.lock LICENSE crates .cargo | tar -xf - -C "$snapshot"
tools="$PWD/scripts/baseline"
(
    cd "$snapshot"
    cargo run --locked --release -p cube --example bench
    cargo build --locked --release -p rubiccube --features script
    cp -f "$CARGO_TARGET_DIR/release/rubiccube" "$CARGO_TARGET_DIR/release/rubiccube-clean"
    clang -Wall -Wextra -Werror "$tools/usage.c" -o "$CARGO_TARGET_DIR/usage"
    python3 "$tools/probe.py" clean
    cp -f "$tools/distribution.rs" crates/cube/examples/distribution.rs
    cargo run --locked --release -p cube --example distribution
    python3 "$tools/instrument.py"
    cargo build --locked --release -p rubiccube --features script
    python3 "$tools/probe.py" trace
)
```

The [launcher](../scripts/baseline/probe.py) supplies an absolute
`HOME`, `CFFIXED_USER_HOME`, `RUBIC_SAVE` and `RUBIC_SCRIPT` inside a temporary
directory for each suite. This matters because the historical app reads the
normal save before applying an override. The scripts do not access the
clipboard. The [resource sampler](../scripts/baseline/usage.c) reads only the
child process. The [trace helper](../scripts/baseline/instrument.py) adds
measurement points to the archived source after the clean run.
