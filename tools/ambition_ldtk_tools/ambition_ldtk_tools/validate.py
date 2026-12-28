#!/usr/bin/env python3
"""Validate the Ambition subset of LDtk used by the sandbox.

This script has two layers:

1. Optional official LDtk JSON Schema validation through Python's `jsonschema`
   package when `--schema` is provided, avoiding Node/npm tooling.
2. Ambition-specific contracts: active-area stitching, PlayerStart counts,
   known entity identifiers, top-left pivots, direct bevy_ecs_ldtk spawning
   compatibility, and required custom fields.
"""

from __future__ import annotations

#: Entities that only present a room: their box may lie outside it.
PRESENTATION_ENTITIES = frozenset({"SceneryCard"})

import argparse
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

from ambition_ldtk_tools.ldtk.auto_tiles import bake_painted_layers
from ambition_ldtk_tools.ldtk.paint_tags import EDITOR_ONLY
from ambition_ldtk_tools.ldtk.issues import Issue, format_issue_lines, has_errors
from ambition_ldtk_tools.validate_rules.authoring_hygiene import authoring_hygiene_issues
from ambition_ldtk_tools.validate_rules.entity_contract import (
    contract_authorability_issues,
    contract_identifiers,
    entity_contract_issues,
)
from ambition_ldtk_tools.validate_rules.messages import issues_from_messages
from ambition_ldtk_tools.validate_rules.official_schema import validate_official_schema

PKG_DIR = Path(__file__).resolve().parent
DEFAULT_SCHEMA_PATH = PKG_DIR.parent / "schemas" / "ldtk" / "JSON_SCHEMA.json"
OFFICIAL_SCHEMA_URL = "https://ldtk.io/files/JSON_SCHEMA.json"

# The list now comes from the LDtk authoring contract, which the Rust `contract::prover` pins
# against the converter registry in both directions.
KNOWN_ENTITIES = contract_identifiers()
GRID = 16
AMBITION_LAYER = "Ambition"

FIRST_CLASS_FIELD_DEF_FIELDS = [
    "allowOutOfLevelRef",
    "allowedRefTags",
    "allowedRefs",
    "autoChainRef",
    "editorDisplayScale",
    "editorLinkStyle",
    "editorShowInWorld",
    "exportToToc",
    "searchable",
    "symmetricalRef",
]

FIELD_DEF_TYPE_BY_HUMAN_TYPE = {
    "Int": "F_Int",
    "Float": "F_Float",
    "String": "F_String",
    "Text": "F_Text",
    "Bool": "F_Bool",
    "Color": "F_Color",
    "Point": "F_Point",
    "Path": "F_Path",
    "EntityRef": "F_EntityRef",
    "Tile": "F_Tile",
}

FIELD_DEF_EDITOR_DEFAULTS = {
    "acceptFileTypes": None,
    "allowOutOfLevelRef": False,
    "allowedRefTags": [],
    "allowedRefs": "Any",
    "allowedRefsEntityUid": None,
    "arrayMaxLength": None,
    "arrayMinLength": None,
    "autoChainRef": True,
    "canBeNull": True,
    "defaultOverride": None,
    "doc": None,
    "editorAlwaysShow": False,
    "editorCutLongValues": True,
    "editorDisplayColor": None,
    "editorDisplayMode": "NameAndValue",
    "editorDisplayPos": "Above",
    "editorDisplayScale": 1,
    "editorLinkStyle": "StraightArrow",
    "editorShowInWorld": False,
    "editorTextPrefix": None,
    "editorTextSuffix": None,
    "exportToToc": False,
    "isArray": False,
    "max": None,
    "min": None,
    "regex": None,
    "searchable": False,
    "symmetricalRef": False,
    "textLanguageMode": None,
    "tilesetUid": None,
    "useForSmartColor": False,
}

ENTITY_DEF_EDITOR_DEFAULTS = {
    "allowOutOfBounds": False,
    "doc": None,
    "exportToToc": False,
    "fillOpacity": 0.35,
    "hollow": False,
    "keepAspectRatio": False,
    "limitBehavior": "DiscardOldOnes",
    "limitScope": "PerLevel",
    "lineOpacity": 1.0,
    "maxCount": 0,
    "maxHeight": 0,
    "maxWidth": 0,
    "minHeight": 0,
    "minWidth": 0,
    "nineSliceBorders": [],
    "pivotX": 0.0,
    "pivotY": 0.0,
    "renderMode": "Rectangle",
    "resizableX": True,
    "resizableY": True,
    "showName": True,
    "tags": [],
    "tileOpacity": 1.0,
    "tileRect": None,
    "tileRenderMode": "Cover",
    "tilesetId": None,
    "uiTileRect": None,
}


def field_value(fields, name, default=None):
    for field in fields or []:
        if field.get("__identifier") == name:
            return field.get("__value")
    return default


def editor_value_for(value, human_type):
    if value is None:
        return []
    # ⛔ AN ENTITY REFERENCE'S EDITOR VALUE IS THE TARGET'S IID, NOT THE REF.
    # `__value` is the `{entityIid, layerIid, levelIid, worldIid}` object; the
    # editor stores only `V_String(entityIid)` and derives the rest. Writing
    # `str()` of the object (a Python dict repr) made every reference
    # unresolvable to the editor, so each editor save NULLED it (2026-10-24:
    # five mount links lost in one save of sandbox.ldtk).
    if human_type == "EntityRef" and isinstance(value, dict):
        return [{"id": "V_String", "params": [str(value.get("entityIid"))]}]
    # A tile's editor value is its rectangle, `x,y,w,h`; the tileset is the
    # field definition's.
    if human_type == "Tile" and isinstance(value, dict):
        return [{"id": "V_String", "params": [",".join(str(int(value[k])) for k in ("x", "y", "w", "h"))]}]
    if human_type in {"String", "Text", "Color", "Path", "EntityRef", "Tile"}:
        return [{"id": "V_String", "params": [str(value)]}]
    if human_type == "Bool":
        return [{"id": "V_Bool", "params": [bool(value)]}]
    if human_type == "Int":
        return [{"id": "V_Int", "params": [int(value)]}]
    if human_type == "Float":
        return [{"id": "V_Float", "params": [float(value)]}]
    if isinstance(value, list):
        values = []
        for item in value:
            values.extend(
                editor_value_for(item, human_type.replace("Array<", "").rstrip(">"))
            )
        return values
    return [{"id": "V_String", "params": [str(value)]}]


def validate_bool_is_not_null(errors, owner, field):
    """A Bool field holds true or false. LDtk's editor never writes a null
    one, and `bevy_ecs_ldtk` refuses the WHOLE file over one ("invalid type:
    null, expected a boolean"), so no tile of any of its levels is painted.
    The game's own parser reads null as false, so only the painting breaks,
    silently. `repair` writes false (`fill_null_bools`)."""
    if field.get("__type") == "Bool" and field.get("__value") is None:
        errors.append(
            f"{owner} field {field.get('__identifier')!r} is a null Bool; "
            f"bevy_ecs_ldtk refuses the file (run `repair`: it writes false)"
        )


def validate_field_instance_editor_value(errors, owner, field):
    # Intentionally empty: LDtk 1.5.3 writes `__value` with empty
    # `realEditorValues` natively for fields that inherit a `defaultOverride`
    # from the entity definition. Treating that pattern as an error means
    # flagging the editor's own output as broken, which violates the rule
    # that a file the LDtk editor writes must run unchanged. The package
    # repair command (`python -m ambition_ldtk_tools repair`) is available
    # for anyone who wants to canonicalize JSON for diff readability, but
    # it is not required for runtime correctness.
    _ = errors, owner, field


def active_area(level):
    value = field_value(level.get("fieldInstances", []), "activeArea", None)
    if isinstance(value, str) and value.strip():
        return value.strip()
    return level.get("identifier", "<unnamed>")


def ambition_layer(level):
    for layer in level.get("layerInstances") or []:
        if layer.get("__identifier") == AMBITION_LAYER:
            return layer
    return None


def entity_name(entity):
    return f"{entity.get('__identifier')} {entity.get('iid', '<no-iid>')}"


def rect(entity):
    px = entity.get("px") or [0, 0]
    return (
        float(px[0]),
        float(px[1]),
        float(entity.get("width", 0) or 0),
        float(entity.get("height", 0) or 0),
    )


def strict_rects_intersect(a, b):
    ax, ay, aw, ah = a
    bx, by, bw, bh = b
    return ax < bx + bw and ax + aw > bx and ay < by + bh and ay + ah > by


def touches_level_edge(entity, width, height):
    x, y, w, h = rect(entity)
    return x <= 0 or y <= 0 or x + w >= width or y + h >= height


