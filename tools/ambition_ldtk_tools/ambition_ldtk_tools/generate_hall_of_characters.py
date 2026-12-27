#!/usr/bin/env python3
"""Generate the character gallery from the character catalogs and art sources.

Each foyer door leads through a passage to one exhibit room. The hub
entrance is in sandbox.ldtk.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from ambition_ldtk_tools.ldtk.paths import default_hall_ldtk  # noqa: E402
from ambition_ldtk_tools.hall_packing import Exhibit, MIN_ROW_HEIGHT, SpriteSizes, grid_up, pack_rows

REPO_ROOT = Path(__file__).resolve().parents[3]
CATALOG_PATH = (
    REPO_ROOT
    / "game"
    / "ambition_content"
    / "assets"
    / "data"
    / "character_catalog.ron"
)
SPEC_PATH = (
    REPO_ROOT
    / "tools"
    / "ambition_ldtk_tools"
    / "specs"
    / "hall_of_characters_area.ron"
)
HALL_LDTK_PATH = default_hall_ldtk()
#: The authored order of the exhibits, wing by wing (Jon, 2026-10-23: "reorder
#: the hall of characters so it makes more sense").
ORDER_PATH = (
    REPO_ROOT
    / "tools"
    / "ambition_ldtk_tools"
    / "specs"
    / "hall_of_characters_order.txt"
)
HALL_LDTK_IDENTIFIER = "ambition-hall-world"
# The roster and the Hall's seating decisions are the asset inspector's
# (`tools/ambition_editor/asset_index/cast.py`): one reader of the packs, for
# this generator and for discovery alike.
sys.path.insert(0, str(REPO_ROOT / "tools" / "ambition_editor"))
from asset_index import cast  # noqa: E402

TIERS = cast.HALL_TIERS


def hosted_roster() -> "cast.Roster":
    """Every character row the hub's games declare."""
    return cast.roster(REPO_ROOT, "hosted")

HALL_WIDTH_PX = 2048
EXHIBIT_LEFT = 32
CEILING_PX = 16
FLOOR_THICKNESS_PX = 16
STAIR_LANE = 208
HALL_WORLD_X = 100000
HALL_WORLD_Y = 0
FOYER_ID = "character_gallery_foyer"
PASSAGE_WIDTH = 480
ENTRY_HEIGHT = 128
ENTRY_CLEAR_WIDTH = 128
EDGE_WIDTH = 32
CHARGEN_SOURCES = (
    REPO_ROOT / "tools" / "ambition_sprite2d_renderer" / "ambition_sprite2d_renderer" / "data"
)
BOSS_PROFILES = CATALOG_PATH.with_name("boss_profiles.ron")
BOSS_SHEETS = CATALOG_PATH.with_name("boss_sheets.ron")


@dataclass(frozen=True)
class Wing:
    category: str
    room: str
    name: str

    @property
    def passage(self) -> str:
        return f"{self.room}_passage"


MAIN_CAST = Wing("main", "hall_of_main_characters", "Developed Characters")
ANIMALS = Wing("animals", "hall_of_animals", "Ordinary Animals")
PREHISTORIC = Wing("prehistoric", "hall_of_prehistoric_animals", "Prehistoric Animals")
FANTASY = Wing("fantasy", "hall_of_fantasy_creatures", "Fantasy and Supernatural")
CHARGEN = Wing("chargen", "hall_of_chargen_characters", "People and Communities")
MACHINES = Wing("machines", "hall_of_machines", "Machines and Constructed Beings")
MISC = Wing("adversaries", "hall_of_characters", "Adversaries")
BOSSES = Wing("bosses", "hall_of_boss_characters", "Bosses")
WINGS = (MAIN_CAST, ANIMALS, PREHISTORIC, FANTASY, CHARGEN, MACHINES, MISC, BOSSES)


def make_entity(
    type_name: str, px: tuple[int, int], size: tuple[int, int], fields: dict[str, Any]
) -> dict:
    return {
        "type": type_name,
        "px": [px[0], px[1]],
        "size": [size[0], size[1]],
        "fields": fields,
    }


