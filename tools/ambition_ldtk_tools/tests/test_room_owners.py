"""Every object of a room has one owner, and an object nobody re-makes is an error."""

from __future__ import annotations

import collections
import json

from ambition_ldtk_tools import room_owners


def _world(tmp_path):
    path = tmp_path / "w.ldtk"
    path.write_text(json.dumps({"levels": []}))
    return path


def _level(*entities):
    return {"identifier": "hall", "fieldInstances": [{"__identifier": "parallax_theme", "__value": "hobford"}],
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": list(entities)},
                               {"__identifier": "Collision", "__type": "IntGrid", "intGridCsv": [0, 1]}]}


def _card(iid):
    return {"__identifier": "SceneryCard", "iid": iid, "fieldInstances": [{"__identifier": "id", "__value": iid}]}


def test_an_ldtk_room_owns_its_layout_and_a_recipe_owns_its_cards(tmp_path):
    table = {"hall": {"room": "hall", "recipe": "village_study"}, "yard": {"room": "yard", "recipe": "village_study"}}
    rows = room_owners.owners(_world(tmp_path), _level({"__identifier": "Prop", "iid": "Prop-1"}, _card("hill")),
                              table, collections.Counter(r["recipe"] for r in table.values()))
    by = {r.object: r for r in rows}
    assert by["room hall (size, fields)"].owner == "LDtk"
    assert by["cells Collision"].owner == "LDtk" and by["entity Prop Prop-1"].owner == "LDtk"
    assert by["card hill"].owner == "Scene Composer recipe village_study (the recipe dresses 2 rooms)"
    assert by["parallax theme hobford"].owner == "LDtk"
    assert all(r.owner for r in rows)


def test_a_card_with_no_recipe_and_no_generator_is_unowned(tmp_path):
    rows = room_owners.owners(_world(tmp_path), _level(_card("stray")), {}, collections.Counter())
    stray = next(r for r in rows if r.object == "card stray")
    assert stray.owner == "" and "nothing re-makes" in stray.issue
