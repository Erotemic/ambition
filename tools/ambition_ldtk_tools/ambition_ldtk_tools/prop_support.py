"""Props that stand on nothing: a periodic check of the worlds' placements.

A prop's art stands with its feet on the bottom of its box. It floats when
nothing walkable is under that line: no collision cell, solid, one-way
platform, slope, breakable or water, and no other prop's DRAWN top. A decoration
prop is drawn at its sheet's aspect, scaled to fit its box, so its drawn top
can be lower than its box top (a table drawn by its width in a taller box):
what stands on the box top then floats over the table.

Props that hang or are mounted (a bell, a lamp on a bracket, a sign, a wheel
on a wall) are meant to be off the floor; their kinds are listed in
`prop_mounts.json` beside this module (glob patterns); a placement that rests
on something only the room's art draws (a painted shelf) is listed there by
`room:kind`, with its reason; and a placement can say so itself with its
`name` ending in `_hung` or `_mounted`.

    scripts/checks/prop_support.sh [--world WORLD ...] [--room PREFIX] [--gap UNITS]

prints each floating prop (room, iid, kind, its foot and the gap under it)
and exits 1 if there is any. It is a periodic check, not a gate.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
WORLDS = REPO / "game/ambition_map_assets"
PUBLISHED = REPO / "game/ambition_content_library/generated/art_publication"
MOUNTS = Path(__file__).with_name("prop_mounts.json")
#: How far under a foot a surface still holds it (units).
SLACK = 4.0
BBOX = re.compile(r"body_pixel_bbox: Some\(\(x: (\d+), y: (\d+), w: (\d+), h: (\d+)\)\)")


def body_boxes() -> dict[str, tuple[int, int]]:
    """Each published target's body size in sheet pixels (`w, h`)."""
    published = json.loads((PUBLISHED / "published.json").read_text())["files"]
    out = {}
    for key, rows in published.items():
        if not (key.startswith("sprites/full/") and key.endswith("_spritesheet.ron")):
            continue
        row = rows[0] if isinstance(rows, list) else rows
        path = PUBLISHED / row["path"]
        try:
            m = BBOX.search(path.read_text()[:6000])
        except OSError:
            continue
        if m:
            out[key[len("sprites/full/"):-len("_spritesheet.ron")]] = (int(m[3]), int(m[4]))
    return out


def drawn(body, w, h):
    """The drawn width and height of a decoration in a `w` x `h` box."""
    if not body:
        return w, h
    fit = min(w / body[0], h / body[1])
    return body[0] * fit, body[1] * fit


def fields(e):
    return {f["__identifier"]: f.get("__value") for f in e.get("fieldInstances", [])}


