"""A world's SceneryCards live in its card file, and its labels on their own layer."""

from __future__ import annotations

import json

from ambition_ldtk_tools.area_authoring import ensure_label_layer
from ambition_ldtk_tools.ldtk import io, scenery_file


def _entity_layer(name, *entities):
    return {"__identifier": name, "__type": "Entities", "entityInstances": list(entities)}


def _card(iid, kind):
    return {"__identifier": "SceneryCard", "iid": iid, "px": [-8, 4], "width": 40, "height": 20,
            "fieldInstances": [{"__identifier": "id", "__value": iid}, {"__identifier": "kind", "__value": kind},
                               {"__identifier": "tint", "__value": None}]}


def _world(tmp_path, *levels):
    path = tmp_path / "w.ldtk"
    project = {"jsonVersion": "1.5.3", "nextUid": 10, "defs": {"layers": [], "entities": []},
               "levels": [{"identifier": name, "layerInstances": [_entity_layer("Ambition", *cards)]}
                          for name, cards in levels]}
    return path, project


def _cards(project):
    return {level["identifier"]: [e["iid"] for li in level["layerInstances"] for e in li["entityInstances"]
                                  if e["__identifier"] == "SceneryCard"] for level in project["levels"]}


def test_cards_leave_the_world_file_and_come_back_on_load(tmp_path):
    path, project = _world(tmp_path, ("hall", [_card("hill", "green_hill")]), ("yard", []))
    io.write_project_json(path, project)
    assert _cards(project) == {"hall": ["hill"], "yard": []}, "a write leaves the caller's project as it was"
    assert "SceneryCard" not in path.read_text()
    doc = json.loads(scenery_file.path_for(path).read_text())
    assert doc["schema"] == scenery_file.SCHEMA
    assert doc["rooms"]["hall"][0]["fields"] == {"id": "hill", "kind": "green_hill"}, "an unset field is not kept"
    assert _cards(io.load_project(path)) == {"hall": ["hill"], "yard": []}


def test_a_loaded_world_owns_its_rooms_cards_and_a_raw_one_adds_to_them(tmp_path):
    path, project = _world(tmp_path, ("hall", [_card("hill", "green_hill")]), ("yard", [_card("tree", "oak")]))
    io.write_project_json(path, project)
    loaded = io.load_project(path)
    for layer in loaded["levels"][0]["layerInstances"]:
        layer["entityInstances"] = []
    io.write_project_json(path, loaded)
    assert _cards(io.load_project(path)) == {"hall": [], "yard": ["tree"]}, "removing a loaded room's cards removes them"
    raw = json.loads(path.read_text())
    raw["levels"][0]["layerInstances"][0]["entityInstances"].append(_card("cloud", "cumulus"))
    io.write_project_json(path, raw)
    assert _cards(io.load_project(path)) == {"hall": ["cloud"], "yard": ["tree"]}, "a raw world keeps the other rooms' cards"


def test_labels_move_to_their_own_layer_and_new_ones_go_there(tmp_path):
    label = {"__identifier": "DebugLabel", "iid": "DebugLabel-0001", "px": [0, 0], "width": 8, "height": 8,
             "fieldInstances": []}
    project = {"nextUid": 20,
               "defs": {"layers": [{"identifier": "Ambition", "uid": 1, "type": "Entities", "excludedTags": []},
                                   {"identifier": "AmbitionCameras", "uid": 2, "type": "Entities"}],
                        "entities": [{"identifier": "DebugLabel", "tags": []}]},
               "levels": [{"identifier": "hall", "layerInstances": [
                   _entity_layer("Ambition", label), _entity_layer("AmbitionCameras")]}]}
    assert ensure_label_layer(project) == 1
    assert ensure_label_layer(project) == 0, "idempotent"
    layers = project["levels"][0]["layerInstances"]
    assert [li["__identifier"] for li in layers] == ["Ambition", "AmbitionCameras", "AmbitionLabels"]
    assert [e["iid"] for e in layers[2]["entityInstances"]] == ["DebugLabel-0001"]
    assert project["defs"]["entities"][0]["tags"] == ["Label"]
    assert project["defs"]["layers"][0]["excludedTags"] == ["Label"]
    assert project["defs"]["layers"][2]["requiredTags"] == ["Label"]


def test_check_names_the_cards_an_apply_would_change():
    import json

    from ambition_ldtk_tools.scenery import card_changes

    def card(cid, px=(0, 0), **fields):
        return {"iid": cid, "px": list(px), "size": [8, 8], "fields": {"id": cid, **fields}}

    before = json.dumps([card("a"), card("b"), card("c", depth=-4)])
    after = json.dumps([card("a"), card("c", px=(3, 0), depth=-5), card("d")])
    assert card_changes(before, after) == ["adds: d", "drops: b", "changes px, depth: c"]
    assert card_changes(before, before) == []
