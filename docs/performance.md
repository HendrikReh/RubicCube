# Performance on Apple silicon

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

## Milestone 9 on the primary Mac

The production choice remains six search workers, two random-generation
workers and a 100 ms soft budget. The three-worker alternative loses too
much solution quality. A worker pool would target less than 0.1 ms of
measured dispatch time at P95. The frame budget still needs investigation.

### Comparison method

Local runs on 31 December 2026 used the Mac16,11, OS, display, compiler
and release flags above. Initial candidate sources are `943f561` (built from the
working tree before committing, with the build stamp reflecting that).
The engine comparison uses `daeb868` and the scripted app comparison
uses the immediately preceding `fd61bed` so both apps write v4 scores.
Keep the historical heavily loaded runs separate. We finished local
compilation, verification and visual checks before measuring. Other
programs were active. The first five-minute window never reached 80%
mean idle over three consecutive one-second samples. The following
runs record available capacity using `iostat` every two seconds.
A run's idle percentage includes the benchmark itself.

Build the historical engine using the archive procedure below with its own
Cargo target. Build the candidate with `cargo build --locked --release -p cube
--example bench` in a separate local target. Alternate the two executable
paths in A B B A order twice. Each invocation repeats the seed 42 warm-up and
200 positions per budget described above. SHA-256 prefixes for the original
and candidate were `59685e24907a` and `13a6b5b4b7dd`. Each latency cell
shows median / P95 in ms using the original benchmark indexing convention.

| Run | Mean CPU idle | 100 ms | Moves | 250 ms | Moves | Plan µs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original 1 | 16.8% | 100.0 / 100.1 | 18.73 | 250.0 / 261.7 | 18.59 | 163.12 |
| Candidate 1 | 32.6% | 100.0 / 100.0 | 18.70 | 250.0 / 250.1 | 18.52 | 190.02 |
| Candidate 2 | 30.7% | 100.0 / 100.0 | 18.71 | 250.0 / 250.1 | 18.52 | 193.14 |
| Original 2 | 20.2% | 100.0 / 100.0 | 18.70 | 250.0 / 251.6 | 18.54 | 189.61 |
| Original 3 | 32.7% | 100.0 / 100.1 | 18.69 | 250.0 / 250.1 | 18.55 | 138.04 |
| Candidate 3 | 39.8% | 100.0 / 100.1 | 18.71 | 250.0 / 250.1 | 18.54 | 187.22 |
| Candidate 4 | 36.2% | 100.0 / 100.1 | 18.71 | 250.0 / 250.1 | 18.52 | 181.77 |
| Original 4 | 43.6% | 100.0 / 100.0 | 18.68 | 250.0 / 250.0 | 18.50 | 127.76 |

The second A B B A series began in quieter windows with mean system
idle of 80–86% over three seconds before each launch. Background load
still fluctuated during the runs. All four pairs met the 150 ms warm
search objective with no 10% P95 increase or 0.25-move increase.
Tables took 69.0–78.6 ms. The additional 150 ms saved 0.17–0.19
moves on average in the candidate. All eight planning sweeps averaged
160.1 turns. Planning cost rose 16.5% and 1.9% in the first two pairs.
In the quieter repeats it rose 35.6% and 42.3%, or 49–54 µs per plan.
In the separate instrumented
run, internally checked planning took 161 / 279 / 506 µs and a second
independent validation of the same plans took 44 / 51 / 74 µs.
That second pass estimates the scale of the check. It cannot isolate its
incremental cost in a cold cache. Retain the checked plan and frame binding.

### Worker decision

The [engine profiler](engine-profiling.md) emitted 2,061 verified rows
(`3448a9e19d58`, 41.2% mean CPU idle). The next tables use nearest-rank
median / P95 / P99. Each policy tries identical positions in alternating
order. Production uses forward and inverse views. The experiment removes
the inverse views, so the comparison also changes search diversity.

