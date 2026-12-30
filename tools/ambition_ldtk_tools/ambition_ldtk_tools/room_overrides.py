"""Edits to a generator-made room that its generator keeps.

`<world>.overrides.json`, beside the world's real file, holds per room a list
of small edits made on top of what the room's generator writes:

    {"schema": "ambition.room_overrides.v1",
     "rooms": {"math_cafe": [
        {"op": "move",   "iid": I, "kind": "Prop", "from": [x, y], "to": [x, y], "size": [w, h]},  (size: when it was resized)
        {"op": "set",    "iid": I, "kind": "Prop", "at": [x, y], "fields": {"active": false}},
        {"op": "remove", "iid": I, "kind": "Prop", "at": [x, y]},
        {"op": "add",    "iid": I, "entity": {"type": "Prop", "px": [x, y], "size": [w, h], "fields": {}}},
        {"op": "cells",  "layer": "Collision", "value": 1, "rect": [x, y, w, h]},
        {"op": "field",  "name": "darkness", "value": 25}]}}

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

import copy
import json
from pathlib import Path

SCHEMA = "ambition.room_overrides.v1"


def path_for(world: Path) -> Path:
    world = Path(world).resolve()
    return world.with_name(world.stem + ".overrides.json")


def load(world: Path, path: Path | None = None) -> dict[str, list[dict]]:
    """The edits of `world`'s rooms, from its file (or `path`, a staged copy)."""
    path = path or path_for(world)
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
        # A later paint covers an earlier one inside its rectangle: the
        # earlier no longer says anything.
        x, y, w, h = edit["rect"]
        def covered(op):
            if op["op"] != "cells" or op.get("layer") != edit.get("layer"):
                return False
            ox, oy, ow, oh = op["rect"]
            return (ox >= x and oy >= y and ox + ow <= x + w and oy + oh <= y + h)
        return [op for op in ops if not covered(op)] + [edit]
    if kind == "field":
        return [op for op in ops if not (op["op"] == "field" and op["name"] == edit["name"])] + [edit]
    iid = edit["iid"]
    mine = [op for op in ops if op.get("iid") == iid]
    added = next((op for op in mine if op["op"] == "add"), None)
    if kind == "remove":
        moved = next((op for op in mine if op["op"] == "move"), None)
        ops = [op for op in ops if op.get("iid") != iid]
        if added is None:  # removing an added entity leaves nothing to record
            # The generator makes it again at its own place, not where it was
            # moved to.
            ops.append(edit | {"at": moved["from"]} if moved else edit)
        return ops
    if added is not None:  # an added entity carries its own edits
        if kind == "move":
            added["entity"]["px"] = edit["to"]
            if edit.get("size"):
                added["entity"]["size"] = edit["size"]
        elif kind == "set":
            added["entity"].setdefault("fields", {}).update(edit["fields"])
        return ops
    if kind == "move":
        prior = next((op for op in mine if op["op"] == "move"), None)
        if prior is not None:
            prior["to"] = edit["to"]
            if edit.get("size"):
                prior["size"] = edit["size"]
            if prior["to"] == prior["from"] and not prior.get("size"):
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
    # An entity's move first: a `set` names it by the place it was moved to,
    # and the generator makes it again at the place it was moved from.
    order = {}
    for index, op in enumerate(ops):
        if op.get("iid"):
            order.setdefault(op["iid"], index)
    for _, op in sorted(enumerate(ops), key=lambda at: (order.get(at[1].get("iid"), at[0]), at[1]["op"] != "move", at[0])):
        kind = op["op"]
        if kind == "field":
            now = next((fi.get("__value") for fi in level.get("fieldInstances") or [] if fi["__identifier"] == op["name"]), None)
            if now != op["value"]:
                from .edit.level_set_field import apply_level_field_edit

                apply_level_field_edit(project, level, op["name"], op["value"])
                lines.append(f"{room}: room field {op['name']}={op['value']!r}")
            continue
        if kind == "cells":
            x, y, w, h = op["rect"]
            changed, _ = paint_rect(find_intgrid_layer(level, op["layer"]), int(x), int(y), int(w), int(h), int(op["value"]))
            if changed:
                lines.append(f"{room}: painted {op['layer']}={op['value']} over {op['rect']} ({changed} cells)")
            continue
        if kind == "add":
            if op.get("iid") and find(level, {"iid": op["iid"]}) is not None:
                continue
            before = {id(e) for _, e in _entities(level)}
            counter = project.get("nextUid")
            add_entity(project, level, op["entity"])
            entity = next(e for _, e in _entities(level) if id(e) not in before)
            if not op.get("iid"):
                op["iid"] = entity["iid"]  # a new edit: the world's own iid is its key
            elif entity["iid"] != op["iid"]:
                # Made again: it keeps its recorded iid, and the counter does
                # not spend a uid on the iid it did not keep.
                entity["iid"] = op["iid"]
                project["nextUid"] = counter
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
            size = op.get("size")
            if list(entity["px"]) != list(op["to"]) or (size and [entity["width"], entity["height"]] != list(size)):
                apply_move(entity, op["to"], size, grid_size_of(project, level),
                           int(level.get("worldX", 0)), int(level.get("worldY", 0)))
                lines.append(f"{room}: moved {entity['__identifier']} {op['iid']} to {op['to']}" + (f", {size[0]}x{size[1]}" if size else ""))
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
        # The generator spent uids on what an override then removed (a
        # removed entity, made again under a fresh iid): give back the
        # unused tail of the counter, as the uid-leak check reads it.
        top = max(io.uids_in_use(project, json.dumps(project)), default=0) + 1
        if project.get("nextUid", 0) > top:
            project["nextUid"] = top
        io.write_project(world, project)
    return lines


