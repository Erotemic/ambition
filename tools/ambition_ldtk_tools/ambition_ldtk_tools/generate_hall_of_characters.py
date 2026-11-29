#!/usr/bin/env python3
"""Generate the Hall of Characters area from the assembled character roster.

The Hall is normal game content and doubles as a roster-scale stress case; engine
loading behavior should not special-case it. Catalog characters and configured
provider-owned characters are laid out on derived main floors and basement rows,
so capacity grows with the roster. Runtime nameplates use character identity;
the generated area does not author duplicate display labels.

The command writes the Hall area spec deterministically in the order of the
wings in ``specs/hall_of_characters_order.txt``, then any exhibit no wing names
in catalog order. The
Hall itself lives in its secondary LDtk world; the hub-side door remains
hand-authored in the main world."""

from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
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
# The Hall lives in its OWN secondary-world `.ldtk` file (like the cut-rope
# arena) rather than inside the monolithic sandbox.ldtk, so each regen is a
# clean wholesale overwrite of one file instead of splicing a level into the
# monolith. The hub-side door is permanent hand-authored content in
# sandbox.ldtk (`hall_of_characters_door`); this file only carries the hall
# level + its own entry zone that cross-targets the hub.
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

# --- Layout dimensions ---
# The hall GROWS to fit its roster: the number of main-hall floors and basement
# rows is derived from the character counts (`main_floors_for` /
# `basement_rows_for`), so ANY number of characters is accommodated — there is no
# fixed capacity cap, and adding characters simply makes the hall taller.
HALL_WIDTH_PX = 2048
MAIN_SLOT_WIDTH_PX = 128
MAIN_SLOT_HEIGHT_PX = 192
MAIN_SLOTS_PER_FLOOR = 16
BASEMENT_SLOT_WIDTH_PX = 512
BASEMENT_SLOT_HEIGHT_PX = 384
BASEMENT_SLOTS_PER_ROW = 4
# The giants' row, at the very bottom. A basement slot is 368 px clear; the
# giant gnu's body is 464 px tall, the tips of its horns are 760 px above the
# floor, and it draws about 700 px wide, so on a main-hall pedestal it covered
# eight neighbours and several floors. Its row is as tall as its horns.
GIANT_SLOT_WIDTH_PX = 1024
GIANT_SLOT_HEIGHT_PX = 832
GIANT_SLOTS_PER_ROW = 2
#: The catalog's `CharacterTier`s, in the order the hall stacks them.
TIERS = ("MainHall", "Basement", "Giant")
CEILING_PX = 16
FLOOR_THICKNESS_PX = 16
HALL_WORLD_X = 40000  # to the right of every existing level (rightmost is x=39024)
HALL_WORLD_Y = 0


#: Slots the DOOR owns, at the start of the hub-entry floor.
#:
#: characters from overlapping the door. Currently robot v3 overlaps the door."*
#: He is exactly right and the arithmetic says why: the door is a 48px zone at
#: x=24, and slot 0 centres a 32px NPC at x=64 — so the first pedestal on the
#: entry floor stood in the doorway, whoever the catalog happened to list first.
#: The whole first column is reserved rather than the pedestal being nudged,
#: because a nudge is a number that has to be re-checked every time the door,
#: the spawn point or the slot width moves.
DOOR_RESERVED_SLOTS = 1


