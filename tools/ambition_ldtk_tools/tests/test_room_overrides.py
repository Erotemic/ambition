"""Edits to a generator room survive the generator making the room again.

`room_overrides` records small edits (move, set, remove, add, cells) on top of
what a generator writes; `area create` keeps a moved entity's iid, and the
record step applies the edits again. These pin the rules a regeneration
depends on: one edit per entity, applying twice changes nothing, an entity
made again under a new iid is still found, a lost target is an orphan.
"""

import copy

from ambition_ldtk_tools import room_overrides
from ambition_ldtk_tools.area_authoring import compile_area_create_plan


def _project():
    return {
        "jsonVersion": "1.5.3", "defaultGridSize": 16, "defaultLevelBgColor": "#000000", "nextUid": 100,
        "defs": {
            "layers": [
                {"identifier": "Collision", "uid": 10, "__type": "IntGrid", "gridSize": 16},
                {"identifier": "Ambition", "uid": 11, "__type": "Entities", "gridSize": 16},
            ],
            "entities": [{"identifier": "Marker", "uid": 30, "width": 16, "height": 16, "color": "#FF0000", "fieldDefs": []}],
            "levelFields": [{"identifier": "activeArea", "uid": 20, "__type": "String", "type": "F_String"}],
        },
        "levels": [],
    }


SPEC = {"id": "tiny", "level_id": "tiny", "world_x": 0, "world_y": 0, "px_wid": 128, "px_hei": 64,
        "entities": [{"type": "Marker", "px": [16, 32]}, {"type": "Marker", "px": [64, 32]}]}


def _make(project, original_px=None):
    replace = bool(project["levels"])
    plan, _level, _ = compile_area_create_plan(project, copy.deepcopy(SPEC), replace_existing=replace, original_px=original_px)
    plan.apply(project)
    return project["levels"][0]


def _markers(level):
    return {e["iid"]: list(e["px"]) for li in level["layerInstances"] for e in li.get("entityInstances") or []}


def test_a_moved_entity_keeps_its_iid_and_place_through_regeneration():
    project = _project()
    level = _make(project)
    iid = next(i for i, px in _markers(level).items() if px == [16, 32])
    ops = room_overrides.note([], {"op": "move", "iid": iid, "kind": "Marker", "from": [16, 32], "to": [32, 32]})
    room_overrides.apply_level(project, level, ops)
    before = _markers(level)

    level = _make(project, original_px={iid: [16, 32]})  # the generator places it at [16, 32] again
    lines, orphans = room_overrides.apply_level(project, level, ops)
    assert not orphans
    assert _markers(level) == before
    assert lines == [f"tiny: moved Marker {iid} to [32, 32]"]
    assert room_overrides.apply_level(project, level, ops) == ([], [])  # twice: no change


def test_an_entity_made_again_under_a_new_iid_is_found_by_kind_and_place():
    project = _project()
    level = _make(project)
    ops = [{"op": "move", "iid": "kept-iid", "kind": "Marker", "from": [64, 32], "to": [96, 32]}]
    room_overrides.apply_level(project, level, ops)
    assert _markers(level)["kept-iid"] == [96, 32]


def test_edits_fold_to_one_per_entity():
    ops = room_overrides.note([], {"op": "move", "iid": "a", "kind": "Marker", "from": [0, 0], "to": [16, 0]})
    ops = room_overrides.note(ops, {"op": "move", "iid": "a", "kind": "Marker", "from": [16, 0], "to": [32, 0]})
    assert ops == [{"op": "move", "iid": "a", "kind": "Marker", "from": [0, 0], "to": [32, 0]}]
    ops = room_overrides.note(ops, {"op": "move", "iid": "a", "kind": "Marker", "from": [32, 0], "to": [0, 0]})
    assert ops == []  # moved back: nothing differs from the generator
    ops = room_overrides.note([], {"op": "add", "iid": "n", "entity": {"type": "Marker", "px": [0, 0]}})
    ops = room_overrides.note(ops, {"op": "move", "iid": "n", "kind": "Marker", "from": [0, 0], "to": [8, 0]})
    assert ops == [{"op": "add", "iid": "n", "entity": {"type": "Marker", "px": [8, 0]}}]
    assert room_overrides.note(ops, {"op": "remove", "iid": "n", "kind": "Marker", "at": [8, 0]}) == []


