# Saving and recovery

RubicCube stores scores, settings and tutorial progress in
`~/Library/Application Support/RubicCube/save.json`. [Sessions with real cubes](#sessions-with-real-cubes)
have a folder of their own. Normal builds ignore
`RUBIC_SAVE`. Script builds choose a disposable fixture or use memory before
loading any save. See the [automation instructions](../CLAUDE.md).

## Opening a session

[Startup](../crates/app/src/main.rs) selects the destination.
[Opening](../crates/app/src/save/storage.rs) decides what to do with each kind of file.
[Storage](../crates/app/src/storage.rs) owns locking, bounded reads, replacement and backups
for every document of the app.
[The codec](../crates/app/src/save/codec.rs) validates and converts JSON without
touching the filesystem. Only the live [Save](../crates/app/src/save.rs)
holds a writer. On shutdown it explicitly unlocks the file before closing
it so a temporary duplicate descriptor cannot delay the next writer.
Process exit also releases the lock when the last descriptor closes.

| Input | Result for the writer |
| --- | --- |
| Missing primary | Load the newest valid backup, or start fresh if none exists. |
| Valid unversioned save | Migrate in memory. Keep the original until the first change. |
| Valid version 2 | Preserve both earlier score groups and start empty verified boards. |
| Valid version 3 | Preserve scores and settings and keep the two historical chapter prefixes. |
| Valid version 4 | Load individual chapter and practice records alongside earlier data. |
| Malformed JSON or invalid data | Preserve the bytes in a unique recovery file, then use a valid backup or start fresh. |
| Unsupported version | Leave the file alone. Use a compatible app to open it. |
| Read or recovery failure | Disable writes for the session. Preserve the primary. |

The reader limits a file to 4 MiB and rejects non-regular files, symbolic links
and hard-linked files. The app takes an exclusive, nonblocking lock on the stable
sibling `save.json.lock` before recovery. The lock file can remain after exit.
Deleting it while the app runs breaks the ownership check. A second instance
can read a snapshot, including a recovered backup. It never rotates files,
moves damaged data or upgrades itself to a writer.

## Version 4

The [current example](../art/screenshots/scores.json) contains synthetic
human solves, both computer methods, different speeds and earlier scores.
An empty document has this shape.

```json
{
  "version": 4,
  "settings": { "sound": true, "inspection": false, "speed": "Normal" },
  "tutorial": { "visible_prefix": 0, "legacy_prefix": 0, "records": [] },
  "scores": { "verified": {}, "previous": {}, "legacy": {} }
}
```

Migration is lazy. Loading an [unversioned file](../crates/app/src/save/fixtures/legacy.json)
copies its chapters to both prefixes and its boards to `legacy`.
Loading a [version 2 file](../crates/app/src/save/fixtures/version2.json)
preserves both prefixes, maps `current` to `previous` and keeps `legacy`.
Even if a board occurs in both groups the two histories survive independently.
Both appear under Earlier scores. Their floating-point seconds, top tens,
up to 100 recent human times and method IDs remain readable. Neither group
contributes to current ranks or averages. A version 2 or 3 reader treats the new
format as unsupported. Keep the whole save folder before downgrading.

Each map accepts one entry per known starting position. Both prefixes are
bounded by the chapter count and the imported prefix cannot exceed the
visible one. Neither prefix proves independent chapter completion.

### Tutorial records

Loading a [version 3 file](../crates/app/src/save/fixtures/version3.json)
preserves every score group and both chapter prefixes. The Tutorial tab
shows the earlier visible prefix as a historical note. A jump to chapter
four could have produced that prefix without completing chapters one to
three. All earlier formats therefore start with empty individual records.

The `tutorial.records` array stores at most one record for each of ten
chapters and seven practice stages. Each record has a `kind` of `Chapter`
or `Practice`, a stable `key` and an `achievement`. The two kinds can share
a stage key. Missing records mean available. A guided stage uses `Started`.
An introductory checkpoint stores the next task and whether an earlier
step used Show me. For example, the following record resumes the first
exercise of chapter three.

```json
{"kind":"Chapter","key":"first-sequence","achievement":{"Task":{"step":"first-trigger","assisted":false}}}
```

The panel labels both incomplete states **Started**. A completed record is
`Assisted` (**With help**) or `Independent`. A repeat keeps the stronger
result. Neither a live cube nor a pending turn queue is stored. The codec
rejects unknown keys, duplicate units, mismatched tasks and invalid
practice targets before publishing any results. See [teaching and progress](gameplay.md#teaching-and-progress).

### Verified boards

[Scores](../crates/gameplay/src/scores.rs) owns comparison and retention.
A verified board has three arrays.

| Array | Order and bounds |
| --- | --- |
| `human` | Fastest ten by exact elapsed time. Earlier arrivals win exact ties. |
| `recent` | Last 1,000 qualifying human solves, oldest first. Older bests survive in the first array. |
| `computer` | Grouped by method then pace. Ten fastest totals per fixed combination. Ten most recent mixed runs per method, newest first. |

Each human row and computer `result` stores positive `elapsed_ns` (u64),
positive `moves` (u32) and Unix seconds `at` through the end of 9999 UTC.
The timestamp is a display date. It does not decide chronological order.
Computer rows additionally require `solved: true`, `method` (`Shortest`
or `LayerByLayer`), `speed` (`Slow`, `Normal`, `Fast` or `Mixed`) and
`search_ns` plus `playback_ns` equal to the exact total without overflow.
Either part may be zero. See [timing](gameplay.md#computer-timing-and-speed).

Restore checks bounds, group order, stable human ties and consistency of
recent and best rows. Once the history fills, older bests may precede
recent ties, including at the cutoff. The primary uses compact JSON to
stay within the 4 MiB limit. Validation protects against inconsistent data.
It cannot authenticate a deliberately edited local file.

## Committing and retrying

1. Validate the in-memory document. Check the lock identity and compare the
   current file with the exact bytes loaded or last written. Skip identical writes.
2. Create a unique sibling, write and sync it, then read it back and verify its
   bytes and schema. Copy the previous validated primary into a new numbered
   backup using exclusive creation. Reuse an identical latest backup left by an
   interrupted replacement.
3. Recheck ownership and the primary, then atomically rename the staged file.
   Only after success prune excess validated backups. The two highest valid
   generation numbers are the most recent. Invalid copies are left alone.
4. A failed write keeps pending scores, settings and progress in memory.
   Further changes wait for **Retry save**, which repeats the checks. An ownership
   change, external edit or read failure locks the session into read-only mode.

This is a cooperative lock. Close all copies before editing files by hand.
A crash can leave a temporary sibling or extra backup. Startup ignores temporary
files of the save and deletes those of the sessions. The app syncs file contents but makes no guarantee about directory entries
after sudden power loss.

## Recovery example

Quit every instance and copy the whole folder somewhere safe. The app keeps
damaged input under `save.json.unreadable-` followed by a unique suffix. To
restore a particular snapshot, move the current primary somewhere safe and copy
the selected `save.json.backup-` file to `save.json`. Leave the originals in the
backup folder until the reopened app shows the expected data. To start over,
move the entire RubicCube folder aside. Removing only the primary can restore
a backup on launch.

## Sessions with real cubes

The [store](../crates/app/src/physical/store.rs) keeps entered stickers and confirmed solves
of real cubes in `physical` beside the save. It never opens `save.json`, and the save never
looks into this folder. [My Cube](ui.md#my-cube) opens it at launch in the background and
writes after every answer.

| File | Content |
| --- | --- |
| `physical/index.json` | Profiles, one line per session and the deletions that are not finished |
| `physical/index.json.lock` | Ownership of the whole folder |
| `physical/sessions/<id>.json` | One session, complete in itself |

An identifier is 32 random hexadecimal digits and says nothing about the cube. Nothing else
is accepted as a file name. Files are private to the user (mode 0600, folders 0700). The
folders themselves may not be links. Their identity is checked again before each write.

### Documents

Both kinds are version 1. [The codec](../crates/app/src/physical/codec.rs) rejects unknown
keys, repeated identifiers and every value that the app would not write itself.

| Part of a session | Meaning |
| --- | --- |
| `revision` | Grows with each change. Only a copy that went through the stored revision can replace it. |
| `name`, `profile` | Both empty for a quick session. Of a profile, only the identifier. |
| `group` | `Active`, `Completed` or `Archived`. Completed means solved. |
| `scheme` | Six colour names in URFDLB order, as agreed with the learner |
| `draft` | Its own colour names, the return grip and 54 cells with source, provenance and confidence. Undo steps are not kept. |
| `solve` | Start, confirmed history, position and the place in the lesson |

A session has a draft, a solve or both. Both occur while a learner enters the stickers again
to correct a solve. Agreement removes the draft and adds a correction to the history. The colour
names of the draft count from then on, but only if its stickers show the agreed position. If they
show the position agreed on before, the lesson only resumes and nothing is recorded. Then call
`Session::accept_draft` to keep the colour names or `discard_draft` to drop them.

The history is a list of `Turns` with the stage they taught and `Corrected` positions. The
[journal](../crates/gameplay/src/physical/journal.rs) replays it from the start on every load.
The stored position and turn count repeat its result and have to match. `lesson` names the
entry that the plan started from and the next turn in that plan. `protected` does the same for
the start of the final corner twists. Demonstrations, open instructions, search results and
tickets have no place in the document.

A newer version is left alone and shown as unsupported. The next version should migrate in
memory on load and keep the original until the first change, as the save does.

### Returning to a cube

`Session::resume` always starts by comparing. The learner has four answers.

| Answer | Effect |
| --- | --- |
| It matches | Continue with the exact next turn |
| I made more turns | Show the resulting cube for comparison, then record a correction. Turns that the lesson was waiting for move it on. |
| Scan again | The same with the stickers entered again |
| New session | Start a session with its own identity. The old one stays. |

The worker rebuilds the plan from where the lesson started and looks for the agreed position
between the stored place and the end of that step. If it is not there, the lesson starts again
at the agreed position. That happens after other turns, after an import and if a later version
plans differently. In the middle of a corner twist it can mean starting over with the white cross.

### Writing

Each confirmed unit is one write of the session. The index follows only when a name, a profile
or a group changes. The store compares what the index says with what it should say, so a missed
change is written with the next session, by **retry** or at the next start. After a crash between
the two files, the session wins.

A lost index is rebuilt from the sessions and their backups. The profiles are only in the index and
its two backups. If all three are lost, the sessions stay and become independent. `Store::listing`
tells whether the list of profiles was read, restored or lost. No session has the name of its
profile, since deleting the profile would then have to change every one of them.

A failed write stays in memory. The next write of that session or **retry** stores the newest
revision, which contains all earlier ones. `Store::unsaved` tells whether quitting would lose
something. A session changed by another program blocks only itself. Changing the index, or losing
the lock or a folder, makes the whole store read-only.

Several copies of a session can exist in memory. Each revision has a random mark there, and a copy
that did not go through the stored one is `Stale` from then on. Only the caller makes revisions.
Go on from the session that `clear_history`, `unarchive` or `revert` returns, and resume a running
lesson from it. If one of them fails, `load` the session, since the change can have happened all the
same. After `delete_profile` a running lesson goes on as before.

A session that could not be stored even once is not in the index. `revert` gives it up entirely.

A damaged session returns to its newest good backup, usually one turn earlier, and the damaged
bytes move aside. Without a backup it stays where it is and shows as damaged. All other
sessions remain available. The next comparison with the real cube covers the missing turn.

| Limit | Value |
| --- | ---: |
| Profiles | 32 |
| Sessions, all groups | 100 |
| Active sessions | 8 |
| Confirmed operations in a session | 10,000 |
| Session or exchange file | 2 MiB |

`Usage::is_nearly_full` reports 90% or the last free place. A full collection refuses the next
entry and never removes one. Only new sessions and `Store::unarchive` need a free active place. A
finished cube that has moved again is always kept, even as the ninth. Check `Session::operations`
before showing a turn, since a confirmed turn beyond the limit could no longer be recorded. The
size limit cannot be reached before that one.

### Deleting

Every deletion includes the earlier generations of the same data and damaged copies.

| Action | What remains |
| --- | --- |
| Delete a session | Nothing but exported files |
| Clear a history | The cube as it is now and the finished stages. Not possible inside a step, between a correction and the end of its step, or during the final twists. A full history can always be cleared, and the lesson then starts again from the current position. |
| Delete a profile | Its sessions, which become independent |

The index first says what has to go. If that cannot be written, nothing has happened. From then on
the deletion of a session or profile is certain, and that of a history once its session has been
written. A later error only means that some of it is still there. The index keeps three lists until
no copy is left.

| List | Content |
| --- | --- |
| `removing` | Deleted sessions |
| `clearing` | Sessions with the revision that has no history any more |
| `forgotten` | Deleted profiles that an earlier copy of the index can still contain |

The status is `Failed` until then. The next write, **retry** or start carries on. A session whose
file cannot be read waits for the file, and the status does not show that. If the index is damaged
in the meantime, its backup may not know of the clearing. The old turns then stay in a good copy
until two newer generations have taken its place, and in a damaged copy until the session is deleted
or cleared again.

Damaged copies and leftovers always go. That includes damaged indexes put aside earlier, even if they
are the last place with a lost profile. Of the good copies only those with something deleted go: of a
session those with more history than its file, of the index those with a deleted name. The index is
copied first, so it has a backup even if something is locked in Finder and the deletion cannot
finish. The last earlier generation of a session goes only while its file is good. Folders are never
touched. The random identifier of a deleted session or profile can stay in other files, so a profile
saved again with the same identifier gets back the sessions that still have it.

### Exchange files

A `.rubiccube` file contains `format`, `version`, the scheme, the start, the turns and
corrections, and the final position. It has no names, dates, identifiers, stages or paths.
An export verifies the new file before replacing an existing one, asks for explicit permission
to replace it and refuses to write into `physical`. An import replays the history and gets a
new identity. It carries no achievements over, and its confirmations count as the learner's
own word. The file does not say where the lesson was. A cube exported inside the final twists can
start over with the white cross.

## Verification

Run `cargo test --locked -p rubiccube save::` for storage and migration,
`cargo test --locked -p rubiccube --features script startup_tests` for isolation,
and `cargo test --locked -p rubiccube thousand_save_cycles -- --ignored` for
the longer save and reopen check. Tests create temporary files and use child
processes for lock contention and isolated home folders.

`cargo test --locked -p rubiccube physical::` covers the sessions with real cubes. The
[crash tests](../crates/app/src/physical/tests/crash.rs) kill a child process at every step of
a write, a recovery, each kind of deletion and a new session, then reopen the folder. A new step in
`crates/app/src/storage.rs` needs a `Point` to be included. The
[recovery tests](../crates/app/src/physical/tests/recovery.rs) let each step fail once instead.

`cargo test --release -p rubiccube physical_store_timing -- --ignored --nocapture` prints how
long the store takes. On the M4 Pro with other work running, one write took 9 ms with 100
turns and 27 ms with 10,000. Opening 100 sessions of 10,000 turns took 0.4 s. Write and open
away from the frame loop.
