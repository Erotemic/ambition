"""The dressing operation's foreground-cue check."""

from __future__ import annotations

import json
import shutil

from ambition_ldtk_tools import dressing


class _Shapes:
    def __init__(self, *core):
        self.core_of = lambda kind, frame: list(core)


def _level():
    card = {"__identifier": "SceneryCard", "iid": "SceneryCard-r-bush", "px": [0, 300], "width": 400, "height": 100,
            "fieldInstances": [{"__identifier": "id", "__value": "bush"}, {"__identifier": "kind", "__value": "bush"},
                               {"__identifier": "depth", "__value": 40.0}]}
    npc = {"__identifier": "NpcSpawn", "iid": "NpcSpawn-1", "px": [180, 330], "width": 32, "height": 48, "fieldInstances": []}
    return {"identifier": "r", "pxWid": 800, "pxHei": 400,
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [card, npc]}]}


def test_opaque_foreground_art_in_front_of_a_cue_is_reported():
    found = dressing.cue_check(_level(), shapes=_Shapes((0, 0, 1, 1)))
    assert [c["cue"] for c in found] == ["NpcSpawn NpcSpawn-1"] and found[0]["by"] == ["bush"]


def test_a_foreground_card_with_no_opaque_core_is_unchecked_not_covering():
    found = dressing.cue_check(_level(), shapes=_Shapes())
    assert found == [{"cue": "(unchecked)", "covered": None, "by": ["bush"], "camera": None}]


def test_an_opaque_band_below_the_cue_does_not_cover_it():
    assert dressing.cue_check(_level(), shapes=_Shapes((0, 0.9, 1, 1))) == []


