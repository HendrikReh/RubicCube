# Changelog

## Unreleased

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
