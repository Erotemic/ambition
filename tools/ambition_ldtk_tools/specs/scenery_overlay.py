#!/usr/bin/env python3
"""Add scenery to rooms whose LDtk level is edited in place.

    python specs/scenery_overlay.py           # prints what it would add
    python specs/scenery_overlay.py --apply   # adds what is missing
    python specs/scenery_overlay.py --apply science.ldtk   # ... to one world

Run it from `tools/ambition_ldtk_tools`.

Some rooms' generators are older than their levels: the level was edited in
the LDtk after (gate terminals, water, enemies tuned), so regenerating the
room would undo that (2026-10-30: the primeval generator's `--apply`
moved and dropped enemies, a gate terminal and the water). Their scenery is
ADDED instead: one `Prop` per piece of art, over the art's body box, and
signs and residents, each added once (by its name).
"""
from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from district_kit import WORLDS, add_entities  # noqa: E402
from district_scenery import body_box, pixels_per_unit  # noqa: E402

GENERATOR = "specs/scenery_overlay.py"

#: World file -> level -> [(kind, frame x, frame y)], furthest back first. The
#: numbers are the art's (its `PIECES` frames); change them with it.
OVERLAYS = {
    "dinosaur.ldtk": {
        "primeval_tyrant_hall": [("primeval_tyrant_hall_room", 0, 0)],
        # Along the trail (`targets/props/jungle_props.py`): each piece stands
        # on the floor at the foot of its frame (y 480; the canopy's 672).
        "primeval_trailhead": [("jungle_fern_clump", 700, 360), ("jungle_fallen_log", 900, 420), ("jungle_ranger_hut", 470, 330)],
        "primeval_run": [("jungle_idol_head", 600, 370), ("jungle_fern_clump", 1500, 360), ("jungle_ribcage", 2350, 360)],
        "primeval_rookery": [("jungle_nest", 980, 410), ("jungle_nest", 1320, 410), ("jungle_fern_clump", 2100, 360), ("jungle_fallen_log", 2300, 420),
                             # The birdwatcher's hide (`primeval_rookery_props.py`, room coordinates).
                             ("rookery_hide", 1470, 306)],
        "primeval_ridge": [("jungle_ribcage", 600, 360), ("jungle_idol_head", 2200, 370), ("jungle_fern_clump", 2650, 360)],
        "primeval_canopy": [("jungle_fallen_log", 700, 612), ("jungle_fern_clump", 450, 552), ("jungle_nest", 1500, 602)],
    },
    "pirates_and_ninjas.ldtk": {
        # The clan's hall (`targets/props/shadow_dojo_props.py`): the scrolls
        # hang on posts, and the lanterns from the beam at y 58.
        "ninja_dojo": [*[("dojo_wall_bay", 160 * n, 0) for n in range(8)],
                       ("dojo_practice_floor", 384, 512), ("dojo_step_wide", 288, 560), ("dojo_step_narrow", 672, 560),
                       ("dojo_sword_rack", 130, 482), ("dojo_staff_rack", 402, 386),
                       ("dojo_shrine", 832, 542), ("dojo_bonsai", 843, 467), ("dojo_gong", 936, 396),
                       ("dojo_kata_scroll", 611, 230), ("dojo_corrected_scroll", 1091, 190),
                       *[("dojo_paper_lantern", x - 48, 58) for x in (80, 400, 720, 1200)],
                       ("dojo_feathers", 1108, 570)],
        "pirate_sky_lookout": [("sky_lookout_deck", 0, 190)],
    },
    "evil.ldtk": {
        "evil_gate_forest": [("evil_forest_roadside", 430, 260)],
    },
    "science.ldtk": {
        # One drawing in two frames (`targets/props/orbital_spur_props.py`).
        "orbital_station_damaged_spur": [("spur_west", 16, 64), ("spur_east", 1272, 64)],
        "orbital_station_observation_deck": [("obs_deck_window", 16, 48)],
        "orbital_station_service_deck": [("svc_clutter", 1290, 560)],
        # One drawing in two frames (`targets/props/orbital_spoke_props.py`).
        "orbital_station_spoke": [("spoke_west", 16, 120), ("spoke_east", 1592, 120)],
    },
}


