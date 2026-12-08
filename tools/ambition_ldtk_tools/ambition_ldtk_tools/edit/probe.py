#!/usr/bin/env python3
"""Spatial facts about placed entities: box, floor, headroom, movers, neighbours.

    entity probe --level L --iid I              # one entity
    entity probe --level L --iid A --iid B      # and the space between two
    entity probe --level L --identifier T [--field NAME=VALUE]

Read-only. Coordinates are level pixels, y down; `x=a..b` excludes `b`.
For an entity it prints:

- its box, and the Collision cells inside it (a sign sunk in a wall shows here);
- the floor under its left, middle and right, and how far below its bottom;
- the headroom above its top: the lowest solid underside over its box, or
  over its whole sweep when it moves (a rider's clearance);
- each mover whose sweep crosses its columns, with that sweep;
- neighbours within `--near` px (default 48);
- its art anchors, when its look is a published sheet that names them;
- the player's body and jump heights, for comparison.

Facts only: the probe never decides whether a placement is good.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from ambition_ldtk_tools.area_authoring import load_project
from ambition_ldtk_tools.edit.set_field import find_level
from ambition_ldtk_tools.room_support.geometry import (
    PLAYER_BODY,
    PLAYER_DOUBLE_JUMP,
    PLAYER_JUMP,
    Placed,
    Rect,
    RoomGeometry,
    gap,
)


def _columns(rect: Rect) -> list[int]:
    return sorted({rect.x0, (rect.x0 + rect.x1) // 2, max(rect.x0, rect.x1 - 1)})


def _hit_text(hit, ref: int, below: bool) -> str:
    if hit is None:
        return "none (room edge)"
    d = hit.y - ref if below else ref - hit.y
    return f"y={hit.y} {hit.kind} ({hit.what}), {d} {'below' if below else 'above'}"


def headroom(geo: RoomGeometry, e: Placed) -> tuple[int | None, str, int | None]:
    """The least clearance above `e`'s top across where it can be: `(clear,
    what, x)`. A rider standing on it needs this to stand."""
    span = e.reach
    best: tuple[int | None, str, int | None] = (None, "open to the room top", None)
    for x in range(span.x0, span.x1, geo.grid // 2 or 1):
        hit = geo.ceiling_above(x, e.rect.y0, skip=e)
        if hit is None:
            continue
        clear = e.rect.y0 - hit.y
        if best[0] is None or clear < best[0]:
            best = (clear, f"{hit.what} underside y={hit.y}", x)
    return best


def facts(geo: RoomGeometry, e: Placed, near: int) -> dict:
    r = e.rect
    out: dict = {
        "entity": e.label,
        "box": {"x": [r.x0, r.x1], "y": [r.y0, r.y1], "w": r.w, "h": r.h},
        "surface": e.surface,
        "collision_cells_inside": geo.cell_counts(r, "Collision"),
        "other_cells_inside": {
            layer: counts for layer in geo.layers if layer != "Collision" and (counts := geo.cell_counts(r, layer))
        },
        "floor": {x: geo.floor_below(x, r.y1, skip=e) for x in _columns(r)},
    }
    if e.swept:
        s = e.swept
        out["moves"] = {
            "how": e.motion, "reach": {"x": [s.x0, s.x1], "y": [s.y0, s.y1]},
            # What its path passes through: terrain cells and surface entities.
            "cells_in_reach": geo.cell_counts(s, "Collision"),
            "surfaces_in_reach": [m.label for m in geo.entities if m is not e and m.surface and m.rect.intersects(s)],
        }
    elif e.motion:
        out["moves"] = {"how": e.motion}
    clear, what, at_x = headroom(geo, e)
    out["headroom"] = {"clear": clear, "against": what, "at_x": at_x}
    out["movers"] = [(m.label, m.motion, m.swept) for m in geo.movers_crossing(e.reach, skip=e)]
    # A box that holds this one whole and is no surface is a backdrop or a
    # zone around it, not a neighbour: counted, not listed.
    around = [m for m in geo.near(r, near, skip=e) if not m.surface and not m.swept and m.rect.union(r) == m.rect]
    out["near"] = [(m.label, m.rect, gap(r, m.reach)) for m in geo.near(r, near, skip=e) if m not in around]
    out["inside_of"] = [m.label for m in around]
    return out


def print_facts(geo: RoomGeometry, e: Placed, f: dict) -> None:
    r = e.rect
    print(f"{e.label}")
    print(f"  box      {r} ({r.w}x{r.h})" + (f", {e.surface} surface" if e.surface else ""))
    cells = f["collision_cells_inside"]
    print("  inside   " + (", ".join(f"{n} x{c}" for n, c in cells.items()) + " Collision cell(s)" if cells else "no Collision cells"))
    for layer, counts in f["other_cells_inside"].items():
        print(f"           {layer}: " + ", ".join(f"{n} x{c}" for n, c in counts.items()))
    floors: dict[str, list[int]] = {}
    for x, hit in f["floor"].items():
        floors.setdefault(_hit_text(hit, r.y1, True), []).append(x)
    for text, xs in floors.items():
        where = f"x={xs[0]}" if len(xs) == 1 else f"x={','.join(map(str, xs))}"
        print(f"  floor    {where}: {text}")
    if "moves" in f:
        reach = f["moves"].get("reach")
        print(f"  moves    {f['moves']['how']}" + (f"; reach x={reach['x'][0]}..{reach['x'][1]} y={reach['y'][0]}..{reach['y'][1]}" if reach else ""))
        crossed = [f"{n} x{c} cells" for n, c in (f["moves"].get("cells_in_reach") or {}).items()]
        crossed += f["moves"].get("surfaces_in_reach") or []
        if crossed:
            print("  sweeps   through " + ", ".join(crossed))
    clear = f["headroom"]
    over = "its sweep" if e.swept else "its box"
    if clear["clear"] is None:
        print(f"  headroom over {over}: open to the room top")
    else:
        print(f"  headroom over {over}: {clear['clear']} px at x={clear['at_x']} ({clear['against']})")
    for label, motion, swept in f["movers"]:
        print(f"  mover    {label}: {motion}; reach {swept}")
    for label, rect, (dx, dy) in f["near"]:
        rel = "overlaps" if dx < 0 and dy < 0 else f"gap dx={dx} dy={dy}"
        print(f"  near     {label} {rect}: {rel}")
    if f["inside_of"]:
        print(f"  within   {len(f['inside_of'])} backdrop/zone box(es): " + ", ".join(f["inside_of"][:4]) + (" ..." if len(f["inside_of"]) > 4 else ""))
    anchors = _art_anchors(e)
    if anchors:
        print(f"  art      {anchors}")


def _art_anchors(e: Placed) -> str | None:
    look = e.fields.get("look") or e.fields.get("visual") or e.fields.get("kind")
    if not look:
        return None
    try:
        from ambition_ldtk_tools.edit.look import describe_look
    except ImportError:
        return None
    info = describe_look(str(look))
    if not info or not info.get("frame"):
        return None
    w, h = info["frame"]
    text = f"{look}: frame {w}x{h}"
    if info.get("anchors"):
        text += "; anchors (frame px) " + ", ".join(f"{k}={tuple(v)}" for k, v in info["anchors"].items())
    return text


def pair(geo: RoomGeometry, a: Placed, b: Placed) -> list[str]:
    lines = [f"between {a.iid} and {b.iid}:"]
    for la, ra, lb, rb in [("box", a.rect, "box", b.rect)] + (
        [("box", a.rect, "sweep", b.reach)] if b.swept else []
    ) + ([("sweep", a.reach, "box", b.rect)] if a.swept else []):
        dx, dy = gap(ra, rb)
        xs = f"x overlap {max(ra.x0, rb.x0)}..{min(ra.x1, rb.x1)}" if dx < 0 else f"x gap {dx}"
        ys = f"y overlap {max(ra.y0, rb.y0)}..{min(ra.y1, rb.y1)}" if dy < 0 else f"y gap {dy}"
        above, under = (ra, rb) if ra.y1 <= rb.y0 else (rb, ra)
        stack = ""
        if dx < 0 and dy >= 0:
            stack = f"; {under.y0 - above.y1} px between the upper's bottom (y={above.y1}) and the lower's top (y={under.y0})"
        lines.append(f"  {a.iid} {la} vs {b.iid} {lb}: {xs}, {ys}{stack}")
    return lines


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        prog="ambition_ldtk_tools entity probe", description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1], formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    ap.add_argument("--level", help="the room (level identifier)")
    ap.add_argument("--iid", action="append", default=[], help="entity iid (repeat for two)")
    ap.add_argument("--identifier", "--type", dest="identifier", help="entity type, when no iid")
    ap.add_argument("--field", "--match", dest="field", action="append", default=[], metavar="NAME=VALUE")
    ap.add_argument("--near", type=int, default=48, help="neighbour distance in px (default 48)")
    ap.add_argument("--ldtk", type=Path, help="world file; default: the one holding --level")
    ap.add_argument("--json", action="store_true", help="machine-readable facts")
    ap.add_argument("--layer", help=argparse.SUPPRESS)  # the old `measure` flag
    args = ap.parse_args(sys.argv[1:] if argv is None else argv)

    from ambition_ldtk_tools.edit.entity_edit import parse_assignments, select
    from ambition_ldtk_tools.ldtk.locate import display, resolve_ldtk

    ldtk = resolve_ldtk(args.ldtk, args.level)
    project = load_project(ldtk)
    level = find_level(project, args.level)
    if args.iid:
        try:
            chosen = [select(level, {"iid": iid})[0][1] for iid in args.iid]
        except SystemExit as missing:
            print(f"no matching entity: {missing}")
            return 1
    elif args.identifier:
        chosen = [e for _, e in select(level, {"identifier": args.identifier, "match": parse_assignments(args.field, "--field")}, many=True)]
    else:
        raise SystemExit("name the entity: --iid IID (repeat for two), or --identifier TYPE [--field NAME=VALUE]")
    geo = RoomGeometry.of(project, level)
    placed = [geo.find(e["iid"]) for e in chosen]

    if args.json:
        def plain(v):
            if isinstance(v, Rect):
                return {"x": [v.x0, v.x1], "y": [v.y0, v.y1]}
            if hasattr(v, "__dict__"):
                return {k: plain(x) for k, x in vars(v).items()}
            if isinstance(v, dict):
                return {str(k): plain(x) for k, x in v.items()}
            if isinstance(v, (list, tuple)):
                return [plain(x) for x in v]
            return v

        json.dump(plain({"level": args.level, "world": display(ldtk), "entities": [facts(geo, e, args.near) for e in placed]}), sys.stdout, indent=1)
        print()
        return 0

    print(f"{args.level} ({display(ldtk)}); player body {PLAYER_BODY[0]}x{PLAYER_BODY[1]}, jump {PLAYER_JUMP}, double jump {PLAYER_DOUBLE_JUMP}")
    for e in placed:
        print_facts(geo, e, facts(geo, e, args.near))
    if len(placed) == 2:
        print("\n".join(pair(geo, *placed)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
