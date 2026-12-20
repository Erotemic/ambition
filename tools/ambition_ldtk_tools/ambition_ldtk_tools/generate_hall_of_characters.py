#!/usr/bin/env python3
"""Generate the character gallery from the character catalogs and art sources.

The foyer has six doors. Each door leads to a short passage, and each
passage leads to one exhibit room. The hub entrance is in sandbox.ldtk.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
from collections.abc import Iterator
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any

from ambition_ldtk_tools.ldtk.paths import default_hall_ldtk  # noqa: E402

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

# --- Layout dimensions ---
# The hall GROWS to fit its roster: the number of main-hall floors and basement
# rows is derived from the character counts (`main_floors_for` /
# `basement_rows_for`), so ANY number of characters is accommodated — there is no
# fixed capacity cap, and adding characters simply makes the hall taller.
HALL_WIDTH_PX = 1280
EXHIBIT_LEFT = 32
STAIR_X = 1072
MAIN_SLOT_WIDTH_PX = 160
MAIN_SLOT_HEIGHT_PX = 256
BASEMENT_SLOT_WIDTH_PX = 896
BASEMENT_SLOT_HEIGHT_PX = 704
GIANT_SLOT_WIDTH_PX = 1792
GIANT_SLOT_HEIGHT_PX = 992
CEILING_PX = 16
FLOOR_THICKNESS_PX = 16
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
    world_x: int
    slot_width: int = MAIN_SLOT_WIDTH_PX
    slot_height: int = MAIN_SLOT_HEIGHT_PX
    basement_bay: tuple[int, int] = (BASEMENT_SLOT_WIDTH_PX, BASEMENT_SLOT_HEIGHT_PX)
    giant_bay: tuple[int, int] = (GIANT_SLOT_WIDTH_PX, GIANT_SLOT_HEIGHT_PX)
    flight_lane: bool = False
    width: int = HALL_WIDTH_PX

    @property
    def stair_x(self) -> int:
        return self.width - (288 if self.flight_lane else 208)

    def bays_per_row(self, width: int) -> int:
        return (self.stair_x - EXHIBIT_LEFT) // width

    @property
    def slots_per_floor(self) -> int:
        return self.bays_per_row(self.slot_width)

    @property
    def entry_slots(self) -> int:
        return (self.stair_x - EXHIBIT_LEFT - ENTRY_CLEAR_WIDTH) // self.slot_width

    @property
    def passage(self) -> str:
        return f"{self.room}_passage"


MAIN_CAST = Wing("main", "hall_of_main_characters", "Developed Characters", HALL_WORLD_X, 160, 256)
ANIMALS = Wing("animals", "hall_of_animals", "Ordinary Animals", HALL_WORLD_X,
               slot_width=160, slot_height=208, basement_bay=(288, 304), giant_bay=(640, 400), flight_lane=True)
PREHISTORIC = Wing("prehistoric", "hall_of_prehistoric_animals", "Prehistoric Animals", HALL_WORLD_X,
                   slot_width=160, slot_height=208, basement_bay=(288, 304), giant_bay=(640, 400), flight_lane=True)
CHARGEN = Wing("chargen", "hall_of_chargen_characters", "People and Communities", HALL_WORLD_X)
FANTASY = Wing("fantasy", "hall_of_fantasy_creatures", "Fantasy and Supernatural", HALL_WORLD_X,
               slot_width=160, slot_height=208, basement_bay=(288, 304), giant_bay=(640, 400), flight_lane=True)
MACHINES = Wing("machines", "hall_of_machines", "Machines and Constructed Beings", HALL_WORLD_X)
MISC = Wing("adversaries", "hall_of_characters", "Adversaries", HALL_WORLD_X)
BOSSES = Wing("bosses", "hall_of_boss_characters", "Bosses", HALL_WORLD_X,
              slot_width=352, slot_height=256, basement_bay=(416, 384), giant_bay=(1216, 704), flight_lane=True)
WINGS = (MAIN_CAST, ANIMALS, PREHISTORIC, FANTASY, CHARGEN, MACHINES, MISC, BOSSES)


def main_floors_for(main_count: int, wing: Wing = MISC) -> int:
    """Allow space for the entrance on the first floor."""
    remaining = max(0, main_count - wing.entry_slots)
    return 1 - (-remaining // wing.slots_per_floor)


def basement_rows_for(basement_count: int, wing: Wing = MISC) -> int:
    """Return the number of rows for the lower exhibits."""
    return -(-basement_count // wing.bays_per_row(wing.basement_bay[0])) if basement_count else 0


def giant_rows_for(giant_count: int, wing: Wing = MISC) -> int:
    """Return the number of rows for the largest exhibits."""
    return -(-giant_count // wing.bays_per_row(wing.giant_bay[0])) if giant_count else 0


def fit_bays(wing: Wing, basement_count: int, giant_count: int) -> Wing:
    """Keep each requested bay inside the exhibit area."""
    required = max(wing.slot_width, wing.basement_bay[0] if basement_count else 0,
                   wing.giant_bay[0] if giant_count else 0)
    width = max(wing.width, required + (320 if wing.flight_lane else 240))
    return replace(wing, width=(width + 15) // 16 * 16)


def derived_dims(main_count: int, basement_count: int, giant_count: int = 0, *, wing: Wing = MISC) -> tuple[int, int]:
    """Return (pxWid, pxHei) sized to seat exactly `main_count` main-hall,
    `basement_count` basement and `giant_count` giant pedestals. The hall grows
    to fit any roster; there is no fixed floor/row cap."""
    wing = fit_bays(wing, basement_count, giant_count)
    width = wing.width
    main_section = main_floors_for(main_count, wing) * wing.slot_height
    basement_section = basement_rows_for(basement_count, wing) * wing.basement_bay[1]
    giant_section = giant_rows_for(giant_count, wing) * wing.giant_bay[1]
    height = (
        CEILING_PX
        + main_section
        + FLOOR_THICKNESS_PX
        + (basement_section + FLOOR_THICKNESS_PX if basement_section else 0)
        + (giant_section + FLOOR_THICKNESS_PX if giant_section else 0)
    )
    return width, height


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


def build_spec(
    main_ids: list[str],
    basement_ids: list[str],
    hall_dialogue_ids: dict[str, str] | None = None,
    giant_ids: list[str] | None = None,
    *,
    wing: Wing = MISC,
    previous: str | None = None,
    following: str | None = None,
    world_y: int = HALL_WORLD_Y,
) -> dict:
    hall_dialogue_ids = hall_dialogue_ids or {}
    giant_ids = giant_ids or []
    wing = fit_bays(wing, len(basement_ids), len(giant_ids))
    # Floors/rows are SIZED to the roster (grows to fit any character count).
    main_floors = main_floors_for(len(main_ids), wing)
    basement_rows = basement_rows_for(len(basement_ids), wing)
    giant_rows = giant_rows_for(len(giant_ids), wing)
    px_wid, px_hei = derived_dims(len(main_ids), len(basement_ids), len(giant_ids), wing=wing)

    # --- Compute slot positions ---
    # Floor 1 is the lowest main floor (hub entry); Floor N is the
    # top floor (newest / overflow). We lay out floors top to bottom
    # in screen-space (y=0 is top).
    main_section_top = CEILING_PX
    basement_section_top = (
        main_section_top + main_floors * wing.slot_height + FLOOR_THICKNESS_PX
    )
    giant_section_top = basement_section_top
    if basement_rows:
        giant_section_top += basement_rows * wing.basement_bay[1] + FLOOR_THICKNESS_PX

    def row_left(width: int, count: int) -> int:
        # Keep short rows near the stairs and the flight lane.
        return wing.stair_x - width * count

    # Floor index 0 is top (Floor N), floor index main_floors - 1 is bottom (Floor 1).
    # We pack main_ids starting at Floor 1 (bottom-most), left to right,
    # so the first catalog entry sits at the hub-entry floor.
    def main_slot_world_xy(slot_index: int) -> tuple[int, int, int, int]:
        """Return (px_x, px_y, px_w, px_h) for slot # slot_index."""
        if slot_index < wing.entry_slots:
            floor_from_bottom, col_in_floor = 0, slot_index
            left = EXHIBIT_LEFT + ENTRY_CLEAR_WIDTH
        else:
            rows_above, col_in_floor = divmod(slot_index - wing.entry_slots, wing.slots_per_floor)
            floor_from_bottom = rows_above + 1
            first = wing.entry_slots + rows_above * wing.slots_per_floor
            left = row_left(wing.slot_width, min(wing.slots_per_floor, len(main_ids) - first))
        floor_index_from_top = main_floors - 1 - floor_from_bottom
        slot_top_y = main_section_top + floor_index_from_top * wing.slot_height
        slot_left_x = left + col_in_floor * wing.slot_width
        return (slot_left_x, slot_top_y, wing.slot_width, wing.slot_height)

    def lower_pedestals(
        ids: list[str], bay: tuple[int, int], top: int,
    ) -> Iterator[tuple[str, tuple[int, int, int, int]]]:
        width, height = bay
        per_row = wing.bays_per_row(width)
        for i, cid in enumerate(ids):
            row, column = divmod(i, per_row)
            count = min(per_row, len(ids) - row * per_row)
            yield cid, (row_left(width, count) + column * width, top + row * height, width, height)

    entities: list[dict] = []

    # --- Outer geometry ---
    # Top ceiling.
    entities.append(
        make_entity(
            "Solid",
            (0, 0),
            (px_wid, CEILING_PX),
            {"name": "hall_ceiling"},
        )
    )
    # Open the west wall on the entry floor.
    entry_floor = main_section_top + main_floors * wing.slot_height
    opening_top = entry_floor - ENTRY_HEIGHT
    entities.extend([
        make_entity("Solid", (0, 0), (16, opening_top), {"name": "hall_west_wall_above"}),
        make_entity("Solid", (0, entry_floor), (16, px_hei - entry_floor), {"name": "hall_west_wall_below"}),
    ])
    if following:
        entities.extend([
            make_entity("Solid", (px_wid - 16, 0), (16, opening_top), {"name": "hall_right_wall_above"}),
            make_entity("Solid", (px_wid - 16, entry_floor), (16, px_hei - entry_floor), {"name": "hall_right_wall_below"}),
            loading_zone("east_exit", "next gallery", (px_wid - EDGE_WIDTH, opening_top),
                         (EDGE_WIDTH, ENTRY_HEIGHT), following, "west_exit", "EdgeExit"),
        ])
    else:
        entities.append(make_entity("Solid", (px_wid - 16, 0), (16, px_hei), {"name": "hall_right_wall"}))

    rows = [
        (f"floor_platform_{i}", main_section_top + i * wing.slot_height, "OneWayPlatform")
        for i in range(1, main_floors)
    ] + [("floor_1_solid", entry_floor, "Solid")] + [
        (f"basement_row_{row + 1}_floor", basement_section_top + (row + 1) * wing.basement_bay[1], "Solid")
        for row in range(basement_rows)
    ] + [
        (f"giant_row_{row + 1}_floor", giant_section_top + (row + 1) * wing.giant_bay[1], "Solid")
        for row in range(giant_rows)
    ]
    for index, (name, floor_y, kind) in enumerate(rows):
        terminal = index == len(rows) - 1
        end = px_wid - 16 if terminal else wing.stair_x
        suffix = "" if terminal else "_left"
        if wing.flight_lane and not terminal:
            kind = "OneWayPlatform"
        entities.append(make_entity(kind, (16, floor_y), (end - 16, 16), {"name": name + suffix}))

    if following and (basement_rows or giant_rows):
        entities.append(make_entity("OneWayPlatform", (wing.stair_x, entry_floor),
                                    (px_wid - 16 - wing.stair_x, 16), {"name": "entry_bridge"}))

    # Keep the steps outside the exhibit area and within one jump of each other.
    for (_, upper, _), (_, lower, _) in zip(rows, rows[1:]):
        intervals = -(-(lower - upper) // 64)
        for step in range(1, intervals):
            y = 16 * round((lower - step * (lower - upper) / intervals) / 16)
            if wing.flight_lane:
                x, width = wing.stair_x + ((step - 1) % 2) * 80, 96
            else:
                x, width = wing.stair_x + 4 + ((step - 1) % 2) * 88, 100
            entities.append(make_entity("OneWayPlatform", (x, y), (width, 8), {"name": f"stair_{y}"}))

    # --- PlayerStart at the hub-entry floor (left side) ---
    entities.append(
        make_entity(
            "PlayerStart",
            (96, entry_floor - 48),
            (28, 46),
            {"name": "hall_spawn"},
        )
    )

    entities.append(
        loading_zone(
            "west_exit", "to the gallery passage", (0, opening_top),
            (EDGE_WIDTH, ENTRY_HEIGHT), previous or wing.passage, "east_exit", "EdgeExit",
        ),
    )

    # --- NPC pedestals for each MainHall entry ---
    # No capacity cap: `main_floors` was sized to hold every entry, so the hall
    # grows to fit the roster rather than dropping trailing characters.
    for slot_index, cid in enumerate(main_ids):
        x, y, w, h = main_slot_world_xy(slot_index)
        center_x = x + w // 2
        foot_y = y + h
        npc_w, npc_h = 32, 48
        entities.append(
            make_entity(
                "NpcSpawn",
                (center_x - npc_w // 2, foot_y - npc_h),
                (npc_w, npc_h),
                {
                    "character_id": cid,
                    "prompt": "Inspect",
                    "dialogue_id": hall_dialogue_ids.get(cid, ""),
                    "patrol_radius": 0,
                    # Every Hall pedestal is a REAL NPC instance frozen by an
                    # EXPLICIT stand-still brain override — not a Hall room flag or
                    # inferred placement behaviour. This is why peaceful wanderers
                    # (puppy slugs) hold still on their pedestal while keeping their
                    # full identity/body/dialogue and the ability to be switched
                    # back to their default brain later.
                    "brain_override": "stand_still",
                },
            )
        )

    # --- Basement and giant pedestals ---
    for cid, (x, y, w, h) in (
        *lower_pedestals(basement_ids, wing.basement_bay, basement_section_top),
        *lower_pedestals(giant_ids, wing.giant_bay, giant_section_top),
    ):
        center_x = x + w // 2
        foot_y = y + h
        npc_w, npc_h = 48, 80
        entities.append(
            make_entity(
                "NpcSpawn",
                (center_x - npc_w // 2, foot_y - npc_h),
                (npc_w, npc_h),
                {
                    "character_id": cid,
                    "prompt": "Inspect",
                    "dialogue_id": hall_dialogue_ids.get(cid, ""),
                    "patrol_radius": 0,
                    # Explicit stand-still override (see the main-hall pedestal note).
                    "brain_override": "stand_still",
                },
            )
        )

    # --- Single full-room camera zone ---
    entities.append(
        make_entity(
            "CameraZone",
            (0, 0),
            (px_wid, px_hei),
            {
                "id": f"{wing.room}_camera",
                "name": f"{wing.room}_camera",
                "mode": "Default",
            },
        )
    )

    spec = {
        "id": wing.room,
        "level_id": wing.room,
        "world_x": wing.world_x,
        "world_y": world_y,
        "px_wid": px_wid,
        "px_hei": px_hei,
        "fill_collision": "empty",
        "bg_color": "#0F121A",
        "biome": "hall",
        "music_track": "burn_rate_bossa",
        "ambient_profile": "hum",
        "visual_theme": "default",
        # The engine keys "Hall bark pool + gallery policy" off this generic
        # `gallery` flag, not a hardcoded room id (C1). The `gallery` levelField
        # def is registered in sandbox.ldtk (cloned into this file on a fresh
        # scaffold) via `ambition_ldtk_tools level add-field-def`.
        "gallery": True,
        "entity_identity_fields": {"NpcSpawn": "character_id"},
        "entities": entities,
    }
    return spec


HEADER = "// Generated by generate_hall_of_characters.py.\n\n"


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
        "entities": entities,
    }


def build_gallery_specs(
    main: list[str], basement: list[str], giants: list[str], dialogue: dict[str, str],
    categories: dict[str, str],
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
    for index, wing in enumerate(WINGS):
        groups = [[cid for cid in ids if categories[cid] == wing.category]
                  for ids in (main, basement, giants)]
        chunks = []
        for tier, (ids, cap) in enumerate(zip(groups, (wing.entry_slots + 2 * wing.slots_per_floor,
                                                        2 * wing.bays_per_row(wing.basement_bay[0]), 1))):
            for offset in range(0, len(ids), cap):
                chunk = [[], [], []]
                chunk[tier] = ids[offset:offset + cap]
                chunks.append(chunk)
        if not chunks:
            chunks = [[[], [], []]]
        names = [wing.room if i == 0 else f"{wing.room}_{i + 1}" for i in range(len(chunks))]
        entry_world_y = HALL_WORLD_Y + index * 20000
        x = wing.world_x
        exhibits = []
        for i, (normal, lower, giant) in enumerate(chunks):
            required = wing.giant_bay[0] if giant else wing.basement_bay[0] if lower else wing.slot_width
            width = max(HALL_WIDTH_PX, required + (320 if wing.flight_lane else 240))
            width = (width + 15) // 16 * 16
            current = replace(wing, room=names[i], world_x=x, width=width)
            entry_floor = CEILING_PX + main_floors_for(len(normal), current) * current.slot_height
            exhibit = build_spec(normal, lower, dialogue, giant, wing=current,
                                 previous=names[i - 1] if i else wing.passage,
                                 following=names[i + 1] if i + 1 < len(names) else None,
                                 world_y=entry_world_y - entry_floor)
            exhibits.append(exhibit)
            x += width
        passage = gallery_room(wing.passage, wing.world_x - PASSAGE_WIDTH,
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
        specs.extend([passage, *exhibits])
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
    specs = build_gallery_specs(main_ids, basement_ids, giant_ids, hall_dialogue_ids, categories)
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
