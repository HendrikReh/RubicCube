#!/usr/bin/env python3
"""Build, sign, notarise and check the app for a release. See docs/release.md.

    scripts/release.py            the signed ZIP and its checksum, in dist/release
    scripts/release.py --local    the same without Apple, signed for this Mac only
"""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess

import macos_release as mac
import notices

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "dist/RubicCube.app"
OUT = ROOT / "dist/release"
# Names from code that only the features `script` and `profiling` have.
DEVELOPMENT = (b"RUBIC_SCRIPT", b"RUBIC_SAVE")


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def git(*args):
    return output("git", *args)


def check_checkout(version):
    """The app names its commit, so the commit has to have everything that is in it."""
    if git("status", "--porcelain"):
        raise SystemExit("Commit or remove the changes in this checkout first")
    if f"v{version}" not in git("tag", "--points-at", "HEAD").split():
        raise SystemExit(f"The commit needs the tag v{version}")
    if not re.search(rf"^## {re.escape(version)} · \d{{4}}-\d\d-\d\d$", (ROOT / "CHANGELOG.md").read_text(), re.M):
        raise SystemExit(f"CHANGELOG.md has no dated section for {version}")


def check_app(app, version, commit):
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    if info["CFBundleShortVersionString"] != version:
        raise SystemExit("The app has another version than Cargo.toml")
    minimum = info["LSMinimumSystemVersion"]
    if f"minos {minimum}\n" not in output("xcrun", "vtool", "-show-build", app / "Contents/MacOS/RubicCube"):
        raise SystemExit(f"The program was not built for macOS {minimum}")
    binary = (app / "Contents/MacOS/RubicCube").read_bytes()
    if any(name in binary for name in DEVELOPMENT):
        raise SystemExit("The app contains development tools")
    if bytes(Path.home()) in binary:
        raise SystemExit("The app names folders of this Mac")
    if commit.encode() not in binary or f"{commit} with changes".encode() in binary:
        raise SystemExit("The app was not built from this commit")
    for name in ("LICENSE", "THIRD_PARTY_NOTICES.txt"):
        if (app / "Contents/Resources" / name).read_bytes() != (ROOT / name).read_bytes():
            raise SystemExit(f"The app has another {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--local", action="store_true", help="do not contact Apple, and skip the checks of the tag")
    local = parser.parse_args().local
    version = re.search(r'^version = "(.+)"$', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    team = None if local else mac.team_id()
    if not local:
        if not team:
            raise SystemExit(f"Put the Apple Team ID into {mac.TEAM_FILE}")
        check_checkout(version)
    mac.run("python3", ROOT / "scripts/notices.py", "check")
    # The notices are for the libraries of this Rust version.
    cargo = output("rustup", "which", "--toolchain", notices.TOOLCHAIN, "cargo")
    os.environ["PATH"] = f"{Path(cargo).parent}:{os.environ['PATH']}"
    mac.run(ROOT / "scripts/bundle.sh")
    if not local:
        check_app(APP, version, git("rev-parse", "--short", "HEAD"))

    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir(parents=True)
    archive = OUT / f"RubicCube-{version}-macOS-arm64.zip"
    mac.app_zip(APP, archive, team)
    checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
    (OUT / "SHA256SUMS").write_text(f"{checksum}  {archive.name}\n")
    print(f"{archive}\n{checksum}")


if __name__ == "__main__":
    main()
