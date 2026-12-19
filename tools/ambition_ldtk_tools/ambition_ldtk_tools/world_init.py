#!/usr/bin/env python3
"""Make an empty LDtk world with the definitions of a source world.

For a room move, select the source that holds the rooms. This keeps the
definition UIDs and field types that the placements use. Select a separate
UID range for new levels and entities.

Usage:

    python -m ambition_ldtk_tools world init \\
        game/ambition_content/assets/worlds/fantasy.ldtk \\
        --identifier ambition-intro-world

The optional `--source` flag points at a different defs donor (defaults
to sandbox.ldtk). The optional `--uid-offset` controls the buffer applied
to nextUid (default 100000 above the donor's own counter).

A generator that rebuilds its whole world on every run passes `--uid-base`
instead: the new file's counter starts at that fixed value, a range no other
world file spends. With an offset the counter follows the donor's, which
grows with every sandbox edit, so each rebuild renumbered every iid of the
world (an unnamed placement's id with it) and every auto-rule uid its
painted tiles name: `sanic_darkness.ldtk` rebuilt after the sandbox grew
by 3,270 uids rewrote all 95,523 of its tile lines.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

DEFAULT_SOURCE = Path("game/ambition_content/assets/worlds/sandbox.ldtk")
DEFAULT_UID_OFFSET = 100_000


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        prog="ambition_ldtk_tools world init",
        description=__doc__.splitlines()[0],
    )
    ap.add_argument(
        "target",
        type=Path,
        help="Path to the new .ldtk file to scaffold (must not exist)",
    )
    ap.add_argument(
        "--source",
        type=Path,
        default=DEFAULT_SOURCE,
        help=f"Defs donor LDtk file (default: {DEFAULT_SOURCE})",
    )
    ap.add_argument(
        "--identifier",
        type=str,
        default=None,
        help=(
            "Project iid for the new world (default: derived from target "
            "filename, e.g. fantasy.ldtk → 'ambition-fantasy-world')"
        ),
    )
    ap.add_argument(
        "--uid-offset",
        type=int,
        default=DEFAULT_UID_OFFSET,
        help=(
            "Bump the new file's nextUid by this much above the source's "
            f"nextUid so iids don't collide on merge (default {DEFAULT_UID_OFFSET})"
        ),
    )
    ap.add_argument(
        "--uid-base",
        type=int,
        default=None,
        help=(
            "Start the new file's nextUid at exactly this value, whatever the "
            "source's counter is (a world rebuilt whole keeps its uids); it "
            "must be above the source's nextUid. Overrides --uid-offset."
        ),
    )
    ap.add_argument(
        "--force",
        action="store_true",
        help="Overwrite the target file if it already exists",
    )
    args = ap.parse_args(argv)

    target: Path = args.target
    source: Path = args.source

    if target.exists() and not args.force:
        return _fail(f"target {target} already exists; pass --force to overwrite")
    if not source.exists():
        return _fail(f"source defs file {source} not found")

    source_project = json.loads(source.read_text())

    iid = args.identifier or default_world_iid(target)
    source_next_uid = int(source_project.get("nextUid", 1))
    if args.uid_base is not None:
        if args.uid_base <= source_next_uid:
            return _fail(f"--uid-base {args.uid_base} is not above the source's nextUid {source_next_uid}")
        new_next_uid = int(args.uid_base)
    else:
        new_next_uid = source_next_uid + int(args.uid_offset)

    new_project = empty_project(source_project, iid, new_next_uid)

    # Write via the editor-style serializer so the LDtk GUI can open
    # the result without re-saving. Falls back to `json.dumps` if the
    # serializer isn't importable (the in-place tool is colocated, so
    # this branch is just a guardrail).
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        from ambition_ldtk_tools.editor_format import dump_editor_style

        target.write_text(dump_editor_style(new_project))
    except ImportError:
        target.write_text(json.dumps(new_project, indent="\t"))

    print(
        f"wrote {target} (iid={iid}, defs from {source}, "
        f"nextUid={new_next_uid}"
        + (f" = {source_next_uid} + {args.uid_offset})" if args.uid_base is None else ", the fixed base)")
    )
    print(
        f"next: author levels via "
        f"`python -m ambition_ldtk_tools area create <spec.yaml> --ldtk {target}`"
    )
    return 0


def empty_project(source_project: dict, iid: str, new_next_uid: int) -> dict:
    """Build a world with the source definitions before any files change."""
    # Clone the project shell. Top-level fields are mostly editor metadata —
    # we copy verbatim and then override the few that must differ from the
    # source (iid, levels, toc, nextUid).
    new_project = {
        "__header__": dict(source_project.get("__header__", {})),
        "iid": iid,
        "jsonVersion": source_project.get("jsonVersion", "1.5.3"),
        "appBuildId": source_project.get("appBuildId", 473703),
        "nextUid": new_next_uid,
        "identifierStyle": source_project.get("identifierStyle", "Free"),
        "toc": [],
        "worldLayout": source_project.get("worldLayout", "Free"),
        "worldGridWidth": source_project.get("worldGridWidth", 256),
        "worldGridHeight": source_project.get("worldGridHeight", 256),
        "defaultLevelWidth": source_project.get("defaultLevelWidth", 1900),
        "defaultLevelHeight": source_project.get("defaultLevelHeight", 1024),
        "defaultPivotX": source_project.get("defaultPivotX", 0),
        "defaultPivotY": source_project.get("defaultPivotY", 0),
        "defaultGridSize": source_project.get("defaultGridSize", 16),
        "defaultEntityWidth": source_project.get("defaultEntityWidth", 32),
        "defaultEntityHeight": source_project.get("defaultEntityHeight", 32),
        "bgColor": source_project.get("bgColor", "#20242F"),
        "defaultLevelBgColor": source_project.get("defaultLevelBgColor", "#20242F"),
        "minifyJson": False,
        "externalLevels": False,
        "exportTiled": False,
        "simplifiedExport": False,
        "imageExportMode": source_project.get("imageExportMode", "None"),
        "exportLevelBg": True,
        "pngFilePattern": None,
        "backupOnSave": False,
        "backupLimit": 10,
        "backupRelPath": None,
        "levelNamePattern": source_project.get("levelNamePattern", "Level_%idx"),
        "tutorialDesc": None,
        "customCommands": [],
        "flags": list(source_project.get("flags", ["IgnoreBackupSuggest"])),
        "defs": json.loads(json.dumps(source_project.get("defs", {}))),
        # `worlds` is the modern LDtk multi-world container (unused
        # by Ambition today). Mirror the source's shape if present
        # so the LDtk GUI doesn't complain.
        "worlds": list(source_project.get("worlds", [])),
        "levels": [],
        # Tilesets / enums are part of defs in modern LDtk; not
        # required at top level. Mirror only if the source has them
        # at the top level (very old LDtk projects do).
    }

    # Some sources have additional opaque top-level keys (e.g.
    # `pngFilePattern`, schema-only fields). Copy any key we haven't
    # already populated so the new file round-trips cleanly.
    for key, value in source_project.items():
        if key in new_project:
            continue
        if key == "levels":
            continue
        new_project[key] = json.loads(json.dumps(value))

    return new_project


def default_world_iid(target: Path) -> str:
    # fantasy.ldtk → ambition-fantasy-world; town.ldtk → ambition-town-world.
    stem = target.stem.lower().replace("_", "-").strip("-") or "extra"
    return f"ambition-{stem}-world"


def _fail(msg: str) -> int:
    print(f"error: {msg}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
