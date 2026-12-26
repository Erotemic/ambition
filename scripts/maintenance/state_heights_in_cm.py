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
    return EFFECT.sub(effect, RADIUS.sub(one, PLACE.sub(pair, block)))


def grow_moves(name: str, ratio: float) -> str:
    """Change the character's own move table. Returns what was done."""
    for path in sorted((DATA / "movesets").glob("*.ron")):
        text = path.read_text(encoding="utf-8")
        found = block_of(text, name)
        if found:
            start, end = found
            path.write_text(text[:start] + grown(text[start:end], ratio) + text[end:], encoding="utf-8")
            return f", and its moves in {path.name} x{ratio:.3f}"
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
            done += grow_moves(name, float(units[2]) * scale / 100 / float(units[1]))
            for small, person in PERSON_SWINGS.items():
                if f'default_action_set: "{small}"' in text:
                    path.write_text(text.replace(f'default_action_set: "{small}"', f'default_action_set: "{person}"'), encoding="utf-8")
                    done += f", and `{person}`"
        print(f"{name}: {done}")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
