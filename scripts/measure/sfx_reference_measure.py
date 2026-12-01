"""Measure the structure of a sound effect, so a synthesized cue can be
compared with a reference recording by numbers as well as by ear (the
method of `howl_measure.py`; `tools/ambition_sfx_renderer/docs/references.md`).

It prints, for each file: its length and level; its envelope (the time to
its peak, and the times it falls 10, 20 and 30 dB under it); the share of its
energy in five bands; and, in windows across it, the spectral centroid, the
strongest peaks and an f0 (harmonic sum) where the sound is pitched. No data
from a recording goes into a recipe: these numbers say what shape to model.

    ~/.cache/ambition-tool-venvs/ambition_sfx_renderer/bin/python scripts/measure/sfx_reference_measure.py A.mp3 [B.wav ...]
"""

from __future__ import annotations

import subprocess
import sys

import numpy as np
import soundfile as sf

BANDS = ((20, 120), (120, 400), (400, 1500), (1500, 4000), (4000, 20000))


def load(path: str) -> tuple[np.ndarray, int]:
    """Mono samples and rate; an mp3 goes through ffmpeg."""
    if path.endswith(".mp3"):
        raw = subprocess.run(
            ["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", "48000", "-"],
            check=True, capture_output=True,
        ).stdout
        return np.frombuffer(raw, dtype=np.float32).astype(np.float64), 48000
    a, sr = sf.read(path, always_2d=True)
    return a.mean(1), sr


def db(x: float) -> float:
    return 20 * np.log10(max(x, 1e-12))


def f0_of(spec: np.ndarray, f: np.ndarray, lo: float = 60, hi: float = 1200) -> tuple[float, float]:
    """The f0 whose first five harmonics carry the most energy, and how much
    of the window's energy they carry (a pitched sound is near 1)."""
    best = (0.0, 0.0)
    power = spec ** 2
    total = power[(f > lo) & (f < 6 * hi)].sum() + 1e-12
    for cand in np.arange(lo, hi, 2.0):
        share = sum(power[(f > k * cand - 8) & (f < k * cand + 8)].sum() for k in range(1, 6)) / total
        if share > best[1]:
            best = (cand, share)
    return best


def measure(path: str) -> None:
    m, sr = load(path)
    print(f"== {path.split('/')[-1]}  {len(m) / sr:.2f}s  peak {db(np.abs(m).max()):+.1f} dB  rms {db(np.sqrt(np.mean(m ** 2))):+.1f} dB")
    hop = int(0.01 * sr)
    env = np.array([np.sqrt(np.mean(m[i:i + hop] ** 2)) for i in range(0, len(m) - hop, hop)])
    envdb = np.array([db(v) for v in env])
    top = int(np.argmax(envdb))
    falls = []
    for drop in (10, 20, 30):
        after = np.nonzero(envdb[top:] < envdb[top] - drop)[0]
        falls.append(f"-{drop}dB {after[0] * 0.01:.2f}s" if len(after) else f"-{drop}dB never")
    onset = np.nonzero(envdb > envdb[top] - 30)[0]
    print(f"   envelope: starts {onset[0] * 0.01:.2f}s, peak at {top * 0.01:.2f}s, after it " + ", ".join(falls))
    # The envelope in 0.1 s steps, as a sparkline of dB under the peak.
    steps = envdb[::10] - envdb[top]
    print("   level/0.1s: " + " ".join(f"{max(v, -60):.0f}" for v in steps[:60]))
    spec = np.abs(np.fft.rfft(m * np.hanning(len(m))))
    f = np.fft.rfftfreq(len(m), 1 / sr)
    power = spec ** 2
    total = power.sum() + 1e-12
    shares = [power[(f >= a) & (f < b)].sum() / total * 100 for a, b in BANDS]
    print("   bands %<120 120-400 400-1.5k 1.5-4k >4k: " + " ".join(f"{v:5.1f}" for v in shares))
    n = 8192
    wf = np.fft.rfftfreq(n, 1 / sr)
    for t in np.arange(max(0.0, onset[0] * 0.01), len(m) / sr - n / sr, max(0.15, (len(m) / sr) / 10)):
        i = int(t * sr)
        w = m[i:i + n]
        if np.sqrt(np.mean(w ** 2)) < 10 ** ((envdb[top] - 40) / 20):
            continue
        s = np.abs(np.fft.rfft(w * np.hanning(n)))
        p = s ** 2
        cen = (wf * p).sum() / (p.sum() + 1e-12)
        band = (wf > 40) & (wf < 8000)
        idx = np.argsort(s[band])[::-1]
        peaks = []
        for k in idx:
            fk = wf[band][k]
            if all(abs(fk - q) > 25 for q in peaks):
                peaks.append(fk)
            if len(peaks) == 6:
                break
        f0, share = f0_of(s, wf)
        print(f"   {t:5.2f}s level {db(np.sqrt(np.mean(w ** 2))) - envdb[top]:+5.1f}  centroid {cen:5.0f} Hz  peaks "
              + ",".join(f"{q:.0f}" for q in sorted(peaks)) + f"  f0 {f0:.0f} Hz (harmonic share {share:.2f})")


if __name__ == "__main__":
    for path in sys.argv[1:]:
        measure(path)
