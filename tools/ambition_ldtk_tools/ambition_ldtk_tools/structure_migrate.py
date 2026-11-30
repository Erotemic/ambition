"""Rebuild a structure prop of an LDtk-owned room as cells of the room.

    python -m ambition_ldtk_tools.structure_migrate --ldtk WORLD --kind KIND [--level ID] [--no-rails] [--dry-run]

Each `Prop` of `KIND` (in level `ID`, or in each level) is taken out, and the
one-way walks in its box get posts, braces and railings on the `Structure`
IntGrid layer (`area.structure.derive_supports`). A generated room is
changed in its generator instead: there, a `Supports` box in the area spec
does the same at `area create`. The file is repaired and validated after.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

from ambition_ldtk_tools import area_authoring as aa
from ambition_ldtk_tools.area.structure import derive_supports


def _layer(level: dict, identifier: str) -> dict | None:
    return next((lyr for lyr in level.get("layerInstances", []) if lyr.get("__identifier") == identifier), None)


def migrate(project: dict, kind: str, level_id: str | None, rails: bool) -> list[str]:
    aa.ensure_structure_layer_def(project)
    done = []
    for level in project["levels"]:
        if level_id and level["identifier"] != level_id:
            continue
        collision, climbable, structure = (_layer(level, name) for name in ("Collision", "Climbable", "Structure"))
        if collision is None or structure is None:
            continue
        c_wid, c_hei, grid = collision["__cWid"], collision["__cHei"], collision["__gridSize"]
        for layer in level.get("layerInstances", []):
            keep = []
            for entity in layer.get("entityInstances", []):
                fields = {f["__identifier"]: f["__value"] for f in entity.get("fieldInstances", [])}
                if entity["__identifier"] != "Prop" or fields.get("kind") != kind:
                    keep.append(entity)
                    continue
                box = (entity["px"][0], entity["px"][1], entity["width"], entity["height"])
                cells = derive_supports(collision["intGridCsv"], climbable["intGridCsv"] if climbable else None,
                                        c_wid, c_hei, box, rails=rails, grid=grid)
                aa.paint_climbable_layer(structure["intGridCsv"], c_wid, c_hei, grid, cells,
                                         aa.STRUCTURE_INTGRID_VALUES, "structure")
                done.append(f"{level['identifier']}: {kind} at {box} -> {len(cells)} pieces")
            layer["entityInstances"] = keep
    return done


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="ambition_ldtk_tools.structure_migrate", description=__doc__.split("\n", 1)[0])
    parser.add_argument("--ldtk", type=Path, required=True)
    parser.add_argument("--kind", required=True, action="append")
    parser.add_argument("--level")
    parser.add_argument("--no-rails", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    project = aa.load_project(args.ldtk)
    done = []
    for kind in args.kind:
        done += migrate(project, kind, args.level, not args.no_rails)
    print("\n".join(done) or "no placements")
    if args.dry_run or not done:
        return 0 if done else 1
    aa.write_project(args.ldtk, project)
    for module in ("ambition_ldtk_tools.repair", "ambition_ldtk_tools.validate"):
        extra = ["--in-place"] if module.endswith("repair") else []
        code = subprocess.call([sys.executable, "-m", module, str(args.ldtk), *extra])
        if code:
            return code
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