def main_floors_for(main_count: int) -> int:
    """Main-hall floors needed to seat `main_count` pedestals — ceil-divide by
    the per-floor slot count. At least 1 so the hub-entry floor always exists.

    ⚠ the door's reserved slots count against the total: they occupy real
    columns, so a roster that exactly filled the last floor before now needs one
    more."""
    return max(1, -(-(main_count + DOOR_RESERVED_SLOTS) // MAIN_SLOTS_PER_FLOOR))


def basement_rows_for(basement_count: int) -> int:
    """Basement rows needed to seat `basement_count` pedestals. At least 1 so
    there is always a terminal basement floor even with no basement entries."""
    return max(1, -(-basement_count // BASEMENT_SLOTS_PER_ROW))


def giant_rows_for(giant_count: int) -> int:
    """Giant rows needed below the basement. None when there are no giants: the
    basement's last row is then the hall's floor."""
    return -(-giant_count // GIANT_SLOTS_PER_ROW)


def derived_dims(main_count: int, basement_count: int, giant_count: int = 0) -> tuple[int, int]:
    """Return (pxWid, pxHei) sized to seat exactly `main_count` main-hall,
    `basement_count` basement and `giant_count` giant pedestals. The hall grows
    to fit any roster; there is no fixed floor/row cap."""
    width = HALL_WIDTH_PX
    main_section = main_floors_for(main_count) * MAIN_SLOT_HEIGHT_PX
    basement_section = basement_rows_for(basement_count) * BASEMENT_SLOT_HEIGHT_PX
    giant_section = giant_rows_for(giant_count) * GIANT_SLOT_HEIGHT_PX
    height = (
        CEILING_PX
        + main_section
        + FLOOR_THICKNESS_PX
        + basement_section
        + FLOOR_THICKNESS_PX
        + (giant_section + FLOOR_THICKNESS_PX if giant_section else 0)
    )
    return width, height


def _named_map_body(catalog_text: str, field_name: str) -> str:
    """Return the balanced RON map body for a top-level named field.

    The catalog contains several sibling maps whose rows intentionally share
    the same indentation. Hall generation must inspect only ``characters``;
    scanning the whole file would mistake brain/action preset ids for spawnable
    character ids. This small balanced-brace scanner keeps the generator
    dependency-light while making that ownership boundary explicit.
    """
    field = re.search(
        rf"(?m)^ {{4}}{re.escape(field_name)}\s*:\s*\{{",
        catalog_text,
    )
    if field is None:
        raise ValueError(f"catalog is missing top-level {field_name!r} map")

    open_brace = catalog_text.find("{", field.start(), field.end())
    depth = 0
    in_string = False
    escaped = False
    in_line_comment = False
    for index in range(open_brace, len(catalog_text)):
        char = catalog_text[index]
        next_char = catalog_text[index + 1] if index + 1 < len(catalog_text) else ""

        if in_line_comment:
            if char == "\n":
                in_line_comment = False
            continue
        if in_string:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                in_string = False
            continue
        if char == '"':
            in_string = True
            continue
        if char == "/" and next_char == "/":
            in_line_comment = True
            continue
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return catalog_text[open_brace + 1 : index]

    raise ValueError(f"catalog has unterminated top-level {field_name!r} map")


def parse_catalog(
    catalog_text: str,
) -> tuple[list[str], list[str], dict[str, str]]:
    """Read the catalog file and return:

      (main_hall_ids_in_order, basement_ids_in_order, hall_dialogue_id_for_id)

    Display names are NOT read here: each pedestal's name is drawn by the
    actor nameplate system (which reads the character's own identity), so the
    hall no longer authors redundant `DebugLabel` overlays.

    This intentionally scans only the catalog's top-level ``characters`` map
    rather than importing the optional ``python-ron`` extension. The Hall
    generator needs just three stable fields (id, tier, Hall dialogue id), and
    all three are authored in a rigid top-level shape. Keeping this path
    dependency-light lets adding a character regenerate the Hall in any normal
    Python environment while the Rust runtime remains the authority for full
    catalog deserialization.
    """
    characters_text = _named_map_body(catalog_text, "characters")
    entry_pat = re.compile(
        r'^ {8}"(?P<id>[a-z0-9_]+)"\s*:\s*\(', re.MULTILINE
    )
    matches = list(entry_pat.finditer(characters_text))
    ids = [match.group("id") for match in matches]
    tiers: dict[str, str] = {}
    hall_dialogue_ids: dict[str, str] = {}
    forms: set[str] = set()
    for idx, match in enumerate(matches):
        cid = match.group("id")
        end = (
            matches[idx + 1].start()
            if idx + 1 < len(matches)
            else len(characters_text)
        )
        window = characters_text[match.end() : end]
        tm = re.search(r"tier:\s*([A-Za-z_]+)", window)
        tiers[cid] = tm.group(1) if tm else "MainHall"
        # An unknown tier used to seat the character nowhere, silently.
        if tiers[cid] not in TIERS:
            raise ValueError(f"{cid!r} has tier {tiers[cid]!r}; the Hall seats {TIERS}")
        hm = re.search(r'hall_dialogue_id:\s*Some\(\s*"([^"]+)"\s*\)', window)
        if hm:
            hall_dialogue_ids[cid] = hm.group(1)
        # A look of another character (`form_of`) has no place of its own:
        # the Hall shows it on its character's body (`<<transform>>` in that
        # character's conversation).
        fm = re.search(r'^\s*form_of:\s*Some\(\s*"([^"]+)"\s*\)', window, re.MULTILINE)
        if fm:
            forms.add(cid)
        # A part of a multipart character (`part_of`: a limb, the body a
        # fight draws with no limbs) has no place either: the Hall has one
        # stand for each semantic identity of a character.
        if re.search(r'^\s*part_of:\s*Some\(\s*"([^"]+)"\s*\)', window, re.MULTILINE):
            forms.add(cid)

    ids = [cid for cid in ids if cid not in forms]
    main = [cid for cid in ids if tiers[cid] == "MainHall"]
    basement = [cid for cid in ids if tiers[cid] == "Basement"]
    giants = [cid for cid in ids if tiers[cid] == "Giant"]
    return main, basement, giants, hall_dialogue_ids


def make_entity(
    type_name: str, px: tuple[int, int], size: tuple[int, int], fields: dict[str, Any]
) -> dict:
    return {
        "type": type_name,
        "px": [px[0], px[1]],
        "size": [size[0], size[1]],
        "fields": fields,
    }


def build_spec(
    main_ids: list[str],
    basement_ids: list[str],
    hall_dialogue_ids: dict[str, str] | None = None,
    giant_ids: list[str] | None = None,
) -> dict:
    hall_dialogue_ids = hall_dialogue_ids or {}
    giant_ids = giant_ids or []
    # Floors/rows are SIZED to the roster (grows to fit any character count).
    main_floors = main_floors_for(len(main_ids))
    basement_rows = basement_rows_for(len(basement_ids))
    giant_rows = giant_rows_for(len(giant_ids))
    px_wid, px_hei = derived_dims(len(main_ids), len(basement_ids), len(giant_ids))

    # --- Compute slot positions ---
    # Floor 1 is the lowest main floor (hub entry); Floor N is the
    # top floor (newest / overflow). We lay out floors top to bottom
    # in screen-space (y=0 is top).
    main_section_top = CEILING_PX
    basement_section_top = (
        main_section_top + main_floors * MAIN_SLOT_HEIGHT_PX + FLOOR_THICKNESS_PX
    )
    giant_section_top = (
        basement_section_top + basement_rows * BASEMENT_SLOT_HEIGHT_PX + FLOOR_THICKNESS_PX
    )

    # Floor index 0 is top (Floor N), floor index main_floors - 1 is bottom (Floor 1).
    # We pack main_ids starting at Floor 1 (bottom-most), left to right,
    # so the first catalog entry sits at the hub-entry floor.
    def main_slot_world_xy(slot_index: int) -> tuple[int, int, int, int]:
        """Return (px_x, px_y, px_w, px_h) for slot # slot_index."""
        floor_from_bottom = slot_index // MAIN_SLOTS_PER_FLOOR
        col_in_floor = slot_index % MAIN_SLOTS_PER_FLOOR
        floor_index_from_top = main_floors - 1 - floor_from_bottom
        slot_top_y = main_section_top + floor_index_from_top * MAIN_SLOT_HEIGHT_PX
        slot_left_x = col_in_floor * MAIN_SLOT_WIDTH_PX
        return (slot_left_x, slot_top_y, MAIN_SLOT_WIDTH_PX, MAIN_SLOT_HEIGHT_PX)

    def basement_slot_world_xy(slot_index: int) -> tuple[int, int, int, int]:
        row = slot_index // BASEMENT_SLOTS_PER_ROW
        col_in_row = slot_index % BASEMENT_SLOTS_PER_ROW
        slot_top_y = basement_section_top + row * BASEMENT_SLOT_HEIGHT_PX
        slot_left_x = col_in_row * BASEMENT_SLOT_WIDTH_PX
        return (
            slot_left_x,
            slot_top_y,
            BASEMENT_SLOT_WIDTH_PX,
            BASEMENT_SLOT_HEIGHT_PX,
        )

    def giant_slot_world_xy(slot_index: int) -> tuple[int, int, int, int]:
        row = slot_index // GIANT_SLOTS_PER_ROW
        col_in_row = slot_index % GIANT_SLOTS_PER_ROW
        slot_top_y = giant_section_top + row * GIANT_SLOT_HEIGHT_PX
        slot_left_x = col_in_row * GIANT_SLOT_WIDTH_PX
        return (slot_left_x, slot_top_y, GIANT_SLOT_WIDTH_PX, GIANT_SLOT_HEIGHT_PX)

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
    # Bottom floor (under the basement).
    entities.append(
        make_entity(
            "Solid",
            (0, px_hei - FLOOR_THICKNESS_PX),
            (px_wid, FLOOR_THICKNESS_PX),
            {"name": "hall_floor"},
        )
    )
    # Left + right walls.
    entities.append(
        make_entity(
            "Solid",
            (0, 0),
            (16, px_hei),
            {"name": "hall_left_wall"},
        )
    )
    entities.append(
        make_entity(
            "Solid",
            (px_wid - 16, 0),
            (16, px_hei),
            {"name": "hall_right_wall"},
        )
    )

    # --- Main-hall floor surfaces (OneWayPlatform between floors) ---
    # Between Floor i (from top) and Floor i+1 sits a OneWayPlatform
    # with a center gap for ladder drop. The bottom-most floor
    # (Floor 1, the hub-entry floor) is a Solid so the player has
    # something to land on.
    # We have `main_floors` floors; that's main_floors - 1 platforms
    # *between* floors, plus the solid floor of Floor 1.
    for i in range(main_floors - 1):
        floor_top_index = i  # from top
        platform_y = main_section_top + (floor_top_index + 1) * MAIN_SLOT_HEIGHT_PX
        # Solid left half + solid right half with a gap in the middle
        # for the ladder column. The ladder is at x = 1024-32..1024+32.
        gap_w = 96
        gap_x = (px_wid - gap_w) // 2
        # Left segment.
        entities.append(
            make_entity(
                "OneWayPlatform",
                (16, platform_y),
                (gap_x - 16, 16),
                {"name": f"floor_platform_{i + 1}_left"},
            )
        )
        # Right segment.
        entities.append(
            make_entity(
                "OneWayPlatform",
                (gap_x + gap_w, platform_y),
                (px_wid - 16 - (gap_x + gap_w), 16),
                {"name": f"floor_platform_{i + 1}_right"},
            )
        )
    # Solid floor under Floor 1 (the bottom of the main section).
    floor1_top = main_section_top + main_floors * MAIN_SLOT_HEIGHT_PX
    drop_hole_w = 96
    drop_hole_x = (px_wid - drop_hole_w) // 2
    entities.append(
        make_entity(
            "Solid",
            (16, floor1_top),
            (drop_hole_x - 16, FLOOR_THICKNESS_PX),
            {"name": "floor_1_solid_left"},
        )
    )
    entities.append(
        make_entity(
            "Solid",
            (drop_hole_x + drop_hole_w, floor1_top),
            (px_wid - 16 - (drop_hole_x + drop_hole_w), FLOOR_THICKNESS_PX),
            {"name": "floor_1_solid_right"},
        )
    )

    # --- Basement floors: one platform per basement row so each
    # boss/large-character pedestal has something to stand on.
    # Without these the wide bosses (gnu_ton, trex_enemy) render
    # mid-air with the next row's sprite below them. Floor top is
    # placed at the slot's foot_y so the sprite's foot anchor lands
    # flush on the surface.
    #
    # Each floor is split into two Solid segments with a center
    # drop-through gap so the player can navigate down to lower
    # rows. The bottom-most basement row's floor stays whole as
    # the room's terminal floor.
    basement_floor_thickness = 16
    drop_hole_w = 96
    drop_hole_x = (px_wid - drop_hole_w) // 2
    lower_rows = [
        (f"basement_row_{row + 1}", basement_section_top + (row + 1) * BASEMENT_SLOT_HEIGHT_PX)
        for row in range(basement_rows)
    ] + [
        (f"giant_row_{row + 1}", giant_section_top + (row + 1) * GIANT_SLOT_HEIGHT_PX)
        for row in range(giant_rows)
    ]
    for index, (row_name, floor_top_y) in enumerate(lower_rows):
        is_last_row = index == len(lower_rows) - 1
        if is_last_row:
            # Terminal floor — no drop hole.
            entities.append(
                make_entity(
                    "Solid",
                    (16, floor_top_y),
                    (px_wid - 32, basement_floor_thickness),
                    {"name": f"{row_name}_floor"},
                )
            )
        else:
            # Two-segment floor with a center drop hole.
            entities.append(
                make_entity(
                    "Solid",
                    (16, floor_top_y),
                    (drop_hole_x - 16, basement_floor_thickness),
                    {"name": f"{row_name}_floor_left"},
                )
            )
            entities.append(
                make_entity(
                    "Solid",
                    (drop_hole_x + drop_hole_w, floor_top_y),
                    (
                        px_wid - 16 - (drop_hole_x + drop_hole_w),
                        basement_floor_thickness,
                    ),
                    {"name": f"{row_name}_floor_right"},
                )
            )

    # --- PlayerStart at the hub-entry floor (left side) ---
    floor1_slot_y = main_section_top + (main_floors - 1) * MAIN_SLOT_HEIGHT_PX
    entities.append(
        make_entity(
            "PlayerStart",
            (96, floor1_slot_y + MAIN_SLOT_HEIGHT_PX - 48),
            (28, 46),
            {"name": "hall_spawn"},
        )
    )

    # --- LoadingZone door back to the hub ---
    # Hall door targets the `central_hub_complex` active area (the
    # logical group covering main hub + basement). hall_of_bosses
    # uses the same target.
    entities.append(
        make_entity(
            "LoadingZone",
            (24, floor1_slot_y + MAIN_SLOT_HEIGHT_PX - 96),
            (48, 96),
            {
                "id": "hall_of_characters_entry",
                # The name a player reads on the door, not the zone id.
                "name": "to central hub",
                "activation": "Door",
                "target_room": "central_hub_complex",
                "target_zone": "hall_of_characters_door",
                "bidirectional": True,
            },
        )
    )

    # --- NPC pedestals for each MainHall entry ---
    # No capacity cap: `main_floors` was sized to hold every entry, so the hall
    # grows to fit the roster rather than dropping trailing characters.
    for slot_index, cid in enumerate(main_ids):
        # shifted past the door's reserved column, so the first character
        # in the catalog stands beside the doorway rather than in it.
        x, y, w, h = main_slot_world_xy(slot_index + DOOR_RESERVED_SLOTS)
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
    lower_pedestals = [(cid, basement_slot_world_xy(i)) for i, cid in enumerate(basement_ids)] + [
        (cid, giant_slot_world_xy(i)) for i, cid in enumerate(giant_ids)
    ]
    for cid, (x, y, w, h) in lower_pedestals:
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
                "id": "hall_of_characters_camera",
                "name": "hall_of_characters_camera",
                "mode": "Default",
            },
        )
    )

    spec = {
        "id": "hall_of_characters",
        "level_id": "hall_of_characters",
        "world_x": HALL_WORLD_X,
        "world_y": HALL_WORLD_Y,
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
        # No `connect_to`: the hub-side door (`hall_of_characters_door` in
        # central_hub_main) is permanent hand-authored content in sandbox.ldtk.
        # The hall's own `hall_of_characters_entry` zone (authored above in
        # `entities`) cross-targets the hub; the runtime merge resolves it the
        # same way it resolves the cut-rope arena's door. Emitting connect_to
        # here would make `area create` try to insert a reciprocal into
        # central_hub_main, which does not live in this dedicated file.
        "entities": entities,
    }
    return spec


HEADER = """\
// Hall of Characters — auto-generated.
//
// One pedestal per character_catalog.ron entry. Stress-tests entity
// counts, verifies every catalog id resolves to a sprite, and serves
// as a visual sanity gallery: walking the hall confirms every
// character a future Ambition game might spawn is wired through the
// catalog.
//
// This file is GENERATED. Edit
// `tools/ambition_ldtk_tools/ambition_ldtk_tools/generate_hall_of_characters.py`
// or the catalog instead.

"""


# The catalogs of the other games the hub ships (`game/ambition_app/src/app/
# hub_games.rs`: Sanic, Mary-O, Smash, and the versus arena in the app's own
# catalog). Their rows are not in ambition_content's catalog, so the tier scan
# of that file never sees them; every row of these files is exhibited too
# ([`provider_hall_entries`]). At runtime each id resolves against the App-local
# ASSEMBLED catalog. A game outside the hub (the pocket and twintrack demos) is
# not listed.
PROVIDER_CATALOGS: list[Path] = [
    REPO_ROOT / "game" / game / "assets" / "data" / "character_catalog.ron"
    for game in ("ambition_demo_sanic", "ambition_demo_mary_o", "ambition_demo_smash", "ambition_app")
]


def catalog_manifests(catalog_text: str) -> dict[str, str]:
    """Each top-level ``characters`` row's sheet manifest, by id."""
    characters_text = _named_map_body(catalog_text, "characters")
    entry_pat = re.compile(r'^ {8}"(?P<id>[a-z0-9_]+)"\s*:\s*\(', re.MULTILINE)
    matches = list(entry_pat.finditer(characters_text))
    manifests: dict[str, str] = {}
    for idx, match in enumerate(matches):
        end = matches[idx + 1].start() if idx + 1 < len(matches) else len(characters_text)
        found = re.search(r'manifest:\s*"([^"]+)"', characters_text[match.end() : end])
        if found:
            manifests[match.group("id")] = found.group(1)
    return manifests


def provider_hall_entries(content_text: str, provider_texts: list[str]) -> list[tuple[str, str, str | None]]:
    """Every row of the other games' catalogs that the Hall exhibits, as
    ``(character_id, tier, hall_dialogue_id)``, in file order.

    A transformation or a part (`form_of`, `part_of`) is not one
    (``parse_catalog``). Nor is a STAND-IN: a row that wears the sheet of a
    character already exhibited (Smash's duelists wear the player robots'
    sheets, Sanic's base badnik wears Mary-O's AI Slop) is that character,
    and the Hall has one stand for each. A row's Hall conversation
    (`hall_dialogue_id`) is bound when it names one; an exhibit without one
    speaks its barks, as most do (`the_full_hall_validates_...`).
    """
    worn = set(catalog_manifests(content_text).values())
    entries: list[tuple[str, str, str | None]] = []
    for text in provider_texts:
        main, basement, giants, dialogue_ids = parse_catalog(text)
        manifests = catalog_manifests(text)
        tier_of = {cid: "MainHall" for cid in main} | {cid: "Basement" for cid in basement}
        for cid in main + basement:
            manifest = manifests.get(cid)
            if manifest is not None and manifest in worn:
                continue
            if manifest is not None:
                worn.add(manifest)
            entries.append((cid, tier_of[cid], dialogue_ids.get(cid)))
        if giants:
            raise ValueError(f"provider rows {giants!r} are Giant tier; providers seat MainHall or Basement")
    return entries


def merge_provider_entries(
    main_ids: list[str],
    basement_ids: list[str],
    hall_dialogue_ids: dict[str, str],
    provider_entries: list[tuple[str, str, str | None]],
) -> tuple[list[str], list[str], dict[str, str]]:
    """Append authored provider-owned exhibits and their Hall dialogue binding.

    The provider rows live in separate Rust-embedded catalog fragments, so this
    cross-provider exhibit list is the Hall generator's only build-time view of
    them. Runtime integration tests compare each generated binding against the
    assembled catalog row, making any duplicate metadata drift fail loudly.

    Skips an id already present in either section, so a native catalog row and
    a provider reference never double up. Ordering is stable: catalog entries
    first (in file order), then provider entries in authored order.
    """
    seen = set(main_ids) | set(basement_ids)
    for cid, tier, dialogue_id in provider_entries:
        if tier not in ("MainHall", "Basement"):
            raise ValueError(f"provider exhibit {cid!r} has tier {tier!r}; providers seat MainHall or Basement")
        existing = hall_dialogue_ids.get(cid)
        if existing is not None and dialogue_id is not None and existing != dialogue_id:
            raise ValueError(
                f"provider Hall dialogue mismatch for {cid!r}: "
                f"catalog={existing!r}, exhibit={dialogue_id!r}"
            )
        if dialogue_id is not None:
            hall_dialogue_ids[cid] = dialogue_id
        if cid in seen:
            continue
        seen.add(cid)
        if tier == "Basement":
            basement_ids.append(cid)
        else:
            main_ids.append(cid)
    return main_ids, basement_ids, hall_dialogue_ids


def parse_wings(order_text: str) -> list[tuple[str, list[str]]]:
    """The wings of an order file: ``[name]`` lines, each followed by its ids,
    one a line; ``#`` starts a comment. An id named twice is an error."""
    wings: list[tuple[str, list[str]]] = []
    seen: set[str] = set()
    for raw in order_text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            wings.append((line[1:-1].strip(), []))
            continue
        if not wings:
            raise ValueError(f"{line!r} is named before any [wing]")
        if line in seen:
            raise ValueError(f"{line!r} is named twice in the Hall order")
        seen.add(line)
        wings[-1][1].append(line)
    return wings


def order_by_wings(ids: list[str], wings: list[tuple[str, list[str]]]) -> tuple[list[str], list[str]]:
    """``ids`` in wing order, then the ids no wing names in their own order.
    Returns the ordered list and those unnamed ids. A wing may name ids that
    are not in ``ids`` (another floor's, or a character since removed)."""
    rank = {cid: index for index, cid in enumerate(cid for _name, members in wings for cid in members)}
    named = sorted((cid for cid in ids if cid in rank), key=rank.__getitem__)
    unnamed = [cid for cid in ids if cid not in rank]
    return named + unnamed, unnamed


def assemble_hall(
    catalog_text: str, provider_texts: list[str], order_text: str
) -> tuple[list[str], list[str], list[str], dict[str, str], list[str]]:
    """Every exhibit, seated: ``(main, basement, giants, hall_dialogue_ids,
    unnamed)``. Each floor's ids are in wing order, then the ``unnamed`` ones
    (no wing names them) in catalog order."""
    main_ids, basement_ids, giant_ids, hall_dialogue_ids = parse_catalog(catalog_text)
    main_ids, basement_ids, hall_dialogue_ids = merge_provider_entries(
        main_ids, basement_ids, hall_dialogue_ids, provider_hall_entries(catalog_text, provider_texts)
    )
    wings = parse_wings(order_text)
    unnamed: list[str] = []
    for ids in (main_ids, basement_ids, giant_ids):
        ordered, missing = order_by_wings(ids, wings)
        ids[:] = ordered
        unnamed += missing
    return main_ids, basement_ids, giant_ids, hall_dialogue_ids, unnamed


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=CATALOG_PATH)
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
    parser.add_argument("--print-summary", action="store_true")
    args = parser.parse_args(argv)

    from .ron_parse import dumps as ron_dumps

    main_ids, basement_ids, giant_ids, hall_dialogue_ids, unnamed = assemble_hall(
        args.catalog.read_text(),
        [path.read_text() for path in PROVIDER_CATALOGS],
        args.order.read_text(),
    )
    if unnamed:
        print(
            f"hall: {len(unnamed)} exhibit(s) no wing of {args.order.name} names, seated last: "
            + ", ".join(unnamed),
            file=sys.stderr,
        )
    spec = build_spec(main_ids, basement_ids, hall_dialogue_ids, giant_ids)
    out_text = HEADER + ron_dumps(spec)
    args.out.write_text(out_text)

    applied = False
    if not args.spec_only:
        applied = _apply_to_dedicated_ldtk(args.out, args.ldtk, spec)

    if args.print_summary:
        px_wid, px_hei = derived_dims(len(main_ids), len(basement_ids), len(giant_ids))
        print(f"hall: {px_wid}x{px_hei} px")
        print(
            f"  main_hall entries: {len(main_ids)} "
            f"({main_floors_for(len(main_ids))} floors x {MAIN_SLOTS_PER_FLOOR} slots)"
        )
        print(
            f"  basement entries:  {len(basement_ids)} "
            f"({basement_rows_for(len(basement_ids))} rows x {BASEMENT_SLOTS_PER_ROW} slots)"
        )
        print(
            f"  giant entries:     {len(giant_ids)} "
            f"({giant_rows_for(len(giant_ids))} rows x {GIANT_SLOTS_PER_ROW} slots)"
        )
        print(f"  spec written to:   {args.out}")
        if applied:
            print(f"  ldtk written to:   {args.ldtk}")
    return 0


def _apply_to_dedicated_ldtk(
    spec_path: Path, ldtk_path: Path, spec_data: dict[str, Any] | None = None
) -> bool:
    """Scaffold the dedicated hall `.ldtk` (clone defs from sandbox.ldtk) if it
    does not exist yet, then (re)build the hall level inside it from `spec_path`.

    Idempotent: re-running overwrites the single hall level wholesale via
    `area create --replace-existing`, never touching sandbox.ldtk. Returns True
    on success.
    """
    from ambition_ldtk_tools import area_authoring, world_init

    if not ldtk_path.exists():
        print(f"scaffolding new secondary world: {ldtk_path}")
        rc = world_init.main([str(ldtk_path), "--identifier", HALL_LDTK_IDENTIFIER])
        if rc != 0:
            print(f"error: world init failed (rc={rc})", file=sys.stderr)
            return False

    # `--no-repair`: `write_project` already emits canonical editor-style JSON,
    # so no repair pass is needed. We skip the bundled validate because it runs
    # the file in isolation and would flag the hall's `hall_of_characters_entry`
    # zone (which legitimately cross-targets the hub in sandbox.ldtk) as an
    # "unknown room" false positive. The authoritative check is
    # `validate <hall> --secondary-world <sandbox>` (see the regen recipe).
    # Area authoring accepts JSON for generated specs.  Feed it the in-memory
    # spec through a temporary JSON file so this deterministic generator does
    # not require the optional native ``python-ron`` parser merely to read back
    # the RON it just wrote.  Hand-authored RON remains canonical on disk.
    temp_path: Path | None = None
    authoring_spec = spec_path
    if spec_data is not None:
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".json", prefix="hall_of_characters_", delete=False
        ) as file:
            json.dump(spec_data, file, indent=2)
            file.write("\n")
            temp_path = Path(file.name)
        authoring_spec = temp_path
    try:
        rc = area_authoring.main(
            [
                str(authoring_spec),
                "--ldtk",
                str(ldtk_path),
                "--replace-existing",
                "--no-repair",
            ]
        )
    finally:
        if temp_path is not None:
            temp_path.unlink(missing_ok=True)
    if rc != 0:
        print(f"error: area create into {ldtk_path} failed (rc={rc})", file=sys.stderr)
        return False
    # Record the level as this generator left it, as `district_kit` does
    # for a district: without the record, the next run read its own last
    # build as a hand edit and refused to replace it.
    from ambition_ldtk_tools import generated_record

    generated_record.record(ldtk_path, [str((spec_data or {}).get("level_id", "hall_of_characters"))])
    return True


if __name__ == "__main__":
    sys.exit(main())
