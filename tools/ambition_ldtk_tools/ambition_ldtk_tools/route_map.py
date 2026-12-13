#!/usr/bin/env python3
"""A route map of a set of rooms, drawn from their loading zones.

A painted route map (the Curator's Studio's) and the loading zones that are
the real routes are separate sources, and the painting drifts. This reads
the routes from the zones: each LoadingZone of a chosen room whose
`target_room` is another chosen room is a route. A zone that is not
`bidirectional` is a drop (one way), and a zone with a BreakablePlatform,
LockWall or BlinkWall at its mouth (within 32 px) is a gated shortcut.

The rooms are an area card's (`--area NAME`, from `area_cards.ron`) or a
list (`--rooms a,b,c`). A room is named by `--name ROOM=TEXT` (default: its
id), and placed by `--at ROOM=X,Y` (default: where it lies in its world,
scaled to fit). The map is printed as a list of routes, and with `--svg OUT`
drawn: two-way routes solid, drops dashed with an arrow, gated shortcuts
red.

    ambition-ldtk-tools route-map --area "Painter's Plaza" --svg plaza.svg
    ambition-ldtk-tools route-map --rooms art_painters_plaza,art_curators_studio \\
        --name art_curators_studio="the Studio" --at art_curators_studio=300,80
"""

from __future__ import annotations

import argparse
import fnmatch
import json
from pathlib import Path

from ambition_ldtk_tools import ron_parse

REPO_ROOT = Path(__file__).resolve().parents[3]
DATA = REPO_ROOT / "game" / "ambition_content" / "assets" / "data"
WORLDS = REPO_ROOT / "game" / "ambition_content" / "assets" / "worlds"
GATES = {"BreakablePlatform", "LockWall", "BlinkWall"}
MOUTH = 32.0


def _field(entity: dict, name: str):
    for field in entity.get("fieldInstances") or []:
        if field.get("__identifier") == name:
            return field.get("__value")
    return None


def all_levels() -> dict[str, dict]:
    levels: dict[str, dict] = {}
    for path in sorted(WORLDS.glob("*.ldtk")):
        for level in json.loads(path.read_text()).get("levels", []):
            levels.setdefault(level["identifier"], level)
    return levels


def area_rooms(area: str, levels: dict[str, dict]) -> list[str]:
    cards = ron_parse.load((DATA / "area_cards.ron").read_text())
    card = next((c for c in cards if c.get("name") == area), None)
    if card is None:
        raise SystemExit(f"area_cards.ron has no area {area!r}")
    rooms: list[str] = []
    for pattern in card.get("rooms", []):
        glob = pattern if pattern.endswith("*") else None
        for room in sorted(levels) if glob else [pattern]:
            if (glob and fnmatch.fnmatch(room, glob)) or room == pattern:
                if room in levels and room not in rooms:
                    rooms.append(room)
    return rooms


def _near(a: tuple, b: tuple, gap: float) -> bool:
    ax, ay, aw, ah = a
    bx, by, bw, bh = b
    return ax - gap < bx + bw and ax + aw + gap > bx and ay - gap < by + bh and ay + ah + gap > by


def routes(rooms: list[str], levels: dict[str, dict]) -> list[dict]:
    """Each route between two chosen rooms, by its zone."""
    chosen = set(rooms)
    found = []
    for room in rooms:
        entities = [e for layer in levels[room].get("layerInstances") or [] for e in layer.get("entityInstances") or []]
        gates = [e for e in entities if e["__identifier"] in GATES]
        for zone in (e for e in entities if e["__identifier"] == "LoadingZone"):
            target = _field(zone, "target_room")
            if target not in chosen or target == room:
                continue
            rect = (*zone["px"], zone["width"], zone["height"])
            gated = [g["__identifier"] for g in gates if _near(rect, (*g["px"], g["width"], g["height"]), MOUTH)]
            found.append({
                "from": room,
                "to": target,
                "zone": _field(zone, "id") or zone["iid"],
                "activation": _field(zone, "activation") or "Door",
                "two_way": bool(_field(zone, "bidirectional")),
                "gated_by": gated,
            })
    return found


