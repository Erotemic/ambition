#!/usr/bin/env python3
"""Move a gate's arch as one unit.

A gate's arch is several entities in its room, joined only by the gate data:
the LoadingZone the traveller goes through and its terminal Switch
(`gate_network.ron`: `zone`, `terminal`), the ring and portal Props
(`gate_portals.ron`: `ring_sprite_name`, `portal_sprite_name`), and the Prop
drawn at the terminal (the one whose rect holds the switch: the dialer).
Moving the arch by hand means knowing all of them; this reads them from the
gate's rows and moves them together.

    ambition-ldtk-tools arch move --gate magical_heart_arch --by -200,0 --dry-run
    ambition-ldtk-tools arch move --gate magical_heart_arch --terminal-by 16,0 --in-place
    ambition-ldtk-tools arch show --gate magical_heart_arch --svg heart_arch.svg
    ambition-ldtk-tools arch show            # every gate: where its zone and terminal are used

`--by DX,DY` moves the whole arch, terminal included; `--terminal-by DX,DY`
moves the terminal and its dialer alone. Both may be given. It prints each
entity it moves and where to, and says which part of the arch the room does
not have.
"""

from __future__ import annotations

import argparse
from pathlib import Path

from ambition_ldtk_tools import ron_parse
from ambition_ldtk_tools.edit.move import apply_move, grid_size_of

REPO_ROOT = Path(__file__).resolve().parents[4]
DATA = REPO_ROOT / "game" / "ambition_content" / "assets" / "data"


def _some(value):
    """A RON `Some(x)` reads as a one-tuple; `None` and `()` as nothing."""
    if isinstance(value, tuple):
        return value[0] if value else None
    return value


def gate_rows(gate: str) -> tuple[dict, dict]:
    """The gate's `gate_network` ring and its `gate_portals` row."""
    network = ron_parse.load((DATA / "gate_network.ron").read_text())
    ring = next((row for row in network.get("rings", []) if row.get("zone") == gate), None)
    if ring is None:
        raise SystemExit(f"gate_network.ron has no ring with zone {gate!r}")
    portals = ron_parse.load((DATA / "gate_portals.ron").read_text())
    return ring, portals.get(gate) or {}


def _field(entity: dict, name: str):
    for field in entity.get("fieldInstances") or []:
        if field.get("__identifier") == name:
            return field.get("__value")
    return None


def _contains(outer: dict, inner: dict) -> bool:
    ox, oy = outer["px"]
    ix, iy = inner["px"]
    return ox <= ix and oy <= iy and ix + inner["width"] <= ox + outer["width"] and iy + inner["height"] <= oy + outer["height"]


def arch_parts(level: dict, ring: dict, portal: dict) -> tuple[list[tuple[str, dict]], list[tuple[str, dict]], list[str]]:
    """The arch's entities in `level`, as (arch, terminal) lists of (role,
    entity), and the parts the gate rows name that the room lacks."""
    entities = [e for layer in level.get("layerInstances") or [] for e in layer.get("entityInstances") or []]
    missing: list[str] = []

    def one(role: str, test) -> dict | None:
        found = [e for e in entities if test(e)]
        if not found:
            missing.append(role)
            return None
        return found[0]

    zone = one(f"zone {ring['zone']!r}", lambda e: e["__identifier"] == "LoadingZone" and _field(e, "id") == ring["zone"])
    arch = [("zone", zone)] if zone else []
    for role, key in (("ring", "ring_sprite_name"), ("portal", "portal_sprite_name")):
        name = portal.get(key)
        if name:
            prop = one(f"{role} prop {name!r}", lambda e, name=name: e["__identifier"] == "Prop" and _field(e, "name") == name)
            if prop:
                arch.append((role, prop))
    terminal: list[tuple[str, dict]] = []
    terminal_id = _some(ring.get("terminal"))
    if terminal_id:
        switch = one(f"terminal switch {terminal_id!r}", lambda e: e["__identifier"] == "Switch" and _field(e, "id") == terminal_id)
        if switch:
            terminal.append(("terminal", switch))
            for e in entities:
                if e["__identifier"] == "Prop" and e is not switch and _contains(e, switch):
                    terminal.append((f"terminal prop {_field(e, 'name')!r}", e))
    return arch, terminal, missing


