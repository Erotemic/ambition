#!/usr/bin/env python3
"""Which placed props are the wrong size beside a person?

A prop has the size of its placement in a room, in world units. This reads the
name of each placed prop, finds the kind of thing it is, and compares its height
with the real height of that thing in centimetres, at the scale of the game
(`world_units_per_metre` in the character catalog). It is a list to look at and
not a rule: a cartoon can have a large chair, and a name can mislead.

    python scripts/measure/measure_prop_scale.py                 each kind
    python scripts/measure/measure_prop_scale.py --rooms math_   the worst in some rooms
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
from content_tables import units_per_metre  # noqa: E402

CATALOG = REPO / "game/ambition_content/assets/data/character_catalog.ron"
WORLDS = "game/ambition_map_assets/ambition_content/worlds/*.ldtk"
#: The last word of a prop's name, and the usual height of the thing in cm.
REAL_CM = {"door": 215, "chair": 90, "armchair": 100, "stool": 60, "bench": 85, "table": 75, "desk": 78, "bed": 110, "nightstand": 60,
           "dresser": 150, "wardrobe": 200, "cabinet": 180, "bookcase": 210, "stove": 95, "piano": 125, "barrel": 90, "crate": 80,
           "mailbox": 120, "easel": 170, "trunk": 60, "luggage": 60, "radiator": 80, "washstand": 90, "sink": 90, "telephone": 25}


def placed():
    """(room, prop, width, height) of each placement."""
    seen = set()
    for path in sorted(glob.glob(str(REPO / WORLDS))):
        real = os.path.realpath(path)
        if real in seen:
            continue
        seen.add(real)
        for level in json.loads(Path(path).read_text())["levels"]:
            for layer in level.get("layerInstances") or []:
                for entity in layer["entityInstances"]:
                    if entity["__identifier"] != "Prop":
                        continue
                    for item in entity["fieldInstances"]:
                        kind = re.fullmatch(r"(?:[a-z0-9]+_)*?([a-z]+)", item["__value"]) if isinstance(item["__value"], str) else None
                        if kind and kind[1] in REAL_CM:
                            yield level["identifier"], item["__value"], kind[1], entity["width"], entity["height"]
                            break


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--rooms", help="the start of the rooms' names")
    parser.add_argument("--over", type=float, default=1.35, help="how many times its real height is too large (1.35)")
    options = parser.parse_args()
    scale = units_per_metre(CATALOG)
    ratio = lambda kind, height: height / scale * 100 / REAL_CM[kind]
    rows = [row for row in placed() if not options.rooms or row[0].startswith(options.rooms)]
    if options.rooms:
        found = defaultdict(list)
        for room, name, kind, _w, height in rows:
            if ratio(kind, height) > options.over or ratio(kind, height) < 1 / options.over:
                found[name, kind, height].append(room)
        for (name, kind, height), rooms in sorted(found.items(), key=lambda q: -ratio(q[0][1], q[0][2])):
            print(f"x{ratio(kind, height):4.2f}  {name}: {height / scale * 100:.0f} cm high, a {kind} is about {REAL_CM[kind]}  ({len(rooms)}: {', '.join(sorted(set(rooms))[:4])})")
        print(f"{len(rows)} props of a known kind, {sum(map(len, found.values()))} more than x{options.over} from their real height")
        return 0
    kinds = defaultdict(list)
    for _room, _name, kind, _w, height in rows:
        kinds[kind].append(ratio(kind, height))
    print(f"scale: {scale} units for each metre")
    for kind, values in sorted(kinds.items(), key=lambda q: -statistics.median(q[1])):
        print(f"{kind:11} {len(values):4} placed, median x{statistics.median(values):4.2f} of {REAL_CM[kind]} cm, {sum(v > options.over for v in values)} too large, {sum(v < 1 / options.over for v in values)} too small")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
