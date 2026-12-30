//! Exercise startup with a temporary HOME. A subprocess keeps environment
//! changes out of other tests and checks the actual home-directory lookup.

use crate::save::FOLDER;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn check_startup(choose: impl FnOnce(&Path, &Path) -> Option<PathBuf>, expected_chapters: usize) {
    if let Some(home) = std::env::var_os("RUBIC_TEST_HOME") {
        let home = PathBuf::from(home);
        assert_eq!(home.parent(), Some(std::env::temp_dir().as_path()));
        assert!(home.file_name().unwrap().to_string_lossy().starts_with("rubiccube-startup-"));
        assert_eq!(std::env::home_dir().as_ref(), Some(&home));

        let mut save = crate::startup_save();
        let done = gameplay::ChapterId::ALL
            .into_iter()
            .filter(|&id| save.progress.status(gameplay::Unit::Chapter(id)).complete())
            .count();
        assert_eq!(done, expected_chapters);
        save.settings.inspection = true;
        save.store();
        fs::write(home.join("started"), b"").unwrap();
        return;
    }

    let home = std::env::temp_dir().join(format!("rubiccube-startup-{}", fastrand::u64(..)));
    fs::create_dir(&home).unwrap();
    let folder = home.join(FOLDER);
    fs::create_dir_all(&folder).unwrap();
    let personal = folder.join("save.json");
    let fixture = home.join("fixture.json");
    let fresh = include_bytes!("../../../art/screenshots/fresh.json");
    let scores = include_bytes!("../../../art/screenshots/scores.json");
    fs::write(&fixture, scores).unwrap();
    if cfg!(feature = "script") {
        fs::write(&personal, b"{ damaged").unwrap();
    } else {
        fs::write(&personal, fresh).unwrap();
    }

    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .arg("--exact")
        .arg(std::thread::current().name().unwrap())
        .env("HOME", &home)
        .env("RUBIC_TEST_HOME", &home)
        .env_remove("RUBIC_SAVE");
    let selected = choose(&personal, &fixture);
    if let Some(path) = &selected {
        child.env("RUBIC_SAVE", path);
    }
    let protected = selected.filter(|path| *path != fixture);
    let read_protected = || protected.as_ref().and_then(|path| fs::read(path).ok());
    let before = read_protected();
    let output = child.output().unwrap();
    let started = home.join("started").exists();
    let intact = read_protected() == before;
    let original = fs::read(&personal).ok();
    let file_count = fs::read_dir(&folder).unwrap().count();
    let after = fs::read(&fixture).unwrap();
    fs::remove_dir_all(&home).unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(started, "child did not exercise startup");
    if cfg!(feature = "script") {
        assert!(intact);
        assert_eq!(original.as_deref(), Some(b"{ damaged".as_slice()));
        assert_eq!(file_count, 1, "the personal folder acquired a lock or recovery file");
        assert_eq!(after != scores, expected_chapters == 4);
        let fixture: serde_json::Value = serde_json::from_slice(&after).unwrap();
        assert_eq!(fixture["settings"]["inspection"], expected_chapters == 4);
    } else {
        assert_ne!(original.unwrap(), fresh);
        assert_eq!(after, scores);
    }
}

#[test]
fn explicit_override() {
    check_startup(
        |_, fixture| Some(fixture.to_owned()),
        if cfg!(feature = "script") { 4 } else { 0 },
    );
}

#[cfg(feature = "script")]
#[test]
fn omitted_override() {
    check_startup(|_, _| None, 0);
}

#[cfg(feature = "script")]
#[test]
fn personal_override() {
    check_startup(|personal, _| Some(personal.to_owned()), 0);
}

#[cfg(all(unix, feature = "script"))]
#[test]
fn linked_override() {
    check_startup(
        |personal, fixture| {
            let link = fixture.with_file_name("link.json");
            std::os::unix::fs::symlink(personal, &link).unwrap();
            Some(link)
        },
        0,
    );
}

#[cfg(all(unix, feature = "script"))]
#[test]
fn linked_folder_override() {
    check_startup(
        |personal, fixture| {
            let link = fixture.with_file_name("linked");
            std::os::unix::fs::symlink(personal.parent().unwrap(), &link).unwrap();
            Some(link.join("save.json.lock"))
        },
        0,
    );
}

#[cfg(all(unix, feature = "script"))]
#[test]
fn hard_link_override() {
    check_startup(
        |personal, fixture| {
            let link = fixture.with_file_name("linked.json");
            fs::hard_link(personal, &link).unwrap();
            Some(link)
        },
        0,
    );
}

#[cfg(all(unix, feature = "script"))]
#[test]
fn relocated_personal_directory() {
    check_startup(
        |personal, fixture| {
            let moved = fixture.with_file_name("relocated");
            fs::rename(personal.parent().unwrap(), &moved).unwrap();
            std::os::unix::fs::symlink(&moved, personal.parent().unwrap()).unwrap();
            Some(moved.join("save.json"))
        },
        0,
    );
}
