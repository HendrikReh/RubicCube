//! Tells the About dialog what this build was made from.

use std::path::Path;
use std::process::Command;

fn main() {
    let root = Path::new("../..");
    let manifest = root.join("Cargo.toml");
    let lock = root.join("Cargo.lock");
    // Commits show up in the log; the sources decide whether there are changes
    // that are not in a commit.
    // In a linked worktree the log is not in ".git".
    let git_log = output("git", &["rev-parse", "--git-path", "logs/HEAD"]).unwrap_or_default();
    // The app and every crate of ours in it.
    let sources = [".", "../acquisition", "../cube", "../gameplay"];
    for path in [&manifest, &lock, Path::new(&git_log)].into_iter().chain(sources.map(Path::new)) {
        if path.exists() {
            println!("cargo::rerun-if-changed={}", path.display());
        }
    }

    let rustc = std::env::var("RUSTC").expect("set by Cargo");
    // "rustc 1.95.0 (hash date)"
    let rust = output(&rustc, &["--version"])
        .and_then(|v| v.split_whitespace().nth(1).map(str::to_owned))
        .expect("rustc knows its version");
    println!("cargo::rustc-env=RUST_VERSION={rust}");

    println!("cargo::rustc-env=BEVY_VERSION={}", quoted(&lock, "name = \"bevy\"\nversion = "));
    println!("cargo::rustc-env=COPYRIGHT={}", quoted(&manifest, "\ncopyright = "));
    println!("cargo::rustc-env=TERMS={}", quoted(&manifest, "\nterms = "));
    println!("cargo::rustc-env=THANKS={}", quoted(&manifest, "\nthanks = "));

    // Empty when built from a copy without its history.
    let commit = output("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    // Without a lock, so as not to get in the way of a commit.
    let status = ["--no-optional-locks", "status", "--porcelain", "--"];
    let files = [&status[..], &sources, &["../../Cargo.toml", "../../Cargo.lock"]].concat();
    let changed = output("git", &files).is_some_and(|files| !files.is_empty());
    let build = if changed { format!("{commit} with changes") } else { commit };
    println!("cargo::rustc-env=BUILD={build}");
}

/// The string in quotes after the first `key` in a file.
fn quoted(file: &Path, key: &str) -> String {
    let text = std::fs::read_to_string(file).expect("the file can be read");
    text.split_once(key)
        .and_then(|(_, rest)| rest.strip_prefix('"')?.split_once('"'))
        .unwrap_or_else(|| panic!("no {key:?} in {}", file.display()))
        .0
        .to_owned()
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}
