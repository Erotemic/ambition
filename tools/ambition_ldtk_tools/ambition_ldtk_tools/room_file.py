"""Design-study prototype: a room file as a room's one source (design 1).

    room-file export  --level R [--out FILE]     the room as a room file (and its import base)
    room-file apply   --file FILE --ops OPS.json the same dress operations, on the room file only
    room-file compile --file FILE [--dry-run]    write the room file into the world
    room-file import  --file FILE [--dry-run]    take the room's LDtk edits back: a three-way merge

NOT the production path: the study (docs/planning/engine/ldtk-authoring-and-world-tools.md,
"Decisions") compared this with today's owners (LDtk, the recipe, and the
overrides a generator keeps) behind the same operations.

A room file holds the room whole, keyed: each object under a stable key (its
iid; an object whose `id` field keys saved state keeps that too), cells as
rows of one glyph per cell, room fields, and where its cards come from. LDtk
is a view of it: `compile` writes it into the world; `import` reads the room
LDtk holds back as a three-way merge of the base (the room file as last
exported or compiled), the room file now, and LDtk now. Disjoint edits merge;
two writers changing the same attribute of the same object is a named
conflict, and then nothing is written.
"""

from __future__ import annotations

import argparse
import copy
import sys
import json
from pathlib import Path

from .ldtk.locate import find_world

SCHEMA = "ambition.room_file.v0"
GLYPHS = ".#=~^%&*+-abcdefghijklmnopqrstuvwxyz"
BASES = Path(__file__).resolve().parents[3] / ".agent" / "room_files"


def _fields(instances) -> dict:
    from .generated_record import EDITOR_ONLY_FIELDS

    out = {}
    for fi in instances or []:
        if fi["__identifier"] in EDITOR_ONLY_FIELDS:
            continue
        value = fi.get("__value")
        if isinstance(value, dict) and "entityIid" in value:
            value = {"ref": value["entityIid"]}
        out[fi["__identifier"]] = value
    return out


def export_level(level: dict, world: str) -> dict:
    """The room file of `level` (cards are the recipe's: named, not copied)."""
    cells = {}
    objects = {}
    for li in level.get("layerInstances") or []:
        if li.get("__type") == "IntGrid":
            c_wid = li["__cWid"]
            csv = li.get("intGridCsv") or []
            if not any(csv):
                continue
            rows = ["".join(GLYPHS[v] for v in csv[r * c_wid:(r + 1) * c_wid]) for r in range(li["__cHei"])]
            cells[li["__identifier"]] = {"grid": li["__gridSize"], "rows": rows}
            continue
        for e in li.get("entityInstances") or []:
            if e.get("__identifier") == "SceneryCard":
                continue
            objects[e["iid"]] = {"kind": e["__identifier"], "layer": li["__identifier"], "at": list(e["px"]),
                                 "size": [e["width"], e["height"]], "fields": _fields(e.get("fieldInstances"))}
    fields = {k: v for k, v in _fields(level.get("fieldInstances")).items()}
    return {"schema": SCHEMA, "room": level["identifier"], "world": world, "size": [level["pxWid"], level["pxHei"]],
            "fields": fields, "cells": cells, "objects": dict(sorted(objects.items()))}


def _base_path(room: str) -> Path:
    return BASES / f"{room}.base.json"


def save_base(doc: dict) -> None:
    BASES.mkdir(parents=True, exist_ok=True)
    _base_path(doc["room"]).write_text(json.dumps(doc, indent=1) + "\n")


def load_base(room: str) -> dict:
    path = _base_path(room)
    if not path.is_file():
        raise SystemExit(f"{room} has no import base: export it first")
    return json.loads(path.read_text())


# -- the same dress operations, on the room file -------------------------------