def arch_level(room: str, zone: str) -> tuple[Path, str]:
    """The world and level of the gate's arch. A gate's `room` is a level, or
    an area (a level's `activeArea`) of several levels: then it is the level
    of that area that holds the gate's zone."""
    import json

    from ambition_ldtk_tools.ldtk.locate import find_world

    try:
        return find_world(room), room
    except SystemExit:
        pass
    for path in sorted((REPO_ROOT / "game").glob("*/assets/worlds/*.ldtk")):
        for level in json.loads(path.read_text()).get("levels", []):
            fields = {f.get("__identifier"): f.get("__value") for f in level.get("fieldInstances") or []}
            if fields.get("activeArea") != room:
                continue
            for layer in level.get("layerInstances") or []:
                if any(e["__identifier"] == "LoadingZone" and _field(e, "id") == zone for e in layer.get("entityInstances") or []):
                    return path, level["identifier"]
    raise SystemExit(f"no level or area {room!r} holds the gate's zone {zone!r}")


def use_space(level: dict, arch: list, terminal: list) -> dict:
    """Where a body stands to use the arch: the free standing boxes in its
    zone (where a traveller arrives and enters) and at its terminal switch,
    as the door check finds them (`LevelCollision.standing_places`)."""
    from ambition_ldtk_tools.validate_rules.authoring_hygiene import LevelCollision

    collision = LevelCollision(level)
    found = {}
    for role, entity in arch[:1] + terminal[:1]:
        zone = (*map(float, entity["px"]), float(entity["width"]), float(entity["height"]))
        places, supports, blockers = collision.standing_places(zone, 16.0)
        found[role] = {"rect": zone, "places": places, "supports": supports, "blockers": blockers}
    return found


def picture(level: dict, arch: list, terminal: list, space: dict, margin: float = 160.0) -> str:
    """An SVG of the arch's surroundings: collision cells, the arch's
    entities, and where a body stands to use the zone and the terminal."""
    from ambition_ldtk_tools.validate_rules.authoring_hygiene import LevelCollision

    parts = [entity for _, entity in arch + terminal]
    x0 = min(e["px"][0] for e in parts) - margin
    y0 = min(e["px"][1] for e in parts) - margin
    x1 = max(e["px"][0] + e["width"] for e in parts) + margin
    y1 = max(e["px"][1] + e["height"] for e in parts) + margin
    collision = LevelCollision(level)
    area = (x0, y0, x1 - x0, y1 - y0)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0:.0f} {y0:.0f} {x1 - x0:.0f} {y1 - y0:.0f}" width="{(x1 - x0) * 2:.0f}" height="{(y1 - y0) * 2:.0f}">',
           f'<rect x="{x0:.0f}" y="{y0:.0f}" width="{x1 - x0:.0f}" height="{y1 - y0:.0f}" fill="#15161a"/>']
    for colour, rects in (("#7c808a", collision.cells(area, (1,)) + collision.solids), ("#4678d2", collision.cells(area, (2,)) + collision.one_ways)):
        for (x, y, w, h) in rects:
            out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{colour}"/>')
    for role, entity in arch + terminal:
        x, y = entity["px"]
        colour = {"zone": "#e86fd6", "terminal": "#f0b429"}.get(role, "#9aa0a6")
        dash = ' stroke-dasharray="4 3"' if role not in ("zone", "terminal") else ""
        out.append(f'<rect x="{x}" y="{y}" width="{entity["width"]}" height="{entity["height"]}" fill="none" stroke="{colour}" stroke-width="1.5"{dash}/>')
    for found in space.values():
        for (x, y, w, h) in found["places"]:
            out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#3ec7a0" fill-opacity="0.18"/>')
        for (x, y, w, h) in found["blockers"]:
            out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#ff5555" fill-opacity="0.6"/>')
    out.append("</svg>\n")
    return "\n".join(out)


def _pair(raw: str | None) -> tuple[int, int] | None:
    if raw is None:
        return None
    x, y = raw.replace(" ", "").split(",")
    return int(x), int(y)


