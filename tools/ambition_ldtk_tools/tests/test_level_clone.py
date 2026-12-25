"""`level clone`: a copy of a room is its own room.

On the Hall of Bosses world: the GNU-ton arena is the room whose boss names
the giant it fights beside by EntityRef (`fights_beside`), so it is the case
where re-pointing an in-level reference matters.
"""

from __future__ import annotations

import json

import pytest

from ambition_ldtk_tools.edit.level_clone import clone_level
from ambition_ldtk_tools.ldtk.paths import default_worlds_dir


def _entities(level):
    return [e for layer in level["layerInstances"] for e in layer.get("entityInstances", [])]


def test_a_cloned_room_has_fresh_ids_and_points_at_its_own_entities():
    project = json.loads((default_worlds_dir() / "hall_of_bosses.ldtk").read_text())
    source = next(l for l in project["levels"] if l["identifier"] == "gnu_ton_arena")
    uid_before = project["nextUid"]

    copy = clone_level(project, "gnu_ton_arena", "gnu_ton_arena_copy", 900_000, 0)

    assert copy["identifier"] == "gnu_ton_arena_copy"
    assert (copy["worldX"], copy["worldY"]) == (900_000, 0)
    assert copy["uid"] >= uid_before and copy["iid"] != source["iid"]
    # every layer and entity has a new iid, none shared with the source
    source_iids = {e["iid"] for e in _entities(source)} | {l["iid"] for l in source["layerInstances"]}
    copy_iids = {e["iid"] for e in _entities(copy)} | {l["iid"] for l in copy["layerInstances"]}
    assert len(copy_iids) == len(source_iids)
    assert not copy_iids & source_iids
    assert all(layer["levelId"] == copy["uid"] for layer in copy["layerInstances"])
    # the same entities with the same authored fields, moved with the level
    assert sorted(e["__identifier"] for e in _entities(copy)) == sorted(e["__identifier"] for e in _entities(source))
    # the boss's partner reference points at the COPY's giant, not the source's
    boss = next(e for e in _entities(copy) if e["__identifier"] == "BossSpawn")
    partner = next(f["__value"] for f in boss["fieldInstances"] if f["__identifier"] == "fights_beside")
    assert partner is not None, "precondition: GNU-ton names his giant by EntityRef"
    assert partner["entityIid"] in {e["iid"] for e in _entities(copy)}
    assert partner["levelIid"] == copy["iid"]
    # its own active area
    area = next(f["__value"] for f in copy["fieldInstances"] if f["__identifier"] == "activeArea")
    assert area == "gnu_ton_arena_copy"
    # the source is untouched
    assert next(l for l in project["levels"] if l["identifier"] == "gnu_ton_arena") is source


def test_a_copy_that_overlaps_a_level_is_refused():
    project = json.loads((default_worlds_dir() / "hall_of_bosses.ldtk").read_text())
    source = next(l for l in project["levels"] if l["identifier"] == "gnu_ton_arena")
    count = len(project["levels"])
    with pytest.raises(SystemExit, match="overlap"):
        clone_level(project, "gnu_ton_arena", "gnu_ton_arena_copy", source["worldX"] + 16, source["worldY"])
    assert len(project["levels"]) == count, "nothing was added"
