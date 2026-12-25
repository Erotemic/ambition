#!/usr/bin/env python3
"""Create or replace an Ambition LDtk active area from a small RON/JSON spec.

The spec names level placement, dimensions, collision fill, optional level
metadata, and entity instances. Entity fields are coerced to their declared LDtk
types. Static collision nouns such as `Solid`, `OneWayPlatform`, and `BlinkWall`
are lowered to the canonical IntGrid representation instead of emitted as entity
instances.

`connect_to` may add reciprocal `LoadingZone` instances to existing levels and
rejects missing targets or overlapping placements. `--dry-run` builds and
summarizes the result without writing. A committed edit is repaired and
validated before the command succeeds.

See `tools/ambition_ldtk_tools/specs/*.ron` for complete examples."""

from __future__ import annotations

import argparse
import copy
import json
import subprocess
import sys
from pathlib import Path

PKG_DIR = Path(__file__).resolve().parent

from ambition_ldtk_tools.area.spec import load_spec
from ambition_ldtk_tools.ldtk.fields import entity_field_value
from ambition_ldtk_tools.ldtk.transaction import LdtkTransaction
from ambition_ldtk_tools.area.plan import (
    AddReciprocalLoadingZonesOp,
    AppendGeneratedLevelOp,
    AreaPatchPlan,
    ReplaceExistingLevelOp,
)


def load_project(path: Path) -> dict:
    return json.loads(path.read_text())


def write_project(path: Path, project: dict) -> None:
    from .editor_format import dump_editor_style

    path.write_text(dump_editor_style(project))


def find_entity_def(project: dict, identifier: str) -> dict:
    for ed in project["defs"]["entities"]:
        if ed.get("identifier") == identifier:
            return ed
    known = sorted(e["identifier"] for e in project["defs"]["entities"])
    suggestion = _closest_match(identifier, known)
    msg = f"unknown entity identifier '{identifier}'."
    if suggestion:
        msg += f" Did you mean '{suggestion}'?"
    msg += " Known identifiers: " + ", ".join(known)
    raise SystemExit(msg)


def _closest_match(name: str, candidates: list[str]) -> str | None:
    """Return the closest case-insensitive match using a similarity ratio.

    The author tool is hand-driven by agents, so misspellings are common.
    A best-effort suggestion saves a re-prompt cycle. Uses difflib for
    typo-style matches (one or two char edits) and falls back to
    prefix/substring for rare cases.
    """
    if not candidates:
        return None
    import difflib

    lname = name.lower()
    for c in candidates:
        if c.lower() == lname:
            return c
    matches = difflib.get_close_matches(
        lname, [c.lower() for c in candidates], n=1, cutoff=0.6
    )
    if matches:
        for c in candidates:
            if c.lower() == matches[0]:
                return c
    for c in candidates:
        lc = c.lower()
        if lc.startswith(lname) or lname.startswith(lc):
            return c
    for c in candidates:
        if lname in c.lower() or c.lower() in lname:
            return c
    return None


def find_level(project: dict, level_id: str) -> dict | None:
    """Locate a level by `identifier`. Returns `None` if missing."""
    for lev in project.get("levels", []):
        if lev.get("identifier") == level_id:
            return lev
    return None


def find_layer_in_level(level: dict, layer_identifier: str) -> dict | None:
    for layer in level.get("layerInstances", []):
        if layer.get("__identifier") == layer_identifier:
            return layer
    return None


def find_layer_def(project: dict, identifier: str) -> dict:
    for ld in project["defs"]["layers"]:
        if ld.get("identifier") == identifier:
            return ld
    raise SystemExit(f"missing layer def '{identifier}' in project")


def find_layer_def_optional(project: dict, identifier: str) -> dict | None:
    for ld in project["defs"]["layers"]:
        if ld.get("identifier") == identifier:
            return ld
    return None


def ensure_intgrid_layer_def(project: dict, identifier: str, doc: str, values: list[tuple[int, str, str]]) -> dict:
    """Ensure the project has the IntGrid layer def `identifier`, with
    `values` as (value, name, colour). If it does not, add one and add an
    empty instance of it to every existing level, so the schema stays
    consistent.

    Returns the layer def. Idempotent: if the def already exists, returns it
    without modifying the project."""
    existing = find_layer_def_optional(project, identifier)
    if existing is not None:
        return existing

    # Allocate a fresh uid by bumping nextUid.
    next_uid = int(project.get("nextUid", 1))
    project["nextUid"] = next_uid + 1
    grid_size = int(project.get("defaultGridSize", 16))

    layer_def = {
        "__type": "IntGrid",
        "identifier": identifier,
        "type": "IntGrid",
        "uid": next_uid,
        "doc": doc,
        "uiColor": None,
        "gridSize": grid_size,
        "guideGridWid": 0,
        "guideGridHei": 0,
        "displayOpacity": 0.6,
        "inactiveOpacity": 0.4,
        "hideInList": False,
        "hideFieldsWhenInactive": True,
        "canSelectWhenInactive": True,
        "renderInWorldView": True,
        "pxOffsetX": 0,
        "pxOffsetY": 0,
        "parallaxFactorX": 0,
        "parallaxFactorY": 0,
        "parallaxScaling": True,
        "requiredTags": [],
        "excludedTags": [],
        "autoTilesKilledByOtherLayerUid": None,
        "uiFilterTags": [],
        "useAsyncRender": False,
        "intGridValues": [
            {"value": value, "identifier": name, "color": colour, "tile": None, "groupUid": 0}
            for value, name, colour in values
        ],
        "intGridValuesGroups": [],
        "autoRuleGroups": [],
        "autoSourceLayerDefUid": None,
        "tilesetDefUid": None,
        "tilePivotX": 0,
        "tilePivotY": 0,
        "biomeFieldUid": None,
    }
    project["defs"]["layers"].append(layer_def)

    # Add an empty instance of the layer to every existing level, so the
    # layer schema stays consistent across the project.
    for level in project.get("levels", []):
        if any(
            lyr.get("__identifier") == identifier
            for lyr in level.get("layerInstances", [])
        ):
            continue
        c_wid = level["pxWid"] // grid_size
        c_hei = level["pxHei"] // grid_size
        layer_iid, _ = allocate_iid(project, identifier)
        empty_layer = {
            "__identifier": identifier,
            "__type": "IntGrid",
            "iid": layer_iid,
            "layerDefUid": layer_def["uid"],
            "intGridCsv": [0] * (c_wid * c_hei),
            "__cWid": c_wid,
            "__cHei": c_hei,
            "__gridSize": grid_size,
            "__opacity": 1,
            "__pxTotalOffsetX": 0,
            "__pxTotalOffsetY": 0,
            "__tilesetDefUid": None,
            "__tilesetRelPath": None,
            "levelId": level["uid"],
            "pxOffsetX": 0,
            "pxOffsetY": 0,
            "visible": True,
            "optionalRules": [],
            "autoLayerTiles": [],
            "seed": level["uid"],
            "overrideTilesetUid": None,
            "gridTiles": [],
            "entityInstances": [],
        }
        level.setdefault("layerInstances", []).append(empty_layer)
    return layer_def


#: Annotation entities, on a layer of their own: hide it in the LDtk editor
#: and a room shows its play. `(layer, tag, entity kinds, layer uid)`; the
#: uid is one no world file spends, the same in each.
LABEL_LAYER = ("AmbitionLabels", "Label", ("DebugLabel",), 6802)


def ensure_label_layer(project: dict) -> int:
    """Give `project` the `AmbitionLabels` entity layer and put its labels
    there. The `Ambition` layer excludes the `Label` tag and the new layer
    requires it, so the LDtk editor and `add_entity` place a new label there
    too. Returns how many labels moved. Idempotent."""
    identifier, tag, kinds, uid = LABEL_LAYER
    layers = project["defs"]["layers"]
    if find_layer_def_optional(project, identifier) is None:
        if any(ld.get("uid") == uid for ld in layers):
            raise SystemExit(f"layer uid {uid} is taken in this project")
        template = find_layer_def(project, "AmbitionCameras")
        layer_def = dict(template, identifier=identifier, uid=uid, requiredTags=[tag], excludedTags=[],
                         doc="Annotations (DebugLabel). Hide this layer to see the room.")
        layers.insert(layers.index(template) + 1, layer_def)
    for ed in project["defs"]["entities"]:
        if ed.get("identifier") in kinds and tag not in (ed.get("tags") or []):
            ed["tags"] = [*(ed.get("tags") or []), tag]
    main = find_layer_def(project, "Ambition")
    if tag not in (main.get("excludedTags") or []):
        main["excludedTags"] = [*(main.get("excludedTags") or []), tag]
    order = [ld["identifier"] for ld in layers]
    moved = 0
    for level in project.get("levels", []):
        instances = level.setdefault("layerInstances", [])
        target = next((li for li in instances if li.get("__identifier") == identifier), None)
        if target is None:
            template = next((li for name in ("AmbitionCameras", "Ambition") for li in instances
                             if li.get("__identifier") == name), None)
            if template is None:
                continue
            iid, _ = allocate_iid(project, identifier)
            target = dict(template, __identifier=identifier, iid=iid, layerDefUid=uid, entityInstances=[])
            # LDtk keeps a level's layers in the order of the layer defs.
            later = [li for li in instances if li.get("__identifier") in order
                     and order.index(li["__identifier"]) > order.index(identifier)]
            instances.insert(instances.index(later[0]) if later else len(instances), target)
        for li in instances:
            if li is target or li.get("__type") != "Entities":
                continue
            labels = [e for e in li.get("entityInstances") or [] if e.get("__identifier") in kinds]
            if labels:
                li["entityInstances"] = [e for e in li["entityInstances"] if e.get("__identifier") not in kinds]
                target["entityInstances"].extend(labels)
                moved += len(labels)
    return moved


def ensure_climbable_layer_def(project: dict) -> dict:
    """Ensure the project has a Climbable IntGrid layer def
    (`ensure_intgrid_layer_def`).

    Mirrors the runtime's Climbable IntGrid value mapping in
    `crates/ambition_platformer2d_ldtk/src/intgrid.rs`:
        1 = Ladder, 2 = Vine, 3 = Wall
    """
    return ensure_intgrid_layer_def(
        project,
        "Climbable",
        "Climbable surfaces: 1=Ladder, 2=Vine, 3=Wall.",
        [(1, "Ladder", "#C28447"), (2, "Vine", "#5FA452"), (3, "Wall", "#9B7A4A")],
    )


