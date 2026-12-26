"""`world move-levels`: a room moves to its dimension's world file whole, or
not at all (Jon, 2026-10-29: the world files broken up by dimension)."""

from __future__ import annotations

import copy

from ambition_ldtk_tools.edit.world_move import move, plan


def _entity(iid: str, ref: str | None = None, world: str = "src-world") -> dict:
    fields = []
    if ref is not None:
        fields.append({"__identifier": "mounted_on", "__type": "EntityRef", "defUid": 9,
                       "__value": {"entityIid": ref, "layerIid": "L", "levelIid": "V", "worldIid": world}})
    return {"iid": iid, "__identifier": "EnemySpawn", "defUid": 2, "fieldInstances": fields}


def _level(name: str, uid: int, entities: list[dict]) -> dict:
    return {"identifier": name, "uid": uid, "worldX": 0, "worldY": 0, "__neighbours": [{"levelIid": "x", "dir": "e"}],
            "layerInstances": [{"__identifier": "Entities", "layerDefUid": 1, "levelId": uid, "entityInstances": entities}]}


DEFS = {"layers": [{"uid": 1, "identifier": "Entities"}],
        "entities": [{"uid": 2, "identifier": "EnemySpawn", "fieldDefs": [{"uid": 9, "identifier": "mounted_on", "__type": "EntityRef"}]}],
        "tilesets": []}


def _worlds():
    source = {"iid": "src-world", "nextUid": 10, "defs": copy.deepcopy(DEFS), "levels": [
        _level("trail", 3, [_entity("rider", "mount"), _entity("mount")]),
        _level("hub", 4, [_entity("door")]),
    ]}
    target = {"iid": "dino-world", "nextUid": 500, "defs": copy.deepcopy(DEFS), "levels": []}
    return source, target


def test_a_room_moves_whole_with_its_references_renamed_to_its_new_file():
    source, target = _worlds()
    assert plan(source, target, ["trail"]) == []
    move(source, target, ["trail"])
    assert [level["identifier"] for level in source["levels"]] == ["hub"]
    (trail,) = target["levels"]
    assert trail["uid"] == 500 and target["nextUid"] == 501, "its uid is from the new file's counter"
    assert trail["layerInstances"][0]["levelId"] == 500
    ref = trail["layerInstances"][0]["entityInstances"][0]["fieldInstances"][0]["__value"]
    assert ref == {"entityIid": "mount", "layerIid": "L", "levelIid": "V", "worldIid": "dino-world"}
    assert trail["__neighbours"] == [], "its neighbours are its new file's"


def test_a_reference_across_the_two_files_refuses_the_move():
    source, target = _worlds()
    source["levels"][1]["layerInstances"][0]["entityInstances"].append(_entity("hub_rider", "mount"))
    problems = plan(source, target, ["trail"])
    assert any("hub (stays)" in p and "across the two files" in p for p in problems), problems
    # The control: moving both rooms keeps the reference in one file.
    assert plan(source, target, ["trail", "hub"]) == []


def test_an_entity_field_is_matched_by_name_and_takes_the_targets_uid():
    source, target = _worlds()
    source["defs"]["entities"][0]["fieldDefs"] = [{"uid": 9, "identifier": "mounted_on", "__type": "EntityRef"}]
    target["defs"]["entities"][0]["fieldDefs"] = [{"uid": 77, "identifier": "mounted_on", "__type": "EntityRef"}]
    assert plan(source, target, ["trail"]) == []
    move(source, target, ["trail"])
    field = target["levels"][0]["layerInstances"][0]["entityInstances"][0]["fieldInstances"][0]
    assert field["defUid"] == 77, "the placement's field is the target's"


def test_a_def_that_means_something_else_in_the_target_refuses_the_move():
    source, target = _worlds()
    target["defs"]["entities"][0]["fieldDefs"] = [{"uid": 7, "identifier": "respawn", "__type": "Bool"}]
    problems = plan(source, target, ["trail"])
    assert any("EnemySpawn has no field mounted_on (EntityRef)" in p for p in problems), problems
    target["defs"]["layers"][0]["intGridValues"] = [{"value": 1}]
    assert any("layer def 1 (Entities) is not the source's" in p for p in plan(source, target, ["trail"]))
    target["defs"]["entities"] = []
    assert any("no entity def 2" in p for p in plan(source, target, ["trail"]))


