# Gameplay regression tests

Run `cargo test --locked -p rubiccube game::tests` from the workspace.
For a linked checkout, use its own target directory. The full suite is
`cargo test --locked --workspace`.

The fixture in [game/tests.rs](../crates/app/src/game/tests.rs) drives the same
ordered systems as the windowed app, starting with keyboard shortcuts. Send
Bevy `KeyboardInput` messages in one frame to check the order of turns and Undo.
The fixture supplies
an in-memory save and a camera without a window. It does not exercise OS input,
rendering or sound output.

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
