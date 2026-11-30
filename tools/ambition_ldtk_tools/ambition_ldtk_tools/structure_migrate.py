"""Rebuild a structure prop of an LDtk-owned room as cells of the room.

    python -m ambition_ldtk_tools.structure_migrate --ldtk WORLD --kind KIND [--level ID] [--no-rails] [--show-chains] [--dry-run]

Each `Prop` of `KIND` (in level `ID`, or in each level) is taken out, and the
walks in its box get posts, braces and railings on the `Structure` IntGrid
layer (`area.structure.derive_supports`): its one-way and thin solid walks,
and its sloped walks (`SurfaceChain`s). With `--show-chains`, a chain in the
box that the prop drew (`visual: "none"`) is drawn by the room. A generated room is
changed in its generator instead: there, a `Supports` box in the area spec
does the same at `area create`. The file is repaired and validated after.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

from ambition_ldtk_tools import area_authoring as aa
from ambition_ldtk_tools.area.structure import derive_supports, parse_points


def _layer(level: dict, identifier: str) -> dict | None:
    return next((lyr for lyr in level.get("layerInstances", []) if lyr.get("__identifier") == identifier), None)


def _show_chains(level: dict, box: tuple[int, int, int, int]) -> int:
    """Each `SurfaceChain` mostly in `box` with `visual: "none"` is drawn by
    the room from now on (its `visual` is cleared)."""
    bx, _, bw, _ = box
    shown = 0
    for layer in level.get("layerInstances", []):
        for entity in layer.get("entityInstances", []):
            if entity["__identifier"] != "SurfaceChain":
                continue
            fields = {f["__identifier"]: f for f in entity.get("fieldInstances", [])}
            xs = [x for x, _ in parse_points(fields["points"]["__value"])] if "points" in fields else []
            visual = fields.get("visual")
            if not xs or visual is None or visual["__value"] != "none":
                continue
            if min(max(xs), bx + bw) - max(min(xs), bx) >= 0.6 * (max(xs) - min(xs)):
                visual["__value"] = None
                visual["realEditorValues"] = []
                shown += 1
    return shown


def migrate(project: dict, kind: str, level_id: str | None, rails: bool, show_chains: bool = False) -> list[str]:
    aa.ensure_structure_layer_def(project)
    done = []
    for level in project["levels"]:
        if level_id and level["identifier"] != level_id:
            continue
        collision, climbable, structure = (_layer(level, name) for name in ("Collision", "Climbable", "Structure"))
        if collision is None or structure is None:
            continue
        c_wid, c_hei, grid = collision["__cWid"], collision["__cHei"], collision["__gridSize"]
        # A sloped walk gets posts; a filled chain is the top of the ground.
        chain_fields = [{f["__identifier"]: f["__value"] for f in e.get("fieldInstances", [])}
                        for layer in level.get("layerInstances", []) for e in layer.get("entityInstances", [])
                        if e["__identifier"] == "SurfaceChain"]
        chains = [parse_points(f.get("points") or "") for f in chain_fields if not f.get("fill")]
        grounds = [parse_points(f.get("points") or "") for f in chain_fields if f.get("fill")]
        for layer in level.get("layerInstances", []):
            keep = []
            for entity in layer.get("entityInstances", []):
                fields = {f["__identifier"]: f["__value"] for f in entity.get("fieldInstances", [])}
                if entity["__identifier"] != "Prop" or fields.get("kind") != kind:
                    keep.append(entity)
                    continue
                box = (entity["px"][0], entity["px"][1], entity["width"], entity["height"])
                cells = derive_supports(collision["intGridCsv"], climbable["intGridCsv"] if climbable else None,
                                        c_wid, c_hei, box, rails=rails, grid=grid, chains=chains, grounds=grounds)
                aa.paint_climbable_layer(structure["intGridCsv"], c_wid, c_hei, grid, cells,
                                         aa.STRUCTURE_INTGRID_VALUES, "structure")
                shown = _show_chains(level, box) if show_chains else 0
                done.append(f"{level['identifier']}: {kind} at {box} -> {len(cells)} pieces"
                            + (f", {shown} chain(s) drawn" if shown else ""))
            layer["entityInstances"] = keep
    return done


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="ambition_ldtk_tools.structure_migrate", description=__doc__.split("\n", 1)[0])
    parser.add_argument("--ldtk", type=Path, required=True)
    parser.add_argument("--kind", required=True, action="append")
    parser.add_argument("--level")
    parser.add_argument("--no-rails", action="store_true")
    parser.add_argument("--show-chains", action="store_true", help="draw the sloped walks the prop drew")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    project = aa.load_project(args.ldtk)
    done = []
    for kind in args.kind:
        done += migrate(project, kind, args.level, not args.no_rails, args.show_chains)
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
