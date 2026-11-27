"""GH-690 mus_02_ambient: calm forest-edge exploration, D mixolydian, 92 bpm, drone + gentle melody,
light tambourine, soft voice pad. 8-bar intro, then a 28-bar loop body. The file holds intro + body + body;
the loop points frame the second body, whose start already carries the first body's release tails."""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import aidp_audio as A  # noqa: E402

BPM = 92
BAR = 4
INTRO, BODY = 8, 28
S = A.Score(BPM)

DRONE, STR, HARP, MEL, REC, VOX, DR = 0, 1, 2, 3, 4, 5, 9
S.program(DRONE, 109)  # bagpipe: the drone that stands in for the hurdy-gurdy's
S.program(STR, 48)  # string ensemble, low pedal
S.program(HARP, 46)  # harp arpeggios
S.program(MEL, 110)  # fiddle: the hurdy-gurdy melody
S.program(REC, 74)  # recorder doubling
S.program(VOX, 53)  # voice oohs: the soft voice
S.program(DR, 0, drums=True)
for ch, vol in {DRONE: 38, STR: 70, HARP: 85, MEL: 92, REC: 60, VOX: 58, DR: 80}.items():
    S.cc(ch, 0, 7, vol)
for ch in (DRONE, STR, HARP, MEL, REC, VOX, DR):
    S.cc(ch, 0, 91, 70)  # SoundFont reverb send

N = dict(D2=38, A2=45, C3=48, D3=50, E3=52, Fs3=54, G3=55, A3=57, B3=59, C4=60, D4=62, E4=64, Fs4=66,
         G4=67, A4=69, B4=71, C5=72, D5=74, E5=76)
CHORD = {"D": [N["D3"], N["A3"], N["D4"], N["Fs4"]], "C": [N["C3"], N["G3"], N["C4"], N["E4"]],
         "G": [N["G3"], N["D4"], N["G4"], N["B4"]], "Am": [N["A2"] + 12, N["E4"], N["A4"], N["C5"]]}


def mel(ch, start_bar, phrase, vel=78, shift=0):
    b = start_bar * BAR
    for name, beats in phrase:
        if name != "r":
            S.note(ch, b, beats * 0.97, N[name] + shift, vel)
        b += beats


A1 = [("A4", 1.5), ("B4", .5), ("A4", 1), ("Fs4", 1), ("G4", 1), ("A4", 1), ("D4", 2),
      ("E4", 1), ("Fs4", 1), ("G4", 1.5), ("E4", .5), ("D4", 3), ("r", 1)]
A2 = [("A4", 1.5), ("B4", .5), ("C5", 1), ("B4", 1), ("A4", 1), ("G4", 1), ("Fs4", 2),
      ("E4", 1), ("G4", 1), ("Fs4", 1), ("E4", 1), ("D4", 4)]
B1 = [("D5", 2), ("C5", 1), ("B4", 1), ("A4", 3), ("r", 1), ("C5", 2), ("B4", 1), ("A4", 1), ("G4", 3), ("r", 1)]
B2 = [("Fs4", 1), ("G4", 1), ("A4", 2), ("B4", 1), ("C5", 1), ("D5", 2), ("C5", 1), ("B4", 1), ("A4", 1),
      ("G4", 1), ("A4", 4)]
TURN = [("Fs4", 4), ("E4", 4), ("D4", 3), ("E4", 1), ("r", 4)]
CH_A = ["D", "D", "C", "D", "D", "G", "C", "D"]
CH_B = ["C", "D", "C", "G", "D", "G", "C", "D"]
CH_T = ["D", "C", "D", "D"]


def harp_bar(bar, chord, vel=58):
    tones = CHORD[chord]
    pattern = [0, 1, 2, 3, 2, 1, 2, 1]
    for i, k in enumerate(pattern):
        S.note(HARP, bar * BAR + i * 0.5, 1.4, tones[k], vel - 6 * (i % 2))


