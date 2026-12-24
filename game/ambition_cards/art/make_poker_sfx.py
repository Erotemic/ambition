"""Write the poker table's sound cues as SFX renderer recipes.

The cues are made of short noise bursts and tones: a card's snap is filtered
noise, a clay chip's clack is two high tones that die at once, a riffle is
many snaps close together. A cue of many events is easier to write as a loop
than by hand, so this script writes the YAML:

    python3 game/ambition_cards/art/make_poker_sfx.py
    ./scripts/regen/sfx.sh --only-missing

It writes tools/ambition_sfx_renderer/sounds/active/poker.*.sfx.yaml.
`ambition_cards::sounds` plays them by these ids.
"""

from __future__ import annotations

import random
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
OUT = REPO / "tools" / "ambition_sfx_renderer" / "sounds" / "active"


def noise(name, start, dur, color="pink", gain=-12.0, hz=None, q=0.9, attack=0.3, hp=None):
    layer = {
        "name": name,
        "kind": "noise_burst",
        "color": color,
        "gain_db": round(gain, 1),
        "start_ms": round(start, 1),
        "duration_ms": round(dur, 1),
        "envelope": {"attack_ms": attack, "hold_ms": 1, "release_ms": round(max(1.0, dur - attack - 1), 1)},
    }
    effects = []
    if hz:
        effects.append({"effect": "bandpass", "hz": round(hz), "q": q})
    if hp:
        effects.append({"effect": "highpass", "cutoff_hz": hp})
    if effects:
        layer["effects"] = effects
    return layer


def tone(name, start, dur, hz, gain=-16.0, wave="sine", attack=0.3):
    return {
        "name": name,
        "kind": "synth_tone",
        "waveform": wave,
        "frequency_hz": round(hz, 1),
        "gain_db": round(gain, 1),
        "start_ms": round(start, 1),
        "duration_ms": round(dur, 1),
        "envelope": {"attack_ms": attack, "hold_ms": 1, "release_ms": round(max(1.0, dur - attack - 1), 1)},
    }


def clack(prefix, start, rng, gain=0.0):
    """A clay chip landing on another: a very high click and two short rings,
    nearly all of it above 4 kHz, gone in about 30 ms."""
    pitch = rng.uniform(0.92, 1.08)
    return [
        noise(f"{prefix}_click", start, 6, color="white", gain=-12 + gain, hz=7000 * pitch, q=1.0),
        tone(f"{prefix}_ring", start, 22, 5200 * pitch, gain=-21 + gain),
        tone(f"{prefix}_ring2", start, 14, 7900 * pitch, gain=-25 + gain),
    ]


def snap(prefix, start, rng, gain=0.0, bright=1.0):
    """A card set down: a bright snap (most of it above 4 kHz), the paper
    under it, and a small thud of the felt; all gone in about 60 ms."""
    return [
        noise(f"{prefix}_snap", start, 14, color="white", gain=-5 + gain, hz=5500 * bright * rng.uniform(0.9, 1.1), q=0.7),
        noise(f"{prefix}_paper", start + 1, 22, color="pink", gain=-20 + gain, hz=1100, q=0.6),
        noise(f"{prefix}_thud", start, 24, color="brown", gain=-21 + gain, hz=180, q=0.7),
    ]


def slide(prefix, start, rng, gain=0.0):
    """A card dealt across the felt: a soft low thump where it lands (most of
    it under 400 Hz) and a short hiss of its edge; about 45 ms."""
    pitch = rng.uniform(0.9, 1.12)
    return [
        noise(f"{prefix}_felt", start, 44, color="brown", gain=-8 + gain, hz=110 * pitch, q=0.7, attack=4),
        noise(f"{prefix}_body", start + 2, 30, color="pink", gain=-17 + gain, hz=300 * pitch, q=0.7),
        noise(f"{prefix}_edge", start, 26, color="white", gain=-24 + gain, hz=6000 * pitch, q=0.6, attack=6),
    ]


POST = [
    {"effect": "highpass", "cutoff_hz": 90},
    {"effect": "lowpass", "cutoff_hz": 9000},
    {"effect": "fade_edges", "fade_in_ms": 0.2, "fade_out_ms": 8},
    {"effect": "normalize_peak", "target_db": -14},
]


def cue(cid, duration, layers, seed, post=None):
    return {
        "schema": "ambition.sfxir.v1",
        "id": cid,
        "duration_ms": duration,
        "render": {"sample_rate": 48000, "channels": 2, "seed": seed, "buffer_size": 128},
        "layers": layers,
        "postprocess": post or POST,
    }


