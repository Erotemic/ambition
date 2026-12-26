#!/usr/bin/env python3
"""Move whole levels (rooms) from one LDtk world file to another.

Jon (2026-10-29): "I want to make it such that the ldtk files are broken up by
the dimension they corresponds to in the game." One world file is one
dimension (`worlds.ron`), and the rooms of every file join one room set, so a
room keeps its identifier, its entity iids (save keys and encounter ids name
them) and every `LoadingZone` that leads to it by room id, wherever it lives.

Generator records, overrides and scenery move with each room.

The move refuses, and writes nothing, when:

- a level is not in the source, or is in the target already;
- an `EntityRef` would cross the two files (from a moved level to an entity
  that stays, or from a level that stays to an entity that moves): a reference
  resolves only inside its own file;
- a layer or tileset def that a moved level uses is not the same in the
  target's defs (its uid, and all of it: IntGrid values, auto-layer rules):
  the level would mean something else there;
- an entity def it uses is not in the target, or names a field there by
  another type, or lacks a field one of its placements sets. Defs drift
  between world files (a field removed and added again gets a new uid), so
  an entity's fields are matched by NAME, and each moved placement's field
  is given the target's uid for it.

What it rewrites in each moved level: its `uid` (and its layers' `levelId`),
minted from the target's counter, so the two files never spend one uid; and the
`worldIid` of each of its references, which names the file it is in. The
target's `nextUid` stays one past what it uses.

Usage:

    ambition_ldtk_tools world move-levels <source.ldtk> <target.ldtk> \\
        --level primeval_trailhead --level primeval_run ...  [--prefix primeval_]
        [--init --identifier ambition-dinosaur-world --uid-base 600000]

Use `--init --uid-base N` to copy the source definitions to a new world.
Validate both files in the pack after you register the new world.
"""

from __future__ import annotations

import argparse
import copy
import sys
from collections.abc import Callable
from contextlib import ExitStack
from pathlib import Path

from ambition_ldtk_tools import generated_record, room_overrides
from ambition_ldtk_tools.ldtk import scenery_file
from ambition_ldtk_tools.ldtk.io import load_project, write_project
from ambition_ldtk_tools.ldtk.transaction import edit_lock, _FileVersion


def _levels(project: dict) -> list[dict]:
    return project.setdefault("levels", [])


def _refs(level: dict):
    """Every EntityRef value in a level's entities, with its owner."""
    for layer in level.get("layerInstances") or []:
        for entity in layer.get("entityInstances", []):
            for field in entity.get("fieldInstances", []):
                value = field.get("__value")
                for item in value if isinstance(value, list) else [value]:
                    if isinstance(item, dict) and "entityIid" in item:
                        yield entity, field, item


def _entity_iids(level: dict) -> set[str]:
    return {e["iid"] for layer in level.get("layerInstances") or [] for e in layer.get("entityInstances", [])}


def _placements(layer: dict):
    """Only LDtk placements have definition UIDs. The writer separates scenery cards."""
    return (e for e in layer.get("entityInstances", []) if e["__identifier"] != scenery_file.IDENTIFIER)


def _def_uids(level: dict) -> set[tuple[str, int, str]]:
    """The defs a level uses: (kind, uid, identifier)."""
    used = set()
    for layer in level.get("layerInstances") or []:
        used.add(("layer", layer["layerDefUid"], layer["__identifier"]))
        if layer.get("__tilesetDefUid") is not None:
            used.add(("tileset", layer["__tilesetDefUid"], ""))
        for entity in _placements(layer):
            used.add(("entity", entity["defUid"], entity["__identifier"]))
    return used


def _defs_index(project: dict) -> dict[tuple[str, int], dict]:
    defs = project.get("defs", {})
    index = {("layer", d["uid"]): d for d in defs.get("layers", [])}
    index.update({("entity", d["uid"]): d for d in defs.get("entities", [])})
    index.update({("tileset", d["uid"]): d for d in defs.get("tilesets", [])})
    return index


def _entity_fields(entity_def: dict | None) -> dict[str, dict]:
    """An entity def's fields by name."""
    return {f["identifier"]: f for f in (entity_def or {}).get("fieldDefs", [])}


