#!/usr/bin/env python3
"""Which attacks from the ground go over Scout?

Scout is short, and his head cannot be hurt: only the part of his body under
the top inset of his hurtbox can. A tall character whose attack is level with
its own chest passes over him, and the blade goes through his face with no
damage (found 2026-12-26, when the fighters became 25% larger). For each move
table this takes the lowest point of each move over the floor, when its owner
stands, and lists the moves that do not come down to him.

    python scripts/measure/measure_strikes_over_scout.py             the enemies
    python scripts/measure/measure_strikes_over_scout.py --all       each character

A move for a foe in the air, a leap and a shot are not faults. Read the list.
The volumes are those of the file: an attack that is drawn from the art of its
owner can be different.
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

try:
    import yaml
except ImportError:
    yaml = None

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "scripts/lib"), str(REPO / "scripts/maintenance")]
from content_tables import CATALOG, height_in_units, units_per_metre  # noqa: E402
from state_heights_in_cm import GRAB, HALF, OFFSET, block_of  # noqa: E402

DATA = REPO / "game/ambition_content/assets/data"
SCOUT, STANDARD = "player_robot_v3", 48.0
N = r"(-?[\d.]+)"
PAIR = rf"\(\s*{N},\s*{N},?\s*\)"
PIECE = re.compile(rf'\n\s+id: "([a-z0-9_]+)"|Rect\(\s*offset: {PAIR},\s*half_extents: {PAIR}|Circle\(\s*offset: {PAIR},\s*radius: {N}')
AIR = re.compile(r"_air_|_up_|_climb|_rising_up|aerial")


SHEETS = REPO / "game/ambition_content_library/generated/runtime/full"


def drawn_low(row: str, height: float) -> dict[str, float]:
    """How low the drawn strike of each clip comes, over the floor: the sheet's
    hit box, which a `geometry: Sprite` volume uses in place of its own shape
    and which grows with the body. Empty with no published sheet or no yaml."""
    named = re.search(r'manifest: "([^"]+)\.ron"', row)
    path = SHEETS / "sprites" / f"{Path(named[1]).name}.yaml" if named else None
    if yaml is None or path is None or not path.is_file():
        return {}
    metrics = (yaml.load(path.read_text(encoding="utf-8"), Loader=yaml.CSafeLoader) or {}).get("body_metrics") or {}
    body, feet = metrics.get("body_pixel_bbox"), metrics.get("feet_pixel")
    if not body or not feet:
        return {}
    unit = height / body["h"]
    drawn = {}
    for clip, parts in (metrics.get("animations") or {}).items():
        box = (parts.get("hitbox") or {}).get("bbox")
        if box:
            _x, y, _w, h = (box[k] for k in "xywh") if isinstance(box, dict) else box
            drawn[clip] = (feet["y"] - y - h) * unit
    return drawn


def scouts_top() -> float:
    """The top of what can be hurt of Scout, over the floor."""
    row = (DATA / "characters" / f"{SCOUT}.ron").read_text(encoding="utf-8")
    inset = re.search(r"hurtbox_insets: Some\(\([^)]*top: ([\d.]+)", row)
    return STANDARD * (1 - float(inset[1]))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--all", action="store_true", help="also those with no `enemy` tag")
    options = parser.parse_args()
    top, scale, count = scouts_top(), units_per_metre(DATA / CATALOG), 0
    tables = [(path, path.read_text(encoding="utf-8")) for path in sorted((DATA / "movesets").glob("*.ron"))]
    print(f"Scout can be hurt up to {top:.0f} units over the floor")
    for path in sorted((DATA / "characters").glob("*.ron")):
        row, name = path.read_text(encoding="utf-8"), path.stem
        if not options.all and '"enemy"' not in row:
            continue
        height = height_in_units(row, scale) or STANDARD
        for table, text in tables:
            found = block_of(text, name)
            if not found:
                continue
            lowest, move, drawn = {}, None, drawn_low(row, height)
            for piece in PIECE.finditer(text[found[0]:found[1]]):
                if piece[1]:
                    move = piece[1]
                    continue
                y, half = (float(piece[3]), float(piece[5])) if piece[2] else (float(piece[7]), float(piece[8]))
                lowest[move] = min(lowest.get(move, 1e9), height / 2 - y - half)
            for move in lowest:
                span = block_of(text[found[0]:found[1]], move)
                body = text[found[0]:found[1]][slice(*span)] if span else ""
                clip = re.search(r'clip: "([^"]+)"', body)
                if "geometry: Sprite" in body and clip and clip[1] in drawn:
                    lowest[move] = min(height / 2, drawn[clip[1]])
            for grab in GRAB.finditer(text, *found):
                offset, half = OFFSET.search(grab[0]), HALF.search(grab[0])
                named = [m[1] for m in re.finditer(r'\n\s+id: "([a-z0-9_]+)"', text[found[0]:grab.start()])]
                if offset and half and named:
                    lowest[f"{named[-1]} (grab)"] = height / 2 - float(offset[2]) - float(half[2])
            for move, low in lowest.items():
                if low > top and not AIR.search(move or ""):
                    count += 1
                    print(f"  {name}: {move} comes down to {low:.0f}  ({table.name})")
    print(f"{count} moves go over him")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
