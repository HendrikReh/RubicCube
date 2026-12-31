#!/usr/bin/env python3
"""Capture or compare RubicCube reference frames. Requires ImageMagick 7."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

FIXTURES = Path(__file__).resolve().parents[1] / "art/screenshots"
SUITES = ("reference", "playback", "tutorial", "my-cube", "my-cube-solve")
SCALES = (1, 2)
# Allow rounding by one level in an 8-bit channel, even at antialiased edges.
MAX_DELTA = 1


def expected_frames(steps):
    names = {}
    size = (1280, 820)
    for line in steps.read_text().splitlines():
        words = line.split()
        if words and words[0] == "size":
            size = int(words[1]), int(words[2])
        if words and words[0] == "shot":
            if len(words) != 2 or not re.fullmatch(r"[\w.-]+\.png", words[1]):
                raise ValueError(f"expected a plain PNG name in {line!r}")
            if words[1] in names:
                raise ValueError(f"duplicate screenshot in {steps}: {words[1]}")
            names[words[1]] = size
    if not names:
        raise ValueError(f"{steps} must request screenshots")
    frames = {}
    for scale in SCALES:
        for name, (w, h) in names.items():
            frames[Path(f"{scale}x") / name] = f"PNG {w * scale}x{h * scale}"
    return frames


def validate(folder, frames):
    found = {p.relative_to(folder) for p in folder.rglob("*") if p.suffix in (".png", ".webp")}
    if found != frames.keys():
        raise ValueError(f"{folder}: missing {frames.keys() - found}, extra {found - frames.keys()}")
    for path, expected in frames.items():
        actual = subprocess.check_output(
            ["magick", "identify", "-ping", "-format", "%m %wx%h", folder / path], text=True
        )
        if actual != expected:
            raise ValueError(f"{folder / path}: expected {expected}, got {actual}")


def capture(app, out, steps):
    frames = expected_frames(steps)
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise ValueError(f"choose an empty capture directory: {out}")
    for scale in SCALES:
        folder = out / f"{scale}x"
        folder.mkdir()
        with tempfile.TemporaryDirectory() as home:
            save = shutil.copyfile(FIXTURES / "scores.json", Path(home) / "save.json")
            env = dict(os.environ, HOME=home, CFFIXED_USER_HOME=home,
                       RUBIC_SAVE=str(save), RUBIC_SCRIPT=str(steps), RUBIC_SCALE=str(scale))
            subprocess.run([app.resolve()], cwd=folder, env=env, check=True, timeout=300)
    validate(out, frames)


def compare(first, second, steps):
    frames = expected_frames(steps)
    # The committed references are lossless WebP. Live captures stay PNG.
    archived = any(first.rglob("*.webp"))
    originals = {p: p.with_suffix(".webp") if archived else p for p in frames}
    validate(first, {originals[p]: size.replace("PNG", "WEBP") if archived else size
                     for p, size in frames.items()})
    validate(second, frames)
    failures = 0
    for path in frames:
        # Normalize both inputs so a grayscale baseline still checks all channels.
        peak = subprocess.check_output(
            ["magick", first / originals[path], second / path, "-colorspace", "sRGB",
             "-type", "TrueColorAlpha", "-metric", "PAE", "-compare",
             "-format", "%[distortion]", "info:"],
            text=True, env=dict(os.environ, LC_ALL="C")
        )
        delta = round(255 * float(peak))
        failed = delta > MAX_DELTA
        failures += failed
        print(f"{path}: max channel delta {delta}/255" + (" FAIL" if failed else ""))
    print(f"{failures} of {len(frames)} frames exceed {MAX_DELTA}/255")
    return int(failures != 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    take = commands.add_parser("capture")
    take.add_argument("--app", type=Path, required=True)
    take.add_argument("--out", type=Path, required=True)
    check = commands.add_parser("compare")
    check.add_argument("first", type=Path)
    check.add_argument("second", type=Path)
    for command in (take, check):
        command.add_argument("--suite", choices=SUITES, default="reference")
    args = parser.parse_args()
    steps = FIXTURES / f"{args.suite}.txt"
    try:
        if args.command == "capture":
            return capture(args.app, args.out, steps)
        return compare(args.first, args.second, steps)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
