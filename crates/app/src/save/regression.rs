use super::tests::{entry, with_save_file};
use super::*;
use std::fs;
use std::path::PathBuf;

#[test]
fn unknown_versions_never_become_defaults_on_disk() {
    for original in [r#"{"version":5,"new_data":true}"#, r#"{"version":999,"chapters":2}"#] {
        with_save_file(|path| {
            fs::write(path, original).unwrap();
            let mut save = Save::load_from(path);
            save.record("random", entry(4.0));
            assert_eq!(fs::read(path).unwrap(), original.as_bytes());
        });
    }
}

#[test]
fn migration_preserves_a_legacy_snapshot() {
    with_save_file(|path| {
        let bytes = include_bytes!("fixtures/legacy.json");
        fs::write(path, bytes).unwrap();
        let mut save = Save::load_from(path);
        assert_eq!(save.earlier_chapters, 4);
        assert_eq!(fs::read(path).unwrap(), bytes.as_slice());
        save.record("random", entry(7.5));
        let json: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(json["version"], 4);
        assert_eq!(json["tutorial"]["legacy_prefix"], 4);
        assert_eq!(json["scores"]["legacy"]["random"]["computer"][0]["solver"], "Shortest");
        assert_eq!(
            json["scores"]["verified"]["random"]["recent"][0]["elapsed_ns"],
            7_500_000_000u64
        );
    });
}

#[test]
fn stale_writer_cannot_replace_another_sessions_changes() {
    with_save_file(|path| {
        let mut first = Save::load_from(path);
        let mut second = Save::load_from(path);
        first.record("random", entry(1.0));
        let original = fs::read(path).unwrap();
        second.record("random", entry(2.0));
        assert_eq!(fs::read(path).unwrap(), original);
    });
}

#[test]
fn external_edits_are_preserved() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        let external = br#"{"version":42}"#;
        fs::write(path, external).unwrap();
        save.record("random", entry(1.0));
        assert_eq!(fs::read(path).unwrap(), external);
    });
}

#[test]
fn successive_writes_keep_two_previous_generations() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        for n in 1..=4 {
            save.record("random", entry(n as f32));
        }
        let mut lengths: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter(|file| file.file_name().unwrap().to_string_lossy().contains(".backup-"))
            .map(|file| Save::load_from(&file).boards["random"].recent().len())
            .collect();
        lengths.sort();
        assert_eq!(lengths, [2, 3]);
    });
}

#[test]
fn process_lock_survives_replacement_and_releases_on_exit() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    const CHILD: &str = "RUBICCUBE_LOCK_TEST";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut save = Save::load_from(Path::new(&path));
        assert!(save.writer.is_some());
        save.record("random", entry(4.0));
        println!("locked");
        std::io::stdin().read_line(&mut String::new()).unwrap();
        drop(save);
        return;
    }
    for abrupt in [false, true] {
        with_save_file(|path| {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "save::regression::process_lock_survives_replacement_and_releases_on_exit",
                    "--nocapture",
                ])
                .env(CHILD, path)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let stdout = BufReader::new(child.stdout.take().unwrap());
            let mut lines = stdout.lines();
            assert!(lines.any(|line| line.unwrap().ends_with("locked")));
            let original = fs::read(path).unwrap();
            let mut second = Save::load_from(path);
            assert_eq!(second.status, Status::ReadOnly(Problem::Locked));
            assert_eq!(second.boards["random"].recent(), [entry(4.0)]);
            second.record("random", entry(9.0));
            assert!(Save::load_from(&path.with_extension("other")).writer.is_some());
            if abrupt {
                child.kill().unwrap();
            } else {
                drop(child.stdin.take());
            }
            let status = child.wait().unwrap();
            drop(lines);
            assert_eq!(status.success(), !abrupt);
            second.record("random", entry(3.0));
            assert_eq!(fs::read(path).unwrap(), original);
            assert!(Save::load_from(path).writer.is_some());
        });
    }
}

#[test]
fn a_reader_never_recovers_a_damaged_file_or_becomes_a_writer() {
    with_save_file(|path| {
        let writer = Save::load_from(path);
        fs::write(path, b"{damaged").unwrap();
        let mut reader = Save::load_from(path);
        drop(writer);
        reader.record("random", entry(4.0));
        assert_eq!(fs::read(path).unwrap(), b"{damaged");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 2);
    });
}

