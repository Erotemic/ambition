"""The ratchet of the code that reads a main camera.

`check_main_camera_readers.py` runs one search and compares each line with a
classified baseline. Each arm below builds a scratch tree, so that the result
does not depend on the camera readers the repository has today. The last arm
runs the check on the repository.
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

import pytest

REPO = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip()
)
SCRIPT = REPO / "scripts/checks/check_main_camera_readers.py"

#: A drawing that follows the first main camera: the defect.
READ = "    cameras: Query<(&Transform, Option<&Projection>), With<MainCamera>>,"
#: The same drawing, reading the sight of its own view.
CONVERTED = "    sights: Res<ViewSights>,"


def load():
    spec = importlib.util.spec_from_file_location("main_camera_readers", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def rig(tmp_path, capsys):
    module = load()
    baseline_path = tmp_path / "main-camera-readers.json"

    def write(relative: str, text: str):
        path = tmp_path / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def check(reads=()):
        baseline = {"classes": {"the camera stage": "it places the cameras"}, "reads": list(reads)}
        baseline_path.write_text(json.dumps(baseline), encoding="utf-8")
        capsys.readouterr()
        code = module.main([], repo=tmp_path, baseline_path=baseline_path)
        return code, capsys.readouterr().out

    return module, tmp_path, write, check


def entry(file: str, code: str = READ.strip()) -> dict:
    return {"file": file, "code": code, "class": "the camera stage"}


def system(line: str) -> str:
    return f"fn place_motes(\n{line}\n) {{}}\n"


def test_a_new_camera_reader_is_red_and_names_its_line(rig):
    _, _, write, check = rig
    write("crates/scratch/src/motes.rs", system(READ))
    code, out = check()
    assert code == 1
    assert "crates/scratch/src/motes.rs:2: " + READ.strip() in out
    assert "ViewSights::sight_for" in out


def test_the_same_tree_is_green_when_the_reader_is_classified_or_converted(rig):
    """The control: it is the reader that is red, not the tree."""

    _, _, write, check = rig
    write("crates/scratch/src/motes.rs", system(READ))
    code, out = check([entry("crates/scratch/src/motes.rs")])
    assert code == 0, out
    write("crates/scratch/src/motes.rs", system(CONVERTED))
    code, out = check()
    assert code == 0, out


def test_each_spelling_of_the_search_is_found(rig):
    module, root, write, _ = rig
    spellings = [
        "cameras: Query<&Transform, With<MainCamera>>,",
        "cameras: Query<&Camera, With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>>,",
        "cameras: Query<(Entity, Has<MainCamera>)>,",
        "cameras: Query<(&Transform, &MainCamera)>,",
        "cameras: Query<&Camera, GameplayOutputCamera>,",
        "presented: ambition_sim_view::PresentedViewState,",
    ]
    # Leaving the cameras out, or naming the marker in a use, reads no camera.
    not_reads = [
        "motes: Query<&mut Transform, Without<MainCamera>>,",
        "use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;",
        "commands.spawn((Camera2d, MainCamera));",
    ]
    write("game/scratch/src/lib.rs", "fn f(\n" + "\n".join(spellings + not_reads) + "\n) {}\n")
    assert [line["code"] for line in module.find(root)] == spellings


def test_a_baseline_line_the_search_no_longer_finds_is_red(rig):
    _, _, write, check = rig
    # A tree where the search finds something: a search that finds nothing is
    # red for another reason.
    write("crates/scratch/src/camera.rs", system(READ))
    write("crates/scratch/src/motes.rs", system(CONVERTED))
    code, out = check([entry("crates/scratch/src/camera.rs"), entry("crates/scratch/src/motes.rs")])
    assert code == 1
    assert "no longer finds" in out
    assert "crates/scratch/src/motes.rs: " + READ.strip() in out


def test_test_code_is_not_counted(rig):
    module, root, write, _ = rig
    write("crates/scratch/src/motes/tests.rs", system(READ))
    write(
        "crates/scratch/src/inline.rs",
        "fn production() {}\n#[cfg(test)]\nmod tests {\n" + system(READ) + "}\n",
    )
    assert module.find(root) == []


def test_the_repository_is_green():
    result = subprocess.run([sys.executable, str(SCRIPT)], capture_output=True, text=True, cwd=REPO)
    assert result.returncode == 0, result.stdout + result.stderr
