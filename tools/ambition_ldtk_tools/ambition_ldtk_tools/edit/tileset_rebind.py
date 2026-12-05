"""Change the path to a tileset image without changing its tile coordinates."""

from __future__ import annotations

import argparse
from pathlib import Path

from ambition_ldtk_tools.edit.ldtk_canonical import iter_levels
from ambition_ldtk_tools.ldtk.paths import path_from_ldtk, png_dimensions
from ambition_ldtk_tools.ldtk.transaction import EditConflict, LdtkTransaction


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="ambition_ldtk_tools tileset rebind", description=__doc__
    )
    parser.add_argument("ldtk", type=Path)
    parser.add_argument("identifier", help="Tileset identifier in the project")
    parser.add_argument("png", help="PNG path relative to the LDtk file")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--dry-run", action="store_true")
    mode.add_argument("--in-place", action="store_true")
    args = parser.parse_args(argv)
    if Path(args.png).is_absolute() or "\\" in args.png or ":" in args.png:
        parser.error("use a relative PNG path with forward slashes")

    tx = LdtkTransaction(
        args.ldtk, dry_run=args.dry_run, in_place=args.in_place, normalize=False
    )
    if tx.project.get("externalLevels"):
        parser.error("this command requires levels stored in the project file")
    tilesets = tx.project.get("defs", {}).get("tilesets", [])
    matches = [row for row in tilesets if row.get("identifier") == args.identifier]
    if len(matches) != 1:
        parser.error(f"expected one tileset named {args.identifier!r}, found {len(matches)}")
    tileset = matches[0]
    if not tileset.get("relPath") or tileset.get("embedAtlas"):
        parser.error("the tileset must already use an external PNG")

    image = path_from_ldtk(args.ldtk, args.png)
    if png_dimensions(image) != (tileset["pxWid"], tileset["pxHei"]):
        parser.error(
            f"{image} must be a readable {tileset['pxWid']}×{tileset['pxHei']} PNG"
        )

    old_path = tileset["relPath"]
    tileset["relPath"] = args.png
    updated = 0
    for _, level, _ in iter_levels(tx.project):
        for layer in level.get("layerInstances") or []:
            current = layer.get("__tilesetRelPath")
            if (
                layer.get("__tilesetDefUid") == tileset["uid"]
                and current is not None
                and current != args.png
            ):
                layer["__tilesetRelPath"] = args.png
                updated += 1
    print(
        f"{args.ldtk.name}: {args.identifier} {old_path!r} to {args.png!r} "
        f"({updated} layer paths updated)"
    )
    try:
        edit = tx.prepare(validate=False)
        if edit is not None and not args.dry_run:
            target = edit.commit()
            if target is not None:
                print(f"wrote {target}")
    except EditConflict as error:
        parser.error(str(error))
    return 0
