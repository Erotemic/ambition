"""Keep runnable binaries and the newest compiled library."""

import os
from pathlib import Path
import subprocess
import sys


SCRIPT = Path(__file__).resolve().parents[1] / "maintenance" / "prune_cargo_duplicates.py"


def test_prune_removes_only_older_selected_builds(tmp_path):
    profile = tmp_path / "debug"
    deps = profile / "deps"
    deps.mkdir(parents=True)
    old = "1234567890abcdef"
    new = "fedcba0987654321"

    def build(name, stamp):
        path = deps / name
        path.write_text(name)
        os.utime(path, (stamp, stamp))
        return path

    doomed = [
        build(f"libambition_render-{old}.rlib", 1),
        build(f"libambition_render-{old}.rmeta", 1),
        build(f"ambition_render-{old}.d", 1),
        build(f"app_it-{old}", 1),
    ]
    fingerprint = profile / ".fingerprint" / f"ambition_render-{old}"
    fingerprint.mkdir(parents=True)
    (fingerprint / "lib-ambition_render").write_text("built")
    keep = [
        build(f"libambition_render-{new}.rlib", 2),
        build("libambition_render-aaaabbbbccccdddd.rmeta", 3),
        build(f"libbevy-{old}.rlib", 1),
        build(f"libbevy-{new}.rlib", 2),
        build(f"app_it-{new}", 2),
        build(f"ambition_game_bin-{old}", 1),
        build(f"ambition_game_bin-{new}", 2),
    ]
    top_level = profile / "ambition_game_bin"
    os.link(keep[-2], top_level)

    def run(*args):
        return subprocess.run(
            [sys.executable, SCRIPT, *args],
            check=True, capture_output=True, text=True,
            env={**os.environ, "CARGO_TARGET_DIR": str(tmp_path)},
        ).stdout

    assert "Would remove 2 artifact build(s)" in run()
    assert all(path.exists() for path in doomed)

    assert "Removed 2 artifact build(s)" in run("--apply")
    assert all(not path.exists() for path in doomed)
    assert not fingerprint.exists()
    assert all(path.exists() for path in keep)
    assert top_level.read_text() == keep[-2].name
    assert "Would remove 0 artifact build(s)" in run()
