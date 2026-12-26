"""Add, duplicate, move, resize, set fields on, or delete placed entities.

One entry point for every entity edit. Each takes a target from flags or a
batch spec file, and both forms run the same operation:

    entity move       --level L --iid I --px X Y [--size W H] [--to-level L2] [--snap-to-floor]
    entity set-field  --level L --iid I --set NAME=VALUE ...
    entity add        --level L --identifier T --px X Y [--size W H] [--set NAME=VALUE ...]
    entity duplicate  --level L --iid I [--px X Y] [--set NAME=VALUE ...]
    entity delete     --level L --iid I

    entity <op> SPEC.yaml            # a batch: the spec format is below

`--level` finds the world file. Pass `--ldtk WORLD` only to edit a copy. Without
an iid, select by `--identifier T --field NAME=VALUE`, the same flags
`entity query` filters with. A selector that matches no entity is an error,
and so is one that matches more than one.

The edit writes the file unless you pass `--dry-run` (preview) or
`--output PATH` (write a copy). `--in-place` is accepted and changes nothing.
Every edit prints its semantic diff and the validation findings it
introduces. LDtk's cached fields (`__grid`, `__worldX`, `__worldY`) and editor
metadata are kept as part of the edit, so no repair pass is needed afterwards.

A VALUE is read as JSON when it parses (`true`, `3`, `1.5`, `null`, `[1,2]`)
and as text otherwise. It is then coerced to the field's declared type. An
`EntityRef` field takes the target's iid.

Batch spec (YAML or JSON). The top-level key picks the operation:

    level_id: pirate_smugglers_tunnel
    moves:      [{target: {iid: I}, px: [x, y], size: [w, h], to_level: L2}]
    edits:      [{target: {identifier: T, match: {id: x}}, fields: {name: value}}]
    entities:   [{type: T, px: [x, y], size: [w, h], fields: {name: value}}]
    duplicates: [{target: {iid: I}, px: [x, y], fields: {name: value}}]
    deletes:    [{target: {iid: I}}]

Examples:

    entity query --level pirate_smugglers_tunnel --identifier BreakablePlatform
    entity move --level pirate_smugglers_tunnel --iid BreakablePlatform-901510 --px 980 464
    entity set-field --level pirate_smugglers_tunnel --iid MovingPlatform-901133 --set sweep_dx=400
    entity add --level math_mobius_mine --identifier DamageVolume --px 1012 512 --size 64 64 --set look=circular_saw_math
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from ambition_ldtk_tools.area_authoring import (
    build_entity_instance,
    coerce_field_value,
    make_field_instance,
)
from ambition_ldtk_tools.edit.move import apply_move, grid_size_of, move_to_level
from ambition_ldtk_tools.edit.postprocess import finish_prepared_edit
from ambition_ldtk_tools.edit.set_field import apply_field_edit, load_spec, resolve_entity_ref
from ambition_ldtk_tools.ldtk.locate import resolve_ldtk
from ambition_ldtk_tools.ldtk.transaction import LdtkTransaction
from ambition_ldtk_tools.ldtk.query import need_entity_def, need_level

SCHEMA = Path(__file__).resolve().parents[2] / "schemas" / "ldtk" / "JSON_SCHEMA.json"

#: The spec key each operation reads.
SPEC_KEY = {"add": "entities", "duplicate": "duplicates", "move": "moves", "set-field": "edits", "delete": "deletes"}


# -- reading flags ----------------------------------------------------------


def parse_value(text: str):
    """A CLI value: JSON when it parses, else the text itself."""
    try:
        return json.loads(text)
    except ValueError:
        return text


def parse_assignments(pairs: list[str], flag: str) -> dict:
    out = {}
    for pair in pairs or []:
        name, sep, value = pair.partition("=")
        if not sep or not name.strip():
            raise SystemExit(f"{flag} expects NAME=VALUE; got {pair!r}")
        out[name.strip()] = parse_value(value.strip())
    return out


def target_from_args(args) -> dict:
    if args.iid:
        return {"iid": args.iid}
    if args.identifier:
        return {"identifier": args.identifier, "match": parse_assignments(args.field, "--field")}
    raise SystemExit("select the entity with --iid IID, or --identifier TYPE [--field NAME=VALUE ...]")


def spec_from_args(op: str, args) -> dict:
    """The one-item batch spec the flags describe."""
    fields = parse_assignments(args.set, "--set")
    if op == "add":
        if not args.identifier or args.px is None:
            raise SystemExit("entity add needs --identifier TYPE and --px X Y")
        item = {"type": args.identifier, "px": args.px, "fields": fields}
        if args.size:
            item["size"] = args.size
    elif op == "duplicate":
        item = {"target": target_from_args(args), "fields": fields}
        if args.px is not None:
            item["px"] = args.px
    elif op == "move":
        if args.px is None and args.size is None and not args.snap_to_floor:
            raise SystemExit("entity move needs --px X Y, --size W H, or --snap-to-floor")
        item = {"target": target_from_args(args), "px": args.px, "size": args.size}
        if args.to_level:
            item["to_level"] = args.to_level
        if args.snap_to_floor:
            item["snap_to_floor"] = {"prefer_y": args.prefer_y}
    elif op == "set-field":
        if not fields:
            raise SystemExit("entity set-field needs at least one --set NAME=VALUE")
        item = {"target": target_from_args(args), "fields": fields}
    else:
        item = {"target": target_from_args(args)}
    return {"level_id": args.level, SPEC_KEY[op]: [item]}


# -- selecting --------------------------------------------------------------


def _field_value(entity: dict, name: str):
    for fi in entity.get("fieldInstances", []):
        if fi.get("__identifier") == name:
            return fi.get("__value")
    return None


def entity_layers(level: dict) -> list[dict]:
    return [li for li in level.get("layerInstances") or [] if li.get("__type") == "Entities"]


def select(level: dict, target: dict, *, many: bool = False) -> list[tuple[dict, dict]]:
    """`(layer, entity)` for each entity of `level` that `target` names.

    `target` is `{iid}` or `{identifier, match: {field: value}}`. Matching no
    entity is an error, and so is matching several unless `many`."""
    found = [(li, e) for li in entity_layers(level) for e in li.get("entityInstances") or []]
    where = f"level {level.get('identifier')!r}"
    if target.get("iid") is not None:
        hits = [(li, e) for li, e in found if e.get("iid") == target["iid"]]
        if not hits:
            raise SystemExit(f"no entity {target['iid']!r} in {where}; list them with `entity query --level {level.get('identifier')}`")
        return hits
    identifier = target.get("identifier")
    if identifier is None:
        raise SystemExit("a target needs `iid`, or `identifier` with an optional `match`")
    match = target.get("match") or {}
    hits = [
        (li, e)
        for li, e in found
        if e.get("__identifier") == identifier
        and all(_field_value(e, name) == value or str(_field_value(e, name)) == str(value) for name, value in match.items())
    ]
    if not hits:
        raise SystemExit(f"no {identifier} matching {match} in {where}")
    if len(hits) > 1 and not many:
        listing = ", ".join(f"{e['iid']} at {e.get('px')}" for _, e in hits)
        raise SystemExit(f"{identifier} {match or ''} matches {len(hits)} entities in {where}: {listing}. Pick one with --iid.")
    return hits


def placement_layer(project: dict, level: dict, identifier: str) -> dict:
    """The Entities layer of `level` the LDtk editor would place `identifier` on."""
    from ambition_ldtk_tools.vocabulary import _placeable_layers

    allowed = _placeable_layers(project, need_entity_def(project, identifier))
    for name in allowed:
        for li in entity_layers(level):
            if li.get("__identifier") == name:
                return li
    raise SystemExit(f"level {level.get('identifier')!r} has no layer that accepts {identifier} (it goes on {allowed})")


# -- operations -------------------------------------------------------------


def _resolve_refs(project: dict, instance: dict, fields: dict) -> None:
    """Rewrite each EntityRef field the spec named from a bare iid into LDtk's ref."""
    defs = {f["identifier"]: f for f in need_entity_def(project, instance["__identifier"]).get("fieldDefs", [])}
    for fi in instance["fieldInstances"]:
        name = fi["__identifier"]
        if name in fields and fi.get("__type") == "EntityRef":
            fi["__value"] = resolve_entity_ref(project, fields[name], field_def=defs[name], source=instance)