fn snapshot(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|file| {
            let p = file.unwrap().path();
            let data = fs::read(&p).unwrap();
            (p, data)
        })
        .collect()
}

#[test]
fn failed_save_never_advances_backups_or_discards_changes() {
    use storage::{FAIL, Point};
    for point in [Point::Write, Point::Validation, Point::Backup, Point::Rename] {
        with_save_file(|path| {
            let mut save = Save::load_from(path);
            for n in 1..=3 {
                save.record("random", entry(n as f32));
            }
            let before = snapshot(path);
            FAIL.set(Some(point));
            save.record("random", entry(4.0));
            assert_eq!(save.status, Status::Failed, "{point:?}");
            assert_eq!(save.boards["random"].recent().len(), 4);
            assert_eq!(snapshot(path), before);
        });
    }
}

#[test]
fn recovery_skips_bad_backups_and_keeps_each_damaged_input() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        for n in 1..=3 {
            save.record("random", entry(n as f32));
        }
        drop(save);
        let bad = path.with_file_name("save.json.backup-00000000000000000002");
        fs::write(&bad, b"{bad backup").unwrap();
        for damage in ["{bad one", "{bad two"] {
            fs::write(path, damage).unwrap();
            let recovered = Save::load_from(path);
            assert_eq!(recovered.status, Status::Restored);
            assert_eq!(recovered.boards["random"].recent(), [entry(1.0)]);
        }
        let mut recovered = Save::load_from(path);
        assert_eq!(recovered.status, Status::Restored);
        recovered.record("random", entry(8.0));
        assert_eq!(fs::read(&bad).unwrap(), b"{bad backup");
        let files = snapshot(path);
        for damage in ["{bad one", "{bad two"] {
            assert!(files.values().any(|bytes| bytes == damage.as_bytes()));
        }
        assert_eq!(Save::load_from(path).boards["random"].recent(), [entry(1.0), entry(8.0)]);
    });
}

#[test]
fn changed_lock_or_linked_file_is_never_followed() {
    use std::os::unix::fs::symlink;
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        let lock = path.with_file_name("save.json.lock");
        fs::remove_file(&lock).unwrap();
        let other = path.with_file_name("original");
        fs::write(&other, b"keep").unwrap();
        symlink(&other, &lock).unwrap();
        save.record("random", entry(1.0));
        assert_eq!(save.status, Status::ReadOnly(Problem::Changed));
        assert!(Save::load_from(path).writer.is_none());
        fs::remove_file(&lock).unwrap();
        symlink(&other, path).unwrap();
        assert!(Save::load_from(path).writer.is_none());
        assert_eq!(fs::read(&other).unwrap(), b"keep");
    });
}

#[test]
fn migrated_progress_and_history_are_stable_across_reloads() {
    with_save_file(|path| {
        let bytes = include_bytes!("fixtures/legacy.json");
        fs::write(path, bytes).unwrap();
        let mut save = Save::load_from(path);
        assert!(save.boards.is_empty());
        assert_eq!(save.legacy["tetris"].human[0].at, 1797076800);
        assert_eq!(save.legacy["random"].recent.len(), 15);
        save.settings = Settings { sound: false, inspection: true, speed: Speed::Fast };
        save.earlier_chapters = 6;
        save.record("tetris", entry(15.75));
        drop(save);
        assert_eq!(
            fs::read(path.with_file_name("save.json.backup-00000000000000000001")).unwrap(),
            bytes.as_slice()
        );
        let migrated = fs::read(path).unwrap();
        for _ in 0..2 {
            let mut again = Save::load_from(path);
            assert_eq!(
                again.settings,
                Settings { sound: false, inspection: true, speed: Speed::Fast }
            );
            assert_eq!((again.legacy_chapters, again.earlier_chapters), (4, 6));
            assert_eq!(again.legacy["random"].computer[0].solver, Solver::Shortest);
            assert_eq!(again.legacy["random"].recent.len(), 15);
            assert_eq!(again.boards["tetris"].recent(), [entry(15.75)]);
            again.store();
            assert_eq!(fs::read(path).unwrap(), migrated);
        }
    });
}

