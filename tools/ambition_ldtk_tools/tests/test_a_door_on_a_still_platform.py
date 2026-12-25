"""A door standing on a MovingPlatform that does not move is on a floor."""

from __future__ import annotations

from ambition_ldtk_tools.validate_rules.authoring_hygiene import loading_zone_support_issues


def _project(speed):
    door = {"__identifier": "LoadingZone", "iid": "door", "px": [100, 100], "width": 48, "height": 96,
            "fieldInstances": [{"__identifier": "activation", "__value": "Door"}, {"__identifier": "id", "__value": "d"}]}
    bed = {"__identifier": "MovingPlatform", "iid": "bed", "px": [80, 196], "width": 120, "height": 12,
           "fieldInstances": [{"__identifier": "speed", "__value": speed}]}
    level = {"identifier": "r", "pxWid": 400, "pxHei": 300,
             "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [door, bed]}]}
    return {"levels": [level], "worlds": []}


def test_a_door_on_a_platform_that_stands_still_is_supported():
    assert "validate.loading_zone_midair" not in [i.code for i in loading_zone_support_issues(_project(0.0))]


def test_a_door_on_a_platform_that_moves_is_in_midair():
    assert "validate.loading_zone_midair" in [i.code for i in loading_zone_support_issues(_project(120.0))]
