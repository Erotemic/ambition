#!/usr/bin/env python3
"""Check that no new prop paints the walks of a built structure.

A prop is a picture. A gallery, a stair, a catwalk or a scaffold is not: its
walks are one-way or solid cells, and its posts, beams and railings are cells
of the `Structure` IntGrid layer, which the room's theme draws
(`tools/ambition_ldtk_tools/ambition_ldtk_tools/area/structure.py`).
A prop drawn over walks hides that and must be redrawn each time a walk moves.

This check reads every world under `game/ambition_map_assets/ambition_content/worlds/`.
A placed `Prop` is OVER WALKS when its box holds a walk top (a run of at least
`MIN_RUN` solid or one-way cells, each with an open cell above it, above the
bottom of the box, with most of its length in the box) or a ladder cell.

`props_over_walks.txt` (next to this file) lists each kind that may do so now,
with its class:

    structure   reviewed: rebuild it as cells, then delete the row
    scenery     reviewed: it stays a prop (a tree, a ship, a tower with a cabin)
    unreviewed  not yet looked at
    converted   rebuilt as cells: it must not be placed again

The check fails when a kind over walks is not in the list, or when a
`converted` kind is placed. A listed kind that is no longer over walks is
reported, so its row can go.

    python3 scripts/checks/check_props_over_walks.py            # check
    python3 scripts/checks/check_props_over_walks.py --census   # every kind over walks, with its rooms
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORLDS = ROOT / "game/ambition_map_assets/ambition_content/worlds"
BASELINE = Path(__file__).with_name("props_over_walks.txt")
CLASSES = {"structure", "scenery", "unreviewed", "converted"}
MIN_RUN = 3
WALKS = (1, 2)


def over_walks(worlds: Path) -> dict[str, list[str]]:
    """Each prop kind over walks -> the `world/room` of each placement."""
    found: dict[str, list[str]] = defaultdict(list)
    for path in sorted(worlds.glob("*.ldtk")):
        project = json.loads(path.read_text())
        for level in project.get("levels", []):
            layers = {layer["__identifier"]: layer for layer in level.get("layerInstances") or []}
            collision = layers.get("Collision")
            if not collision:
                continue
            grid, c_wid, c_hei = collision["__gridSize"], collision["__cWid"], collision["__cHei"]
            cells = collision["intGridCsv"]

            def at(cx: int, cy: int) -> int:
                return cells[cy * c_wid + cx] if 0 <= cx < c_wid and 0 <= cy < c_hei else 0

            tops = []
            for cy in range(c_hei):
                cx = 0
                while cx < c_wid:
                    if at(cx, cy) in WALKS and at(cx, cy - 1) not in WALKS:
                        start = cx
                        while cx < c_wid and at(cx, cy) in WALKS and at(cx, cy - 1) not in WALKS:
                            cx += 1
                        if cx - start >= MIN_RUN:
                            tops.append((cy * grid, start * grid, cx * grid))
                    else:
                        cx += 1
            climbable = layers.get("Climbable")
            ladders = []
            if climbable:
                width, size = climbable["__cWid"], climbable["__gridSize"]
                ladders = [((i % width) * size, (i // width) * size)
                           for i, value in enumerate(climbable["intGridCsv"]) if value == 1]
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances", []):
                    if entity["__identifier"] != "Prop":
                        continue
                    fields = {f["__identifier"]: f["__value"] for f in entity.get("fieldInstances", [])}
                    x, y = entity["px"]
                    w, h = entity["width"], entity["height"]
                    walk = any(y + 4 <= top <= y + h - 12 and min(x + w, x1) - max(x, x0) >= 0.6 * (x1 - x0)
                               for top, x0, x1 in tops)
                    rung = any(x <= lx < x + w and y <= ly < y + h - 8 for lx, ly in ladders)
                    if walk or rung:
                        found[str(fields.get("kind"))].append(f"{path.stem}/{level['identifier']}")
    return found


def load_baseline(path: Path) -> dict[str, str]:
    rows: dict[str, str] = {}
    for number, line in enumerate(path.read_text().splitlines(), 1):
        text = line.split("#", 1)[0].strip()
        if not text:
            continue
        kind, _, cls = text.partition(" ")
        cls = cls.strip()
        if cls not in CLASSES:
            raise SystemExit(f"{path.name}:{number}: class {cls!r} is not one of {sorted(CLASSES)}")
        rows[kind] = cls
    return rows


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--census", action="store_true", help="print every kind over walks and its rooms")
    args = parser.parse_args(argv)
    found = over_walks(WORLDS)
    baseline = load_baseline(BASELINE)
    if args.census:
        for kind in sorted(found):
            print(f"{kind:44s} {baseline.get(kind, 'NOT LISTED'):11s} {', '.join(sorted(set(found[kind])))}")
        print(f"{len(found)} kinds over walks", file=sys.stderr)
        return 0
    failures = []
    for kind, rooms in sorted(found.items()):
        cls = baseline.get(kind)
        if cls is None:
            failures.append(f"{kind}: a prop over walks in {', '.join(sorted(set(rooms)))}. Build its walks, posts, "
                            "beams and railings as cells (a `Supports` box, or the Structure layer), or list it in "
                            f"{BASELINE.name} as scenery if it is a picture, not a structure.")
        elif cls == "converted":
            failures.append(f"{kind}: rebuilt as cells, but placed again in {', '.join(sorted(set(rooms)))}.")
    stale = sorted(kind for kind, cls in baseline.items() if cls != "converted" and kind not in found)
    for kind in stale:
        print(f"note: {kind} is listed in {BASELINE.name} but is no longer over walks: delete its row")
    counts = defaultdict(int)
    for kind in found:
        counts[baseline.get(kind, "not listed")] += 1
    summary = ", ".join(f"{n} {cls}" for cls, n in sorted(counts.items()))
    if failures:
        print("\n".join(failures))
        print(f"FAIL: {len(failures)} prop kind(s) over walks ({summary})")
        return 1
    print(f"OK: {len(found)} prop kinds over walks, each listed ({summary})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
