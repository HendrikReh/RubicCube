# Gameplay regression tests

Run `cargo test --locked -p rubiccube game::tests` from the workspace.
For a linked checkout, use its own target directory. The full suite is
`cargo test --locked --workspace`.

The fixture in [game/tests.rs](../crates/app/src/game/tests.rs) installs
the same [frame plugins](architecture.md) as the windowed app, with
ambiguous Update accesses treated as errors. Send Bevy `KeyboardInput`
messages in one frame to check the order of turns and Undo. The fixture
supplies an in-memory save and a camera without a window.

The [frame tests](../crates/app/src/game/tests/frame.rs) can attach the
pointer plugin with a projected 800 × 800 camera or count audio player
entities using empty sample handles. The tests trace receipts, starts,
settlements and moves, including a held drag interrupted by focus loss
and three turns completed in one frame. They also check orbit return and
the idle update modes. The [scene tests](../crates/app/src/scene.rs)
exercise viewport changes and reflection filter retirement. Use local
window runs for GPU, OS event-loop and shutdown checks. Script audio
is muted, so player counts verify requests only.

Use `send` to queue an action and `frame(ms)` to advance the animation and real-time
clocks together. `act` combines these with a 16 ms frame. `turns` queues a whole
sequence before the next frame. Assert intermediate states when reproducing an
ordering bug. A longer frame can settle several turns at once.

Test builds run setup and search futures on a thread-local executor. The fixture
keeps Update on that thread. `run_jobs` releases pending work. The next frame
collects the results. Use `settle` for bounded playback to rest, including any
pending jobs. Prefer fixed patterns and check the actual cube and score board.
Worker scheduling, OS-level cancellation and hardware performance need separate
checks in an ordinary build.

## Input and worker checks

The [input tests](../crates/app/src/game/tests/input.rs) compare ordered
receipts and motion using a logical key, a widget activation, a committed
drag and, with the script feature, a script instruction. They also cover
disabled input, the About dialog, H during coaching and the frame before a
pending worker starts. The [lifecycle test](../crates/app/src/game/tests/lifecycle.rs)
runs a human solve, a computer solve, a demo and a lesson in one app instance.

```sh
cargo test --locked -p rubiccube --features script game::tests::input
cargo test --locked -p rubiccube thousand_setup_cancellations -- --ignored
```

The cancellation run alternates two fixed patterns and replaces each request
either before execution or after the result is ready. It checks the signal
on all 1,000 superseded jobs and the final board. This controlled executor
test measures correctness. Worker latency needs a separate hardware run.

## Timing and history

Run `cargo test --locked -p rubiccube game::tests::timing` for the injected
clock, focus, sleep messages and queued rotations. The macOS clock tests
also check live availability and delayed sampling. The computer tests use
both methods at all three fixed speeds, plus mixed playback and assistance.
Run `cargo test --locked -p rubiccube save::` for migration, invalid histories,
restart and exact duration checks.

The [scoreboard capture](../art/screenshots/boards.txt) uses the version 4
example in an isolated script run. At 960 × 640 it covers the verified top
ten, both averages, an earlier-only board, computer groups, mixed results
and a solve disqualified by Undo.

## Teaching

Run `cargo test --locked -p gameplay` for catalogue and coaching checks.
[Catalogue tests](../crates/gameplay/tests/lessons.rs) traverse chapters
and topics in reverse, check stable links and exercise all seven stage
mappings. [Coaching tests](../crates/gameplay/tests/coaching.rs) cover
rotations between tasks, replan and recovery, preserving assistance during
practice, and task resumption. The [app tests](../crates/app/src/game/tests/tutorial.rs)
drive real actions through all ten chapters, practice and thirteen demos.
[Storage tests](../crates/app/src/save/regression.rs) round-trip the marks,
load historical prefixes and reject duplicate and mismatched records.

