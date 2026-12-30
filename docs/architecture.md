# Bevy application architecture

The [workspace decision](decisions/0002-workspace.md) keeps the dependency
direction simple. The app owns the window, Bevy schedules, rendering, input,
sound, task execution and save writer. [Gameplay](gameplay.md) owns the rules
for accepting a command, advancing a session, coaching and scoring.
[Cube](cube-model.md) owns positions, turns and algorithms. Both libraries
run without a renderer or a window.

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
    C --> J["Jobs · poll current requests"]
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
