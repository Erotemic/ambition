"""Smoke tests for `generate_hall_of_characters` — the hall generator
that reads the catalog and emits the LDtk area spec with one
pedestal per character.

Tests focus on pure helpers (no LDtk file IO) so they stay fast and
deterministic."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO_ROOT / "tools" / "ambition_ldtk_tools"))

from ambition_ldtk_tools.generate_hall_of_characters import (
    DOOR_RESERVED_SLOTS,  # noqa: E402
    BASEMENT_SLOTS_PER_ROW,
    BASEMENT_SLOT_HEIGHT_PX,
    BASEMENT_SLOT_WIDTH_PX,
    HALL_WIDTH_PX,
    MAIN_SLOTS_PER_FLOOR,
    MAIN_SLOT_HEIGHT_PX,
    MAIN_SLOT_WIDTH_PX,
    basement_rows_for,
    build_spec,
    derived_dims,
    main_floors_for,
    make_entity,
)
from asset_index import cast  # noqa: E402  (the generator put its directory on the path)


def _pack(repo: Path, game: str, catalog: str) -> None:
    """A hub game's pack: `pack.ron` declaring one catalog."""
    root = repo / dict(cast.HUB_GAMES)[game]
    (root / "data").mkdir(parents=True)
    (root / "pack.ron").write_text(
        f'(id: "{game}", namespace: "{game}_ns", sources: '
        '[(path: "data/character_catalog.ron", schema: "character_catalog", version: 1)])'
    )
    (root / "data" / "character_catalog.ron").write_text(catalog)


def _plan(repo: Path, catalogs: dict[str, str], order: str = "") -> "cast.HallPlan":
    for game, catalog in catalogs.items():
        _pack(repo, game, catalog)
    return cast.hall_plan(cast.roster(repo, "hosted", games=list(catalogs)), order)


def test_slot_widths_tile_the_hall():
    """Main + basement slot widths tile the fixed hall width exactly, so a
    row/floor is always full-width with no gap or overhang."""
    assert MAIN_SLOT_WIDTH_PX * MAIN_SLOTS_PER_FLOOR == HALL_WIDTH_PX
    assert BASEMENT_SLOT_WIDTH_PX * BASEMENT_SLOTS_PER_ROW == HALL_WIDTH_PX


def test_floors_and_rows_grow_to_fit_any_count():
    """The hall sizes its floors/rows to the roster — ceil-divide, min 1 — so
    ANY number of characters is accommodated without a capacity cap.

    ⚠ **the door's reserved columns count against the main hall.** They occupy
    real slots on the entry floor, so the main-hall arithmetic is
    `ceil((count + DOOR_RESERVED_SLOTS) / MAIN_SLOTS_PER_FLOOR)` and a roster
    that used to exactly fill its last floor now needs one more. This test
    asserted the pre-door numbers (96 → 6) and went red when the door landed;
    it is written against the CONSTANTS now, so the next change to either one
    moves the expectation with it instead of leaving a stale literal behind.
    The basement has no door and keeps the plain ceil-divide.
    """
    # A main-hall count that exactly fills N floors, reserved slots included.
    exact = 6 * MAIN_SLOTS_PER_FLOOR - DOOR_RESERVED_SLOTS
    assert main_floors_for(exact) == 6
    assert main_floors_for(MAIN_SLOTS_PER_FLOOR - DOOR_RESERVED_SLOTS) == 1
    assert basement_rows_for(3 * BASEMENT_SLOTS_PER_ROW) == 3
    # One past a full floor/row rounds UP so trailing characters still get a slot.
    assert main_floors_for(exact + 1) == 7
    assert basement_rows_for(3 * BASEMENT_SLOTS_PER_ROW - 1) == 3
    assert basement_rows_for(3 * BASEMENT_SLOTS_PER_ROW + 1) == 4
    # the reserved slots are the whole reason this is not a plain ceil-divide,
    # so assert the boundary they move rather than trusting the arithmetic above
    # to have exercised it.
    assert main_floors_for(exact + DOOR_RESERVED_SLOTS) == 7, (
        "a roster that exactly fills the floors WITHOUT the door still fits — "
        "the reserved columns are not being counted"
    )
    # Empty sections still yield one floor/row (the hub-entry / terminal floor).
    assert main_floors_for(0) == 1
    assert basement_rows_for(0) == 1


