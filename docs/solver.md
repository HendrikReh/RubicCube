# Solver orientation and validation

The two-phase solver returns turns in the orientation it received. The
layer-by-layer planner also names faces relative to its starting cube.
Moving the camera view across a corner normally renames the cube, queued
playback and player history together. A worker cannot see those changes.

During computation the view can move, but logical renaming waits until the
result has been collected. Before playback, the app applies all the returned
turns to a copy of the current cube. An invalid solution leaves the original
cube in untimed free play. After loading, the view can rename the cube and
playback together again whenever the puzzle is at rest.

A second check tests the live cube at the end of playback. Finishing the list
of moves alone cannot earn a score. The [regression cases](../crates/app/src/game/tests/solving.rs)
cover both methods across a corner, an invalid response and truncated playback.

The app supplies [a scheduling hint](platform.md) to each search thread.
The standalone solver and its benchmark inherit the operating system's
default scheduling. Record that distinction when comparing timings.

## Request ownership

[Requests](../crates/gameplay/src/request.rs) tracks one outstanding request
per puzzle. The ticket captures a serial number, session, position revision,
logical orientation and requested setup or solving method. The serial changes
even for a retry of the same operation on the same position. The
[Bevy adapter](../crates/app/src/game.rs) owns one task handle and a fresh
cancellation token. A worker gets a snapshot of the cube and returns its
ticket with either a result or an error. It never writes to the live cube.

Setup can replace a moving puzzle. A solve waits until the last player turn
has settled before copying the cube. Scripted waits and headless tests check
both pending operations and live workers, including the frame between that
settlement and the first search poll. At each poll the adapter cancels work
that no longer matches the current session, revision, frame or operation.
If the new position still needs a solution, it starts again on that
position. Stop and replacement discard the old handle and signal cancellation
without waiting for a worker to exit. Shared search tables survive cancellation.

The adapter consumes the matching ticket once, before interpreting success
or failure. A superseded response cannot abandon the replacement session.
For a current request, a failure leaves the cube in untimed free play. A
setup supplies a starting rotation and turns. The adapter checks the resulting
position, including the requested stage for practice. The session checks named
patterns against the catalogue and verifies the setup again after the motion
acknowledgements. Solution playback is built privately, checked against the
live cube and only then published. The [setup tests](../crates/app/src/game/tests/setup.rs)
and [solver tests](../crates/app/src/game/tests/solving.rs) cover replacement,
frame changes, stale revisions, cancellation and late errors.

```mermaid
flowchart TD
    Start[Issue request and copy cube] --> Worker[Prepare setup, search or plan]
    Start -->|Stopped or replaced| Cancel[Signal cancellation and drop handle]
    Worker --> Ticket{Current ticket?}
    Ticket -->|No| Drop[Discard result or error]
    Ticket -->|Yes| Consume[Consume once]
    Consume -->|Setup| Setup[Validate start, turns and target]
    Setup -->|Valid| Motion[Mix and verify acknowledgements]
    Consume -->|Solution| Replay[Validate and replay on a copy]
    Replay -->|Valid| Playback[Publish playback]
    Playback --> Check{Live cube solved?}
    Check -->|Yes| Score[Check eligibility]
    Check -->|No| Free[Untimed free play]
    Consume -->|Worker error| Free
    Replay -->|Invalid| Free
    Setup -->|Invalid| Free
```

## Requesting a solution

Play and the scripted solve command use target zero and a 100 ms soft budget.
The label **Short solution** makes no optimality promise. The saved identifier
remains `Shortest`. Run `cargo run --locked --release -p cube --example bench`
to compare the 100 and 250 ms budgets on the same 200 positions.

Build the search tables once and reuse the solver. Each independent request
gets a fresh cancellation token. This example uses both methods on the
same position.

```rust
use cube::{Cancellation, Cube, Limits, SolveError, Solver, method, patterns};
use std::time::Duration;

fn main() -> Result<(), SolveError> {
    let solver = Solver::new();
    let position = Cube::from_sequence(&patterns::PATTERNS[0].turns());
    let token = Cancellation::default();
    let limits = Limits { target: 0, time: Duration::from_millis(100) };
    let answer = solver.solve(&position, limits, &token)?;
    answer.validate(&position)?;

    // A lesson uses its own algorithm and returns explanations and piece focus.
    let steps = method::plan(&position, &Cancellation::default())?;
    method::validate_plan(&position, &steps)
}
```

The two-phase search can stop once it reaches the target length. Target zero
keeps looking for improvements on an unsolved cube. The time limit is soft.
Workers check elapsed time periodically and only stop for time once they
have an answer. The engine default remains 19 moves and 250 ms.

Keep a clone of the token and call `cancel()` on it to interrupt either search
phase or a lesson. Replacing or dropping an app job signals its workers and
discards their result. Cancellation returns `SolveError::Cancelled`. Exhausting
the search or practice bounds returns `Exhausted`. An empty answer is valid
only for an already solved cube.

The engine replays each answer before returning it. Invalid turns for the
requested position give `InvalidSolution`. A lesson must also have nonempty
instructions and moves, valid focus cells, rotations before other turns in
each step, and stages consistent with progress. A corner-twisting round may
temporarily disturb earlier layers. The planner checks completion of that
stage before advancing. A broken lesson returns `InvalidPlan`.