#: World file -> level -> [(name, x, y, text, width)]: lines of writing
#: (`DebugLabel`) with their middle over x, each added once (by its name).
SIGNS = {
    "dinosaur.ldtk": {
        "primeval_rookery": [("rookery_sign_hide", 1550, 280, "HIDE: quiet, please. The penguins are shy.", 420)],
        "primeval_trailhead": [("trailhead_sign_path", 1200, 260, "STAY ON THE PATH. The path is also not safe.", 420)],
        "primeval_run": [("run_sign", 760, 300, "THE RUN: it is called this for a reason", 380)],
        "primeval_ridge": [("ridge_sign", 1000, 300, "RIDGE ROAD: mind the edge. The edge does not mind you.", 460)],
        "primeval_canopy": [("canopy_sign", 1000, 300, "THE CANOPY: you are in the trees now. So is everything else.", 480)],
    },
    "pirates_and_ninjas.ldtk": {
        "pirate_sky_lookout": [
            ("sky_lookout_sign_parking", 830, 640, "SHARK PARKING: extinguish before boarding", 420),
            ("sky_lookout_sign_nest", 1056, 300, "CROW'S NEST: no crows. Some parrots.", 380),
            ("sky_lookout_sign_perch", 210, 390, "THE CAPTAIN'S PERCH (the captain is out)", 400),
            ("sky_lookout_sign_cannon", 1100, 590, "ANTI-SHARK GUN: aim up, mostly", 340),
        ],
    },
    "science.ldtk": {
        "orbital_station_service_deck": [
            ("service_sign_incident", 1885, 550, "DAYS WITHOUT INCIDENT:", 260),
            ("service_sign_dock", 1800, 690, "ROBOTS: CHARGE HERE (do not charge the crew)", 420),
            ("service_sign_snacks", 1562, 616, "SNACKS: weightless, not priceless", 320),
        ],
    },
}


#: World file -> level -> [(character, dialogue node, x of the middle,
#: floor)]: residents who stand and talk (`NpcSpawn`), each added once (by
#: its dialogue node).
RESIDENTS = {
    "dinosaur.ldtk": {
        "primeval_trailhead": [("npc_primeval_brandvold", "primeval_brandvold", 760, 480)],
        "primeval_rookery": [("npc_primeval_twitchell", "primeval_twitchell", 1720, 480)],
    },
}


#: World file -> level -> [(name, x, the top of what it stands on, reward)]:
#: chests, each added once (by its name). On the trail, each on the room's
#: highest ledge: a reward for the climb.
CHESTS = {
    "dinosaur.ldtk": {
        "primeval_trailhead": [("a ranger's lost lunch", 1110, 384, "health:2")],
        "primeval_run": [("a nest of something large", 1460, 336, "currency:25")],
        "primeval_ridge": [("a fossil hunter's cache", 2590, 336, "currency:30")],
        "primeval_canopy": [("an egg the size of a chest", 1300, 416, "currency:40")],
    },
}


def chest_yaml(level_id: str, chests: list) -> str:
    rows = [f"""  - type: ChestSpawn
    px: [{x}, {top - 58}]
    size: [76, 58]
    fields:
      name: "{name}"
      reward: '{reward}'""" for name, x, top, reward in chests]
    return f"# Chests of {level_id}. Written by {GENERATOR}.\nlevel_id: {level_id}\nentities:\n" + "\n".join(rows) + "\n"


def resident_yaml(level_id: str, residents: list) -> str:
    rows = [f"""  - type: NpcSpawn
    px: [{x - 16}, {floor - 64}]
    size: [32, 64]
    fields:
      character_id: {character}
      dialogue_id: {dialogue}
      prompt: Talk
      brain_override: stand_still""" for character, dialogue, x, floor in residents]
    return f"# Residents of {level_id}. Written by {GENERATOR}.\nlevel_id: {level_id}\nentities:\n" + "\n".join(rows) + "\n"