#[test]
fn invalid_data_is_rejected_before_it_can_reach_a_board() {
    let old = include_bytes!("fixtures/legacy.json");
    for (pointer, value) in [
        ("/chapters", serde_json::json!(11)),
        ("/boards/random/recent", serde_json::json!(vec![1.0; 101])),
        ("/boards/random/recent/0", serde_json::json!(-1)),
        ("/boards/random/human/0/solver", serde_json::json!("Shortest")),
        ("/boards/random/human/0/seconds", serde_json::json!(200.0)),
        ("/boards/random/human/0/at", serde_json::json!(u64::MAX)),
        ("/boards/random/computer/0/seconds", serde_json::json!(0.0)),
        ("/boards/random/computer/0/moves", serde_json::json!(-2)),
    ] {
        let mut v: serde_json::Value = serde_json::from_slice(old).unwrap();
        *v.pointer_mut(pointer).unwrap() = value;
        assert_eq!(
            codec::decode(&serde_json::to_vec(&v).unwrap()).unwrap_err(),
            Problem::Damaged,
            "{pointer}"
        );
    }
    for bytes in [
        r#"{"boards":{"unknown":{}}}"#,
        r#"{"version":2}"#,
        r#"{"scores":{}}"#,
        r#"{"chapters":-1}"#,
    ] {
        assert_eq!(codec::decode(bytes.as_bytes()).unwrap_err(), Problem::Damaged);
    }
    let mut invalid = Save::default();
    invalid.legacy.entry("random".into()).or_default().recent.push(f32::NAN);
    assert_eq!(codec::encode(&invalid).unwrap_err(), Problem::Write);
}

#[test]
fn unchanged_writes_and_interrupted_rotations_preserve_distinct_generations() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        for n in 1..=3 {
            save.record("random", entry(n as f32));
        }
        let before = snapshot(path);
        save.store();
        assert_eq!(snapshot(path), before);
    });
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        for n in 1..=3 {
            save.record("random", entry(n as f32));
        }
        let previous = fs::read(path).unwrap();
        let older = fs::read(path.with_file_name("save.json.backup-00000000000000000002")).unwrap();
        fs::write(path.with_file_name("save.json.backup-00000000000000000003"), &previous).unwrap();
        save.record("random", entry(4.0));
        let files = snapshot(path);
        assert!(files.values().any(|b| *b == older));
        assert_eq!(files.values().filter(|b| **b == previous).count(), 1);
    });
}

#[test]
fn duplicate_boards_and_non_object_roots_cannot_erase_history() {
    for raw in [
        r#"{"boards":{"random":{"recent":[9.0]},"random":{}}}"#,
        "[]",
        r#"{"version":2,"settings":{},"scores":{"legacy":{},"current":{"tetris":{},"tetris":{}}},"tutorial":{"visible_prefix":0,"legacy_prefix":0}}"#,
    ] {
        assert!(codec::decode(raw.as_bytes()).is_err());
    }
}

#[test]
fn invalid_live_scores_do_not_block_later_saves() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        assert_eq!(save.record("random", entry(0.0)), None);
        assert_eq!(save.record("unknown", entry(1.0)), None);
        save.settings.inspection = true;
        save.store();
        assert!(Save::load_from(path).settings.inspection);
    });
}

#[test]
fn read_only_instances_can_see_a_restored_board() {
    with_save_file(|path| {
        let mut save = Save::load_from(path);
        save.record("random", entry(1.0));
        save.record("random", entry(2.0));
        drop(save);
        fs::write(path, b"{bad").unwrap();
        let writer = Save::load_from(path);
        assert_eq!(writer.status, Status::Restored);
        let before = snapshot(path);
        let reader = Save::load_from(path);
        assert_eq!(reader.status, Status::ReadOnly(Problem::Locked));
        assert_eq!(reader.boards["random"].recent(), [entry(1.0)]);
        assert_eq!(snapshot(path), before);
    });
}

#[test]
fn explicit_retry_saves_all_changes_once_and_rechecks_ownership() {
    for external in [false, true] {
        with_save_file(|path| {
            let mut save = Save::load_from(path);
            storage::FAIL.set(Some(storage::Point::Write));
            save.record("random", entry(4.0));
            assert_eq!(save.status, Status::Failed);
            save.settings.inspection = true;
            save.store();
            assert!(save.unsaved);
            assert!(!path.exists());
            if external {
                fs::write(path, b"keep").unwrap();
            }
            save.retry();
            if external {
                assert!(save.unsaved);
                assert_eq!(save.status, Status::ReadOnly(Problem::Changed));
                save.retry();
                assert_eq!(fs::read(path).unwrap(), b"keep");
            } else {
                assert_eq!(save.status, Status::Ready);
                assert!(!save.unsaved);
                let restored = Save::load_from(path);
                assert!(restored.settings.inspection);
                assert_eq!(restored.boards["random"].recent(), [entry(4.0)]);
            }
        });
    }
}

