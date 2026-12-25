from __future__ import annotations

import json
import struct

import pytest

from ambition_ldtk_tools.edit.level_clone import main as clone_level
from ambition_ldtk_tools.edit.entity_edit import main as entity_edit


def move_entity(argv):
    return entity_edit("move", argv)
from ambition_ldtk_tools.edit.tilesets import main as add_tileset
from ambition_ldtk_tools.ldtk import (
    ApplyEntityLayerTagRule,
    LdtkTransaction,
    MoveEntitiesToLayer,
)
from ambition_ldtk_tools.ldtk.transaction import EditConflict


def mini_project() -> dict:
    return {
        "nextUid": 100,
        "defs": {
            "layers": [
                {"__type": "Entities", "type": "Entities", "identifier": "Ambition", "uid": 1, "requiredTags": [], "excludedTags": []},
                {"__type": "Entities", "type": "Entities", "identifier": "AmbitionCameras", "uid": 2, "requiredTags": [], "excludedTags": []},
            ],
            "entities": [{"identifier": "CameraZone", "uid": 10, "tags": []}],
            "tilesets": [],
        },
        "levels": [
            {
                "identifier": "room",
                "iid": "room-0011",
                "uid": 11,
                "worldX": 0,
                "worldY": 0,
                "pxWid": 128,
                "pxHei": 128,
                "layerInstances": [
                    {
                        "__identifier": "Ambition",
                        "__type": "Entities",
                        "layerDefUid": 1,
                        "iid": "Ambition-inst",
                        "entityInstances": [
                            {"__identifier": "CameraZone", "iid": "CameraZone-1", "fieldInstances": []}
                        ],
                    },
                    {
                        "__identifier": "AmbitionCameras",
                        "__type": "Entities",
                        "layerDefUid": 2,
                        "iid": "AmbitionCameras-inst",
                        "entityInstances": [],
                    },
                ],
            }
        ],
    }


def write_json(path, project: dict) -> None:
    path.write_text(json.dumps(project, indent=2) + "\n")


@pytest.fixture
def tileset_png(tmp_path):
    image = tmp_path / "terrain.png"
    image.write_bytes(b"\x89PNG\r\n\x1a\n" + struct.pack(">I4sII", 13, b"IHDR", 64, 32))
    return image


def test_transaction_noop_leaves_file_unchanged(tmp_path) -> None:
    path = tmp_path / "mini.ldtk"
    write_json(path, mini_project())
    before = path.read_text()

    tx = LdtkTransaction(path, in_place=True)
    result = tx.apply(MoveEntitiesToLayer(to_layer="AmbitionCameras", from_layer="Ambition", identifier="Missing"))
    assert not result.changed
    assert tx.finish(noop_message="noop") is None
    assert path.read_text() == before


def test_transaction_writes_patch_once(tmp_path) -> None:
    path = tmp_path / "mini.ldtk"
    write_json(path, mini_project())

    tx = LdtkTransaction(path, in_place=True)
    result = tx.apply(MoveEntitiesToLayer(to_layer="AmbitionCameras", from_layer="Ambition", identifier="CameraZone"))
    assert result.changed
    assert len(result.messages) == 1
    target = tx.finish()
    assert target == path

    after = json.loads(path.read_text())
    layers = after["levels"][0]["layerInstances"]
    by_name = {layer["__identifier"]: layer for layer in layers}
    assert by_name["Ambition"]["entityInstances"] == []
    assert by_name["AmbitionCameras"]["entityInstances"][0]["iid"] == "CameraZone-1"


def test_patch_rule_op_is_idempotent() -> None:
    project = mini_project()
    op = ApplyEntityLayerTagRule(entity_type="CameraZone", to_layer="AmbitionCameras", from_layer="Ambition", tag="Camera")
    first = op.apply(project)
    second = op.apply(project)
    assert first.changed
    assert first.messages
    assert not second.changed
    assert not second.messages


def test_a_change_claim_cannot_rewrite_an_identical_project(tmp_path) -> None:
    """Mutation bookkeeping cannot dirty a file when its JSON state did not move."""
    path = tmp_path / "mini.ldtk"
    write_json(path, mini_project())
    before = path.read_bytes()

    tx = LdtkTransaction(path, in_place=True)
    tx.note_changed(["a conservative mutator claimed an update"])
    assert tx.finish(noop_message="noop") is None
    assert not tx.changed
    assert path.read_bytes() == before


