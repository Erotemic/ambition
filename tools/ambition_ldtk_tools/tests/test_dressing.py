"""The dressing operation's foreground-cue check."""

from __future__ import annotations

from ambition_ldtk_tools import dressing


def _level(core):
    card = {"__identifier": "SceneryCard", "iid": "SceneryCard-r-bush", "px": [0, 300], "width": 400, "height": 100,
            "fieldInstances": [{"__identifier": "id", "__value": "bush"}, {"__identifier": "kind", "__value": "bush"},
                               {"__identifier": "depth", "__value": 40.0}]
            + ([{"__identifier": "core", "__value": core}] if core else [])}
    npc = {"__identifier": "NpcSpawn", "iid": "NpcSpawn-1", "px": [180, 330], "width": 32, "height": 48, "fieldInstances": []}
    return {"identifier": "r", "pxWid": 800, "pxHei": 400,
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [card, npc]}]}


def test_opaque_foreground_art_in_front_of_a_cue_is_reported():
    found = dressing.cue_check(_level("0,0,1,1"))
    assert [c["cue"] for c in found] == ["NpcSpawn NpcSpawn-1"] and found[0]["by"] == ["bush"]


def test_a_foreground_card_with_no_opaque_core_is_unchecked_not_covering():
    found = dressing.cue_check(_level(None))
    assert found == [{"cue": "(unchecked)", "covered": None, "by": ["bush"], "camera": None}]


def test_an_opaque_band_below_the_cue_does_not_cover_it():
    assert dressing.cue_check(_level("0,0.9,1,1")) == []