| Budget | Workers | n | End-to-end ms | Mean moves | Mean nodes | First candidate P95 ms |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| 100 ms | 6 | 200 | 100.037 / 100.063 / 100.086 | 18.700 | 11.07 M | 0.859 |
| 100 ms | 3 | 200 | 100.043 / 100.070 / 100.090 | 19.065 | 5.68 M | 1.498 |
| 250 ms | 6 | 200 | 250.037 / 250.065 / 250.073 | 18.515 | 27.44 M | 0.923 |
| 250 ms | 3 | 200 | 250.040 / 250.068 / 250.088 | 18.835 | 14.32 M | 1.521 |

No first solution exceeded its budget in 800 searches. The six-worker
100 ms P95s were 88 µs to final worker entry, 22 µs from stop to scope
exit, 21 µs from last computation to scope exit and 8 µs to replay.
Drain and join overlap. Cooperative checks remained enabled throughout.
No 100 ms production-policy search took over 150 ms in this sample.
Halving workers saved roughly half the node visits but cost 0.365 and
0.320 moves, both above the 0.25 threshold.

| Setup | Samples per policy | Production ms | Forward only ms | Retries per policy |
| --- | ---: | --- | --- | ---: |
| Random | 200 | 0.728 / 2.294 / 9.021 | 1.064 / 11.090 / 16.285 | 0 |
| Practice 1 | 30 | 1.347 / 3.172 / 4.550 | 1.729 / 7.761 / 9.298 | 0 |
| Practice 2 | 30 | 0.944 / 2.449 / 2.619 | 1.475 / 15.067 / 22.643 | 0 |
| Practice 3 | 30 | 0.816 / 2.288 / 5.452 | 1.213 / 6.254 / 15.648 | 0 |
| Practice 4 | 30 | 1.070 / 6.867 / 7.575 | 2.164 / 30.495 / 30.971 | 3 |
| Practice 5 | 30 | 1.143 / 2.304 / 17.749 | 1.583 / 25.926 / 43.935 | 2 |
| Practice 6 | 30 | 0.998 / 3.432 / 5.660 | 1.231 / 6.921 / 16.063 | 5 |
| Practice 7 | 30 | 0.590 / 8.321 / 11.440 | 0.634 / 10.723 / 17.163 | 0 |
| All practice | 210 | 1.005 / 3.817 / 8.321 | 1.484 / 10.723 / 30.495 | 10 |

Random generation used 400 versus 200 thread starts. Practice used
1,700 versus 850 starts including 220 random draws and 210 final solves
per policy. Mean setup lengths were 20.430 versus 20.505 for random and
17.800 versus 17.895 for practice. Retrying is infrequent on this stream.
Mean practice time rose from 1.448 to 3.112 ms with fewer workers.

| Budget | Workers | Isolated stop to return ms | Overlapping stop to return ms | Replacement P95 ms |
| --- | ---: | --- | --- | ---: |
| 100 ms | 6 | 0.013 / 0.281 / 7.584 | 0.045 / 4.923 / 5.414 | 100.167 |
| 100 ms | 3 | 0.010 / 0.046 / 0.056 | 0.018 / 0.110 / 0.125 | 100.368 |
| 250 ms | 6 | 0.007 / 0.012 / 0.016 | 0.014 / 0.035 / 0.039 | 250.048 |
| 250 ms | 3 | 0.006 / 0.008 / 0.008 | 0.007 / 0.011 / 0.012 | 250.059 |

Each cell uses 20 interruptions, so P99 selects the maximum. All 80
replacements solved and replayed successfully. Overlap can briefly put
12 solve workers in competition. The reduced policy shortened cancellation
tails, especially at 100 ms, without improving replacement latency. Keep
per-request cancellation and the current search policy.

### App comparison before idle tuning

