"""Small audio toolkit for code-composed game audio: SoundFont rendering, procedural synthesis,
seamless loops, WAV/MP3 output and measurements. numpy, scipy, soundfile, tinysoundfont."""
import json
import os
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy import signal

SR = 48000
SOUNDFONT = os.environ.get(
    "AIDP_SOUNDFONT", str(Path.home() / ".aidp" / "soundfonts" / "GeneralUser-GS.sf2")
)


# ---------------------------------------------------------------- score rendering (SoundFont)
class Score:
    """Notes on a beat grid. `note(ch, beat, beats, pitch, vel)`; `program(ch, preset, drums=False)`."""

    def __init__(self, bpm):
        self.bpm = bpm
        self.programs = {}
        self.notes = []  # (start_s, end_s, ch, pitch, vel)
        self.controls = []  # (t_s, ch, cc, value)

    def beat_s(self, beat):
        return beat * 60.0 / self.bpm

    def program(self, ch, preset, drums=False, bank=0):
        self.programs[ch] = (bank, preset, drums)

    def note(self, ch, beat, beats, pitch, vel=90):
        self.notes.append((self.beat_s(beat), self.beat_s(beat + beats), ch, int(pitch), int(vel)))

    def cc(self, ch, beat, cc, value):
        self.controls.append((self.beat_s(beat), ch, cc, int(value)))

    def render(self, seconds, gain_db=-6.0, soundfont=SOUNDFONT):
        import tinysoundfont

        synth = tinysoundfont.Synth(gain=gain_db, samplerate=SR)
        sfid = synth.sfload(soundfont)
        for ch, (bank, preset, drums) in self.programs.items():
            synth.program_select(ch, sfid, 128 if drums else bank, preset, is_drums=drums)
        events = []
        for start, end, ch, pitch, vel in self.notes:
            events.append((start, 1, ch, pitch, vel))
            events.append((end, 0, ch, pitch, 0))
        for t, ch, cc, value in self.controls:
            events.append((t, 2, ch, cc, value))
        events.sort(key=lambda e: (e[0], e[1]))  # note-offs before note-ons at the same time
        total = int(seconds * SR)
        out = np.zeros((total, 2), dtype=np.float32)
        pos = 0
        for t, kind, ch, a, b in events:
            at = min(int(round(t * SR)), total)
            if at > pos:
                out[pos:at] = np.frombuffer(synth.generate(at - pos), dtype=np.float32).reshape(-1, 2)
                pos = at
            if pos >= total:
                break
            if kind == 1:
                synth.noteon(ch, a, b)
            elif kind == 0:
                synth.noteoff(ch, a)
            else:
                synth.control_change(ch, a, b)
        if pos < total:
            out[pos:] = np.frombuffer(synth.generate(total - pos), dtype=np.float32).reshape(-1, 2)
        return out


# ---------------------------------------------------------------- procedural synthesis
rng = np.random.default_rng(7)


def seed(n):
    global rng
    rng = np.random.default_rng(n)


def t_axis(seconds):
    return np.arange(int(seconds * SR)) / SR


def noise(seconds, color="white"):
    n = int(seconds * SR)
    w = rng.standard_normal(n)
    if color == "white":
        return w
    spec = np.fft.rfft(w)
    f = np.fft.rfftfreq(n, 1 / SR)
    f[0] = f[1]
    spec /= f ** (0.5 if color == "pink" else 1.0)
    x = np.fft.irfft(spec, n)
    return x / (np.abs(x).max() + 1e-9)


def filt(x, kind, freq, order=2, circular=False):
    """Butterworth filter; circular filters the buffer as a loop (no seam at its ends)."""
    sos = signal.butter(order, freq, btype=kind, fs=SR, output="sos")
    if circular:
        return signal.sosfilt(sos, np.concatenate([x, x]), axis=0)[len(x):]
    return signal.sosfilt(sos, x, axis=0)


def env_ad(n, attack_s, decay_s):
    a = max(1, int(attack_s * SR))
    e = np.exp(-np.arange(n) / max(1.0, decay_s * SR))
    e[:a] *= np.linspace(0, 1, a)
    return e


