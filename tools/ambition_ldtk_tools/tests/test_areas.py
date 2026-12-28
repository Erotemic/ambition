"""An edit of a room that is made of several levels reaches the level that owns it."""

from __future__ import annotations

import pytest

from ambition_ldtk_tools import areas, dressing, room_model

ROOM = "frontier_belt"


def field(name, value):
    return {"__identifier": name, "__value": value}


def entity(noun, iid, px, size=(32, 32), **fields):
    return {"__identifier": noun, "iid": iid, "px": list(px), "width": size[0], "height": size[1],
            "fieldInstances": [field(k, v) for k, v in fields.items()]}


def level(name, x, entities, **fields):
    return {"identifier": name, "worldX": x, "worldY": 100, "pxWid": 1000, "pxHei": 500,
            "fieldInstances": [field("activeArea", "belt"), *(field(k, v) for k, v in fields.items())],
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": entities}]}


@pytest.fixture
def levels():
    # The second level of the file is the first of the room.
    return [
        level("east", 3000, [entity("Prop", "P-2", (100, 100), kind="well"),
                             entity("SceneryCard", "C-2", (0, 0), (200, 200), id="hill")], biome="desert"),
        level("west", 2000, [entity("Prop", "P-1", (900, 100), (64, 64), kind="hut"),
                             entity("LoadingZone", "Z-1", (910, 110), (20, 40), id="hut_door", activation="Door"),
                             entity("SceneryCard", "C-1", (0, 0), (200, 200), id="hill")], biome="desert"),
    ]


def split(levels, *ops):
    return areas.by_level("belt", levels, list(ops), [])


def test_an_entity_is_edited_in_its_level(levels):
    assert split(levels, {"op": "set_prop", "kind": "well", "fields": {"name": "w"}}) == {
        "east": [{"op": "set_prop", "iid": "P-2", "fields": {"name": "w"}}]}
    assert split(levels, {"op": "move_prop", "iid": "P-2", "px": [1150, 100]}) == {
        "east": [{"op": "move_prop", "iid": "P-2", "px": [150, 100]}]}


def test_a_place_and_a_rectangle_are_in_the_pixels_of_their_level(levels):
    made = split(levels, {"op": "add_prop", "entity": {"type": "CameraZone", "px": [1100, 0], "size": [200, 100]}},
                 {"op": "paint", "layer": "Collision", "value": 1, "rect": [900, 0, 200, 16]})
    assert made["east"] == [{"op": "add_prop", "entity": {"type": "CameraZone", "px": [100, 0], "size": [200, 100]}},
                            {"op": "paint", "layer": "Collision", "value": 1, "rect": [0, 0, 100, 16]}]
    assert made["west"] == [{"op": "paint", "layer": "Collision", "value": 1, "rect": [900, 0, 100, 16]}]
    with pytest.raises(SystemExit, match="in no level of belt"):
        split(levels, {"op": "add_prop", "entity": {"type": "Prop", "px": [5000, 0], "size": [32, 32]}})


def test_a_building_goes_to_the_level_where_it_now_stands_with_its_iid_and_its_door(levels):
    made = split(levels, {"op": "move_prop", "iid": "P-1", "dx": 100, "dy": 0, "snap_to_floor": True})
    assert made["west"] == [{"op": "remove_prop", "iid": "P-1"}, {"op": "remove_prop", "iid": "Z-1"}]
    hut, door, rest = made["east"]
    assert (hut["iid"], hut["entity"]["px"], hut["entity"]["fields"]) == ("P-1", [0, 100], {"kind": "hut"})
    assert (door["iid"], door["entity"]["px"]) == ("Z-1", [10, 110])
    assert rest == {"op": "move_prop", "iid": "P-1", "dx": 0, "dy": 0, "snap_to_floor": True}


def test_a_field_changes_on_each_level_that_states_it(levels):
    made = split(levels, {"op": "set_room", "fields": {"biome": "salt", "darkness": 3}})
    assert made == {"east": [{"op": "set_room", "fields": {"biome": "salt"}}, {"op": "set_room", "fields": {"darkness": 3}}],
                    "west": [{"op": "set_room", "fields": {"biome": "salt"}}]}


def test_a_card_of_one_id_in_two_levels_is_found_by_its_place(levels):
    assert split(levels, {"op": "hide_card", "id": "hill", "at": [1090, 100]}) == {"east": [{"op": "hide_card", "id": "hill"}]}
    with pytest.raises(SystemExit, match="give `at`"):
        split(levels, {"op": "hide_card", "id": "hill"})


def applied(monkeypatch, ops):
    """`fast_apply` on the shipped belt, with nothing written: the staged world."""
    from ambition_ldtk_tools.ldtk import io

    kept = {}

    def keep(report):
        for real, staged in report["stage"].changed():
            kept[real.name] = io.load_project(staged) if real.suffix == ".ldtk" else staged.read_text()
        return "revision"

    monkeypatch.setattr(dressing, "apply", keep)
    monkeypatch.setattr(room_model, "adopt", lambda *_: None)
    try:
        result = dressing.fast_apply(ROOM, ops)
    finally:
        dressing._WORKING.clear()
    return result, kept


def test_a_camera_zone_of_the_belt_is_saved_in_its_level(monkeypatch):
    """What the Camera switch of the room editor sends: a changed zone, and a
    new one in another level. The generated levels keep them as overrides."""
    result, kept = applied(monkeypatch, [
        {"op": "set_prop", "id": "frontier_belt_red_mesa_camera", "fields": {"zoom": 1.75}},
        {"op": "add_prop", "entity": {"type": "CameraZone", "px": [100, 200], "size": [640, 480],
                                      "fields": {"id": "frontier_belt_camera_1", "zoom": 1.5}}},
    ])
    world = kept["frontier.ldtk"]
    zones = {lv["identifier"]: {dict((f["__identifier"], f["__value"]) for f in e["fieldInstances"])["id"]: e
                                for li in lv["layerInstances"] for e in li["entityInstances"] if e["__identifier"] == "CameraZone"}
             for lv in areas.levels_in(world, ROOM)}
    mesa = zones["frontier_belt_red_mesa"]["frontier_belt_red_mesa_camera"]
    assert next(f["__value"] for f in mesa["fieldInstances"] if f["__identifier"] == "zoom") == 1.75
    # The room begins at its leftmost level.
    new = zones["frontier_belt_siding_platform"]["frontier_belt_camera_1"]
    assert new["px"] == [100, 200] and new["width"] == 640
    assert '"frontier_belt_red_mesa"' in kept["frontier.overrides.json"] and "frontier_belt_camera_1" in kept["frontier.overrides.json"]
    assert len(result["changes"]["entities_added"]) == 1


def test_a_prop_of_the_belt_moved_over_a_level_border_keeps_its_iid(monkeypatch):
    world = areas.world_of(ROOM)
    levels = {lv["identifier"]: lv for lv in areas.levels_in(room_model.project(world), ROOM)}
    mesa = levels["frontier_belt_red_mesa"]
    prop = next(e for li in mesa["layerInstances"] for e in li["entityInstances"]
                if e["__identifier"] == "Prop" and e["px"][0] < 3000)
    result, kept = applied(monkeypatch, [{"op": "move_prop", "iid": prop["iid"], "dx": 4096, "dy": 0}])
    found = [(lv["identifier"], e["px"]) for lv in areas.levels_in(kept["frontier.ldtk"], ROOM)
             for li in lv["layerInstances"] for e in li["entityInstances"] if e["iid"] == prop["iid"]]
    assert found == [("frontier_capital_rail_cut", prop["px"])], result["edits"]
