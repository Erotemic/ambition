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

from ambition_ldtk_tools.generate_hall_of_characters import (  # noqa: E402
    MISC, build_spec, make_entity,
)
from ambition_ldtk_tools.hall_packing import Exhibit, SpriteSizes, pack_rows  # noqa: E402
from asset_index import cast  # noqa: E402  (the generator put its directory on the path)


def _pack(repo: Path, game: str, catalog: str) -> None:
    """A hub game's pack: `pack.ron` declaring one catalog."""
    root = repo / dict(cast.HUB_GAMES)[game]
    (root / "data").mkdir(parents=True)
    (root / "pack.ron").write_text(
        f'(id: "{game}", namespace: "{game}_ns", sources: '
        '[(path: "data/character_catalog.ron", schema: "character_catalog", version: 2)])'
    )
    (root / "data" / "character_catalog.ron").write_text(catalog)


def _plan(repo: Path, catalogs: dict[str, str], order: str = "") -> "cast.HallPlan":
    for game, catalog in catalogs.items():
        _pack(repo, game, catalog)
    return cast.hall_plan(cast.roster(repo, "hosted", games=list(catalogs)), order)


def test_packing_uses_each_exhibits_size():
    small = Exhibit("small", 96, 128, 32, 48)
    medium = Exhibit("medium", 176, 160, 48, 80)
    large = Exhibit("large", 1504, 896, 48, 80)
    rows = pack_rows([large, small, medium], 1808, 1680)
    assert rows == [[small, medium], [large]]
    spec = build_spec([large, small, medium])
    positions = {e["fields"]["character_id"]: e for e in spec["entities"] if e["type"] == "NpcSpawn"}
    assert positions["small"]["px"][1] + positions["small"]["size"][1] == positions["medium"]["px"][1] + positions["medium"]["size"][1]
    assert spec["px_hei"] == 16 + 160 + 896 + 16
    floors = sorted(e["px"][1] for e in spec["entities"] if e["fields"].get("name", "").startswith("floor_"))
    steps = sorted(e["px"][1] for e in spec["entities"] if e["fields"].get("name", "").startswith("stair_"))
    route = [floors[0], *steps, floors[-1]]
    assert max(b - a for a, b in zip(route, route[1:])) <= 64


def test_morinu_uses_her_published_body_instead_of_a_basement_bay():
    from ambition_ldtk_tools.generate_hall_of_characters import hosted_roster
    sizes = SpriteSizes(hosted_roster())
    morinu = sizes.exhibit("npc_ninja_morinu")
    giant = sizes.exhibit("npc_giant_gnu_whole")
    assert morinu.width < 256
    assert morinu.height < 256
    assert giant.width > 3 * morinu.width
    assert giant.height > 3 * morinu.height


