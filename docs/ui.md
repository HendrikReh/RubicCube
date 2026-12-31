# Panel and HUD

The app projects gameplay and save data into widgets. Changes travel back through
`Action` messages. The [gameplay rules](gameplay.md) decide which controls are
available and whether to accept a command. The UI never advances a clock or a
playback step.

```mermaid
flowchart LR
    Screen --> Tabs
    Screen --> About
    Save --> Notice
    Save --> Footer
    Screen --> Page
    Save --> Page
    Game --> Page
    Coach --> Page
    Playback --> Page
    Puzzle --> Page
    Workspace --> Page
    Workspace --> Labels
    Page --> Content
    Game --> Timer
    Coach --> Timer
    Game --> Labels
    Coach --> Labels
    Game --> Strip
    Coach --> Strip
    Playback --> Strip
```

## Invalidation

[Panel models](../crates/app/src/ui/panel/model.rs) describe one active page.
[The panel](../crates/app/src/ui/panel.rs) keeps its four parent nodes for the
life of the window and replaces children only within a changed section.

| Section | Rebuild trigger |
| --- | --- |
| Tabs | Selected tab |
| Notice | Save status or a visible unsaved warning |
| Footer | Sound enabled, and whether My Cube is open, which hides Solved cube |
| Play | Setup, activity, outcome, available commands, speed, inspection or the visible card |
| Tutorial | Current goal, busy state, lesson controls, visible badges, next chapter or earlier progress |
| My Cube | Any visible part of the current page: stickers, marks, cursor, focus, a typed line, the lists or a live solve in Play |
| Learn | Selected topic and just the piece, speed and practice information that its blocks use |
| Scores | Board selection, available patterns, visible rankings or rolling averages |

The score projection compares the selected board's displayed rows and averages.
It never copies the full rolling history. Imported histories load at startup and
stay read-only. Replacing them at runtime would require invalidating Scores.
The coach and computer share a heading and paragraph cache. A comparison uses
borrowed strings and updates the cache only when the wording changes.

The scroll position belongs to the content root. Changing tabs, topics, boards,
Play activity or tutorial goals reveals the new page at the top. Changes within
the same location preserve scroll. [About](../crates/app/src/ui/about.rs)
observes only visibility and the copy result. Opening the dialog or copying the
report leaves the page intact. [Buttons](../crates/app/src/ui/widgets.rs) still
activate on press so that a page replacement before release cannot swallow an
action.

## Timer and turns

[The HUD](../crates/app/src/ui/hud.rs) compares six timer digits, move count
and status separately. A tick updates only changed segment colours and, at the
ten-minute boundary, the leading digit's visibility. The title compares borrowed
text. The subtitle formats a scramble only when its turns change.

The strip borrows coaching or playback turns and compares the displayed chips
with its last row before allocating widgets. The controls have a separate key.
Pausing changes the Play label while retaining the chip entities. A reverse
step shows the inverse of the moving turn until gameplay confirms settlement.

## My Cube

[The workspace](../crates/app/src/my_cube.rs) holds the named cubes and every
unfinished one. Solved cubes stay on the disk until somebody opens them. Every
button, key and stroke becomes an `Intent` inside `Action::MyCube`. Only
`Workspace` changes a draft. The live puzzle and a draft never share an action:
`Action::belongs_to` drops puzzle commands while My Cube is open and sticker
edits while it is not, even when both arrive in one frame. A visit changes
nothing in Play. A solve keeps its clock, and only the last seconds of the
inspection are heard from it. The computer goes on without a sound, and its score
counts. A drag ends at the change of tabs, and
Play gets its zoom back.

| File | Owns |
| --- | --- |
| [page.rs](../crates/app/src/my_cube/page.rs) | What a page says and offers, as plain data. Tab follows the same list of controls that gets drawn. |
| [keys.rs](../crates/app/src/my_cube/keys.rs) | What a key means here. The same letters turn layers in Play. |
| [guide.rs](../crates/app/src/my_cube/guide.rs) | The order of the sides, which neighbour is above, how to hold the cube and where the camera looks |
| [colours.rs](../crates/app/src/my_cube/colours.rs) | Nine sticker colours, each with its own letter |
| [search.rs](../crates/app/src/my_cube/search.rs) | One background diagnosis, tied to a cube and its revision |
| [solve.rs](../crates/app/src/my_cube/solve.rs) | One solve: how much help, and what is on display while the cube waits |
| [lesson.rs](../crates/app/src/my_cube/lesson.rs) | The pages of a solve, and the introductions |
| [wording.rs](../crates/app/src/my_cube/wording.rs) | Turns and grips in words, in the learner's colours |
| [film.rs](../crates/app/src/my_cube/film.rs) | Turns in the picture, on a clock of their own |
| [planner.rs](../crates/app/src/my_cube/planner.rs) | One background plan or short solution, tied to a ticket |
| [shelf.rs](../crates/app/src/my_cube/shelf.rs) | The way to the disk and back |
| [ui/my_cube.rs](../crates/app/src/ui/my_cube.rs) | Widgets, strokes with the pointer, and scrolling to the focus |
| [ui/arrow.rs](../crates/app/src/ui/arrow.rs) | The arrow around a side that turns, seen straight on |

A cube moves from stickers to a problem or a comparison, and from there to a
solve. Only a draft that validates gets as far as the comparison, and only
“Yes, they match” confirms it.

