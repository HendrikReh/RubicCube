# RubicCube

A 3D Rubik's Cube for Macs with Apple silicon: play against the clock, let the
computer solve it, learn how to solve it yourself, or get help with the real
cube in your hands. Written in Rust with Bevy; the models, the studio lighting
and the icon are made with Blender.

**[Download](https://github.com/HendrikReh/RubicCube/releases/latest)** ·
**[Website](https://hendrikreh.github.io/RubicCube/)** ·
**[Guide with pictures](https://hendrikreh.github.io/RubicCube/guide.html)** ·
**[Help](https://hendrikreh.github.io/RubicCube/help.html)**

[![The computer explains a step while it solves the cube layer by layer](pages/assets/layers.webp)](https://hendrikreh.github.io/RubicCube/)

## Install it

Download the ZIP from the [latest release](https://github.com/HendrikReh/RubicCube/releases/latest),
open it and drag RubicCube to Applications. The app is signed with a Developer
ID and notarised by Apple. It is built for Apple silicon and macOS 13 or later,
and has been tested on macOS 27 with an M4 Pro.

## Build it yourself

```bash
git clone https://github.com/HendrikReh/RubicCube
cd RubicCube
scripts/bundle.sh
open dist/RubicCube.app
```

This needs Rust (`brew install rust`) and Apple's Command Line Tools. The first
build takes a few minutes. The result is signed for your own Mac only.

While working on the code, `cargo run` is quicker. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the checks.

## What it does

**Play.** Set up a random cube (all positions are equally likely) or one of 12
patterns, and solve it. The clock starts with your first turn, optionally after
15 seconds of inspection. The Hint button explains the next step and lights up
the pieces it is about. Choose **Short solution** for a quick solve, usually
18 or 19 turns. The computer spends about 100 ms looking for a short sequence
and checks it before playback. It may take longer to find a solution and
doesn't guarantee the fewest moves. Choose **Layer by layer** for an explanation
of each step. You can pause and step back and forth.

**My Cube (preview).** Copy the stickers of a real cube with the mouse or the
keyboard. The app checks that they fit together and then teaches you to solve
that very cube: it shows a turn, you make it with your hands and press Done.
Choose between one explained turn, a whole step or just a hint. If your cube
ends up looking different, type the turns you made and it finds a new way.
Your cubes are kept, so you can go on tomorrow. This part is new. The first
real cube has been solved with it.

[![My Cube shows the next turn and says what it is for](pages/assets/my-cube-turn.webp)](https://hendrikreh.github.io/RubicCube/guide.html#my-cube)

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
| ⌘ 1 to ⌘ 5 | Play, Learn, Tutorial, Scores, My Cube |

In My Cube, letters enter colours and Space means Done. The guide has
[all keys](https://hendrikreh.github.io/RubicCube/guide.html#keys).

About, at the bottom of the panel, shows the version, what the app is made with
and runs on, where it keeps your scores, and the licence. “Copy for a Bug
Report” puts the version, your macOS and your Mac's chip on the clipboard.
Version, copyright and licence note come from `Cargo.toml`.

Scores and settings are in
`~/Library/Application Support/RubicCube/save.json`, and the cubes you entered
are in the folder `physical` beside it. One copy of the app can
save at a time. See [Saving and recovery](docs/persistence.md) for backups,
schema 4 and how older scores and tutorial progress are imported.

## Under the hood

- `crates/cube` contains the [cube model and move count](docs/cube-model.md),
  notation, Herbert Kociemba's two-phase search and a layer-by-layer teacher.
  Both [solvers](docs/solver.md) work without graphics. Compare their
  [performance](docs/performance.md) with
  `cargo run --locked --release -p cube --example bench`.
- `crates/acquisition` checks the stickers of a real cube and says what is wrong
  with them. See [physical cubes](docs/physical.md).
- `crates/gameplay` owns [commands, sessions, timing, eligibility, Undo and playback](docs/gameplay.md).
  Its transition tests run without a window or Bevy.
- `crates/app` connects these rules to Bevy, the macOS window and local saves.
- `art` has the Blender and sound scripts and what they produce, and the script
  that takes the pictures for the website.
- `pages` is the website. GitHub publishes it after every push to `master`.

The app targets the M1 and later (`.cargo/config.toml`) and renders with Metal.
It requests interactive priority for six parallel searches. macOS chooses
the cores. The app reduces its frame rate when idle.

## Licence

The [RubicCube Noncommercial License 1.1](LICENSE) lets you use, change and
share the code, the models, the sounds and the texts for noncommercial purposes,
including free lessons. Selling it, paid lessons and material for sale need
separate permission. The source is open to read, but this is not an open source
licence in the usual sense. Copies received under version 1.0 keep their terms.

The libraries in the app keep their own licences, listed in
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt). Rubik's Cube is a trademark
of its owner. This is a private project and has no connection to the makers of
the cube.
