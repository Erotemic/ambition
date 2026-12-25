"""A6 bounded trial: Tiled as another view over the same room operations.

    tiled_trial export --level R --out DIR    DIR/R.tmj: the room as a Tiled map (and its import base)
    tiled_trial import --level R --map FILE   the edits made in Tiled, as `dress` operations (JSON)

The map holds the room's picture as an image layer, its props and entities as
an object layer (each object named by its iid, its class the entity kind, its
fields as custom properties), its cards as a locked object layer (the recipe
owns them), and its Collision cells as a tile layer over a generated
one-tile-per-value tileset. `import` compares the map with the base `export`
wrote and prints the operations that make the room what the map says; apply
them with `room edit` (or `dress`), which writes each to its owner. An
unedited map imports as no operations.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

from . import room_model
from .ldtk.locate import find_world

COLORS = [(0, 0, 0, 0), (60, 110, 200, 160), (80, 200, 120, 160), (220, 180, 60, 160), (200, 80, 200, 160),
          (220, 90, 70, 160), (120, 120, 120, 160), (40, 200, 220, 160)]


def _tileset(out: Path, grid: int, values: int) -> dict:
    from PIL import Image

    image = Image.new("RGBA", (grid * values, grid), (0, 0, 0, 0))
    for v in range(1, values):
        image.paste(COLORS[v % len(COLORS)], (v * grid, 0, (v + 1) * grid, grid))
    image.save(out / "cells.png")
    return {"firstgid": 1, "name": "cells", "image": "cells.png", "imagewidth": grid * values, "imageheight": grid,
            "tilewidth": grid, "tileheight": grid, "tilecount": values, "columns": values, "margin": 0, "spacing": 0}


def _props(fields: dict) -> list[dict]:
    out = []
    for name, value in sorted(fields.items()):
        if value is None or isinstance(value, (dict, list)):
            continue
        kind = "bool" if isinstance(value, bool) else "int" if isinstance(value, int) else "float" if isinstance(value, float) else "string"
        out.append({"name": name, "type": kind, "value": value})
    return out


def export(room: str, out: Path) -> Path:
    world = find_world(room)
    model = room_model.room(world, room)
    out.mkdir(parents=True, exist_ok=True)
    w, h = model["size"]
    grid = next((g for g in model["layers"]["collision"] if g["layer"] == "Collision"), None)
    values = max([*(grid["csv"] if grid else [0]), 1]) + 1
    g = grid["grid"] if grid else 16
    layers = []
    next_id = 1
    picture = Path(world).resolve().parent.parent / "editor_art" / "rooms" / world.stem / f"{room}.png"
    if picture.is_file():
        layers.append({"id": next_id, "name": "Room picture", "type": "imagelayer", "image": str(picture), "x": 0, "y": 0,
                       "opacity": 1, "visible": True, "locked": True})
        next_id += 1
    if grid:
        layers.append({"id": next_id, "name": "Collision", "type": "tilelayer", "width": grid["cells"][0], "height": grid["cells"][1],
                       "x": 0, "y": 0, "opacity": 0.6, "visible": True, "data": [v + 1 if v else 0 for v in grid["csv"]]})
        next_id += 1
    objects, cards = [], []
    oid = 1
    for e in model["layers"]["entities"]:
        objects.append({"id": oid, "name": e["iid"], "type": e["kind"], "x": e["px"][0], "y": e["px"][1],
                        "width": e["size"][0], "height": e["size"][1], "rotation": 0, "visible": True,
                        "properties": _props(e["fields"])})
        oid += 1
    for c in model["layers"]["cards"]:
        cards.append({"id": oid, "name": str(c["fields"].get("id") or c["iid"]), "type": "SceneryCard", "x": c["px"][0], "y": c["px"][1],
                      "width": c["size"][0], "height": c["size"][1], "rotation": 0, "visible": True,
                      "properties": _props({"kind": c["fields"].get("kind"), "depth": c["fields"].get("depth")})})
        oid += 1
    layers.append({"id": next_id, "name": "Entities", "type": "objectgroup", "draworder": "topdown", "objects": objects,
                   "x": 0, "y": 0, "opacity": 1, "visible": True})
    layers.append({"id": next_id + 1, "name": "Cards (recipe)", "type": "objectgroup", "draworder": "topdown", "objects": cards,
                   "x": 0, "y": 0, "opacity": 1, "visible": True, "locked": True})
    tmj = {"type": "map", "version": "1.10", "tiledversion": "1.12.2", "orientation": "orthogonal", "renderorder": "right-down",
           "width": w // g, "height": h // g, "tilewidth": g, "tileheight": g, "infinite": False,
           "nextlayerid": next_id + 2, "nextobjectid": oid, "layers": layers, "tilesets": [_tileset(out, g, values)],
           "properties": [{"name": "ambition_room", "type": "string", "value": room}]}
    path = out / f"{room}.tmj"
    path.write_text(json.dumps(tmj, indent=1) + "\n")
    (out / f"{room}.base.tmj").write_text(path.read_text())
    return path


def _objects(tmj: dict, layer: str) -> dict[str, dict]:
    group = next((l for l in tmj["layers"] if l.get("name") == layer), {"objects": []})
    return {o["name"]: o for o in group["objects"]}


def _cells(tmj: dict) -> tuple[int, list[int]] | None:
    layer = next((l for l in tmj["layers"] if l.get("name") == "Collision"), None)
    if layer is None:
        return None
    data = layer["data"]
    if isinstance(data, str):
        raise SystemExit("save the map with CSV or JSON-array tile data")
    return layer["width"], [v - 1 if v else 0 for v in data]


def to_ops(base: dict, edited: dict) -> list[dict]:
    """The `dress` operations that turn `base` into `edited`."""
    ops = []
    grid = base["tilewidth"]
    b, e = _objects(base, "Entities"), _objects(edited, "Entities")
    for name, o in e.items():
        props = {p["name"]: p["value"] for p in o.get("properties") or []}
        if name not in b:
            ops.append({"op": "add_prop", "entity": {"type": o.get("type") or o.get("class") or "Prop", "px": [round(o["x"]), round(o["y"])],
                                                     "size": [round(o["width"]), round(o["height"])], "fields": props}})
            continue
        was = b[name]
        if (round(o["x"]), round(o["y"])) != (round(was["x"]), round(was["y"])):
            ops.append({"op": "move_prop", "iid": name, "px": [round(o["x"]), round(o["y"])]})
        before = {p["name"]: p["value"] for p in was.get("properties") or []}
        changed = {k: v for k, v in props.items() if before.get(k) != v}
        if changed:
            ops.append({"op": "set_prop", "iid": name, "fields": changed})
    for name in b:
        if name not in e:
            ops.append({"op": "remove_prop", "iid": name})
    bc, ec = _objects(base, "Cards (recipe)"), _objects(edited, "Cards (recipe)")
    for name, o in ec.items():
        if name in bc and (o["x"], o["y"]) != (bc[name]["x"], bc[name]["y"]):
            ops.append({"op": "move_card", "id": name.split("@")[0], "dx": round(o["x"] - bc[name]["x"]), "dy": round(o["y"] - bc[name]["y"])})
    cells_b, cells_e = _cells(base), _cells(edited)
    if cells_b and cells_e:
        width, old = cells_b
        _, new = cells_e
        for i, (x, y) in enumerate(zip(old, new)):
            if x != y:
                ops.append({"op": "paint", "layer": "Collision", "value": y, "rect": [(i % width) * grid, (i // width) * grid, grid, grid]})
    return ops


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="tiled_trial", description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="action", required=True)
    ex = sub.add_parser("export")
    ex.add_argument("--level", required=True)
    ex.add_argument("--out", type=Path, required=True)
    im = sub.add_parser("import")
    im.add_argument("--level", required=True)
    im.add_argument("--map", type=Path, required=True)
    args = ap.parse_args(argv)
    if args.action == "export":
        print(export(args.level, args.out))
        return 0
    base = json.loads(args.map.with_name(f"{args.level}.base.tmj").read_text())
    print(json.dumps(to_ops(base, json.loads(args.map.read_text())), indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
