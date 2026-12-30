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
holds a writer. Dropping it or exiting releases the operating system lock.

| Input | Result for the writer |
| --- | --- |
| Missing primary | Load the newest valid backup, or start fresh if none exists. |
| Valid unversioned save | Migrate in memory. Keep the original until the first change. |
| Valid version 2 | Load settings, progress and both score groups. |
| Malformed JSON or invalid data | Preserve the bytes in a unique recovery file, then use a valid backup or start fresh. |
| Unsupported version | Leave the file alone. Use a compatible app to open it. |
| Read or recovery failure | Disable writes for the session. Preserve the primary. |

The reader limits a file to 4 MiB and rejects non-regular files, symbolic links
and hard-linked files. The app takes an exclusive, nonblocking lock on the stable
sibling `save.json.lock` before recovery. The lock file can remain after exit.
Deleting it while the app runs breaks the ownership check. A second instance
can read a snapshot, including a recovered backup. It never rotates files,
moves damaged data or upgrades itself to a writer.

## Version 2

A minimal example after importing four visible chapters from an old save is

```json
{
  "version": 2,
  "settings": { "sound": true, "inspection": false, "speed": "Normal" },
  "tutorial": { "visible_prefix": 4, "legacy_prefix": 4 },
  "scores": { "current": {}, "legacy": {} }
}
```

The [unversioned fixture](../crates/app/src/save/fixtures/legacy.json) includes
`random`, `tetris` and a `Shortest` result. Its `chapters` becomes both
prefixes. Its `boards` map becomes `scores.legacy`. New results go to
`scores.current`, so old times do not affect new rankings or averages.
The visible prefix can advance without changing the imported prefix. Neither
prefix proves independent completion. A [current example](../art/screenshots/scores.json)
shows the two score groups with new data.

- Board IDs must be unique within a group and match `random` or a built-in pattern.
- Each board keeps up to ten entries per ranking in ascending time order and
  up to 100 recent human times in chronological order. Each entry has positive
  finite `seconds`, an unsigned `moves` count, a `solver` and a Unix timestamp
  `at` in seconds through year 9999. Human and computer rankings accept
  `Human` and `Shortest` or `LayerByLayer`, respectively.
- Times retain the current game's floating-point seconds. Exact timing,
  expanded human history and independent chapter tracking belong to the
  [scoring](decisions/0007-scores.md) and [teaching](decisions/0009-teaching.md) work.
- Both prefixes are bounded by the chapter count. The imported prefix cannot
  exceed the visible one. Settings retain sound, inspection and playback speed.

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