```sh
cargo test --locked -p rubiccube game::tests::tutorial
cargo test --locked -p rubiccube --features script game::tests::playback
cargo build --locked -p rubiccube --features script
python3 scripts/visual_refs.py capture --suite playback --app target/debug/rubiccube --out target/slow
python3 scripts/visual_refs.py compare --suite playback art/playback-references target/slow
python3 scripts/visual_refs.py capture --suite tutorial --app target/debug/rubiccube --out target/tutorial
```

[Slow playback](../art/screenshots/playback.txt) starts from D, which has
two one-turn groups. Check the yellow move, description and lit pieces at
the pause, during Back, Forward and the last moving turn, and while
reversing from completion. [Tutorial](../art/screenshots/tutorial.txt)
captures the seeded results and both ends of the list at 960 × 640.
Use a fresh output directory for each run. Pass the same suite name to
`compare` when comparing two runs.

## Cube properties

Run `cargo test --locked -p cube --test properties`. The [property tests](../crates/cube/tests/properties.rs)
generate the 24 orientations by closing quarter turns under composition. They
check the order of every named move in every frame, then compare the spatial
cube with compact composition after each turn. The compact model tracks the
centre frame separately because slices and wide turns can change it. Every named
pattern also goes through the inverse and orientation checks.

The generator uses the locked version of `fastrand` to draw 1–48 turns from
54 face, slice, wide and whole-cube moves. Each decimal seed generates one
sequence. The suite runs the [saved seeds](../crates/cube/tests/property-seeds.txt)
and seeds 0 through 63. Replay a single case with

```sh
RUBIC_SEED=47303 cargo test --locked -p cube --test properties generated_sequences
```

On failure the test repeatedly removes one turn while retaining the same failure
category. It prints the seed and reduced notation, and appends them to the
seed file when writable. Keep that line with the fix. On a read-only checkout,
copy the printed line without the `RUBIC_SEED=` prefix. The notation after
`#` remains useful if the generator changes.

## Physical sticker import

