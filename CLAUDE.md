# Project Instructions for AI Agents

This file provides instructions and context for AI coding agents working on this project.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:cdcea925 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for durable project facts — not per-tool memory files, which fragment across accounts; keep per-operator preferences in your harness's own memory

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->


## Build & Test

```bash
cargo run                       # the app, quick to build
cargo test --workspace          # rules, solver, teaching method, app logic
scripts/bundle.sh               # dist/RubicCube.app, optimised
scripts/release.py --local      # rehearse the release ZIP; see docs/release.md
python3 scripts/notices.py write    # after a new or updated library
cargo run --release -p cube --example bench     # solver speed

# Meshes, reflections and icon; sounds. The results are checked in.
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P art/build_assets.py
python3 art/build_sounds.py

# Screenshots and film for the website, results in pages/assets. Look at them
# before committing: the cubes are random.
art/build_screenshots.sh
```

To check the app itself, drive it from a text file. It clicks, drags, types and
takes screenshots; the commands are listed at the top of
`crates/app/src/script.rs`. The window hangs off the right edge of the screen
with only a sliver in sight, lets clicks through and never moves the real
pointer. Script builds keep changes in memory by default. To start from a
fixture and inspect the resulting save, copy `art/screenshots/fresh.json` or
`scores.json` to a new temporary directory.

```bash
fixture=$(mktemp -d)
cp -f art/screenshots/scores.json "$fixture/save.json"
RUBIC_SCRIPT=steps.txt RUBIC_SAVE="$fixture/save.json" cargo run --features script
```

Use a regular file in an existing directory. Script builds reject links,
the app's Application Support folder and invalid paths, then run in memory.
The screenshot script creates a fresh fixture directory for each run, even
when reusing `RAW`. Ordinary builds ignore `RUBIC_SAVE`.

macOS does not draw windows that are fully covered or on a sleeping display, and
Bevy does not update then: scripts stall and screenshots are black.

## Architecture Overview

- `crates/cube`: no graphics, no dependencies on Bevy.
  - `spatial.rs` is the cube as pieces in space, `cubie.rs` the compact form for
    the solver, `turn.rs` turns and notation, `geometry.rs` axes and rotations.
  - `solver.rs` finds short solutions, `method.rs` explains a solve step by step.
- `crates/acquisition` checks the [stickers of a real cube](docs/physical.md). It
  depends on cube and runs without Bevy.
- `crates/gameplay` owns [session transitions, timing, eligibility and history](docs/gameplay.md).
  It also owns command acceptance, request identity, the playback cursor,
  exact score comparison and bounded history. The macOS adapter detects
  sleep before processing input. Only verified completions can populate
  schema 4 rankings. Keep previous and legacy histories independent.
  The session phase alone selects automatic playback. The app schedules one
  motion and acknowledges its ID on start and settlement.
  Its `lessons.rs` holds the tutorial and Learn content. Use chapter, task
  and topic keys for identity, with chapter order reserved for display.
  `coaching.rs` interprets settled turns and plans recovery. `progress.rs`
  keeps tutorial chapters separate from practice stages. See [teaching](docs/gameplay.md#teaching-and-progress).
  It depends on cube and runs without Bevy. See [testing](docs/testing.md)
  for seeded command replay and the isolated visual reference suite.
- `crates/app` is the Bevy app. [FramePlugin](crates/app/src/frame.rs) orders
  the [shared frame stages](docs/architecture.md) from interruptions and input
  through commands, job collection, playback, demonstration, animation,
  completion and coaching to view and presentation. Keep new systems with
  their owning plugin. Run the same frame in headless integration tests.
  - Keys, panel buttons, scripted turns and committed drags enter `actions::perform`.
    Gameplay intent goes through `Session::dispatch`. Apply each returned event
    before reading another command. The UI and audio use live controls and receipts.
  - [Panel and HUD projections](docs/ui.md) separate navigation, notices, the
    active page, footer, timer and playback strip. Preserve scroll during
    updates to the same page. Keep the loaded font handle alive.
  - [Native services](docs/platform.md) belong in the app. Preserve the macOS
    window lifetime workaround in `window.rs` until shutdown tests support removal.
  - `my_cube.rs` runs the [My Cube](docs/ui.md#my-cube) tab, `my_cube/` has its pages.
    A real cube never changes the session in Play, scores or tutorial results.
  - `ui/about.rs` is the About dialog. Version and copyright are set in the
    workspace `Cargo.toml`; `build.rs` adds the commit and the tool versions.
  - `save.rs` owns the save and its writer. `save/codec.rs` validates and migrates JSON.
    `save/storage.rs` locks, recovers and commits files. See [Saving and recovery](docs/persistence.md).
- `art`: scripts for Blender and for the sounds, output in `crates/app/assets`.
- `pages`: the website with the user guide, plain HTML and CSS. A push to
  `master` publishes it (`.github/workflows/pages.yml`). When a button, a key or
  a rule in the app changes, `guide.html` and `help.html` have to change too.

## Conventions & Patterns

- +x is right, +y up, +z front. `Turn::quarters` follows the right-hand rule
  about the positive axis, so R is −1 about X.
- The view turns the cube, not the camera. In Play, looking past a corner
  renames the turns, so R is always the side the user sees on the right. While
  something is being explained, the view springs back instead.
- Purple is for surfaces because it is the one hue that is not on the cube.
  Yellow marks the one next thing to do, never decoration.
- Interface texts are plain British English, short, and name what the user sees.
- Keep ranking eligibility and assistance reasons in the gameplay session.
