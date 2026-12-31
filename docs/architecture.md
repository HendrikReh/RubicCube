# Bevy application architecture

The [workspace decision](decisions/0002-workspace.md) keeps the dependency
direction simple. The app owns the window, Bevy schedules, rendering, input,
sound, task execution and save writer. [Gameplay](gameplay.md) owns the rules
for accepting a command, advancing a session, coaching and scoring.
[Cube](cube-model.md) owns positions, turns and algorithms. The
[physical cube libraries](physical.md) keep editable sticker observations
in acquisition and confirmed teaching in gameplay. The app edits them in
[My Cube](ui.md#my-cube), apart from the live puzzle, guides the learner through
the solve there, and [stores each session](persistence.md) beside the save. Each
library depends on cube alone at runtime. A test-only dependency exercises the handoff.
These libraries run without a renderer or a window.

## A frame

[main.rs](../crates/app/src/main.rs) selects the save destination before loading,
then inserts the resulting save before installing [FramePlugin](../crates/app/src/frame.rs).
The animation adapter reads its initial speed at installation. The same
plugin configures Update in the interactive app and in headless replays.

```mermaid
flowchart TD
    I["Interrupt · cancel lost drags"] --> P["Pointer · orbit, zoom, drag or release"]
    P --> K["Keyboard · ordered actions"]
    K --> C["Commands · apply each accepted effect"]
    C --> T["Feedback · emit taps for receipts"]
    T --> J["Jobs · poll current requests"]
    J --> L["Playback · schedule an instruction"]
    L --> D["Demonstration · queue a coach turn if idle"]
    D --> A["Animation · spend the frame budget"]
    A --> F["Completion · acknowledge starts then finishes"]
    F --> H["Coaching · observe then plan"]
    H --> V["View · home, ease and rename"]
    V --> R["Presentation · highlight and select update rate"]
    R --> S["PostUpdate · scene, sound and UI"]
```

| Owner | Contract |
|---|---|
| CommandPlugin | Owns the screen, actions and acceptance receipts. Apply effects before translating the next action so a new lock takes effect in the same frame. |
| SessionPlugin | Owns the session adapter, worker handles and playback plan. Poll after commands so Stop can invalidate a result that is already waiting. Start acknowledgements precede settlement even on a long frame. |
| AnimationPlugin | Owns the puzzle, interpolation speed and motion messages. Spend leftover frame time on the next queued turn. Detached motions can settle visually without publishing a finish to a new session. |
| CoachPlugin | Can propose a demonstration before motion. Observes the ordered finishes after the session and plans the next step only at rest. |
| MyCubePlugin | Owns the workspace of physical cubes, the background diagnosis and the preview for the scene. It never reads or writes the puzzle. Edits arrive through CommandPlugin like any other action. |
| ViewPlugin | Chooses the teaching home before easing. Rename a free, idle cube and playback in the same coordinate system before choosing highlights. |

Order systems within a stage only when they depend on each other. Put new
cross-plugin ordering in the named sets. The [test harness](../crates/app/src/game/tests.rs)
makes conflicting, unordered access in its Update schedule an error, even
though it runs on one thread for the controlled worker executor. It supplies
the real and animation clocks, input messages, a clipboard, a camera and
About facts. The [frame tests](../crates/app/src/game/tests/frame.rs) add
projected pointer input or audio output when needed.

## Input, animation and sound

[InputPlugin and PointerPlugin](../crates/app/src/input.rs) translate logical
letters and cursor positions. Ignore keyboard repeats. Replay Shift and
Command edges in event order, then reconcile with Bevy's pressed keys for
the next frame so a focus loss clears modifiers. Keep a press undecided
until it travels seven logical pixels and the puzzle is idle. Project the
sticker tangent into the viewport. While held, a layer follows the pointer
without changing the settled cube. Release sends one action carrying speed
and the threshold time. An interruption clears the hand first.
A release followed by another press in one update finishes the old hand
before assigning the next one. Orbit and
wheel movement affect the view directly. Outside the cube viewport the
wheel remains available for scrolling the panel.

[Commands](../crates/app/src/actions.rs) turn a valid release into a move.
When a replacement in the same batch cancels the gesture, the original start
stays unpublished. [Animation](../crates/app/src/puzzle.rs) interpolates a
held or settling layer and publishes each motion ID once on start and once
on attached settlement. Keyboard backlog shortens the next turn. Replays
use the virtual clock for interpolation and the real clock for timestamps.

[FeedbackPlugin](../crates/app/src/sound.rs) translates accepted receipts
to taps after command dispatch. Turn, Undo, Forward and Back use motion sounds
instead. UI-only actions produce their own tap. Session and coaching effects
can also request a cue. SoundPlugin owns the embedded samples and consumes
both streams in PostUpdate. One turn start selects one sample, even when
several turns finish together. Muting drains both streams so enabling sound
cannot replay old signals. Scripted runs use silent global volume.

## Rendering and lifetime

[LifecyclePlugin](../crates/app/src/window.rs) owns window lifetime, the macOS
sleep sampler and idle power. Use a single 1280 × 820 logical window with a
960 × 640 minimum and automatic vsync. Keep rendering through startup, user
gestures, camera or layer motion, working jobs, playback and live clocks.
After four seconds of startup and 400 ms of quiet, both focus states use
reactive updates with a one-second fallback redraw. Window and user events
wake the app immediately. The script driver forces continuous
updates except during its explicit sleep command.

[ScenePlugin](../crates/app/src/scene.rs) reserves the panel width in physical
pixels before hit testing, clamping each viewport dimension to at least one.
Synchronise the cached camera scale with these dimensions. Otherwise Bevy's
PostUpdate camera system rescales the already fitted viewport when moving
between displays.
The fixed camera sees the cube against a studio with a soft directional
shadow and a precomputed cubemap. Filter the cubemap on a separate entity.
The render world counts ready passes only with the filter present. The main
world copies the light handles to the camera and retires the filter after
six passes, keeping the camera light.

The [panel and HUD](ui.md) keep separate projections for each visible section.
[UiPlugin](../crates/app/src/ui/mod.rs) composites a full-window transparent
camera over the scene with premultiplied alpha. Project the panel, About
and HUD before UI preparation, stacking **and** visibility propagation.
Preparation alone does not order the other two. Paint buttons after projection.
PlaceScene publishes transforms before propagation. HUD coverage is measured
after layout and placement and affects the next view update.

Retain the loaded font and a clone of the macOS window handle for the
process lifetime. The [platform inventory](platform.md) explains the glyph
cache and main-thread shutdown hazards and the evidence required before
removing either workaround. Repeat [visual comparisons](testing.md#deterministic-visual-references)
at both scales after any change to these constraints.