def surfaces(level, bodies):
    """`(x0, x1, y)` of everything a prop's foot can rest on in `level`."""
    out = []
    for li in level.get("layerInstances") or []:
        if li["__type"] == "IntGrid" and li["__identifier"] == "Collision":
            g, cw, csv = li["__gridSize"], li["__cWid"], li["intGridCsv"]
            # Each run of cells open above, in a row: one surface.
            for r in range(len(csv) // cw):
                start = None
                for c in range(cw + 1):
                    i = r * cw + c
                    top = c < cw and csv[i] and (r == 0 or not csv[i - cw])
                    if top and start is None:
                        start = c
                    elif not top and start is not None:
                        out.append((start * g, c * g, r * g))
                        start = None
        for e in li.get("entityInstances") or []:
            kind = e["__identifier"]
            x0, y0, w, h = e["px"][0], e["px"][1], e["width"], e["height"]
            # Water holds up what floats on it (a boat, a landing).
            if kind in ("Solid", "OneWayPlatform", "MovingPlatform", "Breakable", "BreakableWall", "WaterVolume"):
                out.append((x0, x0 + w, y0))
            elif kind == "SurfaceChain":
                pts = [tuple(map(float, p.split(","))) for p in str(fields(e).get("points") or "").split(";") if "," in p]
                for (ax, ay), (bx, by) in zip(pts, pts[1:]):
                    steps = max(1, int(abs(bx - ax) // 8))
                    for t in range(steps + 1):
                        x = ax + (bx - ax) * t / steps
                        out.append((x - 4, x + 4, ay + (by - ay) * t / steps))
            elif kind == "Prop":
                f = fields(e)
                if f.get("draw") in (None, "", "Decoration"):
                    dw, dh = drawn(bodies.get(str(f.get("kind"))), w, h)
                    cx = x0 + w / 2
                    out.append((cx - dw / 2, cx + dw / 2, y0 + h - dh, e["iid"]))
                else:
                    out.append((x0, x0 + w, y0, e["iid"]))
    return out


def mounted(kind: str, name: str, patterns, room: str = "", placements=()) -> bool:
    """True when the prop is not asked to stand: its kind hangs or floats by
    design, its placement rests on the room's own art, or its name says so."""
    return (name.endswith(("_hung", "_mounted")) or any(fnmatch.fnmatch(kind, p) for p in patterns)
            or any(fnmatch.fnmatch(f"{room}:{kind}", p) for p in placements))


def floating(level, bodies, patterns, gap_limit, placements=()):
    """Each floating prop of `level`: `(iid, kind, name, foot, gap)`; `gap`
    is None when nothing at all is under it."""
    # Each surface with the prop that draws it, if one does: a prop does
    # not stand on itself.
    floors = [s if len(s) == 4 else (*s, None) for s in surfaces(level, bodies)]
    out = []
    for li in level.get("layerInstances") or []:
        for e in li.get("entityInstances") or []:
            if e["__identifier"] != "Prop":
                continue
            f = fields(e)
            kind, name = str(f.get("kind") or ""), str(f.get("name") or "")
            if mounted(kind, name, patterns, level["identifier"], placements):
                continue
            x0, y0, w, h = e["px"][0], e["px"][1], e["width"], e["height"]
            foot = y0 + h
            a, b = x0 + w * 0.25, x0 + w * 0.75
            # A foot at the room's floor stands on the room (a pit's lava,
            # a wall that goes on down).
            if foot >= level["pxHei"] - SLACK:
                continue
            # The art of a platform or a block: a walk surface across it at
            # its top or inside its box (a cairn you can stand on).
            if any(sx0 <= a and sx1 >= b and y0 - SLACK <= y < foot - SLACK
                   for sx0, sx1, y, by in floors if by != e["iid"]):
                continue
            # Planted: its foot is sunk a little into the ground (a stone on
            # a slope, a post in the turf).
            if any(sx0 < b and sx1 > a and foot - max(SLACK, 0.35 * h) <= y <= foot for sx0, sx1, y, by in floors if by != e["iid"]):
                continue
            # The middle half of its foot must rest on something.
            under = [y for sx0, sx1, y, by in floors if by != e["iid"] and sx0 < b and sx1 > a and y >= foot - SLACK]
            gap = (min(under) - foot) if under else None
            if gap is None or gap > gap_limit:
                out.append((e["iid"], kind, name, foot, gap))
    return out


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--world", action="append", help="a world file (default: every world)")
    parser.add_argument("--room", default="", help="only rooms whose id starts with this")
    parser.add_argument("--gap", type=float, default=SLACK, help="the largest gap that is not floating")
    args = parser.parse_args(argv)
    worlds = [Path(w) for w in args.world] if args.world else sorted(WORLDS.glob("*/worlds/*.ldtk"))
    mounts = json.loads(MOUNTS.read_text())
    patterns, placements = mounts["mounted"], mounts.get("placements", {})
    bodies = body_boxes()
    total = 0
    for world in worlds:
        for level in json.loads(world.read_text())["levels"]:
            if not level["identifier"].startswith(args.room):
                continue
            for iid, kind, name, foot, gap in floating(level, bodies, patterns, args.gap, placements):
                total += 1
                print(f"{world.stem}/{level['identifier']}: {kind} {name!r} ({iid}) foot {foot}: "
                      + ("nothing under it" if gap is None else f"{gap:.0f} over the surface under it"))
    print(f"{total} floating prop(s)")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