The [Mac protocol](app-profiling.md) uses the ordinary script releases for
startup and instrumented ones for resource sampling. The first launch
includes an empty home with normal OS caches. Each warm group contains
ten more launches. Interactive time includes dispatching a click and
checking that Scores opens. Warm P95 and P99 both select the maximum.

| Build | First update ms | First interactive ms | Warm update median / P95 ms | Warm interactive median / P95 ms |
| --- | ---: | ---: | --- | --- |
| M8 | 435.0 | 838.1 | 287.4 / 305.1 | 684.7 / 703.8 |
| M9 before tuning | 296.1 | 683.2 | 257.8 / 281.5 | 649.3 / 671.6 |
| M9 after tuning | 295.4 | 689.7 | 276.6 / 285.2 | 655.4 / 690.0 |

All met the two-second objective with no 10% increase. Launch order,
file caches and scheduler state limit comparisons between builds.

We ran M8, M9, M9, M8 using a visible unfocused window at automatic
vsync. Each run lasted about 144 s and received identical commands.
Mean system CPU idle during each run was 69–71%. Instrumentation differed
between the [M8 probes](../scripts/baseline/m8.py) and the richer M9
profile. Compare large changes and repeatability before attributing cost.
Each cell below gives P95 / P99 of real update intervals in ms. For manual
turns and playback these are the worst segment percentiles across three
cycles per process. No frames are pooled across cycles.

| Workload | M8 first | M9 first | M9 second | M8 second |
| --- | --- | --- | --- | --- |
| Resize | 17.68 / 18.69 | 17.60 / 17.89 | 17.57 / 17.96 | 18.48 / 19.73 |
| Tab changes | 16.98 / 17.10 | 16.88 / 17.08 | 17.19 / 18.07 | 17.57 / 31.80 |
| Score writes | 16.91 / 17.14 | 17.01 / 17.19 | 17.36 / 18.64 | 17.20 / 17.95 |
| 80 turns | 16.96 / 17.24 | 17.07 / 21.87 | 17.75 / 20.59 | 17.32 / 20.22 |
| Layer playback | 16.96 / 23.36 | 17.10 / 20.29 | 17.56 / 26.77 | 17.12 / 17.72 |

M9 recorded 3,878 manual and 8,010 playback intervals. Playback medians
were 16.656–16.668 ms. No matched worst-segment P95 rose by more than
5%, but individual tails varied considerably. The 16.7 ms animation
objective was missed. Playback render cleanup P95 also reached
16.889–17.547 ms. CPU schedules agree closely. Checking actual missed
presents requires compositor timing (`RubicCube-5vr`). This 60 Hz
display cannot verify a 120 Hz experience.

Each M9 run observed 20 content rebuilds and 390 new Text components
during 20 tab changes. There were no idle or resize rebuilds. The three
playbacks caused 111 content rebuilds and 9,190 Text insertions per run.
Counts repeated exactly. These identify work for profiling, without
establishing a benefit from retaining more widgets. The five synchronous
score writes per process took median / max 9.46 / 15.61 and
11.02 / 17.13 ms in M8 versus 8.77 / 9.58 and 11.03 / 16.56 ms in M9.
A slow write can consume almost a frame. There was no repeatable
regression to justify weakening recovery or adding a writer queue.

The separate M9 app Stop trace observed all 30 detachments and all 30
worker returns. Handle drops took under 1 µs at integer µs resolution.
Post-cancel return was 13 / 31 / 32 µs. The historical 198 ms P95 used
a 250 ms budget without cooperative cancellation. The current app uses
100 ms. Use the paired engine interruptions above for same-budget evidence.