def layout(rooms: list[str], levels: dict[str, dict], at: dict[str, tuple[float, float]], width: float = 900.0) -> dict[str, tuple[float, float]]:
    """Each room's point on the map: `at`, else its world centre scaled to fit."""
    centres = {r: (levels[r]["worldX"] + levels[r]["pxWid"] / 2, levels[r]["worldY"] + levels[r]["pxHei"] / 2) for r in rooms}
    xs = [c[0] for c in centres.values()]
    ys = [c[1] for c in centres.values()]
    span = max(max(xs) - min(xs), max(ys) - min(ys), 1.0)
    k = (width - 160) / span
    placed = {r: (80 + (c[0] - min(xs)) * k, 80 + (c[1] - min(ys)) * k) for r, c in centres.items()}
    placed.update({r: p for r, p in at.items() if r in placed})
    return placed


def svg(rooms: list[str], names: dict[str, str], placed: dict, found: list[dict]) -> str:
    w = max(x for x, _ in placed.values()) + 300
    h = max(y for _, y in placed.values()) + 100
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" width="{w:.0f}" height="{h:.0f}">',
           '<defs><marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse">'
           '<path d="M0,0 L10,5 L0,10 z" fill="#f0b429"/></marker></defs>',
           f'<rect width="{w:.0f}" height="{h:.0f}" fill="#f6f1e7"/>']
    drawn = set()
    for route in found:
        pair = (route["from"], route["to"])
        back = (route["to"], route["from"])
        if route["two_way"] and back in drawn:
            continue
        drawn.add(pair)
        (x1, y1), (x2, y2) = placed[route["from"]], placed[route["to"]]
        colour = "#c0392b" if route["gated_by"] else ("#f0b429" if not route["two_way"] else "#2d3436")
        dash = "" if route["two_way"] else ' stroke-dasharray="8 6" marker-end="url(#arrow)"'
        out.append(f'<line x1="{x1:.0f}" y1="{y1:.0f}" x2="{x2:.0f}" y2="{y2:.0f}" stroke="{colour}" stroke-width="3"{dash}/>')
    for room in rooms:
        x, y = placed[room]
        label = names.get(room, room)
        out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="9" fill="#2d3436"/>'
                   f'<text x="{x + 14:.0f}" y="{y + 5:.0f}" font-size="16" font-family="serif" fill="#2d3436" stroke="#f6f1e7" stroke-width="5" paint-order="stroke">{label}</text>')
    out.append("</svg>\n")
    return "\n".join(out)


def _pairs(values: list[str], parse) -> dict:
    out = {}
    for value in values:
        key, _, rest = value.partition("=")
        out[key] = parse(rest)
    return out


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="ambition_ldtk_tools route-map", description=__doc__.split("\n\n")[0])
    which = parser.add_mutually_exclusive_group(required=True)
    which.add_argument("--area", help="an area card's name (area_cards.ron)")
    which.add_argument("--rooms", help="room ids, comma separated")
    parser.add_argument("--name", action="append", default=[], help="ROOM=TEXT, the room's name on the map")
    parser.add_argument("--at", action="append", default=[], help="ROOM=X,Y, the room's point on the map")
    parser.add_argument("--svg", type=Path, help="draw the map to this file")
    parser.add_argument("--json", action="store_true", help="print the routes as JSON")
    args = parser.parse_args(argv)

    levels = all_levels()
    rooms = area_rooms(args.area, levels) if args.area else [r.strip() for r in args.rooms.split(",") if r.strip()]
    unknown = [r for r in rooms if r not in levels]
    if unknown:
        raise SystemExit(f"no world holds the rooms {unknown}")
    names = _pairs(args.name, str)
    at = _pairs(args.at, lambda raw: tuple(float(v) for v in raw.split(",")))
    found = routes(rooms, levels)
    if args.json:
        print(json.dumps({"rooms": rooms, "routes": found}, indent=2))
    else:
        print(f"{len(rooms)} rooms, {len(found)} zones between them")
        for route in found:
            kind = "two-way" if route["two_way"] else "drop (one way)"
            gate = f", gated by {', '.join(route['gated_by'])}" if route["gated_by"] else ""
            print(f"  {route['from']} -> {route['to']} by {route['zone']} ({route['activation']}, {kind}{gate})")
        unreached = [r for r in rooms if not any(r in (x["from"], x["to"]) for x in found)]
        for room in unreached:
            print(f"  warning: {room} has no zone to or from another room of the map")
    if args.svg:
        args.svg.write_text(svg(rooms, names, layout(rooms, levels, at), found))
        print(f"drawn: {args.svg}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
