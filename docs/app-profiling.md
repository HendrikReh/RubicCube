# Mac app profiling

Use a visible display and an otherwise idle Mac. The [engine protocol](engine-profiling.md)
runs separately. Keep the desktop configuration and power mode fixed. Build every
binary before sampling. The app's `profiling` feature includes the script driver.
It keeps the script build's temporary save policy and muted audio. Omit both
features for distribution.

## Build a local pair

Start in a fresh linked checkout with `fd61bed` available. All output stays under
its `target`. The [archive helper](../scripts/baseline/m8.py) fails if the snapshot
directory exists. It adds timing to the Milestone 8 script, main panel and save
commit, preserving the app and engine logic. Build the ordinary M8 script from a
clean archive before adding the probes, or use a clean checkout at `fd61bed`.

```sh
set -eu
mkdir -p target/m8-clean
export CARGO_TARGET_DIR="$PWD/target"
git archive fd61bed Cargo.toml Cargo.lock LICENSE .cargo crates | tar -xf - -C target/m8-clean
cargo build --manifest-path target/m8-clean/Cargo.toml --release --locked -p rubiccube --features script
cp -f target/release/rubiccube target/m8-script
python3 scripts/baseline/m8.py
cargo build --manifest-path target/m8-trace/Cargo.toml --release --locked -p rubiccube --features script
cp -f target/release/rubiccube target/m8-profile
cargo build --release --locked -p rubiccube --features script
cp -f target/release/rubiccube target/m9-script
cargo build --release --locked -p rubiccube --features profiling
cp -f target/release/rubiccube target/m9-current
clang -Wall -Wextra -Werror scripts/baseline/usage.c -o target/usage
```

## Capture

```sh
for version in m8 m9; do
    python3 scripts/profile_mac.py startup "target/$version-script" > "target/$version-startup.jsonl"
done
for pair in m8-profile m9-current; do
    python3 scripts/profile_mac.py trace "target/$pair" > "target/$pair-trace.jsonl"
done
python3 scripts/profile_mac.py idle target/m9-current > target/idle.jsonl
python3 scripts/profile_mac.py stop target/m9-current > target/stop.jsonl
python3 scripts/profile_mac.py trace target/m9-current --cycles 10 > target/retention.jsonl
```

Repeat trace in reverse order with new output names. To reproduce the
500 ms control, build the app at `943f561` in its own local worktree
and run the current harness against that executable. Keep the 1 s build
and control under different names. Record hardware, toolchain,
revision, running workloads, load before and during the run, and executable
hashes with results. Check process exit status and discard failed runs.

* **Startup** measures process creation to the first script update and then
  to a working Scores tab, polling every 2 ms. The latter includes a 100 ms
  wait and scripted hover, click and release delays. It is an upper bound
  on input readiness. The first launch uses an empty home with normal OS
  caches. Hashing follows the first launch. Ten warm launches reuse the home.
* **Trace** exercises a 14-second low-power sleep, eight size round trips
  between 1280 × 820 and 960 × 640, ten Scores/Play round trips and five
  verified eight-turn Six spots scores. Three cycles each send the original
  [80 turns](performance.md#frame-and-stop-trace) and play a full layer-by-layer
  solution at Fast speed. A final five-second sleep checks retention. Startup,
  warm-up, waking and switching to Fast have separate boundaries. The optional
  `--cycles` argument selects one to ten manual and playback pairs. Use ten
  to distinguish initial cache growth from persistent growth.
* **Idle** measures 20 seconds of low-power sleep, then checks another
  Scores activation. Compare builds in both orders. The script checks
  processing after waking. OS input responsiveness needs a window event.
* **Stop** interrupts 30 real app searches after the same 80 turns. The
  driver requests Stop on the next command (nominally 50 ms), then waits
  700 ms before repeating. The clock starts in `Jobs::cancel`. It includes
  handle destruction for detach and the end of synchronous worker work
  for return. A task may already have finished or never have started.
  Count observations separately. Record a late return in the interval
  where it occurred. Never interpret missing samples as zero latency.

The [runner](../scripts/profile_mac.py) sets absolute script, fixture and home
paths inside a temporary directory, removes the fixed-clock scale override,
and enforces a timeout. It reads no user saves. The [sampler](../scripts/baseline/usage.c)
reads only the spawned PID once a second during trace. It excludes both
boundary samples per segment and divides deltas by real elapsed time. CPU
uses 100% per core, energy is the process energy counter converted from nJ
to average mW over each interval, and memory is in MiB. Resident size and
physical footprint overlap. Neither measures the whole computer's energy.

## Schema 1

Each `log` emits a `rubic-profile` line followed by JSON on stdout in profiling
builds. Only these telemetry lines have a stable schema. Keep ordinary script
logs local as they can include arbitrary labels. The runner exports one JSON
line per process, with `schema`, `mode`, `sample`, `sha256` and ordered `segments`.
Each segment has a fixed workload label, cumulative `wall_ms` and applicable
fields below. Distributions report `n` and nearest-rank P50, P95, P99 and
maximum (`p100`) for nonempty observations. Blank counters stay at zero.

| Raw fields | Interpretation |
| --- | --- |
| `version`, `dropped`, `failed_writes` | Require version 1 and zero lost observations and write failures |
| `update_ms`, `render_us` | Bevy real update intervals and render schedule cleanup intervals on the CPU |
| `transitions` | Initial phase and observed changes at end of frame, excluding changes solely to phase payloads |
| `page_rebuilds` | Main panel content replacements after early returns |
| `text_added`, `text_changed` | New Text components and previously existing components marked changed, proxies for UI churn |
| `jobs`, `detach_us`, `worker_return_us` | Bevy request starts, handle cancellation and observed post-cancellation returns |
| `write_us` | Synchronous encoding and writer commit, including recovery safeguards |

The profiler drains at each log, capping both frame arrays at 8,192 samples
each and each event array at 512. Excess samples increment `dropped`. The
runner rejects overflow and failed writes. Sample data contains no paths or
save content. The UI counts measure ECS changes. Allocator
byte counts require separate instrumentation. Rendering is pipelined and can cross a log boundary. Cleanup
occurs after render submission. Physical presentation, compositor drops
and input-to-photon timing need a separate display trace.
