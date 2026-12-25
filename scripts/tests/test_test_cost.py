"""The ledger of the time of each test (`scripts/lib/test_cost.py`).

The ledger exists so that the growth of a suite can be seen: which binary and
which module got more tests, and which tests got slower. Each arm checks one
part of that chain: the line that nextest prints, the job stream that carries
it (stderr), the row, and the report that compares two rows.
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import test_cost  # noqa: E402

_spec = importlib.util.spec_from_file_location("run_tests_for_test_cost", REPO / "scripts" / "run_tests.py")
run_tests = importlib.util.module_from_spec(_spec)
# Registered before exec: `@dataclass` resolves annotations through sys.modules.
sys.modules[_spec.name] = run_tests
_spec.loader.exec_module(run_tests)

_report_spec = importlib.util.spec_from_file_location("test_cost_report", REPO / "scripts" / "measure" / "test_cost_report.py")
report = importlib.util.module_from_spec(_report_spec)
sys.modules[_report_spec.name] = report
_report_spec.loader.exec_module(report)


def test_an_end_of_test_line_is_read_with_and_without_its_counter_and_colour():
    assert test_cost.parse_status_line(
        "        PASS [   0.011s] ( 1/72) ambition_geometry combat_volume::tests::a_hull"
    ) == ("ambition_geometry", "combat_volume::tests::a_hull", 0.011, "PASS")
    assert test_cost.parse_status_line(
        "        FAIL [ 126.771s] ambition_app::app_it the_gate_network::a_dial"
    ) == ("ambition_app::app_it", "the_gate_network::a_dial", 126.771, "FAIL")
    assert test_cost.parse_status_line(
        "\x1b[32m        PASS\x1b[0m [   2.500s] (57/63) ambition_app::app_it duel_arena::a_fight"
    ) == ("ambition_app::app_it", "duel_arena::a_fight", 2.5, "PASS")


def test_a_line_printed_while_a_test_runs_is_not_an_end():
    # A slow test prints `SLOW` while it runs, and its end later: counting the
    # first would count the test twice.
    assert test_cost.parse_status_line("        SLOW [> 30.000s] ambition_app::app_it duel_arena::a_fight") is None
    assert test_cost.parse_status_line("     Summary [ 536.492s] 63 tests run: 63 passed") is None
    assert test_cost.parse_status_line("test duel_arena::a_fight ... ok") is None


def test_a_libtest_job_records_each_timed_result_under_the_binary_cargo_named():
    """The app's tests run under libtest (`run_tests.nextest_split`). Its
    result lines do not name a binary; cargo names it before it runs it."""
    times = test_cost.TestTimes("ambition_app::app_it", "ambition_app")
    times.feed("test duel_arena::a_fight ... ok <12.500s>")
    times.feed("     Running unittests src/lib.rs (target/debug/deps/ambition_geometry-0a1b2c)")
    times.feed("test hull::a_test ... FAILED <0.010s>")
    times.feed("     Running tests/app_it.rs (target/debug/deps/app_it-3d4e5f)")
    times.feed("test the_gate_network::a_dial ... ok <3.000s>")
    times.feed("test probe_only ... ignored")
    times.feed("test untimed ... ok")
    assert times.tests == {
        ("ambition_app::app_it", "duel_arena::a_fight"): (12.5, "PASS"),
        ("ambition_geometry", "hull::a_test"): (0.01, "FAIL"),
        ("ambition_app::app_it", "the_gate_network::a_dial"): (3.0, "PASS"),
    }


def test_a_unit_test_cut_by_its_stderr_name_lands_under_the_binary_libtest_started():
    """The unit-test job runs every crate's binary in turn. Cargo names each on
    stderr and libtest starts it on stdout; two threads read the two, so a name
    can arrive before the last results of the binary before it."""
    times = test_cost.TestTimes()
    times.feed("     Running unittests src/lib.rs (target/debug/deps/ambition_geometry-0a1b2c)")
    times.feed("running 2 tests")
    times.feed("test hull::a_test ... ok <0.500s>")
    times.feed("     Running unittests src/lib.rs (target/debug/deps/ambition_combat-3d4e5f)")
    times.feed("test hull::late ... FAILED <0.010s>")
    times.feed("running 1 tests")
    times.feed("test hits::a_test ... ok <2.000s>")
    assert times.tests == {
        ("ambition_geometry", "hull::a_test"): (0.5, "PASS"),
        ("ambition_geometry", "hull::late"): (0.01, "FAIL"),
        ("ambition_combat", "hits::a_test"): (2.0, "PASS"),
    }


def test_unit_and_app_tests_run_under_libtest_with_their_times_when_nextest_runs_the_rest(monkeypatch):
    monkeypatch.setattr(run_tests, "NEXTEST", True)
    skip = [("ambition_combat", "hits::slow"), ("ambition_app::app_it", "fight::slow"),
            ("ambition_content::content_it", "boss::slow")]
    rest, units, app = run_tests.nextest_split(["--workspace"], ["a_filter"], "workspace", skip=skip)
    expression = rest.argv[rest.argv.index("-E") + 1]
    assert "nextest" in rest.argv and "not kind(lib)" in expression
    assert f"not binary_id({run_tests.APP_IT_BINARY})" in expression
    assert "test(=boss::slow)" in expression and "hits::slow" not in expression
    assert units.argv[:5] == [run_tests.CARGO, "test", "--workspace", "--no-fail-fast", "--lib"]
    assert "--report-time" in units.argv and units.argv[-2:] == ["--skip", "hits::slow"]
    assert app.argv[:5] == [run_tests.CARGO, "test", "--workspace", "--no-fail-fast", "--test"]
    assert "--report-time" in app.argv and app.test_binary == run_tests.APP_IT_BINARY
    assert app.argv[-2:] == ["--skip", "fight::slow"]
    (rest, units) = run_tests.nextest_split(["-p", "ambition_combat"], [], "combat", app_it=False)
    assert "--lib" in units.argv and "app_it" not in " ".join(rest.argv + units.argv)
    monkeypatch.setattr(run_tests, "NEXTEST", False)
    (only,) = run_tests.nextest_split(["--workspace"], [], "workspace")
    assert "nextest" not in only.argv


def test_a_job_records_the_tests_that_nextest_reports_on_stderr():
    """nextest writes its status lines to stderr. A collector fed from stdout
    only would record no test, and the ledger would have no row."""
    job = run_tests.Job("probe", [
        sys.executable, "-c",
        "import sys\n"
        "print('        PASS [   3.250s] ( 1/2) crate::bin slow_module::a_test', file=sys.stderr)\n"
        "print('        PASS [   0.010s] ( 2/2) crate::bin fast_module::a_test', file=sys.stderr)\n",
    ])
    times = test_cost.TestTimes()
    code, *_ = run_tests.run_job_streaming(job, dict(os.environ), times)
    assert code == 0
    assert times.tests == {
        ("crate::bin", "slow_module::a_test"): (3.25, "PASS"),
        ("crate::bin", "fast_module::a_test"): (0.01, "PASS"),
    }


def test_a_row_keeps_counts_for_every_module_and_names_only_the_slow_tests():
    tests = {
        ("crate::bin", "a::slow"): (4.0, "PASS"),
        ("crate::bin", "a::fast"): (0.2, "PASS"),
        ("crate::bin", "b::broken"): (1.5, "FAIL"),
        ("crate", "unit::tiny"): (0.001, "PASS"),
    }
    entry = test_cost.row({"schema": 1}, "full gate", False, 6, [("job", tests)])
    by_binary = {b["binary"]: b for b in entry["binaries"]}
    app = by_binary["crate::bin"]
    assert (app["count"], app["failed"], app["seconds"]) == (3, 1, 5.7)
    assert app["modules"] == {"a": [2, 4.2], "b": [1, 1.5]}
    assert app["slow"] == {"a::slow": 4.0, "b::broken": 1.5}
    assert by_binary["crate"]["slow"] == {}
    assert test_cost.row({"schema": 1}, "full gate", False, 6, [("libtest job", {})]) is None


def test_the_report_names_what_changed_since_the_earlier_row(tmp_path, capsys):
    ledger = tmp_path / "test_cost.jsonl"
    before = {("crate::bin", "a::kept"): (2.0, "PASS"), ("crate::bin", "gone::old"): (1.0, "PASS")}
    after = {("crate::bin", "a::kept"): (12.0, "PASS"), ("crate::bin", "new::added"): (3.0, "PASS"),
             ("crate::bin", "new::other"): (0.5, "PASS")}
    for tests in (before, after):
        test_cost.append(ledger, test_cost.row({"schema": 1, "commit": "abc"}, "full gate", False, 6, [("job", tests)]))
    # A filtered row is not a size of the binary, so it is not the baseline.
    test_cost.append(ledger, test_cost.row({"schema": 1}, "-k filtered", True, 6,
                                           [("job", {("crate::bin", "a::kept"): (1.0, "PASS")})]))
    assert report.main(["--ledger", str(ledger)]) == 0
    out = capsys.readouterr().out
    assert "3 tests, 0 failed" in out
    assert "+1 tests, +12 s of test time" in out
    assert "modules added: new" in out and "modules removed: gone" in out
    assert "+10.0 s  a::kept" in out


def test_a_libtest_json_run_is_imported_as_a_row(tmp_path):
    run = tmp_path / "run.jsonl"
    run.write_text("\n".join(json.dumps(event) for event in [
        {"type": "suite", "event": "started", "test_count": 2},
        {"type": "test", "name": "a::slow", "event": "ok", "exec_time": 7.5},
        {"type": "test", "name": "b::broken", "event": "failed", "exec_time": 0.5},
    ]) + "\n")
    ledger = tmp_path / "test_cost.jsonl"
    assert report.main(["--ledger", str(ledger), "--import-libtest-json", str(run),
                        "--binary-name", "crate::bin", "--threads", "6"]) == 0
    (entry,) = test_cost.read(ledger)
    (binary,) = entry["binaries"]
    assert (binary["count"], binary["failed"], binary["slow"]) == (2, 1, {"a::slow": 7.5})
