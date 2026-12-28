"""The auto tiles that LDtk works out from the rules of a layer.

LDtk writes them when a person saves. A map that only our tools write has none,
so the tools work them out for each layer that the game draws (a layer with
the tag `editor` has its own writer). The rules are LDtk's
(`AutoLayerRuleDef.matches`, read 2026-12-28). A layer with a rule of a kind
that is not here keeps the tiles it has.
"""

from __future__ import annotations

from typing import Any, Iterator

from ambition_ldtk_tools.ldtk.paint_tags import EDITOR_ONLY

#: In a pattern: any cell that is not empty; negative, an empty cell.
ANYTHING = 1000001


def _is_simple(rule: dict[str, Any]) -> bool:
    """Whether a rule gives one known tile, with no chance in it."""
    rects = rule.get("tileRectsIds") or []
    moved = ("tileXOffset", "tileYOffset", "tileRandomXMin", "tileRandomXMax", "tileRandomYMin", "tileRandomYMax")
    return (
        len(rects) == 1 and len(rects[0]) == 1
        and rule.get("chance", 1) >= 1 and not rule.get("perlinActive")
        and rule.get("checker", "None") == "None" and rule.get("tileMode", "Single") == "Single"
        and not any(rule.get(key) for key in moved)
        and all(abs(int(value)) <= 999 or abs(int(value)) == ANYTHING for value in rule["pattern"])
    )


def _matches(rule: dict[str, Any], cells: list[int], width: int, height: int, cx: int, cy: int, dx: int, dy: int) -> bool:
    size = int(rule["size"])
    radius = size // 2
    for index, wanted in enumerate(rule["pattern"]):
        wanted = int(wanted)
        if wanted == 0:
            continue
        x, y = cx + dx * (index % size - radius), cy + dy * (index // size - radius)
        value = cells[y * width + x] if 0 <= x < width and 0 <= y < height else rule.get("outOfBoundsValue")
        if value is None:
            return False
        same = value != 0 if abs(wanted) == ANYTHING else value == abs(wanted)
        if same != (wanted > 0):
            return False
    return True


def _flips(rule: dict[str, Any]) -> Iterator[tuple[int, int, int]]:
    """The mirrored forms of a rule: LDtk's flip bits, and the way it reads."""
    yield 0, 1, 1
    if rule.get("flipX"):
        yield 1, -1, 1
    if rule.get("flipY"):
        yield 2, 1, -1
    if rule.get("flipX") and rule.get("flipY"):
        yield 3, -1, -1


def tiles_of(rules: list[dict[str, Any]], source: dict[str, Any], grid: int, tileset: dict[str, Any]) -> list[dict[str, Any]]:
    """The tiles that `rules` give for the cells of the instance `source`."""
    width, height, cells = int(source["__cWid"]), int(source["__cHei"]), source["intGridCsv"]
    columns, side = int(tileset["__cWid"]), int(tileset["tileGridSize"])
    pitch, padding = side + int(tileset.get("spacing") or 0), int(tileset.get("padding") or 0)
    tiles = []
    for index in range(width * height):
        cx, cy = index % width, index // width
        own = []
        for rule in rules:
            if (cx - int(rule.get("xOffset") or 0)) % max(1, int(rule.get("xModulo") or 1)):
                continue
            if (cy - int(rule.get("yOffset") or 0)) % max(1, int(rule.get("yModulo") or 1)):
                continue
            flip = next((bits for bits, dx, dy in _flips(rule) if _matches(rule, cells, width, height, cx, cy, dx, dy)), None)
            if flip is None:
                continue
            tile = int(rule["tileRectsIds"][0][0])
            own.append({
                "px": [cx * grid, cy * grid],
                "src": [padding + tile % columns * pitch, padding + tile // columns * pitch],
                "f": flip, "t": tile, "d": [int(rule["uid"]), index], "a": rule.get("alpha", 1),
            })
            if rule.get("breakOnMatch", True):
                break
        # The first rule is on top, and the first tile of a layer is beneath.
        tiles.extend(reversed(own))
    return tiles


def bake_painted_layers(project: dict[str, Any]) -> list[str]:
    """Give each layer that the game draws the tiles of its rules. The names of
    the layers whose tiles changed."""
    defs = project.get("defs") or {}
    tilesets = {tileset["uid"]: tileset for tileset in defs.get("tilesets") or [] if "uid" in tileset}
    changed = []
    for layer in defs.get("layers") or []:
        groups = [group for group in layer.get("autoRuleGroups") or [] if group.get("active", True)]
        rules = [rule for group in groups for rule in group.get("rules") or [] if rule.get("active", True)]
        tileset = tilesets.get(layer.get("tilesetDefUid"))
        if not rules or tileset is None or EDITOR_ONLY in (layer.get("uiFilterTags") or []):
            continue
        if any(group.get("isOptional") or group.get("requiredBiomeValues") for group in groups) or not all(map(_is_simple, rules)):
            continue
        source_uid = layer.get("autoSourceLayerDefUid") or layer["uid"]
        for level in project.get("levels") or []:
            instances = {instance.get("layerDefUid"): instance for instance in level.get("layerInstances") or []}
            drawn, source = instances.get(layer["uid"]), instances.get(source_uid)
            if drawn is None or source is None:
                continue
            drawn["__tilesetDefUid"], drawn["__tilesetRelPath"] = tileset["uid"], tileset.get("relPath")
            tiles = tiles_of(rules, source, int(layer["gridSize"]), tileset)
            place = lambda tile: (tile["px"], tile["src"], tile.get("f", 0))
            if list(map(place, tiles)) != list(map(place, drawn.get("autoLayerTiles") or [])):
                drawn["autoLayerTiles"] = tiles
                changed.append(f"{level.get('identifier')}: {layer['identifier']}")
    return changed
