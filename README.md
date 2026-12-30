# RubicCube

A 3D Rubik's Cube for Macs with Apple silicon: play against the clock, let the
computer solve it, or learn how to solve it yourself. Written in Rust with
Bevy; the models, the studio lighting and the icon are made with Blender.

**[Website](https://hendrikreh.github.io/RubicCube/)** ·
**[Guide with pictures](https://hendrikreh.github.io/RubicCube/guide.html)** ·
**[Help](https://hendrikreh.github.io/RubicCube/help.html)**

[![The computer explains a step while it solves the cube layer by layer](pages/assets/layers.webp)](https://hendrikreh.github.io/RubicCube/)

## Run it

```bash
git clone https://github.com/HendrikReh/RubicCube
cd RubicCube
scripts/bundle.sh
open dist/RubicCube.app
```

This needs Rust (`brew install rust`) and Apple's Command Line Tools. The first
build takes a few minutes. The app is signed for the Mac it was built on; to
hand it to others it would have to be signed with a Developer ID.

While working on the code, `cargo run` is quicker.

## What it does

**Play.** Set up a random cube (all positions are equally likely) or one of 12
patterns, and solve it. The clock starts with your first turn, optionally after
15 seconds of inspection. The Hint button explains the next step and lights up
the pieces it is about. Choose **Short solution** for a quick solve, usually
18 or 19 turns. The computer spends about 100 ms looking for a short sequence
and checks it before playback. It may take longer to find a solution and
doesn't guarantee the fewest moves. Choose **Layer by layer** for an explanation
of each step. You can pause and step back and forth.

**Learn.** Twelve topics to look things up: how the cube works, how moves are
written, the seven stages of the beginner's method with demonstrations on the
cube, and useful sequences. Each stage can be practised on its own.

**Tutorial.** Ten chapters from the first turn to a solved cube. The coach
watches your turns, notices mistakes and says how to take them back.
Chapters and practice stages remember your progress separately. You can
start anywhere and improve a result by doing the turns yourself.

**Scores.** Each starting position has its own top ten and a history of
up to 1,000 verified human solves. Averages of 5 and 12 drop one best
and one worst time. Computer rankings compare one method and speed at a
time. Mixed speeds and earlier scores appear separately. A hint, Undo or
interruption rules out a score, as does pausing or stepping through playback.

## Controls

| | |
|---|---|
| Drag a tile | Turn its layer |
| Drag the background | Look at the cube from another side |
| Scroll | Zoom |
| R L U D F B | Turn a side clockwise, with Shift the other way |
| M E S, x y z | Turn a middle layer, or the whole cube |
| N | New random cube |
| H | Hint |
| Space, ← → | Pause or go on, one step back or forward |
| Delete or ⌘ Z | Undo your latest turn, even during animation |
| Esc | Cancel setup, stop the computer or dismiss the coach |

About, at the bottom of the panel, shows the version, what the app is made with
and runs on, where it keeps your scores, and the licence. “Copy for a Bug
Report” puts the version, your macOS and your Mac's chip on the clipboard.
Version, copyright and licence note come from `Cargo.toml`.

Scores and settings are in
`~/Library/Application Support/RubicCube/save.json`. One copy of the app can
save at a time. See [Saving and recovery](docs/persistence.md) for backups,
schema 4 and how older scores and tutorial progress are imported.

## Under the hood

- `crates/cube` contains the [cube model and move count](docs/cube-model.md),
  notation, Herbert Kociemba's two-phase search and a layer-by-layer teacher.
  Both [solvers](docs/solver.md) work without graphics. Compare their
  [performance](docs/performance.md) with
  `cargo run --locked --release -p cube --example bench`.
- `crates/gameplay` owns [commands, sessions, timing, eligibility, Undo and playback](docs/gameplay.md).
  Its transition tests run without a window or Bevy.
- `crates/app` connects these rules to Bevy, the macOS window and local saves.
- `art` has the Blender and sound scripts and what they produce, and the script
  that takes the pictures for the website.
- `pages` is the website. GitHub publishes it after every push to `master`.

For Apple silicon in particular: everything is compiled for the M1 and later
(`.cargo/config.toml`), the solver runs six searches in parallel with a priority
that puts them on the performance cores, rendering uses Metal, and the app
draws only when something moves. When idle it uses a few percent of one core.

## Licence

The [RubicCube Noncommercial License](LICENSE) permits personal use,
modification and noncommercial sharing of the code, the models, the sounds and
the texts. Commercial use requires separate permission. The libraries the app is
built with keep their own licences.