def test_derived_dims_sizes_to_the_roster():
    """`derived_dims(main, basement)` returns (width, height) sized to seat
    exactly the given counts + chrome — the hall grows taller as the roster
    grows, never capping."""
    main_count, basement_count = 106, 11
    width, height = derived_dims(main_count, basement_count)
    assert width == HALL_WIDTH_PX
    expected = (
        16
        + (main_floors_for(main_count) * MAIN_SLOT_HEIGHT_PX)
        + 16
        + (basement_rows_for(basement_count) * BASEMENT_SLOT_HEIGHT_PX)
        + 16
    )
    assert height == expected
    _, taller = derived_dims(main_count + MAIN_SLOTS_PER_FLOOR, basement_count)
    assert taller > height


def test_provider_exhibits_follow_the_first_games_and_bind_their_conversations(tmp_path):
    """Another hub game's rows are seated after Ambition's, by tier, with the
    Hall conversation a row names; a provider row may not be Giant."""
    plan = _plan(tmp_path, {
        "ambition": _catalog({"goblin": "sprites/goblin.ron", "robot": "sprites/robot.ron"}),
        "sanic": _catalog({"sanic": "sprites/sanic.ron"}, dialogue={"sanic": "hall_sanic"}),
    })
    assert plan.main == ["goblin", "robot", "sanic"]
    assert plan.dialogue == {"sanic": "hall_sanic"}
    with pytest.raises(ValueError, match="Giant"):
        _plan(tmp_path / "giant", {
            "ambition": _catalog({"robot": "sprites/robot.ron"}),
            "sanic": _catalog({"colossus": "sprites/colossus.ron"}, tier="Giant"),
        })


def test_every_pedestal_gets_the_explicit_stand_still_override():
    """Every generated Hall NpcSpawn (main-hall AND basement) carries an EXPLICIT
    `brain_override: "stand_still"`. That explicit preset — not a Hall room flag or
    inferred placement behaviour — is why a peaceful wanderer (a puppy slug) holds
    still on its pedestal. The Hall stays fully explicit."""
    spec = build_spec(["alpha", "beta", "gamma"], ["boss_one"], {})
    npc_entities = [e for e in spec["entities"] if e["type"] == "NpcSpawn"]
    # 3 main-hall + 1 basement pedestal.
    assert len(npc_entities) == 4
    for entity in npc_entities:
        assert entity["fields"]["brain_override"] == "stand_still", entity
        # The pedestal remains a real, complete NPC (identity + inspect prompt),
        # not a presentation-only exhibit.
        assert entity["fields"]["character_id"] in {"alpha", "beta", "gamma", "boss_one"}
        assert entity["fields"]["prompt"] == "Inspect"


def test_the_hall_reads_only_the_characters_map_in_order(tmp_path):
    catalog = r'''
(
    brain_presets: {
        "stand_still": StandStill,
    },
    action_set_presets: {
        "peaceful": (
            move_style: Walk,
            melee: None,
            ranged: None,
            special: None,
        ),
    },
    characters: {
        "alpha": (
            tier: MainHall,
            barks: (hall: ["hello {world}"]),
            hall_dialogue_id: Some("hall_alpha"),
        ),
        // A comment containing a brace must not terminate the map: }
        "beta": (
            tier: Basement,
            hall_dialogue_id: Some("hall_beta"),
        ),
        "gamma": (
            tier: MainHall,
        ),
    },
)
'''
    plan = _plan(tmp_path, {"ambition": catalog})
    main, basement, giants, dialogue = plan.main, plan.basement, plan.giants, plan.dialogue
    assert giants == []
    assert main == ["alpha", "gamma"]
    assert "peaceful" not in main
    assert "stand_still" not in main
    assert basement == ["beta"]
    assert dialogue == {"alpha": "hall_alpha", "beta": "hall_beta"}


def test_make_entity_shape():
    """The minimal LDtk entity helper produces the shape area_authoring
    expects."""
    entity = make_entity("Solid", (10, 20), (100, 16), {"name": "test_floor"})
    assert entity == {
        "type": "Solid",
        "px": [10, 20],
        "size": [100, 16],
        "fields": {"name": "test_floor"},
    }


