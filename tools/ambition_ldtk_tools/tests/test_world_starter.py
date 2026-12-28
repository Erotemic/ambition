"""The first map of a new game is painted by its own rules."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from PIL import Image

from ambition_ldtk_tools import starter_tiles as tiles
from ambition_ldtk_tools import world_starter
from ambition_ldtk_tools.ldtk.auto_tiles import bake_painted_layers, tiles_of
from ambition_ldtk_tools.validate import missing_pictures

REPO = Path(__file__).resolve().parents[3]
TILESET = {"__cWid": tiles.COLUMNS, "tileGridSize": 16, "spacing": 0, "padding": 0}


def counter():
    count = iter(range(1, 1000))
    return lambda: next(count)


def drawn(rules, rows: list[str]) -> list[int | None]:
    cells = [int(cell) for row in rows for cell in row]
    source = {"__cWid": len(rows[0]), "__cHei": len(rows), "intGridCsv": cells}
    at = {tile["d"][1]: tile["t"] for tile in tiles_of(rules, source, 16, TILESET)}
    return [at.get(index) for index in range(len(cells))]


def test_there_is_a_tile_for_each_form_of_earth_and_one_rule_takes_it():
    assert len(tiles.EARTH_MASKS) == 47
    rules = tiles.earth_rules(1, counter())
    for mask in range(256):
        rows = [[1 if bit == 0 or mask & bit else 0 for bit in tiles._PATTERN[at:at + 3]] for at in (0, 3, 6)]
        centre = [rule for rule in rules if drawn([rule], ["".join(map(str, row)) for row in rows])[4] is not None]
        assert len(centre) == 1, f"neighbours {mask:08b}"


def test_earth_has_an_edge_where_it_ends_and_none_at_the_edge_of_the_room():
    rules = tiles.earth_rules(1, counter())
    top = tiles.EARTH_MASKS.index(255 & ~(tiles.N | tiles.NE | tiles.NW))
    assert drawn(rules, ["000", "111", "111"])[3:] == [top] * 3 + [tiles.EARTH_MASKS.index(255)] * 3


def test_planks_have_ends_and_a_ladder_has_a_top():
    planks = tiles.plank_rules(2, counter())
    assert drawn(planks, ["0222020"]) == [None, tiles.PLANK_LEFT, tiles.PLANK, tiles.PLANK_RIGHT, None, tiles.PLANK_ALONE, None]
    assert drawn(tiles.ladder_rules(1, counter()), ["0", "1", "1"]) == [None, tiles.LADDER_TOP, tiles.LADDER]


@pytest.fixture
def made(tmp_path):
    picture = tmp_path / "mine.png"
    Image.new("RGBA", (tiles.COLUMNS * 16, tiles.ROWS * 16)).save(picture)
    target = tmp_path / "game" / "worlds" / "cave.ldtk"
    source = REPO / "examples/projects/bridge_warden/worlds/warden.ldtk"
    assert world_starter.main([str(target), "--tileset", str(picture), "--source", str(source)]) == 0
    return target


def test_the_map_has_its_picture_beside_it_and_its_ground_painted(made):
    project = json.loads(made.read_text())
    assert (made.parent / "mine.png").is_file()
    assert [tileset["relPath"] for tileset in project["defs"]["tilesets"]] == ["mine.png"]
    layers = {instance["__identifier"]: instance for instance in project["levels"][0]["layerInstances"]}
    assert [layer["identifier"] for layer in project["defs"]["layers"]] == list(layers)
    ground = layers["Collision"]
    assert len(ground["autoLayerTiles"]) == sum(cell != 0 for cell in ground["intGridCsv"]) > 0
    # A second run, and a save by any tool, changes nothing.
    assert bake_painted_layers(project) == []


def test_a_painted_layer_with_no_picture_file_is_named(made, tmp_path):
    project = json.loads(made.read_text())
    assert missing_pictures(project, made) == []
    [warning] = missing_pictures(project, tmp_path / "game" / "elsewhere.ldtk")
    assert "Collision" in warning and "mine.png" in warning


def test_a_rule_with_a_chance_keeps_the_tiles_of_the_editor(made):
    project = json.loads(made.read_text())
    layer = next(layer for layer in project["defs"]["layers"] if layer["identifier"] == "Collision")
    layer["autoRuleGroups"][0]["rules"][0]["chance"] = 0.5
    ground = next(i for i in project["levels"][0]["layerInstances"] if i["__identifier"] == "Collision")
    ground["intGridCsv"][0] = 0
    assert bake_painted_layers(project) == []
