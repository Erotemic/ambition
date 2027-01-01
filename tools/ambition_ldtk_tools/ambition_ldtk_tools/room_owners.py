"""Who owns each object in a room, and what changes it.

    room owners --level R [--format text|json]    every object of one room, its owner and its edit route
    room owners --census [--format text|json]      every room: owners per object kind, and unowned objects

A room's objects have one owner each (docs/planning/engine/ldtk-authoring-and-world-tools.md, "One owner for each object"):

* the room's **layout** (size, fields, cells, doors, gameplay entities, props,
  labels, camera zones) belongs to the room's owner: its generator script, or
  LDtk when the room was adopted or never generated (`generated_record.owner`);
* its **scenery cards** belong to its Scene Composer recipe row in
  `room_scenery.json`, or to its generator when cards come from the room spec
  and no row dresses the room;
* its **backdrop** is a room field naming library art (`parallax_theme`) or a
  scenery backdrop that `scenery apply` derives from the room's recipe;
* **editor pictures** (the LDtk background, entity `picture` fields) are
  derived by `editor_pictures`; nobody authors them.

An object with no owner is an error the report names.
"""

from __future__ import annotations

import argparse
import collections
import json
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

from . import generated_record
from .room_model import project as load_project
from .ldtk.locate import resolve_ldtk, world_files

REPO = Path(__file__).resolve().parents[3]
TABLE = REPO / "game" / "ambition_map_assets" / "ambition_content" / "room_scenery.json"
#: Field-only kinds of objects; the rest are entity kinds or IntGrid layers.
DERIVED = "derived by scripts/regen/editor_pictures.sh (not authored)"


@dataclass
class Row:
    object: str      # what it is: "entity NpcSpawn NpcSpawn-1234", "cells Collision", "card hill", ...
    kind: str        # the object kind the A0 table names
    owner: str       # one owner
    edit: str        # the command or file that changes it
    issue: str = ""  # why the edit route is blocked or the owner missing


def _rows_of_table() -> dict[str, dict]:
    doc = json.loads(TABLE.read_text()) if TABLE.is_file() else {}
    rows = doc.get("rooms", doc) if isinstance(doc, dict) else doc
    return {row["room"]: row for row in rows}


def _recipe_reach(table: dict[str, dict]) -> collections.Counter:
    return collections.Counter(row["recipe"] for row in table.values())


def room_owner(ldtk: Path, level_id: str) -> tuple[str, str, str]:
    """`(owner, edit, issue)` of a room's layout."""
    status, generator = generated_record.owner(ldtk, level_id)
    if status == "ldtk-owned" or (status == "unrecorded" and not generator):
        return ("LDtk", f"LDtk editor, or `entity`/`intgrid` commands on {ldtk.name}", "")
    issue = ""
    if status == "HAND-EDITED":
        issue = (f"hand-edited since {generator or 'its generator'} last ran: regeneration refuses until the edit "
                 f"moves into the script or `level ownership adopt {level_id}`")
    elif status == "unrecorded":
        issue = "unrecorded: the next regeneration replaces the room without checking for LDtk edits"
    script = (generator or "(unknown script)").replace("game/ambition_map_assets/ambition_content/", "")
    issue = issue.replace("game/ambition_map_assets/ambition_content/", "")
    return (f"generator {script}", f"edit the script, then `level regenerate {level_id}`", issue)