# -- capturing LDtk edits ------------------------------------------------------


def _plain_fields(entity: dict, defaults: dict | None = None) -> dict:
    """An entity's fields by name; with `defaults` (`generated_record.defaults_of`),
    one at its definition's default is left out (an LDtk save writes them all)."""
    from .generated_record import EDITOR_ONLY_FIELDS, _plain

    out = {}
    for fi in entity.get("fieldInstances") or []:
        if fi["__identifier"] in EDITOR_ONLY_FIELDS:
            continue
        if defaults is not None and fi.get("defUid") in defaults and _plain(fi.get("__value")) == defaults[fi.get("defUid")]:
            continue
        value = fi.get("__value")
        if isinstance(value, dict) and "entityIid" in value:
            value = value["entityIid"]
        out[fi["__identifier"]] = value
    return out


def _cell_rects(layer_id: str, grid: int, c_wid: int, made: list[int], edited: list[int]) -> list[dict]:
    """The cells `edited` holds that differ from `made`, as row runs merged
    down into rectangles."""
    runs: dict[tuple[int, int, int], list[int]] = {}  # (x0, x1, value) -> rows
    for cy in range(len(edited) // c_wid):
        cx = 0
        while cx < c_wid:
            i = cy * c_wid + cx
            if made[i] == edited[i]:
                cx += 1
                continue
            value, start = edited[i], cx
            while cx < c_wid and made[cy * c_wid + cx] != edited[cy * c_wid + cx] and edited[cy * c_wid + cx] == value:
                cx += 1
            runs.setdefault((start, cx, value), []).append(cy)
    rects = []
    for (x0, x1, value), rows in sorted(runs.items(), key=lambda kv: (kv[1][0], kv[0])):
        top = prev = rows[0]
        for cy in rows[1:] + [None]:
            if cy is not None and cy == prev + 1:
                prev = cy
                continue
            rects.append({"op": "cells", "layer": layer_id, "value": value,
                          "rect": [x0 * grid, top * grid, (x1 - x0) * grid, (prev - top + 1) * grid]})
            if cy is not None:
                top = prev = cy
    return rects


def diff_room(made: dict, edited: dict, defaults: dict | None = None) -> tuple[list[dict], list[str]]:
    """Overrides that turn `made` (the generator's room) into `edited` (the
    room as LDtk holds it), and what cannot be an override. With `defaults`,
    a field the LDtk editor wrote out at its default is not an edit."""
    ops: list[dict] = []
    left: list[str] = []
    for key in ("pxWid", "pxHei"):
        if made.get(key) != edited.get(key):
            left.append(f"room size {key} {made.get(key)} -> {edited.get(key)}: change it in the generator script")
    mf = _plain_fields({"fieldInstances": made.get("fieldInstances")}, defaults)
    ef = _plain_fields({"fieldInstances": edited.get("fieldInstances")}, defaults)
    for name in sorted(set(mf) | set(ef)):
        if mf.get(name) != ef.get(name):
            ops.append({"op": "field", "name": name, "value": ef.get(name)})

    def entities(level):
        return [e for _, e in _entities(level) if e.get("__identifier") != "SceneryCard"]

    m_all, e_all = entities(made), entities(edited)
    m_by, e_by = {e["iid"]: e for e in m_all}, {e["iid"]: e for e in e_all}
    pairs = [(m_by[i], e_by[i]) for i in m_by if i in e_by]
    m_rest = [e for e in m_all if e["iid"] not in e_by]
    e_rest = [e for e in e_all if e["iid"] not in m_by]
    # Moved in LDtk: the generator made it again under a new iid at its old
    # place. Same kind and same fields is the same entity.
    for e in list(e_rest):
        twin = next((m for m in m_rest if m["__identifier"] == e["__identifier"] and _plain_fields(m, defaults) == _plain_fields(e, defaults)
                     and (m["width"], m["height"]) == (e["width"], e["height"])), None)
        if twin is not None:
            m_rest.remove(twin)
            e_rest.remove(e)
            pairs.append((twin, e))
    for m, e in pairs:
        base = {"iid": e["iid"], "kind": e["__identifier"]}
        resized = (m["width"], m["height"]) != (e["width"], e["height"])
        if resized or list(m["px"]) != list(e["px"]):
            ops.append({"op": "move", **base, "from": list(m["px"]), "to": list(e["px"]),
                        **({"size": [e["width"], e["height"]]} if resized else {})})
        mf, ef = _plain_fields(m, defaults), _plain_fields(e, defaults)
        changed = {k: ef.get(k) for k in sorted(set(mf) | set(ef)) if mf.get(k) != ef.get(k)}
        if changed:
            ops.append({"op": "set", **base, "at": list(e["px"]), "fields": changed})
    for m in m_rest:
        ops.append({"op": "remove", "iid": m["iid"], "kind": m["__identifier"], "at": list(m["px"])})
    for e in e_rest:
        fields = {k: v for k, v in _plain_fields(e).items() if v is not None}
        ops.append({"op": "add", "iid": e["iid"], "entity": {"type": e["__identifier"], "px": list(e["px"]),
                                                              "size": [e["width"], e["height"]], "fields": fields}})

    m_layers = {li["__identifier"]: li for li in made.get("layerInstances") or []}
    for li in edited.get("layerInstances") or []:
        other = m_layers.get(li["__identifier"])
        if li.get("__type") == "IntGrid" and other is not None and li.get("intGridCsv") != other.get("intGridCsv"):
            ops.extend(_cell_rects(li["__identifier"], int(li["__gridSize"]), int(li["__cWid"]),
                                   other.get("intGridCsv") or [], li.get("intGridCsv") or []))
        if li.get("gridTiles") and other is not None and li.get("gridTiles") != other.get("gridTiles"):
            left.append(f"tiles on {li['__identifier']}: change them in the generator script")
    return ops, left


def capture(level_id: str, ldtk: Path | None = None, *, write: bool = True, replace_overrides: bool = False) -> dict:
    """Turn the LDtk edits of a generator room into its overrides.

    The generator makes the room again in a scratch copy (with the overrides
    already recorded), the room LDtk holds is compared with it, and the
    difference becomes overrides. They are checked by applying them to the
    generator's room: only when the result is the room LDtk holds are they
    written and the room recorded as its generator and overrides leave it."""
    from . import generated_record
    from .ldtk import io
    from .ldtk.locate import resolve_ldtk
    from .regenerate import generate

    world = resolve_ldtk(ldtk, level_id)
    edited = next(lv for lv in io.load_project(world)["levels"] if lv["identifier"] == level_id)
    with generate(level_id, world, overwrite_hand_edits=True) as (scratch, _live, _saved, _records, generator):
        project = io.load_project(scratch / world.name)
    made = next(lv for lv in project["levels"] if lv["identifier"] == level_id)
    defaults = generated_record.defaults_of(project)
    new_ops, left = diff_room(made, edited, defaults)
    recorded = load(world).get(level_id, [])
    ops = recorded
    for op in new_ops:
        ops = note(ops, op)
    # An edit that changes or undoes an override already recorded may be a
    # deliberate change, or an LDtk save of a copy opened before the
    # override was made (a stale save): the file cannot say which. Named,
    # and kept unless asked.
    changed = [op for op in recorded if op not in ops]
    check = copy.deepcopy(made)
    _lines, orphans = apply_level(project, check, new_ops)
    edited_defaults = generated_record.defaults_of(io.load_project(world))
    same = (generated_record.fingerprint(check) == generated_record.fingerprint(edited)
            or generated_record.editor_neutral(check, defaults) == generated_record.editor_neutral(edited, edited_defaults))
    report = {"room": level_id, "generator": generator, "overrides": new_ops, "not_capturable": left,
              "orphans": orphans, "reproduces": same, "written": False, "changes_recorded": changed}
    if write and same and not orphans and (replace_overrides or not changed):
        rooms = load(world)
        rooms[level_id] = ops
        save(world, rooms)
        data = generated_record.load(world)
        data["generated"][level_id] = generated_record.fingerprint(edited)
        generated_record.save(world, data)
        report["written"] = True
    return report


def main(argv=None) -> int:
    import argparse

    ap = argparse.ArgumentParser(prog="ambition_ldtk_tools level overrides", description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="action", required=True)
    cap = sub.add_parser("capture", help="turn a generator room's LDtk edits into overrides its regeneration keeps")
    cap.add_argument("level")
    cap.add_argument("--dry-run", action="store_true")
    cap.add_argument("--ldtk", type=Path)
    cap.add_argument("--format", choices=["text", "json"], default="text")
    cap.add_argument("--replace-overrides", action="store_true",
                     help="write even when the LDtk edits change or undo overrides already recorded")
    show = sub.add_parser("list", help="a room's recorded overrides")
    show.add_argument("level")
    show.add_argument("--ldtk", type=Path)
    args = ap.parse_args(argv)
    from .ldtk.locate import resolve_ldtk
    from .regenerate import Refused

    if args.action == "list":
        print(json.dumps(load(resolve_ldtk(args.ldtk, args.level)).get(args.level, []), indent=1))
        return 0
    try:
        report = capture(args.level, args.ldtk, write=not args.dry_run, replace_overrides=args.replace_overrides)
    except Refused as why:
        print(why)
        return why.code
    if args.format == "json":
        print(json.dumps(report, indent=1))
    else:
        print(f"{args.level}: {len(report['overrides'])} override(s) from its LDtk edits (generator {report['generator']})")
        for op in report["overrides"]:
            print("  " + json.dumps(op))
        for line in report["not_capturable"]:
            print(f"  NOT AN OVERRIDE: {line}")
        for op in report["orphans"]:
            print(f"  ORPHAN: {json.dumps(op)}")
        for op in report["changes_recorded"]:
            print(f"  CHANGES A RECORDED OVERRIDE (a later edit, or an LDtk save of an older copy?): {json.dumps(op)}")
        if report["changes_recorded"] and not report["written"] and report["reproduces"] and not args.dry_run:
            print("  nothing written: check the room, then --replace-overrides to keep what LDtk holds")
        verdict = ("written; the room is regenerable again" if report["written"] else
                   "the overrides reproduce the room" + ("; dry run, nothing written" if args.dry_run else "")
                   if report["reproduces"] else "the overrides do NOT reproduce the room: nothing written")
        print(f"  {verdict}")
    return 0 if report["reproduces"] else 1