def _fill_defaults(project: dict, instance: dict) -> None:
    """Give `instance` every field its definition declares, as the LDtk editor
    does when it places an entity: the default override, else null (false for a
    Bool, which may not be null)."""
    from ambition_ldtk_tools.vocabulary import _default_of

    have = {fi["__identifier"] for fi in instance["fieldInstances"]}
    for field_def in need_entity_def(project, instance["__identifier"]).get("fieldDefs", []):
        if field_def["identifier"] in have:
            continue
        kind = field_def.get("__type") or "String"
        value = _default_of(field_def)
        if kind == "Bool" and value is None:
            value = False
        if value is not None and kind in {"String", "Bool", "Int", "Float"}:
            value = coerce_field_value(kind, value)
        instance["fieldInstances"].append(make_field_instance(field_def, value))


def add_entity(project: dict, level: dict, item: dict) -> str:
    fields = dict(item.get("fields") or {})
    refs = {k: v for k, v in fields.items() if isinstance(v, str)}
    instance = build_entity_instance(
        project, item, grid_size_of(project, level), int(level.get("worldX", 0)), int(level.get("worldY", 0)),
    )
    _resolve_refs(project, instance, refs)
    _fill_defaults(project, instance)
    layer = placement_layer(project, level, instance["__identifier"])
    layer.setdefault("entityInstances", []).append(instance)
    return f"added {instance['__identifier']} {instance['iid']} at {instance['px']} {instance['width']}x{instance['height']} on {layer['__identifier']}"


