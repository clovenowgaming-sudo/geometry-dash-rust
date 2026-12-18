#!/usr/bin/env python3
"""Generate the original synth loop shipped with Neon Dash.

Everything here is composed procedurally (chords Am-F-C-G, a simple
arpeggio + bass + kick/hat pattern at 140 BPM) so the game can embed the
WAV with include_bytes! and play it on Windows/Android without fetching
anyone else's music. Re-run to regenerate app/assets/neon_loop.wav.
"""
import math
import random
import struct
import wave
from pathlib import Path

SR = 22050
BPM = 140
BEAT = 60.0 / BPM
BARS = 4
DURATION = BEAT * 4 * BARS
N = int(SR * DURATION)

# MIDI helpers
def freq(midi):
    return 440.0 * 2 ** ((midi - 69) / 12.0)

# Am - F - C - G roots (MIDI), arp chord tones per bar
PROG = [
    (45, [57, 60, 64, 69, 64, 60]),  # Am
    (41, [53, 57, 60, 65, 60, 57]),  # F
    (48, [55, 60, 64, 67, 64, 60]),  # C
    (43, [55, 59, 62, 67, 62, 59]),  # G
]
MELODY = [  # (bar, beat, midi, beats) sparse lead, original
    (0, 0.0, 69, 1.0), (0, 1.5, 67, 0.5), (0, 2.0, 64, 1.0), (0, 3.0, 62, 1.0),
    (1, 0.0, 65, 2.0), (1, 2.0, 64, 1.0), (1, 3.0, 60, 1.0),
    (2, 0.0, 67, 1.0), (2, 1.0, 69, 1.0), (2, 2.0, 72, 2.0),
    (3, 0.0, 71, 1.0), (3, 1.0, 67, 1.0), (3, 2.0, 62, 1.0), (3, 3.0, 59, 1.0),
]

rng = random.Random(42)
samples = [0.0] * N


def add_tone(start_s, dur_s, f, vol, kind="sine"):
    s0 = int(start_s * SR)
    count = int(dur_s * SR)
    for i in range(count):
        idx = s0 + i
        if idx >= N:
            break
        t = i / SR
        phase = 2 * math.pi * f * t
        if kind == "sine":
            v = math.sin(phase)
        elif kind == "square":
            v = 1.0 if math.sin(phase) >= 0 else -1.0
            v *= 0.6
        else:  # triangle-ish
            v = 2 * abs(2 * (t * f % 1.0) - 1) - 1
        env = min(1.0, t * 40.0) * math.exp(-2.2 * t / max(dur_s, 0.01))
        samples[idx] += vol * v * env


def add_kick(start_s):
    s0 = int(start_s * SR)
    for i in range(int(0.18 * SR)):
        t = i / SR
        f = 130.0 * math.exp(-14 * t) + 42.0
        samples[s0 + i] += 0.55 * math.sin(2 * math.pi * f * t) * math.exp(-13 * t)


def add_hat(start_s, vol=0.10):
    s0 = int(start_s * SR)
    for i in range(int(0.05 * SR)):
        t = i / SR
        samples[s0 + i] += vol * (rng.random() * 2 - 1) * math.exp(-60 * t)


for bar in range(BARS):
    root, tones = PROG[bar]
    bar_t = bar * 4 * BEAT
    # bass eighth notes
    for e in range(8):
        add_tone(bar_t + e * BEAT / 2, BEAT / 2, freq(root), 0.30, "triangle")
    # arpeggio 16ths
    for s in range(16):
        midi = tones[s % len(tones)] + (12 if s >= 12 else 0)
        add_tone(bar_t + s * BEAT / 4, BEAT / 4, freq(midi), 0.13, "square")
    # drums
    for b in range(4):
        add_kick(bar_t + b * BEAT)
        add_hat(bar_t + b * BEAT + BEAT / 2)
        add_hat(bar_t + b * BEAT + BEAT * 0.75, 0.06)

for bar, beat, midi, beats in MELODY:
    add_tone(bar * 4 * BEAT + beat * BEAT, beats * BEAT * 0.95, freq(midi), 0.20, "sine")

peak = max(1e-6, max(abs(x) for x in samples))
scale = 0.85 / peak
frames = b"".join(struct.pack("<h", int(max(-1.0, min(1.0, x * scale)) * 32767)) for x in samples)

out = Path(__file__).resolve().parent.parent / "app" / "assets" / "neon_loop.wav"
out.parent.mkdir(parents=True, exist_ok=True)
with wave.open(str(out), "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes(frames)
print(f"wrote {out} ({len(frames)} bytes, {DURATION:.2f}s @ {BPM} BPM)")