def test_a_flying_exhibit_hovers_clear_of_the_floor():
    from ambition_ldtk_tools.generate_hall_of_characters import hosted_roster
    sizes = SpriteSizes(hosted_roster())
    flyers = [cid for cid in sizes.characters if sizes.flies(cid)]
    assert "brainstorm" in flyers and "npc_jean" not in flyers
    for cid in flyers:
        exhibit = sizes.exhibit(cid)
        hang = (sizes.drawn_bottom(cid) - sizes.feet_y(cid)) * sizes.scale(cid)
        assert exhibit.lift - max(0.0, hang) >= 24, cid
        assert exhibit.height >= exhibit.lift + sizes.feet_y(cid) * sizes.scale(cid), cid
    assert sizes.exhibit("npc_jean").lift == 0
    room = build_spec([Exhibit("flyer", 96, 192, 32, 48, 64), Exhibit("walker", 96, 192, 32, 48)])
    foot = {e["fields"]["character_id"]: e["px"][1] + e["size"][1] for e in room["entities"] if e["type"] == "NpcSpawn"}
    assert foot["walker"] - foot["flyer"] == 64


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
    spec = build_spec([Exhibit(cid, 96, 128, 32, 48) for cid in ("alpha", "beta", "gamma", "boss_one")])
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
        HALL_LDTK_PATH,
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
    categories = {c.id: cast.hall_category(c, chargen, bosses) for c in roster.characters.values()}
    specs = build_gallery_specs(main, basement, giants, dialogue_ids, categories, SpriteSizes(roster))
    expected = HEADER + ron_dumps(specs)
    assert SPEC_PATH.read_text() == expected, "the Hall is stale: regenerate it"

    by_id = {spec["id"]: spec for spec in specs}
    foyer = by_id[FOYER_ID]
    assert categories["npc_galwah"] == "main"
    seats = []
    for wing in WINGS:
        doors = [e["fields"] for e in foyer["entities"] if e["type"] == "LoadingZone"]
        assert any(door["name"] == wing.name and door["target_room"] == wing.passage for door in doors)
        passage = by_id[wing.passage]
        exits = [e for e in passage["entities"] if e["type"] == "LoadingZone"]
        assert {e["fields"]["target_room"] for e in exits} == {FOYER_ID, wing.room}
        exhibit = by_id[wing.room]
        seated = [e["fields"]["character_id"] for e in exhibit["entities"] if e["type"] == "NpcSpawn"]
        assert seated
        assert all(categories[cid] == wing.category for cid in seated)
        assert passage["world_x"] + passage["px_wid"] == exhibit["world_x"]
        east = next(e for e in exits if e["fields"]["id"] == "east_exit")
        west = next(e for e in exhibit["entities"] if e["type"] == "LoadingZone")
        assert passage["world_y"] + east["px"][1] == exhibit["world_y"] + west["px"][1]
        seats.extend(seated)
    assert sorted(seats) == sorted(main + basement + giants)
    rooms = {wing.category: wing.room for wing in WINGS}
    actual = cast.hall_seats(HALL_LDTK_PATH)
    assert actual == {cid: [rooms[categories[cid]]] for cid in seats}
    assert len(specs) == 1 + 2 * len(WINGS)
    developed = by_id["hall_of_main_characters"]
    actors = [e for e in developed["entities"] if e["type"] == "NpcSpawn"]
    morinu = next(e for e in actors if e["fields"]["character_id"] == "npc_ninja_morinu")
    # She flies, so she is above the floor that her neighbours stand on.
    floor = morinu["px"][1] + morinu["size"][1] + SpriteSizes(roster).exhibit("npc_ninja_morinu").lift
    assert sum(e["px"][1] + e["size"][1] == floor for e in actors) > 1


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


def test_authored_hall_conversations_resolve():
    """Each dialogue ID on a pedestal names a Yarn node."""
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
    missing = [cid for cid, title in dialogue_ids.items() if title not in titles]
    assert not missing, f"write or bind Hall conversations for: {missing}"
    sizes = SpriteSizes(hosted_roster())
    pedestals = {
        entity["fields"]["character_id"]: entity["fields"]["dialogue_id"]
        for entity in build_spec([sizes.exhibit(cid) for cid in seats], dialogue_ids)["entities"]
        if entity["type"] == "NpcSpawn"
    }
    assert pedestals == {cid: dialogue_ids.get(cid, "") for cid in seats}


def test_story_and_boss_roles_take_priority_over_species():
    pack = cast.Pack(Path('.'))

    def category(cid, tags, bosses=()):
        character = cast.Character(cid, pack, Path('catalog.ron'), 1, {'tags': tags})
        return cast.hall_category(character, set(), set(bosses))

    assert category('person', ['developed', 'animal']) == 'main'
    assert category('boss', ['developed', 'animal'], ['boss']) == 'bosses'
    assert category('wolf', ['animal', 'spectral']) == 'fantasy'
    assert category('dinosaur', ['animal', 'prehistoric']) == 'prehistoric'
    assert category('dog', ['animal', 'dog']) == 'animals'
    assert category('robot', ['machine']) == 'machines'
