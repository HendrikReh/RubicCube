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

The app keeps the cancellation token with its task handle. The worker has a
clone of the token and its own copy of the position. Only a job still held by
the app can supply a result.

```mermaid
flowchart TD
    Request[Copy the current cube] --> Search[Two-phase search]
    Request --> Lesson[Teaching planner]
    Search --> Replay[Replay in the input frame]
    Lesson --> Stages[Check lesson stages and focus]
    Stages --> Replay
    Replay -->|Valid and still current| Playback[Load playback]
    Replay -->|Invalid| Free[Untimed free play]
    Playback --> Check{Live cube solved?}
    Check -->|Yes| Score[Check eligibility]
    Check -->|No| Free
    Request -->|Stopped or replaced| Cancel[Signal cancellation and drop the job]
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
