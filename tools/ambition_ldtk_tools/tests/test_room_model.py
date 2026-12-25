"""The one room model: a room as layers, parsed once per version of its files."""

import json
import os

from ambition_ldtk_tools import room_model


def _world(tmp_path):
    project = {
        "jsonVersion": "1.5.3", "defaultGridSize": 16, "nextUid": 100,
        "defs": {"layers": [{"identifier": "Collision", "uid": 10, "__type": "IntGrid", "type": "IntGrid", "gridSize": 16,
                             "intGridValues": [{"value": 1, "identifier": "Solid"}]}],
                 "entities": [], "levelFields": []},
        "levels": [{"identifier": "tiny", "iid": "L", "uid": 1, "pxWid": 32, "pxHei": 16, "worldX": 0, "worldY": 0,
                    "fieldInstances": [{"__identifier": "parallax_theme", "__value": "hobford"}],
                    "layerInstances": [
                        {"__identifier": "Collision", "__type": "IntGrid", "__gridSize": 16, "__cWid": 2, "__cHei": 1, "intGridCsv": [1, 0]},
                        {"__identifier": "Ambition", "__type": "Entities", "entityInstances": [
                            {"__identifier": "Prop", "iid": "p1", "px": [0, 0], "width": 16, "height": 16,
                             "fieldInstances": [{"__identifier": "kind", "__value": "pot"}]}]}]}],
    }
    path = tmp_path / "tiny.ldtk"
    path.write_text(json.dumps(project))
    return path


def test_a_room_reads_as_layers_and_a_second_read_is_cached(tmp_path):
    world = _world(tmp_path)
    model = room_model.room(world, "tiny")
    assert model["layers"]["backdrop"] == {"parallax_theme": "hobford"}
    assert model["layers"]["collision"][0]["values"] == {"1": "Solid"}
    assert [e["iid"] for e in model["layers"]["entities"]] == ["p1"]
    hits = room_model.STATS["hits"]
    assert room_model.room(world, "tiny") is model
    assert room_model.STATS["hits"] == hits + 1

    st = world.stat()
    os.utime(world, ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000))
    assert room_model.room(world, "tiny") is not model  # a new version of the file is read again