def plan(source: dict, target: dict, names: list[str]) -> list[str]:
    """Why the move cannot be made (empty: it can)."""
    problems = []
    by_name = {level["identifier"]: level for level in _levels(source)}
    in_target = {level["identifier"] for level in _levels(target)}
    moving = []
    for name in names:
        if name not in by_name:
            problems.append(f"level '{name}' is not in the source")
        elif name in in_target:
            problems.append(f"level '{name}' is in the target already")
        else:
            moving.append(by_name[name])
    moved_iids = set().union(*(_entity_iids(level) for level in moving)) if moving else set()
    for level in _levels(source):
        moves = level["identifier"] in names
        for entity, field, ref in _refs(level):
            if moves != (ref["entityIid"] in moved_iids):
                where = "moves" if moves else "stays"
                problems.append(f"{level['identifier']} ({where}): {entity['__identifier']}.{field['__identifier']} "
                                f"refers to {ref['entityIid']} across the two files")
    source_defs, target_defs = _defs_index(source), _defs_index(target)
    level_fields = {f["identifier"]: f for f in target.get("defs", {}).get("levelFields", [])}
    for level in moving:
        for field in level.get("fieldInstances") or []:
            there = level_fields.get(field["__identifier"])
            if (there is None or there["__type"] != field["__type"]) and field.get("__value") not in (None, "", []):
                problems.append(f"{level['identifier']}: the target has no room field {field['__identifier']} "
                                f"({field['__type']}), and the room sets it to {field['__value']!r}")
        for kind, uid, identifier in sorted(_def_uids(level)):
            have = target_defs.get((kind, uid))
            if have is None or (identifier and have.get("identifier") != identifier):
                problems.append(f"{level['identifier']}: the target has no {kind} def {uid} ({identifier or '?'})")
            elif kind != "entity" and have != source_defs.get((kind, uid)):
                problems.append(f"{level['identifier']}: the target's {kind} def {uid} ({have.get('identifier')}) is not the source's")
        for entity in (e for layer in level.get("layerInstances") or [] for e in _placements(layer)):
            fields = _entity_fields(target_defs.get(("entity", entity["defUid"])))
            for field in entity.get("fieldInstances", []):
                there = fields.get(field["__identifier"])
                if there is None or there["__type"] != field["__type"]:
                    problems.append(f"{level['identifier']}: the target's {entity['__identifier']} has no field "
                                    f"{field['__identifier']} ({field['__type']})")
    return problems


def move(source: dict, target: dict, names: list[str], offset: tuple[int, int] = (0, 0)) -> list[str]:
    """Move the levels `names` (all checked by `plan`) from `source` into
    `target`, each `offset` (world px) from where it was: a file laid out
    on its own may have rooms where the target has its own. They move as
    one, so the rooms that touched still touch. Returns a line for each."""
    out = []
    moving = [level for level in _levels(source) if level["identifier"] in names]
    source["levels"] = [level for level in _levels(source) if level["identifier"] not in names]
    for world in source.get("worlds", []) or []:
        if "levels" in world:
            world["levels"] = [level for level in world["levels"] if level["identifier"] not in names]
    for level in moving:
        level = copy.deepcopy(level)
        uid = int(target["nextUid"])
        target["nextUid"] = uid + 1
        old = level["uid"]
        level["uid"] = uid
        for layer in level.get("layerInstances") or []:
            layer["levelId"] = uid
        for _entity, _field, ref in _refs(level):
            ref["worldIid"] = target["iid"]
        # Each field of a placement by the target's uid for it (`plan`
        # matched them by name).
        target_defs = _defs_index(target)
        for layer in level.get("layerInstances") or []:
            for entity in _placements(layer):
                fields = _entity_fields(target_defs.get(("entity", entity["defUid"])))
                for field in entity.get("fieldInstances", []):
                    field["defUid"] = fields[field["__identifier"]]["uid"]
        # The room's own fields too. One the target does not have is empty
        # (`plan` refuses the others).
        level_fields = {f["identifier"]: f["uid"] for f in target.get("defs", {}).get("levelFields", [])}
        level["fieldInstances"] = [field | {"defUid": level_fields[field["__identifier"]]}
                                   for field in level.get("fieldInstances") or [] if field["__identifier"] in level_fields]
        # The neighbours of a level are recomputed in its new file.
        level["__neighbours"] = []
        dx, dy = offset
        level["worldX"] += dx
        level["worldY"] += dy
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances", []):
                if "__worldX" in entity and entity["__worldX"] is not None:
                    entity["__worldX"] += dx
                if "__worldY" in entity and entity["__worldY"] is not None:
                    entity["__worldY"] += dy
        _levels(target).append(level)
        out.append(f"  - moved '{level['identifier']}' (uid {old} -> {uid}, at {level['worldX']},{level['worldY']})")
    return out


