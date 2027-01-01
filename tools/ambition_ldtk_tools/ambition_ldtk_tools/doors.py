"""Find doors that need an art check or a check of the return route."""

from __future__ import annotations

import argparse
from pathlib import Path

from .edit.layout.graph import active_area_for_level, entity_rect, field_map, iter_entities
from .ldtk.io import load_project
from .ldtk.paths import default_worlds_dir


def cue(zone, entities):
    """Use the same center point as open_door_props. A sign can be above the door."""
    box = entity_rect(zone)
    x, y = box.x + box.w / 2, box.y + box.h / 2
    sign = False
    for entity in entities:
        kind = entity["__identifier"]
        if kind == "Prop":
            art = entity_rect(entity)
            if art.x <= x <= art.x2 and art.y <= y <= art.y2:
                return "prop"
        elif kind == "DebugLabel" and field_map(entity).get("text"):
            label = entity_rect(entity)
            if label.x <= x <= label.x2 and box.y - box.h <= label.y2 <= box.y2:
                sign = True
    return "sign" if sign else "no prop or sign"


def audit(paths, show_all):
    zones = {}
    doors = []
    for path in paths:
        for level in load_project(path)["levels"]:
            room = active_area_for_level(level)
            entities = list(iter_entities(level))
            for zone in entities:
                if zone["__identifier"] != "LoadingZone":
                    continue
                row = field_map(zone)
                key = (room, row["id"])
                if key in zones:
                    raise ValueError(f"Two loading zones have the same room and ID {key}")
                target = (row.get("target_room"), row.get("target_zone"))
                zones[key] = target if target[0] else None
                if row.get("activation") != "Door" or not target[0]:
                    continue
                mark = cue(zone, entities) if row.get("presentation") == "SceneArt" else None
                location = f"{path.stem}/{level['identifier']} {zone['px']}"
                doors.append((key, target, mark, location))

    scene = missing = indirect = 0
    for key, target, mark, location in sorted(doors):
        name = "/".join(key)
        if mark:
            scene += 1
            missing += mark == "no prop or sign"
            if show_all or mark != "prop":
                print(f"SceneArt ({mark}) {name} at {location}")
        if zones.get(target) != key:
            indirect += 1
            back = zones.get(target)
            reason = "target absent from maps" if target not in zones else "arrival only"
            result = f"{back[0]}/{back[1]}" if back else reason
            print(f"Return {name} -> {target[0]}/{target[1]} -> {result}")
    print(f"{len(doors)} doors, {scene} SceneArt, {missing} without a prop or sign, "
          f"{indirect} without a direct return in the maps")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worlds", type=Path, default=default_worlds_dir(), help="World directory for one game")
    parser.add_argument("--all", action="store_true", help="Include doors with a prop at the trigger center")
    args = parser.parse_args(argv)
    paths = sorted(args.worlds.glob("*.ldtk"))
    if not paths:
        parser.error(f"No LDtk worlds in {args.worlds}")
    audit(paths, args.all)
    return 0
