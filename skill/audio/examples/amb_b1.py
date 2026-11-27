"""GH-693 amb_b1: forest edge at dawn, sparse birdsong, dew drops, light breeze; 30 s seamless loop."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import aidp_audio as A  # noqa: E402

A.seed(693)
DUR = 30.0
rng = A.rng
buf = np.zeros((int(DUR * A.SR), 2))

# Breeze: two independent pink-noise beds, low-passed, swelling slowly. LFO periods divide 30 s -> seamless.
t = A.t_axis(DUR)
for side in (0, 1):
    bed = A.filt(A.noise(DUR, "pink"), "lowpass", 900, circular=True)
    swell = 0.55 + 0.25 * np.sin(2 * np.pi * t / 15 + side) + 0.2 * np.sin(2 * np.pi * t / 10 + 2 * side)
    buf[:, side] += bed * swell * 0.22
leaves = A.filt(A.noise(DUR), "bandpass", [2500, 7000], circular=True)
gust = np.clip(np.sin(2 * np.pi * t / 7.5) * 0.7 + np.sin(2 * np.pi * t / 5) * 0.3, 0, None) ** 2
buf += A.pan(leaves * gust * 0.02, 0.2)


def syllable(sec, f0, f1, vib=0.0, curve=1.0, bright=0.15):
    n = int(sec * A.SR)
    s = A.sweep(sec, f0, f1, curve)
    if vib:
        tt = A.t_axis(sec)
        s = np.sin(2 * np.pi * np.cumsum(np.linspace(f0, f1, n) * (1 + vib * np.sin(2 * np.pi * 28 * tt))) / A.SR)
    s = s + bright * np.sin(2 * np.arcsin(np.clip(s, -1, 1)))  # light second harmonic
    e = np.sin(np.linspace(0, np.pi, n)) ** 1.5
    return s * e


def whistler():
    parts = []
    for _ in range(rng.integers(2, 4)):
        f = rng.uniform(2400, 3000)
        parts += [syllable(rng.uniform(0.18, 0.32), f, f * rng.uniform(1.15, 1.35), curve=0.7), np.zeros(int(0.08 * A.SR))]
    return np.concatenate(parts)


def trill():
    f = rng.uniform(4200, 5200)
    parts = []
    for i in range(rng.integers(8, 15)):
        parts += [syllable(0.028, f * 1.05, f * 0.85), np.zeros(int(rng.uniform(0.035, 0.05) * A.SR))]
        f *= 0.985
    return np.concatenate(parts)


def two_tone():
    a = rng.uniform(3000, 3400)
    return np.concatenate([syllable(0.2, a, a * 1.02, vib=0.01), np.zeros(int(0.06 * A.SR)), syllable(0.26, a * 0.8, a * 0.78, vib=0.01)])


# Birds: calls spread evenly over the loop (one slot each), jittered; distance = level + low-pass.
kinds = [whistler, trill, two_tone]
slots = 12
for i in range(slots):
    call = kinds[i % 3]()
    far = rng.uniform(0, 1)
    call = A.filt(call, "lowpass", 9000 - 5000 * far) * (0.16 - 0.1 * far)
    A.place(buf, A.pan(call, rng.uniform(-0.8, 0.8)), (i + rng.uniform(0.1, 0.7)) * DUR / slots)

# Dew drops: a short rising "plip" with a fast decay.
for i in range(18):
    sec = 0.09
    n = int(sec * A.SR)
    f0 = rng.uniform(800, 1300)
    d = A.sweep(sec, f0, f0 * rng.uniform(1.8, 2.4), curve=0.3) * A.env_ad(n, 0.002, 0.018)
    A.place(buf, A.pan(d * rng.uniform(0.05, 0.11), rng.uniform(-0.9, 0.9)), (i + rng.uniform(0, 1)) * DUR / 18)

buf = A.circular_reverb(buf, seconds=1.4, wet=0.22, damp=7000)
buf = A.normalize(buf, -3.0)
out = sys.argv[1] if len(sys.argv) > 1 else "out/amb_b1.wav"
A.write(out, buf)
A.report(A.measure(out, 0.0, DUR))
