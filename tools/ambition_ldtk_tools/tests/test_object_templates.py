"""A map learns the names of a game's object templates."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

from ambition_ldtk_tools.edit import object_templates
from ambition_ldtk_tools.validate import validate_issues

REPO = Path(__file__).resolve().parents[3]
SOURCE = REPO / "examples/projects/bridge_warden/worlds/warden.ldtk"
FILE = """{
    // A comment, and a parameter of each kind that the names must live beside.
    "toll_gate": (
        params: { "price": Int(default: 3, min: 0), "look": Text(default: "gate") },
        size: (64, 96),
        parts: { "gate": (noun: "LockWall", at: (0, 0), size: (16, 96), fields: { "gated_by": "{id}.paid" }) },
    ),
    "lamp": (size: (16, 16), parts: { "light": (noun: "LightSource", size: (16, 16)) }),
}"""


def test_a_map_gets_the_names_and_keeps_them(tmp_path, capsys):
    target, templates = tmp_path / "map.ldtk", tmp_path / "object_templates.ron"
    shutil.copyfile(SOURCE, target)
    templates.write_text(FILE)
    argv = [str(target), "--templates", str(templates), "--in-place"]
    assert object_templates.main(argv) == 0
    project = json.loads(target.read_text())
    [entity] = [entity for entity in project["defs"]["entities"] if entity["identifier"] == "Object"]
    types = {field["identifier"]: field["__type"] for field in entity["fieldDefs"]}
    assert types == {
        "id": "String", "template": "LocalEnum.ObjectTemplate", "params": "String", "flip_x": "Bool", "slots": "Array<EntityRef>",
    }
    names = lambda: [
        value["id"] for enum in json.loads(target.read_text())["defs"]["enums"] if enum["identifier"] == "ObjectTemplate"
        for value in enum["values"]
    ]
    assert names() == ["lamp", "toll_gate"]
    schema = REPO / "tools/ambition_ldtk_tools/schemas/ldtk/JSON_SCHEMA.json"
    assert [issue.message for issue in validate_issues(target, schema, True) if issue.severity == "error"] == []

    before = target.read_text()
    assert object_templates.main(argv) == 0
    assert target.read_text() == before, "the second run changes nothing"
    templates.write_text(FILE.replace('"lamp"', '"torch"'))
    assert object_templates.main(argv) == 0
    assert names() == ["toll_gate", "torch"]
