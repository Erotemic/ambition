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
