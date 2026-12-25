"""`./run_tests.sh --local` plans the owner's check of each changed path, and a
path or a step that verifies nothing is never reported green
(`scripts/lib/local_check.py`)."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO = Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip())
sys.path.insert(0, str(REPO / "scripts" / "lib"))

import local_check  # noqa: E402


def plan(*paths: str, packages: tuple[str, ...] = (), k: str | None = None) -> local_check.Plan:
    return local_check.plan_for(REPO, list(paths), list(packages), k)


def argvs(result: local_check.Plan) -> list[list[str]]:
    return [step.argv for step in result.steps]


def test_a_source_edit_runs_its_crates_unit_tests_alone():
    result = plan("crates/ambition_combat/src/damage_types.rs")
    assert argvs(result) == [["cargo", "test", "-p", "ambition_combat", "--lib", "--"]]
    assert not result.unverified


def test_a_filter_narrows_the_unit_tests():
    result = plan("crates/ambition_combat/src/damage_types.rs", k="hitbox")
    assert argvs(result) == [["cargo", "test", "-p", "ambition_combat", "--lib", "--", "hitbox"]]


def test_an_app_module_runs_as_a_filter_of_the_lanes_app_it_build():
    module = next(p.stem for p in sorted((REPO / "game/ambition_app/tests").glob("*.rs"))
                  if p.stem not in ("app_it", "common", "dev_checks"))
    (step,) = plan(f"game/ambition_app/tests/{module}.rs").steps
    assert step.argv[:6] == ["cargo", "test", *local_check.WORKSPACE_ARGS, "--test"]
    assert step.argv[-1] == f"{module}::"


def test_an_authored_content_edit_runs_the_declared_content_check():
    (step,) = plan("game/ambition_content/assets/data/door_locks.ron").steps
    check = local_check.content_check(REPO, local_check.ts.load_workspace(REPO), "ambition_content")
    assert check and step.argv == ["cargo", "test", "-p", "ambition_content", "--lib", "--", check, "--exact"]


def test_a_world_in_the_map_submodule_is_checked_by_the_crate_that_links_it():
    (step,) = plan("game/ambition_map_assets/ambition_content/worlds/art.ldtk").steps
    assert step.name == "ambition_content: content check"
    assert "read through game/ambition_content/assets/worlds/art.ldtk" in step.reasons[0]


def test_what_no_local_rule_bounds_is_not_verified():
    result = plan("Cargo.lock", "game/ambition_app/tests/common/mod.rs")
    assert not result.steps
    assert [path for path, _ in result.unverified] == ["Cargo.lock", "game/ambition_app/tests/common/mod.rs"]


def test_a_script_runs_the_tests_that_name_it():
    result = plan("scripts/lib/local_check.py")
    assert any("pytest" in argv and "scripts/tests/test_local_check.py" in argv for argv in argvs(result))
    assert not result.unverified


def test_a_step_that_ran_no_test_counts_zero():
    """The runner reads zero as NOT VERIFIED; a missing count is not zero."""
    assert local_check.count_tests("test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out") == 0
    assert local_check.count_tests("test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out\n"
                                   "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out") == 5
    assert local_check.count_tests("==== 7 passed in 0.31s ====") == 7
    assert local_check.count_tests("Finished `dev` profile") is None