def test_an_exit_is_named_by_its_id():
    zone = {"__identifier": "LoadingZone", "iid": "LoadingZone-7", "px": [0, 0], "width": 16, "height": 96,
            "fieldInstances": [{"__identifier": "id", "__value": "farm_to_gorge"}]}
    level = {"identifier": "r", "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [zone]}]}
    for key in ("id", "name"):
        [op] = dressing.resolve_targets(level, [{"op": "move_prop", key: "farm_to_gorge", "dy": -64}])
        assert op == {"op": "move_prop", "iid": "LoadingZone-7", "dy": -64}


def test_an_exit_moves_with_its_pair_along_the_seam():
    report = dressing.prepare("intro_wake_room", [{"op": "move_exit", "id": "lane_to_woodland", "dx": 40, "dy": -16}])
    moved = [line for line in report["lines"] if line.startswith("moved LoadingZone")]
    # The road moves up on both sides. Ignore movement across the seam.
    assert [line.split(": ")[1] for line in moved] == [
        "[5232, 1216] 16x512 -> [5232, 1200] 16x512",
        "[0, 0] 16x512 -> [0, -16] 16x512",
    ], report["lines"]


def test_the_editors_fast_path_moves_an_exit_with_its_pair(monkeypatch):
    """The in-game editor and the dress page post through `fast_apply`: an
    exit dragged there moves with its pair, as `prepare` moves it."""
    from ambition_ldtk_tools import room_model

    import pytest

    def refuse(report):
        raise OSError("world is read-only")

    applied = []
    monkeypatch.setattr(dressing, "apply", refuse)
    monkeypatch.setattr(room_model, "adopt", lambda *_: None)
    try:
        # A retry must move each end once, even if the writer failed after staging.
        with pytest.raises(OSError, match="read-only"):
            dressing.fast_apply("intro_wake_room", [{"op": "move_exit", "id": "lane_to_woodland", "dy": -16}])
        monkeypatch.setattr(dressing, "apply", lambda report: applied.append(report) or "revision")
        result = dressing.fast_apply("intro_wake_room", [{"op": "move_exit", "id": "lane_to_woodland", "dy": -16}])
    finally:
        dressing._WORKING.clear()  # the kept parses hold the unwritten move
    moved = [line for line in result["edits"] if line.startswith("moved LoadingZone")]
    assert [line.split(": ")[1] for line in moved] == [
        "[5232, 1216] 16x512 -> [5232, 1200] 16x512",
        "[0, 0] 16x512 -> [0, -16] 16x512",
    ], result["edits"]
    assert len(applied) == 1


def test_a_failed_edit_of_the_paired_world_is_not_kept(monkeypatch):
    """Static review 2026-12-24, S41: when the second world's step fails after
    it changed that world in memory, the next edit reads the file again."""
    import pytest

    layout = dressing._layout
    rooms = []

    def half_made(room, *args):
        lines = layout(room, *args)
        rooms.append(room)
        if len(rooms) == 2:
            raise RuntimeError("halfway")
        return lines

    monkeypatch.setattr(dressing, "_layout", half_made)
    dressing._WORKING.clear()
    try:
        with pytest.raises(RuntimeError, match="halfway"):
            dressing.fast_apply("intro_wake_room", [{"op": "move_exit", "id": "lane_to_woodland", "dy": -16}])
        assert len(rooms) == 2, "premise: the pair is in a second room"
        assert not dressing._WORKING, f"a half-made parse is kept: {list(dressing._WORKING)}"
    finally:
        dressing._WORKING.clear()


def test_a_building_takes_its_door_with_it():
    report = dressing.prepare("intro_high_meadow", [{"op": "move_prop", "kind": "hill_meadow_hut", "dx": 32}])
    carried = [line for line in report["lines"] if "a door of" in line]
    assert len(carried) == 1 and carried[0].startswith("LoadingZone-"), report["lines"]
    door = next(e for li in report["after"]["layerInstances"] for e in li["entityInstances"]
                if e["iid"] == carried[0].split(":")[0])
    was = next(e for li in report["before"]["layerInstances"] for e in li["entityInstances"] if e["iid"] == door["iid"])
    assert door["px"] == [was["px"][0] + 32, was["px"][1]]


def test_a_card_is_added_by_its_kind_and_named_for_it():
    """`add_card` takes `kind` for `target` (as props name their art), and a
    card with no `id` is named `<art>-<n>`; a missing field is named."""
    report = dressing.prepare("intro_woods", [{"op": "add_card", "kind": "fantasy_forest_bough",
                                               "room_px": [912, 320], "z": -12}])
    assert any(line.startswith("card fantasy_forest_bough-1: added") for line in report["lines"]), report["lines"]
    import pytest
    with pytest.raises(SystemExit, match="room_px"):
        dressing.prepare("intro_woods", [{"op": "add_card", "kind": "fantasy_forest_bough"}])
    with pytest.raises(SystemExit, match="`id`"):
        dressing.prepare("intro_woods", [{"op": "move_card", "dx": 4}])


def test_a_copy_has_all_of_the_original_but_its_name():
    room = "intro_hobford"
    shown = {e["iid"]: e for e in dressing.room_model.room(dressing.areas.world_of(room), room)["layers"]["entities"]}
    pot = next(iid for iid, e in shown.items() if e["fields"].get("kind") == "hill_battery_crate")
    report = dressing.prepare(room, [
        {"op": "copy_prop", "iid": pot, "dx": 48, "dy": 0}, {"op": "move_prop", "iid": pot, "dx": 16},
        {"op": "copy_card", "id": "farm-near-tree-2", "new_id": "farm-near-tree-copy", "dx": 64}])
    level = next(l for l in next(iter(report["edited"].values()))[0]["levels"] if l["identifier"] == room)
    new = [e for li in level["layerInstances"] for e in li["entityInstances"] if e["iid"] in report["changes"]["entities_added"]]
    fields = lambda e: {f["__identifier"]: f["__value"] for f in e["fieldInstances"] if f["__identifier"] != "id" and f["__value"] is not None}
    old = shown[pot]
    assert [e["px"] for e in new] == [[old["px"][0] + 48, old["px"][1]]]
    assert fields(new[0]).items() >= {k: v for k, v in old["fields"].items() if k != "id" and v is not None}.items()
    cards = dressing._cards(level)
    one, two = (next(c for c in cards.values() if c["fields"]["id"] == name) for name in ("farm-near-tree-2", "farm-near-tree-copy"))
    assert (two["px"][0] - one["px"][0], one["px"][1] - two["px"][1]) == (64, 0)


def _staged(tmp_path, monkeypatch):
    monkeypatch.setattr(dressing, "REPO", tmp_path)
    monkeypatch.setattr(dressing, "STATE", tmp_path / "state")
    world = tmp_path / "w.ldtk"
    world.write_text("as read")
    stage = dressing.Stage()
    return world, stage, {"stage": stage, "room": "r", "lines": []}


def test_an_edit_that_lands_during_a_dressing_edit_is_not_written_over(tmp_path, monkeypatch):
    import pytest

    world, stage, report = _staged(tmp_path, monkeypatch)
    stage.take(world).write_text("dressed")
    world.write_text("saved in LDtk meanwhile")
    with pytest.raises(SystemExit, match="w.ldtk changed"):
        dressing.apply(report)
    assert world.read_text() == "saved in LDtk meanwhile"


def test_an_edit_can_remove_a_file(tmp_path, monkeypatch):
    world, stage, report = _staged(tmp_path, monkeypatch)
    stage.take(world).unlink()
    dressing.apply(report)
    assert not world.exists()
    dressing.undo("r")
    assert world.read_text() == "as read"


def test_an_exit_between_two_generated_rooms_is_an_override_of_each():
    from ambition_ldtk_tools import room_overrides

    report = dressing.prepare("alien_moon_flats", [{"op": "move_exit", "id": "alien_moon_flats_east", "dy": -16}])
    [staged] = [staged for real, staged in report["stage"].files.items() if real.name.endswith(".overrides.json")]
    rooms = room_overrides.load(None, staged)
    assert {"alien_moon_flats", "alien_moon_shelves"} <= set(rooms), sorted(rooms)


def test_a_zone_that_was_moved_and_resized_keeps_both_when_its_room_is_made_again():
    import copy

    from ambition_ldtk_tools import room_overrides

    zone = {"iid": "Zone-1", "__identifier": "CameraZone", "px": [0, 0], "__grid": [0, 0], "width": 640, "height": 360, "fieldInstances": []}
    made = {"identifier": "room", "worldX": 0, "worldY": 0,
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "__gridSize": 16, "entityInstances": [zone]}]}
    project = {"defaultGridSize": 16, "levels": [made]}
    move = {"op": "move", "iid": "Zone-1", "kind": "CameraZone", "from": [0, 0]}
    ops = room_overrides.note([], {**move, "to": [0, 0], "size": [800, 400]})
    ops = room_overrides.note(ops, {**move, "to": [32, 16]})
    assert ops == [{**move, "to": [32, 16], "size": [800, 400]}], "a later move keeps the size"
    again = copy.deepcopy(made)
    assert len(room_overrides.apply_level(project, again, ops)[0]) == 1
    now = again["layerInstances"][0]["entityInstances"][0]
    assert (now["px"], now["width"], now["height"]) == ([32, 16], 800, 400)
    assert room_overrides.apply_level(project, again, ops) == ([], []), "and a second time changes nothing"
    assert room_overrides.diff_room(made, again) == (ops, []), "the same edit made in LDtk is captured"


