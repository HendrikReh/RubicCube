# My Cube · Teach a physical solve

**Programme** `RubicCube-9v9` · **Parent release** [RubicCube 1.0](programme.md) · **Design baseline** M9 `3484c69`

A learner brings an unfamiliar scramble to the Mac. They enter the stickers, compare the model with the real cube and work through a solution. After a mistake or a break, they can establish where they are and continue. Eventually they can recognize and solve a stage without prompts.

This is the accepted design for future implementation. The 120 decisions use **MC-Q1–MC-Q120** to keep the original Q1–Q85 stable. The [traceability index](my-cube-trace.md) maps each decision to its record and Beads issues. Beads owns live status, prerequisites and evidence.

## What the learner does

1. Open **My Cube** and choose a quick session, a saved profile or a session to resume. No account or camera is needed.
2. Hold the cube as illustrated. Pick the top and front centre colours. Enter each face looking straight at it, with the indicated neighbour above. Follow the regrip prompts without twisting layers. A known scramble can be entered instead when its starting hold is known.
3. Review all six faces. Correct highlighted stickers or a rotated grid. Compare the legal 3D result with the real cube and confirm. Legality alone cannot verify the transcription.
4. Choose **Teach me**. Find the highlighted piece, read why it matters, watch the turn, perform it and compare the result. Confirm once. Replaying a demonstration leaves the recorded cube untouched.
5. If the cube looks different, stop. Check the grip and recent moves, provide a distinguishing view or re-enter the position. On return from a break, compare with the saved checkpoint before continuing.
6. Review which objectives were independent, which needed help and what to practise. Physical solves have their own history and leave competitive scores and virtual tutorial achievements alone.

**First proof at MC06** requires one real, unknown hand-entered scramble, a regrip, a pause, a restart and a guided finish. **Release evidence at MC15** adds independent simulation, repeated physical solves, mistake recovery, accessibility, privacy and endurance.

## Target architecture

```mermaid
flowchart LR
    App["app · Bevy, macOS, files and jobs"] --> Acquisition["acquisition · editable observations"]
    Acquisition --> Cube["cube · validated position and solvers"]
    App --> Gameplay["gameplay · physical coaching"]
    Gameplay --> Cube
    App --> Cube
    App -. optional .-> Vision["vision · bounded pixels to estimates"]
```

Arrows show allowed Rust dependencies. The app maps estimates into the draft and passes a confirmed legal position and grip to gameplay. A demonstration has its own cursor. Only the matching physical confirmation can move the checkpoint. A corrected draft invalidates previous results. ADR 0013 extends [0002](decisions/0002-workspace.md) and 0014 adds the physical import boundary to [0006](decisions/0006-cube.md). The [existing save](persistence.md) stays independent.

## Milestones

