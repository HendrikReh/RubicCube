"""Local paired macOS release measurements. Only observe our own disposable children."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

START = 'log entry\nwait 0.1\npress "Scores"\nlog interactive\n'
MOVES = "R U F2 D' L B2 F U' "
SCORE = 'press "Six spots"\nuntil idle\nturns 0.1 D U\' B F\' L R\' D U\'\nuntil idle\n'


def steps(mode, cycles=3):
    if mode == "startup":
        return START + "quit\n"
    script = START + 'press "Play"\nwait 4.5\nlog warm\n'
    if mode == "idle":
        return script + 'sleep 20\nlog idle\npress "Scores"\nlog interactive\nquit\n'
    if mode == "stop":
        return (script + "turns 0.12 " + MOVES * 10 + "\nuntil idle\nlog begin\n"
                + "profile-search\nprofile-stop\nwait 0.7\n" * 30 + "log stop\nquit\n")
    return (script + 'sleep 14\nlog idle\nwait 0.5\npress "Fast"\nwait 0.5\nlog begin\n'
            + 'size 960 640\nwait 0.2\nsize 1280 820\nwait 0.2\n' * 8 + 'log resize\n'
            + 'press "Scores"\npress "Play"\n' * 10 + 'log churn\n'
            + SCORE * 5 + 'log scores\n'
            + ('turns 0.12 ' + MOVES * 10 + '\nuntil idle 30\nlog manual\n'
               + 'press "Layer by layer"\nuntil idle 90\nlog playback\n') * cycles
            + "sleep 5\nlog settle\nquit\n")


def distribution(values):
    data = sorted(values)
    result = {"n": len(data)}
    if data:
        for rank in [50, 95, 99, 100]:
            result[f"p{rank}"] = round(data[math.ceil(rank * len(data) / 100) - 1], 3)
    return result


def resources(rows):
    # Discard both boundary samples so a wake-up can't be charged to sleep.
    rows = rows[1:-1]
    result = {}
    if len(rows) >= 2:
        for col, field, scale in [(1, "cpu_pct", 100), (4, "energy_mw", 1e-6)]:
            result[field] = distribution([
                scale * (b[col] - a[col]) / (b[0] - a[0]) for a, b in zip(rows, rows[1:])
            ])
        for col, field in [(2, "resident_mib"), (3, "footprint_mib")]:
            result[field] = distribution([r[col] / 2**20 for r in rows])
    return result


def parse(lines):
    current = {"page_rebuilds": 0, "write_us": []}
    for line in lines:
        if line.startswith("rubic-profile "):
            current = json.loads(line.split(" ", 1)[1])
            if current.pop("version") != 1 or current.pop("dropped") or current.pop("failed_writes"):
                raise ValueError("unusable profile segment")
        elif line.startswith("m8 frames "):
            current["update_ms"] = json.loads(line.split(" ", 2)[2])
        elif line.startswith("m8 rebuild"):
            current["page_rebuilds"] += 1
        elif line.startswith("m8 write "):
            current["write_us"].append(int(line.split()[-1]))
    for field in ("update_ms", "render_us", "write_us", "detach_us", "worker_return_us"):
        if field in current:
            current[field] = distribution(current[field])
    return current


def validate_activity(mode, label, line, data):
    if label == "manual" or (mode == "stop" and label == "begin"):
        if " moves 80 " not in line or "solved false" not in line:
            raise RuntimeError(line)
    if label == "churn" and data["page_rebuilds"] != 20:
        raise RuntimeError("expected 20 tab changes")


def run(app, sampler, home, mode, cycles=3):
    script = home / "steps"
    commands = steps(mode, cycles)
    script.write_text(commands)
    save = home / "fixture.json"
    env = dict(os.environ, HOME=str(home), CFFIXED_USER_HOME=str(home),
               RUBIC_SCRIPT=str(script), RUBIC_SAVE=str(save), RUST_LOG="warn,rubiccube=info")
    env.pop("RUBIC_SCALE", None)
    log = home / "log"
    samples, segments, lines = [], [], []
    expected = re.findall(r"^log (\w+)", commands, re.M)
    with log.open("w") as out, log.open() as stream:
        start = time.monotonic()
        next_sample = start + 2
        with subprocess.Popen([app], cwd=home, stdout=out, stderr=out, env=env) as child:
            try:
                pending = ""
                while True:
                    finished = child.poll() is not None
                    pending += stream.read()
                    while "\n" in pending:
                        line, pending = pending.split("\n", 1)
                        if not (mark := re.search(r"script: (\w+) \| (\w+) about ", line)):
                            lines.append(line)
                            continue
                        label = mark[1]
                        elapsed = time.monotonic() - start
                        if label != expected.pop(0) or (label == "interactive" and mark[2] != "Scores"):
                            raise RuntimeError(line)
                        if label in ("playback", "scores") and "solved true" not in line:
                            raise RuntimeError(line)
                        if label == "playback" and "Some(LayerByLayer)" not in line:
                            raise RuntimeError(line)
                        data = {} if mode == "startup" else parse(lines)
                        if mode != "startup" and "update_ms" not in data:
                            raise RuntimeError("expected an instrumented executable")
                        validate_activity(mode, label, line, data)
                        segments.append(dict(label=label, wall_ms=round(elapsed * 1000, 3),
                                             **data, **resources(samples)))
                        lines.clear()
                        samples.clear()
                    if finished:
                        break
                    now = time.monotonic()
                    if now - start > 360 + max(0, cycles - 3) * 90:
                        raise TimeoutError("script stalled")
                    if mode in ("trace", "idle") and expected and now >= next_sample:
                        row = subprocess.check_output([sampler, str(child.pid)], text=True)
                        samples.append((time.monotonic(), *map(float, row.split())))
                        next_sample = now + 1
                    time.sleep(0.002 if len(segments) < 2 else 0.025)
                if child.returncode or expected:
                    raise RuntimeError(log.read_text()[-900:])
            finally:
                if child.poll() is None:
                    child.kill()
    if mode == "trace":
        fixture = json.loads(save.read_text())
        if fixture["settings"]["speed"] != "Fast":
            raise RuntimeError("expected Fast playback")
        scores = fixture["scores"]["verified"]["six-spots"]["human"]
        if len(scores) != 5 or any(row["moves"] != 8 for row in scores):
            raise RuntimeError("expected five verified eight-turn scores")
    if mode in ("trace", "idle"):
        idle = next(s for s in segments if s["label"] == "idle")
        if idle.get("cpu_pct", {}).get("n", 0) < 9:
            raise RuntimeError("insufficient idle samples")
    if mode == "stop":
        if segments[-1]["detach_us"]["n"] != 30 or not segments[-1]["worker_return_us"]["n"]:
            raise RuntimeError(f"invalid cancellation run {segments[-1]}")
    return segments


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["startup", "trace", "stop", "idle"])
    parser.add_argument("app", type=Path)
    parser.add_argument("--sampler", type=Path, default=Path("target/usage"))
    parser.add_argument("--cycles", type=int, choices=range(1, 11),
                        help="manual + playback pairs in trace mode (default 3)")
    args = parser.parse_args()
    if args.cycles is not None and args.mode != "trace":
        parser.error("--cycles applies to trace only")
    digest = None
    with tempfile.TemporaryDirectory() as scratch:
        for index in range(11 if args.mode == "startup" else 1):
            segments = run(args.app.resolve(), args.sampler.resolve(), Path(scratch), args.mode,
                           args.cycles or 3)
            if digest is None:
                digest = hashlib.sha256(args.app.read_bytes()).hexdigest()
            print(json.dumps(dict(schema=1, mode=args.mode, sample=index, sha256=digest,
                                  segments=segments)), flush=True)


if __name__ == "__main__":
    main()