def test_one_undo_returns_an_arrival_to_its_room(tmp_path, monkeypatch):
    """The move changes two generated rooms and both sets of overrides."""
    import shutil
    from ambition_ldtk_tools import areas, room_model

    source = areas.world_of("mara_tavern")
    world = tmp_path / source.name
    for file in source.parent.glob(source.stem + ".*"):
        shutil.copy(file, tmp_path)
    original = {file: file.read_bytes() for file in tmp_path.iterdir()}
    monkeypatch.setattr(dressing, "REPO", tmp_path)
    monkeypatch.setattr(dressing, "STATE", tmp_path / "history")
    monkeypatch.setattr(dressing, "_WORKING", {})
    monkeypatch.setattr(dressing, "_WORLD_OF", {})
    monkeypatch.setattr(areas, "world_of", lambda room: world)
    monkeypatch.setattr(room_model, "adopt", lambda *_: None)

    def tables(room):
        level = dressing._level(dressing.io.load_project(world), room)
        return {e["iid"] for layer in level["layerInstances"] for e in layer.get("entityInstances", [])
                if any(f["__identifier"] == "kind" and f["__value"] == "mara_tavern_table" for f in e["fieldInstances"])}

    before = tables("mara_town")
    table = min(tables("mara_tavern"))
    dressing.fast_apply("mara_tavern", [{"op": "send_to_mara", "mode": "move", "id": table}])
    assert table not in tables("mara_tavern")
    assert len(tables("mara_town") - before) == 1
    dressing.undo("mara_tavern")
    assert {file: file.read_bytes() for file in tmp_path.iterdir() if file.is_file()} == original


def test_an_interrupted_save_restores_the_world_and_removes_a_new_sidecar(tmp_path, monkeypatch):
    import os
    import pytest

    monkeypatch.setattr(dressing, "REPO", tmp_path)
    monkeypatch.setattr(dressing, "STATE", tmp_path / "history")
    world, cards, overrides = [tmp_path / name for name in ("map.ldtk", "map.scenery.json", "map.overrides.json")]
    world.write_text("saved")
    overrides.write_text("old overrides")
    stage = dressing.Stage()
    for path in (world, cards, overrides):
        stage.take(path).write_text("draft")
    replace = os.replace

    def interrupt(source, target):
        if target == overrides:
            raise KeyboardInterrupt
        replace(source, target)

    with monkeypatch.context() as fault:
        fault.setattr(os, "replace", interrupt)
        with pytest.raises(KeyboardInterrupt):
            dressing.apply(dict(stage=stage, room="room", lines=[]))
    assert dressing.recover("room")
    assert world.read_text() == "saved" and not cards.exists()
    assert overrides.read_text() == "old overrides"
    assert not dressing.recover("room")