#[test]
#[ignore = "runs 1,000 synced writes in an isolated folder"]
fn thousand_save_cycles() {
    with_save_file(|path| {
        for n in 1..=1000 {
            let mut save = Save::load_from(path);
            assert_eq!(save.status, Status::Ready);
            if n > 1 {
                assert_eq!(save.boards["random"].recent().last(), Some(&entry((n - 1) as f32)));
            }
            save.record("random", entry(n as f32));
            assert_eq!(save.status, Status::Ready);
            assert!(!save.unsaved);
        }
        let files = snapshot(path);
        assert_eq!(files.len(), 4, "primary, lock and two backups");
        let mut last: Vec<_> = files
            .values()
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| {
                codec::decode(bytes).unwrap().boards["random"]
                    .recent()
                    .last()
                    .unwrap()
                    .elapsed
                    .as_secs()
            })
            .collect();
        last.sort();
        assert_eq!(last, [998, 999, 1000]);
    });
}

#[test]
fn oversized_input_stays_in_place() {
    with_save_file(|path| {
        let bytes = vec![b' '; 4 * 1024 * 1024 + 1];
        fs::write(path, &bytes).unwrap();
        let mut save = Save::load_from(path);
        assert_eq!(save.status, Status::ReadOnly(Problem::Unreadable));
        save.record("random", entry(4.0));
        save.retry();
        assert!(save.unsaved);
        assert_eq!(fs::read(path).unwrap(), bytes);
    });
}

#[test]
fn older_bests_outlive_the_thousand_most_recent_human_solves() {
    with_save_file(|path| {
        let mut save = Save::default();
        for n in 1..=1_001 {
            save.record("random", entry(n as f32));
        }
        fs::write(path, codec::encode(&save).unwrap()).unwrap();
        let reloaded = Save::load_from(path);
        let board = reloaded.board("random").unwrap();
        assert_eq!(board.recent().len(), 1_000);
        assert_eq!(board.recent()[0], entry(2.0));
        assert_eq!(board.recent().last(), Some(&entry(1_001.0)));
        assert_eq!(board.human().len(), 10);
        assert_eq!(board.human()[0], entry(1.0));
    });
}

#[test]
fn version_two_current_scores_are_never_verified_retroactively() {
    let save = codec::decode(include_bytes!("fixtures/version2.json")).unwrap();
    assert!(save.boards.is_empty());
}

#[test]
fn exact_measurements_and_both_earlier_groups_survive_two_reloads() {
    use gameplay::{BoardId, ComputerTimes, Method, PaceClass};
    use std::time::Duration;
    with_save_file(|path| {
        let mut old: serde_json::Value =
            serde_json::from_slice(include_bytes!("fixtures/version2.json")).unwrap();
        old["scores"]["legacy"] = old["scores"]["current"].clone();
        let original = serde_json::to_vec(&old).unwrap();
        fs::write(path, &original).unwrap();
        let mut save = Save::load_from(path);
        assert_eq!(fs::read(path).unwrap(), original);
        assert!(save.boards.is_empty());
        let human = Completion {
            board: Some(BoardId::RANDOM),
            method: None,
            elapsed: Duration::from_nanos(10_009_999_999),
            moves: 51,
        };
        save.record_completion(human, None, 200);
        save.record_completion(
            Completion { elapsed: human.elapsed - Duration::from_nanos(1), ..human },
            None,
            201,
        );
        for method in [Method::Shortest, Method::LayerByLayer] {
            for speed in [PaceClass::Fast, PaceClass::Normal, PaceClass::Slow, PaceClass::Mixed] {
                let search = Duration::from_nanos(12_456_789);
                let times = ComputerTimes { speed, search, playback: human.elapsed - search };
                let rank = save.record_completion(
                    Completion { method: Some(method), ..human },
                    Some(times),
                    300,
                );
                assert_eq!(rank, (speed != PaceClass::Mixed).then_some(1));
            }
        }
        let board = save.boards["random"].clone();
        assert_eq!(board.computer().len(), 8);
        assert_eq!(board.human()[0].at, 201);
        assert_eq!(format_elapsed(board.human()[0].elapsed), "10.00");
        drop(save);
        for _ in 0..2 {
            let mut save = Save::load_from(path);
            assert_eq!(save.status, Status::Ready);
            assert_eq!(save.boards["random"], board);
            assert_eq!(save.previous["random"].human[0].seconds, 121.3);
            assert_eq!(save.legacy["random"].recent.len(), 15);
            save.store();
            assert_eq!(save.status, Status::Ready);
        }
    });
}