def test_move_preview_matches_the_edit_installed_through_a_mount(tmp_path, capsys):
    source = tmp_path / "owned.ldtk"
    mounted = tmp_path / "mounted.ldtk"
    mounted.symlink_to(source.name)
    write_json(source, mini_project())
    before = source.read_bytes()
    spec = tmp_path / "move.json"
    spec.write_text(json.dumps({
        "level_id": "room", "moves": [{"target": {"iid": "CameraZone-1"}, "px": [32, 16]}],
    }))
    args = [str(spec), "--ldtk", str(mounted), "--no-repair"]

    assert move_entity([*args, "--dry-run"]) == 0
    preview = capsys.readouterr().out.splitlines()
    assert "CHANGED - authored changes found" in "\n".join(preview)
    assert source.read_bytes() == before

    assert move_entity([*args, "--in-place"]) == 0
    applied = capsys.readouterr().out.splitlines()
    assert preview[:-1] == applied[:-1]
    assert mounted.is_symlink()
    entity = json.loads(source.read_bytes())["levels"][0]["layerInstances"][0]["entityInstances"][0]
    assert entity["px"] == [32, 16]


def test_a_clone_refused_by_validation_leaves_no_write_or_backup(tmp_path, capsys):
    source = tmp_path / "invalid.ldtk"
    write_json(source, mini_project())
    before = source.read_bytes()

    assert clone_level([
        "room", "copy", "--world-x", "128", "--world-y", "0", "--ldtk", str(source),
        "--in-place", "--backup", "--schema", str(tmp_path / "no-schema.json"),
    ]) == 1
    assert "LDtk edit diagnostics" in capsys.readouterr().err
    assert source.read_bytes() == before
    assert not source.with_suffix(".ldtk.bak").exists()


def test_an_edit_is_not_refused_for_findings_the_world_already_had(tmp_path, tileset_png, capsys):
    # The mini world fails validation before the edit (no schema, no real
    # defs); a tileset add introduces nothing new, so it writes and only
    # counts the old findings. Refusal on introduced errors: the clone test.
    source = tmp_path / "invalid.ldtk"
    write_json(source, mini_project())
    before = source.read_bytes()
    assert add_tileset([
        "add", str(source), str(tileset_png), "16", "--in-place",
        "--schema", str(tmp_path / "no-schema.json"),
    ]) == 0
    assert "the file already had are not repeated" in capsys.readouterr().out
    assert source.read_bytes() != before


def test_tileset_add_installs_through_a_mount_after_preview(tmp_path, tileset_png, capsys):
    source = tmp_path / "owned.ldtk"
    mounted = tmp_path / "mounted.ldtk"
    mounted.symlink_to(source.name)
    write_json(source, mini_project())
    before = source.read_bytes()
    args = ["add", str(mounted), str(tileset_png), "16", "--no-repair"]

    assert add_tileset([*args, "--dry-run"]) == 0
    assert "CHANGED - authored changes found" in capsys.readouterr().out
    assert source.read_bytes() == before

    output = tmp_path / "prepared.ldtk"
    assert add_tileset([*args, "--output", str(output)]) == 0
    assert source.read_bytes() == before

    assert add_tileset([*args, "--in-place", "--backup"]) == 0
    assert mounted.is_symlink()
    assert source.with_suffix(".ldtk.bak").read_bytes() == before
    assert source.read_bytes() == output.read_bytes()
    project = json.loads(source.read_bytes())
    [tileset] = project["defs"]["tilesets"]
    assert (tileset["uid"], tileset["relPath"], tileset["__cWid"], tileset["__cHei"]) == (100, "terrain.png", 4, 2)


def test_prepared_edit_refuses_a_retargeted_mount(tmp_path):
    source = tmp_path / "owned.ldtk"
    other = tmp_path / "other.ldtk"
    mounted = tmp_path / "mounted.ldtk"
    write_json(source, mini_project())
    other.write_bytes(source.read_bytes())
    mounted.symlink_to(source.name)
    tx = LdtkTransaction(mounted, in_place=True)
    tx.project["levels"][0]["worldX"] = 128
    edit = tx.prepare(validate=False)
    assert edit is not None

    mounted.unlink()
    mounted.symlink_to(other.name)
    with pytest.raises(EditConflict, match="changed during edit preparation"):
        edit.commit()
    assert other.read_bytes() == source.read_bytes()


def test_prepared_edit_refuses_an_output_created_after_preview(tmp_path):
    source = tmp_path / "owned.ldtk"
    output = tmp_path / "output.ldtk"
    write_json(source, mini_project())
    tx = LdtkTransaction(source, output=output)
    tx.project["levels"][0]["worldX"] = 128
    edit = tx.prepare(validate=False)
    assert edit is not None

    output.write_text("another edit")
    with pytest.raises(EditConflict, match="changed during edit preparation"):
        edit.commit()
    assert output.read_text() == "another edit"
