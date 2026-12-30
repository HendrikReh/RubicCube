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