def center(rect_value):
    x, y, w, h = rect_value
    return (x + w * 0.5, y + h * 0.5)


#: The Collision values that stop a body from each side: solid and the two
#: blink walls (`area_authoring._COLLISION_SOLID` and its neighbours).
WALL_VALUES = frozenset({1, 3, 4})


class PaintedWalls:
    """The painted wall cells of one level, in the level's own pixels."""

    def __init__(self, grid: int, width: int, cells: set[tuple[int, int]]):
        self.grid, self.width, self.cells = grid, width, cells

    def _touched(self, area):
        x, y, w, h = area
        g = self.grid
        for cy in range(int(y // g), int(-(-(y + h) // g))):
            for cx in range(int(x // g), int(-(-(x + w) // g))):
                yield cx, cy

    def covers(self, area) -> bool:
        return bool(self.cells) and all(cell in self.cells for cell in self._touched(area))

    def depth(self, area) -> float:
        """How far `area` is in a wall: the greatest of the least pushes, one
        for each cell, that take it out of that cell."""
        x, y, w, h = area
        g = self.grid
        return max(
            (
                min(
                    min(x + w, (cx + 1) * g) - max(x, cx * g),
                    min(y + h, (cy + 1) * g) - max(y, cy * g),
                )
                for cx, cy in self._touched(area)
                if (cx, cy) in self.cells
            ),
            default=0.0,
        )


def painted_walls(level) -> PaintedWalls:
    for layer in level.get("layerInstances") or []:
        if layer.get("__identifier") == "Collision":
            wide = int(layer.get("__cWid") or 1)
            cells = {(i % wide, i // wide) for i, v in enumerate(layer.get("intGridCsv") or []) if v in WALL_VALUES}
            return PaintedWalls(int(layer.get("__gridSize") or 16), wide, cells)
    return PaintedWalls(16, 1, set())


def player_spawn_rect(position, half_w=14.0, half_h=23.0):
    x, y = position
    return (x - half_w, y - half_h, half_w * 2.0, half_h * 2.0)




def _wrapper_payload(wrapper):
    """Return ``(id, params)`` for an LDtk ValueWrapper dict, or ``None``.

    LDtk encodes default/editor values as Haxe-enum wrapper objects such as
    ``{"id": "V_String", "params": ["Door"]}``. The editor omits
    ``realEditorValues`` when an instance value is exactly the field default;
    comparing through this helper lets repair mirror that behavior instead of
    forcing noisy non-editor metadata back into editor-saved files.
    """
    if not isinstance(wrapper, dict):
        return None
    if "id" not in wrapper or "params" not in wrapper:
        return None
    params = wrapper.get("params")
    if not isinstance(params, list):
        return None
    return wrapper.get("id"), list(params)


def _scalar_editor_value_id(human_type):
    if human_type in {"String", "Text", "Color", "Path", "EntityRef", "Tile"}:
        return "V_String"
    if human_type == "Bool":
        return "V_Bool"
    if human_type == "Int":
        return "V_Int"
    if human_type == "Float":
        return "V_Float"
    return None


def _coerce_for_editor_compare(value, human_type):
    if value is None:
        return None
    if human_type == "Bool":
        return bool(value)
    if human_type == "Int":
        return int(value)
    if human_type == "Float":
        return float(value)
    return str(value)


def _value_matches_default_override(value, human_type, field_def):
    """True when LDtk would omit ``realEditorValues`` for this value.

    In files saved by LDtk 1.5.3, field instances whose ``__value`` equals the
    field definition's ``defaultOverride`` usually keep ``realEditorValues: []``.
    Earlier Ambition tools filled every non-null instance value, so simply
    opening and saving in LDtk produced a large "repair" diff. Treat the editor
    as source-of-truth here: default-equal values are canonical with an empty
    editor-value array.
    """
    if value is None or not field_def:
        return value is None
    payload = _wrapper_payload(field_def.get("defaultOverride"))
    if payload is None:
        return False
    wrapper_id, params = payload
    expected_wrapper = _scalar_editor_value_id(human_type)
    if expected_wrapper is not None and wrapper_id != expected_wrapper:
        return False
    if len(params) != 1:
        return False
    try:
        return _coerce_for_editor_compare(
            value, human_type
        ) == _coerce_for_editor_compare(params[0], human_type)
    except (TypeError, ValueError):
        return value == params[0]


def expected_real_editor_values(field, field_def=None):
    """Return the LDtk-editor-shaped ``realEditorValues`` for a field instance.

    The parser-facing value remains ``__value``. ``realEditorValues`` is editor
    metadata: LDtk commonly stores ``[]`` for null values and default-equal
    values, and stores a wrapper only when the user has an explicit non-default
    value. Mirroring that rule keeps tool output compatible with an actual
    editor save.
    """
    value = field.get("__value")
    human_type = field.get("__type") or (field_def or {}).get("__type")
    if value is None:
        return []
    if _value_matches_default_override(value, human_type, field_def):
        return []
    return editor_value_for(value, human_type)


def real_editor_values_are_acceptable(field, field_def=None):
    """Return true if the current editor metadata matches known LDtk output.

    LDtk 1.5.3 is not perfectly uniform here. After adding new fields in the
    editor, default-equal instance values often keep ``realEditorValues: []``;
    older generated/defaulted fields may retain the explicit ValueWrapper. Both
    shapes survive an editor save. Treat both as canonical so our tools do not
    create churn against the editor.
    """
    actual = field.get("realEditorValues")
    value = field.get("__value")
    human_type = field.get("__type") or (field_def or {}).get("__type")
    if value is None:
        return actual == []
    explicit = editor_value_for(value, human_type)
    if _value_matches_default_override(value, human_type, field_def):
        return actual in ([], explicit)
    return actual == explicit


def normalize_editor_values(project):
    changed = 0
    defs = project.get("defs") or {}
    entity_defs = {
        entity.get("identifier"): entity for entity in defs.get("entities") or []
    }
    entity_field_defs = {
        identifier: {
            field.get("identifier"): field for field in (entity.get("fieldDefs") or [])
        }
        for identifier, entity in entity_defs.items()
    }
    level_field_defs = {
        field.get("identifier"): field for field in defs.get("levelFields") or []
    }

    def normalize_fields(fields, field_defs):
        nonlocal changed
        for field in fields or []:
            field_def = (
                field_defs.get(field.get("__identifier")) if field_defs else None
            )
            if real_editor_values_are_acceptable(field, field_def):
                continue
            expected = expected_real_editor_values(field, field_def)
            field["realEditorValues"] = expected
            changed += 1

    for level in project.get("levels") or []:
        normalize_fields(level.get("fieldInstances") or [], level_field_defs)
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                normalize_fields(
                    entity.get("fieldInstances") or [],
                    entity_field_defs.get(entity.get("__identifier"), {}),
                )
    return changed


def _set_if_missing(mapping, key, value):
    if key not in mapping:
        if isinstance(value, list):
            value = list(value)
        mapping[key] = value
        return True
    return False


VALUE_WRAPPER_ID_BY_HUMAN_TYPE = {
    "Int": "V_Int",
    "Float": "V_Float",
    "Bool": "V_Bool",
    "String": "V_String",
    "Text": "V_String",
    "Color": "V_String",
    "Path": "V_String",
    "EntityRef": "V_String",
    "Tile": "V_String",
}


def _coerce_wrapper_param(human_type, value):
    if human_type == "Int":
        return int(value)
    if human_type == "Float":
        return float(value)
    if human_type == "Bool":
        return bool(value)
    return str(value)


def _normalize_default_override(field_def, human_type):
    """Wrap raw `defaultOverride` values in LDtk's Haxe-enum ValueWrapper form.

    LDtk encodes ValueWrapper as `{"id": "V_String", "params": [...]}` (or
    V_Int/V_Float/V_Bool). Generated/agent-patched files often write the raw
    value, which makes the editor crash with `No such constructor`.
    """
    if "defaultOverride" not in field_def:
        return None
    value = field_def["defaultOverride"]
    if value is None:
        return None
    if isinstance(value, dict) and "id" in value and "params" in value:
        return None
    wrapper_id = VALUE_WRAPPER_ID_BY_HUMAN_TYPE.get(human_type)
    if wrapper_id is None:
        return None
    if isinstance(value, list):
        params = [_coerce_wrapper_param(human_type, v) for v in value]
    else:
        params = [_coerce_wrapper_param(human_type, value)]
    field_def["defaultOverride"] = {"id": wrapper_id, "params": params}
    return wrapper_id


def normalize_field_def(field_def):
    changes = []
    identifier = field_def.get("identifier", "<unnamed>")
    for key, value in FIELD_DEF_EDITOR_DEFAULTS.items():
        if _set_if_missing(field_def, key, value):
            changes.append(f"fieldDef {identifier}: added {key}")
    human_type = field_def.get("__type")
    if human_type is None and isinstance(field_def.get("type"), str):
        inverse = {value: key for key, value in FIELD_DEF_TYPE_BY_HUMAN_TYPE.items()}
        human_type = inverse.get(field_def.get("type"))
        if human_type:
            field_def["__type"] = human_type
            changes.append(f"fieldDef {identifier}: restored __type={human_type}")
    expected_type = FIELD_DEF_TYPE_BY_HUMAN_TYPE.get(human_type)
    if expected_type and field_def.get("type") != expected_type:
        field_def["type"] = expected_type
        changes.append(f"fieldDef {identifier}: set type={expected_type}")
    wrapped = _normalize_default_override(field_def, human_type)
    if wrapped is not None:
        changes.append(f"fieldDef {identifier}: wrapped defaultOverride as {wrapped}")
    # A Bool is never null (`validate_bool_is_not_null`): its default is false.
    if human_type == "Bool" and field_def.get("canBeNull"):
        field_def["canBeNull"] = False
        if field_def.get("defaultOverride") is None:
            field_def["defaultOverride"] = {"id": "V_Bool", "params": [False]}
        changes.append(f"fieldDef {identifier}: a Bool is not nullable; its default is false")
    return changes


def fill_null_bools(project):
    """Write false into every null Bool field instance; the game's parser
    already reads null as false, so nothing the game does changes."""
    count = 0

    def fill(fields):
        nonlocal count
        for field in fields or []:
            if field.get("__type") == "Bool" and field.get("__value") is None:
                field["__value"] = False
                field["realEditorValues"] = [{"id": "V_Bool", "params": [False]}]
                count += 1

    for level in project.get("levels") or []:
        fill(level.get("fieldInstances"))
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                fill(entity.get("fieldInstances"))
    return count


def normalize_definitions_for_editor(project):
    changes = []
    defs = project.setdefault("defs", {})
    for field_def in defs.get("levelFields") or []:
        changes.extend(normalize_field_def(field_def))
    for entity_def in defs.get("entities") or []:
        identifier = entity_def.get("identifier", "<unnamed>")
        for key, value in ENTITY_DEF_EDITOR_DEFAULTS.items():
            if _set_if_missing(entity_def, key, value):
                changes.append(f"entityDef {identifier}: added {key}")
        for field_def in entity_def.get("fieldDefs") or []:
            changes.extend(normalize_field_def(field_def))
    return changes


def sync_instance_definition_uids(project):
    changes = []
    defs = project.get("defs") or {}
    entity_defs = {
        entity.get("identifier"): entity for entity in defs.get("entities") or []
    }
    entity_field_defs = {
        identifier: {
            field.get("identifier"): field for field in (entity.get("fieldDefs") or [])
        }
        for identifier, entity in entity_defs.items()
    }
    level_field_defs = {
        field.get("identifier"): field for field in defs.get("levelFields") or []
    }

    def sync_field_instances(fields, field_defs, owner):
        for field in fields or []:
            field_ident = field.get("__identifier")
            field_def = field_defs.get(field_ident)
            if not field_def:
                continue
            expected_uid = field_def.get("uid")
            if expected_uid is not None and field.get("defUid") != expected_uid:
                field["defUid"] = expected_uid
                changes.append(f"{owner}.{field_ident}: set defUid={expected_uid}")
            expected_type = field_def.get("__type")
            if expected_type and field.get("__type") != expected_type:
                field["__type"] = expected_type
                changes.append(f"{owner}.{field_ident}: set __type={expected_type}")

    for level in project.get("levels") or []:
        level_name = level.get("identifier", "<unnamed-level>")
        sync_field_instances(
            level.get("fieldInstances") or [], level_field_defs, f"level {level_name}"
        )
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                ident = entity.get("__identifier")
                entity_def = entity_defs.get(ident)
                owner = f"entity {level_name}/{ident}/{entity.get('iid', '<no-iid>')}"
                if (
                    entity_def
                    and entity_def.get("uid") is not None
                    and entity.get("defUid") != entity_def.get("uid")
                ):
                    entity["defUid"] = entity_def.get("uid")
                    changes.append(f"{owner}: set defUid={entity_def.get('uid')}")
                sync_field_instances(
                    entity.get("fieldInstances") or [],
                    entity_field_defs.get(ident, {}),
                    owner,
                )
    return changes


def normalize_entity_world_coordinates(project):
    """Synchronize LDtk's cached entity world coordinates.

    ``px`` is level-local. LDtk also writes cached ``__worldX`` / ``__worldY``
    equal to ``level.worldX + px[0]`` and ``level.worldY + px[1]``. Generated
    tools used to leave those fields missing or rooted at the origin, which the
    editor fixes on save and which can make Bevy-side LDtk consumers see stale
    positions. The values are purely derived, so repair can update them safely.
    """
    changed = 0
    for level in project.get("levels") or []:
        world_x = int(level.get("worldX") or 0)
        world_y = int(level.get("worldY") or 0)
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                px = entity.get("px") or [0, 0]
                if not isinstance(px, list) or len(px) != 2:
                    continue
                expected_x = world_x + int(px[0])
                expected_y = world_y + int(px[1])
                if entity.get("__worldX") != expected_x:
                    entity["__worldX"] = expected_x
                    changed += 1
                if entity.get("__worldY") != expected_y:
                    entity["__worldY"] = expected_y
                    changed += 1
    return changed


def normalize_project_for_editor(project):
    """Normalize generated/agent-patched LDtk JSON for LDtk GUI round-trips.

    This intentionally avoids inventing gameplay values. It only repairs editor
    representation fields, internal type constructors, and definition UIDs that
    can be derived from existing definitions and parser-facing values.
    """
    changes = []
    changes.extend(normalize_definitions_for_editor(project))
    changes.extend(sync_instance_definition_uids(project))
    changes.extend(f"wrote the auto tiles of {name}" for name in bake_painted_layers(project))
    world_coord_count = normalize_entity_world_coordinates(project)
    if world_coord_count:
        changes.append(
            f"synchronized {world_coord_count} cached entity __worldX/__worldY values"
        )
    null_bool_count = fill_null_bools(project)
    if null_bool_count:
        changes.append(f"wrote false into {null_bool_count} null Bool field instances")
    editor_value_count = normalize_editor_values(project)
    if editor_value_count:
        changes.append(
            f"normalized {editor_value_count} field instance realEditorValues records"
        )
    return changes


GAME_ENTITY_MANIFEST_SUFFIX = ".entities.json"


def game_entity_manifest_for(path: Path) -> Path:
    """The sidecar manifest a world file is validated against, by convention.

    `foo.ldtk` declares its game-owned nouns in `foo.entities.json` beside it.
    """
    return path.with_suffix("").with_name(path.stem + GAME_ENTITY_MANIFEST_SUFFIX)


# : Where games mount their world files. Small and known, so the search below is
# : bounded rather than a walk of the tree.
GAME_WORLD_GLOBS = ("game/*/assets/worlds", "game/*/authoring/worlds")


def game_entity_manifest_candidates(path: Path) -> list[Path]:
    """Every place `path`'s sidecar manifest could legitimately live.

    ⛔⛔ **THE WORLD FILES ARE SYMLINKS, AND THE SIDECAR SITS BESIDE THE LINK.**
    `game/<demo>/authoring/worlds/mary_o.ldtk` is a symlink into
    `game/ambition_map_assets/`, and `mary_o.entities.json` sits beside the
    LINK — because the manifest belongs to the GAME that mounts the world, not
    to the shared asset repository that stores it.

    ⇒ so validating the real path found no manifest and reported **26 perfectly
    good entities as unknown**, while validating the symlink passed. Same file,
    same content, opposite verdict, and nothing said why. Searching both is what
    makes the answer depend on the world rather than on which spelling of its
    path you happened to type.
    """

    candidates: list[Path] = []
    seen: set[Path] = set()

    def offer(candidate: Path) -> None:
        if candidate.exists():
            resolved = candidate.resolve()
            if resolved not in seen:
                seen.add(resolved)
                candidates.append(candidate)

    offer(game_entity_manifest_for(path))

    # Then beside any game-mounted symlink that resolves to this same file.
    try:
        target = path.resolve()
    except OSError:
        return candidates
    for root in _repo_roots(path):
        for pattern in GAME_WORLD_GLOBS:
            for worlds_dir in root.glob(pattern):
                link = worlds_dir / path.name
                try:
                    if link.is_symlink() and link.resolve() == target:
                        offer(game_entity_manifest_for(link))
                except OSError:
                    continue
    return candidates


def _repo_roots(path: Path) -> list[Path]:
    """Ancestors of `path` that look like the repository root."""

    roots = []
    for parent in path.resolve().parents:
        if (parent / "game").is_dir() and (parent / "crates").is_dir():
            roots.append(parent)
    return roots


def read_game_entity_manifest(manifest_path: Path) -> tuple[set[str], list[str]]:
    """Identifiers a game declares its own converters handle, and any errors.

    The file is the same shape `def register-entity --spec` consumes, so ONE
    file is both what the editor definitions are generated from and what
    validation trusts.
    """
    try:
        spec = json.loads(manifest_path.read_text())
    except Exception as ex:  # noqa: BLE001 - the operator needs the parser's own words
        return set(), [f"failed to parse game entity manifest {manifest_path}: {ex}"]
    entities = spec.get("entities")
    if not isinstance(entities, list):
        return set(), [
            f"game entity manifest {manifest_path} has no 'entities' list"
        ]
    identifiers = set()
    errors = []
    for entry in entities:
        identifier = (entry or {}).get("identifier")
        if not identifier:
            errors.append(
                f"game entity manifest {manifest_path} has an entry with no 'identifier'"
            )
            continue
        if identifier in KNOWN_ENTITIES:
            errors.append(
                f"game entity manifest {manifest_path} redeclares {identifier!r}, "
                "which is an ENGINE entity — a game may extend the vocabulary, "
                "never shadow it"
            )
            continue
        identifiers.add(identifier)
    return identifiers, errors


def validate(
    path: Path,
    schema_path: Path | None = None,
    require_schema: bool = False,
    secondary_worlds: list[Path] | None = None,
    include_authoring_hygiene: bool = True,
    game_entity_manifests: list[Path] | None = None,
    include_entity_contract: bool = True,
):
    try:
        project = json.loads(path.read_text())
    except Exception as ex:  # noqa: BLE001 - command line validator should print parser details
        return [f"failed to parse JSON: {ex}"], []
    return validate_project(
        project,
        path,
        schema_path,
        require_schema,
        secondary_worlds=secondary_worlds,
        include_authoring_hygiene=include_authoring_hygiene,
        game_entity_manifests=game_entity_manifests,
        include_entity_contract=include_entity_contract,
    )


_WORLDS: dict[tuple, dict] = {}


def _read_world(path: Path) -> dict:
    """A sibling world, parsed once per version of the file. Read only: an
    edit validates its candidate against the same siblings twice."""
    stat = path.stat()
    key = (str(path.resolve()), stat.st_mtime_ns, stat.st_size)
    if key not in _WORLDS:
        _WORLDS[key] = json.loads(path.read_text())
    return _WORLDS[key]


def validate_project(
    project: dict,
    path: Path,
    schema_path: Path | None = None,
    require_schema: bool = False,
    *,
    secondary_worlds: list[Path] | None = None,
    include_authoring_hygiene: bool = True,
    game_entity_manifests: list[Path] | None = None,
    include_entity_contract: bool = True,
    schema_levels: set[str] | None = None,
):
    """Validate a candidate with paths relative to its source project.

    `schema_levels`: check only these levels (and the project root and defs)
    against the official LDtk schema. The schema walk visits every IntGrid cell
    and is most of the cost, so an edit names the levels it changed.
    """
    errors = []
    warnings = []

    # THE GAME'S VOCABULARY IS DECLARED, NEVER INFERRED. A game registers
    # nouns of its own through `install_ldtk_entity_converters`, and validation
    # has to know about them or every Mary-O level is "unsupported". The first
    # attempt read them out of the project's own `defs.entities` — which is
    # WRONG, and reproducibly so: a `BogusEntity` definition plus an instance of
    # it passed validation with no converter anywhere in the engine or the game.
    # An editor definition is not evidence that anything can convert it, and
    # `defs` is written by the same generator that writes the instances, so the
    # check was comparing a file against itself.
    #
    # The manifest is the game's own declaration, and the game's Rust side pins
    # it against the converters it actually installs — so neither half is
    # derived from the other and a lie in either one is a failure.
    supported_entities = set(KNOWN_ENTITIES)
    manifests = list(game_entity_manifests or [])
    if not manifests:
        manifests.extend(game_entity_manifest_candidates(path))
    for manifest_path in manifests:
        if not manifest_path.exists():
            errors.append(f"game entity manifest {manifest_path} does not exist")
            continue
        declared, manifest_errors = read_game_entity_manifest(manifest_path)
        supported_entities |= declared
        errors.extend(manifest_errors)

    # Build a `(activeArea, zone_id)` index over secondary world files so
    # cross-file `LoadingZone.target_room` references don't false-positive.
    # See `crates/ambition_platformer2d_actor/src/ldtk_world/loading.rs::merge_secondary_worlds`
    # for the runtime side — it merges these files into the live
    # `LdtkProject` at load time, so target_room lookups succeed there.
    # The strict arrival-rect / solid-overlap checks are skipped for
    # secondary targets (would require importing the full per-level
    # bounds + solid set from the secondary file); secondary-bound
    # zones get a single existence check instead.
    # `None` means DISCOVER; an explicit `[]` means "validate this file
    # truly alone". Every entry point — `validate`, `repair`, and the write-side
    # `repair_and_validate` that every `entity`/`level` edit runs — reaches this
    # one line, which is why the default lives here and not in one CLI's
    # argument parsing. It was in the parser first, and `repair` walked straight
    # past it and failed the write.
    if secondary_worlds is None:
        secondary_worlds = sibling_worlds(path)
    secondary_index: dict[str, set[str]] = defaultdict(set)
    # The `(activeArea, zone_id)` pairs that a zone of a secondary world
    # arrives at. A landing pad of THIS file that only a door of another file
    # arrives through (the wake room of the intro: its door is in the hub of
    # the sandbox) is not dead geometry.
    secondary_arrivals: set[tuple[str, str]] = set()
    for secondary_path in secondary_worlds:
        if not secondary_path.exists():
            warnings.append(
                f"secondary world {secondary_path} does not exist; skipping"
            )
            continue
        try:
            secondary_project = _read_world(secondary_path)
        except Exception as ex:  # noqa: BLE001
            warnings.append(f"failed to parse secondary world {secondary_path}: {ex}")
            continue
        for sec_level in secondary_project.get("levels") or []:
            sec_area = field_value(sec_level.get("fieldInstances") or [], "activeArea")
            sec_area = str(sec_area).strip() if sec_area is not None else ""
            if not sec_area:
                sec_area = sec_level.get("identifier", "")
            sec_amb_layer = None
            for sec_layer in sec_level.get("layerInstances") or []:
                if sec_layer.get("__identifier") == AMBITION_LAYER:
                    sec_amb_layer = sec_layer
                    break
            if sec_amb_layer is None:
                continue
            for sec_entity in sec_amb_layer.get("entityInstances") or []:
                if sec_entity.get("__identifier") != "LoadingZone":
                    continue
                sec_fields = sec_entity.get("fieldInstances") or []
                sec_target = (field_value(sec_fields, "target_room"), field_value(sec_fields, "target_zone"))
                if all(value is not None and str(value).strip() for value in sec_target):
                    secondary_arrivals.add((str(sec_target[0]), str(sec_target[1])))
                sec_zone_id = field_value(sec_fields, "id")
                if sec_zone_id is None:
                    continue
                secondary_index[sec_area].add(str(sec_zone_id))

    # Each ring of the game's gate network is a zone a live link arrives
    # through, so it names no target of its own (`data/gate_network.ron`).
    secondary_arrivals |= gate_network_ring_zones(path)

    schema_project = project
    if schema_levels is not None:
        schema_project = {**project, "levels": [lv for lv in project.get("levels") or [] if lv.get("identifier") in schema_levels]}
    schema_errors, schema_warnings = validate_official_schema(
        schema_project, schema_path, require_schema
    )
    errors.extend(schema_errors)
    warnings.extend(schema_warnings)

    levels = project.get("levels") or []
    if not levels:
        errors.append("project has no levels")
    if project.get("jsonVersion") != "1.5.3":
        warnings.append(
            f"expected LDtk jsonVersion 1.5.3, got {project.get('jsonVersion')!r}"
        )
    if not project.get("iid"):
        errors.append(
            "project is missing root iid; bevy_ecs_ldtk treats LDtk as a first-class asset and expects stable project identity"
        )
    if project.get("worldLayout") not in {
        "Free",
        "GridVania",
        "LinearHorizontal",
        "LinearVertical",
    }:
        errors.append(
            f"project has unsupported or missing worldLayout {project.get('worldLayout')!r}"
        )
    first_class_root_fields = {
        "appBuildId",
        "backupLimit",
        "backupOnSave",
        "customCommands",
        "dummyWorldIid",
        "exportLevelBg",
        "flags",
        "identifierStyle",
        "imageExportMode",
        "levelNamePattern",
        "nextUid",
        "worlds",
    }
    missing_root_fields = sorted(
        field for field in first_class_root_fields if field not in project
    )
    if missing_root_fields:
        errors.append(
            "first-class LDtk project is missing editor/schema fields: "
            + ", ".join(missing_root_fields)
        )
    defs = project.get("defs") or {}
    layer_defs = defs.get("layers") or []
    if not any(
        layer.get("identifier") == AMBITION_LAYER and layer.get("__type") == "Entities"
        for layer in layer_defs
    ):
        errors.append(
            f"defs.layers must contain an Entities layer definition named {AMBITION_LAYER!r}"
        )
    for layer in layer_defs:
        if layer.get("identifier") == AMBITION_LAYER:
            for required in [
                "parallaxFactorX",
                "parallaxFactorY",
                "parallaxScaling",
                "canSelectWhenInactive",
                "guideGridHei",
                "guideGridWid",
                "uiFilterTags",
                "useAsyncRender",
            ]:
                if required not in layer:
                    errors.append(
                        f"Ambition layer definition is missing first-class LDtk field {required!r}"
                    )
    entity_defs_by_identifier = {
        entity.get("identifier"): entity for entity in defs.get("entities") or []
    }
    entity_defs = set(entity_defs_by_identifier.keys())
    entity_def_uid_by_identifier = {
        identifier: entity.get("uid")
        for identifier, entity in entity_defs_by_identifier.items()
    }
    entity_field_def_uid_by_identifier = {
        identifier: {
            field_def.get("identifier"): field_def.get("uid")
            for field_def in (entity.get("fieldDefs") or [])
        }
        for identifier, entity in entity_defs_by_identifier.items()
    }
    level_field_def_uid_by_identifier = {
        field_def.get("identifier"): field_def.get("uid")
        for field_def in defs.get("levelFields") or []
    }
    # Missing supported palette definitions are an authoring warning; missing
    # definitions for entities already placed in this world remain an error.
    missing_known_defs = sorted(KNOWN_ENTITIES - entity_defs)
    if missing_known_defs:
        warnings.append(
            "defs.entities is missing editor definitions for supported Ambition entities: "
            + ", ".join(missing_known_defs)
            + " — run `ambition-ldtk def register-entity` to add them so authors can place them"
        )
    missing_defs = sorted(
        KNOWN_ENTITIES.intersection(
            {
                entity
                for level in levels
                for layer in (level.get("layerInstances") or [])
                for entity in [
                    inst.get("__identifier")
                    for inst in (layer.get("entityInstances") or [])
                ]
                if entity
            }
        )
        - entity_defs
    )
    if missing_defs:
        errors.append(
            "defs.entities is missing definitions for used Ambition entities: "
            + ", ".join(missing_defs)
        )

    def validate_field_def_shape(owner, field_def):
        field_name = f"{owner}.{field_def.get('identifier')}"
        for required in FIRST_CLASS_FIELD_DEF_FIELDS:
            if required not in field_def:
                errors.append(
                    f"field definition {field_name} is missing first-class LDtk field {required!r}"
                )
        allowed_refs = field_def.get("allowedRefs")
        if allowed_refs not in {"Any", "OnlySame", "OnlyTags", "OnlySpecificEntity"}:
            errors.append(
                f"field definition {field_name} has invalid allowedRefs {allowed_refs!r}"
            )
        human_type = field_def.get("__type")
        internal_type = field_def.get("type")
        expected_internal_type = FIELD_DEF_TYPE_BY_HUMAN_TYPE.get(human_type)
        if (
            expected_internal_type is not None
            and internal_type != expected_internal_type
        ):
            errors.append(
                f"field definition {field_name} has type {internal_type!r}; expected {expected_internal_type!r} "
                f"for __type {human_type!r}. LDtk's editor reads `type` as an internal FieldType constructor "
                "such as F_String, not the human-readable type string."
            )
        if human_type is None or internal_type is None:
            errors.append(
                f"field definition {field_name} must include both __type and type for LDtk editor round-tripping"
            )

    for entity_def in defs.get("entities") or []:
        for required in [
            "allowOutOfBounds",
            "exportToToc",
            "nineSliceBorders",
            "tileOpacity",
        ]:
            if required not in entity_def:
                errors.append(
                    f"entity definition {entity_def.get('identifier')!r} is missing first-class LDtk field {required!r}"
                )
        for field_def in entity_def.get("fieldDefs") or []:
            validate_field_def_shape(entity_def.get("identifier"), field_def)

    for field_def in defs.get("levelFields") or []:
        validate_field_def_shape("level", field_def)

    seen_levels = set()
    starts_by_area = Counter()
    levels_by_area = defaultdict(list)
    zones_by_area = defaultdict(set)
    requested_links = []
    # Zones that name NO target: the landing pad half of a one-way trip. See
    # the LoadingZone branch below for why these are legal.
    arrival_only_zones = []
    area_bounds = {}
    area_zones = defaultdict(dict)
    area_solids = defaultdict(list)
    area_walls = defaultdict(list)

    for level in levels:
        identifier = level.get("identifier", "<unnamed>")
        if identifier in seen_levels:
            errors.append(f"duplicate level identifier {identifier!r}")
        seen_levels.add(identifier)
        width = int(level.get("pxWid", 0) or 0)
        height = int(level.get("pxHei", 0) or 0)
        if width <= 0 or height <= 0:
            errors.append(
                f"level {identifier!r} has non-positive dimensions {width}x{height}"
            )
        world_x = int(level.get("worldX", 0) or 0)
        world_y = int(level.get("worldY", 0) or 0)
        if world_x % GRID or world_y % GRID:
            warnings.append(
                f"level {identifier!r} origin ({world_x}, {world_y}) is not {GRID}px aligned"
            )
        area = str(active_area(level))
        raw_active_area = field_value(
            level.get("fieldInstances") or [], "activeArea", None
        )
        if raw_active_area is None or (
            isinstance(raw_active_area, str) and not raw_active_area.strip()
        ):
            errors.append(
                f"level {identifier!r} has blank activeArea; LDtk editor round-trips must preserve this level field"
            )
        for field in level.get("fieldInstances") or []:
            field_ident = field.get("__identifier")
            expected_def_uid = level_field_def_uid_by_identifier.get(field_ident)
            if expected_def_uid is None:
                errors.append(
                    f"level {identifier!r} has undefined level field {field_ident!r}"
                )
            elif field.get("defUid") != expected_def_uid:
                errors.append(
                    f"level {identifier!r} field {field_ident!r} has defUid {field.get('defUid')!r}; "
                    f"expected level field definition uid {expected_def_uid!r}"
                )
            validate_field_instance_editor_value(errors, f"level {identifier!r}", field)
            validate_bool_is_not_null(errors, f"level {identifier!r}", field)
        levels_by_area[area].append(identifier)
        if area not in area_bounds:
            area_bounds[area] = [world_x, world_y, world_x + width, world_y + height]
        else:
            area_bounds[area][0] = min(area_bounds[area][0], world_x)
            area_bounds[area][1] = min(area_bounds[area][1], world_y)
            area_bounds[area][2] = max(area_bounds[area][2], world_x + width)
            area_bounds[area][3] = max(area_bounds[area][3], world_y + height)

        layer = ambition_layer(level)
        if layer is None:
            errors.append(
                f"level {identifier!r} is missing {AMBITION_LAYER!r} entity layer"
            )
            continue
        if layer.get("__type") != "Entities":
            errors.append(
                f"level {identifier!r} Ambition layer must have __type='Entities' for direct bevy_ecs_ldtk spawning"
            )

        solids = [
            entity
            for entity in layer.get("entityInstances") or []
            if entity.get("__identifier") == "Solid"
        ]
        for solid in solids:
            sx, sy, sw, sh = rect(solid)
            area_solids[area].append(
                (world_x + sx, world_y + sy, sw, sh, identifier, entity_name(solid))
            )

        painted = painted_walls(level)
        area_walls[area].append((world_x, world_y, identifier, painted))

        for entity in layer.get("entityInstances") or []:
            ident = entity.get("__identifier")
            # `KNOWN_ENTITIES` is the ENGINE's vocabulary and `supported_entities`
            # adds whatever the game DECLARED in its manifest — see the note
            # where it is built for why "the project defines it" was not good
            # enough to stand in for "something can convert it".
            if ident not in supported_entities:
                errors.append(
                    f"level {identifier!r} has unsupported entity {ident!r} ({entity.get('iid')}) — "
                    "the engine does not know it and no game entity manifest declares it"
                )
            # NOTE: `width`/`height` further down still refer to the LEVEL
            # dimensions captured above (the per-level loop). Per-entity
            # dimensions use distinct `entity_w`/`entity_h` names to
            # avoid shadowing — an earlier shadow on `width`/`height`
            # caused `touches_level_edge` below to compare entity-rect
            # against entity-dims, which is vacuously true for any
            # entity at px=[0,0] and incorrect for the EdgeExit
            # mid-room check (every EdgeExit zone was "passing"
            # regardless of position).
            entity_w = int(entity.get("width", 0) or 0)
            entity_h = int(entity.get("height", 0) or 0)
            px = entity.get("px") or [0, 0]
            if entity_w <= 0 or entity_h <= 0:
                errors.append(
                    f"level {identifier!r} entity {entity_name(entity)} has non-positive dimensions"
                )
            # A presentation-only entity owns no place in the room: a scenery
            # card's mountain range is wider than the room
            # (`PRESENTATION_ENTITIES` in the Rust converter).
            if entity.get("__identifier") not in PRESENTATION_ENTITIES and (
                len(px) != 2
                or px[0] < 0
                or px[1] < 0
                or px[0] + entity_w > level.get("pxWid", 0)
                or px[1] + entity_h > level.get("pxHei", 0)
            ):
                errors.append(
                    f"level {identifier!r} entity {entity_name(entity)} is outside level bounds"
                )
            elif "__worldX" in entity or "__worldY" in entity:
                expected_world_x = world_x + int(px[0])
                expected_world_y = world_y + int(px[1])
                if (
                    entity.get("__worldX") != expected_world_x
                    or entity.get("__worldY") != expected_world_y
                ):
                    errors.append(
                        f"level {identifier!r} entity {entity_name(entity)} has stale cached world coords "
                        f"({entity.get('__worldX')!r}, {entity.get('__worldY')!r}); expected "
                        f"({expected_world_x}, {expected_world_y}) from level origin ({world_x}, {world_y}) + px {px!r}. "
                        "Run `PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools repair <file> --in-place`."
                    )
            pivot = entity.get("__pivot", [0, 0])
            if len(pivot) == 2 and (
                abs(float(pivot[0])) > 1e-6 or abs(float(pivot[1])) > 1e-6
            ):
                errors.append(
                    f"level {identifier!r} entity {entity_name(entity)} must use top-left pivot [0, 0]"
                )
            expected_entity_def_uid = entity_def_uid_by_identifier.get(ident)
            if (
                expected_entity_def_uid is not None
                and entity.get("defUid") != expected_entity_def_uid
            ):
                errors.append(
                    f"level {identifier!r} entity {entity_name(entity)} has defUid {entity.get('defUid')!r}; "
                    f"expected entity definition uid {expected_entity_def_uid!r}"
                )
            fields = entity.get("fieldInstances") or []
            field_def_uid_by_identifier = entity_field_def_uid_by_identifier.get(
                ident, {}
            )
            for field in fields:
                field_ident = field.get("__identifier")
                expected_field_def_uid = field_def_uid_by_identifier.get(field_ident)
                if expected_field_def_uid is None:
                    errors.append(
                        f"level {identifier!r} entity {entity_name(entity)} has undefined field {field_ident!r}"
                    )
                elif field.get("defUid") != expected_field_def_uid:
                    errors.append(
                        f"level {identifier!r} entity {entity_name(entity)} field {field_ident!r} has defUid {field.get('defUid')!r}; "
                        f"expected field definition uid {expected_field_def_uid!r}"
                    )
                validate_field_instance_editor_value(
                    errors, f"level {identifier!r} entity {entity_name(entity)}", field
                )
                validate_bool_is_not_null(
                    errors, f"level {identifier!r} entity {entity_name(entity)}", field
                )
            # It had drifted in both directions: it demanded a `DebugLabel.text` the converter is
            # happy without, and knew nothing of the twelve refusals the converter really has, which
            # is how six `EnemySpawn`s with no `character_id` walked past three green checks. They
            # are one table now (`validate_rules.entity_contract`), and the Rust `contract::prover`
            # runs every claim in it against the real converters.
            if ident == "PlayerStart":
                starts_by_area[area] += 1
            elif ident == "LoadingZone":
                zone_id = field_value(fields, "id")
                target_room = field_value(fields, "target_room")
                target_zone = field_value(fields, "target_zone")
                activation = str(field_value(fields, "activation", "Door"))
                # The game refuses the world otherwise (`convert_loading_zone`).
                if str(field_value(fields, "door_skin") or "").strip() and (
                        activation != "Door" or field_value(fields, "presentation") != "SceneLabel"):
                    errors.append(f"LoadingZone {entity.get('iid')} in {identifier!r} has a door_skin, which needs a Door "
                                  "with the presentation SceneLabel")
                if zone_id is None:
                    errors.append(f"LoadingZone {entity.get('iid')} requires id")
                else:
                    zone_id = str(zone_id)
                    # The game refuses a world whose area has two zones of one
                    # id (2026-10-30: a new edge exit took the id of the
                    # canopy's door, and only the game's preparation said so).
                    if zone_id in zones_by_area[area]:
                        errors.append(f"active area {area!r} has duplicate LoadingZone id {zone_id!r}")
                    zones_by_area[area].add(zone_id)
                    ex, ey, ew, eh = rect(entity)
                    area_zones[area][zone_id] = {
                        "source_level": identifier,
                        "entity": entity_name(entity),
                        "activation": activation,
                        "rect_world": (world_x + ex, world_y + ey, ew, eh),
                    }
                if activation == "EdgeExit":
                    if not touches_level_edge(entity, width, height):
                        errors.append(
                            f"EdgeExit LoadingZone {entity.get('iid')} in {identifier!r} must touch a level edge"
                        )
                    zone_rect = rect(entity)
                    for solid in solids:
                        if strict_rects_intersect(zone_rect, rect(solid)):
                            errors.append(
                                f"EdgeExit LoadingZone {entity.get('iid')} in {identifier!r} overlaps solid {entity_name(solid)}; "
                                "split the wall or move the zone so the exit is physically reachable"
                            )
                    if painted.covers(zone_rect):
                        warnings.append(
                            f"EdgeExit LoadingZone {entity.get('iid')} in {identifier!r} is all inside painted wall; "
                            "open the wall or move the zone so the exit is physically reachable"
                        )
                # That is exactly what kept Mary-O's two 1-1 zones out of `mary_o.ldtk`.
                #
                # and a landing pad that names a target is not merely
                # redundant, it is a bounce. The body arrives standing INSIDE
                # the target zone (`door_arrival` = zone centre, 26px off its
                # floor), so the moment the 0.16s transition cooldown lapses the
                # zone it landed on fires and sends it back. Measured, not
                # reasoned: `transition_for_player` on a freshly-landed body
                # returns `None` for a targetless pad and a transition for a
                # targeted one.
                has_room = target_room is not None and str(target_room).strip()
                has_zone = target_zone is not None and str(target_zone).strip()
                if not has_room and not has_zone:
                    arrival_only_zones.append((identifier, area, str(zone_id)))
                elif not (has_room and has_zone):
                    errors.append(
                        f"LoadingZone {entity.get('iid')} names half a target "
                        f"(target_room={target_room!r}, target_zone={target_zone!r}); "
                        "an exit needs both, a landing pad needs neither"
                    )
                else:
                    requested_links.append(
                        (
                            identifier,
                            area,
                            str(zone_id),
                            str(target_room),
                            str(target_zone),
                        )
                    )

    domains = room_source_domains(path)
    for source_level, area, zone_id, target_room, target_zone in requested_links:
        # A room the game resolves from its address at play time
        # (`RoomSource`) is in no world file. The game's content validation
        # resolves each such link and checks its zone.
        if any(target_room.startswith(domain) for domain in domains):
            continue
        if target_room not in levels_by_area:
            if target_room in secondary_index:
                if target_zone not in secondary_index[target_room]:
                    errors.append(
                        f"LoadingZone {zone_id!r} in {source_level!r} targets missing zone "
                        f"{target_zone!r} in secondary-world area {target_room!r}"
                    )
                # Strict arrival-rect / solid-overlap checks skipped for
                # secondary targets; the runtime merge handles them.
                continue
            errors.append(
                f"LoadingZone {zone_id!r} in {source_level!r} targets unknown room/activeArea {target_room!r}"
            )
            continue
        if target_zone not in zones_by_area[target_room]:
            errors.append(
                f"LoadingZone {zone_id!r} in {source_level!r} targets missing zone {target_zone!r} in {target_room!r}"
            )
            continue

        target = area_zones[target_room][target_zone]
        # A side exit and its pair are one seam of the flat map: the two
        # zones meet in world space. The crossing arrives at the pair
        # wherever it is, so one side moved alone still crosses, but a body
        # that walks off a floor arrives in the air (or under a floor).
        source = area_zones.get(area, {}).get(zone_id)
        if source and source["activation"] == "EdgeExit" and target["activation"] == "EdgeExit":
            sx, sy, sw, sh = source["rect_world"]
            tx, ty, tw, th = target["rect_world"]
            if sh > sw:
                overlap = min(sy + sh, ty + th) - max(sy, ty)
                span = min(sh, th)
            else:
                overlap = min(sx + sw, tx + tw) - max(sx, tx)
                span = min(sw, tw)
            # A tall opening can overlap almost completely even when
            # a full body drops between the two paths.
            path_gap = abs((sy + sh) - (ty + th)) if sh > sw and th > tw else 0
            if overlap < span / 2 or path_gap >= 46:
                warnings.append(
                    f"EdgeExit {zone_id!r} in {source_level!r} and its pair {target_zone!r} in {target_room!r} "
                    f"do not meet: they share {max(overlap, 0):.0f} of {span:.0f} along their seam, path gap {path_gap:.0f} "
                    f"(world {source['rect_world']} vs {target['rect_world']}); move both sides together"
                )
        bx0, by0, bx1, by1 = area_bounds[target_room]
        width = bx1 - bx0
        height = by1 - by0
        zx, zy, zw, zh = target["rect_world"]
        local_zone = (zx - bx0, zy - by0, zw, zh)
        cx, cy = center(local_zone)
        if target["activation"] == "EdgeExit":
            # Classify by shape: wider-than-tall = top/bottom seam
            # (inset Y), taller-than-wide = left/right seam (inset X).
            # Must mirror `edge_arrival` in
            # crates/ambition_platformer2d_world/src/rooms/spawn.rs so
            # the validator's arrival math matches what the runtime
            # actually computes.
            zw, zh = local_zone[2], local_zone[3]
            if zw >= zh:
                # Top/bottom seam.
                if local_zone[1] <= 37.0:
                    arrival = (cx, 92.0)
                elif local_zone[1] + local_zone[3] >= height - 37.0:
                    arrival = (cx, height - 92.0)
                else:
                    arrival = (cx, cy)
            else:
                # Place the feet three units above the path at the sill.
                cy = local_zone[1] + zh - 26.0
                if local_zone[0] <= 37.0:
                    arrival = (92.0, cy)
                elif local_zone[0] + local_zone[2] >= width - 37.0:
                    arrival = (width - 92.0, cy)
                else:
                    arrival = (cx, cy)
        else:
            arrival = (cx, local_zone[1] + local_zone[3] - 26.0)
        spawn = player_spawn_rect(arrival)
        sx, sy, sw, sh = spawn
        if sx < 0 or sy < 0 or sx + sw > width or sy + sh > height:
            errors.append(
                f"LoadingZone {zone_id!r} in {source_level!r} arrives outside target area {target_room!r} "
                f"via zone {target_zone!r}: arrival=({arrival[0]:.1f}, {arrival[1]:.1f}), area=({width:.1f}, {height:.1f})"
            )
        for solid_x, solid_y, solid_w, solid_h, solid_level, solid_name in area_solids[
            target_room
        ]:
            local_solid = (solid_x - bx0, solid_y - by0, solid_w, solid_h)
            if strict_rects_intersect(spawn, local_solid):
                errors.append(
                    f"LoadingZone {zone_id!r} in {source_level!r} arrives inside solid {solid_name} from {solid_level!r} "
                    f"in target area {target_room!r}; move the target zone or split collision around it"
                )
                break
        # The game moves an arrival that is blocked to a free place near it,
        # so this one is a warning: the body comes out where the map does not
        # show it.
        for wall_x, wall_y, wall_level, walls in area_walls[target_room]:
            depth = walls.depth((sx + bx0 - wall_x, sy + by0 - wall_y, sw, sh))
            if depth > 0:
                warnings.append(
                    f"LoadingZone {zone_id!r} in {source_level!r} arrives {depth:.0f} px inside painted wall of "
                    f"{wall_level!r} via zone {target_zone!r}; move the target zone or open the wall"
                )
                break

    # A targetless zone is valid only when another zone arrives through it;
    # otherwise it is dead geometry or an incompletely authored exit.
    arrived_through = {(room, zone) for _, _, _, room, zone in requested_links} | secondary_arrivals
    # A template's zones lead where the game's room source says
    # (`data/room_sources.ron`): no authored link names them.
    templates = set(room_source_templates(path))
    for source_level, area, zone_id in arrival_only_zones:
        if zone_id.startswith("way_out_"):
            # Leads nowhere on purpose: a scene's bodies leave there
            # (`WAY_OUT_ZONE_PREFIX`).
            continue
        if zone_id == source_level:
            # The arrival of this level, a part of a long room: a scene or a
            # test comes to the part by the level's name.
            continue
        if (area, zone_id) not in arrived_through and area not in templates:
            # A warning: a game can join the zone in code (`ModuleDraft::links`).
            warnings.append(
                f"LoadingZone {zone_id!r} in {source_level!r} names no target and "
                "nothing arrives through it; give it a target_room/target_zone, "
                "point a zone at it, join it in the game's `links(..)`, or begin "
                "its id with way_out_ if only a scene sends bodies out there"
            )

    for area, level_names in levels_by_area.items():
        count = starts_by_area[area]
        if count != 1:
            errors.append(
                f"active area {area!r} has {count} PlayerStart entities across {level_names}; expected exactly 1"
            )

    warnings.extend(missing_pictures(project, path))

    if include_authoring_hygiene:
        _check_intro_authoring_hygiene(project, warnings)

    # the runtime's own refusals, reachable without a compiler. `repair` and
    # `roundtrip` call this string-shaped entry point rather than
    # `validate_issues`, and it was the three of them agreeing that made
    # `mary_o_1_3` look finished — so the contract has to land HERE, not only in
    # the structured adapter. `validate_issues` passes `include_entity_contract=
    # False` and re-runs the rule itself, keeping the richer Issue codes.
    if include_entity_contract:
        # ⛔ BOTH DIRECTIONS. The first reads placements, which can only ever
        # disagree about a field the editor offered; the second asks whether the
        # editor offers what the engine reads at all.
        for issue in list(entity_contract_issues(project)) + list(
            contract_authorability_issues(project)
        ):
            where = f"{issue.location}: " if issue.location else ""
            text = f"{where}{issue.message}"
            if issue.fix_hint:
                text = f"{text} — {issue.fix_hint}"
            (errors if issue.severity == "error" else warnings).append(text)

    return errors, warnings



def missing_pictures(project: dict, path: Path) -> list[str]:
    """The painted layers whose tileset has no file: the game draws its default
    look there, and a package refuses the map."""
    tilesets = {tileset.get("uid"): tileset for tileset in project.get("defs", {}).get("tilesets") or []}
    drawn = {
        layer.get("uid") for layer in project.get("defs", {}).get("layers") or []
        if EDITOR_ONLY not in (layer.get("uiFilterTags") or [])
    }
    used: dict[int, str] = {}
    for level in project.get("levels") or []:
        for instance in level.get("layerInstances") or []:
            if instance.get("layerDefUid") in drawn and (instance.get("gridTiles") or instance.get("autoLayerTiles")):
                used.setdefault(instance.get("__tilesetDefUid"), instance.get("__identifier"))
    return [
        f"layer {layer!r} paints with {picture}, and {path.parent / picture} does not exist"
        for uid, layer in used.items()
        if (picture := (tilesets.get(uid) or {}).get("relPath")) and not (path.parent / picture).is_file()
    ]


def _check_intro_authoring_hygiene(project, warnings):
    """Compatibility shim for older imports.

    New code should use ``validate_rules.authoring_hygiene.authoring_hygiene_issues``
    so checks emit first-class Issue codes instead of string warnings.
    """
    warnings.extend(issue.message for issue in authoring_hygiene_issues(project))


def gate_network_ring_zones(path: Path) -> set[tuple[str, str]]:
    """The `(room, zone)` of each ring of the gate network beside `path`.

    The catalog is the content pack's `data/gate_network.ron`, next to the
    pack's `worlds/` directory. A world file of a game with no gate network
    has none. Read by pattern, not by the RON parser: each ring states its
    `zone` and then its `room`, and nothing else in the file is spelled so.
    """
    import re

    for catalog in gate_network_catalogs(path):
        if catalog.exists():
            text = catalog.read_text()
            return {
                (room, zone)
                for zone, room in re.findall(r'zone:\s*"([^"]+)",\s*name:\s*"[^"]*",\s*facility:\s*"[^"]*",\s*room:\s*"([^"]+)"', text)
            }
    return set()


def room_sources_field(path: Path, field: str) -> list[str]:
    """The strings of the list `field` of the content pack's
    `data/room_sources.ron` beside `path`; none for a game with no room
    sources."""
    import re

    for catalog in gate_network_catalogs(path, "room_sources.ron"):
        if catalog.exists():
            listed = re.search(rf"{field}\s*:\s*\[([^\]]*)\]", catalog.read_text())
            return re.findall(r'"([^"]+)"', listed.group(1)) if listed else []
    return []


def room_source_domains(path: Path) -> list[str]:
    """The address domains whose rooms the game resolves at play time."""
    return room_sources_field(path, "domains")


def room_source_templates(path: Path) -> list[str]:
    """The authored rooms the game's room sources copy to each address."""
    return room_sources_field(path, "templates")


def gate_network_catalogs(path: Path, name: str = "gate_network.ron") -> list[Path]:
    """Where a content pack data file `name` beside the world `path` is."""
    from ambition_ldtk_tools.ldtk.paths import default_content_assets_dir, default_worlds_dir

    candidates = [path.parent.parent / "data" / name]
    try:
        # The content pack's worlds are links into the map assets: a world
        # named by either path is the pack's. So is one in the copy
        # `AMBITION_LDTK_WORLDS_DIR` names, which keeps the pack's data.
        linked = (default_worlds_dir() / path.name).resolve()
        if path.resolve().parent == default_worlds_dir().resolve() or linked == path.resolve():
            candidates.append(default_content_assets_dir() / "data" / name)
    except OSError:
        pass
    return candidates


def sibling_worlds(path: Path) -> list[Path]:
    """The other `.ldtk` files beside `path` — the set the runtime merges.

    ⭐⭐ **why this is a DEFAULT and not a flag nobody remembers.** A
    `LoadingZone` may name a room that lives in another world file; the runtime
    merges those (`merge_secondary_worlds`) so the target resolves at play time.
    A validator handed ONE file cannot see them, so it reported four perfectly
    good doors as *"targets unknown room/activeArea"* — and those four errors
    were the whole of this validator's error output, which taught everyone to
    read a red exit as noise. ⛔ a check that is always wrong is worse than no
    check: it also blocked `entity set-field`, whose write goes through this
    validate pass.

    ⚠ **the runtime's real authority is the WORLD MANIFEST**
    (`ambition_content::worlds::world_manifest`), which is Rust and cannot be
    read from here. Siblings are the proxy, and today it is exact — the manifest
    lists precisely the four files in `assets/worlds`. ⇒ **if they ever
    diverge**, a world present on disk but absent from the manifest would let a
    target pass here that the runtime would not resolve. That is the failure to
    watch for; `--no-sibling-worlds` reports cross-world targets again.
    """

    try:
        directory = path.resolve().parent
    except OSError:
        return []
    here = path.resolve()
    return sorted(
        candidate
        for candidate in directory.glob("*.ldtk")
        if candidate.resolve() != here
    )


def validate_issues(
    path: Path,
    schema_path: Path | None = None,
    require_schema: bool = False,
    secondary_worlds: list[Path] | None = None,
    game_entity_manifests: list[Path] | None = None,
) -> list[Issue]:
    """Return Ambition LDtk validation diagnostics as shared Issue objects.

    This is intentionally a compatibility adapter over the long-standing
    ``validate`` implementation. It gives CLIs and future validators one stable
    issue shape while the rule bodies are split up incrementally.
    """
    try:
        project = json.loads(path.read_text())
    except Exception as ex:  # noqa: BLE001 - report the parser diagnostic
        return issues_from_messages([f"failed to parse JSON: {ex}"], [])
    return validate_project_issues(
        project,
        path,
        schema_path,
        require_schema,
        secondary_worlds=secondary_worlds,
        game_entity_manifests=game_entity_manifests,
    )


def validate_project_issues(
    project: dict,
    path: Path,
    schema_path: Path | None = None,
    require_schema: bool = False,
    *,
    secondary_worlds: list[Path] | None = None,
    game_entity_manifests: list[Path] | None = None,
    schema_levels: set[str] | None = None,
) -> list[Issue]:
    """Return diagnostics for a candidate before it replaces its source."""
    errors, warnings = validate_project(
        project,
        path,
        schema_path,
        require_schema,
        secondary_worlds=secondary_worlds,
        include_authoring_hygiene=False,
        game_entity_manifests=game_entity_manifests,
        include_entity_contract=False,
        schema_levels=schema_levels,
    )
    issues = issues_from_messages(errors, warnings)
    issues.extend(authoring_hygiene_issues(project))
    issues.extend(entity_contract_issues(project))
    issues.extend(contract_authorability_issues(project))
    return issues


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "path", type=Path, help="Path to an Ambition-authored .ldtk file"
    )
    parser.add_argument(
        "--schema",
        type=Path,
        default=None,
        help="Optional path to the official LDtk JSON_SCHEMA.json; uses Python jsonschema, not npm",
    )
    parser.add_argument(
        "--require-schema",
        action="store_true",
        help="Fail if official LDtk JSON schema validation cannot be run",
    )
    parser.add_argument(
        "--normalize-editor-values",
        action="store_true",
        help="Rewrite editor-facing LDtk metadata from parser-facing values before validating",
    )
    parser.add_argument(
        "--repair-editor-roundtrip",
        action="store_true",
        help="Alias for --normalize-editor-values; kept for level-design workflow readability",
    )
    parser.add_argument(
        "--secondary-world",
        action="append",
        type=Path,
        default=[],
        metavar="PATH",
        help=(
            "Additional .ldtk source files whose levels the runtime merges on top of `path` "
            "(see ldtk_world/loading.rs::SECONDARY_WORLD_FILES). The validator uses these to "
            "resolve cross-file LoadingZone target_room references without false-positiving. "
            "May be passed multiple times. Defaults to the sibling .ldtk files beside PATH; "
            "pass --no-sibling-worlds to validate PATH truly alone."
        ),
    )
    parser.add_argument(
        "--no-sibling-worlds",
        action="store_true",
        help=(
            "Do not auto-discover sibling .ldtk files as secondary worlds. Use when you mean "
            "to validate one file in isolation and want cross-world targets reported."
        ),
    )
    parser.add_argument(
        "--game-entities",
        action="append",
        type=Path,
        default=[],
        metavar="PATH",
        help=(
            "A game's declared LDtk entity manifest — the same JSON `def register-entity "
            "--spec` consumes. Identifiers listed there are accepted in addition to the "
            "engine's own vocabulary, because a game may install converters of its own. "
            "Defaults to the sidecar `<world>.entities.json` beside PATH when it exists. "
            "May be passed multiple times."
        ),
    )
    parser.add_argument(
        "--format",
        choices=("text", "json"),
        default="text",
        help="Output diagnostics as human text or shared Issue JSON.",
    )
    args = parser.parse_args(argv)
    if args.normalize_editor_values or args.repair_editor_roundtrip:
        try:
            project = json.loads(args.path.read_text())
            changes = normalize_project_for_editor(project)
            if changes:
                from ambition_ldtk_tools.editor_format import dump_editor_style

                args.path.write_text(dump_editor_style(project))
                print(
                    f"repaired {len(changes)} LDtk editor-roundtrip issue(s) in {args.path}",
                    file=sys.stderr,
                )
                for change in changes[:20]:
                    print(f"  - {change}", file=sys.stderr)
                if len(changes) > 20:
                    print(f"  ... {len(changes) - 20} more", file=sys.stderr)
        except Exception as ex:  # noqa: BLE001
            print(
                f"error: failed to repair editor-roundtrip values: {ex}",
                file=sys.stderr,
            )
            return 1
    if args.secondary_world:
        secondary: list[Path] | None = list(args.secondary_world)
    elif args.no_sibling_worlds:
        secondary = []
    else:
        secondary = None  # discovered below the API, so every caller agrees
    issues = validate_issues(
        args.path,
        args.schema,
        args.require_schema,
        secondary_worlds=secondary,
        game_entity_manifests=args.game_entities,
    )
    if args.format == "json":
        print(json.dumps([issue.as_dict() for issue in issues], indent=2, sort_keys=True))
    else:
        if issues:
            print(
                format_issue_lines(
                    issues,
                    title="Ambition LDtk validation diagnostics",
                    empty="",
                ).rstrip(),
                file=sys.stderr,
            )
        if not has_errors(issues):
            warning_count = sum(1 for issue in issues if issue.severity == "warning")
            print(f"OK: {args.path} passes Ambition LDtk validation ({warning_count} warnings)")
    return 1 if has_errors(issues) else 0


if __name__ == "__main__":
    raise SystemExit(main())
