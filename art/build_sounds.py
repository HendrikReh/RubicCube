"""Synthesises every sound of the app. Needs only Python and ffmpeg:

    python3 art/build_sounds.py

A cube turn is three things on top of each other: plastic sliding on plastic
(filtered noise), the layer hitting its stop (short damped resonances), and a
faint rattle of the pieces. Several variants keep fast turning from sounding
like a machine gun.
"""

import math
import random
import struct
import subprocess
import wave
from pathlib import Path

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "crates/app/assets/sounds"


def silence(seconds):
    return [0.0] * int(RATE * seconds)


def add(target, source, at=0.0, gain=1.0):
    start = int(at * RATE)
    for i, value in enumerate(source):
        if start + i < len(target):
            target[start + i] += value * gain


def band_noise(rng, seconds, low, high, envelope):
    """White noise through a one-pole high-pass and two one-pole low-passes."""
    a_low = 1 - math.exp(-2 * math.pi * high / RATE)
    a_high = 1 - math.exp(-2 * math.pi * low / RATE)
    first = second = base = 0.0
    out = []
    count = int(RATE * seconds)
    for i in range(count):
        x = rng.uniform(-1, 1)
        first += a_low * (x - first)
        second += a_low * (first - second)
        base += a_high * (second - base)
        out.append((second - base) * envelope(i / count))
    return out


def ring(frequency, decay, seconds, phase=0.0):
    return [
        math.sin(2 * math.pi * frequency * i / RATE + phase) * math.exp(-i / RATE / decay)
        for i in range(int(RATE * seconds))
    ]


def clack(rng, brightness=1.0):
    """Hard plastic on hard plastic."""
    out = silence(0.09)
    for frequency, decay, gain in [
        (310, 0.012, 0.55),
        (890, 0.007, 0.60),
        (1730, 0.0045, 0.50),
        (3150, 0.003, 0.38 * brightness),
        (5200, 0.002, 0.25 * brightness),
    ]:
        tuned = frequency * rng.uniform(0.94, 1.06)
        add(out, ring(tuned, decay, 0.08, rng.uniform(0, 1)), 0, gain)
    add(out, band_noise(rng, 0.012, 1500, 9000, lambda t: (1 - t) ** 3), 0, 0.9)
    return out


def turn(seed):
    rng = random.Random(seed)
    out = silence(0.19)
    slide = band_noise(
        rng, 0.10, 700, 3600, lambda t: math.sin(math.pi * min(1, t * 1.15)) ** 1.5
    )
    add(out, slide, 0.0, 0.42)
    add(out, clack(rng), 0.078 + rng.uniform(-0.004, 0.004), 0.75)
    add(out, clack(rng, 0.5), 0.098 + rng.uniform(0, 0.006), 0.22)
    return out


def rotate():
    """The whole cube turning in the hands: soft, no clack."""
    rng = random.Random(40)
    out = silence(0.34)
    add(out, band_noise(rng, 0.30, 250, 1500, lambda t: math.sin(math.pi * t) ** 2), 0, 0.75)
    for at in (0.05, 0.13, 0.21):
        add(out, clack(rng, 0.3), at + rng.uniform(-0.01, 0.01), 0.07)
    return out


def bell(frequency, seconds=1.1):
    """A soft mallet note."""
    out = silence(seconds)
    for ratio, gain, decay in [(1, 1.0, 0.38), (2, 0.28, 0.22), (3.98, 0.16, 0.09), (9.1, 0.05, 0.02)]:
        add(out, ring(frequency * ratio, decay, seconds), 0, gain)
    return out


NOTES = {name: 440 * 2 ** (step / 12) for name, step in {
    "C5": 3, "D5": 5, "E5": 7, "G5": 10, "A5": 12, "C6": 15, "D6": 17, "E6": 19, "G6": 22,
}.items()}


def melody(notes, tail=1.2):
    out = silence(max(at for _, at, _ in notes) + tail)
    for name, at, gain in notes:
        add(out, bell(NOTES[name], tail), at, gain)
    return out


SOUNDS = {
    **{f"turn{i + 1}": turn(10 + i) for i in range(5)},
    "rotate": rotate(),
    "tap": clack(random.Random(77), 0.4)[: int(RATE * 0.05)],
    "tick": [v * 0.5 for v in ring(1050, 0.02, 0.12)],
    "step": melody([("E6", 0, 0.45), ("G6", 0.07, 0.4)], 0.6),
    "wrong": [
        v * 0.6 for v in map(sum, zip(ring(196, 0.09, 0.3), ring(185, 0.09, 0.3)))
    ],
    "solved": melody([("C5", 0, 0.6), ("E5", 0.09, 0.6), ("G5", 0.18, 0.6), ("C6", 0.30, 0.8)]),
    "record": melody(
        [
            ("C5", 0, 0.55), ("E5", 0.08, 0.55), ("G5", 0.16, 0.55), ("C6", 0.24, 0.65),
            ("E6", 0.36, 0.6), ("D6", 0.50, 0.5), ("G6", 0.62, 0.7), ("C6", 0.62, 0.4),
        ],
        1.4,
    ),
}


def save(name, samples):
    fade = int(0.004 * RATE)
    for i in range(min(fade, len(samples))):
        samples[-1 - i] *= i / fade
    peak = max(abs(v) for v in samples)
    level = 0.80 / peak
    scratch = OUT / f"{name}.wav"
    with wave.open(str(scratch), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(b"".join(struct.pack("<h", int(v * level * 32767)) for v in samples))


OUT.mkdir(parents=True, exist_ok=True)
for name, samples in SOUNDS.items():
    save(name, samples)
    print(f"{name}: {len(samples) / RATE:.2f} s")