During a solve `gameplay::physical` owns the position. “Done” carries the ticket
of the turns on display, so a late or second press confirms nothing. Every unit
is a page of its own and has to be there for a moment before it can be
confirmed, and so does the page of a window that comes back to the front. More or
less help, looking back, watching the rest, a short way and the introductions
change what is on display and never the position. Going back to the list, to
another cube or quitting pauses a solve, and whoever comes back compares the cube
first. Another tab does not pause it: nothing can be confirmed from there, the
same turn is still on display afterwards, and its page has to be read again. A
cube that looks different is corrected by typing the turns or by entering the
stickers again, and either one is compared before it counts.

A stage ends with a page that says how the cube should look now, also when it
comes round again after a correction. “Turn 2 of 4” counts turns of layers only.
Turning the whole cube is an instruction of its own without a number.

While somebody watches the rest or looks back, the text about the turn changes
without a new page. It is below the buttons there, so they stay under the pointer.

The picture plays the turns of the page from the agreed position. It neither
moves `Puzzle` nor sends `TurnFinished`, so no score or tutorial hears of it.
“Short way” says how many turns it has and that there may be a shorter one: the
search has a budget and proves nothing. A break does not end the short way, but
another cube does. If the budget runs out first, the page says that no short way
was found.

`Workspace::keep` turns every change into an order for the shelf, which has one
worker at a time. While that is busy only the newest revision of a cube waits.
Whatever fails is tried again with the next order, with “Try again” and once more
when the app quits. Dropping the shelf waits for the disk, so a turn confirmed
just before Cmd-Q is there the next time. If the folder is lost to another copy
while the app runs, every page says that changes are gone after quitting. Nothing can be entered before the
cubes from last time are open. The shelf is given its folder in `main`: the save
folder, and in script builds the one that `RUBIC_SAVE` names.

Buttons act on the press, and the next page can have a button where the last one
had another: “Yes, they match” is where “Check” was. `Reading` therefore holds
back every answer, `Intent::is_answer`, until its page has been there for 0.6
seconds. The time starts with the first frame after the page came up, and again
after the About dialog or another tab. A frame counts for a tenth of a second at
most, so a hitch is not reading. The app keeps drawing until the time is over.
The second press of a double click does nothing if the page is another one by
then, whatever has turned it, also on the way back to Play: `Reading::repeats`
compares place and time with the press before. Presses elsewhere and keys work at
once. Escape always leads back, but only a page that has been read counts as
looking again.
Return and the space bar travel as `Intent::Press` and are looked up when their
turn comes, after the keys before them have moved the focus or turned the page.

`scene::Preview` paints the 3D cube from the draft without touching `Puzzle`.
The view looks at the side being entered and returns to where it was in Play,
so no turn gets a new name.

A stroke reads the window's events in order and samples the path between two
positions. The text above the grid keeps the height of two lines. A warning
that appears during a stroke would otherwise move the grid away from the
pointer. The card about a solve in Play is there from the start of a page or not
at all, for the same reason. “Not saved yet” waits as well while stickers are
entered. On every other page it appears at once, since the last turn of a solve
has no page after it, and the page then has to be read again. Undo takes back one sticker at a time, also after a stroke. Marked
stickers have a ring and a question mark, and every colour has its letter, so
nothing depends on telling colours apart. In the editor a mark stays on a sticker
until it is painted, even in the same colour, erased or turned, or until the marked stickers are
possible together. If the whole cube was in question, as after a twisted corner,
that means the whole cube. Marks are worked out each time from the stickers at
the last check, so Undo brings them back. A warning while editing marks only the
stickers it is about. The small unfolded cube has a dot
instead, because letters do not fit.

## Ordering and fonts

The [UI plugin](../crates/app/src/ui/mod.rs) applies replacements in
`PostUpdate` before UI preparation, stacking and visibility propagation. Bevy
0.20 can run the last two independently of preparation. Missing either edge
can leave new children invisible or behind the panel for one frame. A separate
system measures HUD coverage after layout for the cube camera.

Keep a strong `InterfaceFont` handle for the entire application lifetime.
With family-name lookup alone, Bevy 0.20 can evict font data after two quiet
frames. Reloading assigns a different blob ID while earlier glyph atlases
remain resident. Loading Avenir Next once as a font asset prevents this growth.
Before removing the handle, repeatedly change text with idle gaps at both
display scales and verify steady memory and correct glyphs.

## Verification

Run `cargo test --locked -p rubiccube --features script ui::` in an isolated
target directory. The headless tests probe the new tab's first child at each
of the three Bevy stages, check the timing display and pause controls, and
measure section replacements using child entity IDs.

The replacement trace excludes initial population. It opens, copies and
closes About, changes sound, save status and inspection, opens Learn, selects
a topic and a piece, then changes a hidden speed setting and starts a hidden
hint. The table counts section replacements across those eleven updates.

| Version | Tabs | Notice | Content | Footer |
| --- | ---: | ---: | ---: | ---: |
| Milestone 7 (`ba16cfd`) | 11 | 11 | 11 | 11 |
| Milestone 8 | 1 | 1 | 4 | 1 |

A separate trace advances a running solve in twelve 10 ms increments and
checks every text entity and its change tick, all panel children and the
scroll offset while the digit colours change. Both versions preserved the text
and widgets across those ticks. A separate data-only score update used to leave
the selected board stale. Its new row now appears on the same update.

These counts describe the tested sequences. For rendered output, repeat the
[visual comparisons](testing.md).