def loading_zone(
    zone_id: str, name: str, px: tuple[int, int], size: tuple[int, int],
    target_room: str, target_zone: str, activation: str = "Door",
) -> dict:
    return make_entity("LoadingZone", px, size, {
        "id": zone_id, "name": name, "activation": activation,
        "target_room": target_room, "target_zone": target_zone,
        "bidirectional": True,
    })


def build_spec(exhibits: list[Exhibit], hall_dialogue_ids: dict[str, str] | None = None,
               *, wing: Wing = MISC, entry_world_y: int = 0) -> dict:
    """Build one room with rows sized to the exhibits on each floor."""
    dialogue = hall_dialogue_ids or {}
    width = grid_up(max(HALL_WIDTH_PX, max((e.width for e in exhibits), default=0)
                        + STAIR_LANE + EXHIBIT_LEFT + ENTRY_CLEAR_WIDTH))
    stair_x = width - STAIR_LANE
    rows = pack_rows(exhibits, stair_x - EXHIBIT_LEFT,
                     stair_x - EXHIBIT_LEFT - ENTRY_CLEAR_WIDTH)
    heights = [max((exhibit.height for exhibit in row), default=MIN_ROW_HEIGHT) for row in rows]
    entry_floor = CEILING_PX + sum(heights)
    room_height = entry_floor + FLOOR_THICKNESS_PX
    opening_top = entry_floor - ENTRY_HEIGHT
    entities = [
        make_entity("Solid", (0, 0), (width, CEILING_PX), {"name": "hall_ceiling"}),
        make_entity("Solid", (0, 0), (16, opening_top), {"name": "hall_west_wall_above"}),
        make_entity("Solid", (0, entry_floor), (16, room_height - entry_floor), {"name": "hall_west_wall_below"}),
        make_entity("Solid", (width - 16, 0), (16, room_height), {"name": "hall_right_wall"}),
    ]
    floor_y = CEILING_PX
    floors = []
    for index in reversed(range(len(rows))):
        floor_y += heights[index]
        floors.append(floor_y)
        terminal = index == 0
        end = width - 16 if terminal else stair_x
        entities.append(make_entity("Solid" if terminal else "OneWayPlatform", (16, floor_y),
                                    (end - 16, FLOOR_THICKNESS_PX), {"name": f"floor_{index + 1}"}))
        row = rows[index]
        left = EXHIBIT_LEFT + ENTRY_CLEAR_WIDTH if terminal else stair_x - sum(e.width for e in row)
        for exhibit in row:
            center_x = left + exhibit.width // 2
            entities.append(make_entity("NpcSpawn", (center_x - exhibit.spawn_width // 2, floor_y - exhibit.spawn_height - exhibit.lift),
                                        (exhibit.spawn_width, exhibit.spawn_height), {
                "character_id": exhibit.id, "prompt": "Inspect", "dialogue_id": dialogue.get(exhibit.id, ""),
                "patrol_radius": 0, "brain_override": "stand_still",
            }))
            left += exhibit.width
    for upper, lower in zip(floors, floors[1:]):
        intervals = -(-(lower - upper) // 64)
        for step in range(1, intervals):
            y = 16 * round((lower - step * (lower - upper) / intervals) / 16)
            x = stair_x + 4 + ((step - 1) % 2) * 88
            entities.append(make_entity("OneWayPlatform", (x, y), (100, 8), {"name": f"stair_{y}"}))
    entities.extend([
        make_entity("PlayerStart", (96, entry_floor - 48), (28, 46), {"name": "hall_spawn"}),
        loading_zone("west_exit", "to the gallery passage", (0, opening_top),
                     (EDGE_WIDTH, ENTRY_HEIGHT), wing.passage, "east_exit", "EdgeExit"),
        make_entity("CameraZone", (0, 0), (width, room_height),
                    {"id": f"{wing.room}_camera", "name": f"{wing.room}_camera", "mode": "Default"}),
    ])
    return {
        "id": wing.room, "level_id": wing.room, "world_x": HALL_WORLD_X,
        "world_y": entry_world_y - entry_floor, "px_wid": width, "px_hei": room_height,
        "fill_collision": "empty", "bg_color": "#0F121A", "biome": "hall",
        "music_track": "burn_rate_bossa", "ambient_profile": "hum", "visual_theme": "default",
        **NO_FOREGROUND,
        "gallery": True, "entity_identity_fields": {"NpcSpawn": "character_id"}, "entities": entities,
    }


HEADER = "// Generated by generate_hall_of_characters.py.\n\n"

#: The hall draws no foreground layer. Its theme's foreground hangs into the
#: top of each view, and the hall has exhibits at each height of the view:
#: the hub's string lights hung over a shelf of them (Jon, 2026-12-21).
NO_FOREGROUND = {"foreground_treatment": "none"}


def gallery_room(room: str, x: int, y: int, width: int, *, east_open: bool = False) -> dict:
    """Build a room with level ground and an optional opening to the east."""
    entities = [
        make_entity("Solid", (0, 0), (width, 16), {}),
        make_entity("Solid", (0, ENTRY_HEIGHT + 16), (width, 16), {}),
        make_entity("Solid", (0, 16), (16, ENTRY_HEIGHT), {}),
    ]
    if not east_open:
        entities.append(make_entity("Solid", (width - 16, 16), (16, ENTRY_HEIGHT), {}))
    return {
        "id": room, "level_id": room, "world_x": x, "world_y": y,
        "px_wid": width, "px_hei": ENTRY_HEIGHT + 32,
        "fill_collision": "empty", "bg_color": "#0F121A", "biome": "hall",
        "music_track": "burn_rate_bossa", "ambient_profile": "hum", "visual_theme": "default",
        **NO_FOREGROUND,
        "entities": entities,
    }


def build_gallery_specs(
    main: list[str], basement: list[str], giants: list[str], dialogue: dict[str, str],
    categories: dict[str, str], sizes: SpriteSizes,
) -> list[dict]:
    """Seat each exhibit once and link the foyer to each exhibit room."""
    first_door, door_spacing = 256, 224
    foyer_width = first_door + len(WINGS) * door_spacing
    foyer = gallery_room(FOYER_ID, HALL_WORLD_X + 12288, HALL_WORLD_Y - 10000, foyer_width)
    foyer["entities"].extend([
        loading_zone("hub_entry", "Central Hub", (48, 48), (48, 96),
                     "central_hub_complex", "hall_of_characters_door"),
        make_entity("PlayerStart", (112, 98), (28, 46), {"name": "gallery_start"}),
    ])
    specs = [foyer]
    ordered, _ = cast.order_by_wings(main + basement + giants, cast.parse_wings(ORDER_PATH.read_text()))
    entry_world_y = HALL_WORLD_Y
    for index, wing in enumerate(WINGS):
        exhibits = [sizes.exhibit(cid) for cid in ordered if categories[cid] == wing.category]
        exhibit = build_spec(exhibits, dialogue, wing=wing)
        entry_floor = exhibit["px_hei"] - FLOOR_THICKNESS_PX
        if index:
            entry_world_y += entry_floor + 2048
        exhibit["world_y"] = entry_world_y - entry_floor
        passage = gallery_room(wing.passage, HALL_WORLD_X - PASSAGE_WIDTH,
                               entry_world_y - ENTRY_HEIGHT - 16, PASSAGE_WIDTH, east_open=True)
        foyer["entities"].append(
            loading_zone(wing.room, wing.name, (first_door + index * door_spacing, 48), (48, 96),
                         wing.passage, "foyer_entry")
        )
        passage["entities"].extend([
            make_entity("PlayerStart", (112, 98), (28, 46), {"name": "passage_start"}),
            loading_zone("foyer_entry", "Gallery Foyer", (48, 48), (48, 96), FOYER_ID, wing.room),
            loading_zone("east_exit", wing.name, (PASSAGE_WIDTH - EDGE_WIDTH, 16),
                         (EDGE_WIDTH, ENTRY_HEIGHT), wing.room, "west_exit", "EdgeExit"),
        ])
        specs.extend([passage, exhibit])
    return specs


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=SPEC_PATH)
    parser.add_argument(
        "--ldtk",
        type=Path,
        default=HALL_LDTK_PATH,
        help="Dedicated secondary-world file to (re)build from the spec.",
    )
    parser.add_argument(
        "--spec-only",
        action="store_true",
        help="Write the area spec only; do not scaffold/apply the .ldtk file.",
    )
    parser.add_argument("--order", type=Path, default=ORDER_PATH)
    parser.add_argument("--chargen-sources", type=Path, default=CHARGEN_SOURCES)
    parser.add_argument("--boss-profiles", type=Path, default=BOSS_PROFILES)
    parser.add_argument("--boss-sheets", type=Path, default=BOSS_SHEETS)
    parser.add_argument("--print-summary", action="store_true")
    parser.add_argument(
        "--overwrite-hand-edits",
        action="store_true",
        help="Replace a hall room that changed since the generator last wrote it.",
    )
    args = parser.parse_args(argv)

    from .ron_parse import dumps as ron_dumps

    roster = hosted_roster()
    if not roster.complete:
        raise SystemExit("hall: a hosted pack does not read: " + "; ".join(
            pack.error or pack.id for pack in roster.packs if pack.state != "available"))
    plan = cast.hall_plan(roster, args.order.read_text())
    if plan.unnamed:
        print(
            f"hall: {len(plan.unnamed)} exhibit(s) no wing of {args.order.name} names, seated last: "
            + ", ".join(plan.unnamed),
            file=sys.stderr,
        )
    chargen, bosses = cast.hall_wing_sources(roster, args.chargen_sources, args.boss_profiles, args.boss_sheets)
    categories = {c.id: cast.hall_category(c, chargen, bosses) for c in roster.characters.values()}
    main_ids, basement_ids, giant_ids, hall_dialogue_ids = plan.main, plan.basement, plan.giants, plan.dialogue
    specs = build_gallery_specs(main_ids, basement_ids, giant_ids, hall_dialogue_ids, categories, SpriteSizes(roster))
    if not args.spec_only:
        if not regenerate_world(args.ldtk, specs, args.overwrite_hand_edits):
            return 1
    args.out.write_text(HEADER + ron_dumps(specs))

    if args.print_summary:
        for spec in specs:
            count = sum(entity["type"] == "NpcSpawn" for entity in spec["entities"])
            print(f"{spec['id']}: {count} exhibits, {spec['px_wid']}x{spec['px_hei']} px")
        print(f"  spec written to:   {args.out}")
        if not args.spec_only:
            print(f"  ldtk written to:   {args.ldtk}")
    return 0


def regenerate_world(ldtk_path: Path, specs: list[dict], overwrite_hand_edits: bool = False) -> bool:
    """Build the dedicated world on a copy and publish it when all rooms succeed."""
    from ambition_ldtk_tools import generated_record, room_overrides
    from ambition_ldtk_tools.ldtk import scenery_file
    from ambition_ldtk_tools.ldtk.io import write_project

    destination = ldtk_path.resolve()
    destination.parent.mkdir(parents=True, exist_ok=True)
    original = hashlib.sha256(destination.read_bytes()).digest() if destination.exists() else None
    with tempfile.TemporaryDirectory(dir=destination.parent, prefix=".hall-build-") as folder:
        candidate = Path(folder) / destination.name
        candidate_record = generated_record.record_path(candidate)
        source_record = generated_record.record_path(destination)
        if destination.exists():
            shutil.copyfile(destination, candidate)
            if source_record.exists():
                shutil.copyfile(source_record, candidate_record)
            for sidecar in (room_overrides.path_for, scenery_file.path_for):
                source = sidecar(destination)
                if source.exists():
                    shutil.copyfile(source, sidecar(candidate))
            project = json.loads(candidate.read_text())
            record = generated_record.load(candidate)
            wanted = {spec["level_id"] for spec in specs}
            for level in project.get("levels", []):
                name = level["identifier"]
                if name not in wanted and name not in record["generated"]:
                    print(f"error: {name} is not a generated Hall room", file=sys.stderr)
                    return False
                reason = generated_record.check(candidate, level)
                if reason and not overwrite_hand_edits:
                    print(f"error: {reason}", file=sys.stderr)
                    return False
                level["worldX"] -= 10000000
            write_project(candidate, project)
        for spec in specs:
            if not _apply_to_dedicated_ldtk(candidate, spec, overwrite_hand_edits):
                return False
        project = json.loads(candidate.read_text())
        wanted = {spec["level_id"] for spec in specs}
        project["levels"] = [level for level in project["levels"] if level["identifier"] in wanted]
        write_project(candidate, project)
        record = generated_record.load(candidate)
        record["generated"] = {name: value for name, value in record["generated"].items() if name in wanted}
        generated_record.save(candidate, record)
        _reclaim_replaced_uids(candidate)
        current = hashlib.sha256(destination.read_bytes()).digest() if destination.exists() else None
        if current != original:
            print("error: the Hall world changed during regeneration", file=sys.stderr)
            return False
        os.replace(candidate, destination)
        os.replace(candidate_record, source_record)
        staged_scenery = scenery_file.path_for(candidate)
        if staged_scenery.exists():
            os.replace(staged_scenery, scenery_file.path_for(destination))
    return True


def _apply_to_dedicated_ldtk(ldtk_path: Path, spec: dict[str, Any], overwrite_hand_edits: bool = False) -> bool:
    """Create or replace one generated room in the gallery world.
    `overwrite_hand_edits` replaces a room that changed since the generator
    last wrote it (for example after a merge took the other side's file)."""
    from ambition_ldtk_tools import area_authoring, world_init

    if not ldtk_path.exists():
        print(f"scaffolding new secondary world: {ldtk_path}")
        rc = world_init.main([str(ldtk_path), "--identifier", HALL_LDTK_IDENTIFIER])
        if rc != 0:
            print(f"error: world init failed (rc={rc})", file=sys.stderr)
            return False

    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as file:
        json.dump(spec, file)
        temp_path = Path(file.name)
    try:
        rc = area_authoring.main(
            [
                str(temp_path),
                "--ldtk",
                str(ldtk_path),
                "--replace-existing",
                "--no-repair",
                *(["--overwrite-hand-edits"] if overwrite_hand_edits else []),
            ]
        )
    finally:
        temp_path.unlink()
    if rc != 0:
        print(f"error: area create into {ldtk_path} failed (rc={rc})", file=sys.stderr)
        return False
    _reclaim_replaced_uids(ldtk_path)
    from ambition_ldtk_tools import generated_record

    generated_record.record(ldtk_path, [spec["level_id"]])
    return True


def _reclaim_replaced_uids(ldtk_path: Path) -> None:
    """Bring `nextUid` back to one above the uids in use.

    `--replace-existing` deletes the old level and builds it again with new
    uids, so the old level's uids are free and the counter stays above them.
    This world is the generator's own, and nothing outside it names a uid of
    its levels, so the freed range can be used again
    (`scripts/checks/check_ldtk_uid_leak.py` refuses the gap).
    """
    from ambition_ldtk_tools.ldtk.io import uids_in_use, write_project

    text = ldtk_path.read_text()
    project = json.loads(text)
    highest = max(uids_in_use(project, text), default=0)
    if int(project.get("nextUid", 1)) > highest + 1:
        project["nextUid"] = highest + 1
        write_project(ldtk_path, project)


if __name__ == "__main__":
    sys.exit(main())
