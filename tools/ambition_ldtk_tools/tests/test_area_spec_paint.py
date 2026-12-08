"""A room's spec paints its IntGrid cells as the room is made.

Painting after `area create` left the cells out of the room's recipe: making
Möbius Mine again alone dropped its 72-cell ladder (hazard campaign B18).
"""

from ambition_ldtk_tools.area_authoring import compile_area_create_plan


def _project():
    return {
        "jsonVersion": "1.5.3",
        "defaultGridSize": 16,
        "defaultLevelBgColor": "#000000",
        "nextUid": 100,
        "defs": {
            "layers": [
                {"identifier": "Collision", "uid": 10, "__type": "IntGrid", "type": "IntGrid", "gridSize": 16,
                 "intGridValues": [{"value": 1, "identifier": "Solid"}]},
                {"identifier": "Ambition", "uid": 11, "__type": "Entities", "type": "Entities", "gridSize": 16},
                {"identifier": "Climbable", "uid": 12, "__type": "IntGrid", "type": "IntGrid", "gridSize": 16,
                 "intGridValues": [{"value": 1, "identifier": "Ladder"}, {"value": 2, "identifier": "Vine"}]},
            ],
            "entities": [],
            "levelFields": [{"identifier": "activeArea", "uid": 20, "__type": "String", "type": "F_String"}],
        },
        "levels": [],
    }


def test_spec_paint_is_part_of_the_room():
    spec = {
        "id": "mine", "level_id": "mine", "world_x": 0, "world_y": 0, "px_wid": 128, "px_hei": 64,
        "entities": [],
        "intgrid": {"paint": [
            {"layer": "Climbable", "value": "Ladder", "px": [16, 0], "size": [32, 64]},
            {"layer": "Collision", "value": 1, "px": [0, 48], "size": [128, 16]},
        ]},
    }
    project = _project()
    plan, _level, _ = compile_area_create_plan(project, spec, replace_existing=False)
    plan.apply(project)
    (level,) = project["levels"]
    layers = {li["__identifier"]: li["intGridCsv"] for li in level["layerInstances"] if li["__type"] == "IntGrid"}
    assert sum(v == 1 for v in layers["Climbable"]) == 2 * 4  # 2 cells wide, 4 tall
    assert layers["Collision"][-8:] == [1] * 8