def test_a_giant_stands_in_its_own_row_below_the_basement():
    """The giant gnu's horns are 760 px above the floor and it draws ~700 px
    wide. On a 128x192 main-hall pedestal it covered eight neighbours and
    several floors; a basement slot is too short for it. A `Giant` gets a row
    of its own at the very bottom, as tall as its horns."""
    spec = build_spec(["alpha"], ["boss_one"], {}, ["npc_giant_gnu"])
    npcs = {e["fields"]["character_id"]: e for e in spec["entities"] if e["type"] == "NpcSpawn"}
    assert set(npcs) == {"alpha", "boss_one", "npc_giant_gnu"}

    def feet(cid):
        e = npcs[cid]
        return e["px"][1] + e["size"][1]

    assert feet("npc_giant_gnu") > feet("boss_one"), "below the basement"
    floors = {e["fields"]["name"]: e for e in spec["entities"] if e["type"] == "Solid"}
    assert feet("npc_giant_gnu") == floors["giant_row_1_floor"]["px"][1], "on the giant row's floor"
    # Clear height above the giant's feet: up to the basement floor over its row.
    over = floors["basement_row_1_floor_left"]
    clear = feet("npc_giant_gnu") - (over["px"][1] + over["size"][1])
    assert clear >= 780, clear
    # The basement's last row now drops through to the giants.
    assert "basement_row_1_floor" not in floors
    assert spec["px_hei"] == derived_dims(1, 1, 1)[1]


def test_an_unknown_tier_is_refused_not_dropped(tmp_path):
    catalog = """
(
    characters: {
        "alpha": (
            tier: Colossal,
        ),
    },
)
"""
    with pytest.raises(ValueError, match="Colossal"):
        _plan(tmp_path, {"ambition": catalog})


def _catalog(rows: dict[str, str], *, tier: str = "MainHall", dialogue: dict[str, str] | None = None) -> str:
    """A catalog whose `characters` map has each id with the manifest given."""
    dialogue = dialogue or {}
    body = "".join(
        f'        "{cid}": (\n            manifest: "{manifest}",\n            tier: {tier},\n'
        + (f'            hall_dialogue_id: Some("{dialogue[cid]}"),\n' if cid in dialogue else "")
        + "        ),\n"
        for cid, manifest in rows.items()
    )
    return "(\n    characters: {\n" + body + "    },\n)\n"


def test_a_provider_stand_in_is_not_a_second_stand(tmp_path):
    """A provider row that wears a sheet the Hall already shows is that
    character; a row with its own sheet is exhibited, bound to its Hall
    conversation only when it names one."""
    content = _catalog({"robot": "sprites/robot_spritesheet.ron"})
    provider = _catalog(
        {
            "duelist": "sprites/robot_spritesheet.ron",
            "snake": "sprites/snake_spritesheet.ron",
            "snake_again": "sprites/snake_spritesheet.ron",
        }
    )
    plan = _plan(tmp_path, {"ambition": content, "sanic": provider})
    assert plan.main == ["robot", "snake"]
    assert plan.decisions["sanic_ns:duelist"]["represented_by"] == "ambition_ns:robot"
    assert plan.decisions["sanic_ns:snake_again"]["decision"] == "stand-in"


