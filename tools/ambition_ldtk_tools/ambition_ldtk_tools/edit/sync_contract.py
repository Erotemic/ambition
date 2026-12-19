"""`def sync-contract`: give a world every field the entity contract rules on.

The contract (`crates/ambition_platformer2d_ldtk/ldtk_entity_contract.json`)
says which fields of each entity kind the game reads. A world whose
definitions lack one cannot have it authored in LDtk: the validator reports
`contract.field_absent_from_defs`, and an author has no box to type into.
This adds each missing field to the entity definitions the world already has
(it never adds an entity kind), typed as a sibling world types it, or, when
no world has it yet, from the contract: a field with `values` is a String, a
`true`/`false` sample a Bool, an integer sample an Int, a decimal one a Float.
A reference field (`entity_ref_target`) is an EntityRef. No placement changes.

    python -m ambition_ldtk_tools def sync-contract <ldtk>... (--dry-run | --in-place)
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

from ambition_ldtk_tools.edit.defs import field_def, repair_and_validate
from ambition_ldtk_tools.ldtk.fields import ensure_entity_ref_fielddef
from ambition_ldtk_tools.validate_rules.entity_contract import entity_contracts

SCALARS = {"String", "Bool", "Int", "Float"}


def _sibling_types(worlds_dir: Path) -> dict[tuple[str, str], tuple[str, object]]:
    """`(entity, field) -> (type, default)` from every world in `worlds_dir`."""
    found: dict[tuple[str, str], tuple[str, object]] = {}
    for path in sorted(worlds_dir.glob("*.ldtk")):
        try:
            defs = json.loads(path.read_text())["defs"]["entities"]
        except (OSError, ValueError, KeyError):
            continue
        for entity in defs:
            for fd in entity.get("fieldDefs") or []:
                kind = fd.get("__type")
                if kind in SCALARS:
                    override = fd.get("defaultOverride") or {}
                    params = override.get("params") or [None]
                    found.setdefault((entity["identifier"], fd["identifier"]), (kind, params[0]))
    return found


def contract_type(field: dict) -> tuple[str, object]:
    """The type (and default) the contract's own words give a field."""
    if field.get("values"):
        return "String", None
    sample = str(field.get("sample", "")).strip().lower()
    if sample in ("true", "false"):
        return "Bool", False
    if re.fullmatch(r"-?\d+", sample):
        return "Int", None
    if re.fullmatch(r"-?\d+\.\d*|-?\.\d+", sample):
        return "Float", None
    return "String", None


def missing(project: dict, contracts: dict) -> list[tuple[str, dict]]:
    """`(entity, contract field)` the world's definitions lack."""
    out = []
    for entity in project["defs"]["entities"]:
        rule = contracts.get(entity["identifier"])
        if not rule:
            continue
        have = {fd["identifier"] for fd in entity.get("fieldDefs") or []}
        out.extend((entity["identifier"], f) for f in rule.get("fields") or [] if f["name"] not in have)
    return out


def sync(project: dict, contracts: dict, siblings: dict) -> list[str]:
    """Add the missing fields to `project`; one line per field added."""
    lines = []
    for identifier, field in missing(project, contracts):
        name = field["name"]
        if field.get("entity_ref_target"):
            ensure_entity_ref_fielddef(project, identifier, name)
            lines.append(f"{identifier}.{name}: EntityRef")
            continue
        kind, default = siblings.get((identifier, name)) or contract_type(field)
        entity = next(e for e in project["defs"]["entities"] if e["identifier"] == identifier)
        raw = None if default is None else str(default).lower() if kind == "Bool" else str(default)
        entity.setdefault("fieldDefs", []).append(field_def(name, kind, raw, project))
        source = "a sibling world" if (identifier, name) in siblings else "the contract"
        lines.append(f"{identifier}.{name}: {kind} (from {source})")
    return lines


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="ambition_ldtk_tools def sync-contract", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ldtk", nargs="+", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--dry-run", action="store_true", help="say what would be added; write nothing")
    mode.add_argument("--in-place", action="store_true")
    parser.add_argument("--no-repair", action="store_true", help="skip the repair and validation pass after writing")
    args = parser.parse_args(argv)
    from ambition_ldtk_tools.editor_format import dump_editor_style

    contracts = entity_contracts()
    status = 0
    for path in args.ldtk:
        project = json.loads(path.read_text())
        lines = sync(project, contracts, _sibling_types(path.parent))
        print(f"{path.name}: {len(lines)} field(s) {'to add' if args.dry_run else 'added'}")
        for line in lines:
            print(f"  {line}")
        if lines and args.in_place:
            path.write_text(dump_editor_style(project))
            if not args.no_repair:
                status |= repair_and_validate(path, None)
    return status


if __name__ == "__main__":
    raise SystemExit(main())
