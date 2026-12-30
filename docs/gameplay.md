# Gameplay

The `gameplay` crate depends on `cube`. It has no graphics, storage or system
clock dependency. The Bevy adapter in [game.rs](../crates/app/src/game.rs)
supplies monotonic time and executes asynchronous work. The app owns the
camera, interpolation, input, sound and the persisted score format.

## Identifiers

[BoardId and ChapterId](../crates/gameplay/src/lib.rs) validate keys at the
boundary. The board named `random` and the twelve built-in pattern IDs retain
their saved names. Free play and practice have no board. A chapter's key is
independent of its displayed title. The schema 2 progress prefix still uses
the existing ten-chapter order.

A `PositionId` combines the session and the position revision. Replacement
starts a new session even if the puzzle looks identical. A settled turn
changes its revision. An app job captures the pair before starting work.
A late completion for a different pair has no authority over the current cube.

## Commands and effects

[Actions](../crates/app/src/actions.rs) translate input before calling
[Session::dispatch](../crates/gameplay/src/command.rs). Only gameplay intent
crosses this boundary. Tabs, settings, the clipboard, camera orbit and the
continuous angle of a held layer remain in Bevy.

| Input | Command | Accepted effect |
| --- | --- | --- |
| Turn key, Learn button, script turns or coach imitation, committed drag | Turn | Queue a player move or settle the held layers |
| Backspace, Command-Z or Undo | Undo | Reserve one reversal or remove one pending turn |
| Pattern, shuffle, practice, chapter | Setup or Lesson | Replace the session and prepare the requested board or lesson |
| Computer method | Solve | Start computation after buffered motion settles |
| H, Hint, Show me, Go on from here | Hint, ShowStep, Replan | Start a hint, demonstrate an available turn or refresh the plan |
| Learn sequence, Space, arrows or playback controls | Demo, PlayPause, Forward, Back | Start or replay a demo, pause, resume or step |
| Reset, Stop, Escape | Reset or Stop | Replace the board, abandon work or hide a hint |

While About is open only Close and Copy details respond. The H shortcut
requests Show me when a coach is active. The Hint button stays disabled then.
The adapter takes a fresh snapshot of motion, teaching and playback for each
command. The panel uses the same queries. Dispatch updates the session and
returns one typed effect. The app applies it before reading another action.
Rejection emits no receipt, sound or logical move. An uncommitted drag returns
visually to zero. A replacement drops a pending drag start and cancels work.

```mermaid
flowchart LR
    Input[Keys / panel / script / drag] --> Action
    Action --> Dispatch[Session.dispatch]
    Dispatch -->|accepted| Effect[Apply event]
    Effect --> Receipt[Accepted / tap]
    Effect --> Worker[Jobs]
    Worker -->|verified result| Motion
    Effect --> Motion[TurnBegan]
    Motion --> Settled[TurnFinished]
    Settled --> Session[Session and coach]
    Session -->|verified completion| Save
```

Receipts preserve input order. Motion start and settlement have their own
notifications. A queued key can be undone without ever starting. Only
settlement changes the cube, and completion is checked after the last
settlement of a frame. Sounds for motion follow the start notification.
The app executes storage effects after the domain verifies the outcome.

## Session transitions

[Session](../crates/gameplay/src/session.rs) owns the phase and its data.
Computing, playback and pause carry the selected method. Inspection carries
an absolute deadline. Completion holds an exact duration, move count, solver
and optional eligible board. A tutorial names its chapter. A demonstration
has no score board.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Preparing : choose position
    Preparing --> Mixing : current result
    Mixing --> Ready : all setup turns verified
    Mixing --> Inspecting : verified with inspection
    Mixing --> Tutorial : practice
    Mixing --> Idle : free play
    Idle --> Tutorial : lesson
    Idle --> Demo : learn sequence
    Demo --> Idle : finished
    Tutorial --> Idle : finished or stopped
    Ready --> Solving : first layer
    Inspecting --> Solving : first layer or deadline
    Idle --> Computing
    Ready --> Computing
    Inspecting --> Computing
    Solving --> Computing : takeover
    Computing --> Playing : verified solution
    Playing --> Paused : pause or step
    Paused --> Playing : resume
    Solving --> Done : solved at rest
    Playing --> Done : solved at rest
    Paused --> Done : final step
    Done --> Paused : review computer moves
    Done --> Idle : player turn