Run `just test-engine-local` for the fixed outside-view grids, typed error
locations, all 720 solid-face arrangements, 29,160 distinct-colour sticker
swaps on solved holds, both solution methods across 24 grips and the
144-case smoke test.
The [full corpus](../crates/cube/examples/facelet_check.rs) runs headlessly
with a worktree-local Cargo target. It reads no saved games or camera data.

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo run --locked --release -p cube --example facelet_check -- 42
cargo run --locked --release -p cube --example facelet_check -- 42 100003
```

The first command runs all cases. The second replays one by decimal seed
and zero-based index. Cases 0–99,999 compare all 54 stickers, the centre
frame and compact coordinates with a legal source after 40 seeded moves.
Each case uses the seed plus its index with wrapping arithmetic. All six
layer selections are eligible. Cycling through the 24 holds guarantees
coverage even when a scramble moves the centres.

Cases 100,000–109,999 introduce one known fault per scrambled cube. The five
faults are a flipped edge, twisted corner, reflected corner, exchanged pair
of edges and reflected centre frame. Each preserves the colour inventory
and covers all holds. An arbitrary sticker shuffle would not guarantee an
impossible cube. The runner reports the seed and index on failure.

## Physical acquisition and teaching

Run [the physical checks](physical.md#local-checks) for acquisition, diagnosis
and confirmation, plus the portable handoff from a manually entered grid to
a complete lesson. This path uses no application save or device.

The [journal tests](../crates/gameplay/tests/physical_journal.rs) restart a lesson
after every confirmed unit. [Storing sessions](persistence.md#verification) adds real files,
killed processes, failed writes and damaged or hostile documents.

## My Cube

Run `cargo test --locked -p rubiccube -- my_cube layout`. The [model tests](../crates/app/src/my_cube/tests.rs)
cover the pages, conflicts, corrections and confirmation. In the
[learner tests](../crates/app/src/my_cube/tests/learner.rs) somebody with a real
cube presses anything, makes wrong turns and still has to reach a solved cube, in
all 24 grips and with random colours. The
[frame tests](../crates/app/src/game/tests/my_cube.rs) send real keyboard and
pointer events next to a live solve and compare the 54 stickers from typing,
clicking and dragging. The [layout tests](../crates/app/src/game/tests/layout.rs)
use Bevy's own layout, text and picking without a window, for what depends on
where things are. The scripted suite runs in the real window at both
scales. It enters, corrects and confirms a cube from the keyboard at
1280 × 820, then clicks, drags, undoes and clears at 960 × 640. Its
`stickers` lines fail the run when an entry goes wrong. The suite `my-cube-solve`
goes through every page of a solve. The layout tests run both suites without a
window as well and check which page each picture would show.

```sh
cargo build --locked -p rubiccube --features script
python3 scripts/visual_refs.py capture --suite my-cube --app target/debug/rubiccube --out target/my-cube
python3 scripts/visual_refs.py capture --suite my-cube-solve --app target/debug/rubiccube --out target/my-cube-solve
```

The steps of [entering](../art/screenshots/my-cube.txt) and
[solving](../art/screenshots/my-cube-solve.txt) have no archived references. Look
at the pictures, and compare two captures with the same suite name.

## Deterministic visual references

The [reference frames](../art/references) capture the application at
`004a01d` with the script-only capture controls added before gameplay migration.
The host was an Apple M4 Pro running macOS 27.3 with Metal and a 3840 × 2160
60 Hz display. Use the same OS, adapter and fonts for pixel comparisons.
The two scale factors are explicit Bevy overrides (1× and 2× Retina density).
The window is 1280 × 820 logical pixels except for the minimum of 960 × 640.

Build the script app and use Python 3 and ImageMagick 7 on a Mac with a
visible desktop. Use new output directories for each capture.

```sh
cargo build --locked -p rubiccube --features script
python3 scripts/visual_refs.py capture --app target/debug/rubiccube --out target/first
python3 scripts/visual_refs.py capture --app target/debug/rubiccube --out target/second
python3 scripts/visual_refs.py compare target/first target/second
python3 scripts/visual_refs.py compare art/references target/first
```

Each launch uses a disposable home and copy of the scores fixture. Setting
`RUBIC_SCALE` in a script build also fixes simulation time at 1/30 second per
update and omits the changing Git revision in About. The
[steps](../art/screenshots/reference.txt) cover a solved cube, scores, Tetris,
a hint, a moving half turn, a lesson, a mistake, demonstration playback,
About and the minimum window. The fixed demonstration avoids parallel solver
timing. The website's promotional assets are separate.

The default comparison requires exactly ten frames at each scale and checks dimensions
before comparing the peak absolute difference of decoded sRGB channels.
Allow one level out of 255 for rounding. A larger difference anywhere fails.
Investigate and inspect changes before accepting a new baseline. For an
approved refresh, encode each PNG using `cwebp -lossless -exact -m 3` and
compare the resulting WebP directory with the source captures again.

The archive predates the My Cube tab, so the tab bar differs in every frame.
The archived playback image at each scale shows the pre-migration cursor.
At the scripted capture point the fifth turn, U′, is still moving. With
settlement-based playback the counter reads “Turn 4 of 8” and U′ stays
highlighted. The archive reads “Turn 5 of 8” and highlights F′. Comparing
against the original archive also shows changes in Scores, hint, mid-turn,
lesson and mistake at both scales. The last two show the new chapter labels. Scores shows the
verified top ten, current averages and grouped computer results. Hint and
mid-turn show why the time is unranked. The mid-turn reading includes
the first frame of movement. Inspect both strips, the HUD and the panel
before accepting a refresh. Repeat captures must still match each other
within the original tolerance. The script reasserts the requested pointer
position at each press and release in case it moved after hover.

## Gameplay transitions

Run `cargo test --locked -p gameplay`. The [transition matrix](../crates/gameplay/tests/transitions.rs)
starts from fifteen reachable prefixes, covering all session phases. It distinguishes
partial and complete setup, both kinds of completion and running and paused demos.
Each of the 24 commands starts with a fresh copy. The test checks acceptance and destination,
compares the entire session on rejection, and tries stale results after Stop, reset
and replacement. The portable tests supply settlement and cube observations
directly. The app regression suite also drives the animation queue.

The generator runs 100 commands for each seed from 0 through 999. It inserts
arbitrary commands into common paths and checks rejection, position identity,
permanent disqualification, finish time and score eligibility. On failure it
deletes commands while preserving the failure category. Reproduce the full
sequence by seed or the reduced trace by command names.

```sh
RUBIC_SESSION_SEED=42 cargo test --locked -p gameplay --test transitions generated_transitions
RUBIC_SESSION_TRACE='New Prepared Ack Ready Hint Compute Load Move Finish' cargo test --locked -p gameplay --test transitions generated_transitions
```

Each command advances the injected clock by 17 ms except `Expire`, which
advances it by 16 seconds. `Start` reports a committed layer movement,
`Player` or `Move` reports settlement, `Orient` reports a frame change, and `Finish` supplies a solved cube.
Use `Unsolved` to challenge the completion guard.

## Line coverage

Use `rustup component add llvm-tools-preview` for the active toolchain or
provide matching `llvm-cov` and `llvm-profdata` on PATH. The runner also
recognises Homebrew's versioned LLVM on Apple silicon. From the workspace
root run `just coverage-local`, or select a suite with
`just coverage-local portable` or `just coverage-local persistence`.
Equivalent commands with a checkout-specific target directory are

```sh
export CARGO_TARGET_DIR="$PWD/target"
python3 scripts/coverage.py portable
python3 scripts/coverage.py persistence
```

[The runner](../scripts/coverage.py) instruments workspace crates only. Each
suite gets a fresh profile directory. It merges the current test executables
and prints hit and total line counts. Per-file counts go to
`target/coverage/portable.json` and `target/coverage/persistence.json`.
Compare like platforms, toolchains and features. The [90% goal](decisions/0012-quality.md)
applies separately to each component. Percentages are informational.
Test failures, missing required scenarios and empty reports fail the check.

* **Portable** runs default-feature unit and integration tests in cube,
  acquisition and gameplay. It measures their respective `src` trees. It requires the
  [transition matrix](#gameplay-transitions) and generated transitions to
  pass, clearing single-trace and seed overrides.
* **Persistence** runs the default app test binary on macOS, measuring
  `save.rs` and the save implementation directory. The run also requires
  a passing test for each original defect in queued chapter completion,
  empty demos, interrupted mixes, solver orientation, hint eligibility,
  superseded setup jobs, Undo ordering and preserving an unreadable save.
  Update the required names alongside any intentional test renames.

The line count uses LLVM's executable lines. It excludes dependencies,
standalone test targets, save regression fixtures, top-level `mod tests`
blocks and standalone top-level `#[test]` functions. Small test-only helpers
inside production modules can still count. Doctests, ignored stress tests,
feature-only code, the graphical shell and release builds are outside these
measurements. Run [routine checks](../CONTRIBUTING.md#local-development)
separately. Inspect uncovered paths before setting any minimum percentage.

### First local coverage report

On the Mac16,11 with Rust 1.100.1 and LLVM 23.1.8, the Milestone 9
default-feature suites produced the following line counts.

| Scope | Covered | Executable | Coverage |
| --- | ---: | ---: | ---: |
| Cube | 1,454 | 1,505 | 96.61% |
| Gameplay | 1,056 | 1,224 | 86.27% |
| Persistence | 477 | 489 | 97.55% |

The 15 × 24 matrix and the 100,000 generated commands passed, as did
all eight required app regressions. These checks cover named session
transitions and failure cases. They do not exhaust all command payloads.
Gameplay is 3.73 percentage points below the goal. The largest remaining
gaps are in coaching (48 lines), session (38) and commands (37).
`RubicCube-7vl.11.10` tracks targeted portable tests before a coverage gate.