def test_a_platform_takes_its_route_and_its_riders_along():
    from ambition_ldtk_tools import platform_routes

    def entity(iid, kind, px, **fields):
        return {"iid": iid, "__identifier": kind, "px": px, "width": 64, "height": 16,
                "fieldInstances": [{"__identifier": k, "__value": v} for k, v in fields.items()]}

    level = {"layerInstances": [{"entityInstances": [
        entity("car", "MovingPlatform", [68, 92], id="car", path_id="line"),
        entity("way", "KinematicPath", [100, 100], id="line", points="100,100,4;300,100", mode="Shuttle"),
        entity("guard", "NpcSpawn", [90, 44], rides="car"),
        entity("shark", "MovingPlatform", [0, 0], loop_dx=-300.0, loop_min_x=-20.0),
    ]}]}
    ops = platform_routes.expand(level, [{"op": "move_prop", "iid": "car", "dx": 16, "dy": 8},
                                         {"op": "move_prop", "iid": "shark", "dx": 5, "dy": 3}], [])
    assert {op["iid"] for op in ops if op["op"] == "move_prop"} == {"car", "way", "guard", "shark"}
    assert {op["iid"]: op["fields"] for op in ops if op["op"] == "set_prop"} == {
        "way": {"points": "116,108,4;316,108"}, "shark": {"loop_min_x": -15.0}}


def test_the_words_of_a_sign_go_with_it_and_not_with_the_wall():
    from ambition_ldtk_tools import sign_text

    def entity(iid, kind, px, size, **fields):
        return {"iid": iid, "__identifier": kind, "px": px, "width": size[0], "height": size[1],
                "fieldInstances": [{"__identifier": k, "__value": v} for k, v in fields.items()]}

    level = {"layerInstances": [{"entityInstances": [
        entity("wall", "Prop", [0, 0], [900, 600]), entity("sign", "Prop", [100, 100], [200, 100]),
        entity("words", "DebugLabel", [110, 130], [180, 24], text="QUARRY ROAD WEST"),
        entity("title", "DebugLabel", [500, 30], [180, 24], text="SLATEPINE"),
        entity("mark", "DebugLabel", [150, 190], [1, 1], name="stand_here"),
    ]}]}
    assert sign_text.holders(level) == {"words": "sign", "title": "wall"}
    ops = sign_text.expand(level, [{"op": "move_prop", "iid": "sign", "dx": 5}, {"op": "remove_prop", "iid": "wall"}], [])
    assert ops[1:] == [{"op": "move_prop", "iid": "words", "with": "sign"}, {"op": "remove_prop", "iid": "wall"}]


def _card_fields(room_row):
    world = dressing.scenery.WORLDS / room_row["world"]
    project, _ = dressing._working(world)
    cards = [card["fields"] for card in dressing._cards(dressing._level(project, room_row["room"])).values()]
    return sorted(cards, key=lambda fields: fields["depth"])


def test_a_room_edit_writes_only_the_maps_repository():
    """The cards of a room, its row and its world are in one repository, so one
    commit has the whole edit. The sky is in another one and stays as it is."""
    saved = json.loads(dressing.scenery.BACKDROPS.read_text())["backdrops"]
    rows = dressing._table()[1]

    def computed(row):
        spatial = (saved.get(dressing.scenery.backdrop_name(row)) or {}).get("spatial")
        return bool(spatial) and "backdrop" in row and not row["backdrop"].get("sky_depth")

    row = next(r for r in rows if computed(r) and _card_fields(r)[0]["depth"] < -700)
    card = _card_fields(row)[0]["id"]
    maps = "game/ambition_map_assets/"
    for op in ({"op": "move_local_card", "id": card, "dx": 16, "dy": 0, "dz": -150},
               {"op": "hide_card", "id": card.split("@")[0]},
               {"op": "copy_card", "id": card, "new_id": "test-copy", "local": True, "dx": 40}):
        report = dressing._plan(row["room"], [op])
        shutil.rmtree(report["stage"].root, ignore_errors=True)
        files = [item["file"] for item in report["files"]]
        assert files and all(file.startswith(maps) for file in files), (op, files)
