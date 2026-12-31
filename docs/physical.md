# Physical cube acquisition and coaching

The portable libraries can take a hand-entered grid through a complete lesson.
[My Cube](ui.md#my-cube) puts them on the screen. The [handoff test](../crates/gameplay/tests/physical_handoff.rs)
shows the caller's responsibilities with a custom colour scheme and a separate simulated cube.
There is no camera access or score board in this path. The app
[stores the sessions](persistence.md#sessions-with-real-cubes).

## Establish a return grip

In [acquisition](../crates/acquisition/src/lib.rs), `Face` is a stable home colour.
`Scheme::new` takes six display names in URFDLB order. Labels are trimmed, unique
under lowercase comparison and limited to 64 UTF-8 bytes apiece. A new scheme
relabels the same identities. Changing the actual colour assignments requires
checking the grids again. The standard scheme has white up, green front and red right.

Choose two adjacent centre colours and call `hold(top, front)`. A matching
or opposite pair cannot define a grip. Use `Draft::new(scheme, grip)` for a new
scan. Its six centres are locked. Each editable cell takes a home colour or
`None`, at the [outside-view sticker offset](cube-model.md#importing-physical-stickers)
in this return grip. The source of a cell travels with the evidence when
rotating a grid. Count includes centres, so the remaining quantity of each
colour is nine minus its inventory. Overfilled grids remain editable.

For a known sequence, `Draft::from_scramble` starts with a solved cube in the
specified hold, parses the entire notation and retains the actual ending frame.
For a new camera or photo observation, switch source, then request a
[capture](../crates/acquisition/src/orientation.rs) with the top and front
colours seen now. Its view gives the target face, clockwise grid correction
and rotation from the return grip. The inverse takes the learner back.
Sample a single face using one request and submit all nine cells together.
A wrong or doubtful centre, mixed revisions and stale results fail before
editing. Ask before replacing manual overrides. A retake preserves the
other five grids. These interfaces accept observations supplied by the caller.

## Review and confirm

The draft keeps up to 128 undo edits. Undo and redo restore evidence under a
fresh identity. Editing after undo discards the redo branch. Source changes,
retakes and a new capture request supersede outstanding work. Clone a
`Snapshot` to analyse a revision without owning the editable draft.

1. Call [`validate`](../crates/acquisition/src/validation.rs) for local conflicts,
   overfilled colours, uncertain observations or missing cells. Complete
   candidates must pass `Cube::from_facelets`.
2. Optionally call [`diagnose`](../crates/acquisition/src/search.rs) with the
   faces whose orientation is in question, a work budget and a cancellation
   token. Empty face selection keeps the grids in the entered orientation.
   The search considers at most six missing cells and 65,536 nodes. It stops
   at a second distinct solution and reports distinguishing offsets. A cap,
   cancellation or ambiguous result gives no authority to edit the draft.
3. Compare a unique proposal with the real cube. `accept` applies reviewed
   rotations and inferred cells as one undoable edit. Validate again to
   obtain a fresh candidate. A doubtful colour requires direct review.
4. Ask the learner to compare all faces. Only `confirm` on a current,
   matching candidate returns a `Confirmed` cube, scheme and revision.
   Keep the scheme beside the session for displaying actual colour names.
   Use the held cube as the input to `gameplay::physical::Session::new`.

To keep a draft, store the `evidence` of its cells with the scheme, hold and source.
`Snapshot::restore` accepts only evidence that editing could have produced, although the
stickers may still be incomplete or contradictory. `Draft::from` continues with a new
revision and no undo steps, so no result from before the restart can apply.

## Teach from the confirmed position

The [physical session](../crates/gameplay/src/physical.rs) owns the confirmed
cube. The caller captures a ticket with each command at the time of input.
A ticket binds the session, position revision, request serial and lesson
cursor. Keep it attached to delayed commands and observations. Never replace
a stale ticket with a freshly read one.

| State | Action | Result |
| --- | --- | --- |
| Comparing | Accept the displayed start or correction | Agree on the cube, plan, continue a preserved suffix or finish if solved |
| Planning | Run the owned request and deliver its response | A matching validated plan begins instruction. A superseded response is rejected. |
| Instructing | Show a turn or group | Record an expected endpoint for that unit in the current grip |
| Waiting | Seek within the demonstration or submit evidence | Only the preview or confidence changes. A contradiction or help request enters recovery. |
| Waiting | Explicitly confirm once | Emit one committed checkpoint, then show the next objective or finish |
| Recovering | Supply a corrected legal cube | Stage a fresh comparison while keeping the previous agreement |
| Paused | Resume | Compare again before proceeding |
| Complete | Replace or exit | Start another session or close this one |

Pause an active lesson before losing input focus. Suspension, correction
during planning, replacement, exit and drop invalidate outstanding planning
work. Replacement allocates a different session identity even for identical
stickers. The closed session rejects all commands.

[Instructions](../crates/gameplay/src/physical/lesson.rs) use the planner's
face-relative turns. A regrip is a separate confirmation and counts zero.
A half-turn counts once. A group ends at the current explanation boundary.
The instruction exposes expected locations and sticker directions of its
focused pieces. Compare only visible directions, since a plain centre's
spin cannot be observed. Matching all stickers can verify the expected
position. Partial evidence never verifies the whole cube, and even a full
match still requires explicit confirmation.

The final corner sequence protects its starting position and exact cursor.
An unchanged rescan retains the next turn even when lower layers look
scrambled. If `requires_original_grip` is true, restore the requested hold
before comparing again. An explicitly agreed different legal position
retains earlier stage achievements. If it lies further on in the current
step, the lesson continues there. Otherwise it plans again. A cube that is
solved before the last turn of a step is finished at once. Checkpoints
never enter virtual rankings or advance virtual tutorial achievements.

`Follow` replaces the rest of the lesson with other turns to the solved cube, one
at a time and without explanations. `step` is `None` until `Teach` plans a
lesson from wherever the cube is by then. A break keeps the other turns. A
correction to another cube, or a new start of the app, leads back to a lesson.
`is_rerouted` tells the two apart. `ahead` lists the rest of the lesson for a
preview.

[The introductions](../crates/gameplay/src/lessons.rs) are the text of the ten
tutorial chapters for a cube in the learner's hands. The first three leave the
cube as it was, so they can be tried in the middle of a solve. The seven stages
share their text with Learn. `lessons::finished` says what to look for after a
stage.

### Keep and resume a session

Start a [Journal](../crates/gameplay/src/physical/journal.rs) with the first
`Agreed` checkpoint and `record` each later `Agreed` or `Committed` one. It
rejects a checkpoint that is repeated, missing its predecessor or from another
session. The position is always the replay of the entries.

`Session::resume` returns to the comparison with nothing pending. After the
learner accepts, the request plans again from `Checkpoint::origin` and walks to
the saved cursor. This restores the next turn even inside the final twists,
where the planner alone could not tell a twist in progress from a scramble. A
correction keeps the origin and the cursor too, since the learner has often made
just the turns that were asked for. If the plan does not lead to the agreed
position, the session plans from there.
`Session::returning` turns the learner's answer into a command.

## Local checks

Run `just test-acquisition-local` and `just test-gameplay-local`. The
[transition matrix](../crates/gameplay/tests/physical_transitions.rs) uses a
fresh session per command, phase and ticket condition. The [lesson tests](../crates/gameplay/tests/physical_lesson.rs)
exercise seven starting stages in all 24 holds, apply the instructions to a
separate cube and interrupt the final algorithm one turn at a time. The
[routes](../crates/gameplay/tests/physical_routes.rs) leave a lesson for other
turns and come back to it.