#[test]
fn malformed_verified_results_are_rejected_before_publication() {
    let source = include_bytes!("../../../../art/screenshots/scores.json");
    let original = codec::decode(source).unwrap();
    assert_eq!(original.boards["random"].computer().len(), 5);
    for (field, invalid) in [
        ("result/elapsed_ns", serde_json::json!(0)),
        ("result/moves", serde_json::json!(0)),
        ("search_ns", serde_json::json!(u64::MAX)),
        ("playback_ns", serde_json::json!(0)),
        ("speed", serde_json::json!("Unknown")),
        ("method", serde_json::json!("Human")),
        ("solved", serde_json::json!(false)),
    ] {
        let mut doc: serde_json::Value = serde_json::from_slice(source).unwrap();
        *doc.pointer_mut(&format!("/scores/verified/random/computer/0/{field}")).unwrap() = invalid;
        assert_eq!(
            codec::decode(&serde_json::to_vec(&doc).unwrap()).unwrap_err(),
            Problem::Damaged,
            "{field}"
        );
    }
}

#[test]
fn task_and_practice_records_survive_restart_without_promoting_old_marks() {
    use cube::method::Stage;
    use gameplay::{Achievement, ChapterId, Unit};
    with_save_file(|path| {
        let old = include_bytes!("fixtures/version3.json");
        fs::write(path, old).unwrap();
        let mut save = Save::load_from(path);
        let id = ChapterId::ReadTheMoves;
        let step = id.lesson().unwrap().tasks[1].id;
        assert_eq!(save.earlier_chapters, 4);
        assert_eq!(save.progress, gameplay::Progress::default());
        save.progress.record(Unit::Chapter(id), Achievement::Task { step, assisted: true });
        save.progress.record(Unit::Practice(Stage::WhiteCross), Achievement::Independent);
        save.progress.record(Unit::Chapter(ChapterId::FirstSequence), Achievement::Assisted);
        let expected = save.progress;
        assert_eq!(fs::read(path).unwrap(), old);
        save.store();
        drop(save);
        for _ in 0..2 {
            let mut save = Save::load_from(path);
            assert_eq!(save.progress, expected);
            assert_eq!(save.earlier_chapters, 4);
            assert_eq!(
                save.progress.status(Unit::Chapter(ChapterId::for_stage(Stage::WhiteCross))),
                Achievement::Available
            );
            assert_eq!(save.boards["random"].human().len(), 10);
            save.store();
        }
    });
}

#[test]
fn invalid_progress_fails_closed() {
    let save = Save::default();
    let mut doc: serde_json::Value =
        serde_json::from_slice(&codec::encode(&save).unwrap()).unwrap();
    for entries in [
        r#"[{"kind":"Chapter","key":"unknown","achievement":"Independent"}]"#,
        r#"[{"kind":"Practice","key":"read-the-moves","achievement":"Independent"}]"#,
        r#"[{"kind":"Chapter","key":"first-sequence","achievement":"Started"}]"#,
        r#"[{"kind":"Chapter","key":"first-sequence","achievement":{"Task":{"step":"look-around","assisted":false}}}]"#,
        r#"[{"kind":"Chapter","key":"white-cross","achievement":"Independent"},{"kind":"Chapter","key":"white-cross","achievement":"Assisted"}]"#,
    ] {
        doc["tutorial"]["records"] = serde_json::from_str(entries).unwrap();
        assert_eq!(
            codec::decode(&serde_json::to_vec(&doc).unwrap()).unwrap_err(),
            Problem::Damaged
        );
    }
}