def ensure_structure_layer_def(project: dict) -> dict:
    """Ensure the project has a Structure IntGrid layer def
    (`ensure_intgrid_layer_def`): the posts, beams and railings a room draws
    and no body touches.

    Mirrors the runtime's Structure IntGrid value mapping in
    `crates/ambition_platformer2d_ldtk/src/intgrid.rs`:
        1 = Post, 2 = Beam, 3 = Rail
    """
    return ensure_intgrid_layer_def(
        project,
        "Structure",
        "Built structure no body touches: 1=Post, 2=Beam, 3=Rail.",
        [(1, "Post", "#7A5230"), (2, "Beam", "#A0703F"), (3, "Rail", "#D2A060")],
    )


CLIMBABLE_INTGRID_VALUES = {
    "Ladder": 1,
    "Vine": 2,
    "Wall": 3,
}

STRUCTURE_INTGRID_VALUES = {
    "Post": 1,
    "Beam": 2,
    "Rail": 3,
}


def paint_climbable_layer(
    csv: list[int],
    c_wid: int,
    c_hei: int,
    grid_size: int,
    cells: list[dict],
    values: dict[str, int] = CLIMBABLE_INTGRID_VALUES,
    layer: str = "climbable",
) -> int:
    """Paint IntGrid cells from a list of {kind, px, size} rectangles.
    `kind` must be a key of `values` (for the Climbable layer, "Ladder",
    "Vine", "Wall"). Returns the count of cells painted across all rects.
    """
    painted = 0
    for cell in cells:
        kind = cell.get("kind")
        value = values.get(kind)
        if value is None:
            raise SystemExit(
                f"{layer} cell missing or invalid 'kind' (got {kind!r}); "
                f"must be one of {sorted(values)}"
            )
        px = cell.get("px")
        size = cell.get("size")
        if px is None or len(px) != 2:
            raise SystemExit(f"{layer} cell {kind} missing 'px: [x, y]'")
        if size is None or len(size) != 2:
            raise SystemExit(f"{layer} cell {kind} missing 'size: [w, h]'")
        painted += paint_intgrid_rect(
            csv,
            c_wid,
            c_hei,
            grid_size,
            int(px[0]),
            int(px[1]),
            int(size[0]),
            int(size[1]),
            value,
        )
    return painted


def coerce_field_value(human_type: str, raw):
    """Coerce a YAML-loaded value to the LDtk parser-facing type."""
    if raw is None:
        return None
    if human_type == "String":
        return str(raw)
    if human_type == "Bool":
        if isinstance(raw, bool):
            return raw
        if isinstance(raw, str):
            return raw.lower() in {"true", "yes", "1"}
        return bool(raw)
    if human_type in {"Int"}:
        return int(raw)
    if human_type in {"Float"}:
        return float(raw)
    # Fall back to whatever LDtk's repair / validator wants; pass through.
    return raw


def make_field_instance(field_def: dict, value):
    """Build a minimal field instance. `ambition_ldtk_tools repair` will fill
    editor metadata for common types when it is missing/stale."""
    instance = {
        "__identifier": field_def["identifier"],
        "__type": field_def.get("__type"),
        "__value": value,
        "__tile": None,
        "defUid": field_def["uid"],
    }
    return instance


def build_active_area_field(project: dict, area_id: str) -> dict:
    """Build the `activeArea` String field instance on a level."""
    level_field = None
    for f in project["defs"].get("levelFields", []):
        if f.get("identifier") == "activeArea":
            level_field = f
            break
    if level_field is None:
        raise SystemExit(
            "project is missing the `activeArea` level field def; "
            "this tool only supports the standard Ambition project shape"
        )
    return make_field_instance(level_field, area_id)


# Optional level-field identifiers handled by `build_level_field_instances`.
# A project declares the fields it supports in `defs.levelFields`.
# Specs may set a subset; fields with no value are not emitted.
OPTIONAL_LEVEL_FIELDS = (
    "map_path",
    "biome",
    "music_track",
    # What plays while a fight is on in the room, in place of the fight's own
    # track. See docs/recipes/room-music.md.
    "fight_music_track",
    "ambient_profile",
    "visual_theme",
    # The room's visual profile and its parallax stack (`RoomVisualProfile`,
    # docs/systems/camera-and-visual-profiles.md).
    "visual_profile",
    "parallax_theme",
    # `none`: the room draws no foreground layer, the one parallax layer in
    # front of the play (`RoomVisualProfile::foreground_treatment`). For a
    # room with play at each height of the view.
    "foreground_treatment",
    "nameplate_full_opacity_count",
    "nameplate_fade_out_count",
    "gallery",
    # The room's game MODE. Read by `RoomMetadata::mode` since the hosted-demo
    # split, and missing from this list the whole time — so a spec could not
    # author the field the engine was already reading.
    "mode",
    # How far past the room a body may drift before the world declares it gone,
    # per AXIS ROLE, in whole pixels. A platformer's pit depth and a platform
    # fighter's blast zone are the same number, which is why these are named for
    # the axis and not for either genre.
    "fall_out_margin",
    # The two OPT-IN axes. Unset means that direction is not a loss condition at
    # all, which is what every platformer room wants and no fighting stage does.
    "side_out_margin",
    "rise_out_margin",
    # The cutscene that plays the first time the room becomes live
    # (`RoomMetadata::entry_cutscene`).
    "entry_cutscene",
    # One command line asked for on each tick while the room is live
    # (`RoomMetadata::while_live`).
    "while_live",
    # The condition line that holds `while_live` back until it is yes
    # (`RoomMetadata::while_live_when`).
    "while_live_when",
    # The background's own theme when it is not the room's
    # (`RoomVisualProfile::backdrop`).
    "backdrop",
    "backdrop_variant_index",
    "backdrop_sky",
    "backdrop_far_backplate",
    "backdrop_near_background",
    "backdrop_foreground_atmosphere",
    "backdrop_foreground",
    # A boss practice room (`RoomMetadata::practice`).
    "practice",
    # The backdrop scrolls on its own and wraps, world px/s
    # (`RoomVisualProfile::sky_scroll_px_s`): the Mockingbird's air chase.
    "sky_scroll",
    # The carrier that catches a falling body (`RoomMetadata::fall_rescue`).
    "fall_rescue",
    # The boss placement whose chest this room hosts
    # (`RoomMetadata::boss_reward_drop`).
    "boss_reward_drop",
    # Out of town: an NPC that fights beside the player joins its fights here
    # (`RoomMetadata::dangerous`).
    "dangerous",
    # The verbs a player's body does without here
    # (`RoomMetadata::withheld_verbs`).
    "withheld_verbs",
    # How dark the room is, in percent, and the colour of its darkness
    # (`RoomVisualProfile::darkness_pct`, `::ambient`).
    "darkness",
    "unaided_light_radius",
    "ambient",
    # Small things of the theme along the open ground, by dice
    # (`RoomVisualProfile::scatter_decor`).
    "scatter_decor",
)


def build_level_field_instances(project: dict, spec: dict) -> list[dict]:
    """Build level field instances for `activeArea` plus the optional
    biome / music / ambient / visual seam.

    The biome seam fields are looked up dynamically from
    `defs.levelFields`. If a spec sets one of them but the project is
    missing the corresponding level field def (i.e. the migration
    wasn't run), the helper raises a clear error pointing at the
    migration script instead of silently dropping the value.
    """
    instances = [build_active_area_field(project, spec["id"])]
    level_fields = {
        f.get("identifier"): f for f in project["defs"].get("levelFields") or []
    }
    for ident in OPTIONAL_LEVEL_FIELDS:
        if ident not in spec:
            continue
        value = spec[ident]
        if value is None:
            continue
        field_def = level_fields.get(ident)
        if field_def is None:
            raise SystemExit(
                f"spec sets level field '{ident}' but the project has no "
                f"matching levelField def. Declare it in the project's "
                f"`defs.levelFields` first."
            )
        coerced = coerce_field_value(field_def.get("__type", "String"), value)
        instances.append(make_field_instance(field_def, coerced))
    return instances


def make_intgrid_csv(c_wid: int, c_hei: int, fill: str) -> list[int]:
    """Build the IntGrid `intGridCsv` array for a Collision layer.

    fill modes:
      empty         — all zero (no collision; entities provide all geometry).
      solid_border  — value 1 (Solid) on the outer ring, 0 inside.
      solid_floor   — value 1 on the bottom row only.
    """
    csv = [0] * (c_wid * c_hei)
    if fill == "empty":
        return csv
    if fill == "solid_floor":
        for x in range(c_wid):
            csv[(c_hei - 1) * c_wid + x] = 1
        return csv
    if fill == "solid_border":
        for x in range(c_wid):
            csv[x] = 1
            csv[(c_hei - 1) * c_wid + x] = 1
        for y in range(c_hei):
            csv[y * c_wid] = 1
            csv[y * c_wid + c_wid - 1] = 1
        return csv
    raise SystemExit(f"unknown fill_collision mode '{fill}'")


# IntGrid value mapping. Mirrored from `tools/ldtk_intgrid_migration.py`
# so the authoring path and the migration path agree on what each value
# means. Keep both in sync if values change.
INTGRID_VALUE_SOLID = 1
INTGRID_VALUE_ONE_WAY = 2
INTGRID_VALUE_BLINK_SOFT = 3
INTGRID_VALUE_BLINK_HARD = 4
INTGRID_VALUE_HAZARD = 5


def entity_to_intgrid_value(ent_spec: dict) -> int | None:
    """Return the IntGrid value a static-collision entity should be
    *lowered* to, or `None` for entities that stay as entity instances.

    The runtime treats IntGrid-derived blocks and entity-derived
    Solid/OneWay/Blink/Hazard blocks as collision-equivalent (after
    the rectangle-merge pass in `int_grid_value_to_block`), but
    IntGrid is the canonical representation across the project:
    every level is on IntGrid, and the LDtk editor handles per-cell
    painting for free. Authoring static surfaces as entities just
    to have the tool re-emit them as entities is a needless detour,
    so this hook auto-lowers them at build time.

    Note: `DamageVolume` is intentionally NOT lowered — those
    entities can carry motion paths (`path_points`/`path_speed`)
    and per-volume damage that IntGrid cells can't represent.

    `HazardBlock` resets the toucher to spawn; it is not a damage source.
    `DamageVolume` publishes ordinary damage and may be static or moving.


    - `HazardBlock` -- the pit floor / death gap. One outcome:
      back to spawn. Static, paintable, free.
    - `DamageVolume` -- anything that HURTS, **static or moving**.
      It publishes an ordinary hit, so i-frames, a wallet shield,
      knockback and death all apply. A motion path is optional and
      always was; nothing requires a damage volume to move.
    """
    ident = ent_spec.get("type")
    # A surface with its own colour stays an entity: a cell has no colour of
    # its own, so lowering it would drop the colour (a ledge a prop draws is
    # authored `#00000000`, and its block draws nothing).
    if (ent_spec.get("fields") or {}).get("color"):
        return None
    if ident == "Solid":
        return INTGRID_VALUE_SOLID
    if ident == "OneWayPlatform":
        return INTGRID_VALUE_ONE_WAY
    if ident == "BlinkWall":
        tier = (ent_spec.get("fields") or {}).get("tier", "Soft")
        return (
            INTGRID_VALUE_BLINK_HARD
            if str(tier) == "Hard"
            else INTGRID_VALUE_BLINK_SOFT
        )
    if ident == "HazardBlock":
        return INTGRID_VALUE_HAZARD
    return None


