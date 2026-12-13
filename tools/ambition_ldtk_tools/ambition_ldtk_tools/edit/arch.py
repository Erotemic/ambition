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
    move = sub.add_parser("move", help="move a gate's arch, or its terminal, as one unit")
    move.add_argument("--gate", required=True, help="the gate's zone id (gate_network.ron `zone`)")
    move.add_argument("--by", help="DX,DY for the whole arch")
    move.add_argument("--terminal-by", help="DX,DY for the terminal and its dialer alone")
    move.add_argument("--ldtk", type=Path, default=None, help="world file; default: the one holding the gate's room")
    move.add_argument("--dry-run", action="store_true")
    move.add_argument("--output", type=Path, default=None)
    move.add_argument("--no-repair", action="store_true")
    args = parser.parse_args(argv)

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


if __name__ == "__main__":
    raise SystemExit(main())
