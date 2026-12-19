"""A one-room write (`io.write_levels`) writes the bytes a whole-world write
(`io.write_project`) writes: the fast path a drag in the editor takes changes
the room, and only the room."""

import copy
import json

from ambition_ldtk_tools.ldtk import io


def _project():
    def level(name, uid, x):
        return {"identifier": name, "iid": f"{name}-{uid}", "uid": uid, "worldX": x, "worldY": 0, "worldDepth": 0,
                "pxWid": 64, "pxHei": 32, "fieldInstances": [],
                "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "__gridSize": 16, "__cWid": 4, "__cHei": 2,
                                    "levelId": uid, "layerDefUid": 2, "iid": f"layer-{uid}", "entityInstances": [
                                        {"__identifier": "Marker", "iid": f"m-{uid}", "px": [16, 16], "width": 16, "height": 16,
                                         "defUid": 3, "fieldInstances": [], "__grid": [1, 1], "__pivot": [0, 0],
                                         "__worldX": x + 16, "__worldY": 16}]}]}
    header = {"fileType": "LDtk Project JSON", "app": "LDtk", "doc": "https://ldtk.io/json",
              "schema": "https://ldtk.io/files/JSON_SCHEMA.json", "appAuthor": "Sebastien 'deepnight' Benard",
              "appVersion": "1.5.3", "url": "https://ldtk.io"}
    return {"__header__": header, "iid": "p", "jsonVersion": "1.5.3", "nextUid": 10,
            "defs": {"layers": [{"identifier": "Ambition", "uid": 2, "__type": "Entities", "type": "Entities", "gridSize": 16}],
                     "entities": [{"identifier": "Marker", "uid": 3, "width": 16, "height": 16, "fieldDefs": []}],
                     "levelFields": [], "enums": [], "externalEnums": [], "tilesets": []},
            "levels": [level("a", 4, 0), level("b", 5, 64), level("c", 6, 128)]}


def test_a_one_room_write_is_the_whole_world_write(tmp_path):
    """On a real world file: move one entity of one room."""
    import shutil
    from pathlib import Path

    from ambition_ldtk_tools.ldtk import scenery_file

    source = Path(__file__).resolve().parents[3] / "game" / "ambition_content" / "assets" / "worlds" / "art.ldtk"
    whole, one = tmp_path / "art.ldtk", tmp_path / "one" / "art.ldtk"
    one.parent.mkdir()
    for target in (whole, one):
        shutil.copyfile(source.resolve(), target)
        if scenery_file.path_for(source).is_file():
            shutil.copyfile(scenery_file.path_for(source), scenery_file.path_for(target))
    project = io.load_project(whole)
    level = next(lv for lv in project["levels"] if any(li.get("entityInstances") for li in lv["layerInstances"]))
    entity = next(e for li in level["layerInstances"] for e in li.get("entityInstances") or [] if e["__identifier"] != "SceneryCard")
    entity["px"] = [entity["px"][0] + 16, entity["px"][1]]
    io._level_span(one.read_text(), level["identifier"])  # the splice, not the fallback, is what is tested
    io.write_levels(one, copy.deepcopy(project), [level["identifier"]])
    io.write_project(whole, project)
    assert one.read_text() == whole.read_text()


def test_a_room_the_editor_prints_on_one_line_falls_back_to_the_whole_write(tmp_path):
    whole, one = tmp_path / "whole.ldtk", tmp_path / "one.ldtk"
    io.write_project(whole, copy.deepcopy(_project()))
    one.write_text(whole.read_text())
    edited = json.loads(whole.read_text())
    edited["levels"][1]["layerInstances"][0]["entityInstances"][0]["px"] = [32, 16]
    io.write_project(whole, copy.deepcopy(edited))
    io.write_levels(one, copy.deepcopy(edited), ["b"])
    assert one.read_text() == whole.read_text()
