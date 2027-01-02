"""The selector keeps editable tool installations local to each checkout."""

from __future__ import annotations

import os
import subprocess
from pathlib import Path

import pytest

REPO = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip()
)
LIB = REPO / "scripts/lib/tool_python.sh"


def select(project_dir: Path, store: Path) -> str:
    """Run the shell resolver the way run_tests.sh does."""
    script = (
        f'source "{LIB}"; '
        f'ambition_select_tool_python "{project_dir}" "" 0'
    )
    env = {**os.environ, "AMBITION_TOOL_VENVS": str(store)}
    env.pop("PYTHON", None)
    # A machine that names one global interpreter must not change what these
    # tests resolve; `AMBITION_PYTHON` has its own test below.
    env.pop("AMBITION_PYTHON", None)
    out = subprocess.run(
        ["bash", "-c", script], capture_output=True, text=True, env=env
    )
    return out.stdout.strip()


def make_venv(store: Path, project: Path) -> Path:
    directory = subprocess.check_output(
        ["bash", "-c", 'source "$1"; ambition_tool_venv_dir "$2"', "bash", LIB, project],
        env={**os.environ, "AMBITION_TOOL_VENVS": str(store)}, text=True,
    ).strip()
    exe = Path(directory) / "bin" / "python"
    exe.parent.mkdir(parents=True, exist_ok=True)
    exe.write_text("#!/bin/sh\nexit 0\n")
    exe.chmod(0o755)
    return exe


@pytest.fixture
def tree(tmp_path):
    main = tmp_path / "one" / "proj"
    other = tmp_path / "two" / "proj"
    main.mkdir(parents=True)
    other.mkdir(parents=True)
    return main, other, tmp_path / "store"


def test_same_name_does_not_share_an_editable_install(tree):
    main, other, store = tree
    first = make_venv(store, main)
    second = make_venv(store, other)
    assert first != second
    assert select(main, store) == str(first)
    assert select(other, store) == str(second)


def test_a_directorys_own_venv_still_wins(tree):
    main, _, store = tree
    tool_dir = main / "tools" / "renderer"
    tool_dir.mkdir(parents=True)
    make_venv(store, main)
    own = make_venv(store, tool_dir)
    assert select(tool_dir, store) == str(own)


def test_no_venv_anywhere_still_falls_back_to_python3(tree):
    """⛔ The pre-existing behaviour for a fresh clone must survive."""
    main, other, store = tree
    store.mkdir(parents=True, exist_ok=True)
    assert select(other, store) in {"python3", "python"}


def test_this_repository_resolves_to_an_interpreter_that_can_host_the_lane():
    """The live case, asserted rather than assumed: whatever this checkout
    resolves to must actually import what the Python lane needs."""
    script = f'source "{LIB}"; ambition_select_tool_python "{REPO}" "" 0'
    env = {**os.environ}
    env.pop("PYTHON", None)
    chosen = subprocess.run(
        ["bash", "-c", script], capture_output=True, text=True, env=env
    ).stdout.strip()
    probe = subprocess.run(
        [chosen, "-c", "import soundfile, tree_sitter_rust"],
        capture_output=True, text=True,
    )
    assert probe.returncode == 0, (
        f"{chosen} cannot host the Python lane: {probe.stderr.strip()}\n"
        "run_tests.py refuses the whole suite when this happens."
    )


if __name__ == "__main__":
    raise SystemExit(pytest.main([__file__, "-q"]))


def test_ambition_python_is_the_interpreter_the_machine_already_has(tree):
    """`AMBITION_PYTHON` beats every implicit road, and a tool override beats it.

    A desk with one global environment for everything sets it once, and no tool
    on that machine resolves to a per-tool venv. The store venv here EXISTS, so
    the first row is not satisfied by an empty store falling through.
    """
    main, _other, store = tree
    expected = make_venv(store, main)
    base = {k: v for k, v in os.environ.items() if k not in ("PYTHON", "AMBITION_PYTHON")}
    base["AMBITION_TOOL_VENVS"] = str(store)

    def resolve(override: str, **env: str) -> str:
        script = f'source "{LIB}"; ambition_select_tool_python "{main}" "{override}" 0'
        return subprocess.run(
            ["bash", "-c", script], capture_output=True, text=True, env={**base, **env}
        ).stdout.strip()

    assert resolve("") == str(expected)
    assert resolve("", AMBITION_PYTHON="/opt/global/bin/python") == "/opt/global/bin/python"
    assert (
        resolve("TOOL_PY", AMBITION_PYTHON="/opt/global/bin/python", TOOL_PY="/opt/tool/python")
        == "/opt/tool/python"
    ), "a tool that cannot run on the global interpreter must still name its own"