| Run | Idle CPU median / P95 | Process mW median / P95 | Idle RSS MiB | Playback RSS first → third MiB | Settled footprint MiB |
| --- | --- | --- | ---: | --- | ---: |
| M8 first | 2.02 / 2.64% | 40.0 / 58.3 | 287.5 | 300.4 → 300.7 | 594.6 |
| M9 first | 1.85 / 2.19% | 39.4 / 43.2 | 292.5 | 305.3 → 307.5 | 598.3 |
| M9 second | 3.62 / 4.56% | 19.9 / 33.6 | 290.5 | 299.1 → 299.5 | 592.5 |
| M8 second | 3.44 / 4.38% | 15.6 / 31.3 | 297.6 | 307.3 → 308.5 | 597.7 |

Each idle row uses 12 interior rate samples and memory columns use
segment medians. RSS stayed within the 10% threshold. Idle CPU differed
by under one percentage point between adjacent versions. Both versions
exceeded 3% in the second pair while energy fell. The 500 ms fallback
continued to submit frames even when no content changed.

### Idle policy at 168f2c9

Increase the fallback redraw interval from 500 ms to one second after
400 ms of quiet. Window and user events still wake Bevy immediately.
Motion, setup, search, playback, inspection and live timing stay continuous.
The change reduces the frequency of background wakeups. A change that
sends no window or user event can now wait up to one second for a redraw.

The follow-up alternated the same profiled app at 500 ms (`d405b84162b3`)
and one second (`f4ec9fc9d0b1`). The 20 s sleep segments had no content
rebuilds. Mean system idle was 74–80%. Rates use median / P95. P99
coincides with the maximum and P95 in each row.

| Fallback | Rate samples | Update intervals | CPU % of one core | Process mW | Resident MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 500 ms | 18 | 47 | 2.243 / 4.484 | 28.156 / 44.690 | 291.1 |
| 1 s | 19 | 27 | 1.351 / 2.375 | 14.717 / 28.156 | 287.4 |
| 1 s | 19 | 27 | 2.101 / 2.399 | 7.767 / 21.527 | 287.8 |
| 500 ms | 18 | 47 | 3.339 / 4.453 | 18.342 / 37.312 | 288.1 |

Median CPU fell 40% and 37% in the two pairs. Median process energy
rate fell 48% and 58%. Both tuned P95s met the 3% objective. Each
application opened Scores again after sleep. That check measures
scripted interaction after a scheduled wake. Window-event wake flags
and the busy/quiet transitions are covered by the frame regression.

### Retention and remaining release checks

The extended tuned run lasted 396.8 s with ten 80-turn inputs and ten
complete layer-by-layer solutions, covering 14,489 playback intervals.
The median resident readings for each playback were 306.6, 307.5, 307.9,
308.0, 306.4, 306.7, 306.8, 308.0, 308.1 and 308.2 MiB. The last sleep
measured 308.3 MiB. Maximum sampled resident size was 308.9 MiB and
maximum footprint 611.8 MiB. There was no sustained upward trend in
this window. The hour-long playback and 100-launch checks remain
separate under `RubicCube-7vl.11.6`.

Playback P95 ranged from 17.05 to 17.23 ms in eight cycles. Cycles five
and six reached 22.99 and 18.36 ms, with P99 of 34.79 and 35.65 ms.
The fifth render cleanup P95 also reached 22.90 ms. System idle briefly
fell to zero during the fifth playback and averaged just 9% during
the next manual segment, where update P95 reached 37.06 ms. Identical
rebuild and insertion counts across cycles three through ten, including
the slow ones, do not explain this variation. The load spike coincided
with a change above 5%. It does not explain the smaller, persistent
misses at normal load. Do not claim stable 60 fps from these results.

The tuned checks passed 245 default and 260 all-feature tests, 1,000
save cycles and 1,000 rapid setup cancellations. The complete comparison
against M8 matched all 36 reference, playback and tutorial images exactly
at both scales. Two incomplete 2× runs missed different scripted button
actions. One earlier frame still showed a hint after Hide hint. Track
input reproducibility separately in `RubicCube-b9q`. No visual baseline
was changed. These local runs establish evidence for the M4 Pro only.

## Original engine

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