def duplicate_entity(project: dict, level: dict, item: dict) -> str:
    (_, source), = select(level, item.get("target") or {})
    fields = {fi["__identifier"]: fi.get("__value") for fi in source.get("fieldInstances", [])}
    # A ref is copied as the target's iid, which `add_entity` resolves again.
    fields = {k: (v.get("entityIid") if isinstance(v, dict) and "entityIid" in v else v) for k, v in fields.items()}
    overrides = dict(item.get("fields") or {})
    if fields.get("id") and "id" not in overrides:
        raise SystemExit(f"{source['iid']} has id={fields['id']!r}, which keys saves and links; give the copy its own: --set id=NEW")
    fields.update(overrides)
    px = item.get("px") or [source["px"][0] + source["width"], source["px"][1]]
    spec = {"type": source["__identifier"], "px": px, "size": [source["width"], source["height"]], "fields": fields}
    return add_entity(project, level, spec).replace("added", f"duplicated {source['iid']} as", 1)


def move_entity(project: dict, level: dict, item: dict) -> str:
    (layer, entity), = select(level, item.get("target") or {})
    destination = need_level(project, item["to_level"]) if item.get("to_level") else level
    old = (list(entity.get("px") or []), entity.get("width"), entity.get("height"))
    px = item.get("px") or entity.get("px")
    rests = ""
    if item.get("snap_to_floor") is not None:
        # Drop the box until its bottom rests on the first Solid or OneWayUp
        # row under its x-span (the floor doors find with snap_to_surface).
        from ambition_ldtk_tools.area_authoring import snap_entity_to_surface

        w, h = item.get("size") or (entity.get("width"), entity.get("height"))
        x, y, kind = snap_entity_to_surface(
            project, destination["identifier"], int(px[0]), int(w), int(h), prefer_y=item["snap_to_floor"].get("prefer_y"),
        )
        px, rests = [x, y], f" (rests on {kind})"
    apply_move(
        entity, px, item.get("size"), grid_size_of(project, destination),
        int(destination.get("worldX", 0)), int(destination.get("worldY", 0)),
    )
    if destination is not level:
        move_to_level(project, layer, entity, destination)
    return (
        f"moved {entity['__identifier']} {entity['iid']}: {old[0]} {old[1]}x{old[2]} -> "
        f"{entity['px']} {entity.get('width')}x{entity.get('height')}"
        + (f" in {destination['identifier']}" if destination is not level else "")
        + rests
    )


def set_fields(project: dict, level: dict, item: dict) -> str:
    fields = item.get("fields") or {}
    if not fields:
        raise SystemExit("an edit needs at least one field")
    (_, entity), = select(level, item.get("target") or {})
    for name, value in fields.items():
        apply_field_edit(project, entity, name, value)
    return f"set {entity['__identifier']} {entity['iid']}: " + ", ".join(f"{k}={v!r}" for k, v in fields.items())


def delete_entities(project: dict, level: dict, item: dict, *, many: bool = False) -> list[str]:
    out = []
    for layer, entity in select(level, item.get("target") or {}, many=many):
        layer["entityInstances"].remove(entity)
        out.append(f"deleted {entity['__identifier']} {entity['iid']} at {entity.get('px')}")
    return out


