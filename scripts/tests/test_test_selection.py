"""A change selects its crates, their dependents and the app modules that name them; anything the graph cannot see selects everything."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))

import test_selection as ts  # noqa: E402

APP = "game/ambition_app"


def _crate(root: Path, directory: str, name: str, deps: dict[str, str] = {}, lib: str = "") -> None:
    (root / directory / "src").mkdir(parents=True, exist_ok=True)
    lines = [f'[package]\nname = "{name}"\n\n[dependencies]']
    lines += [f'{dep} = {{ path = "{path}" }}' for dep, path in deps.items()]
    (root / directory / "Cargo.toml").write_text("\n".join(lines) + "\n")
    (root / directory / "src" / "lib.rs").write_text(lib)


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    """core <- combat <- platformer2d (an umbrella) <- app; render <- app; lone stands apart.
    combat re-exports core. app_it has a module per concern and a ledger row timing them."""
    members = ["crates/core", "crates/combat", "crates/render", "crates/lone", "crates/platformer2d", APP]
    (tmp_path / "Cargo.toml").write_text(f"[workspace]\nmembers = {json.dumps(members)}\n")
    _crate(tmp_path, "crates/core", "ambition_core")
    _crate(tmp_path, "crates/combat", "ambition_combat", {"ambition_core": "../core"},
           "pub use ambition_core;\n")
    _crate(tmp_path, "crates/render", "ambition_render")
    _crate(tmp_path, "crates/lone", "ambition_lone")
    _crate(tmp_path, "crates/platformer2d", "ambition_platformer2d", {"ambition_combat": "../combat"},
           "pub use ambition_combat as combat;\n")
    _crate(tmp_path, APP, "ambition_app",
           {"ambition_platformer2d": "../../crates/platformer2d", "ambition_render": "../../crates/render"})
    tests = tmp_path / APP / "tests"
    (tests / "common").mkdir(parents=True)
    (tests / "dev_checks").mkdir()
    (tests / "app_it.rs").write_text("mod common;\nmod fights;\nmod paint;\nmod cheap;\nmod core_user;\n")
    (tests / "common" / "mod.rs").write_text("")
    (tests / "fights.rs").write_text("use ambition_platformer2d::{combat::Hit, persistence};\n")
    (tests / "paint.rs").write_text("fn f() { ambition_render::draw(); }\n")
    (tests / "cheap.rs").write_text("fn f() {}\n")
    (tests / "core_user.rs").write_text("use ambition_combat::ambition_core::Tick;\n")
    (tests / "dev_checks" / "walk.rs").write_text("fn f() { ambition_render::draw(); }\n")
    modules = {"fights": [1, 30.0], "paint": [2, 50.0], "cheap": [4, 8.0], "core_user": [1, 40.0],
               "dev_checks": [0, 0.0]}
    row = {"kind": "tests", "lane": "full gate", "filtered": False, "binaries": [
        {"binary": "ambition_app::app_it", "seconds": 128.0, "modules": modules,
         "slow": {"paint::slow_one": 45.0}},
        {"binary": "ambition_render", "seconds": 3.0},
        {"binary": "ambition_lone", "seconds": 7.0},
    ]}
    ledger = tmp_path / ts.LEDGER
    ledger.parent.mkdir(parents=True)
    ledger.write_text(json.dumps({"kind": "tests", "lane": "full gate", "filtered": True}) + "\n"
                      + json.dumps(row) + "\n")
    return tmp_path


def test_a_crate_change_selects_the_crate_and_its_dependents_and_no_other(repo):
    selection = ts.select(repo, ["crates/core/src/lib.rs"])
    assert selection.everything is None
    assert set(selection.packages) == {"ambition_core", "ambition_combat", "ambition_platformer2d",
                                       "ambition_app"}
    assert selection.packages["ambition_core"] == ["changed"]


def test_app_modules_are_selected_by_the_crates_they_name_through_an_alias_or_a_reexport(repo):
    selection = ts.select(repo, ["crates/combat/src/lib.rs"])
    # `ambition_platformer2d::{combat::Hit}` names combat through the umbrella's alias.
    assert "names ambition_combat" in selection.app_modules["fights"]
    # A module that names core through combat's re-export is not taken for naming combat.
    assert "core_user" in selection.app_modules
    assert "paint" not in selection.app_modules
    selection = ts.select(repo, ["crates/core/src/lib.rs"])
    assert selection.app_modules["core_user"] == ["names ambition_core (through ambition_combat)"]
    assert "names ambition_core (through ambition_combat)" in selection.app_modules["fights"]


def test_the_cheap_modules_ride_along_whenever_app_it_runs_and_dev_checks_never_do(repo):
    selection = ts.select(repo, ["crates/render/src/lib.rs"])
    assert selection.app_modules["cheap"] == ["smoke set: 2.0 s a test"]
    assert "dev_checks" not in selection.app_modules
    assert "fights" not in selection.app_modules
    # The unfiltered row is read, not the newer filtered one.
    assert ts.test_cost.last_full_row(repo / ts.LEDGER)["binaries"]


def test_a_module_the_ledger_never_timed_is_in_the_smoke_set(repo):
    (repo / APP / "tests" / "fresh.rs").write_text("")
    selection = ts.select(repo, [f"{APP}/tests/fresh.rs"])
    assert selection.app_modules["fresh"][0].endswith("its own source")
    assert "smoke set: not timed yet (a new module runs)" in selection.app_modules["fresh"]


def test_a_changed_test_file_selects_its_module_and_no_crate_but_the_app(repo):
    selection = ts.select(repo, [f"{APP}/tests/paint.rs"])
    assert set(selection.packages) == {"ambition_app"}
    assert "paint" in selection.app_modules and "fights" not in selection.app_modules
    # A dev check's file is its module's source too.
    assert "dev_checks" in ts.select(repo, [f"{APP}/tests/dev_checks/walk.rs"]).app_modules


def test_a_crate_no_app_module_reaches_selects_no_app_tests(repo):
    selection = ts.select(repo, ["crates/lone/src/lib.rs"])
    assert set(selection.packages) == {"ambition_lone"}
    assert selection.app_modules == {}


@pytest.mark.parametrize("path, why", [
    ("Cargo.lock", "what every crate is built from"),
    (".gitmodules", "what every crate is built from"),
    (f"{APP}/tests/common/mod.rs", "a helper every app_it module can use"),
    (f"{APP}/src/lib.rs", "the app crate that every app_it module composes"),
    ("third_party/vendored/src/lib.rs", "a path no rule knows"),
])
def test_what_the_graph_cannot_see_selects_everything(repo, path, why):
    assert ts.select(repo, ["crates/lone/src/lib.rs", path]).everything == f"{path}: {why}"


def test_prose_scripts_and_measurements_select_the_tooling_job_only(repo):
    paths = ["docs/x.md", "scripts/run_tests.py", "dev/journals/x.json", "art/a.png", ".gitignore", "run_tests.sh"]
    selection = ts.select(repo, paths)
    assert selection.everything is None and selection.packages == {}
    assert [entry.split(":")[0] for entry in selection.tooling] == [p for p in paths if p != "art/a.png"]


def test_names_in_reads_each_name_of_a_use_group_and_ignores_the_umbrellas_own_name(repo):
    workspace = ts.load_workspace(repo)
    source = "use ambition_platformer2d::{combat::{Hit, Miss}, prelude::*};\nambition_render::x();"
    assert ts.names_in(source, workspace) == {"ambition_combat", "ambition_render"}


def test_a_curated_module_names_the_crate_of_each_name_it_exports(repo):
    (repo / "crates/platformer2d/src/lib.rs").write_text(
        "pub use ambition_combat as combat;\n"
        "pub mod world {\n    pub use ambition_core::{rooms, collision as solid};\n"
        "    pub use ambition_render::paint::{Paint,\n        Brush};\n}\n"
        "pub mod extension {\n    pub use ambition_lone as world;\n}\n")
    workspace = ts.load_workspace(repo)
    assert ts.names_in("use ambition_platformer2d::world::rooms::Room;", workspace) == {"ambition_core"}
    assert ts.names_in("ambition_platformer2d::world::solid::hit()", workspace) == {"ambition_core"}
    assert ts.names_in("use ambition_platformer2d::{world::{Brush, rooms}};", workspace) == {
        "ambition_render", "ambition_core"}
    # The module alone stands for every crate it exports from; the module's own
    # alias (`extension::world`) is not the root's `world`.
    assert ts.names_in("use ambition_platformer2d::world;", workspace) == {"ambition_core", "ambition_render"}


def test_a_changed_line_that_holds_a_modules_literal_selects_that_module(repo):
    (repo / APP / "tests/story.rs").write_text('const WHO: &str = "npc_robin_hood"; const NO: &str = "npc_tuck";\n')
    (repo / APP / "tests/other.rs").write_text('const WHO: &str = "npc_little_john";\n')
    scene = "crates/render/assets/scene.ron"
    # (A module the ledger never timed is in the smoke set as well.)
    by_literal = lambda selection, module: [r for r in selection.app_modules.get(module, []) if r.startswith("its")]
    selection = ts.select(repo, [scene], changes={scene: 'Say(role: "npc_robin_hood", text: "Hi")'})
    assert by_literal(selection, "story") == [f'its "npc_robin_hood" is in the change to {scene}']
    assert by_literal(selection, "other") == []
    # Without the lines (a hypothetical change), the crate graph alone selects.
    assert by_literal(ts.select(repo, [scene]), "story") == []
    # A literal shorter than LITERAL_CHARS names too much to select by.
    (repo / APP / "tests/other.rs").write_text('const WHO: &str = "npc";\n')
    assert by_literal(ts.select(repo, [scene], changes={scene: "npc_x"}), "other") == []


def test_changed_lines_are_the_lines_a_path_adds_or_removes_and_a_new_files_text(repo):
    import subprocess
    git = lambda *args: subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True)
    git("init", "-q")
    git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "base")
    (repo / "crates/render/src/lib.rs").write_text("keep\nold\n")
    git("add", "-A")
    git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "one")
    git("branch", "base")
    (repo / "crates/render/src/lib.rs").write_text("keep\nnew\n")
    (repo / "crates/render/src/fresh.rs").write_text("all of it\n")
    lines = ts.changed_lines(repo, "base", ["crates/render/src/lib.rs", "crates/render/src/fresh.rs"])
    assert lines["crates/render/src/lib.rs"].splitlines() == ["old", "new"]
    assert lines["crates/render/src/fresh.rs"] == "all of it"


def test_the_estimate_sums_the_selected_modules_and_packages_less_the_slow_tier(repo):
    selection = ts.select(repo, [f"{APP}/tests/paint.rs", "crates/lone/src/lib.rs"])
    # paint 50 and cheap 8, less paint's slow-tier test (45), and lone's unit tests (7).
    assert ts.estimate(repo, selection, skip={("ambition_app::app_it", "paint::slow_one")}) == 50 + 8 - 45 + 7
    assert ts.estimate(repo, ts.select(repo, ["Cargo.toml"])) == 128 + 3 + 7


def test_a_path_outside_every_crate_selects_the_crates_that_link_into_it(repo):
    import subprocess
    (repo / "maps").mkdir()
    (repo / "maps" / "world.ldtk").write_text("{}")
    (repo / "crates/render/assets").mkdir()
    (repo / "crates/render/assets/world.ldtk").symlink_to("../../../maps/world.ldtk")
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "add", "crates/render/assets/world.ldtk"], cwd=repo, check=True)
    selection = ts.select(repo, ["maps"])
    assert selection.everything is None
    assert selection.packages["ambition_render"][0] == "maps: read through crates/render/assets/world.ldtk"
    assert "paint" in selection.app_modules
    assert ts.select(repo, ["elsewhere/x.rs"]).everything == "elsewhere/x.rs: a path no rule knows"


def test_a_tool_a_test_reads_by_a_string_selects_that_test_and_a_comment_selects_nothing(repo):
    import subprocess
    (repo / "crates/lone/tests").mkdir()
    (repo / "crates/lone/tests/sounds.rs").write_text('fn dir() -> &str { "../../tools/renderer/sounds" }\n')
    (repo / "crates/core/src/lib.rs").write_text("// the cues live in `tools/renderer/sounds`\n")
    (repo / APP / "tests/cheap.rs").write_text('const RECIPES: &str = "tools/renderer/sounds";\n')
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "add", "-A"], cwd=repo, check=True)
    selection = ts.select(repo, ["tools/renderer"])
    assert selection.everything is None
    # A crate's own test: that crate alone, not its dependents; the comment in core is no read.
    assert set(selection.packages) == {"ambition_lone", "ambition_app"}
    assert "tools/renderer: named in a string in its source" in selection.app_modules["cheap"]
    assert ts.select(repo, ["tools/other"]).everything == "tools/other: a path no rule knows"


def test_a_tools_own_source_runs_its_test_job_and_not_everything(repo):
    import subprocess
    sys.path.insert(0, str(REPO / "scripts"))
    import run_tests
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    path = "tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/defs.py"
    selection = ts.select(repo, [path])
    assert selection.everything is None and not selection.packages
    assert selection.tools == {"ldtk authoring tool tests": [f"{path}: the tool's own source"]}
    assert selection.tooling == [f"{path}: a repo guard may import the tool"]
    jobs = run_tests.changed_jobs(selection, [])
    assert [job.name for job in jobs][1:] == ["ldtk authoring tool tests"]


def test_the_changed_plan_builds_the_workspace_and_narrows_only_what_runs(monkeypatch):
    sys.path.insert(0, str(REPO / "scripts"))
    import run_tests
    monkeypatch.setattr(run_tests, "NEXTEST", True)
    selection = ts.Selection(packages={"ambition_app": ["x"], "ambition_combat": ["changed"]},
                             app_modules={"fights": ["x"], "smash_ride": ["x"]}, tooling=["a"])
    skip = [("ambition_app::app_it", "fights::slow"), ("ambition_app::app_it", "paint::slow"),
            ("ambition_combat", "hits::slow"), ("ambition_render", "draw::slow")]
    python, rest, units, app = run_tests.changed_jobs(selection, [], skip=skip)
    for job in (rest, units, app):
        # The workspace's own build: naming crates to cargo changes the features it unifies.
        assert job.argv[job.argv.index("--workspace") + 1:][:2] == run_tests.WORKSPACE_FEATURES
        assert "-p" not in job.argv and "--exclude" not in job.argv
    expression = rest.argv[rest.argv.index("-E") + 1]
    assert expression.startswith("(package(=ambition_app) | package(=ambition_combat)) and not kind(lib)")
    runner = next(arg for arg in units.argv if "unit_test_runner.py" in arg)
    assert runner.endswith('"ambition_app,ambition_combat"]')
    assert "--no-fail-fast" in units.argv and units.argv[-3:] == ["--exact", "--skip", "hits::slow"]
    tail = app.argv[app.argv.index("--report-time") + 1:]
    assert tail == ["fights::", "smash_ride::", "--skip", "fights::slow"]
    assert "--exact" not in app.argv
    assert run_tests.changed_jobs(ts.Selection(tooling=["a"]), []) == [python]
    assert run_tests.changed_jobs(ts.Selection(), []) == []
