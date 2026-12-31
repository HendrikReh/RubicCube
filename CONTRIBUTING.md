# Contributing to RubicCube

Use Rust 1.100.1 with rustfmt and Clippy to match the main checks. The
portable `cube`, `acquisition` and `gameplay` packages support Rust 1.95.0. The macOS app
needs at least 1.97.1 for Bevy 0.20.1, Apple silicon and the Xcode Command
Line Tools. Use Python 3.9 or later for repository checks. The optional
[justfile](justfile) was tested with just 1.43.1.

## Local development

Run `just --list` in the workspace. In a linked checkout use
`just verify-local` or append `-local` to any recipe below. This sets
`CARGO_TARGET_DIR` to the checkout's own `target` even if your shell points
elsewhere. For direct commands run `export CARGO_TARGET_DIR="$PWD/target"`
at the workspace root first. Keep a single owner per worktree. See the
[programme](docs/programme.md#worktrees-and-review) for locations and review.

Run `cargo run --locked` to launch the app. Use the
[script instructions](CLAUDE.md#build--test) for disposable saves and the
[testing guide](docs/testing.md) for controlled frames and visual comparisons.
For gameplay changes, reproduce a failure with a deterministic test before
fixing it. Keep the failing scenario as a regression and update the
[architecture guide](docs/architecture.md) when boundaries change.

| Recipe | Direct command from the workspace root |
| --- | --- |
| `check` | `cargo check --locked --workspace --all-targets` |
| `fmt` | `cargo fmt --all` |
| `fmt-check` | `cargo fmt --all -- --check` |
| `clippy` | `cargo clippy --locked --workspace --all-targets -- -D warnings` then `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` |
| `test` | `cargo test --locked --workspace` then `cargo test --locked --workspace --all-features` |
| `test-engine` | `cargo test --locked -p cube` |
| `test-acquisition` | `cargo test --locked -p acquisition` |
| `test-gameplay` | `cargo test --locked -p gameplay` |
| `test-integration` | `cargo test --locked -p rubiccube` then `cargo test --locked -p rubiccube --all-features` |
| `docs-check` | `python3 -B -m unittest discover -s scripts` then `python3 scripts/check_docs.py` then `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` |
| `verify` | Run `fmt-check`, `check`, `clippy`, `test` and `docs-check` in order |
| `audit` | `cargo audit` |
| `coverage` | `python3 scripts/coverage.py` |
| `bench` | `cargo run --locked --release -p cube --example bench` |
| `bundle` | `scripts/bundle.sh` |

Run `verify` before handoff. Run the other checks separately as appropriate.
Install cargo-audit with `cargo install cargo-audit --version 0.22.1 --locked`.
An audit updates the RustSec database over the network. With a recent copy,
`cargo audit --no-fetch` works offline. See [coverage](docs/testing.md#line-coverage)
for LLVM setup. Run [benchmarks](docs/performance.md) on the quiet local Mac,
away from builds and instrumentation. Bundling replaces `dist/RubicCube.app`
and signs it for local use. [Releases](docs/release.md) describes the signed app.

## Pull requests

The [pull request workflow](.github/workflows/quality.yml) runs the portable
suites on Linux and the full workspace on macOS, with read-only checkout and
no release credentials. To repeat the minimum compiler checks using rustup,
run `cargo +1.95.0 test --locked -p cube -p gameplay -p acquisition` and
`cargo +1.97.1 check --locked -p rubiccube --all-features`. Check the two
application builds with `cargo build --locked -p rubiccube --features script`
and `cargo build --locked --release -p rubiccube`. Hosted checks do not
measure performance or establish minimum macOS compatibility.

Report the change, validation, unrun checks and any user-visible differences.
Include the Beads issue and link follow-up findings. Keep publication,
signing for distribution and release approval separate from local verification.