def prepare_records(source: Path, target: Path, names: list[str]) -> Callable[[], None]:
    """Keep the generator, its last fingerprint and the edits that must survive a rebuild."""
    before, after = generated_record.load(source), generated_record.load(target)
    edits, destination = room_overrides.load(source), room_overrides.load(target)
    owned = set(names).intersection(before["ldtk_owned"])
    for name in names:
        if name in after["ldtk_owned"] or name in after["generated"] or name in after["generators"] or name in destination:
            raise SystemExit(f"{target} already has authoring records for {name}")
    moved_edits = {name: edits.pop(name) for name in names if name in edits}
    before["ldtk_owned"] = [name for name in before["ldtk_owned"] if name not in owned]
    after["ldtk_owned"].extend(owned)
    changed = bool(owned)
    for key in ("generated", "generators"):
        for name in names:
            if name in before[key]:
                after[key][name] = before[key].pop(name)
                changed = True

    def publish() -> None:
        if moved_edits:
            room_overrides.save(target, destination | moved_edits)
            room_overrides.save(source, edits)
        if changed:
            generated_record.save(target, after)
            generated_record.save(source, before)

    return publish


def commit(source: Path, target: Path, projects: tuple[dict, dict], read: list[_FileVersion],
           publish_records: Callable[[], None]) -> None:
    """Write both worlds and their records, or neither: under the edit locks of
    both, only if no file changed since it was `read`, and with every file put
    back if a write fails."""
    with ExitStack() as locks:
        for path in sorted({Path(source).resolve(), Path(target).resolve()}):
            locks.enter_context(edit_lock(path))
        for version in read:
            version.check()
        try:
            # The target first: a stop here leaves a level twice, never lost.
            write_project(target, projects[1])
            write_project(source, projects[0])
            publish_records()
        except BaseException:
            for version in read:
                if version.contents is None:
                    version.resolved.unlink(missing_ok=True)
                else:
                    version.resolved.write_bytes(version.contents)
            raise


def files_of(world: Path) -> list[_FileVersion]:
    """The files a move can write for `world`, as they are now."""
    return [_FileVersion.capture(path) for path in (
        Path(world), generated_record.record_path(world), room_overrides.path_for(world), scenery_file.path_for(world))]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    parser.add_argument("--level", action="append", default=[], help="a level identifier to move (repeatable)")
    parser.add_argument("--prefix", action="append", default=[], help="move every level whose identifier starts so")
    parser.add_argument("--init", action="store_true", help="make the target first, from the source's defs")
    parser.add_argument("--identifier", default=None, help="with --init: the new world's iid")
    parser.add_argument("--uid-base", type=int, default=None, help="with --init: the new world's first uid")
    parser.add_argument("--offset", default="0,0", help="move the rooms this far in the world (px), as one: DX,DY")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    read = files_of(args.source) + files_of(args.target)
    source = load_project(args.source)
    if args.init:
        if args.target.exists():
            print(f"error: {args.target} exists; drop --init to move into it", file=sys.stderr)
            return 2
        from ambition_ldtk_tools import world_init

        if args.uid_base is None:
            print("error: --init needs --uid-base (a range no other world file spends)", file=sys.stderr)
            return 2
        if args.uid_base <= source.get("nextUid", 1):
            parser.error("--uid-base must exceed the source nextUid")
        iid = args.identifier or world_init.default_world_iid(args.target)
        target = world_init.empty_project(source, iid, args.uid_base)
    else:
        target = load_project(args.target)

    names = list(dict.fromkeys(args.level + [level["identifier"] for level in _levels(source)
                                             if any(level["identifier"].startswith(p) for p in args.prefix)]))
    if not names:
        print("error: name the levels to move (--level / --prefix)", file=sys.stderr)
        return 2
    problems = plan(source, target, names)
    if problems:
        print("refused; nothing written:", file=sys.stderr)
        for line in problems:
            print(f"  {line}", file=sys.stderr)
        return 1
    dx, dy = (int(v) for v in args.offset.split(","))
    taken = [(t["worldX"], t["worldY"], t["worldX"] + t["pxWid"], t["worldY"] + t["pxHei"]) for t in _levels(target)]
    for level in _levels(source):
        if level["identifier"] in names:
            x0, y0 = level["worldX"] + dx, level["worldY"] + dy
            box = (x0, y0, x0 + level["pxWid"], y0 + level["pxHei"])
            if any(box[0] < t[2] and t[0] < box[2] and box[1] < t[3] and t[1] < box[3] for t in taken):
                print(f"refused; nothing written: '{level['identifier']}' would overlap a room of the target (--offset)", file=sys.stderr)
                return 1
    publish_records = prepare_records(args.source, args.target, names)
    for line in move(source, target, names, (dx, dy)):
        print(line)
    if args.dry_run:
        print(f"dry run: {len(names)} level(s) would move")
        return 0
    commit(args.source, args.target, (source, target), read, publish_records)
    print(f"moved {len(names)} level(s) from {args.source} to {args.target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
