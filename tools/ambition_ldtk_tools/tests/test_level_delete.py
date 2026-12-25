"""`level delete` takes what the records beside the world hold for the level."""

from __future__ import annotations

from ambition_ldtk_tools import generated_record, room_overrides
from ambition_ldtk_tools.edit.level_delete import forget_records


def test_a_deleted_level_leaves_no_records(tmp_path):
    world = tmp_path / "w.ldtk"
    record = generated_record.load(world)
    record["generated"] = {"gone": "a", "kept": "b"}
    record["generators"] = {"gone": "g", "kept": "g"}
    record["ldtk_owned"] = ["gone", "mine"]
    generated_record.save(world, record)
    edit = {"op": "cells", "rect": [0, 0, 1, 1]}
    room_overrides.save(world, {"gone": [edit], "kept": [edit]})

    forget_records(world, "gone")

    record = generated_record.load(world)
    assert record["generated"] == {"kept": "b"} and record["generators"] == {"kept": "g"}
    assert record["ldtk_owned"] == ["mine"]
    assert list(room_overrides.load(world)) == ["kept"]
