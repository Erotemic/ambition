#!/usr/bin/env python3
"""Change catalog rows from a height in world units to a height in centimetres.

    python scripts/maintenance/state_heights_in_cm.py npc_hotel_bellhop npc_davy_hylbert

The rescaling campaign (docs/planning/game/rescaling-campaign.md) moves the cast
one place at a time. A row that states `standing_height` has the old size. This
writes `height_cm` in its place: the centimetres of the comment over it when the
comment agrees with the number, or the number at the old scale (48 units were
124 cm). The game then sizes the character with `world_units_per_metre`. A row
that already states `height_cm` does not change, so a second run is safe.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CHARACTERS = REPO / "game/ambition_content/assets/data/characters"
OLD_CM_PER_UNIT = 124 / 48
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
        print(f"{name}: {done}")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