def apply_spec(project: dict, op: str, spec: dict, *, many: bool = False) -> list[str]:
    """Apply a batch spec's items for `op` to `project`; one line per change."""
    if not isinstance(spec, dict) or "level_id" not in spec or SPEC_KEY[op] not in spec:
        raise SystemExit(f"an `entity {op}` spec is a mapping with `level_id` and `{SPEC_KEY[op]}`")
    level = need_level(project, spec["level_id"])
    lines: list[str] = []
    for item in spec[SPEC_KEY[op]] or []:
        if op == "add":
            lines.append(add_entity(project, level, item))
        elif op == "duplicate":
            lines.append(duplicate_entity(project, level, item))
        elif op == "move":
            lines.append(move_entity(project, level, item))
        elif op == "set-field":
            lines.append(set_fields(project, level, item))
        else:
            lines.extend(delete_entities(project, level, item, many=many))
    return lines


# -- command ----------------------------------------------------------------


def add_write_args(parser: argparse.ArgumentParser) -> None:
    """The flags every LDtk edit shares: which world, and whether to write it."""
    parser.add_argument("--ldtk", type=Path, help="world file; default: the one holding --level")
    parser.add_argument("--dry-run", action="store_true", help="print the change, write nothing")
    parser.add_argument("--output", type=Path, help="write the edited world here instead")
    parser.add_argument("--in-place", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--backup", action="store_true", help="keep WORLD.ldtk.bak")
    parser.add_argument("--no-validate", "--no-repair", dest="no_validate", action="store_true",
                        help="skip validation (generators that validate once at the end)")
    parser.add_argument("--schema", type=Path, default=SCHEMA, help=argparse.SUPPRESS)


def build_parser(op: str) -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog=f"ambition_ldtk_tools entity {op}",
        description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument("spec", type=Path, nargs="?", help="batch spec (YAML/JSON); omit to use flags")
    parser.add_argument("--level", help="the room (level identifier)")
    parser.add_argument("--iid", help="the entity's iid (from `entity query`)")
    parser.add_argument("--identifier", "--type", dest="identifier", help="entity type, e.g. DamageVolume")
    parser.add_argument("--field", "--match", dest="field", action="append", default=[], metavar="NAME=VALUE",
                        help="select by field value (repeatable)")
    if op in {"add", "duplicate", "set-field"}:
        parser.add_argument("--set", action="append", default=[], metavar="NAME=VALUE", help="field value to write (repeatable)")
    else:
        parser.set_defaults(set=[])
    if op in {"add", "duplicate", "move"}:
        parser.add_argument("--px", type=int, nargs=2, metavar=("X", "Y"), help="top-left, level pixels")
    else:
        parser.set_defaults(px=None)
    if op in {"add", "move"}:
        parser.add_argument("--size", type=int, nargs=2, metavar=("W", "H"))
    else:
        parser.set_defaults(size=None)
    parser.set_defaults(to_level=None, all_matching=False)
    parser.set_defaults(snap_to_floor=False, prefer_y=None)
    if op == "move":
        parser.add_argument("--to-level", help="move into another level of the same world (px in its pixels)")
        parser.add_argument("--snap-to-floor", action="store_true",
                            help="then drop it onto the Solid or OneWayUp surface under it (x from --px, else its own)")
        parser.add_argument("--prefer-y", type=int, help="with --snap-to-floor: the surface nearest this y")
    if op == "delete":
        parser.add_argument("--all-matching", action="store_true", help="delete every entity the selector matches")
    add_write_args(parser)
    return parser


def main(op: str, argv=None) -> int:
    args = build_parser(op).parse_args(argv)
    if args.spec is not None:
        spec = load_spec(args.spec)
        level_id = spec.get("level_id") if isinstance(spec, dict) else None
    else:
        if not args.level:
            raise SystemExit(f"name the room: entity {op} --level LEVEL ... (or pass a batch spec)")
        spec = spec_from_args(op, args)
        level_id = args.level
    ldtk = resolve_ldtk(args.ldtk, level_id)
    tx = LdtkTransaction(ldtk, dry_run=args.dry_run, in_place=args.output is None, output=args.output, backup=args.backup)
    lines = apply_spec(tx.project, op, spec, many=args.all_matching)
    for line in lines:
        print(line)
    from ambition_ldtk_tools.generated_record import edit_note

    note = edit_note(ldtk, level_id)
    code = finish_prepared_edit(tx, validate=not args.no_validate, schema=args.schema)
    if note:
        print(note)
    return code
