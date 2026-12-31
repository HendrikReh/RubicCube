#!/usr/bin/env python3
"""Measure line coverage from the ordinary test suites. No network service required."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SUITES = {
    "portable": ["-p", "cube", "-p", "gameplay", "-p", "acquisition", "--lib", "--tests"],
    "persistence": ["-p", "rubiccube", "--bin", "rubiccube"],
}
# A passing package with a removed, renamed or ignored regression merits review.
REQUIRED = {
    "portable": {"transition_matrix", "generated_transitions", "physical_transition_matrix",
                 "scheme_inventory_and_locked_centres"},
    "persistence": {
        "game::tests::tutorial::queued_turns_in_one_frame_complete_the_chapter_once",
        "game::tests::tutorial::demonstrations_require_a_turn_to_show",
        "game::tests::setup::interrupted_mix_never_qualifies_for_the_board",
        "game::tests::solving::orbit_during_search_keeps_both_solutions_in_frame",
        "game::tests::solving::hints_stay_disqualifying_until_a_new_setup",
        "game::tests::setup::replacing_a_pending_setup_discards_its_result",
        "game::tests::undo::repeated_undo_reserves_queued_active_and_committed_turns_in_order",
        "save::tests::read_error_disables_saving_even_if_the_path_becomes_writable",
    },
}


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def llvm_tools():
    info = dict(line.split(": ", 1) for line in output("rustc", "-vV").splitlines()[1:])
    major = info["LLVM version"].split(".")[0]
    sysroot = Path(output("rustc", "--print", "sysroot"))
    for directory in (
        sysroot / "lib/rustlib" / info["host"] / "bin",
        Path(f"/opt/homebrew/opt/llvm@{major}/bin"),
        Path(shutil.which("llvm-cov") or "/missing/llvm-cov").parent,
    ):
        tools = [directory / name for name in ("llvm-cov", "llvm-profdata")]
        if all(tool.is_file() and f"LLVM version {major}." in output(tool, "--version")
               for tool in tools):
            return tools
    raise SystemExit(f"Install LLVM {major} tools for this compiler (rustup component add llvm-tools-preview)")


def run_tests(scope, work):
    env = dict(os.environ, RUSTC_WORKSPACE_WRAPPER=str(ROOT / "scripts/coverage-rustc.sh"),
               LLVM_PROFILE_FILE=str(work / "%m-%p.profraw"))
    for key in ("RUBIC_SESSION_TRACE", "RUBIC_SESSION_SEED"):
        env.pop(key, None)
    cmd = ["cargo", "test", "--locked", "--message-format=json-render-diagnostics",
           *SUITES[scope], "--", "--format", "pretty"]
    binaries = []
    missing = REQUIRED[scope].copy()
    with subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True, env=env) as cargo:
        for line in cargo.stdout:
            if line.startswith("{"):
                item = json.loads(line)
                if (item.get("reason") == "compiler-artifact" and item["profile"]["test"]
                        and item["executable"]):
                    binaries.append(item["executable"])
            else:
                print(line, end="")
                if match := re.fullmatch(r"test (\S+) \.\.\. ok", line.strip()):
                    missing.discard(match[1])
    if cargo.returncode:
        raise SystemExit(cargo.returncode)
    if missing:
        raise SystemExit(f"Required tests did not pass: {sorted(missing)}")
    if not binaries:
        raise SystemExit("No test executables reported by Cargo")
    return binaries


def covered_lines(lcov, scope):
    groups = {"cube": {}, "gameplay": {}, "acquisition": {}} if scope == "portable" else {"persistence": {}}
    for record in lcov.split("end_of_record"):
        source = re.search(r"^SF:(.*)$", record, re.M)
        if not source:
            continue
        path = Path(source[1]).resolve()
        if path.parent == ROOT / "crates/app/src/save" or path == ROOT / "crates/app/src/save.rs":
            if path.name == "regression.rs" or scope != "persistence":
                continue
            group = "persistence"
        elif scope == "portable" and path.is_relative_to(ROOT / "crates/cube/src"):
            group = "cube"
        elif scope == "portable" and path.is_relative_to(ROOT / "crates/acquisition/src"):
            group = "acquisition"
        elif scope == "portable" and path.is_relative_to(ROOT / "crates/gameplay/src"):
            group = "gameplay"
        else:
            continue

        # Top-level unit tests use unindented closing braces in rustfmt output.
        lines = {}
        in_test = False
        for n, line in enumerate(path.read_text().splitlines(), 1):
            if line in ("mod tests {", "#[test]"):
                in_test = True
            if not in_test:
                lines[n] = None
            if line == "}":
                in_test = False
        counts = [int(hits) for n, hits in re.findall(r"^DA:(\d+),(\d+)", record, re.M)
                  if int(n) in lines]
        if counts:
            groups[group][str(path.relative_to(ROOT))] = {
                "covered": sum(hits > 0 for hits in counts), "lines": len(counts),
            }
    for group, files in groups.items():
        if not files:
            raise SystemExit(f"No instrumented lines found in {group}")
    return groups


def measure(scope, directory, cov, profdata):
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        work = Path(tmp)
        binaries = run_tests(scope, work)
        profile = work / "merged.profdata"
        subprocess.run([profdata, "merge", "-sparse", "-o", profile, *work.glob("*.profraw")], check=True)
        lcov = output(cov, "export", "--format=lcov", f"-instr-profile={profile}", binaries[0],
                      *(f"-object={path}" for path in binaries[1:]))
        groups = covered_lines(lcov, scope)
    for name, files in groups.items():
        hits = sum(file["covered"] for file in files.values())
        total = sum(file["lines"] for file in files.values())
        print(f"{name}: {hits}/{total} lines ({hits / total:.2%}, goal 90%)")
    report = directory / f"{scope}.json"
    report.write_text(json.dumps(groups, indent=2, sort_keys=True) + "\n")
    print(f"Per-file coverage in {report}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", nargs="?", choices=[*SUITES, "all"], default="all")
    args = parser.parse_args()
    os.chdir(ROOT)
    directory = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "coverage"
    directory.mkdir(exist_ok=True, parents=True)
    tools = llvm_tools()
    for suite in SUITES if args.scope == "all" else [args.scope]:
        measure(suite, directory, *tools)