def drone(bar, bars, vel=50):
    S.note(DRONE, bar * BAR, bars * BAR - 0.05, N["D3"], vel)
    S.note(DRONE, bar * BAR, bars * BAR - 0.05, N["A3"], vel - 8)
    S.note(STR, bar * BAR, bars * BAR - 0.05, N["D2"], vel + 5)


def tamb(bar, shake=False, vel=42):
    for beat in (1, 3):
        S.note(DR, bar * BAR + beat, 0.25, 54, vel)
    if shake:
        for e in range(8):
            S.note(DR, bar * BAR + e * 0.5, 0.2, 54, 22 + 6 * (e % 2))


def frame_drum(bar, vel=50):
    S.note(DR, bar * BAR, 0.5, 36, vel)
    S.note(DR, bar * BAR + 2.5, 0.5, 45, vel - 15)


def vox(bar, chord, bars=2, vel=46):
    for p in CHORD[chord][1:3]:
        S.note(VOX, bar * BAR, bars * BAR - 0.1, p + 12, vel)


# Intro: drone fades in, harp from bar 3, a melody fragment at bar 5, tambourine at bar 7.
for b in range(0, INTRO, 4):
    drone(b, 4, vel=34 + 10 * (b // 4))
for b, c in zip(range(2, INTRO), ["D", "C", "D", "D", "C", "D"]):
    harp_bar(b, c, vel=44 + 2 * b)
mel(MEL, 4, A1[:7], vel=62)
tamb(6, vel=30)
tamb(7, vel=36)


def body(start):
    for b in range(start, start + BODY, 4):
        drone(b, 4)
    # A
    for i, c in enumerate(CH_A):
        harp_bar(start + i, c)
        tamb(start + i)
    mel(MEL, start, A1)
    mel(MEL, start + 4, A2)
    # B
    s = start + 8
    for i, c in enumerate(CH_B):
        harp_bar(s + i, c, vel=62)
        tamb(s + i, shake=True)
        frame_drum(s + i)
    for i in range(0, 8, 2):
        vox(s + i, CH_B[i])
    mel(MEL, s, B1, vel=82)
    mel(MEL, s + 4, B2, vel=82)
    # A' with recorder an octave up
    s = start + 16
    for i, c in enumerate(CH_A):
        harp_bar(s + i, c)
        tamb(s + i)
        frame_drum(s + i, vel=40)
    mel(MEL, s, A1)
    mel(MEL, s + 4, A2)
    mel(REC, s, A1, vel=50, shift=12)
    mel(REC, s + 4, A2, vel=50, shift=12)
    # turn back to A
    s = start + 24
    for i, c in enumerate(CH_T):
        harp_bar(s + i, c, vel=50)
    tamb(s + 3, vel=30)
    mel(MEL, s, TURN, vel=66)


body(INTRO)
body(INTRO + BODY)

bar_s = BAR * 60 / BPM
loop_start = (INTRO + BODY) * bar_s
loop_end = (INTRO + 2 * BODY) * bar_s
total = loop_end + 1.5
mix = S.render(total, gain_db=-4)
mix = A.normalize(mix, -1.5)

out = Path(sys.argv[1] if len(sys.argv) > 1 else "out/mus_02_ambient.mp3")
A.write(out, mix)
# MP3 encoder delay: shift the loop points by the measured lag of the decoded MP3.
lag = A.mp3_offset(mix, out)
ls, le = round(loop_start + lag / A.SR, 4), round(loop_end + lag / A.SR, 4)
Path(out.with_suffix(".loop.json")).write_text(json.dumps({"loop_start": ls, "loop_end": le, "bpm": BPM}) + "\n")
m = A.measure(out, ls, le)
m.update(mp3_lag_samples=lag, loop_start=ls, loop_end=le, loop_len_s=round(le - ls, 3))
A.report(m)
