#!/usr/bin/env python3
"""Change catalog rows from a height in world units to a height in centimetres.

    python scripts/maintenance/state_heights_in_cm.py npc_hotel_bellhop npc_davy_hylbert

The rescaling campaign (docs/planning/game/rescaling-campaign.md) moves the cast
one place at a time. A row that states `standing_height` has the old size. This
writes `height_cm` in its place: the centimetres of the comment over it when the
comment agrees with the number, or the number at the old scale (48 units were
124 cm). The game then sizes the character with `world_units_per_metre`. A row
that already states `height_cm` does not change, so a second run is safe.

The moves of the character grow with the body, in the same run. A move table
states the real size of each attack in world units, and it stays so: there is no
hidden scale between the file and the game. The places and sizes that are on the
body change (hit volumes, anchors, grabs, where an effect is drawn and how large
it is). Times, damage, speeds, launches and the distances a move travels do not.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DATA = REPO / "game/ambition_content/assets/data"
CHARACTERS = DATA / "characters"
sys.path.insert(0, str(REPO / "scripts" / "lib"))
from content_tables import CATALOG, units_per_metre  # noqa: E402

OLD_CM_PER_UNIT = 124 / 48
#: A shared swing for small bodies, and the same swing with the arm of a person.
PERSON_SWINGS = {"striker_swipe": "person_swipe", "brute_lunge": "person_lunge"}
STATED = re.compile(r"((?:^ *//[^\n]*\n)*)^( *)standing_height: Some\(([\d.]+)\),", re.M)


def changed(text: str, name: str) -> tuple[str, str]:
    """The new text of a row's file, and what was done."""
    if re.search(r"^ *height_cm: Some", text, re.M):
        return text, "is in centimetres"
    found = STATED.findall(text)
    if len(found) != 1:
        return text, f"NOT CHANGED: {len(found)} heights in the file"
    notes, indent, units = found[0]
    cm = float(units) * OLD_CM_PER_UNIT
    comment = re.search(r"\b(\d{2,3}) cm\b", notes)
    if comment and abs(float(comment[1]) - cm) <= 2:
        cm = float(comment[1])
    # A comment that only restates the height is not necessary now.
    kept = re.sub(r"^ *// *\d{2,3} cm\.? *\n", "", notes, flags=re.M)
    return STATED.sub(lambda _m: f"{kept}{indent}height_cm: Some({round(cm)}.0),", text), f"{units} units -> {round(cm)} cm"


NUMBER = r"-?\d+(?:\.\d+)?"
#: A pair that is a place or a size on the body.
PLACE = re.compile(rf'("?\b(?:offset|half_extents|anchor|hold_offset)"?: (?:Some\()?[(\[]\s*)({NUMBER})(,\s*)({NUMBER})')
RADIUS = re.compile(rf"(\bradius: )({NUMBER})")
#: How far a counter strikes back, and the gap that a teleport leaves behind a foe.
REACH = re.compile(rf'(riposte_strike"(?:(?!\bkey:)[\s\S]){{0,2500}}?"reach": |"behind_gap": )({NUMBER})')
EFFECT = re.compile(r"\bVfx\((?:[^()]|\([^()]*\))*\)")
AT = re.compile(rf"(\bat: \()({NUMBER})(, *)({NUMBER})")
SIZE = re.compile(rf"(\bscale: )({NUMBER})")


def block_of(text: str, name: str) -> tuple[int, int] | None:
    """The entity of `name` in a move table: from its `(` to the `)` that closes it."""
    found = re.search(rf'\(\s*id: "{re.escape(name)}",', text)
    if found is None:
        return None
    depth = 0
    # A string, a comment or a bracket: the brackets in the first two do not count.
    for piece in re.finditer(r'"(?:[^"\\]|\\.)*"|//[^\n]*|[()\[\]{}]', text[found.start():]):
        depth += {"(": 1, "[": 1, "{": 1, ")": -1, "]": -1, "}": -1}.get(piece[0], 0)
        if depth == 0 and piece[0] == ")":
            return found.start(), found.start() + piece.end()
    raise ValueError(f"{name}: the entity does not close")


def grown(block: str, ratio: float) -> str:
    """The moves of an entity on a body `ratio` times the size."""
    by = lambda number, digits=1: f"{float(number) * ratio:.{digits}f}"
    pair = lambda m: f"{m[1]}{by(m[2])}{m[3]}{by(m[4])}"
    one = lambda m: f"{m[1]}{by(m[2])}"
    effect = lambda m: SIZE.sub(lambda n: f"{n[1]}{by(n[2], 2)}", AT.sub(pair, m[0]))
    return EFFECT.sub(effect, RADIUS.sub(one, PLACE.sub(pair, REACH.sub(one, block))))