def test_an_unknown_or_present_level_refuses_the_move():
    source, target = _worlds()
    assert plan(source, target, ["nowhere"]) == ["level 'nowhere' is not in the source"]
    target["levels"].append({"identifier": "trail"})
    assert "level 'trail' is in the target already" in plan(source, target, ["trail"])


def test_a_move_keeps_scenery_and_edits_with_their_room(tmp_path):
    import json

    from ambition_ldtk_tools import generated_record, room_overrides
    from ambition_ldtk_tools.edit.world_move import main
    from ambition_ldtk_tools.ldtk import scenery_file

    src, dst = tmp_path / "a.ldtk", tmp_path / "b.ldtk"
    project, _ = _worlds()
    for level in project["levels"]:
        level.update(pxWid=128, pxHei=128)
        level["layerInstances"][0]["__type"] = "Entities"
    src.write_text(json.dumps(project))
    card = {"iid": "hill", "px": [0, 0], "size": [32, 32], "fields": {"kind": "hill"}}
    scenery_file.write(src, {"trail": [card]})
    edits = [{"op": "field", "name": "darkness", "value": 20}]
    room_overrides.save(src, {"trail": edits})
    record = generated_record.load(src)
    record["generated"]["trail"] = "before-hand-edit"
    record["generators"]["trail"] = "make_trail.py"
    record["ldtk_owned"] = ["hub"]
    generated_record.save(src, record)

    assert main([str(src), str(dst), "--init", "--uid-base", "500", "--level", "trail"]) == 0
    assert scenery_file.read(dst) == {"trail": [card]}
    assert "SceneryCard" not in dst.read_text()
    assert room_overrides.load(dst) == {"trail": edits}
    assert not scenery_file.read(src) and not room_overrides.load(src)
    assert generated_record.load(src)["ldtk_owned"] == ["hub"]
    assert not generated_record.load(src)["generated"]
    assert generated_record.owner(dst, "trail") == ("HAND-EDITED", "make_trail.py")


def test_a_move_that_fails_or_meets_another_edit_changes_nothing(tmp_path):
    import json

    import pytest

    from ambition_ldtk_tools.edit.world_move import commit, files_of
    from ambition_ldtk_tools.ldtk.transaction import EditConflict

    source, target = _worlds()
    src, dst = tmp_path / "a.ldtk", tmp_path / "b.ldtk"
    src.write_text(json.dumps(source))
    dst.write_text(json.dumps(target))
    before = (src.read_bytes(), dst.read_bytes())
    read = files_of(src) + files_of(dst)
    move(source, target, ["trail"])

    def fails():
        raise OSError("no space")

    with pytest.raises(OSError, match="no space"):
        commit(src, dst, (source, target), read, fails)
    assert (src.read_bytes(), dst.read_bytes()) == before, "both worlds are as they were"

    dst.write_text(json.dumps({**json.loads(before[1]), "nextUid": 501}))
    edited = dst.read_bytes()
    with pytest.raises(EditConflict):
        commit(src, dst, (source, target), read, lambda: None)
    assert (src.read_bytes(), dst.read_bytes()) == (before[0], edited), "another edit is not written over"


def test_a_rooms_own_field_takes_the_targets_uid_and_an_unknown_one_refuses_the_move():
    source, target = _worlds()
    source["levels"][0]["fieldInstances"] = [
        {"__identifier": "biome", "__type": "String", "__value": "cave", "defUid": 5},
        {"__identifier": "darkness", "__type": "Int", "__value": None, "defUid": 6},
    ]
    target["defs"]["levelFields"] = [{"uid": 70, "identifier": "biome", "__type": "String"}]
    assert plan(source, target, ["trail"]) == [], "an empty field says nothing"
    source["levels"][0]["fieldInstances"][1]["__value"] = 25
    assert any("no room field darkness" in problem for problem in plan(source, target, ["trail"]))
    source["levels"][0]["fieldInstances"][1]["__value"] = None
    move(source, target, ["trail"])
    assert [(f["__identifier"], f["defUid"]) for f in target["levels"][0]["fieldInstances"]] == [("biome", 70)]
