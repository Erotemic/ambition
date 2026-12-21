"""The dressing operation's foreground-cue check."""

from __future__ import annotations

from ambition_ldtk_tools import dressing


def _level(core):
    card = {"__identifier": "SceneryCard", "iid": "SceneryCard-r-bush", "px": [0, 300], "width": 400, "height": 100,
            "fieldInstances": [{"__identifier": "id", "__value": "bush"}, {"__identifier": "kind", "__value": "bush"},
                               {"__identifier": "depth", "__value": 40.0}]
            + ([{"__identifier": "core", "__value": core}] if core else [])}
    npc = {"__identifier": "NpcSpawn", "iid": "NpcSpawn-1", "px": [180, 330], "width": 32, "height": 48, "fieldInstances": []}
    return {"identifier": "r", "pxWid": 800, "pxHei": 400,
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [card, npc]}]}


def test_opaque_foreground_art_in_front_of_a_cue_is_reported():
    found = dressing.cue_check(_level("0,0,1,1"))
    assert [c["cue"] for c in found] == ["NpcSpawn NpcSpawn-1"] and found[0]["by"] == ["bush"]


def test_a_foreground_card_with_no_opaque_core_is_unchecked_not_covering():
    found = dressing.cue_check(_level(None))
    assert found == [{"cue": "(unchecked)", "covered": None, "by": ["bush"], "camera": None}]


def test_an_opaque_band_below_the_cue_does_not_cover_it():
    assert dressing.cue_check(_level("0,0.9,1,1")) == []


def test_an_exit_is_named_by_its_id():
    zone = {"__identifier": "LoadingZone", "iid": "LoadingZone-7", "px": [0, 0], "width": 16, "height": 96,
            "fieldInstances": [{"__identifier": "id", "__value": "farm_to_gorge"}]}
    level = {"identifier": "r", "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [zone]}]}
    for key in ("id", "name"):
        [op] = dressing.resolve_targets(level, [{"op": "move_prop", key: "farm_to_gorge", "dy": -64}])
        assert op == {"op": "move_prop", "iid": "LoadingZone-7", "dy": -64}


def test_an_exit_moves_with_its_pair_along_the_seam():
    report = dressing.prepare("intro_hobford_lane", [{"op": "move_exit", "id": "lane_to_salt_mine", "dx": 40, "dy": -16}])
    moved = [line for line in report["lines"] if line.startswith("moved LoadingZone")]
    # The tunnel moves up on both sides. Ignore movement across the seam.
    assert [line.split(": ")[1] for line in moved] == [
        "[0, 1120] 16x160 -> [0, 1104] 16x160",
        "[944, 96] 16x160 -> [944, 80] 16x160",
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
            dressing.fast_apply("intro_hobford_lane", [{"op": "move_exit", "id": "lane_to_salt_mine", "dy": -16}])
        monkeypatch.setattr(dressing, "apply", lambda report: applied.append(report) or "revision")
        result = dressing.fast_apply("intro_hobford_lane", [{"op": "move_exit", "id": "lane_to_salt_mine", "dy": -16}])
    finally:
        dressing._WORKING.clear()  # the kept parses hold the unwritten move
    moved = [line for line in result["edits"] if line.startswith("moved LoadingZone")]
    assert [line.split(": ")[1] for line in moved] == [
        "[0, 1120] 16x160 -> [0, 1104] 16x160",
        "[944, 96] 16x160 -> [944, 80] 16x160",
    ], result["edits"]
    assert len(applied) == 1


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
