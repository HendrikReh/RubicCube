# Changelog

## Unreleased

- Playback keeps the current instruction and highlighted pieces visible until the layer settles. Back shows the inverse move.
- Buttons, shortcuts, committed drags and scripted turns now share the same gameplay checks. About blocks gameplay even in the frame it opens.
- Setup and solver results are tied to the requested position and orientation. Late failures cannot interrupt a newer attempt.

- A cancelled drag leaves the clock stopped. A committed drag counts from the start of the layer movement. Inspection uses its exact deadline even across a slow frame.
- Undo follows the cube when a hint changes its orientation. Replacing the puzzle releases any pending sticker press.
- A session now verifies each setup turn and the complete board before it can earn a score. Timing, score eligibility and Undo run in a portable gameplay crate.

- Short solution replaces Shortest in Play and Scores. It uses a 100 ms soft search budget and keeps existing score records compatible.
- Stop and changing positions now cancel background searches. Both solve methods check their results before playback.
- Half turns, slices and wide turns count once each. Whole-cube rotations cost no moves.
- The cube library now checks turn construction, rotations and compact positions. Search and teaching calls accept cancellation and return typed errors.

- One running copy owns the save. Other copies show a read-only notice. Failed writes keep your changes in memory and offer Retry save.
- Saves use validated atomic replacement and keep two previous generations. Recovery preserves damaged originals under unique names and loads the newest usable backup.
- Schema 2 imports older results under Earlier scores and keeps previous chapter marks visible. Unsupported versions stay untouched.
- Script builds use an isolated fixture or keep changes in memory. Screenshot runs have separate save folders.

- Completing the final tutorial task with more turns queued now advances the lesson once.
- Hint and Show me leave the cube playable when a lesson has no turn to demonstrate.
- Cancelling setup or mixing leaves an untimed cube. A partial scramble cannot earn a score.
- Turning the view during a search keeps both solvers aligned. Playback must solve the actual cube before a result counts.
- Using a hint keeps the attempt off both scoreboards, even before the first move.
- Replacing a session discards its pending setup, late turns and old solver results.
- Undo targets the latest player turn, including queued and moving turns. A successful Undo rules out a score. Stop respects reversals already accepted.
- If the save cannot be read or safely moved aside, the app keeps changes in memory for that session and preserves the original and any previous recovery copy.
