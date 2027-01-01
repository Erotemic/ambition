"""One room model: every reader of a room asks here.

    room show --level R [--format json]

`project(world)` is the world as its files hold it (the `.ldtk` with each
room's cards from the card file), parsed once per version of its files and
shared: a reader must not change it. A writer edits a copy it loads itself
(`editable`) and writes it through `ldtk.io`.

`room(world, R)` is one room as data, in the layers the editors draw:
backdrop, cards, collision, entities (each with its editor picture and owner),
labels, and the overrides its generator keeps. The web editor, the agent CLI
(`room show`, `room owners`, `room view`, `dress`) and the editor pictures
read rooms here; the game's own preparation stays the authority on what a
room means, and nothing here converts a room for play.
"""

from __future__ import annotations

import json
from pathlib import Path

from .ldtk import io, scenery_file

_PROJECTS: dict[str, tuple[tuple, dict]] = {}
_ROOMS: dict[tuple, dict] = {}
STATS = {"hits": 0, "misses": 0}
#: Worlds kept parsed at once (the largest is ~30 MB of JSON).
KEEP = 4


def _stamp(path: Path) -> tuple:
    from . import generated_record, room_overrides

    out = []
    for p in (path, scenery_file.path_for(path), room_overrides.path_for(path), generated_record.record_path(path)):
        try:
            st = p.stat()
            out.append((st.st_mtime_ns, st.st_size))
        except FileNotFoundError:
            out.append(None)
    return tuple(out)


def project(world: Path) -> dict:
    """The world, shared and read-only, parsed once per version of its files."""
    key = str(Path(world).resolve())
    stamp = _stamp(Path(world))
    held = _PROJECTS.get(key)
    if held is not None and held[0] == stamp:
        STATS["hits"] += 1
        return held[1]
    STATS["misses"] += 1
    loaded = io.load_project(Path(world))
    _PROJECTS.pop(key, None)
    while len(_PROJECTS) >= KEEP:
        _PROJECTS.pop(next(iter(_PROJECTS)))
    _PROJECTS[key] = (stamp, loaded)
    return loaded


def adopt(world: Path, project: dict) -> None:
    """`project` is the world as its files now hold it (a writer that kept its
    parse, `dressing.fast_apply`): readers get it without parsing the file again."""
    key = str(Path(world).resolve())
    _PROJECTS.pop(key, None)
    _PROJECTS[key] = (_stamp(Path(world)), project)


def editable(world: Path) -> dict:
    """A private copy of the world for a writer."""
    return io.load_project(Path(world))


def level(world: Path, room_id: str) -> dict:
    found = next((lv for lv in project(world).get("levels") or [] if lv.get("identifier") == room_id), None)
    if found is None:
        raise KeyError(f"no room {room_id!r} in {Path(world).name}")
    return found


def _fields(instances) -> dict:
    return {fi["__identifier"]: fi.get("__value") for fi in instances or []}


def room(world: Path, room_id: str) -> dict:
    """One room as layers, cached with its world."""
    world = Path(world)
    key = (str(world.resolve()), room_id, _stamp(world))
    if key in _ROOMS:
        STATS["hits"] += 1
        return _ROOMS[key]
    from . import generated_record, room_overrides

    proj = project(world)
    lv = level(world, room_id)
    names = {
        layer["identifier"]: {v["value"]: v.get("identifier") for v in layer.get("intGridValues") or []}
        for layer in (proj.get("defs") or {}).get("layers") or [] if layer.get("__type") == "IntGrid" or layer.get("type") == "IntGrid"
    }
    status, generator = generated_record.owner(world, room_id)
    fields = _fields(lv.get("fieldInstances"))
    model = {
        "world": world.stem, "room": room_id, "size": [lv["pxWid"], lv["pxHei"]],
        "world_position": [lv.get("worldX", 0), lv.get("worldY", 0)],
        "owner": {"status": status, "generator": generator},
        "fields": fields,
        "picture": lv.get("bgRelPath"),
        "layers": {"backdrop": {k: fields.get(k) for k in ("parallax_theme", "backdrop", "biome", "bg_color") if k in fields},
                   "cards": [], "collision": [], "entities": [], "labels": []},
        "overrides": room_overrides.load(world).get(room_id, []),
    }
    layers = model["layers"]
    for li in lv.get("layerInstances") or []:
        if li.get("__type") == "IntGrid":
            layers["collision"].append({"layer": li["__identifier"], "grid": li["__gridSize"], "cells": [li["__cWid"], li["__cHei"]],
                                        "values": {str(k): v for k, v in names.get(li["__identifier"], {}).items()},
                                        "csv": li.get("intGridCsv") or []})
            continue
        for e in li.get("entityInstances") or []:
            kind = e.get("__identifier")
            f = _fields(e.get("fieldInstances"))
            if kind == "SceneryCard":
                card = scenery_file.compact(e)
                layers["cards"].append(card)
                continue
            item = {"iid": e["iid"], "kind": kind, "layer": li["__identifier"], "px": list(e["px"]),
                    "size": [e.get("width"), e.get("height")],
                    "fields": {k: v for k, v in f.items() if k != "picture"}, "picture": f.get("picture")}
            (layers["labels"] if kind == "DebugLabel" else layers["entities"]).append(item)
    _ROOMS[key] = model
    while len(_ROOMS) > 64:
        _ROOMS.pop(next(iter(_ROOMS)))
    STATS["misses"] += 1
    return model


