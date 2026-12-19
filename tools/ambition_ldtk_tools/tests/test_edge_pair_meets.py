"""A side exit and its pair meet in world space (the flat map's seam).

The crossing arrives at the pair wherever it is, so moving one side alone
still crosses; the validator warns when the two zones no longer share at
least half their span along the seam. Measured on the real fantasy world:
its pairs all meet, and the farm's east exit moved 64 up shares 32 of 96
with the fell's.
"""

from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO_ROOT / "tools" / "ambition_ldtk_tools"))

from ambition_ldtk_tools.ldtk.paths import default_worlds_dir  # noqa: E402
from ambition_ldtk_tools.validate import validate  # noqa: E402

# The worlds directory holds symlinks to the `.ldtk` files only; the
# scenery sidecar is beside the real file.
WORLDS = (default_worlds_dir() / "fantasy.ldtk").resolve().parent


def _warnings_for(edit=None) -> list[str]:
    with tempfile.TemporaryDirectory() as tmp:
        for name in ("fantasy.ldtk", "fantasy.scenery.json"):
            shutil.copy(WORLDS / name, Path(tmp) / name)
        path = Path(tmp) / "fantasy.ldtk"
        if edit:
            project = json.loads(path.read_text())
            edit(project)
            path.write_text(json.dumps(project))
        _errors, warnings = validate(path)
        return [w for w in warnings if "do not meet" in w]


def _move_farm_exit_up(project: dict) -> None:
    for level in project["levels"]:
        if level["identifier"] != "hobford_east_farm":
            continue
        for layer in level["layerInstances"]:
            for entity in layer["entityInstances"]:
                ids = [f.get("__value") for f in entity["fieldInstances"] if f["__identifier"] == "id"]
                if ids == ["east_farm_to_gorge"]:
                    entity["px"][1] -= 64
                    return
    raise AssertionError("the farm's east exit")


def test_the_fantasy_worlds_side_exits_meet() -> None:
    assert _warnings_for() == []


def test_one_side_moved_alone_is_reported() -> None:
    warnings = _warnings_for(_move_farm_exit_up)
    assert any("'east_farm_to_gorge'" in w and "share 32 of 96" in w for w in warnings), warnings
