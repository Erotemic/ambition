#!/usr/bin/env python3
"""Write the first map of a new game: layers to paint on, rules that draw the
ground, and one empty room.

    python -m ambition_ldtk_tools world starter mygame/worlds/cave.ldtk \\
        --tileset starter_tileset.png

The picture has the places of the starter tileset (`starter_tiles.py`). It
belongs to the game: it is copied beside the map, unless it is there. Draw over
it, or replace the rules in LDtk.
"""

from __future__ import annotations

import argparse
import copy
import shutil
import sys
import uuid
from pathlib import Path
from typing import Any

from ambition_ldtk_tools import starter_tiles
from ambition_ldtk_tools.area_authoring import compile_area_create_plan
from ambition_ldtk_tools.edit.level_add_field_def import _add_level_field
from ambition_ldtk_tools.ldtk.io import load_project, write_project
from ambition_ldtk_tools.validate import KNOWN_ENTITIES
from ambition_ldtk_tools.world_init import DEFAULT_SOURCE, empty_project

DEFAULT_SIZE = "40x23"
GRID = starter_tiles.TILE


def _layer(uid: int, name: str, tileset: int, doc: str, tags: list[str]) -> dict[str, Any]:
    return {
        "__type": "Tiles", "identifier": name, "type": "Tiles", "uid": uid, "doc": doc, "uiColor": None,
        "gridSize": GRID, "guideGridWid": 0, "guideGridHei": 0, "displayOpacity": 1, "inactiveOpacity": 1,
        "hideInList": False, "hideFieldsWhenInactive": True, "canSelectWhenInactive": True, "renderInWorldView": True,
        "pxOffsetX": 0, "pxOffsetY": 0, "parallaxFactorX": 0, "parallaxFactorY": 0, "parallaxScaling": True,
        "requiredTags": [], "excludedTags": [], "autoTilesKilledByOtherLayerUid": None, "uiFilterTags": tags,
        "useAsyncRender": False, "intGridValues": [], "intGridValuesGroups": [], "autoRuleGroups": [],
        "autoSourceLayerDefUid": None, "tilesetDefUid": tileset, "tilePivotX": 0, "tilePivotY": 0, "biomeFieldUid": None,
    }


def starter_project(source: dict[str, Any], picture: str, *, iid: str, room: str, size: tuple[int, int]) -> dict[str, Any]:
    """The map, from the entity definitions of `source`. `picture` is the path
    of the tileset from the map."""
    project = empty_project(source, iid, int(source["nextUid"]))

    def alloc() -> int:
        project["nextUid"] += 1
        return project["nextUid"] - 1

    defs = project["defs"]
    tileset = alloc()
    defs["tilesets"] = [{
        "__cWid": starter_tiles.COLUMNS, "__cHei": starter_tiles.ROWS, "identifier": "Starter", "uid": tileset,
        "relPath": picture, "embedAtlas": None, "pxWid": starter_tiles.COLUMNS * GRID, "pxHei": starter_tiles.ROWS * GRID,
        "tileGridSize": GRID, "spacing": 0, "padding": 0, "tags": [], "tagsSourceEnumUid": None, "enumTags": [],
        "customData": [], "savedSelections": [], "cachedPixelData": None,
    }]
    # The engine's nouns, as boxes: their pictures are of another game.
    defs["entities"] = [entity for entity in defs["entities"] if entity["identifier"] in KNOWN_ENTITIES]
    for entity in defs["entities"]:
        entity.update(renderMode="Rectangle", tilesetId=None, tileRect=None, uiTileRect=None)
        for field in entity["fieldDefs"]:
            field["tilesetUid"] = None
    for enum in defs["enums"]:
        enum["iconTilesetUid"] = None
        for value in enum["values"]:
            value["tileRect"] = None
    _add_level_field(project, "painted_ground", "String", "auto (default), only or under: when paint takes the place of the default look.", None)

    layers = {layer["identifier"]: layer for layer in defs["layers"]}
    grids = {"Collision": (starter_tiles.earth_rules, "Solid"), "Climbable": (starter_tiles.ladder_rules, "Ladder")}
    for name, (rules_of, value_name) in grids.items():
        layer = layers[name]
        value = next(value["value"] for value in layer["intGridValues"] if value["identifier"] == value_name)
        rules = [(value_name, rules_of(value, alloc))]
        if name == "Collision":
            plank = next(value["value"] for value in layer["intGridValues"] if value["identifier"] == "OneWayUp")
            rules.append(("OneWayUp", starter_tiles.plank_rules(plank, alloc)))
        layer["tilesetDefUid"] = tileset
        layer["autoRuleGroups"] = [{
            "uid": alloc(), "name": group, "color": None, "icon": None, "active": True, "isOptional": False, "rules": rules,
            "usesWizard": False, "collapsed": True, "biomeRequirementMode": 0, "requiredBiomeValues": [],
        } for group, rules in rules]
    entities = [layer for layer in defs["layers"] if layer["type"] == "Entities"]
    defs["layers"] = [
        _layer(alloc(), "Foreground", tileset, "In front of bodies, and fixed in the room.", ["front"]),
        *entities,
        _layer(alloc(), "Decor", tileset, "On the ground, behind bodies.", []),
        layers["Climbable"],
        layers["Collision"],
        layers["Water"],
        _layer(alloc(), "Background", tileset, "A wall behind doors and ladders. Give a layer like it a parallax factor for far hills.", ["back"]),
    ]
    width, height = size[0] * GRID, size[1] * GRID
    solid = lambda name, x, y, w, h: {"type": "Solid", "px": [x, y], "size": [w, h], "fields": {"name": name}}
    plan, *_ = compile_area_create_plan(project, {
        "id": room, "level_id": room, "world_x": 0, "world_y": 0, "px_wid": width, "px_hei": height, "fill_collision": "empty",
        "entities": [
            {"type": "PlayerStart", "px": [3 * GRID, height - 3 * GRID - 46], "size": [28, 46], "fields": {"name": "start"}},
            solid("floor", 0, height - 3 * GRID, width, 3 * GRID),
            solid("west", 0, 0, GRID, height - 3 * GRID),
            solid("east", width - GRID, 0, GRID, height - 3 * GRID),
        ],
    }, replace_existing=False)
    plan.apply(project)
    level = project["levels"][0]
    made = {instance["layerDefUid"]: instance for instance in level["layerInstances"]}
    level["layerInstances"] = [made.get(layer["uid"]) or _blank_instance(level, layer) for layer in defs["layers"]]
    return project


