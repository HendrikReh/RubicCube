# Gameplay

The `gameplay` crate depends on `cube`. It has no graphics, storage or system
clock dependency. The Bevy adapter in [game.rs](../crates/app/src/game.rs)
supplies monotonic time and executes asynchronous work. The app owns the
camera, interpolation, input, sound and the persisted score format.

[Physical coaching](physical.md#teach-from-the-confirmed-position) uses its own
commands and checkpoints. The virtual session and score rules below remain
independent of a learner's real cube.

## Identifiers

[BoardId and ChapterId](../crates/gameplay/src/lib.rs) validate keys at the
boundary. The board named `random` and the twelve built-in pattern IDs retain
their saved names. Free play and practice have no board. A chapter's key is
independent of its displayed title. Schema 4 keeps the historical prefixes
separate from individual achievement keys.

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
timestamp. A key starts the clock when its layer starts moving. The animation
system subtracts the part of the frame still available for that motion from
the current real timestamp, bounded by the real frame duration. A complete
solve inside one frame therefore counts the time spent moving. Any preceding
whole-cube rotation consumes its share of the frame before the timer starts.

Optional inspection defaults off and lasts 15 seconds from verified setup.
The timer starts on the earlier of the first committed layer movement and
the deadline. There are no competition penalties. A late frame uses the
original deadline, including when a computer request arrives on that frame.
Both the display and sound use the same integer ceiling of seconds left.
Entering three, two or one emits one tick. A delayed frame skips missed
ticks to avoid playing several together.

The manual clock stops on the frame where the solving layer settles. A
trailing whole-cube rotation preserves that reading. The app still waits for
the queue to drain and verifies the live cube. A further layer can invalidate
the solve. Pausing computer playback freezes its clock.

Only eligible completions enter [verified history](persistence.md#verified-boards).
The domain compares exact durations, then the app truncates to hundredths
for display. An average of 5 or 12 drops one fastest and one slowest human
result from the last 5 or 12 and divides the remaining nanoseconds. A tie
discards just one result at each end. Earlier scores stay separate.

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
switching methods cannot reinstate eligibility.

### Focus and sleep

[The time adapter](../crates/app/src/timing.rs) clears an unfinished drag
before input on focus loss or significant sleep. Switching apps keeps a
running clock and eligibility intact, even across a long frame.

The macOS adapter samples Darwin's `CLOCK_MONOTONIC_RAW` (includes sleep)
between two `CLOCK_UPTIME_RAW` reads (awake only). See `clock_gettime(3)`.
It compares elapsed intervals because the epochs can differ. Subtracting
the widest possible awake interval gives a lower bound for sleep. This
avoids counting scheduling delays between reads. An unavailable reading
breaks the sample pair. The adapter does not guess from calendar time.

At least one second of detected sleep between samples marks a live board
attempt interrupted, including inspection, search and playback. The threshold
matches one inspection tick. The player can continue, but that clock may
omit time spent asleep and the result cannot rank. A completed result is
final. [Headless tests](../crates/app/src/game/tests/timing.rs) inject sleep
separately from elapsed time so a delayed frame alone cannot disqualify.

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

## Teaching and progress

The [catalogue](../crates/gameplay/src/lessons.rs) defines three introductory
lessons, seven method stages and twelve Learn topics. Keep a chapter's key
when changing its title or position in `ChapterId::ALL`. Give each scripted
task and each demonstration a unique step key. A topic that teaches a stage
must refer to the same `Stage` for practice. Every sequence is parsed and
replayed by the catalogue tests. A new stage also needs a practice position
and a checked plan in [the method](../crates/cube/src/method.rs).

The [coach](../crates/gameplay/src/coaching.rs) works from settled turns and
camera travel. It owns the expected move, recovery moves, step focus and
remaining plan. The [Bevy adapter](../crates/app/src/coach.rs) supplies
observations, plays cues and queues requested rotations and demonstrations.
Only the session changes the game phase. When coaching ends, the summary
remains on Tutorial and releases shortcuts, highlighting and the camera.

```mermaid
flowchart TD
    Start[Select a chapter or practice stage] --> Prepare[Wait for setup and queued motion]
    Prepare --> Goal[Load task or checked method step]
    Goal --> Watch[Watch the view or settled turns]
    Watch -->|Mistake| Repair[Show inverse turns in reverse order]
    Repair -->|Corrected| Watch
    Repair -->|Replan allowed| Prepare
    Watch -->|Show me on an idle board| Show[Demonstrate remaining turns]
    Show --> Watch
    Watch -->|Step complete| Prepare
    Prepare -->|Goal reached| Record[Save achievement and release controls]
```

H and Show me require an executable turn. They cannot start while motion,
planning or a demonstration owns the board. A half turn accepts two
quarters in either direction. Reversing the first quarter restores the
original goal. Extra layers already queued after a sequence are taken
back before the next task loads. A whole-cube turn renames remaining turns
and corrections. The next scripted task uses the live centre orientation.
Piece focus uses home cells, so no renaming is needed.

After a fourth consecutive wrong turn the coach can recompute a method
plan from the current position. Fixed lessons and the last corner stage
require correction instead. A failed plan releases control without a
completion. Hints cover one step and never earn tutorial progress.

[Progress](../crates/gameplay/src/progress.rs) records only the unit the
player worked on. A full guided solve can credit several stages, each
with its own demonstration history. A single practice attempt keeps its
help flag through repairs to earlier stages. A player who follows the
instructions and performs every turn earns Independent, including after
correcting a mistake. Using Show me earns With help. Repeating an activity
can improve its mark. It cannot lower it.

Continue prefers a started chapter in display order, then the first
unseen chapter. Introductory lessons restore the saved task and rebuild
the board from earlier scripted sequences. A guided stage starts again
from a new position at that stage. See [saved progress](persistence.md#tutorial-records).

## Playback acknowledgements

[Playback](../crates/gameplay/src/playback.rs) schedules one instruction at
a time. History reserves its ID when queueing it. The matching `TurnBegan`
makes it active. After Puzzle applies the turn, `TurnFinished` with that ID
commits it once. A duplicate or out-of-order acknowledgement leaves the
cursor and move count unchanged. A short animation can start and finish in
one frame, so Bevy processes starts before completions.

The strip, explanation and highlighted pieces all follow the moving
instruction. Back selects the previous non-empty group when needed and
shows the inverse in yellow while it moves. Red identifies a coaching
correction. The count labelled done changes only at rest. The camera returns
to the teaching view during explained playback, pause and review so that
the face names still match the instructions.
Whole-cube rotations advance the sequence without counting as moves.
The session phase alone selects automatic playback.
Pausing allows the current motion to finish. Stop discards the plan and
leaves the cube in free play. The layer finishes visually without delivering
a completion to the replacement session. A computer solve still
needs the [final live board check](solver.md) before recording a result.

## Computer timing and speed

[ComputerClock](../crates/gameplay/src/computer.rs) takes its measurements
from the same monotonic session clock as the total. The accepted Solve
command starts a new interval and preserves any earlier loss of eligibility.

| Interval | Boundaries |
| --- | --- |
| Search | Accepted Solve through publication of a verified plan |
| Playback | Publication through settlement of the final solving turn |
| Total | Search plus playback, measured before display rounding |

Search includes waiting for buffered turns, worker scheduling and the
validation step. The worker's own elapsed time is a separate diagnostic.
A solution is first polled on an update after launch. A single move can
still settle in the publication frame. In that case the frame clock records
zero playback time and the full interval as search. Time spent paused is
excluded from the clock. Pausing, stepping or getting help disqualifies
the result even if the puzzle ends solved.

Compare scores only on the same board with the same method and fixed
speed. The speed at Solve applies until settlement. Selecting another
speed during search or playback marks the attempt **Mixed**, even when
switching back immediately. Reselecting the same speed does nothing.
Changing speed after the final turn leaves the completed result intact.
