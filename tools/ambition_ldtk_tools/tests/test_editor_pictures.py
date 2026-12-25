"""The LDtk editor's pictures: room backgrounds and entity art are editor-only
pointers that the tools keep in a shape the editor reads."""

from __future__ import annotations

from ambition_ldtk_tools import editor_pictures, entity_pictures
from ambition_ldtk_tools.area_authoring import carry_scenery_cards
from ambition_ldtk_tools.validate import editor_value_for


def test_a_room_background_covers_the_room_and_is_set_once():
    level = {"bgRelPath": None, "bgPos": None}
    assert editor_pictures.set_background(level, "../editor_art/rooms/w/r.png")
    assert level["bgPos"] == "Cover" and level["__bgPos"] is None
    assert not editor_pictures.set_background(level, "../editor_art/rooms/w/r.png"), "a second run changes nothing"


def test_a_regenerated_room_keeps_its_picture():
    old = {"bgRelPath": "../editor_art/rooms/w/r.png", "bgPos": "Cover", "bgPivotX": 0.5, "bgPivotY": 0.5,
           "fieldInstances": [], "layerInstances": []}
    new = {"bgRelPath": None, "bgPos": None, "fieldInstances": [], "layerInstances": []}
    carry_scenery_cards(old, new)
    assert new["bgRelPath"] == old["bgRelPath"] and new["bgPos"] == "Cover"


def test_a_tile_field_is_written_as_the_editor_writes_it():
    rect = {"tilesetUid": 6803, "x": 4, "y": 8, "w": 30, "h": 60}
    assert editor_value_for(rect, "Tile") == [{"id": "V_String", "params": ["4,8,30,60"]}]


def test_a_character_shows_the_sheet_its_catalog_row_names():
    catalog = entity_pictures.Catalog()
    assert catalog.target("director") == "director"
    assert catalog.target("npc_robot_tally") == "robot_tally"
    assert catalog.target("no_such_character") is None


def test_each_kind_has_its_own_label():
    labels = list(entity_pictures.LABELS.values())
    assert len(labels) == len(set(labels))


def test_an_xy_card_sits_at_its_box_and_depth():
    corners, depth = editor_pictures._corners([10, 20], (100, 50), {"depth": -300.0})
    assert depth == -300.0
    assert corners[0] == [10, -20, -300.0] and corners[2] == [110, -70, -300.0]


def test_editor_organization_is_not_a_hand_edit():
    """Moving labels to their own layer and giving entities editor pictures must
    leave a generated room's fingerprint as it was: otherwise every generator
    room reads as hand-edited and its regeneration refuses."""
    import copy

    from ambition_ldtk_tools.area_authoring import ensure_label_layer
    from ambition_ldtk_tools.generated_record import fingerprint

    label = {"__identifier": "DebugLabel", "iid": "DebugLabel-0001", "px": [0, 0], "width": 8, "height": 8,
             "fieldInstances": [{"__identifier": "text", "__value": "MILL"}]}
    npc = {"__identifier": "NpcSpawn", "iid": "NpcSpawn-0002", "px": [40, 0], "width": 8, "height": 8,
           "fieldInstances": [{"__identifier": "character_id", "__value": "director"}]}
    level = {"identifier": "hall", "pxWid": 64, "pxHei": 64, "fieldInstances": [], "layerInstances": [
        {"__identifier": "Ambition", "__type": "Entities", "entityInstances": [label, npc]},
        {"__identifier": "AmbitionCameras", "__type": "Entities", "entityInstances": []}]}
    project = {"nextUid": 20, "levels": [level],
               "defs": {"layers": [{"identifier": "Ambition", "uid": 1, "type": "Entities", "excludedTags": []},
                                   {"identifier": "AmbitionCameras", "uid": 2, "type": "Entities"}],
                        "entities": [{"identifier": "DebugLabel", "tags": []}]}}
    before = fingerprint(copy.deepcopy(level))
    ensure_label_layer(project)
    npc["fieldInstances"].append({"__identifier": "picture", "__value": {"tilesetUid": 6803, "x": 0, "y": 0, "w": 8, "h": 8}})
    assert fingerprint(level) == before
    label["fieldInstances"][0]["__value"] = "MILLS"
    assert fingerprint(level) != before, "a real edit of a moved label still counts"
