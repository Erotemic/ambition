"""Edits to a generator-made room that its generator keeps.

`<world>.overrides.json`, beside the world's real file, holds per room a list
of small edits made on top of what the room's generator writes:

    {"schema": "ambition.room_overrides.v1",
     "rooms": {"math_cafe": [
        {"op": "move",   "iid": I, "kind": "Prop", "from": [x, y], "to": [x, y]},
        {"op": "set",    "iid": I, "kind": "Prop", "at": [x, y], "fields": {"active": false}},
        {"op": "remove", "iid": I, "kind": "Prop", "at": [x, y]},
        {"op": "add",    "iid": I, "entity": {"type": "Prop", "px": [x, y], "size": [w, h], "fields": {}}},
        {"op": "cells",  "layer": "Collision", "value": 1, "rect": [x, y, w, h]}]}}

The world file still holds the result: the game never reads this file. It is
the authoring record that lets `level regenerate` remake the room and keep the
edits. `generated_record.record` applies a room's edits before it records the
room, so every generator run ends with them in place, and `area create` keeps
a moved entity's iid by matching it at its `from` position.

An edit names its entity by iid, then by kind and position (`from`/`at`): an
entity the generator made again under a new iid is still found. An edit whose
entity is gone is an orphan: reported, kept in the file, never dropped.
"""

from __future__ import annotations

import json
from pathlib import Path

SCHEMA = "ambition.room_overrides.v1"


def path_for(world: Path) -> Path:
    world = Path(world).resolve()
    return world.with_name(world.stem + ".overrides.json")


def load(world: Path) -> dict[str, list[dict]]:
    path = path_for(world)
    if not path.exists():
        return {}
    doc = json.loads(path.read_text())
    if doc.get("schema") != SCHEMA:
        raise SystemExit(f"{path}: schema {doc.get('schema')!r}, expected {SCHEMA}")
    return doc.get("rooms") or {}


def save(world: Path, rooms: dict[str, list[dict]], path: Path | None = None) -> Path:
    path = path or path_for(world)
    rooms = {room: ops for room, ops in sorted(rooms.items()) if ops}
    if not rooms:
        if path.exists():
            path.unlink()
        return path
    path.write_text(json.dumps({"schema": SCHEMA, "rooms": rooms}, indent=2) + "\n")
    return path


# -- recording an edit -------------------------------------------------------


def note(ops: list[dict], edit: dict) -> list[dict]:
    """`ops` with `edit` folded in: one edit per entity and field, so the file
    stays a short list of what differs from the generator, not a history."""
    ops = [dict(op) for op in ops]
    kind = edit["op"]
    if kind == "cells":
        ops.append(edit)
        return ops
    iid = edit["iid"]
    mine = [op for op in ops if op.get("iid") == iid]
    added = next((op for op in mine if op["op"] == "add"), None)
    if kind == "remove":
        ops = [op for op in ops if op.get("iid") != iid]
        if added is None:  # removing an added entity leaves nothing to record
            ops.append(edit)
        return ops
    if added is not None:  # an added entity carries its own edits
        if kind == "move":
            added["entity"]["px"] = edit["to"]
        elif kind == "set":
            added["entity"].setdefault("fields", {}).update(edit["fields"])
        return ops
    if kind == "move":
        prior = next((op for op in mine if op["op"] == "move"), None)
        if prior is not None:
            prior["to"] = edit["to"]
            if prior["to"] == prior["from"]:
                ops.remove(prior)
        else:
            ops.append(edit)
        for op in mine:
            if op["op"] == "set":
                op["at"] = edit["to"]
    elif kind == "set":
        prior = next((op for op in mine if op["op"] == "set"), None)
        if prior is not None:
            prior["fields"].update(edit["fields"])
        else:
            ops.append(edit)
    else:
        ops.append(edit)
    return ops


# -- applying ----------------------------------------------------------------


def _entities(level: dict):
    for layer in level.get("layerInstances") or []:
        for entity in layer.get("entityInstances") or []:
            yield layer, entity


