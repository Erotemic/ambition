#!/usr/bin/env python3
"""Field values on placed entities: typed writes and EntityRef resolution.

`entity set-field` (`edit/entity_edit.py`) is the command. A value is coerced
to the field's declared type. An `EntityRef` field takes the target's iid, and
its `layerIid`/`levelIid`/`worldIid` are read from the project being edited,
never written by hand, so they cannot go stale. A field the definition does not
declare is an error.
"""

from __future__ import annotations

import json
from pathlib import Path


from ambition_ldtk_tools.area_authoring import (  # noqa: E402
    coerce_field_value,
    find_entity_def,
    make_field_instance,
)


def load_spec(path: Path) -> dict:
    text = path.read_text()
    if path.suffix.lower() in {".yaml", ".yml"}:
        try:
            import yaml  # type: ignore
        except ImportError as ex:  # pragma: no cover
            raise SystemExit(f"YAML spec but pyyaml not installed: {ex}")
        return yaml.safe_load(text)
    return json.loads(text)


def find_level(project: dict, level_id: str) -> dict:
    for lev in project.get("levels", []):
        if lev.get("identifier") == level_id:
            return lev
    raise SystemExit(
        f"level '{level_id}' not found. Levels: "
        + ", ".join(l.get("identifier") for l in project.get("levels", []))
    )


def find_ambition_layer(level: dict) -> dict:
    for li in level.get("layerInstances", []):
        if li.get("__identifier") == "Ambition":
            return li
    raise SystemExit(f"level '{level['identifier']}' has no Ambition entity layer")


def _entity_field_value(entity: dict, field_name: str):
    for fi in entity.get("fieldInstances", []):
        if fi.get("__identifier") == field_name:
            return fi.get("__value")
    return None


def select_entities(layer: dict, target: dict) -> list[dict]:
    """Return the list of entity instances matching `target`. Raises a
    `SystemExit` when zero or more than one entity matches — set-field
    is intentionally strict so a stale spec doesn't quietly mutate the
    wrong door."""
    instances = layer.get("entityInstances", [])
    iid = target.get("iid")
    if iid is not None:
        matched = [e for e in instances if e.get("iid") == iid]
        if not matched:
            raise SystemExit(f"no entity with iid '{iid}' in level")
        return matched
    identifier = target.get("identifier")
    match = target.get("match") or {}
    if identifier is None:
        raise SystemExit(
            "target must include either `iid` or `identifier` (with optional `match`)"
        )
    candidates = [e for e in instances if e.get("__identifier") == identifier]
    for fname, fvalue in match.items():
        candidates = [e for e in candidates if _entity_field_value(e, fname) == fvalue]
    if not candidates:
        raise SystemExit(f"no entity '{identifier}' matched fields {match!r}")
    if len(candidates) > 1:
        ids = [c.get("iid", "<no-iid>") for c in candidates]
        raise SystemExit(
            f"target '{identifier}' / {match!r} is ambiguous, matched: {ids}. "
            f"Tighten the match selector or use iid."
        )
    return candidates


def _check_allowed_ref(
    field_def: dict | None, source: dict | None, target_entity: dict
) -> None:
    """Enforce the field def's own `allowedRefs` scope.

    ⭐ **the def already SAYS what the field may point at, and nothing read it.**
    LDtk's editor honours `allowedRefs` when a human draws the link; a ref written
    through this tool bypassed the editor entirely, so a `path_ref` at a
    `LoadingZone` or a rider `mounted_on` a `Prop` wrote cleanly and failed at
    load. This asks the declaration rather than re-deriving what each
    relationship means — every ref field is covered the moment its def exists.
    """
    if not field_def:
        return
    scope = field_def.get("allowedRefs")
    kind = target_entity.get("__identifier")
    if scope == "OnlySame" and source is not None:
        if kind != source.get("__identifier"):
            raise SystemExit(
                f"'{field_def['identifier']}' declares allowedRefs=OnlySame, so it "
                f"may only point at another '{source.get('__identifier')}'; "
                f"'{target_entity.get('iid')}' is a '{kind}'"
            )
    elif scope == "OnlySpecificEntity":
        wanted = field_def.get("allowedRefsEntityUid")
        if wanted is not None and target_entity.get("defUid") != wanted:
            raise SystemExit(
                f"'{field_def['identifier']}' may only point at entity def uid "
                f"{wanted}; '{target_entity.get('iid')}' is a '{kind}' "
                f"(defUid {target_entity.get('defUid')})"
            )


def resolve_entity_ref(
    project: dict, target, *, field_def: dict | None = None, source: dict | None = None
) -> dict | None:
    """Turn a spec's EntityRef TARGET into LDtk's canonical ref object.

    `target` is the referenced entity's `iid` (or `null` to clear the ref). The
    `layerIid` / `levelIid` / `worldIid` come from wherever that iid is found in
    THIS project, so they describe the file as it is now rather than as it was
    when somebody copied a ref out of an older one.

    `field_def` / `source` are the referring field's definition and the entity
    carrying it; when given, the def's declared `allowedRefs` scope is enforced.
    """
    if target is None or target == "":
        return None
    if isinstance(target, dict):
        raise SystemExit(
            "an EntityRef field takes the target entity's iid, not a prebuilt "
            f"{sorted(target)} object: the layer/level/world iids are read out of "
            "the project so they cannot go stale. Write `mounted_on: "
            "EnemySpawn-6806`."
        )
    target = str(target)
    found: list[tuple[dict, dict, dict]] = []
    for level in project.get("levels", []):
        for layer in level.get("layerInstances", []):
            for entity in layer.get("entityInstances", []):
                if entity.get("iid") == target:
                    found.append((level, layer, entity))
    if not found:
        raise SystemExit(
            f"EntityRef target '{target}' is not an entity in this project. A ref "
            f"to a missing iid loads as an unset ref and spawns the referrer alone."
        )
    if len(found) > 1:
        raise SystemExit(f"EntityRef target '{target}' is not unique in this project")
    level, layer, target_entity = found[0]
    _check_allowed_ref(field_def, source, target_entity)
    return {
        "entityIid": target,
        "layerIid": layer.get("iid"),
        "levelIid": level.get("iid"),
        "worldIid": project.get("iid"),
    }


def apply_field_edit(project: dict, entity: dict, field_name: str, new_value) -> None:
    """Set `entity[fieldInstances][field_name].__value` to `new_value`,
    coercing via the entity def's declared type so booleans /
    enumerations / numerics land in the canonical shape the LDtk editor
    expects. The repair pass (`ambition_ldtk_tools.repair`) keeps editor metadata aligned
    for common types, so we only need to write the parser-facing `__value`. Adds the field instance if
    it isn't already present."""
    ent_def = find_entity_def(project, entity.get("__identifier"))
    field_defs = {f["identifier"]: f for f in ent_def.get("fieldDefs", [])}
    if field_name not in field_defs:
        raise SystemExit(
            f"entity '{entity.get('__identifier')}' has no field '{field_name}'. "
            f"Known fields: {sorted(field_defs)}"
        )
    field_def = field_defs[field_name]
    type_str = field_def.get("__type") or field_def.get("type") or "String"
    if type_str == "EntityRef":
        coerced = resolve_entity_ref(
            project, new_value, field_def=field_def, source=entity
        )
    else:
        coerced = coerce_field_value(type_str, new_value)
    instance_payload = make_field_instance(field_def, coerced)
    for fi in entity.setdefault("fieldInstances", []):
        if fi.get("__identifier") == field_name:
            fi.clear()
            fi.update(instance_payload)
            return
    entity["fieldInstances"].append(instance_payload)