def apply_ops(doc: dict, ops: list[dict]) -> list[str]:
    import uuid

    lines = []
    objects = doc["objects"]
    for op in ops:
        kind = op["op"]
        if kind in ("move_prop", "set_prop", "remove_prop") and not op.get("iid"):
            want = {k: op[k] for k in ("kind", "name") if k in op}
            hits = [key for key, o in objects.items()
                    if want and all(o["fields"].get(k) == v or (k == "kind" and o["kind"] == v) for k, v in want.items())]
            if len(hits) != 1:
                raise SystemExit(f"{kind} {want}: {len(hits)} objects match; give its iid (the room file's object key)")
            op = {**op, "iid": hits[0]}
        if kind == "move_prop":
            o = objects[op["iid"]]
            o["at"] = list(op["px"]) if op.get("px") else [o["at"][0] + int(op.get("dx", 0)), o["at"][1] + int(op.get("dy", 0))]
            lines.append(f"moved {op['iid']} to {o['at']}")
        elif kind == "set_prop":
            objects[op["iid"]]["fields"].update(op["fields"])
            lines.append(f"set {op['iid']} {sorted(op['fields'])}")
        elif kind == "remove_prop":
            objects.pop(op["iid"])
            lines.append(f"removed {op['iid']}")
        elif kind == "add_prop":
            key = op.get("iid") or f"{op['entity']['type']}-{uuid.uuid4().hex[:8]}"
            e = op["entity"]
            objects[key] = {"kind": e["type"], "layer": e.get("layer", "Ambition"), "at": list(e["px"]),
                            "size": list(e.get("size") or [32, 32]), "fields": dict(e.get("fields") or {})}
            lines.append(f"added {key}")
        elif kind == "paint":
            grid = doc["cells"].setdefault(op.get("layer", "Collision"), None)
            if grid is None:
                raise SystemExit(f"the room file has no {op.get('layer')} cells")
            g = grid["grid"]
            x, y, w, h = op["rect"]
            glyph = GLYPHS[int(op["value"])]
            rows = grid["rows"]
            for r in range(y // g, (y + h + g - 1) // g):
                row = list(rows[r])
                for c in range(x // g, (x + w + g - 1) // g):
                    row[c] = glyph
                rows[r] = "".join(row)
            lines.append(f"painted {op.get('layer', 'Collision')} {op['rect']}")
        else:
            raise SystemExit(f"room-file prototype: {kind} is a recipe edit; use dress")
    return lines


# -- compile and import ----------------------------------------------------------


def compile_into(project: dict, doc: dict) -> list[str]:
    """Make the room in `project` what `doc` says, by the minimal edits: the
    world's own entity, cell and field operations."""
    from . import room_overrides

    level = next(lv for lv in project["levels"] if lv["identifier"] == doc["room"])
    now = export_level(level, doc["world"])
    ops = []
    for key, o in doc["objects"].items():
        was = now["objects"].get(key)
        if was is None:
            ops.append({"op": "add", "iid": key, "entity": {"type": o["kind"], "px": o["at"], "size": o["size"],
                                                             "fields": {k: v for k, v in o["fields"].items() if v is not None}}})
            continue
        if was["at"] != o["at"]:
            ops.append({"op": "move", "iid": key, "kind": o["kind"], "from": was["at"], "to": o["at"]})
        changed = {k: v for k, v in o["fields"].items() if was["fields"].get(k) != v}
        if changed:
            ops.append({"op": "set", "iid": key, "kind": o["kind"], "at": o["at"], "fields": changed})
    for key, was in now["objects"].items():
        if key not in doc["objects"]:
            ops.append({"op": "remove", "iid": key, "kind": was["kind"], "at": was["at"]})
    for layer, grid in doc["cells"].items():
        old = now["cells"].get(layer, {"rows": []})["rows"]
        g = grid["grid"]
        for r, row in enumerate(grid["rows"]):
            for c, glyph in enumerate(row):
                if r >= len(old) or old[r][c] != glyph:
                    ops.append({"op": "cells", "layer": layer, "value": GLYPHS.index(glyph), "rect": [c * g, r * g, g, g]})
    lines, orphans = room_overrides.apply_level(project, level, ops)
    if orphans:
        raise SystemExit(f"compile found no target for {orphans}")
    return lines


def merge(base: dict, ours: dict, theirs: dict) -> tuple[dict, list[str]]:
    """Three-way merge of room files; returns the result and the conflicts."""
    out = copy.deepcopy(ours)
    conflicts: list[str] = []

    def pick(where: str, b, o, t):
        if o == t or t == b:
            return o
        if o == b:
            return t
        conflicts.append(f"{where}: base {b!r}, room file {o!r}, LDtk {t!r}")
        return o

    keys = set(base["objects"]) | set(ours["objects"]) | set(theirs["objects"])
    objects = {}
    for key in sorted(keys):
        b, o, t = (d["objects"].get(key) for d in (base, ours, theirs))
        if o is None and t is None:
            continue
        if b is None:  # added on one side (or both)
            if o is not None and t is not None and o != t:
                conflicts.append(f"{key}: added differently on both sides")
            objects[key] = o or t
            continue
        if o is None or t is None:  # removed on one side
            other = t if o is None else o
            if other != b:
                conflicts.append(f"{key}: removed on one side, changed on the other")
                objects[key] = other
            continue
        merged = copy.deepcopy(o)
        for attr in ("at", "size", "kind", "layer"):
            merged[attr] = pick(f"{key}.{attr}", b.get(attr), o.get(attr), t.get(attr))
        names = set(b["fields"]) | set(o["fields"]) | set(t["fields"])
        merged["fields"] = {n: pick(f"{key}.{n}", b["fields"].get(n), o["fields"].get(n), t["fields"].get(n)) for n in sorted(names)}
        merged["fields"] = {n: v for n, v in merged["fields"].items() if v is not None or n in o["fields"]}
        objects[key] = merged
    out["objects"] = objects
    for name in set(base["fields"]) | set(ours["fields"]) | set(theirs["fields"]):
        out["fields"][name] = pick(f"room field {name}", base["fields"].get(name), ours["fields"].get(name), theirs["fields"].get(name))
    for layer in set(base["cells"]) | set(ours["cells"]) | set(theirs["cells"]):
        rb, ro, rt = (d["cells"].get(layer, {}).get("rows", []) for d in (base, ours, theirs))
        rows = []
        for r in range(max(len(ro), len(rt))):
            row = []
            for c in range(len((ro or rt)[r])):
                cell = lambda rows_, r=r, c=c: rows_[r][c] if r < len(rows_) else None  # noqa: E731
                row.append(pick(f"cell {layer}[{r},{c}]", cell(rb), cell(ro), cell(rt)) or ".")
            rows.append("".join(row))
        grid = (ours["cells"].get(layer) or theirs["cells"].get(layer))["grid"]
        out["cells"][layer] = {"grid": grid, "rows": rows}
    _fix_duplicated_ids(base, out)
    return out, conflicts


def _fix_duplicated_ids(base: dict, doc: dict) -> None:
    """An LDtk duplicate copies the `id` field that keys saved state and
    references: the copy (an object the base did not hold) gets its own; the
    original keeps its key, id and state."""
    seen: dict[str, str] = {}
    for key, o in sorted(doc["objects"].items(), key=lambda kv: kv[0] not in base["objects"]):
        ident = o["fields"].get("id")
        if not isinstance(ident, str) or not ident:
            continue
        if ident in seen:
            n = 2
            while any(x["fields"].get("id") == f"{ident}_{n}" for x in doc["objects"].values()):
                n += 1
            o["fields"]["id"] = f"{ident}_{n}"
        else:
            seen[ident] = key


def main(argv=None) -> int:
    from .ldtk import io

    from .dressing import operations_help

    ap = argparse.ArgumentParser(prog="python -m ambition_ldtk_tools.room_file", description=__doc__.split("\n\n", 1)[0],
                                 epilog=__doc__.split("\n\n", 1)[1] + "\n" + operations_help()
                                 + "\n(apply takes the prop, entity and cell operations; card edits go through `dress`.)",
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="action", required=True)
    for name in ("export", "apply", "compile", "import"):
        sp = sub.add_parser(name)
        if name == "export":
            sp.add_argument("--level", required=True)
            sp.add_argument("--out", type=Path)
        else:
            sp.add_argument("--file", type=Path, required=True)
        if name == "apply":
            sp.add_argument("--ops", required=True, help="a JSON file's path, or the JSON itself: one operation or a list")
        if name in ("apply", "compile", "import"):
            sp.add_argument("--dry-run", action="store_true")
    # Options may come before the action (`--file F apply --ops O`).
    argv = list(sys.argv[1:] if argv is None else argv)
    action = next((a for a in argv if a in ("export", "apply", "compile", "import")), None)
    if action is not None and argv[0] != action:
        argv.remove(action)
        argv.insert(0, action)
    args = ap.parse_args(argv)
    if args.action == "export":
        world = find_world(args.level)
        level = next(lv for lv in io.load_project(world)["levels"] if lv["identifier"] == args.level)
        doc = export_level(level, world.stem)
        out = args.out or Path(f"{args.level}.room.json")
        out.write_text(json.dumps(doc, indent=1) + "\n")
        save_base(doc)
        print(f"wrote {out} ({len(doc['objects'])} objects); import base recorded")
        return 0
    doc = json.loads(args.file.read_text())
    if args.action == "apply":
        from .dressing import load_ops

        for line in apply_ops(doc, load_ops(args.ops)):
            print(line)
        if not args.dry_run:
            args.file.write_text(json.dumps(doc, indent=1) + "\n")
        return 0
    world = find_world(doc["room"])
    project = io.load_project(world)
    if args.action == "compile":
        for line in compile_into(project, doc):
            print(line)
        if not args.dry_run:
            io.write_project(world, project)
            save_base(doc)
        return 0
    theirs = export_level(next(lv for lv in project["levels"] if lv["identifier"] == doc["room"]), world.stem)
    merged, conflicts = merge(load_base(doc["room"]), doc, theirs)
    for c in conflicts:
        print(f"CONFLICT {c}")
    if conflicts:
        print("nothing written: resolve the conflicts in the room file or in LDtk, then import again")
        return 1
    if not args.dry_run:
        args.file.write_text(json.dumps(merged, indent=1) + "\n")
        save_base(merged)
    print(f"imported: {len(merged['objects'])} objects" + (" (dry run)" if args.dry_run else ""))
    return 0
if __name__ == "__main__":
    raise SystemExit(main())