def main(argv=None) -> int:
    from ambition_ldtk_tools.edit.postprocess import finish_prepared_edit
    from ambition_ldtk_tools.edit.set_field import find_level
    from ambition_ldtk_tools.ldtk.locate import resolve_ldtk
    from ambition_ldtk_tools.ldtk.transaction import LdtkTransaction

    parser = argparse.ArgumentParser(prog="ambition_ldtk_tools arch", description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="action", required=True)
    show = sub.add_parser("show", help="where a body stands to use a gate's arch and terminal")
    show.add_argument("--gate", help="the gate's zone id; every gate when left out")
    show.add_argument("--svg", type=Path, help="draw the arch's surroundings (one --gate)")
    move = sub.add_parser("move", help="move a gate's arch, or its terminal, as one unit")
    move.add_argument("--gate", required=True, help="the gate's zone id (gate_network.ron `zone`)")
    move.add_argument("--by", help="DX,DY for the whole arch")
    move.add_argument("--terminal-by", help="DX,DY for the terminal and its dialer alone")
    move.add_argument("--ldtk", type=Path, default=None, help="world file; default: the one holding the gate's room")
    move.add_argument("--dry-run", action="store_true")
    move.add_argument("--output", type=Path, default=None)
    move.add_argument("--no-repair", action="store_true")
    args = parser.parse_args(argv)
    if args.action == "show":
        return show_arches(args.gate, args.svg)

    by, terminal_by = _pair(args.by), _pair(args.terminal_by)
    if by is None and terminal_by is None:
        raise SystemExit("give --by DX,DY, --terminal-by DX,DY, or both")
    ring, portal = gate_rows(args.gate)
    if args.ldtk is not None:
        path, room = resolve_ldtk(args.ldtk, ring["room"]), ring["room"]
    else:
        path, room = arch_level(ring["room"], ring["zone"])
    tx = LdtkTransaction(path, dry_run=args.dry_run, in_place=args.output is None, output=args.output)
    level = find_level(tx.project, room)
    arch, terminal, missing = arch_parts(level, ring, portal)
    for role in missing:
        print(f"  warning: {room} has no {role}, which the gate's rows name")
    grid = grid_size_of(tx.project, level)
    moves: dict[int, tuple[str, dict, int, int]] = {}
    for parts, offset in ((arch + terminal, by), (terminal, terminal_by)):
        if offset is None:
            continue
        for role, entity in parts:
            _, _, dx, dy = moves.get(id(entity), (role, entity, 0, 0))
            moves[id(entity)] = (role, entity, dx + offset[0], dy + offset[1])
    for role, entity, dx, dy in moves.values():
        x, y = entity["px"]
        apply_move(entity, [x + dx, y + dy], None, grid, level.get("worldX", 0), level.get("worldY", 0))
        print(f"  {role}: ({x}, {y}) -> ({x + dx}, {y + dy})")
    return finish_prepared_edit(tx, validate=not args.no_repair, schema=None)


def show_arches(gate: str | None, svg: Path | None) -> int:
    """Print, for one gate or each, where a body stands to use its zone and
    its terminal; a part with no such place is a warning."""
    import json

    network = ron_parse.load((DATA / "gate_network.ron").read_text())
    portals = ron_parse.load((DATA / "gate_portals.ron").read_text())
    rings = [r for r in network.get("rings", []) if gate is None or r.get("zone") == gate]
    if not rings:
        raise SystemExit(f"gate_network.ron has no ring with zone {gate!r}")
    unusable = 0
    for ring in rings:
        path, level_id = arch_level(ring["room"], ring["zone"])
        level = next(l for l in json.loads(path.read_text())["levels"] if l["identifier"] == level_id)
        arch, terminal, missing = arch_parts(level, ring, portals.get(ring["zone"]) or {})
        space = use_space(level, arch, terminal)
        words = []
        for role, found in space.items():
            if found["places"]:
                xs = [p[0] for p in found["places"]]
                words.append(f"{role}: stands at x={min(xs):.0f}..{max(xs) + found['places'][0][2]:.0f}, feet y={found['places'][0][1] + found['places'][0][3]:.0f}")
            else:
                unusable += 1
                words.append(f"{role}: NO place to stand and use it ({len(found['blockers'])} blocking, {len(found['supports'])} supports)")
        for role in missing:
            words.append(f"missing {role}")
        print(f"{ring['zone']} ({level_id}): " + "; ".join(words))
        if svg is not None and gate is not None:
            svg.write_text(picture(level, arch, terminal, space))
            print(f"drawn: {svg}")
    print(f"{len(rings)} gate(s); {unusable} part(s) with no place to stand and use them")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
