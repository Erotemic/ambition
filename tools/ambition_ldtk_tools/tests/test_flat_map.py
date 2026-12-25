"""Check exits that reuse their local IDs in different rooms."""

import importlib.util
import json
from pathlib import Path


def test_edge_exits_resolve_in_the_target_room(tmp_path):
    tool = Path(__file__).resolve().parents[1] / "specs" / "check_flat_map.py"
    spec = importlib.util.spec_from_file_location("check_flat_map", tool)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)

    def room(name, x, y, exit_id, target_room, target_zone):
        right = exit_id == "east_exit"
        fields = {"id": exit_id, "activation": "EdgeExit", "target_room": target_room, "target_zone": target_zone}
        entity = {"__identifier": "LoadingZone", "px": [96 if right else 0, 0], "width": 32, "height": 64,
                  "fieldInstances": [{"__identifier": k, "__value": v} for k, v in fields.items()]}
        return {"identifier": name, "worldX": x, "worldY": y, "pxWid": 128, "pxHei": 128,
                "layerInstances": [{"entityInstances": [entity]}]}

    levels = [room("a", 0, 0, "east_exit", "b", "west_exit"),
              room("b", 128, 0, "west_exit", "a", "east_exit"),
              room("c", 0, 1000, "east_exit", "d", "west_exit"),
              room("d", 128, 1000, "west_exit", "c", "east_exit")]
    world = tmp_path / "world.ldtk"
    world.write_text(json.dumps({"levels": levels}))
    assert module.check(world) == []
    levels[1]["worldY"] = 16
    world.write_text(json.dumps({"levels": levels}))
    assert any("walk lines differ" in finding for finding in module.check(world))
