# macOS services and native calls

The Apple silicon app owns native integration. The [cube](../crates/cube/src/lib.rs)
and [gameplay](../crates/gameplay/src/lib.rs) libraries forbid unsafe code.
Neither links a macOS framework. The deployment target still needs the checks
in [ADR 0001](decisions/0001-platform.md).

```mermaid
flowchart LR
    UI[About and scores] --> Native[App platform adapter]
    Save[Normal and scripted storage] --> Native
    Script[Scripted Quit] --> Native
    Search[App solver factory] --> Solver[Portable solver]
    Solver -->|Worker start callback| Priority[App scheduling hint]
    Native --> Darwin[macOS]
    Priority --> Darwin
    Clock[Sleep sampler] --> Darwin
```

## Unsafe call inventory

Review the complete set with `rg -n 'unsafe' crates`. The app's
[platform adapter](../crates/app/src/platform.rs) owns the first four calls.
The [sleep sampler](../crates/app/src/timing.rs) owns the last.

| Call | Preconditions and owner | Failure behaviour |
|---|---|---|
| `localtime_r` | Convert the unsigned score timestamp to `time_t` with a range check. Pass a live timestamp and aligned writable `tm` storage. Only read the result after success. | A null result, invalid day or month, or overflow produces a dash in Scores. The stored timestamp stays intact. |
| `sysctlbyname` | Read only the OS version, chip name and physical core count. Each static name ends in NUL. The writable slice has a matching byte count. The new-value pointer is null. | Check status and returned size before slicing. Reject missing terminators, invalid UTF-8, empty or multiline values and nonpositive or incorrectly sized counts. Omit unavailable fields in About and its report. |
| `pthread_set_qos_class_self_np` | Each scoped search thread requests interactive priority with relative priority zero on itself. macOS chooses the cores. | A nonzero status is logged at debug level. Search proceeds at the inherited priority. |
| `performSelectorOnMainThread:withObject:waitUntilDone:` | Only a script build uses the typed AppKit bindings. Check the main thread marker before obtaining the shared application. Queue `terminate:` with a nil sender and no wait so the event loop handles Quit outside the frame. | A missing main thread marker or unsupported platform makes the script exit with an error. AppKit provides no completion result, so check process exit with a timeout. |
| `clock_gettime` | The macOS sampler uses a writable `timespec` and reads continuous time between two uptime samples. | A failed call, negative seconds or invalid nanoseconds breaks the interval. The next valid sample establishes a new baseline. |

The [solver](../crates/cube/src/solver.rs) calls the optional hook once per
search worker, six times for a solve and twice for a random scramble.
Table builders and the standalone benchmark use their inherited priority.
Cancellation, validation and the search budget stay in the solver.

## Paths, UI and window lifetime

Ordinary saves and the automation guard derive the personal folder from the
same home-directory lookup. Without a home directory the normal save is
read-only and scripts use memory. The [storage adapter](persistence.md) owns
Unix file flags, locking and replacement. The About dialog displays a
home-relative path. Copying a report is explicit and scripts leave the
clipboard alone.

The [UI](../crates/app/src/ui/mod.rs) keeps a strong handle to the Avenir
Next font collection for the lifetime of the app. If the file cannot be
read, it warns and leaves Bevy's font discovery enabled. Bevy 0.20 can
reload a discovered font after two quiet frames, leaving earlier glyph
textures allocated. Retire the handle only after repeated text changes
separated by idle frames show stable glyph storage and matching visuals.

The window adapter deliberately retains a raw handle clone for each added
window until process exit. This single-window workaround prevents the render
thread from owning the final AppKit release while the main thread waits for
it. Verify ordinary shutdown and scripted `terminate` separately. Before
removing the workaround, repeat launch and exit under load, including the
[release gate](decisions/0012-quality.md) of 100 launch and quit cycles.

## Verification

Run the workspace tests and script tests on a Mac. They cover invalid dates,
unavailable system details, malformed data, off-thread termination, path
isolation, sampling and the search hook.

```sh
cargo test --locked --workspace
cargo test --locked -p rubiccube --features script
cargo tree --locked -p cube -p gameplay
```

For the event-loop path, use the [isolated script setup](../CLAUDE.md#build--test)
with a visible display. Run a script containing `wait 1` followed by
`terminate`, then repeat with `quit`. Both processes should exit successfully.
Inspect [reference frames](testing.md) for About and Scores on the same host.