def owners(ldtk: Path, level: dict, table: dict[str, dict], reach: collections.Counter, project: dict | None = None) -> list[Row]:
    level_id = level["identifier"]
    owner, edit, issue = room_owner(ldtk, level_id)
    rows = [Row(f"room {level_id} (size, fields)", "room", owner, edit, issue)]
    fields = {f["__identifier"]: f.get("__value") for f in level.get("fieldInstances") or []}
    for layer in level.get("layerInstances") or []:
        if layer.get("__type") == "IntGrid" and any(layer.get("intGridCsv") or []):
            rows.append(Row(f"cells {layer['__identifier']}", "cells", owner, edit, issue))
    row = table.get(level_id)
    for layer in level.get("layerInstances") or []:
        for entity in layer.get("entityInstances") or []:
            kind = entity["__identifier"]
            name = f"{kind} {entity.get('iid')}"
            if kind == "SceneryCard":
                card = next((f.get("__value") for f in entity.get("fieldInstances") or [] if f["__identifier"] == "id"), None)
                name = f"card {card or entity.get('iid')}"
                if row:
                    shared = reach[row["recipe"]]
                    note = f" (the recipe dresses {shared} rooms)" if shared > 1 else ""
                    rows.append(Row(name, "card", f"Scene Composer recipe {row['recipe']}{note}",
                                    f"`scene` operations on {row['recipe']}, then `scenery apply --room {level_id}`"))
                elif owner.startswith("generator"):
                    rows.append(Row(name, "card", owner, edit, issue))
                else:
                    rows.append(Row(name, "card", "", "", "no recipe row and no generator: nothing re-makes this card"))
                continue
            rows.append(Row(f"entity {name}", "entity", owner, edit, issue))
            if any(f["__identifier"] == "picture" for f in entity.get("fieldInstances") or []):
                rows.append(Row(f"picture of {name}", "editor picture", DERIVED, "scripts/regen/editor_pictures.sh entities"))
    backdrop = fields.get("backdrop")
    if backdrop and row and backdrop.startswith("scenery_"):
        rows.append(Row(f"backdrop {backdrop}", "backdrop", f"Scene Composer recipe {row['recipe']}",
                        f"the recipe's backdrop, then `scenery apply --room {level_id}`"))
    elif backdrop:
        rows.append(Row(f"backdrop {backdrop}", "backdrop", owner, f"the room field `backdrop` ({edit})", issue))
    if fields.get("parallax_theme"):
        rows.append(Row(f"parallax theme {fields['parallax_theme']}", "backdrop", owner,
                        f"the room field `parallax_theme` ({edit}); its art: the background renderer", issue))
    if level.get("bgRelPath"):
        rows.append(Row("LDtk room picture", "editor picture", DERIVED, "scripts/regen/editor_pictures.sh rooms"))
    return rows


def _print(rows: list[Row]) -> None:
    """The room's own owner and issue once, then one line per object."""
    room = rows[0]
    print(f"{room.object}: owner {room.owner}; edit: {room.edit}")
    if room.issue:
        print(f"! {room.issue}")
    width = max(len(r.object) for r in rows[1:]) if len(rows) > 1 else 0
    for r in rows[1:]:
        same = r.owner == room.owner and r.edit == room.edit
        print(f"  {r.object:<{width}}  " + ("(room owner)" if same else f"{r.owner or 'UNOWNED'}  ->  {r.edit or '-'}"))
        if r.issue and r.issue != room.issue:
            print(f"  {'':<{width}}  ! {r.issue}")


def census(fmt: str) -> int:
    table = _rows_of_table()
    reach = _recipe_reach(table)
    kinds: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    unowned, blocked, rooms = [], collections.Counter(), 0
    for path in world_files():
        project = load_project(path)
        for level in project.get("levels") or []:
            rooms += 1
            for r in owners(path, level, table, reach, project):
                group = "generator" if r.owner.startswith("generator") else "recipe" if r.owner.startswith("Scene Composer") else r.owner or "UNOWNED"
                kinds[r.kind][group] += 1
                if not r.owner:
                    unowned.append(f"{path.stem}/{level['identifier']}: {r.object}: {r.issue}")
                elif r.issue and r.kind == "room":
                    blocked[r.issue.split(" since")[0].split(":")[0]] += 1
    report = {"rooms": rooms, "owners_by_kind": {k: dict(v) for k, v in sorted(kinds.items())},
              "unowned": unowned, "rooms_with_a_blocked_edit_route": dict(blocked)}
    if fmt == "json":
        print(json.dumps(report, indent=1))
    else:
        print(f"{rooms} rooms")
        for kind, counts in report["owners_by_kind"].items():
            print(f"  {kind:<15} " + ", ".join(f"{owner}: {n}" for owner, n in sorted(counts.items(), key=lambda x: -x[1])))
        print(f"unowned objects: {len(unowned)}")
        for line in unowned[:20]:
            print("  " + line)
        for issue, n in blocked.items():
            print(f"rooms whose layout edit route is blocked ({issue}): {n}")
    return 1 if unowned else 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="room owners", description=__doc__.splitlines()[0])
    parser.add_argument("--level", help="the room")
    parser.add_argument("--ldtk", type=Path, help="its world (found from --level when omitted)")
    parser.add_argument("--census", action="store_true", help="every room of every world")
    parser.add_argument("--format", choices=["text", "json"], default="text")
    args = parser.parse_args(argv)
    if args.census:
        return census(args.format)
    ldtk = resolve_ldtk(args.ldtk, args.level)
    project = load_project(ldtk)
    level = next((l for l in project["levels"] if l["identifier"] == args.level), None)
    if level is None:
        raise SystemExit(f"no level {args.level!r} in {ldtk}")
    table = _rows_of_table()
    rows = owners(ldtk, level, table, _recipe_reach(table), project)
    if args.format == "json":
        print(json.dumps([asdict(r) for r in rows], indent=1))
    else:
        _print(rows)
    return 1 if any(not r.owner for r in rows) else 0


if __name__ == "__main__":
    raise SystemExit(main())
