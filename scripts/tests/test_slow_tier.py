"""The slow tier leaves the default backbone and only it, and a rewrite keeps what it did not measure."""

from __future__ import annotations

import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts"))
sys.path.insert(0, str(REPO / "scripts" / "measure"))

import run_tests  # noqa: E402
import slow_tier  # noqa: E402

TIER = [("ambition_app::app_it", "two_peers::slow"), ("demo::demo_it", "lap::slow")]


def _argv(jobs, name):
    return next(job.argv for job in jobs if name in job.name)


def test_the_default_backbone_skips_each_tier_test_exactly():
    jobs = run_tests.build_jobs([], False, [], skip=TIER)
    if not run_tests.NEXTEST:
        argv = _argv(jobs, "workspace (default features)")
        assert argv[argv.index("--exact"):] == ["--exact", "--skip", "two_peers::slow",
                                                "--skip", "lap::slow"]
        return
    app =_argv(jobs, run_tests.APP_IT_BINARY)
    assert app[app.index("--exact"):] == ["--exact", "--skip", "two_peers::slow"]
    rest = " ".join(next(job.argv for job in jobs if job.name == "workspace (default features)"))
    assert "(binary_id(demo::demo_it) & test(=lap::slow))" in rest
    assert "two_peers::slow" not in rest


def test_the_exhaustive_plan_runs_the_tier():
    jobs = run_tests.build_jobs([], True, [], everything=True, skip=TIER)
    argvs = " ".join(" ".join(job.argv) for job in jobs)
    assert "two_peers::slow" not in argvs and "lap::slow" not in argvs


def test_a_rewrite_keeps_an_unmeasured_entry_and_drops_a_fast_one():
    row = {"binaries": [{"binary": "a", "seconds": 100.0,
                         "slow": {"now_slow": 70.0, "now_fast": 20.0}}]}
    previous = [("a", "now_fast", 90.0), ("a", "skipped", 80.0)]
    assert slow_tier.tier(row, 60.0, previous) == [("a", "skipped", 80.0), ("a", "now_slow", 70.0)]


def test_the_policy_binary_never_joins_the_tier():
    row = {"binaries": [{"binary": "ambition_workspace_policy::policy", "seconds": 200.0,
                         "slow": {"engine_policies": 177.0}}]}
    assert slow_tier.tier(row, 60.0) == []


def test_the_footer_names_the_tier_the_plan_skipped():
    jobs = run_tests.build_jobs([], False, [], skip=TIER)
    assert run_tests.slow_tier_skipped(jobs) == len(TIER)
    notice = run_tests.coverage_notice(False, False, slow_skipped=run_tests.slow_tier_skipped(jobs))
    assert "the slow tier: 2 test(s)" in notice
    assert "slow tier" not in run_tests.coverage_notice(False, False)