```

The diagram shows principal paths. From any phase a new setup, lesson,
demo or reset replaces the session. A free solve or takeover after completion
cannot qualify. Stop during setup or an active attempt returns to untimed
play, leaving the current physical puzzle in place. Hiding a hint keeps the
attempt and its disqualification. Stop in free play drops pending player
keys but preserves accepted reversals.

Fallible transitions return `Rejected` before mutating on a bad phase,
out-of-order setup turn, stale job identity or failed board check. The app
ignores stale work, cancels superseded jobs and abandons a broken current
setup or solution. It verifies the ordered setup acknowledgements and the
live cube against the requested scramble before enabling a timed attempt.
Only a verified finish can ask storage to record a result.

## Timing and eligibility

[Attempt](../crates/gameplay/src/attempt.rs) receives monotonic timestamps
from Bevy real time. Tests inject durations directly. A committed drag
starts at the threshold crossing. Releasing without a turn discards that
timestamp. A key starts the clock when its layer starts moving. A whole-cube
turn does not start it. Inspection lasts 15 seconds. A late frame uses the
original deadline, including when a computer request arrives on that frame.

The clock stops at settlement of the solving turn. Pausing freezes the
elapsed duration. Live displays truncate to hundredths using integer
arithmetic. The schema 2 adapter still stores floating-point seconds, so
saved results retain the precision limits of that format. Exact durations
are available throughout gameplay.

| Event | Score decision |
| --- | --- |
| Verified random or pattern setup | Eligible until disqualified |
| Free play, practice, tutorial, demo, incomplete setup | No score |
| Camera or whole-cube rotation | Unchanged |
| Hint, demonstration, accepted Undo or interruption | Disqualified |
| Computer before the first move and before inspection expires | Keeps current eligibility |
| Computer takes over after the timer starts or a queued player layer settles | Disqualified |
| Pause, manual playback step or reviewing a completed solve | Disqualified |
| Invalid request or rejected Undo | Unchanged |

A new attempt clears the previous reasons. Hiding help, resuming and
switching methods cannot reinstate eligibility. Focus changes alone are
not an interruption signal. The domain accepts an explicit interruption
without inventing a suspension threshold.

## Turn history

[History](../crates/gameplay/src/history.rs) owns the queue, the one started
intent and the committed player stack. [Puzzle](../crates/app/src/puzzle.rs)
holds the spatial cube, the interpolation and the active turn ID. It settles
each ID once, in order, even when several turns fit into a single frame.
Replaced motions can finish visually without notifying a new session.

Undo first removes the most recent waiting player turn. Otherwise it reserves
the inverse of the active player turn, then works backwards through settled
history on subsequent requests. A held drag cannot be undone. Setup, coach
and playback turns never enter player history. When the view or coach rotates
the cube, previous player moves are renamed into the current frame.
See [testing](testing.md) for command replay and the visual controls.

## Playback acknowledgements

[Playback](../crates/gameplay/src/playback.rs) schedules one instruction at
a time. History reserves its ID when queueing it. The matching `TurnBegan`
makes it active. After Puzzle applies the turn, `TurnFinished` with that ID
commits it once. A duplicate or out-of-order acknowledgement leaves the
cursor and move count unchanged. A short animation can start and finish in
one frame, so Bevy processes starts before completions.

The strip, explanation and highlighted pieces all follow the moving
instruction. Back selects the previous non-empty group when needed and
shows the inverse while it moves. The completed count changes only at rest.
Whole-cube rotations advance the sequence without counting as moves.
The session phase alone selects automatic playback.
Pausing allows the current motion to finish. Stop discards the plan and
leaves the cube in free play. The layer finishes visually without delivering
a completion to the replacement session. A computer solve still
needs the [final live board check](solver.md) before recording a result.