def find(level: dict, op: dict):
    """`(layer, entity)` the edit names, or None."""
    for layer, entity in _entities(level):
        if entity.get("iid") == op.get("iid"):
            return layer, entity
    where = op.get("from") or op.get("at")
    if where is not None and op.get("kind"):
        hits = [(li, e) for li, e in _entities(level)
                if e.get("__identifier") == op["kind"] and list(e.get("px") or []) == list(where)]
        if len(hits) == 1:
            return hits[0]
    return None


def apply_level(project: dict, level: dict, ops: list[dict]) -> tuple[list[str], list[dict]]:
    """Apply `ops` to `level`; return what changed and the orphaned edits.
    Applying twice changes nothing the second time."""
    from .edit.entity_edit import add_entity
    from .edit.intgrid import find_intgrid_layer, paint_rect
    from .edit.move import apply_move, grid_size_of
    from .edit.set_field import apply_field_edit

    lines: list[str] = []
    orphans: list[dict] = []
    room = level.get("identifier")
    for op in ops:
        kind = op["op"]
        if kind == "cells":
            x, y, w, h = op["rect"]
            changed, _ = paint_rect(find_intgrid_layer(level, op["layer"]), int(x), int(y), int(w), int(h), int(op["value"]))
            if changed:
                lines.append(f"{room}: painted {op['layer']}={op['value']} over {op['rect']} ({changed} cells)")
            continue
        if kind == "add":
            if find(level, {"iid": op["iid"]}) is not None:
                continue
            before = {id(e) for _, e in _entities(level)}
            add_entity(project, level, op["entity"])
            entity = next(e for _, e in _entities(level) if id(e) not in before)
            entity["iid"] = op["iid"]
            lines.append(f"{room}: added {op['entity']['type']} {op['iid']} at {op['entity']['px']}")
            continue
        hit = find(level, op)
        if hit is None:
            if kind != "remove":
                orphans.append(op)
            continue
        layer, entity = hit
        if entity.get("iid") != op["iid"]:
            # The generator made it again under a fresh iid: give it back the
            # one saves and references know.
            entity["iid"] = op["iid"]
        if kind == "move":
            if list(entity["px"]) != list(op["to"]):
                apply_move(entity, op["to"], None, grid_size_of(project, level),
                           int(level.get("worldX", 0)), int(level.get("worldY", 0)))
                lines.append(f"{room}: moved {entity['__identifier']} {op['iid']} to {op['to']}")
        elif kind == "set":
            now = {fi["__identifier"]: fi.get("__value") for fi in entity.get("fieldInstances") or []}
            for name, value in op["fields"].items():
                if now.get(name) != value:
                    apply_field_edit(project, entity, name, value)
                    lines.append(f"{room}: set {entity['__identifier']} {op['iid']} {name}={value!r}")
        elif kind == "remove":
            layer["entityInstances"].remove(entity)
            lines.append(f"{room}: removed {entity['__identifier']} {op['iid']}")
    return lines, orphans


def original_positions(world: Path, level_id: str) -> dict[str, list]:
    """Each moved entity's position as its generator places it, by iid."""
    return {op["iid"]: op["from"] for op in load(world).get(level_id, []) if op["op"] == "move"}


def apply_to_world(world: Path, level_ids) -> list[str]:
    """Apply the recorded edits of `level_ids` to the world file in place."""
    rooms = load(world)
    wanted = [level_id for level_id in level_ids if rooms.get(level_id)]
    if not wanted:
        return []
    from .ldtk import io

    project = io.load_project(world)
    levels = {level["identifier"]: level for level in project.get("levels") or []}
    lines: list[str] = []
    for level_id in wanted:
        if level_id not in levels:
            continue
        changed, orphans = apply_level(project, levels[level_id], rooms[level_id])
        lines.extend(changed)
        lines.extend(f"{level_id}: ORPHANED override {op['op']} {op.get('kind', '')} {op.get('iid')}: "
                     f"its entity is gone from the generator's room" for op in orphans)
    if any("ORPHANED" not in line for line in lines):
        io.write_project(world, project)
    return lines