def _blank_instance(level: dict[str, Any], layer: dict[str, Any]) -> dict[str, Any]:
    wide, high = level["pxWid"] // GRID, level["pxHei"] // GRID
    return {
        "__identifier": layer["identifier"], "__type": layer["type"], "__cWid": wide, "__cHei": high, "__gridSize": GRID,
        "__opacity": 1, "__pxTotalOffsetX": 0, "__pxTotalOffsetY": 0, "__tilesetDefUid": layer.get("tilesetDefUid"),
        "__tilesetRelPath": None, "iid": str(uuid.uuid5(uuid.NAMESPACE_URL, f"ambition:{level['iid']}:{layer['identifier']}")),
        "levelId": level["uid"], "layerDefUid": layer["uid"], "pxOffsetX": 0, "pxOffsetY": 0, "visible": True,
        "optionalRules": [], "intGridCsv": [0] * (wide * high) if layer["type"] == "IntGrid" else [], "autoLayerTiles": [],
        "seed": level["uid"], "overrideTilesetUid": None, "gridTiles": [], "entityInstances": [],
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="ambition_ldtk_tools world starter", description=__doc__.splitlines()[0])
    ap.add_argument("target", type=Path, help="the new .ldtk file; it must not exist")
    ap.add_argument("--tileset", type=Path, required=True, help="a PNG with the places of the starter tileset")
    ap.add_argument("--room", default="start", help="the id of the room (default: start)")
    ap.add_argument("--size", default=DEFAULT_SIZE, help=f"cells across x down (default {DEFAULT_SIZE})")
    ap.add_argument("--source", type=Path, default=DEFAULT_SOURCE, help="the map to take the entity definitions from")
    args = ap.parse_args(argv)
    try:
        size = tuple(int(side) for side in args.size.lower().split("x"))
        assert len(size) == 2 and min(size) >= 8
    except (ValueError, AssertionError):
        ap.error("--size is cells across x down, at least 8x8")
    for path, wanted in ((args.target, False), (args.tileset, True), (args.source, True)):
        if path.exists() != wanted:
            print(f"error: {path} {'does not exist' if wanted else 'already exists'}", file=sys.stderr)
            return 2
    picture = args.target.parent / args.tileset.name
    # The definitions are read as they are: no scenery cards.
    project = starter_project(
        copy.deepcopy(load_project(args.source)), picture.name, iid=f"{args.target.stem}-world", room=args.room, size=size,
    )
    args.target.parent.mkdir(parents=True, exist_ok=True)
    if not picture.exists():
        shutil.copyfile(args.tileset, picture)
    write_project(args.target, project)
    print(f"wrote {args.target}, room `{args.room}`, painted with {picture}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
