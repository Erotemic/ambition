"""The design study's room file (design 1): three-way LDtk import and identity.

The study asks the room file to show: disjoint edits merge; two writers
changing the same attribute of one object is a named conflict; a rejected
import writes nothing; a hand-added entity gets a new key; a duplicated
keyed entity gets its own id while the original keeps key, id and state; a
generated object known only by its iid keeps that key when moved.
"""

import copy

from ambition_ldtk_tools import room_file


def _doc():
    return {
        "schema": room_file.SCHEMA, "room": "r", "world": "w", "size": [64, 32], "fields": {"biome": "hill"},
        "cells": {"Collision": {"grid": 16, "rows": ["....", "####"]}},
        "objects": {
            "Prop-1": {"kind": "Prop", "layer": "Ambition", "at": [0, 0], "size": [16, 16], "fields": {"kind": "pot"}},
            "Chest-2": {"kind": "ChestSpawn", "layer": "Ambition", "at": [32, 0], "size": [16, 16], "fields": {"id": "chest_a"}},
        },
    }


def test_disjoint_edits_merge():
    base = _doc()
    ours, theirs = copy.deepcopy(base), copy.deepcopy(base)
    room_file.apply_ops(ours, [{"op": "move_prop", "iid": "Prop-1", "dx": 16}])
    theirs["objects"]["Chest-2"]["fields"]["id"] = "chest_b"
    theirs["cells"]["Collision"]["rows"][0] = "#..."
    merged, conflicts = room_file.merge(base, ours, theirs)
    assert conflicts == []
    assert merged["objects"]["Prop-1"]["at"] == [16, 0]
    assert merged["objects"]["Chest-2"]["fields"]["id"] == "chest_b"
    assert merged["cells"]["Collision"]["rows"][0] == "#..."


def test_the_same_attribute_edited_twice_is_a_named_conflict():
    base = _doc()
    ours, theirs = copy.deepcopy(base), copy.deepcopy(base)
    ours["objects"]["Prop-1"]["at"] = [16, 0]
    theirs["objects"]["Prop-1"]["at"] = [48, 0]
    _merged, conflicts = room_file.merge(base, ours, theirs)
    assert conflicts == ["Prop-1.at: base [0, 0], room file [16, 0], LDtk [48, 0]"]


def test_a_hand_added_entity_keeps_its_own_key():
    base = _doc()
    theirs = copy.deepcopy(base)
    theirs["objects"]["Prop-9"] = {"kind": "Prop", "layer": "Ambition", "at": [8, 8], "size": [8, 8], "fields": {}}
    merged, conflicts = room_file.merge(base, copy.deepcopy(base), theirs)
    assert not conflicts and "Prop-9" in merged["objects"]


def test_a_duplicated_keyed_entity_gets_its_own_id_and_the_original_keeps_its():
    base = _doc()
    theirs = copy.deepcopy(base)
    theirs["objects"]["ChestSpawn-7"] = copy.deepcopy(base["objects"]["Chest-2"]) | {"at": [48, 0]}  # LDtk duplicate
    merged, conflicts = room_file.merge(base, copy.deepcopy(base), theirs)
    assert not conflicts
    assert merged["objects"]["Chest-2"]["fields"]["id"] == "chest_a"
    assert merged["objects"]["ChestSpawn-7"]["fields"]["id"] == "chest_a_2"


def test_a_generated_object_moved_in_ldtk_keeps_its_key():
    base = _doc()
    theirs = copy.deepcopy(base)
    theirs["objects"]["Prop-1"]["at"] = [16, 0]
    merged, conflicts = room_file.merge(base, copy.deepcopy(base), theirs)
    assert not conflicts and merged["objects"]["Prop-1"]["at"] == [16, 0] and set(merged["objects"]) == {"Prop-1", "Chest-2"}