def cues():
    rng = random.Random(77)
    out = []
    # A card leaves the deck and lands: one cue per card, three takes
    # (`<cue>.01` ...), of which playback chooses one and varies its pitch,
    # so a deal of many cards is not one sound repeated.
    for take, seed in ((".01", 4101), (".02", 4121), (".03", 4122)):
        out.append(cue(f"poker.card.deal{take}", 110, slide("land", 6, rng), seed))
    # A card turned over and set down: a snap, three takes.
    for take, seed in ((".01", 4102), (".02", 4123), (".03", 4124)):
        out.append(cue(f"poker.card.flip{take}", 90, snap("flip", 0, rng, bright=rng.uniform(0.95, 1.1)), seed))
    # The cards shown at a showdown: fanned out (a rising whirr of edges in
    # the low mids), then set down.
    layers = []
    for i in range(9):
        at = 30 + 260 * (1 - (1 - i / 8) ** 1.6)
        layers.append(noise(f"fan{i}", at, 40, color="pink", gain=-20 + 1.2 * i, hz=260 * rng.uniform(0.85, 1.15), q=0.7, attack=8))
    layers += snap("down", 330, rng, gain=-2)
    out.append(cue("poker.card.reveal", 420, layers, 4103))
    # The riffle: bursts of bright snaps over a low body of the cards, three
    # passes, then the bridge, a soft rush.
    layers = []
    t = 0.0
    for burst in range(3):
        for i in range(9):
            layers += snap(f"r{burst}_{i}", t, rng, gain=-9 + rng.uniform(-2, 1) + 0.4 * i, bright=rng.uniform(1.1, 1.4))
            t += 11 + rng.uniform(-2, 2)
        layers.append(noise(f"body{burst}", t - 100, 110, color="brown", gain=-3, hz=110, q=0.6, attack=20))
        t += 140
    layers.append(noise("bridge", t, 220, color="pink", gain=-18, hz=3600, q=0.5, attack=30))
    out.append(cue("poker.card.shuffle", int(t + 260), layers, 4104))
    # Cards shoved away across the felt: a bright scrape (mostly above
    # 1.5 kHz) that swells and fades over about 0.35 s, then they stop.
    out.append(cue("poker.card.fold", 420, [
        noise("scrape", 0, 330, color="white", gain=-13, hz=5000, q=1.2, attack=60, hp=2000),
        noise("scrape2", 120, 220, color="white", gain=-17, hz=3000, q=1.2, attack=30, hp=1800),
    ] + snap("stop", 300, rng, gain=-8, bright=0.9), 4105))
    # One chip set down.
    out.append(cue("poker.chip.clack", 80, clack("one", 0, rng), 4106))
    # A bet: a few chips set down on the stack in a quick run, a soft knock
    # of the stack on the felt under them.
    layers = [noise("stack", 0, 40, color="brown", gain=-4, hz=220, q=0.7)]
    for i, at in enumerate([0, 30, 52, 82]):
        layers += clack(f"c{i}", at, rng, gain=-1.5 * i)
    out.append(cue("poker.chip.bet", 160, layers, 4107))
    # The pot gathered: chips raked over the felt (a low rumble, most of
    # the energy) with many clicks over it.
    layers = [noise("rake", 0, 480, color="brown", gain=0, hz=250, q=0.6, attack=40)]
    for i in range(16):
        layers += clack(f"g{i}", rng.uniform(20, 440), rng, gain=-12 - rng.uniform(0, 5))
    out.append(cue("poker.chip.gather", 540, layers, 4108))
    # All in: a stack pushed over, a low thump and a cascade.
    layers = [tone("thump", 0, 160, 70, gain=-10), noise("push", 0, 260, color="brown", gain=-12, hz=700, q=0.5, attack=20)]
    for i in range(20):
        layers += clack(f"a{i}", 30 + i * 18 + rng.uniform(-6, 6), rng, gain=-4 - i * 0.25)
    out.append(cue("poker.chip.all_in", 520, layers, 4109))
    # A check: two knuckles on the wood.
    knock = lambda p, at, g: [  # noqa: E731
        noise(f"{p}_oak", at, 19, color="brown", gain=-10 + g, hz=570, q=0.8),
        noise(f"{p}_edge", at, 12, color="pink", gain=-18 + g, hz=1340, q=0.8),
        tone(f"{p}_board", at + 1, 46, 310, gain=-18 + g),
    ]
    out.append(cue("poker.check", 200, knock("k1", 0, 0) + knock("k2", 110, -2), 4110))
    # The viewer's turn: two soft notes, a saloon piano's high end.
    out.append(cue("poker.turn", 420, [tone("n1", 0, 260, 784, gain=-16, wave="triangle", attack=2), tone("n2", 120, 300, 1175, gain=-18, wave="triangle", attack=2)], 4111))
    # A pot won: chips raked in under a rising run of notes.
    layers = [noise("rake", 0, 420, color="brown", gain=-16, hz=900, q=0.5, attack=40)]
    for i in range(10):
        layers += clack(f"w{i}", 40 + i * 34, rng, gain=-8)
    for i, hz in enumerate([523.3, 659.3, 784.0, 1046.5]):
        layers.append(tone(f"note{i}", 120 + i * 90, 420 - i * 40, hz, gain=-15, wave="triangle", attack=2))
    out.append(cue("poker.win", 800, layers, 4112))
    # The session is over: a short falling figure.
    layers = [tone(f"end{i}", i * 140, 380, hz, gain=-16, wave="triangle", attack=3) for i, hz in enumerate([784.0, 659.3, 523.3])]
    out.append(cue("poker.session_over", 760, layers, 4113))
    return out


def dump(value, indent=0):
    """YAML for these plain values (the renderer reads YAML; this avoids a
    dependency on a YAML writer)."""
    pad = "  " * indent
    if isinstance(value, dict):
        lines = []
        for k, v in value.items():
            if isinstance(v, (dict, list)) and v:
                lines.append(f"{pad}{k}:")
                lines.append(dump(v, indent + (0 if isinstance(v, list) else 1)))
            else:
                lines.append(f"{pad}{k}: {scalar(v)}")
        return "\n".join(lines)
    if isinstance(value, list):
        lines = []
        for item in value:
            if isinstance(item, dict):
                inner = dump(item, indent + 1).split("\n")
                lines.append(f"{pad}- {inner[0].strip()}")
                lines.extend(inner[1:])
            else:
                lines.append(f"{pad}- {scalar(item)}")
        return "\n".join(lines)
    return pad + scalar(value)


def scalar(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, float) and v.is_integer():
        return str(int(v))
    return str(v)


def main():
    for c in cues():
        path = OUT / f"{c['id']}.sfx.yaml"
        path.write_text(dump(c) + "\n")
        print(path.relative_to(REPO))


if __name__ == "__main__":
    main()