def test_the_committed_hall_is_the_one_the_catalogs_generate():
    """Every hub character has a stand: the committed spec is what the
    catalogs generate now. A character added without regenerating the Hall
    (`python -m ambition_ldtk_tools.generate_hall_of_characters`) fails here."""
    from ambition_ldtk_tools.generate_hall_of_characters import (
        BOSS_PROFILES,
        BOSS_SHEETS,
        CHARGEN_SOURCES,
        FOYER_ID,
        HEADER,
        ORDER_PATH,
        SPEC_PATH,
        WINGS,
        build_gallery_specs,
        hosted_roster,
    )
    from ambition_ldtk_tools.ron_parse import dumps as ron_dumps

    roster = hosted_roster()
    plan = cast.hall_plan(roster, ORDER_PATH.read_text())
    main, basement, giants, dialogue_ids = plan.main, plan.basement, plan.giants, plan.dialogue
    assert not plan.unnamed, f"give these exhibits a wing in {ORDER_PATH.name}: {plan.unnamed}"
    chargen, bosses = cast.hall_wing_sources(roster, CHARGEN_SOURCES, BOSS_PROFILES, BOSS_SHEETS)
    specs = build_gallery_specs(main, basement, giants, dialogue_ids, chargen, bosses)
    expected = HEADER + ron_dumps(specs)
    assert SPEC_PATH.read_text() == expected, "the Hall is stale: regenerate it"

    by_id = {spec["id"]: spec for spec in specs}
    foyer = by_id[FOYER_ID]
    seats = []
    for wing in WINGS:
        doors = [e["fields"] for e in foyer["entities"] if e["type"] == "LoadingZone"]
        assert any(door["name"] == wing.name and door["target_room"] == wing.passage for door in doors)
        passage = by_id[wing.passage]
        exhibit = by_id[wing.room]
        assert not any(e["type"] == "NpcSpawn" for e in passage["entities"])
        exits = [e for e in passage["entities"] if e["type"] == "LoadingZone"]
        assert {e["fields"]["target_room"] for e in exits} == {FOYER_ID, wing.room}
        assert passage["world_x"] + passage["px_wid"] == exhibit["world_x"]
        east = next(e for e in exits if e["fields"]["id"] == "east_exit")
        west = next(e for e in exhibit["entities"] if e["type"] == "LoadingZone")
        assert passage["world_y"] + east["px"][1] == exhibit["world_y"] + west["px"][1]
        seated = [e["fields"]["character_id"] for e in exhibit["entities"] if e["type"] == "NpcSpawn"]
        assert seated
        seats.extend(seated)
    assert sorted(seats) == sorted(main + basement + giants)


def test_the_hall_seats_its_wings_in_order_and_the_unnamed_last():
    """The order file seats each floor wing by wing; an exhibit no wing names
    is seated after them in catalog order, and is reported."""
    order_by_wings, parse_wings = cast.order_by_wings, cast.parse_wings

    wings = parse_wings("# a comment\n[Robots]\nrobot_b\nrobot_a  # trailing\n\n[Dogs]\ndog\ngone\n")
    assert wings == [("Robots", ["robot_b", "robot_a"]), ("Dogs", ["dog", "gone"])]
    ordered, unnamed = order_by_wings(["new_one", "dog", "robot_a", "robot_b", "newer"], wings)
    assert ordered == ["robot_b", "robot_a", "dog", "new_one", "newer"]
    assert unnamed == ["new_one", "newer"]


def test_an_exhibit_named_twice_in_the_order_is_refused():
    with pytest.raises(ValueError, match="named twice"):
        cast.parse_wings("[A]\nrobot\n[B]\nrobot\n")


def test_every_seated_character_has_an_authored_conversation():
    """Every generated pedestal has a dialogue ID that the game can start."""
    import re

    from ambition_ldtk_tools.generate_hall_of_characters import CATALOG_PATH, ORDER_PATH, hosted_roster

    plan = cast.hall_plan(hosted_roster(), ORDER_PATH.read_text())
    main, basement, giants, dialogue_ids = plan.main, plan.basement, plan.giants, plan.dialogue
    seats = main + basement + giants
    assert len(seats) == len(set(seats)), "duplicate Hall exhibits"
    dialogue_dir = CATALOG_PATH.parent.parent / "dialogue"
    titles = {
        title
        for path in dialogue_dir.rglob("*.yarn")
        for title in re.findall(r"^title:\s*([A-Za-z_0-9]+)\s*$", path.read_text(), re.M)
    }
    missing = [cid for cid in seats if dialogue_ids.get(cid) not in titles]
    assert not missing, f"write or bind Hall conversations for: {missing}"
    pedestals = {
        entity["fields"]["character_id"]: entity["fields"]["dialogue_id"]
        for entity in build_spec(main, basement, dialogue_ids, giants)["entities"]
        if entity["type"] == "NpcSpawn"
    }
    assert pedestals == {cid: dialogue_ids[cid] for cid in seats}
