"""Put a game's object templates in a map, so that an author picks one.

    python -m ambition_ldtk_tools def object-templates MAP.ldtk \\
        --templates data/object_templates.ron --in-place

The map gets the entity `Object`. Its field `template` is a list of the names.
Run it again when the file has a new name. What the file means is in
`docs/sdk/object-templates.md`.
"""

from __future__ import annotations

import argparse
from pathlib import Path
from typing import Any

from ambition_ldtk_tools.edit.defs import build_entity_def, ensure_enum_def, field_def
from ambition_ldtk_tools.edit.room_spec import _ron_load
from ambition_ldtk_tools.ldtk.transaction import LdtkTransaction

ENTITY = "Object"
ENUM = "ObjectTemplate"
FIELDS = [
    {"name": "id", "type": "String", "doc": "The id of this object. A part has the id `<id>/<part>`, which the save knows it by."},
    {"name": "template", "type": "Enum", "enum": ENUM, "doc": "What it places: a row of the game's `object_templates` file."},
    {"name": "params", "type": "String", "doc": "What differs from the defaults: `price=5; look=gate`."},
    {"name": "flip_x", "type": "Bool", "doc": "Mirror the places of the parts, left to right."},
    {"name": "slots", "type": "EntityRef", "doc": "The things of the room that the template asks for, in its order."},
]


def _field(project: dict[str, Any], spec: dict[str, Any], names: list[str]) -> dict[str, Any]:
    refs = spec["type"] == "EntityRef"
    made = field_def(spec["name"], "String" if refs else spec["type"], None, project, None if refs else {**spec, "values": names})
    made["doc"] = spec["doc"]
    if refs:
        made.update(__type="Array<EntityRef>", type="F_EntityRef", isArray=True, canBeNull=False)
    return made


def put_object_entity(project: dict[str, Any], names: list[str]) -> list[str]:
    """Give the map the entity `Object` with these template names. What changed."""
    entities = project["defs"]["entities"]
    entity = next((entity for entity in entities if entity["identifier"] == ENTITY), None)
    changes = []
    if entity is None:
        entity = build_entity_def({
            "identifier": ENTITY, "width": 64, "height": 64, "color": "#7FD4C1",
            "docs": "A named group of things (`object_templates`).", "fields": [],
        }, project)
        entities.append(entity)
        changes.append(f"added the entity `{ENTITY}`")
    enum = next((enum for enum in project["defs"].get("enums") or [] if enum["identifier"] == ENUM), None)
    if [value["id"] for value in (enum or {}).get("values", [])] != names:
        ensure_enum_def(project, ENUM, names)
        changes.append(f"`{ENTITY}.template` is one of {', '.join(names)}")
    known = {field["identifier"] for field in entity["fieldDefs"]}
    for spec in FIELDS:
        if spec["name"] not in known:
            entity["fieldDefs"].append(_field(project, spec, names))
            changes.append(f"added the field `{ENTITY}.{spec['name']}`")
    return changes


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="ambition_ldtk_tools def object-templates", description=__doc__.splitlines()[0])
    ap.add_argument("ldtk", type=Path)
    ap.add_argument("--templates", type=Path, required=True, help="the `object_templates` file of the game")
    ap.add_argument("--in-place", action="store_true")
    ap.add_argument("--output", type=Path)
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args(argv)
    names = sorted(_ron_load(args.templates.read_text()))
    if not names:
        ap.error(f"{args.templates} has no template")
    tx = LdtkTransaction(args.ldtk, dry_run=args.dry_run, in_place=args.in_place, output=args.output)
    tx.require_write_target()
    for change in put_object_entity(tx.project, names):
        print(change)
    tx.finish(noop_message="the map has these templates", write_message="wrote {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