def sweep(seconds, f0, f1, curve=1.0):
    """Sine with a frequency glide f0 -> f1 (curve>1 bends late)."""
    t = t_axis(seconds)
    k = (t / max(seconds, 1e-9)) ** curve
    f = f0 + (f1 - f0) * k
    return np.sin(2 * np.pi * np.cumsum(f) / SR)


def pan(mono, p):
    """p in [-1, 1] -> stereo, equal power."""
    a = (p + 1) * np.pi / 4
    return np.stack([mono * np.cos(a), mono * np.sin(a)], axis=1)


def place(buf, clip, at_s, loop=True):
    """Mix a stereo clip into buf at at_s; wraps around the end when loop (circular, seamless)."""
    i = int(at_s * SR) % len(buf) if loop else int(at_s * SR)
    n = len(clip)
    end = i + n
    if end <= len(buf):
        buf[i:end] += clip
    elif loop:
        k = len(buf) - i
        buf[i:] += clip[:k]
        place(buf, clip[k:], 0.0, loop)
    else:
        buf[i:] += clip[: len(buf) - i]


def reverb(x, seconds=1.2, wet=0.25, damp=6000):
    n = int(seconds * SR)
    ir = rng.standard_normal((n, 2)) * np.exp(-np.arange(n) / (n / 6))[:, None]
    ir = filt(ir, "lowpass", damp)
    wet_sig = signal.fftconvolve(x, ir, axes=0)[: len(x)]
    wet_sig /= np.abs(wet_sig).max() + 1e-9
    return x * (1 - wet) + wet_sig * wet * np.abs(x).max()


def circular_reverb(x, **kw):
    """Reverb whose tail wraps to the start, so a looping buffer stays seamless."""
    pad = np.concatenate([x, x])
    y = reverb(pad, **kw)
    return y[len(x):]


# ---------------------------------------------------------------- output and measures
def normalize(x, peak_db=-1.0):
    return x * (10 ** (peak_db / 20) / (np.abs(x).max() + 1e-9))


def write(path, x):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.suffix.lower() == ".mp3":
        sf.write(path, x, SR, format="MP3", subtype="MPEG_LAYER_III")
    else:
        sf.write(path, x, SR, subtype="PCM_16")
    return path


def measure(path, loop_start=None, loop_end=None):
    x, sr = sf.read(str(path), always_2d=True)
    m = {
        "file": str(path),
        "samplerate": sr,
        "channels": x.shape[1],
        "duration_s": round(len(x) / sr, 3),
        "peak_dbfs": round(20 * np.log10(np.abs(x).max() + 1e-12), 2),
        "rms_dbfs": round(20 * np.log10(np.sqrt((x**2).mean()) + 1e-12), 2),
        "clipped_samples": int((np.abs(x) >= 0.999).sum()),
    }
    if loop_start is not None and loop_end is not None:
        a, b = int(loop_start * sr), int(loop_end * sr)
        w = int(0.01 * sr)
        jump = np.abs(x[b - 1] - x[a]).max()
        step = np.abs(np.diff(x[a : a + w], axis=0)).max()
        m["loop_seam_jump"] = round(float(jump), 4)
        m["loop_seam_typical_step"] = round(float(step), 4)
    return m


def mp3_offset(wav, mp3_path):
    """Samples the decoded MP3 lags behind the source (encoder delay), by cross-correlation."""
    y, _ = sf.read(str(mp3_path), always_2d=True)
    a = wav[: SR * 4].mean(axis=1)
    b = y[: SR * 4 + 4096].mean(axis=1)
    c = signal.correlate(b, a, mode="valid", method="fft")
    return int(np.argmax(c))


def report(obj):
    print(json.dumps(obj, indent=2))


if __name__ == "__main__":
    # python aidp_audio.py measure <file> [loop_start loop_end]
    import sys

    if len(sys.argv) >= 3 and sys.argv[1] == "measure":
        args = [float(v) for v in sys.argv[3:5]]
        report(measure(sys.argv[2], *args) if len(args) == 2 else measure(sys.argv[2]))
    else:
        print(__doc__)