def test_a_lost_target_is_an_orphan_and_cells_paint_once():
    project = _project()
    level = _make(project)
    layer = next(li for li in level["layerInstances"] if li["__identifier"] == "Collision")
    ops = [{"op": "move", "iid": "gone", "kind": "Marker", "from": [999, 0], "to": [0, 0]},
           {"op": "cells", "layer": "Collision", "value": 1, "rect": [0, 48, 32, 16]}]
    lines, orphans = room_overrides.apply_level(project, level, ops)
    assert orphans == [ops[0]]
    assert sum(layer["intGridCsv"]) == 2 and lines
    assert room_overrides.apply_level(project, level, ops)[0] == []
    # A wider stroke takes the place of the first, beside an edit of another kind.
    wider = {**ops[1], "rect": [0, 48, 48, 16]}
    assert room_overrides.note(ops, wider) == [ops[0], wider]


def test_a_room_field_override_sets_once_and_folds():
    project = _project()
    level = _make(project)
    ops = room_overrides.note([], {"op": "field", "name": "activeArea", "value": "elsewhere"})
    ops = room_overrides.note(ops, {"op": "field", "name": "activeArea", "value": "tiny_2"})
    assert ops == [{"op": "field", "name": "activeArea", "value": "tiny_2"}]
    lines, _ = room_overrides.apply_level(project, level, ops)
    assert lines == ["tiny: room field activeArea='tiny_2'"]
    assert room_overrides.apply_level(project, level, ops)[0] == []


def _fields(level, iid):
    entity = next(e for li in level["layerInstances"] for e in li.get("entityInstances") or [] if e["iid"] == iid)
    return {fi["__identifier"]: fi.get("__value") for fi in entity.get("fieldInstances") or []}


def _with_a_field():
    project = _project()
    project["defs"]["entities"][0]["fieldDefs"] = [
        {"identifier": "look", "uid": 31, "__type": "String", "type": "F_String", "isArray": False, "canBeNull": True, "defaultOverride": None}]
    return project


def test_a_field_set_before_a_move_survives_regeneration():
    """The room made again holds the entity under a new iid at its first place."""
    for order in (("set", "move"), ("move", "set")):
        project = _with_a_field()
        level = _make(project)
        iid = next(i for i, px in _markers(level).items() if px == [16, 32])
        ops, at = [], [16, 32]
        for kind in order:
            edit = {"op": kind, "iid": iid, "kind": "Marker"}
            if kind == "set":
                edit |= {"at": at, "fields": {"look": "old"}}
            else:
                edit |= {"from": at, "to": [32, 48]}
                at = [32, 48]
            ops = room_overrides.note(ops, edit)
        project = _with_a_field()
        project["nextUid"] = 500  # so that the new iids differ
        level = _make(project)
        assert iid not in _markers(level)
        _lines, orphans = room_overrides.apply_level(project, level, ops)
        assert not orphans, order
        assert _markers(level)[iid] == [32, 48], order
        assert _fields(level, iid)["look"] == "old", order


def test_a_file_that_holds_the_set_before_the_move_still_applies():
    project = _with_a_field()
    level = _make(project)
    ops = [{"op": "set", "iid": "kept", "kind": "Marker", "at": [32, 48], "fields": {"look": "old"}},
           {"op": "move", "iid": "kept", "kind": "Marker", "from": [16, 32], "to": [32, 48]}]
    _lines, orphans = room_overrides.apply_level(project, level, ops)
    assert not orphans
    assert _fields(level, "kept")["look"] == "old"


def test_an_entity_moved_and_then_removed_stays_removed():
    project = _project()
    level = _make(project)
    iid = next(i for i, px in _markers(level).items() if px == [16, 32])
    ops = room_overrides.note([], {"op": "move", "iid": iid, "kind": "Marker", "from": [16, 32], "to": [32, 48]})
    ops = room_overrides.note(ops, {"op": "remove", "iid": iid, "kind": "Marker", "at": [32, 48]})
    project = _project()
    project["nextUid"] = 500
    level = _make(project)
    room_overrides.apply_level(project, level, ops)
    assert list(_markers(level).values()) == [[64, 32]]