def sign_yaml(level_id: str, signs: list) -> str:
    rows = [f"""  - type: DebugLabel
    px: [{x - w // 2}, {y}]
    size: [{w}, 24]
    fields:
      name: {name}
      text: "{text}"
      category: Custom""" for name, x, y, text, w in signs]
    return f"# Signs of {level_id}. Written by {GENERATOR}.\nlevel_id: {level_id}\nentities:\n" + "\n".join(rows) + "\n"


def overlay_name(level_id: str, kind: str, i: int) -> str:
    """A placed piece's name: the same piece is placed in many rooms, and
    twice in one, and the name is what says it is placed already. The first
    pieces placed (2026-10-30) were named `<kind>_overlay`: those keep it."""
    legacy = {("primeval_tyrant_hall", "primeval_tyrant_hall_room"), ("evil_gate_forest", "evil_forest_roadside")}
    return f"{kind}_overlay" if (level_id, kind) in legacy else f"{level_id}_{kind}_{i}"


def overlay_yaml(level_id: str, pieces: list[tuple[int, str, int, int]], default_px: float = 2.0) -> str:
    """The Props of `pieces`, each (its index in the room's list, kind,
    frame x, frame y): the index names it."""
    rows = []
    for i, kind, fx, fy in pieces:
        bx, by, bw, bh = body_box(kind)
        px = pixels_per_unit(kind) or default_px
        rows.append(f"""  - type: Prop
    px: [{round(fx + bx / px)}, {round(fy + by / px)}]
    size: [{max(1, round(bw / px))}, {max(1, round(bh / px))}]
    fields:
      name: {overlay_name(level_id, kind, i)}
      kind: {kind}""")
    return f"# Scenery of {level_id}. Written by {GENERATOR}.\nlevel_id: {level_id}\nentities:\n" + "\n".join(rows) + "\n"


def main(argv) -> int:
    # A world file named on the line limits the run to those worlds: a room
    # just regenerated is dressed without touching (or needing the art of)
    # the others.
    only = {arg for arg in argv if arg.endswith(".ldtk")}

    def chosen(table: dict) -> list:
        return [(world, levels) for world, levels in table.items() if not only or world in only]

    for world, levels in chosen(OVERLAYS):
        ldtk = WORLDS / world
        for level_id, pieces in levels.items():
            # Each piece is added once, by its own name: a piece appended to
            # a room's list later is added on its own.
            placed = ldtk.read_text()
            missing = [(i, *piece) for i, piece in enumerate(pieces) if f'"{overlay_name(level_id, piece[0], i)}"' not in placed]
            if "--apply" not in argv:
                print(f"{world} {level_id}: {len(pieces) - len(missing)} piece(s) present, would add {len(missing)}")
                continue
            if missing and (code := add_entities(overlay_yaml(level_id, missing), ldtk, HERE / f".{level_id}_scenery.yaml")):
                return code
    for world, levels in chosen(RESIDENTS):
        ldtk = WORLDS / world
        for level_id, residents in levels.items():
            first = f'"{residents[0][1]}"'
            if "--apply" not in argv:
                print(f"{world} {level_id}: {'present' if first in ldtk.read_text() else 'would add'} {len(residents)} resident(s)")
            elif code := add_entities(resident_yaml(level_id, residents), ldtk, HERE / f".{level_id}_residents.yaml", unless=first):
                return code
    for world, levels in chosen(SIGNS):
        ldtk = WORLDS / world
        for level_id, signs in levels.items():
            first = f'"{signs[0][0]}"'
            if "--apply" not in argv:
                print(f"{world} {level_id}: {'present' if first in ldtk.read_text() else 'would add'} {len(signs)} sign(s)")
            elif code := add_entities(sign_yaml(level_id, signs), ldtk, HERE / f".{level_id}_signs.yaml", unless=first):
                return code
    for world, levels in chosen(CHESTS):
        ldtk = WORLDS / world
        for level_id, chests in levels.items():
            placed = ldtk.read_text()
            missing = [c for c in chests if f'"{c[0]}"' not in placed]
            if "--apply" not in argv:
                print(f"{world} {level_id}: would add {len(missing)} chest(s)")
            elif missing and (code := add_entities(chest_yaml(level_id, missing), ldtk, HERE / f".{level_id}_chests.yaml")):
                return code
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