def summary(model: dict) -> str:
    layers = model["layers"]
    owner = model["owner"]
    lines = [f"{model['room']} ({model['world']}) {model['size'][0]}x{model['size'][1]} at {model['world_position']}; "
             f"owner {owner['status']}" + (f" by {owner['generator']}" if owner["generator"] else "")]
    lines.append("backdrop: " + (", ".join(f"{k}={v}" for k, v in layers["backdrop"].items()) or "none"))
    lines.append(f"cards: {len(layers['cards'])} (id, kind, room px, depth)")
    for c in layers["cards"]:
        f = c["fields"]
        lines.append(f"  {str(f.get('id', c['iid'])):<28} {str(f.get('kind', '')):<36} {str(c['px']):<14} {f.get('depth', '')}")
    for grid in layers["collision"]:
        filled = sum(1 for v in grid["csv"] if v)
        lines.append(f"cells {grid['layer']}: {grid['cells'][0]}x{grid['cells'][1]} of {grid['grid']} px, {filled} filled")
    lines.append(f"entities: {len(layers['entities'])}")
    for e in layers["entities"]:
        named = e["fields"].get("name") or e["fields"].get("kind") or e["fields"].get("id") or ""
        lines.append(f"  {e['kind']:<14} {e['iid']:<28} {str(e['px']):<12} {e['size'][0]}x{e['size'][1]}  {named}")
    lines.append(f"labels: {len(layers['labels'])}")
    if model["overrides"]:
        lines.append(f"overrides its generator keeps: {len(model['overrides'])}")
        lines.extend("  " + json.dumps(op) for op in model["overrides"])
    return "\n".join(lines)


def main(argv=None) -> int:
    import argparse

    from .ldtk.locate import resolve_ldtk

    ap = argparse.ArgumentParser(prog="ambition_ldtk_tools room show", description=__doc__.splitlines()[0])
    ap.add_argument("--level", required=True)
    ap.add_argument("--ldtk", type=Path)
    ap.add_argument("--format", choices=["text", "json"], default="text")
    args = ap.parse_args(argv)
    model = room(resolve_ldtk(args.ldtk, args.level), args.level)
    print(json.dumps(model) if args.format == "json" else summary(model))
    return 0


def editor_definitions(proj: dict) -> dict:
    """Read the dimensions and scalar field rules from this world's definitions."""
    from .vocabulary import _default_of, _enum_values

    def fields(rows):
        return {f["identifier"]: dict(kind=f.get("__type"), nullable=f.get("canBeNull", False),
                                      default=_default_of(f), choices=_enum_values(proj, f),
                                      min=f.get("min"), max=f.get("max"), doc=f.get("doc"))
                for f in rows}

    return {d["identifier"]: dict(size=[d["width"], d["height"]],
                                  pivot=[d.get("pivotX", 0), d.get("pivotY", 0)],
                                  resize=[d.get("resizableX", False), d.get("resizableY", False)],
                                  min=[d.get("minWidth"), d.get("minHeight")],
                                  max=[d.get("maxWidth"), d.get("maxHeight")],
                                  fields=fields(d.get("fieldDefs", [])))
            for d in proj["defs"]["entities"]}


def editor_objects(level: dict, source: dict, left: int, top: int) -> list[dict]:
    """Use room pixels for the pivot. Keep the source position for the writer."""
    from . import platform_routes, sign_text

    objects = {item["iid"]: item for group in ("entities", "labels") for item in source["layers"][group]}
    out = []
    links = platform_routes.Links(level)
    signs = sign_text.holders(level)
    for layer in level["layerInstances"]:
        dx, dy = (layer.get(f"__pxTotalOffset{axis}", layer.get(f"pxOffset{axis}", 0)) for axis in "XY")
        for entity in layer.get("entityInstances") or []:
            item = objects.get(entity["iid"])
            if item is None:
                continue
            x, y = item["px"]
            route = links.route(item["iid"])
            if route:
                # The points of a path are of its level, whatever the offset of a layer.
                route["points"] = [[left + a, top + b] for a, b in route["points"]]
            out.append(dict(text=(item["fields"].get("text") or "") if item["kind"] == "DebugLabel" else "",
                            sign=signs.get(item["iid"]) or "",
                            route=route, along=links.group(item["iid"])[1:],
                            iid=item["iid"], kind=item["kind"], layer=item["layer"], level=level["identifier"],
                            at=[left + dx + x, top + dy + y], size=item["size"], pivot=entity.get("__pivot", [0, 0]),
                            offset=[dx, dy], name=item["fields"].get("name") or item["fields"].get("cue") or "", id=item["fields"].get("id") or "",
                            path=item["fields"].get("path_id") or "", speed=item["fields"].get("speed"),
                            sweep=item["fields"].get("sweep_dx"), points=item["fields"].get("points")))
    return out


