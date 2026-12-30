"""Sample the daeb868 script-enabled app on macOS."""
import json
import math
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

target = Path(os.environ["CARGO_TARGET_DIR"]).resolve()
if len(sys.argv) != 2 or sys.argv[1] not in ("clean", "trace"):
    raise SystemExit("use clean or trace")
app = target / "release" / ("rubiccube-clean" if sys.argv[1] == "clean" else "rubiccube")


def distribution(label, values):
    data = sorted(values)
    ranks = [data[math.ceil(p * len(data)) - 1] for p in (0.50, 0.95, 0.99)]
    print(label, len(data), *(round(x, 3) for x in ranks), flush=True)


def sample(pid):
    row = subprocess.check_output([target / "usage", str(pid)], text=True)
    return (time.perf_counter(), *map(float, row.split()))


def run(home, steps, measure_idle=False):
    script = home / "steps.txt"
    script.write_text(steps)
    env = dict(
        os.environ,
        HOME=str(home),
        CFFIXED_USER_HOME=str(home),
        RUBIC_SAVE=str(home / "test.json"),
        RUBIC_SCRIPT=str(script),
    )
    with (home / "app.log").open("w") as log:
        start = time.perf_counter()
        with subprocess.Popen([app], cwd=home, stdout=log, stderr=log, env=env) as child:
            try:
                while "probe-start" not in (home / "app.log").read_text():
                    if child.poll() is not None or time.perf_counter() - start > 20:
                        raise RuntimeError((home / "app.log").read_text()[-1200:])
                    time.sleep(0.002)
                latency = (time.perf_counter() - start) * 1000
                print("first script update (ms)", round(latency, 2), flush=True)
                if measure_idle:
                    time.sleep(7)
                    rows = [sample(child.pid)]
                    for _ in range(10):
                        time.sleep(1)
                        rows.append(sample(child.pid))
                    for index, name, scale in [(1, "idle_cpu_pct", 100), (4, "idle_mW", 1e-6)]:
                        distribution(name, [
                            (b[index] - a[index]) * scale / (b[0] - a[0])
                            for a, b in zip(rows, rows[1:])
                        ])
                    for index, name in [(2, "resident_MiB"), (3, "footprint_MiB")]:
                        distribution(name, [row[index] / 2**20 for row in rows])
                if child.wait(timeout=90):
                    raise RuntimeError((home / "app.log").read_text()[-1200:])
            finally:
                if child.poll() is None:
                    child.kill()
    return latency


def trace(home):
    # Idle wall time, then 80 manual moves and 30 interrupted short searches.
    moves = "R U F2 D' L B2 F U' " * 10
    steps = (
        "log probe-start\nwait 5\nlog warm\nsleep 5\nlog idle\nwait 0.5\n"
        "log begin\nturns 0.12 " + moves + "\nuntil idle 10\nlog active\n"
        + "probe-search\nprobe-stop\nwait 0.7\n" * 30 + "quit\n"
    )
    run(home, steps)
    changes = 0
    workers, detach = [], []
    for line in (home / "app.log").read_text().splitlines():
        if line.startswith("probe rebuild"):
            changes += 1
        if line.startswith("probe frames"):
            _, _, tag, values = line.split(" ", 3)
            frames = json.loads(values)
            if tag in ("active", "idle"):
                distribution(f"{tag}_frame_ms", frames)
                print(tag, "rebuilds", changes)
            changes = 0
        if line.startswith("probe worker"):
            workers.append(float(line.split()[-1]))
        if line.startswith("probe detach"):
            detach.append(float(line.split()[-1]))
    # A worker may have finished before Stop even though collect_jobs
    # has yet to poll its handle. Only time observed returns after Stop.
    if len(detach) != 30 or not 0 < len(workers) <= 30:
        raise RuntimeError(f"unexpected trace counts {len(detach)=}, {len(workers)=}")
    print("Stops without a subsequent worker sample", len(detach) - len(workers))
    distribution("detach_ms", detach)
    distribution("worker_ms", workers)


with tempfile.TemporaryDirectory(dir=target) as scratch:
    path = Path(scratch)
    if sys.argv[1] == "trace":
        trace(path)
    else:
        run(path, "log probe-start\nwait 1\nquit\n")
        warm = [run(path, "log probe-start\nwait 1\nquit\n") for _ in range(10)]
        distribution("warm_start_ms", warm)
        run(path, "log probe-start\nwait 5\nsleep 14\nquit\n", measure_idle=True)
