"""Write the poker table's sound cues as SFX renderer recipes.

The cues are made of short noise bursts and tones: a card's snap is filtered
noise, a clay chip's clack is two high tones that die at once, a riffle is
many snaps close together. A cue of many events is easier to write as a loop
than by hand, so this script writes the YAML:

    python3 game/ambition_poker/art/make_poker_sfx.py
    ./scripts/regen/sfx.sh --only-missing

It writes tools/ambition_sfx_renderer/sounds/active/poker.*.sfx.yaml.
`ambition_poker::sounds` plays them by these ids.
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
    """A clay chip landing on another: a click and two short ringing tones."""
    pitch = rng.uniform(0.92, 1.08)
    return [
        noise(f"{prefix}_click", start, 9, color="white", gain=-14 + gain, hz=4200 * pitch, q=1.2),
        tone(f"{prefix}_ring", start, 38, 2350 * pitch, gain=-20 + gain),
        tone(f"{prefix}_ring2", start, 26, 3720 * pitch, gain=-25 + gain),
    ]


def snap(prefix, start, rng, gain=0.0, bright=1.0):
    """A card's edge: a bright, dry snap with a little paper under it."""
    return [
        noise(f"{prefix}_snap", start, 14, color="white", gain=-12 + gain, hz=3000 * bright * rng.uniform(0.9, 1.1), q=0.8),
        noise(f"{prefix}_paper", start + 2, 34, color="pink", gain=-22 + gain, hz=1500, q=0.6),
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
    # A card leaves the deck and lands: a slide and a soft snap.
    out.append(cue("poker.card.deal", 150, [noise("slide", 0, 90, color="pink", gain=-16, hz=2600, q=0.5)] + snap("land", 92, rng, gain=-4), 4101))
    # A card turned over: one crisp snap.
    out.append(cue("poker.card.flip", 70, snap("flip", 0, rng, bright=1.2), 4102))
    # Two cards flipped onto the felt at a showdown, a beat apart.
    out.append(cue("poker.card.reveal", 200, snap("a", 0, rng, bright=1.1) + snap("b", 95, rng, bright=1.15), 4103))
    # The riffle: snaps close together, faster in the middle, then the
    # bridge, a soft rush.
    layers = []
    t = 0.0
    for i in range(22):
        layers += snap(f"r{i}", t, rng, gain=-8 + rng.uniform(-2, 1), bright=rng.uniform(0.8, 1.1))
        t += 26 - 12 * (1 - abs(i - 11) / 11)
    layers.append(noise("bridge", t + 20, 220, color="pink", gain=-16, hz=1800, q=0.5))
    out.append(cue("poker.card.shuffle", int(t + 260), layers, 4104))
    # Cards tossed away: a whisk of air across the felt.
    out.append(cue("poker.card.fold", 220, [noise("whisk", 0, 200, color="pink", gain=-12, hz=1900, q=0.4, attack=40)] + snap("drop", 150, rng, gain=-10, bright=0.8), 4105))
    # One chip set down.
    out.append(cue("poker.chip.clack", 80, clack("one", 0, rng), 4106))
    # A bet: a few chips set down in a quick run.
    layers = []
    for i, at in enumerate([0, 32, 58, 90]):
        layers += clack(f"c{i}", at, rng, gain=-1.5 * i)
    out.append(cue("poker.chip.bet", 160, layers, 4107))
    # The pot gathered: a slide of chips on felt, many clacks under it.
    layers = [noise("slide", 0, 380, color="brown", gain=-14, hz=900, q=0.5, attack=30)]
    for i in range(14):
        layers += clack(f"g{i}", rng.uniform(20, 380), rng, gain=-6 - rng.uniform(0, 5))
    out.append(cue("poker.chip.gather", 460, layers, 4108))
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
