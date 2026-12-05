import json
import struct

import pytest

from ambition_ldtk_tools.edit.tileset_rebind import main


def write_png_header(path, width, height):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR" + struct.pack(">II", width, height))


def test_rebind_preserves_world_art_coordinates(tmp_path):
    world = tmp_path / "worlds" / "test.ldtk"
    world.parent.mkdir()
    old, new = "../sprites/terrain.png", "../sprites/full/terrain.png"
    write_png_header(world.parent / new, 64, 32)
    tile = {"px": [16, 16], "src": [32, 16], "t": 6}
    layer = {
        "__tilesetDefUid": 3,
        "__tilesetRelPath": old,
        "gridTiles": [tile],
    }
    other_layer = {"__tilesetDefUid": 4, "__tilesetRelPath": old, "gridTiles": [tile]}
    auto_layer = {"__tilesetDefUid": 3, "__tilesetRelPath": None, "autoLayerTiles": [tile]}
    tileset = {"uid": 3, "identifier": "Terrain", "relPath": old, "pxWid": 64, "pxHei": 32}
    field = {"identifier": "enabled", "type": "Bool", "canBeNull": True, "defaultOverride": None}
    project = {
        "defs": {"tilesets": [tileset], "entities": [{"identifier": "Marker", "fieldDefs": [field]}]},
        "worlds": [{"levels": [{"layerInstances": [layer, other_layer, auto_layer]}]}],
    }
    world.write_text(json.dumps(project))
    before = world.read_bytes()
    args = [str(world), "Terrain", new]

    assert main([*args, "--dry-run"]) == 0
    assert world.read_bytes() == before

    assert main([*args, "--in-place"]) == 0
    tileset["relPath"] = new
    layer["__tilesetRelPath"] = new
    assert json.loads(world.read_text()) == project
    after = world.read_bytes()
    assert main([*args, "--in-place"]) == 0
    assert world.read_bytes() == after

    write_png_header(world.parent / new, 32, 32)
    with pytest.raises(SystemExit) as error:
        main([*args, "--in-place"])
    assert error.value.code == 2
    assert world.read_bytes() == after
