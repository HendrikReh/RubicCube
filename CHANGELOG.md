# Changelog

## Unreleased

- Completing the final tutorial task with more turns queued now advances the lesson once.
- Hint and Show me leave the cube playable when a lesson has no turn to demonstrate.
- Cancelling setup or mixing leaves an untimed cube. A partial scramble cannot earn a score.
- Turning the view during a search keeps both solvers aligned. Playback must solve the actual cube before a result counts.
- Using a hint keeps the attempt off both scoreboards, even before the first move.
- Replacing a session discards its pending setup, late turns and old solver results.
- Undo targets the latest player turn, including queued and moving turns. A successful Undo rules out a score. Stop respects reversals already accepted.
- If the save cannot be read or safely moved aside, the app keeps changes in memory for that session and preserves the original and any previous recovery copy.
