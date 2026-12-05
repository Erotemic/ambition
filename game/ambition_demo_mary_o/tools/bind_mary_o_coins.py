#!/usr/bin/env python3
"""Bind authored Mary-O currency pickups to the spinning coin art.

Run once on the current map, instead of replacing a possibly newer LDtk
world with a snapshot. The level authoring helper also sets the sprite for
future coin placements. Explicit alternative sprite ids are preserved.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import sys
import tempfile

from mary_o_level import COIN_VISUAL, EDITOR_ART_VIEW, TARGET, TOOLS, ensure_coin_field, run_tool

sys.path.insert(0, str(TOOLS))
from ambition_ldtk_tools.edit.set_field import apply_field_edit
from ambition_ldtk_tools.ldtk.io import load_project, write_project


def bind_coins(project: dict) -> int:
    changed = 0
    for level in project["levels"]:
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                if entity.get("__identifier") != "PickupSpawn":
                    continue
                fields = {f["__identifier"]: f["__value"] for f in entity.get("fieldInstances", [])}
                if not str(fields.get("kind", "")).startswith("currency:"):
                    continue
                if str(fields.get("sprite") or "").strip():
                    continue
                apply_field_edit(project, entity, "sprite", COIN_VISUAL)
                changed += 1
    return changed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--world", type=Path, default=TARGET)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    world = args.world.resolve()
    # Stage adjacent to the map so its relative asset references stay valid.
    # Publish only after the shared LDtk repair and validation accept it.
    with tempfile.NamedTemporaryFile(dir=world.parent, suffix=".ldtk", delete=False) as tmp:
        stage = Path(tmp.name)
    manifest = stage.with_suffix(".entities.json")
    try:
        shutil.copy2(world, stage)
        shutil.copy2(EDITOR_ART_VIEW.with_suffix(".entities.json"), manifest)
        ensure_coin_field(stage)
        project = load_project(stage)
        count = bind_coins(project)
        if not count and project == load_project(world):
            print("All existing currency pickups already have a sprite; no changes.")
            return
        write_project(stage, project)
        run_tool("repair", str(stage), "--in-place")
        run_tool("validate", str(stage))
        if not args.dry_run:
            os.replace(stage, world)
        print(f"{'Would bind' if args.dry_run else 'Bound'} {count} currency pickups to {COIN_VISUAL}.")
    finally:
        stage.unlink(missing_ok=True)
        manifest.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