def paint_intgrid_rect(
    csv: list[int],
    c_wid: int,
    c_hei: int,
    grid_size: int,
    px: int,
    py: int,
    width: int,
    height: int,
    value: int,
) -> int:
    """Paint `value` into every IntGrid cell that overlaps the px-space
    rect `[px, py, px+width, py+height)`. Mirror of
    `tools/ldtk_intgrid_migration.fill_cells` so authoring and
    migration produce byte-identical CSVs for the same input rect.
    Returns the count of cells painted."""
    cx0 = px // grid_size
    cy0 = py // grid_size
    cx1 = (px + width + grid_size - 1) // grid_size
    cy1 = (py + height + grid_size - 1) // grid_size
    painted = 0
    for cy in range(cy0, cy1):
        for cx in range(cx0, cx1):
            if 0 <= cx < c_wid and 0 <= cy < c_hei:
                csv[cy * c_wid + cx] = value
                painted += 1
    return painted


def allocate_iid(project: dict, identifier: str) -> tuple[str, int]:
    """Return a fresh `<Identifier>-NNNN` iid and bump the project's nextUid.

    Ambition's existing iids use this short form (not full UUIDs) and the
    validator/loader accept it. The integer suffix is taken from `nextUid`
    so it doesn't collide.
    """
    next_uid = int(project.get("nextUid", 1))
    project["nextUid"] = next_uid + 1
    return f"{identifier}-{next_uid:04d}", next_uid


def build_entity_instance(
    project: dict,
    ent_spec: dict,
    grid_size: int,
    level_world_x: int = 0,
    level_world_y: int = 0,
) -> dict:
    identifier = ent_spec["type"]
    ent_def = find_entity_def(project, identifier)
    px = ent_spec.get("px")
    if px is None:
        raise SystemExit(f"entity '{identifier}' missing required 'px'")
    if len(px) != 2:
        raise SystemExit(f"entity '{identifier}' px must be [x, y]")
    width = int(
        ent_spec.get("size", [ent_def.get("width", 16), ent_def.get("height", 16)])[0]
    )
    height = int(
        ent_spec.get("size", [ent_def.get("width", 16), ent_def.get("height", 16)])[1]
    )

    # Grid coordinate is px / gridSize (LDtk's convention).
    grid_x = int(px[0]) // grid_size
    grid_y = int(px[1]) // grid_size

    iid, _ = allocate_iid(project, identifier)
    instance = {
        "__identifier": identifier,
        "__grid": [grid_x, grid_y],
        "__pivot": [0, 0],
        "__tags": [],
        "__tile": None,
        # `__smartColor` is required by the official LDtk JSON schema even
        # for editor-roundtrip-clean files. Pull from the entity def's
        # color (Ambition entity defs always set one); fall back to white.
        "__smartColor": ent_def.get("color", "#FFFFFF"),
        # `__worldX` / `__worldY` are LDtk-computed cached fields that downstream consumers (notably
        # `bevy_ecs_ldtk`) use to position the entity in world space without recomputing
        # `level.worldX + entity.px`. Always populate so the editor-roundtrip invariant holds.
        "__worldX": level_world_x + int(px[0]),
        "__worldY": level_world_y + int(px[1]),
        "iid": iid,
        "width": width,
        "height": height,
        "defUid": ent_def["uid"],
        "px": [int(px[0]), int(px[1])],
        "fieldInstances": [],
    }

    # Build field instances. The spec can omit fields — `ambition_ldtk_tools repair`
    # plus the Ambition validator both tolerate missing fields on most entity
    # types; we simply emit instances for the fields the spec provided.
    spec_fields = dict(ent_spec.get("fields") or {})
    if "name" in ent_spec and "name" not in spec_fields:
        # Convenience: top-level `name:` is treated as a fields.name.
        spec_fields = {"name": ent_spec["name"], **spec_fields}

    # Strict-but-helpful field validation: an unknown field is almost
    # always a typo (see `lab_door` vs `lock_door` historically). Catch
    # it at build time with a suggestion instead of producing an LDtk
    # file that round-trips but silently drops the value.
    known_fields = [f["identifier"] for f in ent_def.get("fieldDefs", [])]
    for fname in spec_fields:
        if fname in known_fields:
            continue
        suggestion = _closest_match(fname, known_fields)
        msg = f"entity '{identifier}' has no field '{fname}'."
        if suggestion:
            msg += f" Did you mean '{suggestion}'?"
        if known_fields:
            msg += " Known: " + ", ".join(known_fields)
        raise SystemExit(msg)

    for field_def in ent_def.get("fieldDefs", []):
        fname = field_def["identifier"]
        if fname not in spec_fields:
            continue
        try:
            value = coerce_field_value(
                field_def.get("__type", "String"), spec_fields[fname]
            )
        except (ValueError, TypeError) as ex:
            raise SystemExit(
                f"entity '{identifier}' field '{fname}' expects {field_def.get('__type')!r}; "
                f"could not coerce {spec_fields[fname]!r}: {ex}"
            )
        instance["fieldInstances"].append(make_field_instance(field_def, value))
    return instance


def _resolve_entity_ref_handles(
    entity_instances: list[dict],
    ref_handles: dict[str, str],
    *,
    layer_iid: str,
    level_iid: str,
    world_iid,
) -> None:
    """Resolve spec-local EntityRef handles into real LDtk EntityRef values.

    While building a level, an EntityRef field's `__value` is left as the bare
    spec-local `ref` handle string (see `build_level`). Once every entity has an
    iid, rewrite each such field into LDtk's canonical
    `{entityIid, layerIid, levelIid, worldIid}` object — the exact shape
    `mount_split` produces and `field_entity_ref` (Rust) reads. Raises on an
    unknown handle so a typo fails loudly at authoring time instead of silently
    dropping the mount link.
    """
    problems: list[str] = []
    for inst in entity_instances:
        for field_inst in inst.get("fieldInstances", []):
            if field_inst.get("__type") != "EntityRef":
                continue
            handle = field_inst.get("__value")
            # Only bare handle strings need resolution; null (unset) or an
            # already-resolved object is left alone.
            if not isinstance(handle, str) or not handle:
                continue
            target_iid = ref_handles.get(handle)
            if target_iid is None:
                known = ", ".join(sorted(ref_handles)) or "(none)"
                problems.append(
                    f"entity '{inst['__identifier']}' field "
                    f"'{field_inst['__identifier']}' references unknown ref "
                    f"handle '{handle}'. Known ref handles: {known}"
                )
                continue
            field_inst["__value"] = {
                "entityIid": target_iid,
                "layerIid": layer_iid,
                "levelIid": level_iid,
                "worldIid": world_iid,
            }
    if problems:
        raise SystemExit("; ".join(problems))


