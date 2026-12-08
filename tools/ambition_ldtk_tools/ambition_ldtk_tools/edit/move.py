"""Move an entity instance: the position and cache rules every move shares.

`entity move` (`edit/entity_edit.py`) is the command. A move keeps LDtk's
cached `__grid`, `__worldX` and `__worldY` in step with `px`. A move to another
level keeps the entity's iid and fields; every EntityRef in the project that
points at it is re-addressed to its new level and layer. (The LDtk editor
cannot cut and paste an entity between levels.)
"""

from __future__ import annotations

from ambition_ldtk_tools.edit.set_field import find_ambition_layer


def grid_size_of(project: dict, level: dict) -> int:
    # Each layer instance carries its own gridSize; the Ambition layer
    # is what we mutate so use that one. Fall back to project default.
    for li in level.get("layerInstances", []):
        if li.get("__identifier") == "Ambition" and li.get("__gridSize"):
            return int(li["__gridSize"])
    return int(project.get("defaultGridSize", 16))


def apply_move(
    entity: dict,
    px,
    size,
    grid_size: int,
    level_world_x: int = 0,
    level_world_y: int = 0,
) -> None:
    if not (isinstance(px, (list, tuple)) and len(px) == 2):
        raise SystemExit(f"`px` must be [x, y]; got {px!r}")
    nx, ny = int(px[0]), int(px[1])
    entity["px"] = [nx, ny]
    entity["__grid"] = [nx // grid_size, ny // grid_size]
    entity["__worldX"] = level_world_x + nx
    entity["__worldY"] = level_world_y + ny
    if size is not None:
        if not (isinstance(size, (list, tuple)) and len(size) == 2):
            raise SystemExit(f"`size` must be [w, h]; got {size!r}")
        entity["width"] = int(size[0])
        entity["height"] = int(size[1])


def move_to_level(project: dict, source_layer: dict, entity: dict, level: dict) -> None:
    """Take `entity` out of `source_layer` and into `level`'s Ambition layer.

    The entity keeps its iid, so each EntityRef that names it is re-addressed:
    its `levelIid` and `layerIid` describe where the target lives, and a ref
    left naming the old level resolves to nothing.
    """
    destination = find_ambition_layer(level)
    source_layer["entityInstances"] = [
        e for e in source_layer["entityInstances"] if e is not entity
    ]
    destination.setdefault("entityInstances", []).append(entity)
    for lvl in project.get("levels", []):
        for li in lvl.get("layerInstances") or []:
            for other in li.get("entityInstances", []):
                for field in other.get("fieldInstances", []):
                    refs = field.get("__value")
                    for ref in refs if isinstance(refs, list) else [refs]:
                        if isinstance(ref, dict) and ref.get("entityIid") == entity.get("iid"):
                            ref["levelIid"] = level.get("iid")
                            ref["layerIid"] = destination.get("iid")


# The old private name.
_grid_size = grid_size_of