def validate_instance(project, kind, fields, size=None, original=None):
    """Check changed scalar fields and dimensions against the selected world."""
    import math
    import re
    from .vocabulary import _enum_values

    definition = next((d for d in project["defs"]["entities"] if d["identifier"] == kind), None)
    if definition is None:
        raise SystemExit(f"Unknown entity {kind}")
    if size is not None:
        if len(size) != 2:
            raise SystemExit(f"{kind} needs a width and height")
        for i, (dim, axis) in enumerate([("width", "X"), ("height", "Y")]):
            previous = (original or definition)[dim]
            v = size[i]
            if type(v) not in (float, int) or not math.isfinite(v) or v != int(v) or v <= 0:
                raise SystemExit(f"{kind} needs a positive integer {dim}")
            if v == previous:
                continue
            if not definition.get("resizable" + axis):
                raise SystemExit(f"{kind} has a fixed {dim}")
            lo, hi = (definition.get(k + dim.title()) for k in ("min", "max"))
            if (lo is not None and v < lo) or (hi is not None and v > hi):
                raise SystemExit(f"{kind} {dim} outside its limits ({lo}, {hi})")
    defs = {f["identifier"]: f for f in definition.get("fieldDefs", [])}
    for key, value in fields.items():
        if key not in defs:
            raise SystemExit(f"Unknown field {kind}.{key}")
        f = defs[key]
        ty = f.get("__type")
        if value is None:
            valid = f.get("canBeNull", False)
        elif ty in ("Int", "Float"):
            valid = type(value) in (float, int) and math.isfinite(value)
            valid = valid and (ty != "Int" or type(value) is int)
            valid = valid and (f.get("min") is None or value >= f["min"])
            valid = valid and (f.get("max") is None or value <= f["max"])
        elif ty == "Bool":
            valid = type(value) is bool
        elif ty == "String":
            valid = isinstance(value, str)
        elif ty == "Color":
            valid = isinstance(value, str) and re.fullmatch(r"#[\da-fA-F]{6}", value)
        elif ty and not ty.startswith("Array") and (choices := _enum_values(project, f)) is not None:
            valid = value in choices
        else:
            continue
        if not valid:
            raise SystemExit(f"Invalid {ty} for {kind}.{key}: {value!r}")


def mentions(key) -> list[str]:
    """Where a script, a conversation, a data file or a map generator names the
    gameplay id `key`, as `file:line`. It is text: a match can be another thing
    with that name. A short id, or one plain word, is not looked for."""
    import re
    import subprocess

    if not key or "_" not in key or len(key) < 6:
        return []
    repo = Path(__file__).resolve().parents[3]
    alone = re.compile(rf"(?<![\w.-]){re.escape(key)}(?![\w-])")
    hits = []
    for folder, where in ((repo, ["game/ambition_content", "game/ambition_content_modules"]),
                          (repo / "game/ambition_map_assets", ["."])):
        done = subprocess.run(["git", "grep", "-nIF", key, "--", *(f"{w}/*.{kind}" for w in where for kind in ("ron", "yarn", "rhai", "rs", "py"))],
                              cwd=folder, capture_output=True, text=True, errors="replace")
        for line in done.stdout.splitlines():
            path, number, text = line.split(":", 2)
            if alone.search(text):
                hits.append(f"{Path(path).name}:{number}")
    return hits


def inbound(world, iid, gameplay_id=None, stage=None):
    """Find direct LDtk references and exact gameplay keys before removal."""
    from .ldtk.locate import world_files

    keys = {key for key in (iid, gameplay_id) if key}

    def refers(value):
        if isinstance(value, dict):
            return value.get("entityIid") in keys
        if isinstance(value, list):
            return any(map(refers, value))
        return isinstance(value, str) and value in keys

    hits = []
    for path in sorted({world.resolve(), *(p.resolve() for p in world_files())}):
        if stage is not None:
            stage.watch(path)
        if path != world.resolve():
            raw = path.read_bytes()
            if not any(json.dumps(k, ensure_ascii=False).encode() in raw for k in keys):
                continue
        for level in project(path)["levels"]:
            owners = [level]
            for layer in level.get("layerInstances") or []:
                owners.extend(layer.get("entityInstances") or [])
            for owner in owners:
                if path == world.resolve() and owner.get("iid") == iid:
                    continue
                for field in owner.get("fieldInstances") or []:
                    if refers(field.get("__value")):
                        hits.append(f"{path.name} · {level['identifier']} · {owner['iid']} · {field['__identifier']}")
    return hits