def build_level(project: dict, spec: dict) -> dict:
    level_id = spec["level_id"]
    area_id = spec["id"]
    world_x = int(spec["world_x"])
    world_y = int(spec["world_y"])
    px_wid = int(spec["px_wid"])
    px_hei = int(spec["px_hei"])
    grid_size = int(spec.get("grid_size", project.get("defaultGridSize", 16)))
    bg_color = spec.get("bg_color", project.get("defaultLevelBgColor", "#000000"))

    if px_wid % grid_size or px_hei % grid_size:
        raise SystemExit(
            f"px_wid ({px_wid}) and px_hei ({px_hei}) must be multiples of grid_size ({grid_size})"
        )

    # Reject overlap with existing levels in the world frame so the tool
    # never silently squats on existing geometry. Skip the level being
    # REPLACED (same identifier) — a `--replace-existing` regen legitimately
    # reuses its own world rect, so it must not count as a self-overlap.
    for lev in project.get("levels", []):
        if lev.get("identifier") == level_id:
            continue
        if (
            world_x < lev["worldX"] + lev["pxWid"]
            and world_x + px_wid > lev["worldX"]
            and world_y < lev["worldY"] + lev["pxHei"]
            and world_y + px_hei > lev["worldY"]
        ):
            raise SystemExit(
                f"new level at ({world_x},{world_y}) {px_wid}x{px_hei} overlaps "
                f"existing level '{lev['identifier']}' at ({lev['worldX']},{lev['worldY']}) "
                f"{lev['pxWid']}x{lev['pxHei']}"
            )

    c_wid = px_wid // grid_size
    c_hei = px_hei // grid_size
    fill = spec.get("fill_collision", "empty")
    csv = make_intgrid_csv(c_wid, c_hei, fill)

    collision_def = find_layer_def(project, "Collision")
    ambition_def = find_layer_def(project, "Ambition")

    level_iid, level_uid = allocate_iid(project, level_id)
    collision_iid, _ = allocate_iid(project, "Collision")
    ambition_iid, _ = allocate_iid(project, "Ambition")

    # Native EntityRef relationships: an entity spec may author one naming a
    # spec-local `ref` handle on another entity — `mounted_on` (ADR 0020, the
    # GNU-ton scholar BossSpawn → its `giant_gnu` EnemySpawn mount) and
    # `path_ref` (an EnemySpawn → the KinematicPath it patrols). Ensure the
    # referring entity def carries the field def BEFORE building (so the strict
    # field check in `build_entity_instance` accepts it), then resolve the handle
    # into a real LDtk EntityRef after every entity has an iid.
    from ambition_ldtk_tools.ldtk.fields import (
        ENTITY_REF_FIELDS,
        ensure_entity_ref_fielddef,
    )

    for ent_spec in spec.get("entities", []):
        for field in ent_spec.get("fields") or {}:
            known_ref = ENTITY_REF_FIELDS.get(field)
            if known_ref is not None:
                ensure_entity_ref_fielddef(
                    project,
                    ent_spec["type"],
                    field,
                    allowed_refs=known_ref.get("spec_allowed_refs"),
                )

    # Split entities into "stays as an entity" vs "lower into IntGrid".
    # Solid / OneWayPlatform / BlinkWall belong on the Collision layer;
    # everything else stays on the Ambition entity layer. This keeps
    # the spec ergonomic (author by rect) while producing the same
    # canonical IntGrid representation as `ldtk_intgrid_migration.py`.
    entity_instances: list[dict] = []
    lowered_count = 0
    lowered_cells = 0
    # Spec-local `ref` handle → the built entity's iid (mount-link targets).
    ref_handles: dict[str, str] = {}
    # `Supports` is not an entity: a box whose one-way walks get posts,
    # braces and railings on the Structure layer, derived from the room's
    # cells once they are all painted (`area.structure.derive_supports`).
    supports: list[tuple[tuple[int, int, int, int], bool, bool]] = []
    for ent_spec in spec.get("entities", []):
        if ent_spec.get("type") == "Supports":
            px, size = ent_spec.get("px"), ent_spec.get("size")
            if not px or not size:
                raise SystemExit("a Supports box needs 'px: [x, y]' and 'size: [w, h]'")
            fields = ent_spec.get("fields") or {}
            supports.append(((int(px[0]), int(px[1]), int(size[0]), int(size[1])),
                             bool(fields.get("rails", True)), bool(fields.get("clip", False))))
            continue
        value = entity_to_intgrid_value(ent_spec)
        if value is None:
            instance = build_entity_instance(
                project,
                ent_spec,
                grid_size,
                world_x,
                world_y,
            )
            entity_instances.append(instance)
            handle = ent_spec.get("ref")
            if handle:
                if handle in ref_handles:
                    raise SystemExit(
                        f"duplicate entity ref handle '{handle}' in area "
                        f"'{spec.get('id')}'"
                    )
                ref_handles[str(handle)] = instance["iid"]
            continue
        px = ent_spec.get("px")
        if px is None or len(px) != 2:
            raise SystemExit(
                f"static-collision entity '{ent_spec.get('type')}' missing required 'px: [x, y]'"
            )
        size = ent_spec.get("size")
        if size is None or len(size) != 2:
            raise SystemExit(
                f"static-collision entity '{ent_spec.get('type')}' missing required 'size: [w, h]' "
                "(IntGrid lowering needs an explicit footprint)"
            )
        lowered_cells += paint_intgrid_rect(
            csv,
            c_wid,
            c_hei,
            grid_size,
            int(px[0]),
            int(px[1]),
            int(size[0]),
            int(size[1]),
            value,
        )
        lowered_count += 1
        if ent_spec.get("type") == "OneWayPlatform":
            top, height = int(px[1]), int(size[1])
            rows = [cy * grid_size for cy in range(top // grid_size, (top + height + grid_size - 1) // grid_size)]
            if len(rows) > 1:
                from ambition_ldtk_tools.edit.intgrid import describe_one_way_paint

                print(describe_one_way_paint(level_id, rows, top, height), file=sys.stderr)
    if lowered_count:
        print(
            f"  lowered {lowered_count} static-collision entit{'y' if lowered_count == 1 else 'ies'} "
            f"into {lowered_cells} IntGrid cells"
        )

    # Resolve authored EntityRef fields (mount links). The mount + rider live in
    # the same level/Ambition layer, so the ref carries this level's iids.
    _resolve_entity_ref_handles(
        entity_instances,
        ref_handles,
        layer_iid=ambition_iid,
        level_iid=level_iid,
        world_iid=project.get("iid"),
    )

    base_layer = {
        "__cWid": c_wid,
        "__cHei": c_hei,
        "__gridSize": grid_size,
        "__opacity": 1,
        "__pxTotalOffsetX": 0,
        "__pxTotalOffsetY": 0,
        "__tilesetDefUid": None,
        "__tilesetRelPath": None,
        "levelId": level_uid,
        "pxOffsetX": 0,
        "pxOffsetY": 0,
        "visible": True,
        "optionalRules": [],
        "autoLayerTiles": [],
        "seed": level_uid,
        "overrideTilesetUid": None,
        "gridTiles": [],
        "entityInstances": [],
    }

    collision_layer = {
        "__identifier": "Collision",
        "__type": "IntGrid",
        "iid": collision_iid,
        "layerDefUid": collision_def["uid"],
        "intGridCsv": csv,
        **base_layer,
    }
    # base_layer's `entityInstances` is empty; correct for Collision.
    collision_layer["entityInstances"] = []
    # Override the shared `iid`/`layerDefUid` (Python dict merge order keeps
    # ours first because we expanded `**base_layer` last; re-set below).
    collision_layer["iid"] = collision_iid
    collision_layer["layerDefUid"] = collision_def["uid"]

    ambition_layer = {
        "__identifier": "Ambition",
        "__type": "Entities",
        "iid": ambition_iid,
        "layerDefUid": ambition_def["uid"],
        "intGridCsv": [],
        **base_layer,
    }
    ambition_layer["iid"] = ambition_iid
    ambition_layer["layerDefUid"] = ambition_def["uid"]
    ambition_layer["entityInstances"] = entity_instances

    # Optional Climbable IntGrid layer.
    climbable_cells = (spec.get("intgrid") or {}).get("climbable") or []
    if climbable_cells:
        climbable_def = ensure_climbable_layer_def(project)
    else:
        climbable_def = find_layer_def_optional(project, "Climbable")

    layer_instances = [collision_layer, ambition_layer]
    if climbable_def is not None:
        climbable_iid, _ = allocate_iid(project, "Climbable")
        climb_csv = [0] * (c_wid * c_hei)
        if climbable_cells:
            painted = paint_climbable_layer(
                climb_csv, c_wid, c_hei, grid_size, climbable_cells
            )
            print(f"  painted {painted} Climbable IntGrid cells")
        climbable_layer = {
            "__identifier": "Climbable",
            "__type": "IntGrid",
            "iid": climbable_iid,
            "layerDefUid": climbable_def["uid"],
            "intGridCsv": climb_csv,
            **base_layer,
        }
        climbable_layer["iid"] = climbable_iid
        climbable_layer["layerDefUid"] = climbable_def["uid"]
        climbable_layer["entityInstances"] = []
        layer_instances.append(climbable_layer)

    # Optional Structure IntGrid layer: posts, beams and railings.
    structure_cells = list((spec.get("intgrid") or {}).get("structure") or [])
    if supports:
        from ambition_ldtk_tools.area.structure import derive_supports, parse_points

        # A sloped walk gets posts; a filled chain is the top of the ground.
        chain_specs = [e.get("fields") or {} for e in spec.get("entities", []) if e.get("type") == "SurfaceChain"]
        chains = [parse_points(f.get("points", "")) for f in chain_specs if not f.get("fill")]
        grounds = [parse_points(f.get("points", "")) for f in chain_specs if f.get("fill")]
        climb_cells = [0] * (c_wid * c_hei)
        if climbable_cells:
            paint_climbable_layer(climb_cells, c_wid, c_hei, grid_size, climbable_cells)
        for box, rails, clip in supports:
            structure_cells += derive_supports(csv, climb_cells, c_wid, c_hei, box, rails=rails, grid=grid_size, clip=clip,
                                               chains=chains, grounds=grounds)
    if structure_cells:
        structure_def = ensure_structure_layer_def(project)
        structure_iid, _ = allocate_iid(project, "Structure")
        structure_csv = [0] * (c_wid * c_hei)
        painted = paint_climbable_layer(
            structure_csv, c_wid, c_hei, grid_size, structure_cells,
            STRUCTURE_INTGRID_VALUES, "structure",
        )
        print(f"  painted {painted} Structure IntGrid cells")
        structure_layer = {
            "__identifier": "Structure",
            "__type": "IntGrid",
            "iid": structure_iid,
            "layerDefUid": structure_def["uid"],
            "intGridCsv": structure_csv,
            **base_layer,
        }
        structure_layer["iid"] = structure_iid
        structure_layer["layerDefUid"] = structure_def["uid"]
        structure_layer["entityInstances"] = []
        layer_instances.append(structure_layer)

    # Every other IntGrid layer the project defines (Water), empty: a level
    # without the instance cannot be painted (`intgrid paint` refuses it).
    built = {lyr["__identifier"] for lyr in layer_instances}
    for layer_def in project["defs"]["layers"]:
        if layer_def.get("type") != "IntGrid" or layer_def["identifier"] in built:
            continue
        layer_iid, _ = allocate_iid(project, layer_def["identifier"])
        layer_instances.append({
            "__identifier": layer_def["identifier"],
            "__type": "IntGrid",
            "iid": layer_iid,
            "layerDefUid": layer_def["uid"],
            "intGridCsv": [0] * (c_wid * c_hei),
            **base_layer,
        })

    # The room's own painting, last, over everything built above:
    # `intgrid: (paint: [(layer: "Climbable", value: "Ladder", px: [x, y], size: [w, h])])`.
    # Painting here, not after `area create`, is what lets one room be made
    # again alone and come out whole.
    paints = (spec.get("intgrid") or {}).get("paint") or []
    if paints:
        from ambition_ldtk_tools.edit.intgrid import describe_one_way_paint, one_way_rows, paint_rect, parse_value

        by_id = {lyr["__identifier"]: lyr for lyr in layer_instances if lyr.get("__type") == "IntGrid"}
        for item in paints:
            target = by_id.get(item["layer"])
            if target is None:
                raise SystemExit(f"spec paint names IntGrid layer {item['layer']!r}; this world has {sorted(by_id)}")
            (x, y), (w, h) = item["px"], item["size"]
            value = parse_value(project, item["layer"], str(item["value"]))
            paint_rect(target, int(x), int(y), int(w), int(h), value)
            rows = one_way_rows(project, item["layer"], target, int(y), int(h), value)
            if len(rows) > 1:
                print(describe_one_way_paint(level_id, rows, int(y), int(h)), file=sys.stderr)

    level = {
        "identifier": level_id,
        "iid": level_iid,
        "uid": level_uid,
        "worldX": world_x,
        "worldY": world_y,
        "worldDepth": 0,
        "pxWid": px_wid,
        "pxHei": px_hei,
        "__bgColor": bg_color,
        "bgColor": bg_color,
        "useAutoIdentifier": False,
        "bgRelPath": None,
        "bgPos": None,
        "bgPivotX": 0.5,
        "bgPivotY": 0.5,
        "__smartColor": "#FFFFFF",
        "__bgPos": None,
        "externalRelPath": None,
        "fieldInstances": build_level_field_instances(project, spec),
        "layerInstances": layer_instances,
        "__neighbours": [],
    }
    place_on_policy_layers(project, level)
    return level


def place_on_policy_layers(project: dict, level: dict) -> None:
    """Put each entity of a built level on the layer the authoring policy gives
    its type (`edit.policy.DEFAULT_ENTITY_LAYER_RULES`, which `policy check`
    reads), when the project defines that layer. Without this a generated
    CameraZone sat on `Ambition`, and `policy check` refused every regen.
    """
    from ambition_ldtk_tools.edit.policy import DEFAULT_ENTITY_LAYER_RULES
    from ambition_ldtk_tools.ldtk.layers import ensure_entities_layer_instance

    source = next(
        (layer for layer in level["layerInstances"] if layer.get("__identifier") == "Ambition"),
        None,
    )
    if source is None:
        return
    for entity_type, layer_id in DEFAULT_ENTITY_LAYER_RULES.items():
        moving = [e for e in source["entityInstances"] if e.get("__identifier") == entity_type]
        dest_def = find_layer_def_optional(project, layer_id)
        if not moving or dest_def is None:
            continue
        dest = ensure_entities_layer_instance(
            project, level, layer_id, dest_def=dest_def, clone_from="Ambition"
        )
        dest["entityInstances"] = [*dest.get("entityInstances", []), *moving]
        source["entityInstances"] = [
            e for e in source["entityInstances"] if e.get("__identifier") != entity_type
        ]


def summarize_level(level: dict, lowered_count: int = 0, lowered_cells: int = 0) -> str:
    """Build a one-screen human-readable summary of a level for previews.

    The summary is the same shape `--dry-run` prints and what the live
    path prints to stderr after writing the file, so an agent reading
    either output can extract the same facts: identifier, footprint,
    entity counts by type, IntGrid lowering, and exit links.
    """
    lines: list[str] = []
    lines.append(
        f"level '{level['identifier']}' "
        f"(activeArea '{_level_field(level, 'activeArea') or '?'}'): "
        f"{level['pxWid']}x{level['pxHei']} at ({level['worldX']},{level['worldY']})"
    )
    biome_bits = []
    for ident in OPTIONAL_LEVEL_FIELDS:
        v = _level_field(level, ident)
        if v:
            biome_bits.append(f"{ident}={v}")
    if biome_bits:
        lines.append("  metadata: " + ", ".join(biome_bits))
    ambition = find_layer_in_level(level, "Ambition")
    if ambition is None:
        lines.append("  (no Ambition entity layer found)")
    else:
        per_kind: dict[str, list[dict]] = {}
        for inst in ambition.get("entityInstances", []):
            per_kind.setdefault(inst["__identifier"], []).append(inst)
        for kind in sorted(per_kind):
            lines.append(f"  {kind}: {len(per_kind[kind])}")
            for inst in per_kind[kind]:
                fields = {
                    f["__identifier"]: f.get("__value")
                    for f in inst.get("fieldInstances", [])
                }
                tag = fields.get("name") or fields.get("id") or inst["iid"]
                exit_info = ""
                if kind == "LoadingZone":
                    target = fields.get("target_room")
                    target_zone = fields.get("target_zone")
                    activation = fields.get("activation")
                    bidir = fields.get("bidirectional")
                    exit_info = (
                        f"  → {target}/{target_zone} "
                        f"({activation}{'/bi' if bidir else ''})"
                    )
                lines.append(
                    f"    - {tag} px={inst['px']} size=({inst['width']}x{inst['height']})"
                    + exit_info
                )
    if lowered_count:
        lines.append(
            f"  IntGrid: lowered {lowered_count} static-collision rects "
            f"into {lowered_cells} cells"
        )
    return "\n".join(lines)


def _level_field(level: dict, identifier: str):
    """Read a top-level field instance value by identifier, or `None`."""
    for f in level.get("fieldInstances", []):
        if f.get("__identifier") == identifier:
            return f.get("__value")
    return None


def add_reciprocal_loading_zone(
    project: dict, connection: dict, source_level_id: str
) -> dict:
    """Insert a reciprocal `LoadingZone` into an existing target level.

    The connection spec describes the *source-side* loading zone the
    new level already declares (by id) and the geometry of the
    target-side companion. The helper finds the target level by
    identifier, builds a fresh `LoadingZone` entity instance pointing
    back at the source level, and appends it to the target level's
    Ambition layer. Returns the new entity instance for preview.

    Required spec keys:
      target_room: identifier of the existing level to extend.
      px:          [x, y] of the new loading zone in target-level coords.
      size:        [w, h] of the new loading zone (16x96 is a common door).

    Optional spec keys:
      id:               loading zone id (defaults to `<source>_return`).
      name:             entity name (defaults to id).
      target_zone:      the source-side `LoadingZone.id` to point at
                        (defaults to `<source_level_id>_entry`).
      activation:       'walk' | 'Door' (defaults to 'Door').
      bidirectional:    bool (defaults to true).

    Validation: the helper rejects connections to a missing target
    level, a missing Ambition layer in the target, or a placement
    that overlaps any existing entity in the target's Ambition layer.
    """
    target_room = connection.get("target_room")
    if not target_room:
        raise SystemExit("connect_to entry missing required 'target_room'")
    target_level = find_level(project, target_room)
    if target_level is None:
        known = ", ".join(sorted(l["identifier"] for l in project.get("levels", [])))
        raise SystemExit(
            f"connect_to target_room '{target_room}' not found. Known levels: {known}"
        )
    ambition = find_layer_in_level(target_level, "Ambition")
    if ambition is None:
        raise SystemExit(
            f"connect_to target '{target_room}' has no Ambition entity layer; "
            "cannot append a reciprocal LoadingZone"
        )
    px = connection.get("px")
    size = connection.get("size")
    if px is None or len(px) != 2:
        raise SystemExit("connect_to entry missing required 'px: [x, y]'")
    if size is None or len(size) != 2:
        raise SystemExit("connect_to entry missing required 'size: [w, h]'")

    new_x, new_y = int(px[0]), int(px[1])
    new_w, new_h = int(size[0]), int(size[1])

    # Optional: snap door y to the nearest Collision surface so the
    # door visually rests on a floor instead of hovering in mid-air.
    # Authors who already know the right y leave the flag off and the
    # snap is a no-op.
    if connection.get("snap_to_surface"):
        snapped_x, snapped_y, surface_kind = snap_entity_to_surface(
            project,
            target_room,
            new_x,
            width=new_w,
            height=new_h,
            prefer_y=new_y,
        )
        if snapped_y != new_y:
            print(
                f"connect_to: snapped door y in '{target_room}' from {new_y} to "
                f"{snapped_y} (rests on {surface_kind} at x={snapped_x})"
            )
        new_x, new_y = snapped_x, snapped_y

    source_id = connection.get("id") or f"{source_level_id}_return"
    # The door this area made on an earlier run is made again, under the same
    # iid: it is no obstacle, and a second one of its id would be a fault.
    earlier = [
        inst
        for inst in ambition.get("entityInstances", [])
        if inst["__identifier"] == "LoadingZone"
        and _instance_field(inst, "id") == source_id
        and _instance_field(inst, "target_room") == source_level_id
    ]
    if earlier:
        ambition["entityInstances"] = [
            inst for inst in ambition["entityInstances"] if not any(inst is old for old in earlier)
        ]

    # Reject overlap with any existing *physical / logical* entity rect in the
    # target level. Pure overlays — a CameraZone's region or a DebugLabel's text
    # box — span the room and never obstruct a door, so they don't block
    # placement. Without this skip, a room authored with a full-room CameraZone
    # (the usual case) could never receive a reciprocal connect_to door, which
    # blocked room-to-room gridvania linking.
    non_blocking_overlays = {"CameraZone", "DebugLabel"}
    for inst in ambition.get("entityInstances", []):
        if inst["__identifier"] in non_blocking_overlays:
            continue
        ix, iy = inst["px"]
        iw, ih = inst["width"], inst["height"]
        if (
            new_x < ix + iw
            and new_x + new_w > ix
            and new_y < iy + ih
            and new_y + new_h > iy
        ):
            raise SystemExit(
                f"connect_to placement overlaps existing entity '{inst['__identifier']}' "
                f"in '{target_room}' at ({ix},{iy}) {iw}x{ih}"
            )

    target_zone = connection.get("target_zone") or f"{source_level_id}_entry"
    activation = str(connection.get("activation", "Door"))
    bidirectional = bool(connection.get("bidirectional", True))

    grid_size = int(project.get("defaultGridSize", 16))
    ent_spec = {
        "type": "LoadingZone",
        "px": [new_x, new_y],
        "size": [new_w, new_h],
        "fields": {
            "id": source_id,
            "name": connection.get("name", source_id),
            "activation": activation,
            "target_room": source_level_id,
            "target_zone": target_zone,
            "bidirectional": bidirectional,
        },
    }
    # Reciprocal LoadingZones live INSIDE the target level, so their
    # `__worldX` / `__worldY` are computed against the target's
    # worldX / worldY (NOT the source level's).
    target_world_x = int(target_level.get("worldX", 0))
    target_world_y = int(target_level.get("worldY", 0))
    instance = build_entity_instance(
        project,
        ent_spec,
        grid_size,
        target_world_x,
        target_world_y,
    )
    if earlier:
        instance["iid"] = earlier[0]["iid"]
    ambition.setdefault("entityInstances", []).append(instance)
    return instance


def _instance_field(instance: dict, identifier: str):
    return next(
        (f.get("__value") for f in instance.get("fieldInstances") or [] if f.get("__identifier") == identifier),
        None,
    )


def run_repair_and_validate(project_path: Path, schema: Path | None) -> int:
    """Run the existing repair + validator scripts and forward their exit code."""
    cmd_repair = [
        sys.executable,
        "-m",
        "ambition_ldtk_tools.repair",
        str(project_path),
        "--in-place",
    ]
    print(f"$ {' '.join(cmd_repair)}")
    r = subprocess.run(cmd_repair)
    if r.returncode != 0:
        return r.returncode
    cmd_val = [sys.executable, "-m", "ambition_ldtk_tools.validate", str(project_path)]
    if schema is not None:
        cmd_val.extend(["--schema", str(schema), "--require-schema"])
    print(f"$ {' '.join(cmd_val)}")
    return subprocess.run(cmd_val).returncode


# Collision IntGrid value mapping. Keep in sync with the project's
# Collision layer defs in `sandbox.ldtk`. The sandbox treats Solid (1)
# and OneWayUp (2) as surfaces an entity can rest on; BlinkSoft / BlinkHard
# / Hazard are intentionally excluded (BlinkWalls move, Hazards damage you).
_COLLISION_SOLID = 1
_COLLISION_ONEWAY_UP = 2
_FLOOR_SUPPORTING_VALUES = frozenset({_COLLISION_SOLID, _COLLISION_ONEWAY_UP})


def snap_entity_to_surface(
    project: dict,
    room: str,
    x: int,
    width: int,
    height: int,
    prefer_y: int | None = None,
) -> tuple[int, int, str]:
    """Find the y at which a `width × height` rect rests flush on a surface.

    Reads `room`'s Collision IntGrid for a cell row R where every column the
    rect spans (`x .. x+width`) holds a Solid or OneWayUp value *and* the
    `height`-worth of rows directly above are empty (so the rect body does not
    intersect level geometry). The rect's bottom edge lands at `R * gridSize`,
    so the returned y is `R*gridSize - height`.

    This is the generic floor-snap behind both `entity snap-to-floor` and door
    authoring (`connect_to ... snap_to_surface`) — doors just pass their 48×96
    footprint as `width`/`height`.

    When `prefer_y` is given, the surface whose snapped y is closest to it wins
    (honors a row the author already had in mind); otherwise the lowest
    reachable surface wins, so entities rest on the floor rather than a ledge
    near the ceiling.

    Returns `(x, snapped_y, surface_kind)` where surface_kind is 'Solid' or
    'OneWayUp'. Raises `SystemExit` if no continuous surface exists in the
    rect's column range.
    """
    target_level = find_level(project, room)
    if target_level is None:
        known = ", ".join(sorted(l["identifier"] for l in project.get("levels", [])))
        raise SystemExit(f"snap room '{room}' not found. Known levels: {known}")
    collision = find_layer_in_level(target_level, "Collision")
    if collision is None:
        raise SystemExit(f"'{room}' has no Collision IntGrid layer")
    grid_size = int(collision.get("__gridSize", 16))
    c_wid = int(collision["__cWid"])
    c_hei = int(collision["__cHei"])
    csv = collision.get("intGridCsv") or []
    if len(csv) != c_wid * c_hei:
        raise SystemExit(
            f"'{room}' Collision csv length {len(csv)} != cWid*cHei={c_wid * c_hei}"
        )

    cx_start = x // grid_size
    cx_end_excl = (x + width + grid_size - 1) // grid_size
    if cx_start < 0 or cx_end_excl > c_wid:
        raise SystemExit(
            f"x={x} (cells {cx_start}..{cx_end_excl - 1}) is outside the room's "
            f"collision grid (0..{c_wid - 1})"
        )

    # Walk every row top-down. A row qualifies when the rect's column span is
    # all Solid/OneWayUp and the body rows above it (where the rect sits) are
    # empty — otherwise the rect geometry intersects level geometry.
    # Rounded up: a body that is taller than its rows reaches into one more.
    body_rows = max(1, -(-height // grid_size))
    candidates: list[tuple[int, str]] = []
    for r in range(c_hei):
        row_cells = [csv[r * c_wid + c] for c in range(cx_start, cx_end_excl)]
        if not all(v in _FLOOR_SUPPORTING_VALUES for v in row_cells):
            continue
        # Surface row at r. Rect body occupies rows [r - body_rows, r-1].
        body_start = r - body_rows
        if body_start < 0:
            continue
        body_clear = True
        for body_r in range(body_start, r):
            for c in range(cx_start, cx_end_excl):
                if csv[body_r * c_wid + c] != 0:
                    body_clear = False
                    break
            if not body_clear:
                break
        if not body_clear:
            continue
        kind = "Solid" if all(v == _COLLISION_SOLID for v in row_cells) else "OneWayUp"
        candidates.append((r, kind))

    if not candidates:
        raise SystemExit(
            f"snap_entity_to_surface: no continuous Solid/OneWayUp surface under "
            f"x={x} (cells {cx_start}..{cx_end_excl - 1}) wide enough for {width}x{height}"
        )

    if prefer_y is None:
        # Default: pick the LOWEST surface (largest r). Authors usually mean
        # "this rests on the floor", not "this dangles off the ceiling".
        chosen_r, chosen_kind = candidates[-1]
    else:
        # Pick the candidate whose snapped y is closest to prefer_y.
        chosen_r, chosen_kind = min(
            candidates,
            key=lambda rk: abs((rk[0] * grid_size - height) - prefer_y),
        )
    snapped_y = chosen_r * grid_size - height
    return (x, snapped_y, chosen_kind)


def even_space_entities(
    project: dict,
    target_room: str,
    identifier: str,
    y_row: int | None = None,
    y_tolerance: int = 32,
    start_x: int | None = None,
    end_x: int | None = None,
    strategy: str = "preserve-ends",
    snap_to_grid: bool = False,
    dry_run: bool = False,
) -> int:
    """Even-space entities of one type along the x axis in a room.

    Selects every entity in `target_room`'s Ambition layer whose
    `__identifier == identifier`. If `y_row` is given, restricts the
    selection to entities whose px[1] sits within `y_tolerance` of
    that row (so a hub with multiple door rows can be spaced one row
    at a time).

    Strategy:
    - ``preserve-ends`` (default): keeps the leftmost + rightmost
      entity in place and even-spaces every entity between them.
    - ``fit``: distributes every entity evenly across
      ``[start_x, end_x]`` (defaults: 0..pxWid). Outermost entities
      get gaps on either side equal to the inner spacing.

    Returns 0 on success, prints a one-line plan per entity.
    Mutates `project` in place when `dry_run=False`.
    """
    target_level = find_level(project, target_room)
    if target_level is None:
        known = ", ".join(sorted(l["identifier"] for l in project.get("levels", [])))
        print(f"error: target_room '{target_room}' not found. Known levels: {known}")
        return 2
    ambition = find_layer_in_level(target_level, "Ambition")
    if ambition is None:
        print(f"error: '{target_room}' has no Ambition entity layer")
        return 2

    # Collect matching entities with original positions and width.
    matched: list[dict] = []
    for ent in ambition.get("entityInstances", []):
        if ent.get("__identifier") != identifier:
            continue
        if y_row is not None and abs(int(ent["px"][1]) - y_row) > y_tolerance:
            continue
        matched.append(ent)
    if len(matched) < 2:
        print(
            f"error: need at least 2 '{identifier}' entities to even-space; "
            f"found {len(matched)} in '{target_room}'"
            + (f" near y={y_row}" if y_row is not None else "")
        )
        return 2

    matched.sort(key=lambda e: int(e["px"][0]))
    widths = [int(e["width"]) for e in matched]

    # Decide the x range to distribute across.
    level_w = int(target_level["pxWid"])
    if strategy == "preserve-ends":
        first_x = int(matched[0]["px"][0])
        last_x = int(matched[-1]["px"][0])
        last_w = widths[-1]
        # Keep first / last in place; even-space inner entities.
        inner_w_sum = sum(widths[1:])
        span = (last_x + last_w) - first_x
        gap_budget = span - sum(widths)
        if gap_budget < 0:
            print(
                f"error: entities don't fit in span {span} (sum widths={sum(widths)})"
            )
            return 2
        n_gaps = len(matched) - 1
        gap = gap_budget / n_gaps
        new_x = []
        cursor = first_x
        for i, w in enumerate(widths):
            if i == 0:
                new_x.append(first_x)
                cursor = first_x + w + gap
            elif i == len(matched) - 1:
                new_x.append(last_x)
            else:
                new_x.append(int(round(cursor)))
                cursor += w + gap
    elif strategy == "fit":
        s = 0 if start_x is None else int(start_x)
        e = level_w if end_x is None else int(end_x)
        span = e - s
        gap_budget = span - sum(widths)
        if gap_budget < 0:
            print(
                f"error: entities don't fit in span {span} (sum widths={sum(widths)})"
            )
            return 2
        n_gaps = len(matched) + 1  # leading + between + trailing gap
        gap = gap_budget / n_gaps
        new_x = []
        cursor = s + gap
        for w in widths:
            new_x.append(int(round(cursor)))
            cursor += w + gap
    else:
        print(f"error: unknown strategy {strategy!r}; use 'preserve-ends' or 'fit'")
        return 2

    # Plan + apply.
    # By default we keep exact pixel positions so gaps come out
    # uniform — grid-snapping a fractional even-spacing produces
    # the alternating 80/80/64/80 pattern the basement bottom row
    # had after a previous `entity even-space` run with snap enabled.
    # Authors who specifically need 16px-aligned door tops opt in
    # via `--snap-to-grid`.
    grid_size = int(project.get("defaultGridSize", 16))
    print(
        f"# even-space {len(matched)} '{identifier}' in '{target_room}' "
        f"(strategy={strategy}, snap_to_grid={snap_to_grid})"
    )
    changed = 0
    for ent, target in zip(matched, new_x):
        old = int(ent["px"][0])
        if snap_to_grid:
            new_pos = int(round(target / grid_size) * grid_size)
        else:
            new_pos = int(round(target))
        ident = "?"
        for fi in ent.get("fieldInstances", []):
            if fi["__identifier"] == "id":
                ident = str(fi.get("__value") or "?")
                break
        if new_pos != old:
            changed += 1
            print(
                f"  {ident:30s}  x: {old:>5} -> {new_pos:>5}  (delta {new_pos - old:+d})"
            )
        else:
            print(f"  {ident:30s}  x: {old:>5}  (unchanged)")
        if not dry_run:
            ent["px"][0] = new_pos
            # Update the world-coord mirror Bevy renderers read from.
            level_world_x = int(target_level.get("worldX", 0))
            ent["__worldX"] = new_pos + level_world_x
    print(f"# {changed} entit{'y' if changed == 1 else 'ies'} repositioned")
    return 0


def list_free_spots(project: dict, target_room: str) -> int:
    """Print free 48x96 door slots in `target_room`'s LoadingZone row.

    Heuristic: collect every existing LoadingZone in the target's
    Ambition layer, group by y (the door-row coordinate), and report
    the largest gaps along x where a new 48x96 door could fit without
    overlapping. Authors copy the suggested px into their spec's
    `connect_to.px` block.

    The y-row is auto-detected as the y where most existing doors sit
    (typical basement layout). If the target has only entry/exit
    doors at varying y, the function reports each unique y row's
    gaps separately.
    """
    target_level = find_level(project, target_room)
    if target_level is None:
        known = ", ".join(sorted(l["identifier"] for l in project.get("levels", [])))
        print(f"error: target_room '{target_room}' not found. Known levels: {known}")
        return 2
    ambition = find_layer_in_level(target_level, "Ambition")
    if ambition is None:
        print(f"error: '{target_room}' has no Ambition entity layer")
        return 2

    door_w_default = 48
    door_h_default = 96

    # Collect LoadingZone entities and their AABBs.
    doors: list[tuple[int, int, int, int, str]] = []  # (x, y, w, h, id)
    for ent in ambition.get("entityInstances", []):
        if ent.get("__identifier") != "LoadingZone":
            continue
        x, y = ent["px"]
        w, h = ent["width"], ent["height"]
        ident = "?"
        for fi in ent.get("fieldInstances", []):
            if fi["__identifier"] == "id":
                ident = str(fi.get("__value") or "?")
                break
        doors.append((int(x), int(y), int(w), int(h), ident))

    if not doors:
        print(f"'{target_room}' has no existing LoadingZones; pick any spot.")
        print(f"level size: {target_level['pxWid']}x{target_level['pxHei']}")
        return 0

    # Group doors by y row. A "row" is a cluster of doors with the
    # same y (within a small fudge factor for off-by-pixel authors).
    rows: dict[int, list[tuple[int, int, int, int, str]]] = {}
    for door in doors:
        x, y, w, h, ident = door
        # Snap y to the nearest row in `rows` if within 32 px,
        # otherwise start a new row.
        snap = None
        for ry in rows:
            if abs(ry - y) <= 32:
                snap = ry
                break
        if snap is None:
            rows[y] = [door]
        else:
            rows[snap].append(door)

    level_w = int(target_level["pxWid"])
    print(f"# Free door spots in '{target_room}' ({level_w}px wide):")
    for ry in sorted(rows):
        row_doors = sorted(rows[ry], key=lambda d: d[0])
        print(f"## row at y={ry} ({len(row_doors)} existing doors)")
        # Walk the row finding gaps wider than door_w_default.
        cursor = 0
        free_gaps: list[tuple[int, int]] = []
        for x, _y, w, _h, ident in row_doors:
            if x - cursor >= door_w_default:
                free_gaps.append((cursor, x))
            cursor = x + w
        # Trailing gap to right edge.
        if level_w - cursor >= door_w_default:
            free_gaps.append((cursor, level_w))
        if not free_gaps:
            print(f"  (no free 48x96 gap in this row)")
            continue
        for gap_start, gap_end in free_gaps:
            mid = (gap_start + gap_end - door_w_default) // 2
            mid = max(gap_start, min(mid, gap_end - door_w_default))
            print(
                f"  gap x={gap_start:>5}..{gap_end:>5} ({gap_end - gap_start:>4}px wide) "
                f"-> suggested px=[{mid}, {ry}] size=[{door_w_default}, {door_h_default}]"
            )

    return 0


def carry_identities(
    project: dict,
    old: dict,
    new: dict,
    next_uid_before: int,
    identity_fields: dict[str, str] | None = None,
    original_px: dict[str, list] | None = None,
) -> None:
    """Give a rebuilt level the identities of the level it replaces.

    A regenerated level is the same level: its iid, uid and editor seed, each
    layer's iid, and each entity's iid stay as they were. An entity is the
    same entity when its type and position are the same, or when its type and
    the identity field in the spec are the same. The runtime uses an
    entity's iid as its id when it has no `id` field, so a fresh iid loses
    the state saved against the old one, and another level's reference to an
    old iid points at nothing. Only an entity with no match keeps its new iid.

    `original_px`: where the generator places an entity that a recorded
    override has moved (`room_overrides`), by iid; it is matched there.

    Discard only the unused tail of the IDs allocated during this build.
    """
    iid_map: dict[str, str] = {new["iid"]: old["iid"]}
    new["iid"] = old["iid"]
    new["uid"] = old["uid"]
    old_layers = {layer.get("__identifier"): layer for layer in old.get("layerInstances") or []}
    identity_fields = identity_fields or {}

    def entity_key(entity: dict) -> tuple:
        kind = entity.get("__identifier")
        field = identity_fields.get(kind)
        if field:
            identity = entity_field_value(entity, field)
            if isinstance(identity, str) and identity:
                return kind, field, identity
        return kind, tuple(entity.get("px") or ())

    # An entity is matched over the whole level: one that moves to another
    # layer (the policy layer of its type) is still the same entity.
    old_entities: dict[tuple, list[str]] = {}
    for previous in old.get("layerInstances") or []:
        for entity in previous.get("entityInstances") or []:
            key = entity_key(entity)
            if original_px and entity.get("iid") in original_px and len(key) == 2:
                key = (key[0], tuple(original_px[entity["iid"]]))
            old_entities.setdefault(key, []).append(entity)
    for layer in new.get("layerInstances") or []:
        layer["levelId"] = old["uid"]
        previous = old_layers.get(layer.get("__identifier"))
        if previous is not None:
            iid_map[layer["iid"]] = previous["iid"]
            layer["iid"] = previous["iid"]
            if "seed" in previous:
                layer["seed"] = previous["seed"]
        for entity in layer.get("entityInstances") or []:
            key = entity_key(entity)
            if old_entities.get(key):
                was = old_entities[key].pop(0)
                carried = was["iid"]
                iid_map[entity["iid"]] = carried
                entity["iid"] = carried
                _carry_editor_fields(was, entity)

    def remap(value):
        if isinstance(value, dict):
            for field in ("entityIid", "layerIid", "levelIid"):
                if value.get(field) in iid_map:
                    value[field] = iid_map[value[field]]
            for inner in value.values():
                remap(inner)
        elif isinstance(value, list):
            for inner in value:
                remap(inner)

    remap(new)
    fresh = [
        iid
        for layer in new.get("layerInstances") or []
        for iid in [layer["iid"], *(entity["iid"] for entity in layer.get("entityInstances") or [])]
        if iid not in iid_map.values()
    ]
    def uids(value):
        if isinstance(value, dict):
            if isinstance(value.get("uid"), int):
                yield value["uid"]
            for inner in value.values():
                yield from uids(inner)
        elif isinstance(value, list):
            for inner in value:
                yield from uids(inner)

    # A new entity before a reused one can leave unused IDs at the end.
    # Keep the suffix from allocate_iid and any new field definition IDs.
    retained = [int(iid.rsplit("-", 1)[1]) for iid in fresh]
    retained.extend(uids(project.get("defs") or {}))
    project["nextUid"] = 1 + max([next_uid_before - 1, *retained])


def _carry_editor_fields(old: dict, new: dict) -> None:
    """Keep the editor-only fields (`generated_record.EDITOR_ONLY_FIELDS`: the
    entity's picture) a generator does not write: they belong to the entity,
    and a regeneration that dropped them would blank the LDtk view."""
    from ambition_ldtk_tools.generated_record import EDITOR_ONLY_FIELDS

    kept = {fi["__identifier"]: fi for fi in old.get("fieldInstances") or [] if fi.get("__identifier") in EDITOR_ONLY_FIELDS}
    if not kept:
        return
    fields = new.setdefault("fieldInstances", [])
    for n, fi in enumerate(fields):
        if fi.get("__identifier") in kept and fi.get("__value") is None:
            fields[n] = kept.pop(fi["__identifier"])
    fields.extend(f for name, f in kept.items() if not any(x.get("__identifier") == name for x in fields))


def carry_scenery_cards(old: dict, new: dict) -> None:
    """Keep the old level's `SceneryCard`s, and the backdrop recipe they
    stand in front of, in its regenerated level.

    A room's spatial scenery is written by `ambition_ldtk_tools scenery apply`
    from its composition, not by the room's generator, so a generator run
    must not drop it. A spec that places SceneryCards itself owns them."""
    # The backdrop recipe `scenery apply` names (`scenery_<room>`) goes with
    # the cards.
    # The room's picture (`editor_pictures rooms`) is the editor's, not the
    # generator's: a regenerated room keeps showing it.
    if not new.get("bgRelPath") and old.get("bgRelPath"):
        for key in ("bgRelPath", "bgPos", "bgPivotX", "bgPivotY"):
            new[key] = old.get(key)
    old_backdrop = next((f.get("__value") for f in old.get("fieldInstances") or [] if f.get("__identifier") == "backdrop"), None)
    if isinstance(old_backdrop, str) and old_backdrop.startswith("scenery_"):
        fields = new.setdefault("fieldInstances", [])
        # Once `scenery apply` has named the room's backdrop, its recipe owns
        # the field, over a spec's own value or none.
        mine = next((f for f in fields if f.get("__identifier") == "backdrop"), None)
        if mine is None:
            fields.append(copy.deepcopy(next(f for f in old["fieldInstances"] if f.get("__identifier") == "backdrop")))
        else:
            mine["__value"] = old_backdrop
    if any(e.get("__identifier") == "SceneryCard"
           for li in new.get("layerInstances") or [] for e in li.get("entityInstances") or []):
        return
    layers = {li.get("__identifier"): li for li in new.get("layerInstances") or [] if li.get("__type") == "Entities"}
    for li in old.get("layerInstances") or []:
        cards = [e for e in li.get("entityInstances") or [] if e.get("__identifier") == "SceneryCard"]
        if cards and li.get("__identifier") in layers:
            layers[li["__identifier"]].setdefault("entityInstances", []).extend(cards)


def _override_positions(ldtk: Path, level_id: str) -> dict[str, list]:
    from ambition_ldtk_tools import room_overrides

    return room_overrides.original_positions(ldtk, level_id) if Path(ldtk).exists() else {}


def compile_area_create_plan(
    project: dict,
    spec: dict,
    *,
    replace_existing: bool = False,
    keep_position: bool = False,
    original_px: dict[str, list] | None = None,
) -> tuple[AreaPatchPlan, dict, list[str]]:
    """Compile an area spec into explicit patch operations.

    `keep_position`: a level that already exists keeps its place in the world
    (`worldX`, `worldY`), and the spec's place is only where a NEW level goes.
    A room an author has moved in the LDtk editor stays where they put it when
    its generator is run again.

    This is the first step away from direct mutation in ``main``.  The existing
    builders still construct the level/reciprocal zones, but the command now
    stages those mutations as named operations before applying them.  Future
    refactors can replace the callable ops with first-class LDtk patch ops
    without changing the CLI behavior.
    """

    level_id = str(spec["level_id"])
    plan = AreaPatchPlan(area_id=str(spec.get("id") or ""), level_identifier=level_id)

    existing_index = next(
        (
            idx
            for idx, level in enumerate(project.get("levels", []))
            if level.get("identifier") == level_id
        ),
        None,
    )
    if existing_index is not None and not replace_existing:
        raise SystemExit(f"level identifier '{level_id}' already exists")
    if existing_index is not None and keep_position:
        placed = project["levels"][existing_index]
        spec = {**spec, "world_x": placed.get("worldX", 0), "world_y": placed.get("worldY", 0)}

    next_uid_before = int(project.get("nextUid", 1))
    level = build_level(project, spec)
    reciprocal_summaries: list[str] = []

    if existing_index is not None:
        carry_identities(
            project, project["levels"][existing_index], level, next_uid_before,
            spec.get("entity_identity_fields"), original_px,
        )
        carry_scenery_cards(project["levels"][existing_index], level)
        plan.add_op(ReplaceExistingLevelOp(existing_index))
    plan.add_op(AppendGeneratedLevelOp(level=level, area_id=str(spec["id"]), index=existing_index))
    if spec.get("connect_to"):
        plan.add_op(
            AddReciprocalLoadingZonesOp(
                connections=tuple(spec.get("connect_to") or []),
                source_level_id=level_id,
                builder=add_reciprocal_loading_zone,
            )
        )

    plan.preview_lines.append(summarize_level(level))
    return plan, level, reciprocal_summaries


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "spec",
        type=Path,
        nargs="?",
        help="Path to a YAML or JSON spec describing the new area / level "
        "(optional when --list-free-spots is used)",
    )
    parser.add_argument(
        "--ldtk",
        type=Path,
        default=Path("game/ambition_content/assets/worlds/sandbox.ldtk"),
        help="Target LDtk file to extend (default: sandbox.ldtk)",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=None,
        help="Write the updated LDtk to this path instead of editing in place",
    )
    parser.add_argument(
        "--backup",
        action="store_true",
        help="Write <ldtk>.bak before modifying in place",
    )
    parser.add_argument(
        "--no-repair",
        action="store_true",
        help="Skip the repair + validate post-pass (debug only)",
    )
    parser.add_argument(
        "--schema",
        type=Path,
        default=Path("tools/ambition_ldtk_tools/schemas/ldtk/JSON_SCHEMA.json"),
        help="Optional official LDtk JSON schema for the post-validate pass",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help=(
            "Build the level entirely in memory and print a structured "
            "preview summary; do NOT write the file or run repair/validate"
        ),
    )
    parser.add_argument(
        "--replace-existing",
        action="store_true",
        help=(
            "Replace an existing level with the same identifier instead of "
            "failing. Intended for regenerating a spec-owned area."
        ),
    )
    parser.add_argument(
        "--overwrite-hand-edits",
        action="store_true",
        help=(
            "With --replace-existing: replace a level even when it changed since "
            "its generator recorded it (`<world>.generated.json`), or when it is "
            "LDtk-owned. The edit made in LDtk is lost."
        ),
    )
    parser.add_argument(
        "--keep-position",
        action="store_true",
        help=(
            "With --replace-existing: an existing level keeps its place in the "
            "world (an author may have moved it in the editor); the spec's "
            "world_x/world_y place only a new level."
        ),
    )
    parser.add_argument(
        "--list-free-spots",
        type=str,
        default=None,
        metavar="TARGET_ROOM",
        help=(
            "Don't build a new level. Instead scan the named target room's "
            "Ambition entity layer for free 48x96 gaps along its existing "
            "LoadingZone door row and print suggestions for `connect_to.px`. "
            "Use this when authoring a new room that needs a basement-style "
            "door so you don't have to find an empty corridor slot by hand."
        ),
    )
    parser.add_argument(
        "--snap-to-surface",
        type=str,
        default=None,
        metavar="TARGET_ROOM",
        help=(
            "Don't build a new level. Instead, given a target room and an x "
            "coordinate (via --x), print the door y that lands the door's "
            "bottom flush on the nearest Collision surface. Use when "
            "`door free-spots` returned an x in a row that turns out to be "
            "mid-air for that column."
        ),
    )
    parser.add_argument(
        "--x",
        type=int,
        default=None,
        help="x in pixels for --snap-to-surface",
    )
    parser.add_argument(
        "--door-w",
        type=int,
        default=48,
        help="door width in pixels (default 48) for --snap-to-surface",
    )
    parser.add_argument(
        "--door-h",
        type=int,
        default=96,
        help="door height in pixels (default 96) for --snap-to-surface",
    )
    parser.add_argument(
        "--prefer-y",
        type=int,
        default=None,
        help="optional preferred door y for --snap-to-surface tie-breaking",
    )
    parser.add_argument(
        "--even-space-entities",
        type=str,
        default=None,
        metavar="TARGET_ROOM",
        help=(
            "Don't build a new level. Even-space every entity of "
            "--entity-type in this room along the x axis. Use --y-row "
            "to restrict to one door row. Strategy via --strategy."
        ),
    )
    parser.add_argument(
        "--entity-type",
        type=str,
        default="LoadingZone",
        help="entity __identifier to even-space (default LoadingZone)",
    )
    parser.add_argument(
        "--y-row",
        type=int,
        default=None,
        help="restrict --even-space to entities near this y (within --y-tolerance)",
    )
    parser.add_argument(
        "--y-tolerance",
        type=int,
        default=32,
        help="vertical band width for --y-row (default 32px)",
    )
    parser.add_argument(
        "--start-x",
        type=int,
        default=None,
        help="start x of distribution span for --strategy fit (default 0)",
    )
    parser.add_argument(
        "--end-x",
        type=int,
        default=None,
        help="end x of distribution span for --strategy fit (default level width)",
    )
    parser.add_argument(
        "--strategy",
        type=str,
        default="preserve-ends",
        choices=["preserve-ends", "fit"],
        help="how to distribute entities along x (default preserve-ends)",
    )
    parser.add_argument(
        "--snap-to-grid",
        action="store_true",
        help=(
            "round each repositioned x to defaultGridSize (default 16). "
            "Off by default — produces uniform gaps but non-grid-aligned "
            "door tops. Turn on if you need editor-grid alignment."
        ),
    )
    args = parser.parse_args(argv)

    # `--list-free-spots` short-circuits before we touch the spec; the
    # `spec` positional is still required by argparse but its content
    # is not used in this path. Authors typically run:
    #   PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools door free-spots central_hub_basement
    # to see free door slots, then edit their actual spec.
    if args.list_free_spots:
        project = load_project(args.ldtk)
        return list_free_spots(project, args.list_free_spots)

    if args.snap_to_surface:
        if args.x is None:
            return _fail("--snap-to-surface requires --x <px>")
        project = load_project(args.ldtk)
        try:
            x, y, kind = snap_entity_to_surface(
                project,
                args.snap_to_surface,
                args.x,
                width=args.door_w,
                height=args.door_h,
                prefer_y=args.prefer_y,
            )
        except SystemExit as ex:
            print(f"error: {ex}", file=sys.stderr)
            return 2
        print(
            f"snap x={x} y={y} surface={kind}  -> px=[{x}, {y}] size=[{args.door_w}, {args.door_h}]"
        )
        return 0

    if args.even_space_entities:
        project = load_project(args.ldtk)
        rc = even_space_entities(
            project,
            args.even_space_entities,
            args.entity_type,
            y_row=args.y_row,
            y_tolerance=args.y_tolerance,
            start_x=args.start_x,
            end_x=args.end_x,
            strategy=args.strategy,
            snap_to_grid=args.snap_to_grid,
            dry_run=args.dry_run,
        )
        if rc != 0:
            return rc
        if args.dry_run:
            return 0
        # Write + repair + validate, mirroring `area create`.
        write_project(args.ldtk, project)
        if not args.no_repair:
            from . import repair, validate as ldtk_validate

            repair_rc = repair.main([str(args.ldtk), "--in-place"])
            if repair_rc != 0:
                return repair_rc
            return ldtk_validate.main(
                [str(args.ldtk), "--schema", str(args.schema), "--require-schema"]
            )
        return 0

    if args.spec is None:
        return _fail("missing required positional 'spec'")

    spec = load_spec(args.spec)
    if not isinstance(spec, dict):
        return _fail(f"spec must be a mapping, got {type(spec).__name__}")
    for required in ("id", "level_id", "world_x", "world_y", "px_wid", "px_hei"):
        if required not in spec:
            return _fail(f"spec is missing required key '{required}'")

    tx = LdtkTransaction(
        args.ldtk,
        dry_run=args.dry_run,
        in_place=args.output is None,
        output=args.output,
        backup=args.backup,
    )
    from ambition_ldtk_tools import generated_record

    existing = next((lv for lv in tx.project.get("levels", []) if lv.get("identifier") == str(spec["level_id"])), None)
    if existing is not None and args.replace_existing and not args.overwrite_hand_edits:
        if reason := generated_record.check(args.ldtk, existing):
            return _fail(reason)
    try:
        plan, level, _reciprocal_summaries = compile_area_create_plan(
            tx.project,
            spec,
            replace_existing=args.replace_existing,
            keep_position=args.keep_position,
            original_px=_override_positions(args.ldtk, str(spec["level_id"])),
        )
    except SystemExit as ex:
        return _fail(str(ex))

    # The rooms that get a door from this one. The door changes the room, so a
    # room that is as its generator left it is recorded again after.
    recorded = generated_record.load(args.ldtk)["generated"] if args.output is None else {}
    doors_in = {str(c.get("target_room")) for c in spec.get("connect_to") or []}
    as_generated = [
        lv["identifier"]
        for lv in tx.project.get("levels", [])
        if lv.get("identifier") in doors_in
        and generated_record.matches(
            recorded.get(lv["identifier"]), lv, generated_record.defaults_of(tx.project)
        )
    ]

    print("--- preview ---")
    for line in plan.preview_lines:
        print(line)
    apply_summaries = plan.apply(tx.project)
    tx.note_changed(apply_summaries)
    for line in apply_summaries:
        print(line)
    print("--- end preview ---")

    if args.dry_run:
        print("dry-run: no file written; repair/validate skipped")
        return 0

    target = tx.finish(
        write_message=(
            f"wrote new level '{level['identifier']}' (area '{spec['id']}', "
            f"{level['pxWid']}x{level['pxHei']} at {level['worldX']},{level['worldY']}) "
            "to {path}"
        )
    )
    if target is None:
        return 0
    code = 0
    if not args.no_repair:
        schema = args.schema if args.schema and args.schema.exists() else None
        code = run_repair_and_validate(target, schema)
    if as_generated:
        data = generated_record.load(target)
        levels = {lv["identifier"]: lv for lv in load_project(target).get("levels", [])}
        for room in as_generated:
            data["generated"][room] = generated_record.fingerprint(levels[room])
        generated_record.save(target, data)
    return code


def _fail(msg: str) -> int:
    print(f"error: {msg}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
