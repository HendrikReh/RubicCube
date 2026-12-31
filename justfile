# Regular recipes honour Cargo's target directory. Local recipes always isolate it.
local := justfile_directory() / 'target'

default:
    @just --list

check:
    cargo check --locked --workspace --all-targets

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

clippy:
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
    cargo test --locked --workspace
    cargo test --locked --workspace --all-features

test-engine:
    cargo test --locked -p cube

test-acquisition:
    cargo test --locked -p acquisition

test-gameplay:
    cargo test --locked -p gameplay

test-integration:
    cargo test --locked -p rubiccube
    cargo test --locked -p rubiccube --all-features

audit:
    cargo audit

bench:
    cargo run --locked --release -p cube --example bench

docs-check:
    python3 -B -m unittest discover -s scripts
    python3 scripts/check_docs.py
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps

bundle:
    scripts/bundle.sh

coverage scope="all":
    python3 scripts/coverage.py {{quote(scope)}}

# Routine correctness checks only. Run audit, coverage, bench and bundle separately.
verify: fmt-check check clippy test docs-check

[group('local')]
check-local:
    CARGO_TARGET_DIR={{quote(local)}} just check

[group('local')]
fmt-local:
    CARGO_TARGET_DIR={{quote(local)}} just fmt

[group('local')]
fmt-check-local:
    CARGO_TARGET_DIR={{quote(local)}} just fmt-check

[group('local')]
clippy-local:
    CARGO_TARGET_DIR={{quote(local)}} just clippy

[group('local')]
test-local:
    CARGO_TARGET_DIR={{quote(local)}} just test

[group('local')]
test-engine-local:
    CARGO_TARGET_DIR={{quote(local)}} just test-engine

[group('local')]
test-acquisition-local:
    CARGO_TARGET_DIR={{quote(local)}} just test-acquisition

[group('local')]
test-gameplay-local:
    CARGO_TARGET_DIR={{quote(local)}} just test-gameplay

[group('local')]
test-integration-local:
    CARGO_TARGET_DIR={{quote(local)}} just test-integration

[group('local')]
audit-local:
    CARGO_TARGET_DIR={{quote(local)}} just audit

[group('local')]
bench-local:
    CARGO_TARGET_DIR={{quote(local)}} just bench

[group('local')]
docs-check-local:
    CARGO_TARGET_DIR={{quote(local)}} just docs-check

[group('local')]
bundle-local:
    CARGO_TARGET_DIR={{quote(local)}} just bundle

[group('local')]
coverage-local scope="all":
    CARGO_TARGET_DIR={{quote(local)}} just coverage {{quote(scope)}}

[group('local')]
verify-local:
    CARGO_TARGET_DIR={{quote(local)}} just verify
