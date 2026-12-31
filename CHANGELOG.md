# Changelog

## Unreleased

## 0.3.0 · 2026-12-31

The first release, and the first app to download.

### My Cube (preview)

- My Cube is a new tab between Play and Learn. Copy the stickers of a real cube with the mouse or the keyboard, get help with stickers that cannot be right, and compare the result with your cube. ⌘ 5 opens it, and the other shortcuts stay as they were.
- My Cube shows you how to solve your real cube. Teach me explains one turn at a time, Guide me a whole step, and Hint leaves the turns to you. Nothing counts before you press Done. You can pause at any time, look back, watch the rest first, follow a short way, or say that your cube looks different.
- Ten short introductions in My Cube, for the cube in your hands. After every stage the app tells you what your cube should look like.
- My Cube keeps your cubes when you quit. A solve goes on at the exact next turn after you have compared the cube once more. Each cube has its own file with two earlier generations, and a damaged one leaves the others and the scores alone.

### Play and the computer

- Short solution replaces Shortest in Play and Scores. It uses a 100 ms soft search budget and keeps existing score records compatible.
- Stop and changing positions now cancel background searches. Both solve methods check their results before playback.
- Half turns, slices and wide turns count once each. Whole-cube rotations cost no moves.
- During explained playback, Back shows the reverse move in yellow and the camera returns to the teaching view.
- Playback keeps the current instruction and highlighted pieces visible until the layer settles. Back shows the inverse move.
- An explained solve no longer fails when the cube was left inside a round of twisting the last corners.
- Turning the view during a search keeps both solvers aligned. Playback must solve the actual cube before a result counts.
- Setup and solver results are tied to the requested position and orientation. Late failures cannot interrupt a newer attempt.
- A cancelled drag leaves the clock stopped. A committed drag counts from the start of the layer movement. Inspection uses its exact deadline even across a slow frame.
- Undo targets the latest player turn, including queued and moving turns. A successful Undo rules out a score. Stop respects reversals already accepted.
- Undo follows the cube when a hint changes its orientation. Replacing the puzzle releases any pending sticker press.
- Cancelling setup or mixing leaves an untimed cube. A partial scramble cannot earn a score.
- Replacing a session discards its pending setup, late turns and old solver results.

### Tutorial

- Tutorial chapters and practice stages now keep separate results. Introductory lessons resume at task boundaries. Doing all the turns yourself earns Independent, which survives a later assisted attempt.
- The coach handles queued turns, corrections and rotations across tasks. Finished lessons release the camera and shortcuts.
- Completing the final tutorial task with more turns queued now advances the lesson once.
- Hint and Show me leave the cube playable when a lesson has no turn to demonstrate.

### Scores

- Human scores now keep the latest 1,000 verified solves per board and an independent top ten. Exact durations decide ranks and trimmed averages. Version 3 keeps both earlier score groups separate.
- Computer results show search, playback and total time. Fixed speeds have separate rankings for each method. Mixed runs appear unranked.
- The timer includes movement inside a single frame and excludes trailing cube rotations. Switching apps releases unfinished drags. Significant Mac sleep disqualifies a live board, and the timer explains why a result is unranked.
- A session now verifies each setup turn and the complete board before it can earn a score. Timing, score eligibility and Undo run in a portable gameplay crate.
- Using a hint keeps the attempt off both scoreboards, even before the first move.

### Saving

- One running copy owns the save. Other copies show a read-only notice. Failed writes keep your changes in memory and offer Retry save.
- Saves use validated atomic replacement and keep two previous generations. Recovery preserves damaged originals under unique names and loads the newest usable backup.
- Schema 2 imports older results under Earlier scores and keeps previous chapter marks visible. Unsupported versions stay untouched.
- Save version 4 retains historical chapter marks separately. Opening an older save keeps the original file until the next change.
- If the save cannot be read or safely moved aside, the app keeps changes in memory for that session and preserves the original and any previous recovery copy.
- Closing a save writer now explicitly releases its lock even when a temporary duplicate handle remains open.

### Window and keys

- Fast Shift and Command shortcuts now follow key order even when released in the same frame. Releasing and pressing again quickly no longer leaves a layer stuck.
- Buttons, shortcuts, committed drags and scripted turns now share the same gameplay checks. About blocks gameplay even in the frame it opens.
- The panel keeps unrelated widgets and scroll position when settings change. Scores refresh when the selected board gets a result.
- Moving between displays with different pixel densities keeps the full panel width beside the cube.

### For developers

- The cube library now checks turn construction, rotations and compact positions. Search and teaching calls accept cancellation and return typed errors.
- Script builds use an isolated fixture or keep changes in memory. Screenshot runs have separate save folders.
- The app contains the licence texts of all its libraries. `scripts/release.py` builds, signs and checks a release.

### Licence

- RubicCube is now under the RubicCube Noncommercial License 1.1. It says more clearly that paid lessons and material for sale are commercial use, and that free lessons and solving your own cubes are not. Copies received under version 1.0 keep their terms.
