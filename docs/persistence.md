# Saving and recovery

RubicCube stores scores, settings and tutorial progress in
`~/Library/Application Support/RubicCube/save.json`. Normal builds ignore
`RUBIC_SAVE`. Script builds choose a disposable fixture or use memory before
loading any save. See the [automation instructions](../CLAUDE.md).

## Opening a session

[Startup](../crates/app/src/main.rs) selects the destination.
[Storage](../crates/app/src/save/storage.rs) handles files and ownership.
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
files. The app syncs file contents but makes no guarantee about directory entries
after sudden power loss.

## Recovery example

Quit every instance and copy the whole folder somewhere safe. The app keeps
damaged input under `save.json.unreadable-` followed by a unique suffix. To
restore a particular snapshot, move the current primary somewhere safe and copy
the selected `save.json.backup-` file to `save.json`. Leave the originals in the
backup folder until the reopened app shows the expected data. To start over,
move the entire RubicCube folder aside. Removing only the primary can restore
a backup on launch.

## Verification

Run `cargo test --locked -p rubiccube save::` for storage and migration,
`cargo test --locked -p rubiccube --features script startup_tests` for isolation,
and `cargo test --locked -p rubiccube thousand_save_cycles -- --ignored` for
the longer save and reopen check. Tests create temporary files and use child
processes for lock contention and isolated home folders.
