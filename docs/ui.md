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
| Footer | Sound enabled |
| Play | Setup, activity, outcome, available commands, speed, inspection or the visible card |
| Tutorial | Current goal, busy state, lesson controls, visible badges, next chapter or earlier progress |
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
