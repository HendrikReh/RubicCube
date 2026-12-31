# My Cube · Decision and dependency index

The [programme](my-cube.md) describes the learner journey and milestone graph. This design-time index records the approved scope and direct prerequisites. Use Beads for live work, exact verification commands and evidence.

Read `1.1` as `RubicCube-9v9.1.1` and `E3.6` as `RubicCube-7vl.3.6`. Use the full ID with `bd show`. The acceptance issue is marked **Gate**. Additional capability verdicts can be independent of that gate.

## Decision coverage

| Decision | ADR | Delivery and acceptance issues |
|---|---|---|
| MC-Q1 | [0013](decisions/0013-physical-scope.md) | [`1.1`](#mc01), [`2.1`](#mc02), [`6.3`](#mc06) |
| MC-Q2 | [0013](decisions/0013-physical-scope.md) | [`5.2`](#mc05) |
| MC-Q3 | [0013](decisions/0013-physical-scope.md) | [`9.2`](#mc09), [`11.2`](#mc11) |
| MC-Q4 | [0013](decisions/0013-physical-scope.md) | [`9.2`](#mc09), [`11.2`](#mc11) |
| MC-Q5 | [0014](decisions/0014-facelet-import.md) | [`1.2`](#mc01) |
| MC-Q6 | [0018](decisions/0018-physical-learning.md) | [`6.1`](#mc06), [`6.3`](#mc06) |
| MC-Q7 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`6.1`](#mc06), [`6.3`](#mc06) |
| MC-Q8 | [0019](decisions/0019-physical-recovery.md) | [`7.1`](#mc07), [`7.3`](#mc07), [`12.2`](#mc12) |
| MC-Q9 | [0013](decisions/0013-physical-scope.md) | [`9.1`](#mc09), [`14.1`](#mc14), [`15.4`](#mc15) |
| MC-Q10 | [0013](decisions/0013-physical-scope.md) | [`5.1`](#mc05) |
| MC-Q11 | [0013](decisions/0013-physical-scope.md) | [`16.3`](#mc16) |
| MC-Q12 | [0013](decisions/0013-physical-scope.md) | [`2.2`](#mc02), [`5.2`](#mc05) |
| MC-Q13 | [0013](decisions/0013-physical-scope.md) | [`2.2`](#mc02), [`5.1`](#mc05), [`11.3`](#mc11) |
| MC-Q14 | [0016](decisions/0016-physical-orientation.md) | [`1.1`](#mc01), [`2.2`](#mc02), [`5.2`](#mc05) |
| MC-Q15 | [0016](decisions/0016-physical-orientation.md) | [`2.2`](#mc02), [`5.2`](#mc05), [`11.2`](#mc11) |
| MC-Q16 | [0015](decisions/0015-acquisition.md) | [`2.1`](#mc02) |
| MC-Q17 | [0015](decisions/0015-acquisition.md) | [`5.2`](#mc05) |
| MC-Q18 | [0015](decisions/0015-acquisition.md) | [`2.1`](#mc02), [`5.2`](#mc05) |
| MC-Q19 | [0015](decisions/0015-acquisition.md) | [`2.3`](#mc02), [`5.2`](#mc05) |
| MC-Q20 | [0021](decisions/0021-native-camera.md) | [`9.1`](#mc09), [`9.2`](#mc09), [`10.1`](#mc10) |
| MC-Q21 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`11.2`](#mc11) |
| MC-Q22 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`10.3`](#mc10) |
| MC-Q23 | [0022](decisions/0022-vision.md) | [`10.1`](#mc10), [`10.3`](#mc10) |
| MC-Q24 | [0023](decisions/0023-recognition.md) | [`10.3`](#mc10), [`11.1`](#mc11), [`11.2`](#mc11) |
| MC-Q25 | [0015](decisions/0015-acquisition.md) | [`2.1`](#mc02), [`2.2`](#mc02), [`11.1`](#mc11), [`11.2`](#mc11), [`11.3`](#mc11) |
| MC-Q26 | [0014](decisions/0014-facelet-import.md) | [`1.1`](#mc01), [`1.2`](#mc01), [`2.3`](#mc02), [`5.3`](#mc05) |
| MC-Q27 | [0019](decisions/0019-physical-recovery.md) | [`1.2`](#mc01), [`2.3`](#mc02), [`5.3`](#mc05), [`11.1`](#mc11) |
| MC-Q28 | [0019](decisions/0019-physical-recovery.md) | [`2.3`](#mc02), [`5.3`](#mc05), [`11.1`](#mc11) |
| MC-Q29 | [0014](decisions/0014-facelet-import.md) | [`1.2`](#mc01), [`2.3`](#mc02), [`5.3`](#mc05) |
| MC-Q30 | [0013](decisions/0013-physical-scope.md) | [`6.1`](#mc06) |
| MC-Q31 | [0018](decisions/0018-physical-learning.md) | [`3.3`](#mc03), [`6.1`](#mc06) |
| MC-Q32 | [0018](decisions/0018-physical-learning.md) | [`6.1`](#mc06), [`6.2`](#mc06) |
| MC-Q33 | [0025](decisions/0025-physical-access.md) | [`6.1`](#mc06), [`6.2`](#mc06), [`13.1`](#mc13) |
| MC-Q34 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`3.2`](#mc03), [`5.3`](#mc05), [`6.1`](#mc06), [`12.2`](#mc12) |
| MC-Q35 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`12.1`](#mc12), [`12.2`](#mc12), [`15.8`](#mc15) |
| MC-Q36 | [0025](decisions/0025-physical-access.md) | [`13.2`](#mc13), [`13.4`](#mc13), [`13.5`](#mc13) |
| MC-Q37 | [0020](decisions/0020-physical-storage.md) | [`4.1`](#mc04), [`4.2`](#mc04), [`6.3`](#mc06), [`15.2`](#mc15) |
| MC-Q38 | [0020](decisions/0020-physical-storage.md) | [`4.2`](#mc04), [`6.3`](#mc06), [`7.3`](#mc07), [`15.2`](#mc15) |
| MC-Q39 | [0018](decisions/0018-physical-learning.md) | [`8.3`](#mc08), [`15.4`](#mc15) |
| MC-Q40 | [0013](decisions/0013-physical-scope.md) | [`2.1`](#mc02), [`9.1`](#mc09), [`10.1`](#mc10) |
| MC-Q41 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`5.3`](#mc05), [`12.2`](#mc12) |
| MC-Q42 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`3.2`](#mc03), [`12.1`](#mc12), [`12.2`](#mc12), [`15.8`](#mc15) |
| MC-Q43 | [0016](decisions/0016-physical-orientation.md) | [`2.2`](#mc02), [`3.3`](#mc03) |
| MC-Q44 | [0016](decisions/0016-physical-orientation.md) | [`3.3`](#mc03), [`6.1`](#mc06) |
| MC-Q45 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`3.2`](#mc03), [`7.1`](#mc07) |
| MC-Q46 | [0019](decisions/0019-physical-recovery.md) | [`7.1`](#mc07) |
| MC-Q47 | [0019](decisions/0019-physical-recovery.md) | [`7.2`](#mc07), [`12.1`](#mc12) |
| MC-Q48 | [0019](decisions/0019-physical-recovery.md) | [`7.2`](#mc07), [`12.1`](#mc12), [`15.8`](#mc15) |
| MC-Q49 | [0019](decisions/0019-physical-recovery.md) | [`2.3`](#mc02), [`7.2`](#mc07), [`12.1`](#mc12), [`12.2`](#mc12), [`15.8`](#mc15) |
| MC-Q50 | [0019](decisions/0019-physical-recovery.md) | [`7.1`](#mc07), [`7.3`](#mc07), [`12.2`](#mc12) |
| MC-Q51 | [0018](decisions/0018-physical-learning.md) | [`3.3`](#mc03), [`6.2`](#mc06), [`7.3`](#mc07), [`12.2`](#mc12) |
| MC-Q52 | [0018](decisions/0018-physical-learning.md) | [`3.3`](#mc03), [`8.1`](#mc08) |
| MC-Q53 | [0018](decisions/0018-physical-learning.md) | [`8.1`](#mc08) |
| MC-Q54 | [0018](decisions/0018-physical-learning.md) | [`8.1`](#mc08) |
| MC-Q55 | [0018](decisions/0018-physical-learning.md) | [`8.2`](#mc08) |
| MC-Q56 | [0018](decisions/0018-physical-learning.md) | [`8.2`](#mc08) |
| MC-Q57 | [0018](decisions/0018-physical-learning.md) | [`8.2`](#mc08), [`8.3`](#mc08) |
| MC-Q58 | [0018](decisions/0018-physical-learning.md) | [`6.2`](#mc06), [`8.2`](#mc08) |
| MC-Q59 | [0025](decisions/0025-physical-access.md) | [`6.1`](#mc06), [`13.1`](#mc13) |
| MC-Q60 | [0025](decisions/0025-physical-access.md) | [`6.1`](#mc06), [`6.2`](#mc06), [`13.1`](#mc13) |
| MC-Q61 | [0016](decisions/0016-physical-orientation.md) | [`13.1`](#mc13) |
| MC-Q62 | [0025](decisions/0025-physical-access.md) | [`5.2`](#mc05), [`13.1`](#mc13), [`13.2`](#mc13), [`13.4`](#mc13), [`15.4`](#mc15) |
| MC-Q63 | [0025](decisions/0025-physical-access.md) | [`5.1`](#mc05), [`13.2`](#mc13), [`13.5`](#mc13) |
| MC-Q64 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`11.2`](#mc11) |
| MC-Q65 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`11.2`](#mc11) |
| MC-Q66 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`10.3`](#mc10), [`11.2`](#mc11) |
| MC-Q67 | [0023](decisions/0023-recognition.md) | [`2.3`](#mc02), [`10.3`](#mc10), [`11.1`](#mc11) |
| MC-Q68 | [0026](decisions/0026-physical-performance.md) | [`9.3`](#mc09), [`14.1`](#mc14), [`14.4`](#mc14) |
| MC-Q69 | [0021](decisions/0021-native-camera.md) | [`9.3`](#mc09), [`14.4`](#mc14) |
| MC-Q70 | [0013](decisions/0013-physical-scope.md) | [`2.1`](#mc02), [`10.1`](#mc10) |
| MC-Q71 | [0017](decisions/0017-physical-session.md) | [`3.1`](#mc03), [`3.2`](#mc03) |
| MC-Q72 | [0020](decisions/0020-physical-storage.md) | [`4.1`](#mc04), [`4.2`](#mc04) |
| MC-Q73 | [0020](decisions/0020-physical-storage.md) | [`4.1`](#mc04), [`4.3`](#mc04) |
| MC-Q74 | [0020](decisions/0020-physical-storage.md) | [`4.1`](#mc04), [`4.2`](#mc04), [`15.2`](#mc15) |
| MC-Q75 | [0024](decisions/0024-capture-privacy.md) | [`4.3`](#mc04), [`9.1`](#mc09), [`9.2`](#mc09), [`9.3`](#mc09), [`13.4`](#mc13), [`13.5`](#mc13), [`14.1`](#mc14), [`14.4`](#mc14), [`15.4`](#mc15) |
| MC-Q76 | [0014](decisions/0014-facelet-import.md) | [`1.1`](#mc01), [`1.3`](#mc01), [`15.1`](#mc15) |
| MC-Q77 | [0027](decisions/0027-physical-tests.md) | [`10.4`](#mc10), [`15.6`](#mc15), [`15.7`](#mc15) |
| MC-Q78 | [0027](decisions/0027-physical-tests.md) | [`10.3`](#mc10), [`10.4`](#mc10), [`15.6`](#mc15), [`15.7`](#mc15) |
| MC-Q79 | [0027](decisions/0027-physical-tests.md) | [`6.3`](#mc06), [`15.3`](#mc15), [`15.6`](#mc15), [`15.8`](#mc15) |
| MC-Q80 | [0018](decisions/0018-physical-learning.md) | [`6.3`](#mc06), [`8.3`](#mc08), [`15.3`](#mc15) |
| MC-Q81 | [0013](decisions/0013-physical-scope.md) | [`5.1`](#mc05), [`13.2`](#mc13) |
| MC-Q82 | [0013](decisions/0013-physical-scope.md) | [`5.1`](#mc05), [`16.1`](#mc16) |
| MC-Q83 | [0013](decisions/0013-physical-scope.md) | [`5.1`](#mc05) |
| MC-Q84 | [0013](decisions/0013-physical-scope.md) | [`5.1`](#mc05), [`6.1`](#mc06), [`16.1`](#mc16) |
| MC-Q85 | [0013](decisions/0013-physical-scope.md) | [`6.1`](#mc06), [`13.1`](#mc13) |
| MC-Q86 | [0018](decisions/0018-physical-learning.md) | [`3.3`](#mc03), [`6.2`](#mc06), [`16.1`](#mc16) |
| MC-Q87 | [0018](decisions/0018-physical-learning.md) | [`6.2`](#mc06), [`16.1`](#mc16) |
| MC-Q88 | [0018](decisions/0018-physical-learning.md) | [`3.3`](#mc03), [`6.2`](#mc06) |
| MC-Q89 | [0018](decisions/0018-physical-learning.md) | [`8.1`](#mc08) |
| MC-Q90 | [0018](decisions/0018-physical-learning.md) | [`8.2`](#mc08) |
| MC-Q91 | [0018](decisions/0018-physical-learning.md) | [`8.2`](#mc08), [`8.3`](#mc08), [`15.3`](#mc15) |
| MC-Q92 | [0021](decisions/0021-native-camera.md) | [`9.1`](#mc09), [`9.2`](#mc09), [`16.2`](#mc16) |
| MC-Q93 | [0021](decisions/0021-native-camera.md) | [`9.2`](#mc09), [`11.2`](#mc11), [`15.6`](#mc15), [`16.2`](#mc16) |
| MC-Q94 | [0021](decisions/0021-native-camera.md) | [`9.1`](#mc09), [`9.2`](#mc09), [`13.5`](#mc13), [`15.6`](#mc15), [`16.2`](#mc16) |
| MC-Q95 | [0022](decisions/0022-vision.md) | [`9.1`](#mc09), [`10.1`](#mc10), [`16.2`](#mc16) |
| MC-Q96 | [0022](decisions/0022-vision.md) | [`10.2`](#mc10), [`11.2`](#mc11) |
| MC-Q97 | [0022](decisions/0022-vision.md) | [`11.3`](#mc11), [`15.7`](#mc15) |
| MC-Q98 | [0014](decisions/0014-facelet-import.md) | [`1.1`](#mc01), [`1.2`](#mc01), [`1.3`](#mc01), [`2.3`](#mc02) |
| MC-Q99 | [0015](decisions/0015-acquisition.md) | [`1.2`](#mc01), [`2.1`](#mc02), [`10.1`](#mc10) |
| MC-Q100 | [0013](decisions/0013-physical-scope.md) | [`2.1`](#mc02), [`2.2`](#mc02), [`5.2`](#mc05), [`11.1`](#mc11) |
| MC-Q101 | [0015](decisions/0015-acquisition.md) | [`2.2`](#mc02), [`11.1`](#mc11) |
| MC-Q102 | [0017](decisions/0017-physical-session.md) | [`2.3`](#mc02), [`3.2`](#mc03), [`7.2`](#mc07), [`9.3`](#mc09), [`11.1`](#mc11), [`12.2`](#mc12) |
| MC-Q103 | [0020](decisions/0020-physical-storage.md) | [`4.1`](#mc04), [`4.3`](#mc04), [`11.3`](#mc11) |
| MC-Q104 | [0020](decisions/0020-physical-storage.md) | [`4.3`](#mc04), [`8.3`](#mc08) |
| MC-Q105 | [0020](decisions/0020-physical-storage.md) | [`4.3`](#mc04) |
| MC-Q106 | [0024](decisions/0024-capture-privacy.md) | [`4.2`](#mc04), [`4.3`](#mc04), [`9.3`](#mc09), [`10.1`](#mc10), [`11.3`](#mc11), [`15.7`](#mc15) |
| MC-Q107 | [0024](decisions/0024-capture-privacy.md) | [`14.1`](#mc14), [`14.4`](#mc14), [`15.4`](#mc15) |
| MC-Q108 | [0026](decisions/0026-physical-performance.md) | [`14.1`](#mc14), [`14.2`](#mc14), [`14.4`](#mc14), [`15.2`](#mc15) |
| MC-Q109 | [0026](decisions/0026-physical-performance.md) | [`9.3`](#mc09), [`14.1`](#mc14), [`14.2`](#mc14), [`14.4`](#mc14) |
| MC-Q110 | [0026](decisions/0026-physical-performance.md) | [`7.2`](#mc07), [`14.2`](#mc14), [`14.4`](#mc14) |
| MC-Q111 | [0027](decisions/0027-physical-tests.md) | [`1.3`](#mc01), [`15.1`](#mc15) |
| MC-Q112 | [0027](decisions/0027-physical-tests.md) | [`1.3`](#mc01), [`9.3`](#mc09), [`14.4`](#mc14), [`15.1`](#mc15), [`15.2`](#mc15), [`15.3`](#mc15), [`15.6`](#mc15) |
| MC-Q113 | [0027](decisions/0027-physical-tests.md) | [`10.4`](#mc10), [`15.6`](#mc15), [`15.7`](#mc15) |
| MC-Q114 | [0027](decisions/0027-physical-tests.md) | [`15.2`](#mc15), [`15.6`](#mc15), [`15.7`](#mc15) |
| MC-Q115 | [0027](decisions/0027-physical-tests.md) | [`6.3`](#mc06), [`10.4`](#mc10), [`15.3`](#mc15), [`15.4`](#mc15), [`15.6`](#mc15), [`15.7`](#mc15), [`15.8`](#mc15), [`16.3`](#mc16) |
| MC-Q116 | [0013](decisions/0013-physical-scope.md) | [`6.3`](#mc06), [`15.3`](#mc15), [`16.1`](#mc16) |
| MC-Q117 | [0028](decisions/0028-physical-release.md) | [`13.4`](#mc13), [`13.5`](#mc13), [`15.4`](#mc15), [`16.1`](#mc16), [`16.2`](#mc16), [`16.3`](#mc16) |
| MC-Q118 | [0028](decisions/0028-physical-release.md) | [`5.1`](#mc05), [`9.1`](#mc09), [`13.4`](#mc13), [`16.2`](#mc16), [`16.3`](#mc16) |
| MC-Q119 | [0028](decisions/0028-physical-release.md) | [`16.1`](#mc16), [`16.3`](#mc16) |
| MC-Q120 | [0028](decisions/0028-physical-release.md) | [`1.4`](#mc01), [`2.4`](#mc02), [`3.4`](#mc03), [`4.4`](#mc04), [`5.4`](#mc05), [`6.4`](#mc06), [`7.4`](#mc07), [`8.4`](#mc08), [`9.4`](#mc09), [`10.5`](#mc10), [`11.4`](#mc11), [`12.3`](#mc12), [`13.3`](#mc13), [`14.3`](#mc14), [`15.5`](#mc15), [`16.3`](#mc16), [`16.4`](#mc16) |

## Issue dependencies

Prerequisites in a row are cumulative. The lane describes the capability being delivered. Each direct link below was checked against Beads during preparation.

### MC01

**Validated sticker construction** · `RubicCube-9v9.1`

Establish the sole boundary from complete physical sticker observations into the spatial and search models.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `1.1` | Specify facelet order and independent position fixtures | core | `E3.6`, `E9`, `RubicCube-ony` | Golden solved, scrambled, rotated, mirrored and malformed inputs distinguish face order from reflection. A missing or incorrect importer fails the test first. |
| `1.2` | Reconstruct a legal spatial cube from stickers | core | `1.1` | Count, handedness, duplicate, flip, twist and parity errors identify affected pieces. Successful imports reproduce all 54 cells in the original frame and validate both solving methods. |
| `1.3` | Exercise large legal and invalid import sets | core | `1.2` | Run at least 100,000 legal and 10,000 known-invalid cases, cover all 24 orientations and record seeds. Zero accepted known-invalid positions, legal mismatches or panics. |
| `1.4` | **Gate** Accept the validated position boundary | core | `1.3` | Import legal positions in all 24 orientations and reject known impossible ones before rendering or solving. Publish the tested coordinate convention. |

### MC02

**Physical cube acquisition** · `RubicCube-9v9.2`

Build the portable acquisition crate for drafts, centre mappings, orientation and correction. Keep incomplete evidence separate from playable state.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `2.1` | Create the portable draft and colour model | core | `1.4` | Tests exercise swapped schemes, source switching, locked centres, overfilled colours and undo/redo. Cargo tree shows no Bevy or macOS dependencies. Add the crate to portable checks. |
| `2.2` | Guide orientation and reconcile partial observations | core | `2.1` | All 24 holds map back to the same legal position. Reject opposite or identical reference centres, unknown notation and mixed revisions. A single recapture preserves five unaffected faces. |
| `2.3` | Diagnose incomplete, rotated and impossible captures | core | `2.2` | Fixtures distinguish unique, ambiguous, incomplete and impossible positions. Never silently commit a suggestion. Confirmation must pass the MC01 constructor. Return actionable cell references and support cancellation. |
| `2.4` | **Gate** Accept reversible manual acquisition | core | `2.3` | All entry sources can share one reversible draft. A validated and explicitly confirmed position preserves the physical frame and colours. |

### MC03

**Physical coaching state machine** · `RubicCube-9v9.3`

Use the gameplay crate to separate physical confirmation, demonstrated motion and expected position. Reuse typed commands and request identities.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `3.1` | Model confirmed, expected and demonstrated positions | core | `E5.2`, `1.4` | Use a fresh state per legal and rejected transition. Replays, previews, repeated input, rejection and partial camera evidence cannot advance confirmed state. Solved input has no phantom step. |
| `3.2` | Bind asynchronous work and confirmations to physical requests | core | `3.1` | Tests deliver out-of-order results, duplicate Next, a late plan after resume, rapid replacement and cancellation in flight. Exactly one event and one checkpoint per committed operation. |
| `3.3` | Adapt the seven stages to explicit grips and objectives | core | `E7.4`, `3.2` | Exercise solved and partial cubes across seven stages, double turns, equivalent holds and interrupted final corner sequences. Whole-cube regrips rename moves and add zero face turns. Replay plans to solved. |
| `3.4` | **Gate** Accept the physical coaching transition contract | core | `3.3` | Every transition has an acceptance and rejection test. Only a matched confirmation commits a physical turn. Virtual progress and rankings remain isolated. |

### MC04

**Physical sessions and recovery** · `RubicCube-9v9.4`

Persist cube profiles, partial drafts and confirmed sessions separately from schema 4. Protect against corruption, races and unintended disclosure.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `4.1` | Define bounded session, profile and checkpoint documents | core | `E2.5`, `2.4`, `3.4` | Round-trip both named and quick sessions. Reject unsupported versions, over-limit identifiers, counts, lengths or inconsistent move replays before mutation. Existing v4 player saves remain compatible. |
| `4.2` | Isolate writes, restore checkpoints and verify resume | core | `4.1` | Fault-inject crashes around replacements, pending writes, full disk, read-only paths, redirected paths and concurrent owners. Never silently restore a demonstration. Preserve other sessions and scores. Test all four resume choices. |
| `4.3` | Manage session retention, deletion and portable exchange | core | `4.2` | Exercise capacity limits, duplicate IDs, hostile paths, invalid histories, deletion with backups and export/import round trips. No original media, device identifiers or paths leave the store. A failed operation preserves originals. |
| `4.4` | **Gate** Accept crash-safe physical sessions | core | `4.3` | Crash and resume restore a complete checkpoint or its known-good predecessor. A damaged session leaves other cubes and existing saves usable. |

### MC05

**My Cube workspace and editor** · `RubicCube-9v9.5`

Provide accessible navigation, guided manual acquisition, known scrambles, validation and 3D review using the existing Bevy renderer.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `5.1` | Add My Cube navigation and a quick-start workspace | core | `E8.4`, `2.4` | A first-time user reaches manual entry without registration. Existing keyboard shortcuts and all four original destinations behave as before. Leaving a draft cannot replace a live solve silently. |
| `5.2` | Build the dual-view accessible sticker editor | core | `5.1` | Keyboard, pointer and drag entry produce the same 54 cells. Check undo, redo, clear, rotation, focus and symbols at minimum size, 1× and 2×. Invalid drafts cannot start coaching. |
| `5.3` | Wire validation, correction previews and final confirmation | core | `5.2` | Resolve a quarter-rotated face, refuse an ambiguous correction and isolate bad parity. Test a valid but mismatched physical preview requiring edits. Repeated confirmation produces a single handoff. |
| `5.4` | **Gate** Accept the manual editor at both scales | core | `5.3` | Complete and correct an arbitrary manual entry at 1× and 2×, including keyboard only and minimum size. Existing destinations still work. |

### MC06

**First guided physical solve** · `RubicCube-9v9.6`

Connect a confirmed draft to the seven stages, physical instruction controls, resumption and step verification without a camera.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `6.1` | Connect the editor, session store and coaching workspace | core | `3.4`, `4.4`, `5.4` | Start from a nonstandard colour scheme and the earliest unfinished objective. Check one-turn and grouped confirmation, replay, review, stop, pause, regrip and return to physical view. No false optimality claim. |
| `6.2` | Author ten optional hands-on introductions and stage explanations | core | `6.1` | Every lesson is skippable and replayable. Verify all seven stages and the final-stage warning. No impossible turn or empty demo. Test that physical help leaves virtual tutorial and scores unchanged. |
| `6.3` | Rehearse the first complete manual teaching journey | core | `6.2` | A real cube reaches solved under guidance. Record instruction or orientation mistakes separately from software failures. Compare confirmed state after restart and check no physical result enters competitive scores. |
| `6.4` | **Gate** Accept the first camera-free guided solve | core | `6.3` | Demonstrate an unknown hand-entered cube through a complete guided solve including a regrip, a pause and a restart. No virtual ranking changes. |

### MC07

**Mistake diagnosis and recovery** · `RubicCube-9v9.7`

Help a learner identify and correct unexpected physical moves, ambiguous observations or duplicate confirmations.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `7.1` | Separate confirmation repair, physical undo and review | core | `6.4` | Undoing a confirmation changes bookkeeping only. Reversing a real move requires a physical action and confirmation. Cover all recovery menu branches and preserve the original checkpoint on cancel. |
| `7.2` | Diagnose bounded mistakes and request distinguishing views | core | `2.4`, `7.1` | Known single mistakes are found. For ambiguous layouts request a useful face or sticker. At timeout or conflict offer recapture. Cancellation and stale observations never change a position. |
| `7.3` | Recover protected sequences and replan from a confirmed state | core | `7.2` | Test every interruption point in the final twist sequence, a wrong grip and an unrelated move. Rewind or validate before replanning. Preserve previous learning milestones and reach a solved cube or explicitly suspend. |
| `7.4` | **Gate** Accept manual mistake recovery | core | `7.3` | Recovery either restores agreement by explicit confirmation or requests more observations. No unconfirmed state can advance a plan. |

### MC08

**Adaptive learning and progress** · `RubicCube-9v9.8`

Track physical skills, teach objectives and offer assistance and targeted exercises without changing virtual achievements.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `8.1` | Catalogue teaching strategies and verify objective equivalence | core | `6.4` | Prove each library entry by independent replay. Accept a different valid solution in guided mode only when required earlier progress survives. Require the exact permitted sequence in algorithm training. |
| `8.2` | Adapt assistance and targeted practice locally | core | `8.1` | Repeated correct independent work can reduce guidance. Assistance remains available. Uncertain observations cannot create mistakes. Demonstrations cannot earn independent credit. Cover proficiency overrides and declined questions. |
| `8.3` | Show independent progress and a physical learning summary | core | `4.4`, `8.2` | Verify history retention and independent deletion. Review a completed solve with and without assistance. Check repeated, resumed and partial attempts do not double count or erase achievements. |
| `8.4` | **Gate** Accept personalized physical progress | core | `8.3` | An independently verified alternative can satisfy a goal. Help, recovery and uncertainty are distinguished in the physical history. |

### MC09

**Native camera access** · `RubicCube-9v9.9`

Isolate AVFoundation discovery, permission, lifetime and bounded frame delivery in the macOS adapter.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `9.1` | Review AVFoundation bindings and package permissions | camera | `E10.3`, `E11.7`, `E13.1`, `2.4` | Review ownership and thread boundaries. Verify the camera purpose string and applicable entitlement in a real bundle, no microphone access or launch-time prompt, and manual operation under denial and restriction. |
| `9.2` | Discover, select and release local camera devices | camera | `9.1` | Device removal pauses capture and preserves the draft. No silent substitution. Test first request, denial, wake, repeated open/close, explicit restart and an always visible active indicator. Document tested hardware. |
| `9.3` | Bound native frame delivery and cancel outdated work | camera | `9.2` | Run 1,000 simulated start/stop cycles with late callbacks, saturation and cancellation. Verify queue limits, exactly-once cleanup, no stale result acceptance and no frame retention outside capture. |
| `9.4` | **Gate** Accept native camera lifetime and permission handling | camera | `9.3` | A camera-enabled bundle acquires only on request, releases devices on exit or inactivity, and survives denial, removal and switching. |

### MC10

**Portable vision and calibration** · `RubicCube-9v9.10`

Build an image-processing library independent of Bevy and macOS. Produce measured observations with uncertainty and reproducible calibration.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `10.1` | Define portable vision interfaces and labelled fixtures | vision | `E11.7`, `2.4` | Compile and test without Apple frameworks or Bevy. Add portable checks, synthetic fixtures with known colours, invalid dimensions, stride overflow and a deterministic replay test. |
| `10.2` | Calibrate colours and score image quality | vision | `10.1` | Test stickered, stickerless and different illumination cases. Bad input gives specific guidance. Persist derived references only with consent. A changed device or lighting condition requests a recheck. |
| `10.3` | Classify stickers and quantify uncertainty | vision | `10.2` | Show individual classification, rejection and ambiguity metrics on development validation data by environment. No uncertain cell is promoted from one frame. No algorithm can update gameplay directly. |
| `10.4` | Curate a consented, independent recognition benchmark | vision | `10.1` | Evaluate the frozen classifier on held-out groups for the MC10 milestone. Prove no group leakage or unapproved image in the repository. Include glare, occlusion, different backgrounds, finishes, cameras, rotations and lighting. Publish coverage gaps and count rejected attempts. |
| `10.5` | **Gate** Accept repeatable portable vision measurements | vision | `10.3`, `10.4` | A labelled held-out corpus quantifies classification and rejection by environment. No camera, session mutation or filesystem is required for analysis. |

### MC11

**Assisted acquisition** · `RubicCube-9v9.11`

Bring native camera and photograph observations into the same editable draft. Keep each acquisition source independently selectable.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `11.1` | Reconcile observed colours and manual edits | vision | `10.5`, `5.4` | Exercise uncertain, missing and high-confidence cells, rotated faces, mixed manual edits and duplicate results. A unique legal correction still requires explicit confirmation. No partial data enters coaching. |
| `11.2` | Guide six live captures with explicit device ownership | camera | `11.1`, `9.4` | Scan a real cube from each supported source and compare ground truth. Preserve five faces on retake, pause on disconnect and complete manually after denial. Stop and clear capture on exit. |
| `11.3` | Import photographs under bounded decoding limits | photos | `E10.3`, `11.1` | Valid local photographs work with camera permission denied. Reject oversized dimensions and malformed metadata before large allocation. Fuzz parsers, preserve originals, discard decoded images and avoid personal paths in logs. |
| `11.4` | **Gate** Accept live acquisition with a manual fallback | camera | `11.2` | Each offered source completes a confirmed legal import with manual correction and passes its own acceptance report. Denied capture leaves manual entry intact. |

### MC12

**Camera-assisted verification** · `RubicCube-9v9.12`

Check the expected position against requested views and handle conflicts without automatic confirmation.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `12.1` | Select useful face observations during verification | verification | `11.4`, `7.4` | Fixtures include viewpoints that cannot distinguish two moves and a second view that does. Matching one side cannot mark six verified. Unresolved users can always choose manual input. |
| `12.2` | Reject stale verification and recover after camera failure | verification | `12.1` | A manual edit wins over a late frame, a contradiction blocks progress, a confirmed rescan replans safely and a denied camera permits a complete manual recovery. Test resumptions during protected sequences. |
| `12.3` | **Gate** Accept optional camera-assisted synchronization | verification | `12.2` | Partial views preserve ambiguity. Mismatches pause teaching. Full verification and subsequent manual fallback preserve the right physical checkpoint. |

### MC13

**Accessible and hands-free teaching** · `RubicCube-9v9.13`

Make physical solving usable at a distance with keyboard, scalable cues and accessible visual alternatives. Isolate optional speech.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `13.1` | Make physical instruction usable from a distance | core | `6.4` | Verify face-relative clockwise cues for all faces, custom names, mirrored layouts without mirrored moves, high contrast, non-colour labels, adjustable speed and preserved state on fullscreen changes. |
| `13.2` | Scope shortcuts and support keyboard-only completion | core | `13.1` | Keyboard-only solve succeeds with no audio. Holding Space or Return never confirms twice. R replays only in physical coaching. Dialogs, text fields and existing Play controls receive the right input. |
| `13.3` | **Gate** Accept accessible, silent coaching | core | `13.2` | All required interactions work without a mouse, sound, microphone or colour-only cues. Spoken guidance and voice control have separate acceptance. |
| `13.4` | Offer optional offline spoken instructions | speech | `E10.3`, `13.3` | No download, account, microphone or network is required. Cancel outdated speech on step changes, mute, pause or exit. Verify silent fallback with missing voices and review feature-specific bundle size. |
| `13.5` | Evaluate optional hands-free voice commands | future | `E10.3`, `13.3` | Record an offline feasibility decision and failure examples. Denial, ambiguous commands and background sound cannot advance the cube. Keep the capability excluded until explicitly accepted. |

### MC14

**Local resource and latency evidence** · `RubicCube-9v9.14`

Profile physical acquisition, teaching, persistence and recovery on the priority M4 Pro against Milestone 9. Separate optional camera costs.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `14.1` | Extend bounded local profiling and redacted diagnostics | core | `E10.2`, `E9.2`, `13.3`, `7.4`, `8.4` | Test explicit export, redaction of positions, name, path, camera identity and history. No network or clipboard side effects. Idle My Cube creates no camera service, frame allocation or worker activity. |
| `14.2` | Compare the physical workflow against Milestone 9 | core | `E9.5`, `14.1` | Publish sample counts, median, P95, P99, variability and load for ADR 0026 budgets. Investigate threshold breaches and link follow-ups including RubicCube-5vr. Repeat after any measured improvement. |
| `14.3` | **Gate** Accept manual performance evidence | core | `14.2` | Repeatable release reports attribute delays, memory and energy. Retained changes have paired evidence. Baseline and regressions are linked and explained. |
| `14.4` | Measure capture latency, memory, shutdown and energy | camera | `11.4`, `14.1` | Record ADR 0026 results by hardware with 60 minutes of capture, 100 hardware start/stop cycles and return-to-idle samples. Verify bounded memory, no post-close capture and safe recovery under pressure. |

### MC15

**Physical acceptance and endurance** · `RubicCube-9v9.15`

Test an independent simulated cube, actual hardware and beginner use. Provide separate verdicts for the manual route and optional sources.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `15.1` | Build an independent physical interaction simulator | core | `E11.5`, `7.4` | A seeded desynchronization causes a visible mismatch. Reproduce and shrink failing traces. Report 100,000 physical commands, 10,000 simulated guided solves and 10,000 recovery scenarios with distinct verdicts. |
| `15.2` | Exercise storage, shutdown and visual endurance | core | `E11.6`, `14.3` | Run 1,000 save/restore cycles and 60 minutes of physical coaching. Require complete 1× and 2× UI comparisons and account for every failed capture. Verify no damage to v4 data or leaks across sessions. |
| `15.3` | Run the real-cube learner acceptance programme | core | `14.3` | Document at least 30 end-to-end physical solves across representative cubes and offered core inputs. Include the user's own cube and record clarity and difficulty. Distinguish abandoned attempts and independent outcomes. No simulation substitutes. |
| `15.4` | Review privacy, accessibility and correctness of the manual build | core | `E10.3`, `E11.4`, `15.1`, `15.2`, `15.3` | Record local smoke, coverage, data integrity, permission-free operation and unresolved risks on one build. Resolve critical and high correctness issues and file all independent findings. |
| `15.5` | **Gate** Accept the physical core for release review | core | `15.4` | Automated suites, physical sessions, visual checks and endurance have reproducible results. Missing hardware or real user evidence stays outstanding. |
| `15.6` | Qualify camera recognition on real supported devices | camera | `14.4`, `6.4` | Meet ADR 0027 accuracy requirements and attach ground truth comparisons, classified and rejected counts, lifecycle and resource results and permission review. Unqualified devices stay unadvertised. |
| `15.7` | Qualify photo-only acquisition independently | photos | `11.3`, `6.4` | Report supported formats, held-out accuracy and rejections against ADR 0027. Verify resource limits, privacy and optional feature removal. No live-camera dependency. |
| `15.8` | Qualify physical verification separately from capture | verification | `12.3`, `15.6` | Every contradiction suspends progression. No false full verification from partial evidence. Document tested combinations, failures and manual recovery with the reviewed candidate. |

### MC16

**Documentation and release integration** · `RubicCube-9v9.16`

Update player guidance, architecture, packaging and acceptance evidence for the selected RubicCube 1.0 build.

| Issue | Outcome | Lane | Requires | Acceptance criteria |
|---|---|---|---|---|
| `16.1` | Document the manual workflow and integrated architecture | core | `E12.4`, `E12.5`, `15.5` | Check commands, references, assets, controls, visual examples and local help on the accepted build. Distinguish available and deferred methods. Independent reviewers verify the grip and final corner instructions. |
| `16.2` | Prepare and verify the selected feature manifest | core | `E11.7`, `E13.1`, `15.5` | Manual release works without capture or microphone. Inspect the built bundle, ensure no hidden developer capabilities and link evidence for every enabled source, speech or verification feature. Keep unqualified capabilities out. |
| `16.3` | Reconcile the physical release dossier with E14 | core | `E12.6`, `E13.4`, `E14.2`, `16.1`, `16.2` | Record a pass or hold for each required check on one candidate. Deferrals are explicit and absent from UI and bundle. Missing evidence for selected capabilities blocks approval. No signing for distribution, release, merge, push or sync. |
| `16.4` | **Gate** Hand off the selected My Cube build to E14 | core | `16.3` | A single revision has accurate help, safe upgrades, a tested capability manifest and a manual-only acceptance path into E14. No release or remote action is authorized. |

## Return to the release programme

| Required issue | Existing consumer | Purpose |
|---|---|---|
| `16.1` | `E12.6` | Audit documentation against the integrated candidate |
| `16.2` | `E13.4` | Rehearse installation and distribution verification |
| `16.4` | `E14.1` | Run the end-to-end gameplay and compatibility acceptance suite |
| `4.4` | `E14.2` | Verify upgrades and recovery against prior save fixtures |