Each row names an epic and a separate acceptance issue of type `milestone`. IDs below omit the common `RubicCube-9v9.` prefix. The lane applies to the acceptance issue. Optional children of core epics have separate verdicts. The [issue graph](my-cube-trace.md#issue-dependencies) gives direct prerequisites and acceptance checks.

| Epic | Outcome | Gate | Lane | Acceptance evidence |
|---|---|---|---|---|
| [MC01](my-cube-trace.md#mc01) · `1` | Validated sticker construction | `1.4` | core | Import legal positions in all 24 orientations and reject known impossible ones before rendering or solving. Publish the tested coordinate convention. |
| [MC02](my-cube-trace.md#mc02) · `2` | Physical cube acquisition | `2.4` | core | All entry sources can share one reversible draft. A validated and explicitly confirmed position preserves the physical frame and colours. |
| [MC03](my-cube-trace.md#mc03) · `3` | Physical coaching state machine | `3.4` | core | Every transition has an acceptance and rejection test. Only a matched confirmation commits a physical turn. Virtual progress and rankings remain isolated. |
| [MC04](my-cube-trace.md#mc04) · `4` | Physical sessions and recovery | `4.4` | core | Crash and resume restore a complete checkpoint or its known-good predecessor. A damaged session leaves other cubes and existing saves usable. |
| [MC05](my-cube-trace.md#mc05) · `5` | My Cube workspace and editor | `5.4` | core | Complete and correct an arbitrary manual entry at 1× and 2×, including keyboard only and minimum size. Existing destinations still work. |
| [MC06](my-cube-trace.md#mc06) · `6` | First guided physical solve | `6.4` | core | Demonstrate an unknown hand-entered cube through a complete guided solve including a regrip, a pause and a restart. No virtual ranking changes. |
| [MC07](my-cube-trace.md#mc07) · `7` | Mistake diagnosis and recovery | `7.4` | core | Recovery either restores agreement by explicit confirmation or requests more observations. No unconfirmed state can advance a plan. |
| [MC08](my-cube-trace.md#mc08) · `8` | Adaptive learning and progress | `8.4` | core | An independently verified alternative can satisfy a goal. Help, recovery and uncertainty are distinguished in the physical history. |
| [MC09](my-cube-trace.md#mc09) · `9` | Native camera access | `9.4` | camera | A camera-enabled bundle acquires only on request, releases devices on exit or inactivity, and survives denial, removal and switching. |
| [MC10](my-cube-trace.md#mc10) · `10` | Portable vision and calibration | `10.5` | vision | A labelled held-out corpus quantifies classification and rejection by environment. No camera, session mutation or filesystem is required for analysis. |
| [MC11](my-cube-trace.md#mc11) · `11` | Assisted acquisition | `11.4` | camera | Each offered source completes a confirmed legal import with manual correction and passes its own acceptance report. Denied capture leaves manual entry intact. |
| [MC12](my-cube-trace.md#mc12) · `12` | Camera-assisted verification | `12.3` | verification | Partial views preserve ambiguity. Mismatches pause teaching. Full verification and subsequent manual fallback preserve the right physical checkpoint. |
| [MC13](my-cube-trace.md#mc13) · `13` | Accessible and hands-free teaching | `13.3` | core | All required interactions work without a mouse, sound, microphone or colour-only cues. Spoken guidance and voice control have separate acceptance. |
| [MC14](my-cube-trace.md#mc14) · `14` | Local resource and latency evidence | `14.3` | core | Repeatable release reports attribute delays, memory and energy. Retained changes have paired evidence. Baseline and regressions are linked and explained. |
| [MC15](my-cube-trace.md#mc15) · `15` | Physical acceptance and endurance | `15.5` | core | Automated suites, physical sessions, visual checks and endurance have reproducible results. Missing hardware or real user evidence stays outstanding. |
| [MC16](my-cube-trace.md#mc16) · `16` | Documentation and release integration | `16.4` | core | A single revision has accurate help, safe upgrades, a tested capability manifest and a manual-only acceptance path into E14. No release or remote action is authorized. |

## Dependency graph

Arrows run from prerequisite to consumer. Diagrams summarize handoffs. A milestone number gives a stable reference, independent of start order.

### Manual path and existing gates

```mermaid
flowchart TD
    Start["E03.6 + E09 + preparation"] --> A["MC01 · Sticker import"]
    A --> B["MC02 · Drafts"]
    A --> C["MC03 · Coaching state"]
    B --> D["MC04 · Checkpoints"]
    C --> D
    B --> E["MC05 · Editor"]
    D --> F["MC06 · First physical solve"]
    E --> F
    F --> G["MC07 · Recovery"]
    F --> H["MC08 · Skills"]
    F --> I["MC13 · Accessible controls"]
    G --> J["MC14 · Manual profiling"]
    H --> J
    I --> J
    J --> K["MC15 · Physical acceptance"]
    G --> Sim["MC15.1 · Simulator"]
    Sim --> K
    K --> L["MC16.1 · Guides"]
    K --> M["MC16.2 · Manifest"]
    L --> Audit["E12.6 · Docs audit"]
    M --> Pkg["E13.4 · Bundle rehearsal"]
    D --> Upgrade["E14.2 · Upgrades"]
    Audit --> N["MC16.3–4 · Handoff"]
    Pkg --> N
    Upgrade --> N
    N --> Suite["E14.1 · Integrated acceptance"]
    Suite --> Review["E14.3 · Review selected build"]
    Review --> Decision["E14.4 · 1.0 decision"]
```

### Optional capabilities

```mermaid
flowchart TD
    B["MC02"] --> Capture["MC09 · Native camera"]
    B --> Vision["MC10 · Portable vision"]
    Vision --> Common["MC11.1 · Draft adapter"]
    Edit["MC05"] --> Common
    Common --> Photos["MC11.3 · File import"]
    Common --> Live["MC11.2 + gate · Live scan"]
    Capture --> Live
    Live --> Cost["MC14.4 · Capture profile"]
    Manual["MC14.1"] --> Cost
    Live --> Verify["MC12 · Verification"]
    Recovery["MC07"] --> Verify
    Cost --> CameraOK["MC15.6 · Camera verdict"]
    Photos --> PhotoOK["MC15.7 · Photo verdict"]
    First["MC06"] --> CameraOK
    First --> PhotoOK
    CameraOK --> VerifyOK["MC15.8 · Verification verdict"]
    Verify --> VerifyOK
    Access["MC13 core"] --> Talk["MC13.4 · Spoken cues"]
    Access --> Future["MC13.5 · Future voice input study"]
```

The optional verdicts are reviewed against the [feature manifest](decisions/0028-physical-release.md) at E14.3. Never make an entire optional epic a prerequisite for the manual build. A selected feature with missing evidence holds that candidate. MC11’s milestone certifies live capture. Photo-only acceptance uses MC11.3 and MC15.7 and works without MC09.

## Integration and delivery

- Start with `RubicCube-9v9.1.1` on the M9 lineage. After MC01, acquisition and gameplay can advance independently. MC04 joins them. MC05 can proceed alongside storage. Establish the manual solve before expanding recovery and learning.
- E10 diagnostics and privacy review, E11 harness and dependency policy, E12 developer guides and E13 packaging contribute prerequisites at task level. Keep foundational reviews independent of the later implementation checks.
- Four links return to the existing programme. MC04 gates E14.2, MC16.1 gates E12.6, MC16.2 gates E13.4 and MC16.4 gates E14.1. The audit and rehearsal feed MC16.3 before the handoff. This split avoids a circular dependency.
- Keep the existing [delivery rules](programme.md#delivery-rules). Use isolated worktrees, disposable save data and local recipes. Record failed cases before fixes, deterministic visual references before UI changes and paired M4 Pro measurements before accepting optimizations. Limit concurrent implementation worktrees to three on the external drive. Run performance trials serially.
- Attach the exact revision, build flags, tests, reviewed criteria, visual or physical evidence, limitations and next dependencies to each milestone. Keep missing real-world evidence visible. Preparation grants no release or remote permissions.

```sh
bd show RubicCube-9v9
bd ready --label my-cube --exclude-type epic --limit 0
bd show RubicCube-9v9.1.1
bd list --label rubiccube-v1 --all --limit 0 --format dot
bd graph check
bd dep cycles
```

## Decision records

| Record | Decisions |
|---|---|
| [0013 · My Cube and its ownership boundaries](decisions/0013-physical-scope.md) | MC-Q1, MC-Q2, MC-Q3, MC-Q4, MC-Q9, MC-Q10, MC-Q11, MC-Q12, MC-Q13, MC-Q30, MC-Q40, MC-Q70, MC-Q81, MC-Q82, MC-Q83, MC-Q84, MC-Q85, MC-Q100, MC-Q116 |
| [0014 · A checked route from 54 stickers to a legal cube](decisions/0014-facelet-import.md) | MC-Q5, MC-Q26, MC-Q29, MC-Q76, MC-Q98 |
| [0015 · Editable evidence before a confirmed position](decisions/0015-acquisition.md) | MC-Q16, MC-Q17, MC-Q18, MC-Q19, MC-Q25, MC-Q99, MC-Q101 |
| [0016 · One physical grip for notation, capture and instruction](decisions/0016-physical-orientation.md) | MC-Q14, MC-Q15, MC-Q43, MC-Q44, MC-Q61 |
| [0017 · Confirmation owns physical progress](decisions/0017-physical-session.md) | MC-Q7, MC-Q34, MC-Q35, MC-Q41, MC-Q42, MC-Q45, MC-Q71, MC-Q102 |
| [0018 · Teach transferable skills from the current position](decisions/0018-physical-learning.md) | MC-Q6, MC-Q31, MC-Q32, MC-Q39, MC-Q51, MC-Q52, MC-Q53, MC-Q54, MC-Q55, MC-Q56, MC-Q57, MC-Q58, MC-Q80, MC-Q86, MC-Q87, MC-Q88, MC-Q89, MC-Q90, MC-Q91 |
| [0019 · Diagnose disagreement without guessing a move](decisions/0019-physical-recovery.md) | MC-Q8, MC-Q27, MC-Q28, MC-Q46, MC-Q47, MC-Q48, MC-Q49, MC-Q50 |
| [0020 · Private sessions, durable checkpoints and exchange](decisions/0020-physical-storage.md) | MC-Q37, MC-Q38, MC-Q72, MC-Q73, MC-Q74, MC-Q103, MC-Q104, MC-Q105 |
| [0021 · An optional macOS capture adapter](decisions/0021-native-camera.md) | MC-Q20, MC-Q69, MC-Q92, MC-Q93, MC-Q94 |
| [0022 · Guided grid capture and local calibration](decisions/0022-vision.md) | MC-Q21, MC-Q22, MC-Q23, MC-Q64, MC-Q65, MC-Q66, MC-Q95, MC-Q96, MC-Q97 |
| [0023 · Confidence, legal suggestions and human verification](decisions/0023-recognition.md) | MC-Q24, MC-Q67 |
| [0024 · Privacy, untrusted inputs and local diagnostics](decisions/0024-capture-privacy.md) | MC-Q75, MC-Q106, MC-Q107 |
| [0025 · Coaching controls at arm’s length](decisions/0025-physical-access.md) | MC-Q33, MC-Q36, MC-Q59, MC-Q60, MC-Q62, MC-Q63 |
| [0026 · Resource budgets on the priority M4 Pro](decisions/0026-physical-performance.md) | MC-Q68, MC-Q108, MC-Q109, MC-Q110 |
| [0027 · Independent evidence for learning and recognition](decisions/0027-physical-tests.md) | MC-Q77, MC-Q78, MC-Q79, MC-Q111, MC-Q112, MC-Q113, MC-Q114, MC-Q115 |
| [0028 · One candidate with independently qualified capabilities](decisions/0028-physical-release.md) | MC-Q117, MC-Q118, MC-Q119, MC-Q120 |