#: A move that is for what is over the body, or for the air. It can pass over Scout.
OVERHEAD = re.compile(r"_up\b|_up_|^air_|_air\b|_air_|overhead|rafter|updraft|uppercut|_lift|_climb|_exit|strung_up|flick|birthday|public_key|pressure_release|"
                      r"derrick|jack_stand|cell_birth|causal_cone|fixed_point|room_shift|pummel|throw|the_line")
#: Scout is 48 units, and the top of what can be hurt is 38. A forward attack comes down to this, so it also hits him when he crouches.
LOW = 20.0
MOVE = re.compile(r'\n\s+id: "([a-z0-9_]+)"')
RECT = re.compile(rf"(Rect\(\s*offset: \(\s*{NUMBER},\s*)({NUMBER})(,?\s*\),\s*half_extents: \(\s*{NUMBER},\s*)({NUMBER})")


#: A grab, with its box: what a capture reaches.
GRAB = re.compile(r'capture_attempt"[\s\S]*?\}\)')
OFFSET = re.compile(rf'("offset": \[\s*{NUMBER},\s*)({NUMBER})')
HALF = re.compile(rf'("half_extents": \[\s*{NUMBER},\s*)({NUMBER})')


def reaches_down(block: str, height: float) -> tuple[str, list[str]]:
    """The moves of a body `height` units high, with the lower edge of each
    forward attack at `LOW`. The top of the attack does not change."""
    starts = [(m.start(), m[1]) for m in MOVE.finditer(block)] + [(len(block), None)]
    out, done = [block[:starts[0][0]]], []
    for (start, move), (end, _next) in zip(starts, starts[1:]):
        def lower(m: re.Match) -> str:
            y, half = float(m[2]), float(m[4])
            over = height / 2 - y - half - LOW
            if over <= 4.0:
                return m[0]
            done.append(move)
            return f"{m[1]}{y + over / 2:.1f}{m[3]}{half + over / 2:.1f}"

        def lower_grab(m: re.Match) -> str:
            offset, half = OFFSET.search(m[0]), HALF.search(m[0])
            if not offset or not half:
                return m[0]
            over = height / 2 - float(offset[2]) - float(half[2]) - LOW
            if over <= 4.0:
                return m[0]
            done.append(move)
            text = OFFSET.sub(lambda n: f"{n[1]}{float(n[2]) + over / 2:.1f}", m[0])
            return HALF.sub(lambda n: f"{n[1]}{float(n[2]) + over / 2:.1f}", text)

        part = GRAB.sub(lower_grab, block[start:end]) if "_air" not in move else block[start:end]
        # The windows hold what hits. An event can put a shape far from the body.
        out.append(part if OVERHEAD.search(move) else RECT.sub(lower, part))
    return "".join(out), sorted(set(done))


def grow_moves(name: str, ratio: float, height: float) -> str:
    """Change the character's own move table. Returns what was done."""
    for path in sorted((DATA / "movesets").glob("*.ron")):
        text = path.read_text(encoding="utf-8")
        found = block_of(text, name)
        if found:
            start, end = found
            moves, lowered = reaches_down(grown(text[start:end], ratio), height)
            path.write_text(text[:start] + moves + text[end:], encoding="utf-8")
            return f", and its moves in {path.name} x{ratio:.3f}, {len(lowered)} of them made to reach down to Scout"
    return ""


def main(names: list[str]) -> int:
    if not names:
        print(__doc__)
        return 2
    failed = False
    for name in names:
        path = CHARACTERS / f"{name}.ron"
        if not path.is_file():
            print(f"{name}: no file {path.relative_to(REPO)}")
            failed = True
            continue
        text, done = changed(path.read_text(encoding="utf-8"), name)
        path.write_text(text, encoding="utf-8")
        failed |= done.startswith("NOT")
        units = re.match(r"([\d.]+) units -> (\d+) cm", done)
        if units:
            scale = units_per_metre(DATA / CATALOG)
            done += grow_moves(name, float(units[2]) * scale / 100 / float(units[1]), float(units[2]) * scale / 100)
            for small, person in PERSON_SWINGS.items():
                if f'default_action_set: "{small}"' in text:
                    path.write_text(text.replace(f'default_action_set: "{small}"', f'default_action_set: "{person}"'), encoding="utf-8")
                    done += f", and `{person}`"
        print(f"{name}: {done}")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
