#!/usr/bin/env python3
"""Ambition test runner and front door to the Cargo/Python suite.

The default backbone runs repository-coupled Python checks plus one
`cargo test --workspace` build graph. Detached maintainer-tool tests and periodic
repository-maintenance checks are opt-in. The exhaustive feature-gated plan is
available explicitly but is not the default development loop.

Useful forms::

    ./run_tests.sh
    ./run_tests.sh --rust
    ./run_tests.sh --tool-tests
    ./run_tests.sh --maintenance
    ./run_tests.sh -p <crate>
    ./run_tests.sh -k <substring>
    ./run_tests.sh --list
    ./run_tests.sh --run-everything-you-probably-dont-need-this
    ./run_tests.sh --heavy

Every run writes `target/run_tests_status.json` (or `--status-json PATH`) with a
state of `running`, `done`, `aborted` (stopped early on the disk floor),
`incomplete` (a lane could not run at all) or `crashed`, plus its pid and final
tally. A FAILED job's row also carries `failure_evidence`: the panic locations
and their messages, assertion text and failure roster that identify what broke
— see [`FailureEvidence`], which exists so a rare failure records itself rather
than depending on somebody having watched the run. ⛔ ONLY `done` MEANS THE PLAN RAN: the other terminal states also carry
`exit_code`, `aborted` names the job it refused to start in `aborted_on_disk`
with a `never_ran` count, and `incomplete` names each blocked lane and its
remedy in `unrunnable`. External
waiters should read that status file rather than process-scan for `run_tests.py`.
An empty job plan or unknown package is an error; the process exits nonzero when
any selected job fails."""
from __future__ import annotations

import sys as _sys
from pathlib import Path as _Path
_sys.path.insert(0, str(_Path(__file__).resolve().parents[1]))

import argparse
import json
import os
import tempfile
import collections
import re
import shutil
import subprocess
import sys
import threading
import time
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
# External waiters read this state file; process-name polling can match the waiter itself.
STATUS_NAME = "run_tests_status.json"
#: Set for every child process a run spawns, so a `run_tests.py` started
#: INSIDE a job can tell it is nested and must not overwrite the shared
#: status file. The value is the OUTER run's pid, so the outer run itself
#: still recognises the variable as its own.
NESTED_ENV = "AMBITION_RUN_TESTS_OUTER_PID"
# Share the repository disk-headroom policy rather than duplicating it in this runner.
from scripts.checks.check_disk_headroom import MIN_FREE_GB, free_gb_on_target, target_dir  # noqa: E402
from scripts.measure.slow_tier import (PYTHON, ROUTINE, ROUTINE_THRESHOLD, TIER, WIDE,  # noqa: E402
                                       WIDE_THRESHOLD, read_tier)

# The floor for ABANDONING a run in progress, as opposed to refusing to
# start one. Deliberately far below `MIN_FREE_GB`: dipping under the
# full-suite floor mid-run is ordinary and finishing is usually right;
# this is the point where the NEXT job would fail for a reason its own
# error message cannot express.
ABORT_FREE_GB = 6.0

# Keep shared measurement paths in the small dependency-free helper.
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import lane_ledger  # noqa: E402
import measurement_paths  # noqa: E402
import test_cost  # noqa: E402
import test_selection  # noqa: E402
from cargo_output import strip_ansi  # noqa: E402
from cargo_package import package_name  # noqa: E402

def tool_python(project_dir: Path, override_env: str = "") -> str:
    """Resolve a tool's interpreter the way every other caller in the repo does.

    ⚠ ONE resolver, and it is `scripts/lib/tool_python.sh`. The order it knows —
    a tool override, this machine's venv store, an in-repo `.venv`, then bare
    `python3` — is not restated here, because a second copy drifts and this
    runner would then disagree with the regen scripts about which interpreter a
    tool has. Reconstructing the path was the bug: a hard-coded
    `<tool>/.venv/bin/python` misses the per-machine store entirely, so a fresh
    checkout silently ran the LDtk suite on an interpreter without the package.
    """
    script = REPO / "scripts" / "lib" / "tool_python.sh"
    try:
        resolved = subprocess.run(
            ["bash", "-c",
             f'source "{script}"; ambition_select_tool_python "$1" "$2" 0',
             "_", str(project_dir), override_env],
            capture_output=True, text=True, timeout=30, check=True,
        ).stdout.strip()
    except (subprocess.SubprocessError, OSError):
        return sys.executable
    return resolved or sys.executable


CARGO = os.path.expanduser("~/.cargo/bin/cargo")
if not os.path.exists(CARGO):
    CARGO = "cargo"

# ⭐⭐ RUN THE COMPILED TESTS UNDER `cargo nextest` WHEN IT IS INSTALLED, and
# what that buys is DIAGNOSIS rather than raw speed. Measured 2026-08-27 on the
# app suite: 265s under libtest and 265s under nextest, because ONE test spends
# 164 of them and both runners are bounded by it. libtest reports a total, so
# that number had never been attributed to a test; nextest names it while it
# runs.
#
# ⛔ IT DOES NOT RUN DOCTESTS. Nothing goes red when a runner silently stops
# covering a class of test, which is exactly what happened here in the other
# direction: the suite ran NO doctests at all, and
# `ambition_sim_harness`'s had been failing to compile the whole time. The
# doctest job below is not optional garnish.
#
# ⛔ OPTIONAL, NOT REQUIRED. A contributor without nextest still gets the same
# verdict from libtest; a tool the suite REFUSES to run without is a tool
# everybody has to install to read one number.
NEXTEST = os.path.exists(os.path.expanduser("~/.cargo/bin/cargo-nextest"))


# The tools package's simulating and capturing bins (`ambition_app_tools`)
# require its `game` feature, which is off by default so an offline report
# builds without the game (CB4). `required-features` SKIPS a bin, and its
# `#[test]` arms with it, rather than failing, so every workspace-wide lane
# names the feature: without it a green run would cover 25 fewer targets.
WORKSPACE_FEATURES = ["--features", "ambition_app_tools/game"]
# A package-filtered lane over the tools package needs the same feature.
PACKAGE_FEATURES = {"ambition_app_tools": ["--features", "game"]}


def cargo_test(args: list[str], libtest: list[str]) -> list[str]:
    """One `cargo test`-shaped invocation, routed through nextest when present.

    `args` is everything between the subcommand and the `--`; `libtest` is what
    would follow it. nextest takes a bare substring as a filter and spells the
    ignored lane `--run-ignored`, so the two libtest flags this suite actually
    passes are translated rather than forwarded.
    """
    if not NEXTEST:
        return [CARGO, "test", *args, *(["--"] + libtest if libtest else [])]
    translated: list[str] = []
    filters: list[str] = []
    for flag in libtest:
        if flag in ("--include-ignored",):
            translated += ["--run-ignored", "all"]
        elif flag == "--ignored":
            translated += ["--run-ignored", "only"]
        elif flag == "--nocapture":
            translated += ["--no-capture"]
        elif flag.startswith("-"):
            # An unrecognised libtest flag is a reason to use libtest, not to
            # guess: forwarding it to a runner that does not know it turns a
            # filter into a hard error somebody has to decode.
            return [CARGO, "test", *args, "--", *libtest]
        else:
            filters.append(flag)
    return [CARGO, "nextest", "run", *args, *translated, *filters]

#: The app's aggregate test binary. Its tests run under libtest even when
#: nextest is present: nextest runs each test in a new process, and an app
#: test pays then for the preparation that one process shares between its
#: tests (the content pack, the art metadata, the parsed dialogue). Measured
#: 2026-12-02 on 59 app tests: 2435 s of test time under nextest, 1867 s under
#: libtest, with six threads each.
APP_IT = "app_it"
APP_IT_BINARY = "ambition_app::app_it"
#: The demo app packages' integration binaries. Each test boots an app, and
#: nextest starts a process per test, so every test pays a cold boot: on
#: 2026-12-08 their 150 routine tests took 3235 test-seconds under nextest,
#: against about 800 for all 239 under libtest, which boots them in one
#: process that keeps its caches. The changed lane runs them under libtest.
APP_TEST_BINARIES = ("ambition_demo_mary_o_app::mary_o_it", "ambition_demo_sanic_app::sanic_it",
                     "ambition_demo_smash_app::smash_it", "ambition_demo_twintrack_app::twintrack_it")
# These packages test with generated library assets or start a game with them.
CONTENT_TEST_PACKAGES = {
    "ambition_app", "ambition_app_tools", "ambition_body_seed", "ambition_boss_encounter",
    "ambition_character_sprites", "ambition_combat", "ambition_content", "ambition_content_library",
    "ambition_demo_mary_o", "ambition_demo_mary_o_app", "ambition_demo_sanic",
    "ambition_demo_sanic_app", "ambition_demo_smash", "ambition_demo_smash_app",
    "ambition_demo_twintrack_app", "ambition_platformer2d", "ambition_platformer2d_actor",
    "ambition_platformer2d_assets", "ambition_platformer2d_publication",
    "ambition_platformer2d_runtime", "ambition_render", "ambition_sprite_sheet",
}
#: libtest prints the time of each test only with an unstable flag, and only
#: when `RUSTC_BOOTSTRAP` is set where the test binary runs. A runner sets it
#: for the binary and not for rustc, so no crate is compiled again.
LIBTEST_TIMES = (["--config", 'target.x86_64-unknown-linux-gnu.runner=["env", "RUSTC_BOOTSTRAP=1"]'],
                 ["-Z", "unstable-options", "--report-time"])


def nextest_split(args: list[str], libtest: list[str], name: str,
                  skip: list[tuple[str, str]] = (), *, app_it: bool = True,
                  lib: bool = True, reads_content: bool = False) -> list["Job"]:
    """The jobs of one `cargo test` over `args`. Under nextest: the unit-test
    binaries (`--lib`) in one libtest job, `app_it` (when `app_it`) in a second
    libtest job, and every other binary under nextest. `args` stays the same in
    each, so cargo unifies the same features and builds each crate once.

    `cargo test` stops at the first binary that fails; `--no-fail-fast` runs
    the rest, as nextest does here (`.config/nextest.toml`).

    A unit-test binary runs under libtest because nextest starts a process for
    each test, and each process loads the shared art metadata again (about 8 s,
    `ambition_sprite_sheet::test_support::shared_sprites`). Measured 2026-12-04:
    the 595 tests of `ambition_platformer2d_actor` took 2792 s of test time
    under nextest and 15 s of wall time in one libtest process with six threads.

    `skip` is (binary id, test) pairs the jobs do not run: the slow tier. Each
    pair matches one test exactly; libtest gets `--exact`, so a skip does not
    also take a test whose name contains it. A libtest skip has no binary, so a
    unit test of the same path in another crate is skipped too."""
    def is_lib(binary: str) -> bool:
        return "::" not in binary
    app_skip = [test for binary, test in skip if binary == APP_IT_BINARY]
    lib_skip = [test for binary, test in skip if is_lib(binary)]
    rest_skip = [(binary, test) for binary, test in skip
                 if binary != APP_IT_BINARY and not is_lib(binary)]
    if not NEXTEST:
        names = [test for _, test in skip]
        return [Job(name, cargo_test(args, [*libtest, *libtest_skips(names)]),
                    reads_content=reads_content)]
    config, report = LIBTEST_TIMES
    excluded = ["kind(lib)", "kind(proc-macro)"] if lib else []
    if app_it:
        excluded.append(f"binary_id({APP_IT_BINARY})")
    expression = " and ".join(f"not {term}" for term in excluded) or "all()"
    if rest_skip:
        tier = " | ".join(f"(binary_id({binary}) & test(={test}))" for binary, test in rest_skip)
        expression += f" and not ({tier})"
    # The one command the parts stand for: every test of `args` but the tier.
    tier = " | ".join(f"(binary_id({binary}) & test(={test}))" for binary, test in skip)
    whole = cargo_test([*args, *(["-E", f"not ({tier})"] if tier else [])], libtest)
    # A package whose tests are all unit tests leaves nextest nothing to run.
    jobs = [Job(name, cargo_test([*args, "--no-tests=warn", "-E", expression], libtest))]
    if lib:
        jobs.append(Job(f"{name} unit tests (libtest: one process per crate)",
                        [CARGO, "test", *args, "--no-fail-fast", "--lib", *config, "--", *report, *libtest,
                         *libtest_skips(lib_skip)]))
    if app_it:
        # The group's name is in the job's, so `--only-job` on it selects every part.
        jobs.append(Job(f"{name} {APP_IT_BINARY} (libtest: one process for its tests)",
                        [CARGO, "test", *args, "--no-fail-fast", "--test", APP_IT, *config, "--", *report, *libtest,
                         *libtest_skips(app_skip)],
                        test_binary=APP_IT_BINARY, test_package="ambition_app"))
    for job in jobs:
        job.group, job.whole, job.parts = name, whole, len(jobs)
        job.reads_content = reads_content
    return jobs


def changed_jobs(selection: "test_selection.Selection", libtest: list[str],
                 skip: list[tuple[str, str]] = (), python: bool = True) -> list["Job"]:
    """The jobs of `--changed`: the tests `selection` chose (`scripts/lib/test_selection.py`).

    Every cargo job builds what the workspace run builds (`--workspace` and its
    features) and narrows which tests run. Naming the crates to cargo instead
    changes the features it unifies, and the shared dependencies were compiled
    again for each new set of crates (`scripts/lib/unit_test_runner.py`).

    - The selected crates' unit tests: one libtest job; the runner skips the
      other crates' binaries.
    - Their other integration binaries: nextest, filtered by package, except
      the demo apps' (`APP_TEST_BINARIES`): one libtest job runs those.
    - `app_it`: the selected modules, as libtest filters (`module::`).
      Without `--exact` a filter matches by substring, and so does a skip: a
      slow-tier skip would also skip a test whose path contains that whole
      path. None did on 2026-12-04.

    Doctests, clippy and the slower Python checkers are left to the full run."""
    # The repo tooling job deselects its own routine tier (`PYTHON`): the
    # whole-tree scans of 10 s or more, which the full run keeps.
    python_skip = [name for _, name in read_tier(PYTHON)] if PYTHON.exists() else []
    jobs = ([repo_coupled_python_job(python_skip)]
            if python and (selection.tooling or selection.packages) else [])
    if python and selection.tools:
        jobs.extend(job for job in build_detached_tool_jobs() if job.name in selection.tools)
    if not selection.packages:
        return jobs
    args = ["--workspace", *WORKSPACE_FEATURES]
    config, report = LIBTEST_TIMES
    packages = sorted(selection.packages)
    reads_content = not CONTENT_TEST_PACKAGES.isdisjoint(packages)
    in_selection = [(binary, test) for binary, test in skip if binary.split("::", 1)[0] in packages]
    lib_skip = [test for binary, test in in_selection if "::" not in binary]
    apps = [binary for binary in APP_TEST_BINARIES if binary.split("::", 1)[0] in packages]
    in_process = {APP_IT_BINARY, *apps}
    rest_skip = [(binary, test) for binary, test in in_selection
                 if "::" in binary and binary not in in_process]
    chosen = " | ".join(f"package(={package})" for package in packages)
    expression = (f"({chosen}) and not kind(lib) and not kind(proc-macro) and not ("
                  + " | ".join(f"binary_id({binary})" for binary in sorted(in_process)) + ")")
    if rest_skip:
        tier = " | ".join(f"(binary_id({binary}) & test(={test}))" for binary, test in rest_skip)
        expression += f" and not ({tier})"
    jobs.append(Job("changed: integration tests of the selected crates",
                    cargo_test([*args, "--no-tests=warn", "-E", expression], []),
                    reads_content=reads_content))
    runner = ["--config", "target.x86_64-unknown-linux-gnu.runner="
              + json.dumps([sys.executable, str(REPO / "scripts/lib/unit_test_runner.py"),
                            ",".join(package.replace("-", "_") for package in packages)])]
    jobs.append(Job("changed: unit tests of the selected crates (libtest: one process per crate)",
                    [CARGO, "test", *args, "--no-fail-fast", "--lib", *runner, "--", *report, *libtest,
                     *libtest_skips(lib_skip)], reads_content=reads_content))
    if apps:
        app_skip = [test for binary, test in in_selection if binary in apps]
        jobs.append(Job(f"changed: {len(apps)} demo app integration binaries (libtest: one process each)",
                        [CARGO, "test", *args, "--no-fail-fast",
                         *[arg for binary in apps for arg in ("--test", binary.split("::", 1)[1])],
                         *config, "--", *report, *libtest, *libtest_skips(app_skip)], reads_content=True))
    modules = sorted(selection.app_modules)
    if test_selection.APP_PACKAGE in selection.packages and modules:
        app_skip = [test for binary, test in in_selection
                    if binary == APP_IT_BINARY and test.split("::", 1)[0] in modules]
        jobs.append(Job(f"changed: {APP_IT_BINARY}, {len(modules)} module(s) (libtest)",
                        [CARGO, "test", *args, "--no-fail-fast", "--test", APP_IT, *config, "--", *report, *libtest,
                         *[f"{module}::" for module in modules],
                         *[arg for test in app_skip for arg in ("--skip", test)]],
                        test_binary=APP_IT_BINARY, test_package=test_selection.APP_PACKAGE, reads_content=True))
    return jobs


def libtest_skips(names: list[str]) -> list[str]:
    """libtest arguments that skip each of `names` and no other test."""
    if not names:
        return []
    return ["--exact", *[arg for test in names for arg in ("--skip", test)]]


def slow_tier_skipped(jobs: list["Job"]) -> int:
    """How many tests the plan skips as the slow tier, counted in the jobs' own arguments."""
    count = 0
    for job in jobs:
        if "--exact" in job.argv:
            count += job.argv.count("--skip")
        count += sum(expression.count("& test(=")
                     for flag, expression in zip(job.argv, job.argv[1:]) if flag == "-E")
    return count


# Features that cannot run on a headless desktop test host: other-platform
# selectors, wasm/web, and static-asset embedding (needs generated assets).
# Everything else (visible, input, ui, audio, kira, portal*, dev_tools,
# basic_presentation, mobile_touch, ...) is headless-safe here.
#
# ⛔⛔ THE REASON THIS COMMENT USED TO GIVE WAS FALSE FOR A THIRD OF ITS OWN LIST.
# It said the suite "already exercises them via default features". Measured
# 2026-09-06 by walking `ambition_app`'s `default` closure: `kira`,
# `basic_presentation` and `falling_sand` (deleted 2026-10-11) were NOT in it.
#
# ⇒ What actually exercises them is THE UNION RUN -- they are absent from
# `DENY_EXACT`, which is this list's whole job. The "headless-safe" claim stands;
# the justification did not, and the justification is the half a reader uses.
# ⚠ IT COST A REAL HOUR: a poison added to `falling_sand.rs` produced EXIT 0 and no
# error under `cargo check -p ambition_content`, which reads exactly like a guard
# that does not work. Nothing had compiled the file. The same command reports 332
# tests without the feature and 339 with it.
# ⇒ IF YOU ARE ABOUT TO TRUST A DEFAULT-FEATURES GREEN for a file, check that the
# module is not `#[cfg(feature = ...)]` first. A count that moves is the cheap
# proof that your run compiled what you edited.
#
# ⛔ A SECOND INSTANCE, SAME DAY, DIFFERENT CRATE, AND IT COST ANOTHER READING.
# `ambition_game_shell`'s `default = []` and `mod pause_menu` is
# `#[cfg(feature = "basic_presentation")]`, so `cargo test -p ambition_game_shell
# --lib` reports "45 passed, 0 failed" WITH THE FILE UNDER TEST GUTTED -- 45 tests
# from other modules and 84 filtered. `--features basic_presentation` gives 85 and
# the poison fires at once.
# ⇒ THE TELL IS THE COUNT, NOT THE EXIT CODE: 45 vs 85, 332 vs 339. Read the
# number before the verdict, because both runs say `ok`. ⚠ And note what makes
# this one easy to miss twice -- the crate name says nothing about presentation,
# so nothing at the call site suggests a feature is involved.
DENY_EXACT = {
    "default",
    "android", "android_dev", "android_platform",
    "web", "web_platform", "web_served", "web_served_assets", "web_audio",
    "visible_web", "visible_web_base", "visible_web_served",
    "static_map",
    # Served assets require a packaged or HTTP asset root.
    "served_content",
    # Player presets select embedded assets and need a packaged asset root.
    "desktop_player",
    "dev_hot_reload",
    # `headless` swaps in a windowless render path; the default `visible` graph
    # already runs headlessly in tests, and enabling both double-registers
    # render setup. No test gates on `headless`, so denying it loses nothing.
    "headless",
    # `profile` forwards Tracy, whose initializer can abort before libtest on CPUs without an
    # invariant TSC. No test is gated on this feature, so exclude it from headless feature jobs.
    "profile",
    # Frame pacing needs a winit window backend, and a host binary selects the
    # backend (0f1748442), so the host crate alone has none and winit refuses
    # to compile. Every composition that names it also names
    # `desktop_platform` (the demo apps' `desktop`, compiled by their own
    # feature jobs), and no test is gated on it.
    "frame_pacing",
}
DENY_PREFIX = ("android", "web", "visible_web", "static_")

#: The job that runs `ambition_content_library` with the asset library embedded
#: (`static_content`), the road no other lane compiles.
SPRITE_TREE_EMBEDDED_JOB = "ambition_content_library [static_content] — the embedded asset library"

# Tests owned by self-contained maintainer tools do not belong to the
# repo-wide correctness gate: ordinary engine/game edits cannot invalidate
# them. They remain first-class tests and run explicitly through
# `./run_tests.sh --tool-tests` after the tool changes.
DETACHED_TOOL_MARKER = "detached_tool"
PYTEST_TIMING_ARGS = ["--durations=20", "--durations-min=0.05"]

# Composition crates listed here have no tests gated by their extra headless-safe features, so a
# separate feature variant adds build cost without coverage. If one gains a feature-gated test,
# remove it from this set in the same change.
SKIP_FEATURE_JOB = {
    "ambition_app",
    "ambition_menu",
}


def is_denied(feat: str) -> bool:
    return feat in DENY_EXACT or feat.startswith(DENY_PREFIX)


def workspace_members() -> list[Path]:
    text = (REPO / "Cargo.toml").read_text()
    body = re.search(r"members\s*=\s*\[(.*?)\]", text, re.S).group(1)
    out = []
    for line in body.splitlines():
        line = line.strip().strip(",").strip()
        if line and not line.startswith("#"):
            out.append(REPO / line.strip('"'))
    return out


def expand_default(features: dict[str, list[str]]) -> set[str]:
    """Feature names transitively pulled in by `default` (same-crate only)."""
    seen: set[str] = set()
    stack = list(features.get("default", []))
    while stack:
        f = stack.pop().split("/")[0]
        if f in features and f not in seen:
            seen.add(f)
            stack.extend(features[f])
    return seen


#: The demo host apps (`required_checks.DEMO_HOST_APPS` names the same four).
DEMO_HOST_APPS = (
    "ambition_demo_mary_o_app",
    "ambition_demo_sanic_app",
    "ambition_demo_smash_app",
    "ambition_demo_twintrack_app",
)

#: The name of the job that runs a package's tests behind its own opt-in features.
OWN_FEATURES_SUFFIX = " — its tests behind its own features"


def own_feature_features(crate: Path) -> list[str]:
    """The crate's opt-in features that the union job also turns on."""
    features = tomllib.loads((crate / "Cargo.toml").read_text()).get("features", {})
    default = expand_default(features)
    return sorted(f for f in features if not is_denied(f) and f not in default)


def own_feature_test_job(crate: Path, package: str, libtest: list[str]) -> "Job | None":
    extra = own_feature_features(crate)
    if not extra or not crate_has_tests(crate):
        return None
    return Job(package + OWN_FEATURES_SUFFIX,
               [CARGO, "test", "-p", package, "--features", ",".join(extra), *libtest],
               reads_content=package in CONTENT_TEST_PACKAGES)


def crate_has_tests(crate: Path) -> bool:
    if (crate / "tests").is_dir():
        return True
    src = crate / "src"
    if not src.is_dir():
        return False
    for rs in src.rglob("*.rs"):
        t = rs.read_text(errors="replace")
        if "#[test]" in t or "#[cfg(test)]" in t:
            return True
    return False


@dataclass
class Job:
    name: str
    argv: list[str]
    # Working directory for the job; None = the repo root. Cargo discovers
    # `.cargo/config.toml` from the CWD upward (NOT from --manifest-path), so a
    # job that must honor an out-of-tree crate's own config — the external
    # consumer fixture's isolated target-dir — has to run from that directory.
    cwd: str | None = None
    # ⛔⛔ DOES THIS JOB WRITE TO THE TARGET DIRECTORY? The disk guards key on
    # THIS, not on which lane asked, because the two disagree: `--maintenance`
    # is exempt from the floor on the grounds that hygiene audits are pure
    # Python, and one of its jobs — the intra-doc-link ratchet — shells out to
    # `cargo doc -p <crate> --no-deps` per crate. ⚠ Found 2026-09-03 by running
    # that lane on a volume at 12 GB: the lane the guard waves through is the
    # one that can still fill the disk. An argv check cannot see it either, the
    # argv is `python3 scripts/checks/check_doc_link_ratchet.py`.
    #
    # ⇒ Default False, so a NEW job is treated as cheap. That is the wrong
    # default for safety and the right one for honesty: anything else would
    # silently claim knowledge about jobs nobody has classified.
    builds: bool = False
    #: The test binary that this job runs, and its package, when the job runs
    #: one binary under libtest: libtest's result lines do not name their
    #: binary (`test_cost.TestTimes`).
    test_binary: str | None = None
    test_package: str | None = None
    #: The parts of one `cargo test` that `nextest_split` runs as several jobs
    #: share a `group`, and each carries `whole`: the single command they
    #: stand for. When every part of a group has run, the lane ledger gets a
    #: row for `whole`, which is what `scripts/required_checks.py` reads.
    group: str | None = None
    whole: list[str] | None = None
    parts: int = 1
    #: Set when the plan already knows this job cannot run on this machine (a
    #: missing toolchain target): the remedy. The job is not executed, and it is
    #: recorded as `unrunnable`, so the run is NOT RUN for it and not `done`.
    #: A job that is left out of the plan instead cannot show in any receipt (Q59).
    missing: str | None = None
    reads_content: bool = False


@dataclass
class JobResult:
    """One executed job and its wall-clock/test-execution timings.

    `executed_seconds` sums the runner's own reported execution time — libtest's
    per-binary `finished in`, or nextest's per-run `Summary`.
    """
    name: str
    argv: list[str]
    ok: bool
    seconds: float
    # ⛔⛔ `None` MEANS UNMEASURED AND `0.0` MEANS ZERO. A nextest job cannot
    # report its duration at all (see `timing_report`), and a zero there is a
    # MEASUREMENT — "this job spent no time running tests" — which hands its
    # whole wall clock to the derived build column. `wall_time_split` is the only
    # thing entitled to aggregate this; do not sum it with `or 0.0`.
    executed_seconds: float | None = None
    #: Set when this job could not RUN — a stale artifact, a missing toolchain —
    #: rather than having run and failed. See [`UNRUNNABLE_SIGNATURES`]: it is
    #: still not a pass, but it is not evidence about the code either.
    unrunnable: str | None = None
    #: The lines that IDENTIFY this job's failure — panic locations and their
    #: messages, assertion text, the `failures:` roster. Empty for a job that
    #: passed. See [`FailureEvidence`]: this exists so a rare failure records
    #: itself instead of depending on somebody having watched the run.
    failure_evidence: list[str] = field(default_factory=list)


def wall_time_split(results: list[JobResult]) -> dict:
    """Wall time divided into what was MEASURED and what could not be.

    ⛔⛔ THREE NUMBERS, BECAUSE TWO CANNOT SAY THIS. `seconds - executed` is only
    "the build graph" for a job whose runner REPORTED its execution time; for one
    that did not, the same subtraction hands its entire wall clock to the build
    column and states that as a measurement.

    ⇒ `unclassified_seconds` is the wall time of jobs that reported nothing, and
    `build_seconds` is derived ONLY from the jobs that did — so a reader gets the
    denominator it is entitled to (`executed + build`) and can see how much of
    the run that denominator does not cover.
    """
    measured = [r for r in results if r.executed_seconds is not None]
    unmeasured = [r for r in results if r.executed_seconds is None]
    executed = sum(r.executed_seconds or 0.0 for r in measured)
    measured_wall = sum(r.seconds for r in measured)
    return {
        "executed_seconds": round(executed, 1),
        # Never negative: a runner can report a duration slightly longer than
        # the wall clock this process measured around it.
        "build_seconds": round(max(0.0, measured_wall - executed), 1),
        "unclassified_seconds": round(sum(r.seconds for r in unmeasured), 1),
        "unclassified_jobs": len(unmeasured),
    }


def timing_report(results: list[JobResult]) -> str:
    """Per-job timings ranked slowest -> fastest.

    Success state rides along as a tag so a failed job's time is visible
    without being confused for a slow-but-green one; pass/fail accounting
    itself stays in the summary block, which lists failures separately.
    """
    total = sum(r.seconds for r in results) or 1.0
    split = wall_time_split(results)
    executed = split["executed_seconds"]
    lines = ["  job timings (slowest first, `run` = the runner's own execution time):"]
    for r in sorted(results, key=lambda r: -r.seconds):
        tag = "ok  " if r.ok else "FAIL"
        run = (
            f"{r.executed_seconds:.1f}s"
            if r.executed_seconds is not None
            else "not reported"
        )
        lines.append(f"    {r.seconds:8.1f}s  {tag}  {r.name}   (run {run})")
    # ⛔⛔ AN INSTRUMENT THAT CANNOT MEASURE SAYS SO. libtest prints
    # `finished in Xs` on STDOUT, which this runner pipes; nextest prints its
    # `Summary [ Xs ]` on STDERR, which it deliberately does NOT pipe so cargo's
    # progress bar keeps rendering. So under nextest the number is unavailable —
    # and printing "0s of 1734s executing tests (0%)" said, in the voice of a
    # measurement, that the suite spent no time running tests.
    #
    # ⛔ NOT FIXED BY MERGING STDERR INTO THE PIPE. Cargo's progress bar has no
    # newlines, so a line-buffered reader would stall on it — which is the whole
    # reason stderr stays attached.
    if executed:
        classified = executed + split["build_seconds"]
        lines.append(
            f"    ── {executed:.0f}s of {classified:.0f}s executing tests "
            f"({executed / max(classified, 1.0) * 100:.0f}%); the rest is the "
            f"build graph."
        )
        if split["unclassified_jobs"]:
            lines.append(
                f"    ── and {split['unclassified_seconds']:.0f}s across "
                f"{split['unclassified_jobs']} job(s) is NEITHER: their runner "
                "reported no execution time, so that wall clock is unsplit."
            )
    else:
        lines.append(
            f"    ── {total:.0f}s total. Test-execution time is NOT REPORTED: "
            "nextest prints it on stderr, which is left attached so cargo's "
            "progress renders. Read its own `Summary [ Xs ]` line above."
        )
    return "\n".join(lines)


def timings_payload(results: list[JobResult]) -> list[dict]:
    """Machine-readable timing rows (for --timings-json / RUN_TESTS_TIMINGS_JSON)."""
    return [
        {
            "job": r.name,
            "command": " ".join(r.argv),
            "ok": r.ok,
            "seconds": round(r.seconds, 3),
            # `null`, not `0`, for a job whose runner did not report — see
            # `JobResult.executed_seconds`.
            "executed_seconds": (
                round(r.executed_seconds, 3)
                if r.executed_seconds is not None
                else None
            ),
        }
        for r in results
    ]


def has_lib_target(crate: Path) -> bool:
    """Whether the package has a library target, so `cargo test --doc` has
    something to run: Cargo finds `src/lib.rs`, or the manifest names a `[lib]`.
    """
    if (crate / "src" / "lib.rs").exists():
        return True
    return re.search(r"^\[lib\]", (crate / "Cargo.toml").read_text(), re.M) is not None


def selected_members(only: list[str]) -> list[Path]:
    """Workspace members with a `Cargo.toml`, rejecting unknown requested packages."""
    members = [c for c in workspace_members() if (c / "Cargo.toml").exists()]
    if only:
        known = {package_name(c) for c in members}
        unknown = [p for p in only if p not in known]
        if unknown:
            raise SystemExit(
                "run_tests: unknown package(s): " + ", ".join(sorted(unknown))
                + "\n  known packages: "
                + ", ".join(sorted(package_name(c) for c in members)))
    return members


def wasm_target_installed() -> bool:
    """Whether `wasm32-unknown-unknown` is available to this toolchain."""
    rustup = os.path.expanduser("~/.cargo/bin/rustup")
    if not os.path.exists(rustup):
        rustup = "rustup"
    try:
        result = subprocess.run(
            [rustup, "target", "list", "--installed"],
            capture_output=True, text=True, check=False)
    except OSError:
        # Without rustup, this runner cannot prove the wasm target is installed.
        return False
    return result.returncode == 0 and "wasm32-unknown-unknown" in result.stdout


def repo_coupled_python_job(deselect: "collections.abc.Sequence[str]" = ()) -> Job:
    """The FIRST class of repo-coupled job, dropped only by `--rust-alone`.

    ⛔⛔ NO WALL-CLOCK FIGURE LIVES HERE ANY MORE, AND THAT IS THE FIX. This
    docstring and four other sites each carried "~44s" — one fact copied five
    times, stale in the direction that makes the job look cheap. Measured on one
    commit on 2026-09-11: 158s on one box, 346s on another whose sprite assets
    were never published. A lane's cost is per-machine and per-build-state, so
    quoting one is how a reader gets misled about which lane to run.
    ⇒ Ask the plan (`--list`) and the ledger
    (`dev/ambition_dev_measurements/run_tests_cost.jsonl`).

    ⛔⛔ A FUNCTION FOR THE SAME REASON ITS SIBLING IS ONE. `--rust-alone` is the
    lane that drops the MOST — this job AND every slow checker — and its notice
    named the FEWEST: four hand-written themes, no job name, and not one mention
    of the four checkers that `--rust`'s own notice derives and prints. The lane
    that omits the most said the least, which is the exact reading the notice
    exists to prevent. Deriving both lists from the plan is the only fix that
    cannot drift again; measured 2026-09-07, this one job carries 1038 tests.
    """
    return Job(
        "repo tooling (scripts/tests; repo-coupled)",
        [
            sys.executable, "-m", "pytest", "scripts/tests", "-q",
            "-m", f"not {DETACHED_TOOL_MARKER}", *PYTEST_TIMING_ARGS,
            *pytest_worker_args(),
            *(arg for node in deselect for arg in ("--deselect", node)),
        ],
    )


#: The cap of each consumer (cargo build jobs, test threads, pytest workers)
#: when `-j` gives none and the environment sets none. The rule of the shared
#: machine is at most 6 parallel jobs, and no pool that takes every CPU by
#: default (Jon, 2026-10-03, relayed by ToothbrushAmbition). `-j N` gives more.
DEFAULT_JOB_CAP = 6


def pytest_worker_args() -> list[str]:
    """`-n auto` when this interpreter has pytest-xdist: the repo tooling job
    runs on several cores. `auto` reads `PYTEST_XDIST_AUTO_NUM_WORKERS`, which
    the runner sets from `-j`, or to at most `DEFAULT_JOB_CAP`.
    Measured 2026-10-10 on 14 cores: 1160 s serial, 232 s and 236 s with 8
    workers, the same 1776 passed and 19 skipped.

    Without xdist the job runs serially and says so. The tests that run are the
    same: only the time differs, so this is not a check that is skipped.
    `scripts/setup/python_tools.sh` installs it.
    """
    import importlib.util

    if importlib.util.find_spec("xdist") is not None:
        return ["-n", "auto"]
    print(
        f"note: the repo tooling job runs serially: pytest-xdist is not importable "
        f"from {sys.executable} (scripts/setup/python_tools.sh installs it)",
        file=sys.stderr,
    )
    return []


def unchecked_by_maintenance() -> list[Job]:
    """What `--maintenance` does NOT run, derived from the plan it is not.

    ⛔⛤ **THIS NOTICE HAD THE EXACT DEFECT THIS FILE HAS ALREADY DIAGNOSED
    TWICE.** `--rust-only` and `--rust-alone` both restated their omissions as
    hand-written THEMES and each named fewer jobs than it dropped; both were
    fixed by deriving the list from the plan. `--maintenance`'s notice was still
    the hand-written kind — *"Repo-coupled tests, Rust/Cargo lanes, and detached
    tool tests were NOT run"* — four words for a lane that drops the pytest guard
    set carrying over a thousand tests.

    ⚠ **AND IT COST A DAY, TWICE, ON 2026-09-16.** `4b22cd736` changed
    `cited_names` to return a 2-tuple and left three of its own tests comparing
    against a bare set. The author ran `--maintenance`, saw 8/8, and shipped —
    because `--maintenance` does not run `pytest scripts/tests` and its notice
    did not say the words. A second agent independently read 20 refusals from
    that same lane gap as 20 findings the same night.

    ⇒ A LANE'S GREEN IS A CLAIM ABOUT THAT LANE, and the notice is the only place
    that claim gets its boundary. Derive the boundary; a hand-written one drifts
    the moment the plan does.
    """
    return [
        repo_coupled_python_job(),
        *slow_python_checker_jobs(),
        Job("the Rust/Cargo lanes (--rust, --rust-alone, the backbone)", []),
        Job("detached developer-tool tests (--tool-tests)", []),
    ]


def unchecked_by_rust_alone() -> list[Job]:
    """Everything `--rust-alone` drops, derived from the plan it builds.

    ⭐ THE RELATION THAT MUST HOLD: `--rust-alone` runs a strict subset of
    `--rust`, so its unchecked list must be a strict SUPERSET of `--rust`'s. A
    hand-written list cannot promise that; a derivation cannot break it.
    """
    return [repo_coupled_python_job(), portal_seam_job(), *slow_python_checker_jobs()]


def portal_seam_job() -> Job:
    """The portal seam film: a Python checker that drives its own build."""
    return Job("acceptance: portal windows are seamless",
               [sys.executable, "scripts/checks/check_portal_window_seams.py", "--build",
                "--cases", "D,gnu_floor", "--tiers", "potato,high"],
               builds=True, reads_content=True)


def slow_python_checker_jobs() -> list[Job]:
    """The second class of repo-coupled job: slower, and dropped by `--rust`.

    ⛔⛔ THIS IS A FUNCTION SO THAT THE PLAN AND THE FOOTER CANNOT DISAGREE, and
    they already had. `coverage_notice` restated this list by hand as
    *"no-warnings, doc links, planning citations"* — three of the FOUR — and the
    one it left out was the compile-cost ratchet, which reported six findings at
    HEAD while three union runs were being read as "everything passes". The
    notice exists precisely to prevent that reading, and it under-named its own
    list, so a reader who took it at its word still missed the job that was red.

    ⇒ Same rule as `web_check_planned` in `coverage_notice`, which carries its
    own version of this comment: DERIVE IT FROM THE PLAN. One list, two readers.
    """
    return [
        # ⭐ `--fresh` SINCE 2026-09-02: without it the job reads only the
        # diagnostics of crates that happened to recompile, so in a warm tree
        # it passed while real warnings existed (three unused imports and two
        # dead helpers were found the same day by a cold `cargo check`). The
        # flag touches every workspace crate root, so OUR crates re-check
        # (minutes) and the next test build re-fingerprints them — the price
        # of "no warnings" meaning the whole tree rather than the last diff.
        Job(
            "no warnings (cargo check --all-targets, fresh)",
            [sys.executable, "scripts/checks/check_no_warnings.py", "--fresh"],
        ),
        Job(
            "doc links (active KB)",
            [sys.executable, "scripts/checks/check_doc_links.py"],
        ),
        # Binary content is generated and synced, never committed; this reads
        # the superproject and every submodule at its pin.
        Job(
            "no binary files tracked by Git",
            [sys.executable, "scripts/checks/check_no_tracked_binaries.py"],
        ),
        # ⛔⛤ **IT LIVES HERE AND NOT ONLY IN `--maintenance`, AND PUTTING IT
        # THERE FIRST WAS THE MISTAKE.** I registered this in
        # `build_maintenance_jobs`, saw `--maintenance` go 8/8, and read that as
        # "it is in the gate". It was not: the bare gate is a different plan and
        # the job never ran in it. ⇒ A LANE'S GREEN IS A CLAIM ABOUT THAT LANE.
        # The churn it guards arrives in a shared tree between commits, so the
        # gate is where it has to be.
        Job(
            "LDtk worlds: no uid allocated and discarded",
            [sys.executable, "scripts/checks/check_ldtk_uid_leak.py"],
        ),
        # A gallery, a stair or a scaffold is cells (walks, and posts, beams
        # and railings on the Structure layer), not a picture over walks.
        Job(
            "LDtk worlds: no new prop paints the walks of a structure",
            [sys.executable, "scripts/checks/check_props_over_walks.py"],
        ),
        # The authoring policy (`ambition_ldtk_tools policy check`) had no gate,
        # and five CameraZones drifted onto the wrong layer. It runs under the
        # LDtk tool's interpreter, which has the package.
        Job(
            "LDtk worlds: the authoring policy holds",
            [
                tool_python(REPO / "tools" / "ambition_ldtk_tools", "AMBITION_LDTK_PYTHON"),
                "scripts/checks/check_ldtk_policy.py",
            ],
        ),
        Job(
            # ⚠ NON-STRICT ON PURPOSE: it reports, it does not fail. This is
            # a linter for PROSE, so a false positive is a matter of a name
            # it cannot know about (a macro-declared const, an upstream type)
            # rather than a defect. Failing the lane on one would train
            # everybody to pass --no-verify. `--strict` exists for a
            # deliberate sweep.
            "planning + doctrine citations (reports, does not gate)",
            [
                sys.executable,
                "scripts/checks/check_planning_citations.py",
                # ⭐ THE DEFAULT IS `docs/planning` ALONE, and the pages that
                # describe CURRENT behaviour were never scanned. Aimed here
                # 2026-09-03 it found three live-doc citations pointing at
                # code that had moved crates — `settings::apply_display_mode`
                # (left the monolith in `355874fe1`), `audio/runtime.rs` and
                # `src/vanity_card.rs`. A doctrine page whose address is
                # wrong is worse than a stale plan: it is read as current.
                # ⭐ AND IT COSTS ONE SECOND. Measured 2026-09-03: 15s for
                # `docs/planning` alone, 16s for all five. The expensive part
                # is indexing the source tree — 24,767 defined names — not
                # reading documents, so four more corpora are free. Do not
                # narrow this back for speed; the price was never in the
                # scanning.
                "docs/planning",
                "docs/concepts",
                "docs/systems",
                "docs/architecture",
                "docs/recipes",
            ],
        ),
        # ⛔⛤ **THE SAME CHECKER AGAIN, AND IT REPORTS RATHER THAN GATES.** A
        # path citation is not a linter's guess — either a file is there or it
        # is not — and the first run found seven live comments pointing at
        # nothing, two sending a reader to an `app/schedule.rs` that does not
        # exist. That is why the job is here at all.
        # ⚠ It was added `--strict` on 2026-09-17 and DEMOTED the same day.
        # `AGENTS.md` ("Avoid bullshit guardrails") rules out permanent
        # source-text and file-location machinery unless the failure is
        # materially harmful and unenforceable through types, APIs or
        # behavioural tests. A stale path misleads a reader; it breaks nothing a
        # behavioural test could hold. ⇒ The finding was worth landing, the
        # permanent gate was not, and the escape hatch it needed (`cite-ok`, for
        # a path named BECAUSE it is gone) is itself a sign of a check that has
        # to argue with honest prose.
        Job(
            "a path named in a source comment exists (reports, does not gate)",
            [
                sys.executable,
                "scripts/checks/check_planning_citations.py",
                "--comment-paths",
            ],
        ),
        Job(
            "compile-cost ratchet (frozen weights, not a stopwatch)",
            [sys.executable, "scripts/checks/compile_ratchet.py"],
        ),
    ]


def build_jobs(only: list[str], heavy: bool, libtest_args: list[str],
               everything: bool = False,
               include_python_tooling: bool = True,
               include_slow_python_checkers: bool = True,
               skip: list[tuple[str, str]] = ()) -> list[Job]:
    """Plan the run; the default is the focused backbone.

    The exhaustive plan is opt-in. See `docs/recipes/cheapest-sufficient-check.md`.
    `skip` is the slow tier the unfiltered backbone leaves out; `main` passes it.
    """
    jobs: list[Job] = []
    members = selected_members(only)
    # `--heavy` is the MORE-than-exhaustive pass; it cannot mean less.
    everything = everything or heavy

    # Run the cheap repo-coupled Python gate first, then start the Rust backbone before deferred
    # documentation/warning/compile-cost checks. Detached tools and maintenance audits are opt-in.
    post_rust_repo_jobs: list[Job] = []
    if not only and include_python_tooling:
        jobs.append(repo_coupled_python_job())
    # ⭐ TWO CLASSES, NOT ONE. The pytest guard set above is the one that
    # catches a rollback ratchet, a codec-shape baseline or a stale
    # MODULES.md drifting. The ones below are slower (no-warnings is a whole
    # `cargo check --all-targets`) or documentation-shaped. `--rust` keeps the
    # first class and drops this one; `--rust-alone` drops both.
    if not only and include_slow_python_checkers:
        post_rust_repo_jobs.extend(slow_python_checker_jobs())

    def libtest(extra: list[str] = ()) -> list[str]:
        tail = list(libtest_args) + list(extra)
        return (["--"] + tail) if tail else []

    # Package filters run that package directly; the unfiltered backbone uses one workspace graph.
    # ⛔ THE CLASS NEXTEST CANNOT SEE, and the suite could not either: it ran no
    # doctests until 2026-08-27, and one had been failing to compile for as long
    # as it had existed (`ambition_sim_harness`, `use crate::` in a block that
    # compiles as its own crate).
    #
    # ⛔⛔ IT BELONGS ON BOTH BRANCHES AND ONLY UNDER NEXTEST, which the first
    # version got wrong in both directions. `-p` had no doctest job at all, so
    # `./run_tests.sh -p ambition_sim_harness` covered LESS than the plain
    # `cargo test -p ambition_sim_harness` it replaced — on the very crate whose
    # broken doctest started this. And the workspace job ran unconditionally,
    # which under plain cargo is a second doctest pass, because `cargo test`
    # already runs them.
    if only:
        for crate in members:
            package = package_name(crate)
            if package in only:
                package_args = ["-p", package, *PACKAGE_FEATURES.get(package, [])]
                jobs.extend(nextest_split(package_args, list(libtest_args),
                                          f"{package} (default features)",
                                          app_it=package == "ambition_app",
                                          lib=has_lib_target(crate),
                                          reads_content=package in CONTENT_TEST_PACKAGES))
                # A package with no library has no doctests: `cargo test
                # --doc` exits 101 ("no library targets found"), and the job
                # failed a run whose tests all passed.
                if NEXTEST and has_lib_target(crate):
                    jobs.append(Job(f"{package} doctests",
                                    [CARGO, "test", "-p", package, "--doc"]))
                elif NEXTEST:
                    print(f"run_tests: {package} has no library target, so no doctest job",
                          file=sys.stderr)
    else:
        jobs.extend(nextest_split(["--workspace", *WORKSPACE_FEATURES], list(libtest_args),
                                  "workspace (default features)",
                                  skip=[] if everything else list(skip),
                                  reads_content=True))
        if NEXTEST:
            jobs.append(Job("workspace doctests",
                            [CARGO, "test", "--workspace", "--doc"]))
        # ⛔⛔ PLAIN CLIPPY, AND `-D warnings` IS DELIBERATELY ABSENT.
        # This gate fails on clippy's DENY-BY-DEFAULT lints only — the
        # `correctness` category, where the lint is a claim about what the code
        # DOES rather than how it reads. MEASURED 2026-09-11 over 80 members /
        # 122 targets: 9 such sites in 3 lints, all real, all fixed
        # (`never_loop` x5 discarded every problem after the first;
        # `erasing_op` x3 was a `seen & 0` "consume this value" idiom that is
        # exactly what lets the optimiser delete the read it protected;
        # `absurd_extreme_comparisons` x1 was a ratchet staleness assert that
        # had become `len() >= 0`).
        #
        # ⛔ `-D warnings` WOULD BE A DIFFERENT GATE AND IS NOT THIS ONE'S TO
        # TAKE: 1145 unique sites across 60 of 80 crates, 702 needing a human
        # decision, and 53% of the total is `type_complexity` +
        # `too_many_arguments` + `field_reassign_with_default` — architectural
        # objections a pre-release engine may rationally decline. Adding it is a
        # maintainer call, not a lane edit.
        #
        # ⚠ `--cap-lints warn` BELONGS TO A CENSUS, NOT HERE. Measuring "how red
        # is clippy" with the denying flag ABORTS at the first failing unit and
        # silently under-counts everything behind it — which is exactly how the
        # 9 sites above were first reported as 5, the other 4 sitting behind the
        # `never_loop` abort. The lane WANTS that abort; a measurement must not
        # inherit it.
        #
        # ⛔⛤ AND THIS DOES NOT COVER OPT-IN FEATURES — `--all-targets` IS NOT
        # `--all-features`, AND "clippy is green" WILL BE READ AS IF IT WERE.
        # A deny-by-default error inside a `#[cfg(feature = "...")]` block is
        # invisible to this job, and the scanner counts 472 feature-gated tests
        # across 28 crates (not all of which the backbone truly omits — see the
        # unification note in `coverage_notice`). MEASURED rather than left as a
        # worry: `--all-features` reports 1934 warning sites against this job's
        # 1886, so 48 sites do exist only behind features — and ZERO of them are
        # deny-by-default today. The gap is structural and currently unrealised;
        # do not delete this paragraph on the grounds that nothing is in it.
        #
        # ⚠ COST, STATED AS ITS EXPENSIVE CASE FIRST. Jobs run SEQUENTIALLY in
        # this runner (see the note above `build_jobs`), so clippy's duration is
        # added wall clock with no overlap to discount. Three measured points,
        # 2026-09-11:
        #
        #   173.0s  of a 2323s 8-job `--rust` on a freshly `cargo clean`ed tree
        #    44.1s  of a  596s 9-job `--rust` on a warm tree with rebuilds behind
        #           it (another host, which HAS nextest — see below)
        #   1.7-2.2s  re-run in isolation
        #
        # ⛔ THE ISOLATED NUMBER IS A TRAP AND IS RECORDED ONLY SO NOBODY QUOTES
        # IT: it holds for clippy twice with nothing in between, a configuration
        # a lane never produces. The cold figure is what CI, a fresh clone, or a
        # machine that has not built today pays, and it is the one to plan
        # against; ~7% of the lane either way. (~70s was also seen for the first
        # re-run after a full lane, and the cause is NOT `cargo test
        # --workspace` — that was interleaved deliberately and clippy after it
        # cost ~4s. Unattributed on purpose rather than guessed.)
        #
        # ⚠ THE TWO LANES ABOVE ARE DIFFERENT JOB SETS, WHICH IS WHY BOTH ARE
        # CITED. `NEXTEST` (line ~112) is derived from whether
        # `~/.cargo/bin/cargo-nextest` exists, so `workspace doctests` is in the
        # plan on some hosts and absent on others: 8 jobs where it is missing, 9
        # where it is not. A lane's NAME is not its CONTENT when the hosts
        # differ, and a `--rust` verdict quoted between machines is not
        # comparable without saying which.
        #
        # ⚠ NO `--fresh` COUNTERPART, unlike `check_no_warnings.py`, and that is
        # measured rather than assumed: cargo replays a cached unit's clippy
        # diagnostics AND its failing exit status. With a `never_loop`
        # reintroduced and nothing else changed, two consecutive runs both
        # reported the error and both exited 101 — a warm tree cannot pass where
        # a cold one fails.
        jobs.append(Job("clippy (workspace, all targets, deny-by-default lints)",
                        [CARGO, "clippy", "--workspace", "--all-targets", *WORKSPACE_FEATURES]))

    # The embedded asset library. A development build reads the tree at run
    # time, so the default lanes never compile the road a player build takes
    # (the embedded tables), and the union job denies `static_*`. This job runs
    # the library's tests with the tables embedded; `required_checks.py`
    # selects it for a change to the library or to its reader.
    if not only or "ambition_content_library" in only:
        jobs.append(Job(SPRITE_TREE_EMBEDDED_JOB,
                        [CARGO, "test", "-p", "ambition_content_library", "--lib",
                         "--features", "static_content", *libtest()], reads_content=True))

    # A demo host app's tests behind its own opt-in features (most are its
    # drawn host's, `visible`). A default run of the app compiles none of
    # them, and the union job is the exhaustive mode's. Planned when `-p`
    # names the app; `required_checks.py` selects it for a change to the
    # demo. Measured 2026-10-12: the Mary-O and Sanic HUD pins and a 1-2
    # block count were red here and in no default lane.
    if only:
        for crate in members:
            package = package_name(crate)
            if package in only and package in DEMO_HOST_APPS:
                job = own_feature_test_job(crate, package, libtest())
                if job is not None:
                    jobs.append(job)

    # The unfiltered default plan also boots visible presentation through a small `capture_scene`;
    # package-filtered runs stay scoped to the requested crate.
    if not only:
        jobs.append(Job("acceptance: the render composition draws a frame",
                        [CARGO, "run", "-p", "ambition_app_tools", "--features", "game",
                         "--bin", "capture_scene", "--",
                         "central_hub_complex", "player",
                         "target/composition_boot.png", "320x180",
                         "--warmup", "20"], reads_content=True))
    # A portal window shows its far side exactly: the same pixels as a
    # camera there, at the cheapest and the richest tier. A Python checker that
    # drives a build, so `--rust-alone` (no interpreter) leaves it out.
    if not only and include_python_tooling:
        jobs.append(portal_seam_job())

    # Exhaustive mode proves each crate's headless-safe feature combination compiles, then runs all
    # gated tests together in one union graph.
    check_jobs: list[Job] = []
    union_features: list[str] = []
    if everything:
        for crate in members:
            name = package_name(crate)
            if only and name not in only:
                continue
            if name in SKIP_FEATURE_JOB:
                continue
            data = tomllib.loads((crate / "Cargo.toml").read_text())
            features = data.get("features", {})
            default = expand_default(features)
            extra = sorted(f for f in features
                           if not is_denied(f) and f not in default)
            if not extra or not crate_has_tests(crate):
                continue
            # Prove this feature combination with `cargo check`; the union job below executes the
            # gated tests without linking a separate test graph per crate.
            check_jobs.append(Job(f"{name} [{','.join(extra)}] (compiles)",
                                  [CARGO, "check", "-p", name, "--all-targets",
                                   "--features", ",".join(extra)]))
            union_features.extend(f"{name}/{f}" for f in extra)

    # The LDtk dependency is optional only if the monolith type-checks with default features off;
    # test that boundary directly rather than scanning source text for one dependency name.
    if everything and (not only or "ambition_platformer2d_actor" in only):
        check_jobs.append(Job(
            "the monolith's LDtk feature is REALLY optional (--no-default-features)",
            [CARGO, "check", "-p", "ambition_platformer2d_actor",
             "--no-default-features"]))

    # The tools' simulation family builds without the capture family. Every
    # other lane selects `ambition_app_tools/game`, which unions both, so only
    # this run sees a `sim` bin that reaches for a capture or presentation item
    # (or the app no longer compiling at `rl_sim` alone).
    if everything and (not only or "ambition_app_tools" in only):
        check_jobs.append(Job(
            "the tools' simulation family builds alone (--features sim)",
            [CARGO, "check", "-p", "ambition_app_tools", "--no-default-features",
             "--features", "sim", "--bins"]))

    # The Ambition provider builds without its looks: `render` off, it links
    # neither `ambition_render` nor the menus. Every other lane unions the
    # app's `ambition_content/render` (and the crate's own tests select it), so
    # only this run sees a renderer name outside the gate. `--lib` alone: the
    # test targets select `render` through the self dev-dependency.
    if everything and (not only or "ambition_content" in only):
        check_jobs.append(Job(
            "the Ambition provider builds without its looks (ambition_content --lib, no render)",
            [CARGO, "check", "-p", "ambition_content", "--lib"]))

    # ⭐ THE HEADLESS PROFILES MUST HOLD WITH NO RENDERER COMPILED. The default-feature
    # run of `supported_profiles` builds the drawing host too, so it cannot show that a
    # headless profile does not depend on it; this run can. It also carries the dependency
    # closure half of the contract: no `ambition_render` in this feature set's tree
    # (`scripts/checks/check_engine_profiles.py` reads that). It keeps `dialogue`,
    # which is not presentation: the witnesses compare each profile with the full
    # engine, and a build without the dialogue plugin has no full engine to compare.
    if everything and (not only or "ambition_platformer2d_host" in only):
        check_jobs.append(Job(
            "engine profiles: headless witnesses with no renderer (--no-default-features)",
            [CARGO, "test", "-p", "ambition_platformer2d_host", "--no-default-features",
             "--features", "dialogue", "--test", "supported_profiles"]))

    # Exhaustive mode also exercises the causal feature against the real app composition rather
    # than assuming that a leaf-crate feature compile proves the assembled consumer.
    if not only and everything:
        # Fail feature-combination compile proofs before the more expensive test graph.
        jobs.extend(check_jobs)

        # Run every feature-gated test in one graph. `--no-fail-fast` preserves failures from later
        # targets; the per-crate checks above separately prove each feature combination resolves.
        if union_features:
            jobs.append(Job(
                "workspace [every headless-safe feature] — one graph, every gated test",
                [CARGO, "test", "--workspace", "--no-fail-fast",
                 "--features", ",".join(sorted(set(union_features) | {"ambition_app_tools/game"})), *libtest()],
                reads_content=True,
            ))
        else:
            # The causal instrument against the real composition, kept for the
            # filtered case where no union was accumulated.
            jobs.append(Job(
                "ambition_app [causal] — the instrument against the real composition",
                [CARGO, "test", "-p", "ambition_app", "--features", "rl_sim causal",
                 "--test", "app_it", *libtest(["causal_explains_the_real_app"])], reads_content=True,
            ))

    # The external-consumer fixture (Phase 6): its own [workspace], lockfile, and target dir,
    # driven through --manifest-path so its INDEPENDENT dependency resolution is exactly what a
    # third party gets from the `ambition_platformer2d` umbrella. TWO public-API regressions,
    # invisible.
    #
    # ⇒ `cargo check` is seconds and catches exactly that class, so it is
    # unconditional; the full suite stays whole-suite-only because its VALUE is
    # the behaviour, not the surface, and that is worth the minutes only once.
    jobs.append(Job("external consumer: outlander COMPILES against the umbrella",
                    [CARGO, "check", "--all-targets"],
                    cwd=str(REPO / "fixtures" / "external_consumer")))

    # ⭐ AND THE WINDOWED BUILD OF THE SDK GAME. The check above runs at default
    # features, and `outlander_visible` needs `visible`, so it never compiled the
    # windowed game a player runs (SDK-GAME).
    jobs.append(Job("external consumer: outlander's windowed build COMPILES",
                    [CARGO, "check", "--features", "visible", "--bins"],
                    cwd=str(REPO / "fixtures" / "external_consumer")))

    # ⛔ AND THE FEATURELESS ONE COMPILES TOO, for the same seconds-not-minutes
    # reason. A capability edge that stops being optional breaks this consumer
    # and nothing else: every other fixture asks for enough features to hide it.
    jobs.append(Job("external consumer: the A9 minimum profile COMPILES",
                    [CARGO, "check", "--all-targets"],
                    cwd=str(REPO / "fixtures" / "headless_profile")))

    # ⭐ THE OTHER DIRECTION OF THE SAME QUESTION, and it is seconds because its
    # whole closure is 12 crates. The consumers above ask "does the umbrella
    # still compile for a third party"; this one asks "can somebody AUTHOR
    # CONTENT without building the engine at all" — fast-iteration packet I1. It
    # runs its TESTS rather than a check, because the tests are what prove the
    # authoring BUILDERS ran and not a hand-written literal, and they cost
    # nothing. The closure claim itself is `scripts/tests`'
    # `test_authoring_needs_no_engine.py`.
    jobs.append(Job("external consumer: authoring without the engine",
                    [CARGO, "test"],
                    cwd=str(REPO / "fixtures" / "content_builder")))

    # CB4: a consumer of the simulation harness alone steps and observes a sim.
    # Its renderer-free closure is `scripts/tests/test_harness_alone_has_no_renderer.py`.
    jobs.append(Job("external consumer: the harness alone steps a sim",
                    [CARGO, "test"],
                    cwd=str(REPO / "fixtures" / "harness_alone")))

    # These checks are repo-coupled and remain part of the default verdict, but
    # they do not gate STARTING the Rust tests. Running them after the workspace,
    # render-composition, and external-consumer Rust jobs minimizes time to the
    # feedback that dominates ordinary engine work. The no-warnings check also
    # benefits from Cargo artifacts the Rust lane has just materialized.
    jobs.extend(post_rust_repo_jobs)

    if not only and everything:
        # `--features visible`, or its three windowed tests (`#![cfg(feature =
        # "visible")]`) are not compiled at all. Measured 2026-10-09: they were
        # red and nothing ran them (they stepped an unfinished app, SDK-GAME SG2).
        jobs.append(Job("external consumer: outlander",
                        [CARGO, "test", "--features", "visible"],
                        cwd=str(REPO / "fixtures" / "external_consumer")))

        # THE SDK GAME'S RELEASE ARTIFACT (SDK-GAME SG2): a release build, the
        # artifact directory and its tarball, and a smoke run from the artifact
        # that must read every asset from inside it. It traces the run with
        # strace; without strace it cannot prove that, so it does not run.
        jobs.append(Job("external consumer: outlander release artifact",
                        [sys.executable, "scripts/package/package_outlander.py"],
                        cwd=str(REPO), builds=True,
                        missing=None if shutil.which("strace") else
                        "install strace: the artifact check traces which asset files the game opens"))

        # `minimal_game` is its own workspace, so `cargo test --workspace` does
        # not execute it. Run it explicitly to cover the minimal consumer's boot
        # behavior in addition to its import ratchet.
        jobs.append(Job("external consumer: minimal game",
                        [CARGO, "test"],
                        cwd=str(REPO / "fixtures" / "minimal_game")))

        # ⭐ THE A9 MINIMUM PROFILE, and it is a DIFFERENT question from the one
        # above. `minimal_game` boots both faces from one module and therefore
        # asks for `ambition_render`; this one names the umbrella with
        # `default-features = false` and no feature list at all, so what it links
        # is what the engine supplies implicitly. Its tests are the third fact
        # neither the closure contract nor a compile check can state: that the
        # profile RUNS — a body falls and the room's one authored block stops it.
        jobs.append(Job("external consumer: headless profile (the A9 minimum)",
                        [CARGO, "test"],
                        cwd=str(REPO / "fixtures" / "headless_profile")))

        # Leaving the workspace drops a crate from `cargo test --workspace` silently, and its 19
        # tests are the only proof that a capability can contribute a schema, an action, rollback
        # state and causal facts without editing anything central.
        #
        # moving it also broke it, which is the argument for the job: an
        # outside workspace does not inherit the engine's `[patch.crates-io]`,
        # so the rollback backend compiled against the RELEASED `bevy_ggrs` and
        # failed on a missing `GgrsFrameTiming`. Invisible for as long as the
        # crate lived inside and inherited the patch for free.
        jobs.append(Job("external consumer: capability demo",
                        [CARGO, "test"],
                        cwd=str(REPO / "examples" / "capability_demo")))

    # The WEB build. The web target sat broken for at least four days (see
    # docs/archive/repair_wasm.md) because nothing in the suite compiled it —
    # every native job stayed green while `--features web` had four errors in it.
    #
    # **ONE PERSONA LINKS, AND THAT IS THE POINT.** This was two `cargo
    # check`s, which never invoke `rust-lld` — so a whole class of browser
    # failure was structurally invisible: a dependency whose wasm feature is
    # missing compiles perfectly and then dies at the link with `undefined
    # symbol`. `ggrs` reaches `instant`, whose `now()` on wasm32 has no body
    # unless `instant/wasm-bindgen` is on, and the `web_platform` feature chain
    # stopped one crate short of the rollback backend that owns `bevy_ggrs`.
    # A check cannot see that. A build can.
    #
    # One persona because a linked wasm artifact is expensive; the served persona differs in ASSET
    # TRANSPORT, not in its dependency graph, so it stays a check — if that ever stops being true,
    # this is the line to change.
    #
    # ⭐ THE CHECK IS IN THE DEFAULT PLAN SINCE 2026-09-02; THE LINK STAYS EXHAUSTIVE-ONLY.
    # A `#[cfg(not(wasm32))]` gate slid onto a new constant and the native image census became
    # unconditional beside its wasm stub — 16 compile errors that only this job could see, and it
    # did not run for seven hours of commits. Measured the same night: 505 s cold (the wasm
    # dependency graph, once), 26 s warm. That is the price of not finding a whole build target
    # broken by accident; the LINK's price (a release wasm artifact) is not, and its failure
    # class (a missing wasm feature dying at `rust-lld`) has not recurred.
    # ⛔ A machine without wasm32 still PLANS the web jobs, as unrunnable. When
    # they were left out of the plan, the run wrote `done` and the reader said
    # every job passed, while the web build was not checked (Q59).
    no_wasm = (None if wasm_target_installed() else
               "the wasm32-unknown-unknown target is not installed: "
               "`rustup target add wasm32-unknown-unknown`")
    if not only:
        jobs.append(Job(
            "web build check [web_served_assets]",
            [CARGO, "check", "-p", "ambition_app", "--lib",
             "--target", "wasm32-unknown-unknown",
             "--no-default-features", "--features", "web_served_assets"],
            missing=no_wasm))
    if not only and everything:
        jobs.append(Job(
            "web build LINK [web, release]",
            [CARGO, "build", "-p", "ambition_app", "--lib", "--release",
             "--target", "wasm32-unknown-unknown",
             "--no-default-features", "--features", "web"],
            missing=no_wasm))

    # Compile/link checks do not prove the web persona can boot. Step the web
    # composition natively under `visible_web_base`; `web_served_assets` also
    # enables wasm-only platform entry points that do not belong in this run.
    if not only and everything:
        jobs.append(Job(
            "web persona BOOTS [visible_web_base, native]",
            [CARGO, "run", "-p", "ambition_app", "--no-default-features",
             "--features", "visible_web_base", "--example", "web_persona_boot"]))

    # Heavy pass: rerun including #[ignore]d tests, plus the shipping-entrypoint
    # acceptance cycles (full app boot). Whole-suite, non-fast only.
    if heavy and not only:
        # ⛔⛔ `--include-ignored` ALONE MADE THIS LANE RED BY DESIGN, so its red
        # carried no information. `#[ignore]` here means three unrelated things
        # and the flag honours none of them:
        #   * PROBES that panic or only print — `d71_transaction_census`'s two
        #     ended in `panic!` to report a census, so the lane could not pass;
        #   * tests VALID ONLY ALONE — `ambition_app` has one `[[test]]` target,
        #     so every `tests/` file is a module of `app_it` sharing a process,
        #     and a sibling booting its own app satisfies their assertions. That
        #     failure is GREEN, which is worse;
        #   * ordinary slow tests, the only kind `--include-ignored` suits.
        # ⇒ Probes are named `probe_*` and skipped here; everything else runs
        # SERIALLY so the isolation-required ones mean what they say. The serial
        # cost is accepted in the plan whose whole job is to run everything.
        # `scripts/tests/test_probe_tests_are_named_probe.py` keeps the naming
        # honest, so this `--skip` cannot quietly stop matching.
        # Dev checks (`ambition_app/tests/dev_checks/`) are run by hand when
        # their subject changes, never by a suite; `app_it_sync` keeps each
        # of them ignored and under that module path.
        jobs.append(Job("workspace (+ ignored, probes and dev checks skipped, serial)",
                        cargo_test(["--workspace", *WORKSPACE_FEATURES],
                                   list(libtest_args)
                                   + ["--include-ignored", "--skip", "probe_",
                                      "--skip", "dev_checks::",
                                      "--test-threads=1"])))
        jobs.append(Job("acceptance: headless cycle",
                        ["./run_game.sh", "--", "--headless-acceptance-cycle"]))
        jobs.append(Job("acceptance: headless 120 ticks",
                        ["./run_game.sh", "--", "--headless", "--headless-ticks", "120"]))

    if not jobs:
        raise SystemExit("run_tests: empty job plan (nothing to run)")
    return jobs


def build_detached_tool_jobs(pytest_filter: str | None = None) -> list[Job]:
    """Plan tests owned by self-contained developer tools, and nothing else.

    Detached does not mean ignored: these tests run explicitly when their tool
    changes. Keeping root-tool ownership as a marker expression makes it visible
    at each test module and lets a tool migrate out of this repository without
    leaving runner-specific filename exceptions behind.

    The LDtk authoring package is already physically self-contained and owns its
    own virtualenv, so its full pytest suite belongs here too. A focused `-k`
    selects only the root detached tests; that avoids making an unrelated LDtk
    suite fail with pytest's "no tests selected" exit code when the filter names
    (for example) a goal-guard test.
    """
    argv = [
        sys.executable, "-m", "pytest", "scripts/tests", "-q",
        "-m", DETACHED_TOOL_MARKER, *PYTEST_TIMING_ARGS,
    ]
    if pytest_filter:
        argv.extend(["-k", pytest_filter])
        return [Job("detached repo developer tools", argv)]

    ldtk = REPO / "tools" / "ambition_ldtk_tools"
    inspector = REPO / "tools" / "ambition_editor"
    return [
        Job("detached repo developer tools", argv),
        Job(
            "ldtk authoring tool tests",
            [
                tool_python(ldtk, "AMBITION_LDTK_PYTHON"),
                "-m", "pytest", "tests", "-q", *PYTEST_TIMING_ARGS,
            ],
            cwd=str(ldtk),
        ),
        Job(
            "ECS architecture browser tests",
            [sys.executable, "-m", "pytest", "tools/ecs_architecture_browser/tests", "-q", *PYTEST_TIMING_ARGS],
        ),
        Job(
            "moveset inspection tool tests",
            [sys.executable, "-m", "pytest", "tools/ambition_moveset_inspector/tests", "-q", *PYTEST_TIMING_ARGS],
        ),
        Job(
            "sprite renderer tests",
            [
                tool_python(REPO / "tools" / "ambition_sprite2d_renderer", "AMBITION_SPRITE_PYTHON"),
                "-m", "pytest", "-q", *PYTEST_TIMING_ARGS,
                "tests/test_core_measure.py", "tests/test_part_hierarchy.py",
                "tests/test_packer.py", "tests/test_products.py", "tests/test_publication_store.py",
            ],
            cwd=str(REPO / "tools" / "ambition_sprite2d_renderer"),
        ),
        # The art inspector's indexer needs Pillow and PyYAML: the sprite
        # renderer's interpreter has both.
        Job(
            "Ambition Editor tests",
            [
                tool_python(REPO / "tools" / "ambition_sprite2d_renderer", "AMBITION_SPRITE_PYTHON"),
                "-m", "pytest", "tests", "-q", *PYTEST_TIMING_ARGS,
            ],
            cwd=str(inspector),
        ),
    ]


#: The baseline `check_planning_citations.py --vanished` compares HEAD against.
#:
#: ⛔ FIXED ON PURPOSE, NEVER A ROLLING WINDOW. A rolling baseline makes the
#: lane's meaning drift under it: a row that was a finding yesterday silently
#: stops being one today because the window slid past the rename, and nobody
#: decided that. A fixed ref means the question is always "what has gone stale
#: since the last time a person triaged this corpus", and the ONLY way the
#: answer changes is that someone triages and advances this line deliberately.
#:
#: ⇒ SO ADVANCING IT IS THE ACT OF ACCEPTING A TRIAGE, and it belongs in the
#: same commit that fixes or marks the rows it stops reporting. Bumping it to
#: silence a red lane is the one thing this constant exists to prevent.
#:
#: 2026-09-03: the 45 findings at this ref were triaged down to 13 — 25 rows
#: recording a deleted name on purpose (now marked `cite-ok`), 2 real renames,
#: 4 false positives fixed in the checker itself. The 13 that remain are real.
#:
#: ⛔⛤ **AND ON 2026-09-19 THAT REF TURNED OUT TO BE READABLE FROM NOTHING.**
#: `98b0bd8079fa5cc84112ea302e1d28826a54bbc3` is PRE-EPOCH (2026-08-13; the
#: epoch root is 2026-09-06) and is an ancestor of no ref in this repository —
#: it survived here only as a dangling object in the checkout that wrote it. A
#: fresh clone cannot resolve it, and the checker exits 1 when it cannot, so
#: this job was red for everybody but one machine. ⇒ The guard below asserted
#: the ref was a full pinned SHA and never that git could reach it, which is the
#: same hazard `test_no_unresolvable_citation_that_the_epoch_did_not_grandfather`
#: documents at length for planning prose — reaching the lane's own
#: configuration, where no guard was looking.
#:
#: ⚠ AND IT WAS REPORTING NOTHING. Measured the same day over the five doc trees
#: this job actually passes: **0 findings at the old ref, 2 at the epoch root**.
#: A baseline can only see a name that was defined AT it, so one that predates a
#: deletion is blind to it — the 19 comment sites still describing a
#: `PlayableKitSource::HostCode` deleted before 2026-08-13 were invisible to the
#: only pass that judges a bare name. Moving FORWARD widens what this can see,
#: which is the opposite of the intuition the paragraph above is built on.
#:
#: ⇒ Advanced to the epoch root, which is the oldest commit a clone can read.
#: That is forced rather than chosen: there is no older readable ref, so the
#: "deliberate triage" rule above still governs every FUTURE bump.
PLANNING_VANISHED_BASELINE = "b924f419cc73845e84fd6216fe3b5d894ca34fb6"


def build_maintenance_jobs() -> list[Job]:
    """Plan periodic repository-hygiene audits, and nothing else.

    `check_agent_kb.py` describes itself as periodic maintainer hygiene rather
    than routine code validation. Keeping that ownership explicit prevents an
    ungenerated local `.agent/index` or planning-corpus housekeeping issue from
    delaying every Rust edit while retaining a one-command audit lane.

    ⛔ AND THE TWO CI-ONLY RATCHETS LIVE HERE NOW. Until 2026-09-03
    `check_doc_link_ratchet.py` and `check_zone_name_ratchet.py` were invoked by
    `.github/workflows/test.yml` and by NOTHING ELSE — not this runner, not the
    pytest lane — so no local command reached them, and the doc-link one had
    quietly accumulated two regressions. They are periodic hygiene by nature,
    and the doc-link ratchet is a cold `cargo doc` over nine crates: exactly why
    it does not belong in the default plan and does belong here.
    """
    return [
        # ⛔ THE GENERATOR RUNS FIRST, AND THE CHECK CANNOT PASS WITHOUT IT.
        # `.agent/index/` and `.agent/README.md` are generated and git-ignored
        # (`.gitignore:115-116`), so a clean checkout does not have them and
        # `check_agent_kb.py` reports *".agent/index/ is generated, ignored by
        # Git, and currently missing or incomplete"* before it checks anything.
        # ⚠ CI LEARNED THIS FIRST and says so at `.github/workflows/test.yml:122`
        # — *"the job could never pass as written"* — and added the same step
        # there. This lane was missing it until 2026-09-03, so `--maintenance`
        # passed only on a machine that had already generated the index by hand.
        Job(
            "agent index (generated; the KB check reads it)",
            [sys.executable, "scripts/generate_agent_index.py"],
        ),
        Job(
            "agent KB (periodic doc/index hygiene)",
            [sys.executable, "scripts/checks/check_agent_kb.py"],
        ),
        Job(
            "broken intra-doc links (ratchet; cold cargo doc, minutes)",
            [sys.executable, "scripts/checks/check_doc_link_ratchet.py", "--check"],
            # The one maintenance job that is not pure Python: it runs
            # `cargo doc -p <crate> --no-deps` for every crate.
            builds=True,
        ),
        Job(
            "zone names (ratchet)",
            [sys.executable, "scripts/checks/check_zone_name_ratchet.py", "--check"],
        ),
        # ⛔⛤ **AND THIS ONE WAS DOCUMENTED AS A GATE AND RUN BY NO LANE.**
        # `AGENTS.md` lists it under "enforce with `--check`" and nothing did:
        # two REDs sat in it on 2026-09-11 — a rollback wire-format entry that a
        # module move had renamed, and the `minimal_game` sentinel lockfile that
        # a new workspace dependency had staled — found by a PEER running it by
        # hand, not by any suite. A gate nobody runs is a guard that does not
        # exist, whatever a doc says about it.
        #
        # ⚠ IT SHELLS OUT TO CARGO (`cargo tree` in two fixture workspaces), so
        # it belongs here rather than in the default plan, and `builds=True`
        # says so. ⛔ AND A CRASH IS NOT A FAILURE: it died on a
        # `CalledProcessError` before most contracts ran once already. Read the
        # trailing `N of N absence contracts hold` line, not the exit code alone.
        # ⛔⛤ **AND THIS ONE WAS CALLED BY NOTHING AT ALL — no lane, no
        # workflow, no test module.** Measured 2026-09-17 over all 36
        # `scripts/check_*.py`: seventeen are reached only by a pytest arm, and
        # `check_declared_system_packages.py` was reached by NOTHING.
        # ⛤ RE-COUNTED 2026-09-18, now 48 scripts: no check is reached by
        # nothing any more, but "reached by a pytest arm" turned out to be the
        # wrong question — an arm can import a check to use it as a LIBRARY and
        # never call its `main()`, which is the state two ratchets were in (see
        # the two jobs added at the end of this list). The useful question is
        # whether anything runs the VERDICT, and that one cannot be answered by
        # grep because some arms load a check through `importlib`. Its one
        # mention in the tree is a planning table row recording that its
        # nonstrict exit status *"did not establish a provisioned environment"* —
        # which is what an unrun guard always looks like. First run from a lane,
        # on this box: one missing package (`unar`) outside the headless
        # exemption.
        #
        # ⚠ REPORT-ONLY, and `--strict` is deliberately absent. A headless box
        # legitimately lacks the windowing libraries, so making this a failure is
        # a decision about a HOST rather than about the tree — the script says so
        # itself and prints the non-windowing findings either way.
        Job(
            "declared system packages present on this host (report-only)",
            [sys.executable, "scripts/checks/check_declared_system_packages.py"],
        ),
        Job(
            "architecture absence contracts (dependency edges that must stay absent)",
            [sys.executable, "scripts/checks/check_absence_contracts.py", "--check"],
            builds=True,
        ),
        # ⛔ AND THIS ONE HAD NEVER BEEN AIMED AT ALL. `--vanished` reports
        # planning rows citing a name that WAS a definition at the baseline and
        # is not one now. Its unit tests exercised `vanished_report` six ways and
        # passed; nothing pointed it at `docs/planning` with a real ref, so a
        # green suite covered the FUNCTION and not the corpus. First real run
        # (2026-09-03) returned 45 findings. Periodic by nature — it answers
        # "what did the last three weeks of carving leave stale", not "is this
        # edit ok" — which is why it belongs here and not in the default plan.
        Job(
            "planning + doctrine rows citing a vanished name (periodic)",
            [
                sys.executable,
                "scripts/checks/check_planning_citations.py",
                "--vanished",
                PLANNING_VANISHED_BASELINE,
                # ⭐ DOCTRINE ROTS THE SAME WAY, and the checker already took
                # paths — its default is just `docs/planning`, so nothing had
                # ever aimed it at the pages that describe CURRENT behaviour.
                # Pointing it here on 2026-09-03 found `HitSource` documented
                # with seven role-shaped variants (`PlayerSlash`,
                # `EnemyProjectile`, …) that do not exist, on the page whose
                # subject is the unification that replaced them with six
                # cause-shaped ones — plus a deleted message still listed among
                # current ones in that file's opening sentence, which a hand
                # sweep of the same file had missed twice.
                "docs/planning",
                "docs/concepts",
                "docs/systems",
                "docs/architecture",
                "docs/recipes",
                # ⛔ WITHOUT `--strict` THIS EXITS 0 WITH FINDINGS ON SCREEN, and
                # a job that cannot fail is the very shape this lane was added to
                # stop being. Verified 2026-09-03: 13 findings, exit 0 without
                # it, exit 1 with it.
                "--strict",
                # ⭐ THE ROLE OF A CITATION, WHICH RESOLUTION CANNOT ASK. A
                # `file.rs:NN` inside a `#[cfg(test)]` region resolves perfectly
                # and may still be counted as a production writer, reader or
                # type definition. MEASURED 2026-09-10: A4's writer map named
                # four production readers, the count was still four 156 commits
                # later, and one member was a test line — invisible to every
                # check that asks only whether a citation resolves.
                #
                # ⚠ IT REPORTS AND DOES NOT GATE, deliberately, and `--strict`
                # above does not change that. 18 of 336 live line citations land
                # in a test region and about half are deliberate, so failing
                # here would redden the planning corpus on rows that are
                # correct. Triage them and mark the deliberate ones `cite-test`.
                "--roles",
            ],
        ),
        # ⛔⛤ AND THE ONE CITATION FORM NO GATE COULD CHECK AT ALL: `path:NN`.
        # `check_planning_citations.py` verifies the path resolves and the line
        # is not past the end of the file, never that line NN still holds what
        # the sentence says, and
        # `scripts/measure/citation_line_content_feasibility.py` records why the obvious
        # repair fails (prose proximity recovers 23% at +/-30 lines).
        # `check_planning_line_citations.py` reads `git blame` for the commit
        # that wrote the DOC line and `git show <sha>:<path>` for the file the
        # author saw — text against text, no inference. First run, 2026-09-17:
        # 295 citations, 103 no longer addressing their line, 72 repaired by
        # `--fix` and the rest triaged by hand to zero `gone`.
        #
        # ⚠ IT REPORTS AND DOES NOT GATE, for the same reason `--roles` above
        # does not: `moved` fires whenever ordinary code work inserts a line
        # ABOVE a cited one, which is a correct observation and the wrong thing
        # to redden a planning lane with. The remedy is
        # `--fix` (it repoints only the unambiguous ones); `gone` and
        # `ambiguous` want a reader, and a `cite-ok` marker retires a
        # deliberately historical coordinate.
        Job(
            "planning rows whose `path:NN` no longer addresses its line (periodic)",
            [
                sys.executable,
                "scripts/checks/check_planning_line_citations.py",
            ],
        ),
        # ⛔⛤ A ROW THAT ANNOUNCES ITS HOLD IS DISCHARGED AND STILL STATES IT.
        # Three instances on 2026-09-11 by two agents, and one cost a whole
        # packet brief: A7 carried `**HOLD:** after A1, enumerate …` twenty-two
        # lines BELOW its own `THE ENUMERATION THIS HOLD ASKS FOR IS DELIVERED`
        # banner, and an agent briefed from that row redid work landed the day
        # before. A4 was in the same state, and a third banner was then added
        # above A4's still-live hold by the agent who had just been told about
        # A7. ⭐ Periodic for the same reason as the vanished sweep above: it
        # answers "which rows stopped being true while nobody re-read them",
        # not "is this edit ok".
        # ⚠ IT GATES BY DEFAULT (`--report-only` to soften) because the corpus
        # is clean today and the row-level escape is `hold-ok` for the one
        # legitimate shape — half of a two-part hold delivered, the other half
        # still live.
        Job(
            "doc rows stating a gate or an imperative a closed campaign discharged (periodic)",
            [
                sys.executable,
                "scripts/checks/check_discharged_holds_are_rewritten.py",
                # ⭐ WIDER THAN `docs/planning`, AND THE WIDENING WAS MEASURED
                # BEFORE IT WAS INSTALLED: 1,084 rows -> 1,552, zero new
                # findings. A gate sentence or a stale imperative about a closed
                # campaign is not a planning-only shape -- `docs/architecture`
                # and `docs/systems` describe current state to the same readers.
                "docs/planning",
                "docs/architecture",
                "docs/concepts",
                "docs/systems",
                "docs/recipes",
            ],
        ),
        # ⛔⛤ **THE SUBJECT, NOT A PROPERTY OF IT.** Every other job in this lane
        # reports findings ABOUT the planning documents, and each of them passes
        # cleanly over a document that is no longer there: a citation checker
        # over a file with no citations has nothing to report. MEASURED
        # 2026-09-16 -- this lane said 7/7 while `status.md` was ZERO BYTES,
        # committed and pushed. The absence of findings and the absence of a
        # subject look identical.
        # Document identity and required sections are the guard. Completed work
        # may reduce these pages to short summaries without violating a floor.
        # ⚠ **RUN THIS LANE ON A STAGED TREE.** Two of its jobs read the git
        # INDEX -- `check_planning_citations.py` resolves a cited path or symbol
        # through `git ls-files`/`git grep`, so a NEW file that exists on disk
        # but has not been `git add`ed is invisible to them. MEASURED twice on
        # 2026-09-16: a README citing a script by a path git did not yet track,
        # and five `RollbackEntryKind` variants reported as VANISHED while their
        # relocated module sat untracked. Both resolved on `git add` with no
        # other change. ⇒ A red here on a file you have just created is this,
        # not a defect; stage and re-run before triaging it.
        Job(
            "live control-plane documents still have their content",
            [
                sys.executable,
                "scripts/checks/check_planning_docs_survive.py",
            ],
        ),
        # ⛔⛤ THE ONE THING IN THIS LANE THAT READS RUST. It is here rather than
        # in a cargo lane because it is a SOURCE-TEXT check: it asks whether a
        # (kind, sentence) pair is written beside a road instead of referenced
        # from its one declaration, and no compiler can see that. The defect it
        # guards changed one road and not the other, and what caught it was a
        # runtime conflict check that only covers names BOTH roads reach.
        Job(
            "a rollback registration's kind is spelled once, not per road",
            [
                sys.executable,
                "scripts/checks/check_rollback_kind_spelled_once.py",
            ],
        ),
        # ⭐ A PROFILE IS A PROMISE ABOUT WHAT IS ABSENT. The Rust witnesses step a
        # real body per named profile; this holds the half a test cannot: the
        # registry/marker agreement and what each profile's dependency closure
        # contains (headless: no renderer; the crates behind removable
        # capabilities stay linked, so the contract claims "not installed").
        Job(
            "A9's engine profiles: registry, markers and dependency closure",
            [
                sys.executable,
                "scripts/checks/check_engine_profiles.py",
            ],
        ),
        # ⛔ AN OPTIONAL READ OF A SESSION AUTHORITY IS A CLAIM ABOUT WHICH
        # COMPOSITIONS EXIST. C07's table says, per function, what the `None`
        # arm means (reduced composition, lifecycle remainder, presentation,
        # refusal); a new `Option<Res<_>>` of a canonical authority with no row
        # is a `None` arm nobody has justified, and a row whose function no
        # longer reads one is a claim about code that is gone.
        Job(
            "C07's optional reads of session authorities each say what None means",
            [
                sys.executable,
                "scripts/checks/check_session_authority_none_arms.py",
            ],
        ),
        # ⛔⛤ A HEADING RENAME BREAKS EVERY POINTER TO IT AND NOTHING ELSE
        # HERE SEES IT. Marking the A10 row done broke `status.md`'s only link
        # to it, and this lane stayed 10/10 across four runs either side of that
        # edit: the doc-link job checks the agent KB, and the citation checkers
        # resolve PATHS and SYMBOLS, not anchors.
        Job(
            "planning pointers land on a heading that exists",
            [
                sys.executable,
                "scripts/checks/check_planning_anchors_resolve.py",
            ],
        ),
        # ⛔⛤ THE PATH CHECKERS ABOVE RESOLVE PATHS, SYMBOLS AND ANCHORS; A
        # BACKTICKED TEST NAME IN PROSE IS NONE OF THOSE. Five planning
        # citations named arms that had been INVERTED when their defect was
        # repaired -- the rename reversed the polarity of the name and the docs
        # kept the old name AND the old claim, so a reader met a live defect
        # report standing over a landed fix. This is the only check that sees
        # that class.
        Job(
            "planning docs cite test names that exist",
            [
                sys.executable,
                "scripts/checks/check_planning_test_citations.py",
            ],
        ),
        # ⛔⛤ THIS CHECKER EXISTED, HAD ITS OWN PYTEST AND ITS OWN SECTION IN
        # `consolidation/README.md`, AND NO LANE RAN IT — so a collapse that
        # DELETED a type left the ledger citing it and nothing said so for a
        # day. Found 2026-09-16 by running it by hand while closing the row that
        # broke it. A guard reachable only by someone who already suspects the
        # answer is documentation, not a gate.
        Job(
            "the consolidation ledger's paths and names still resolve",
            [
                sys.executable,
                "scripts/checks/check_consolidation_ledger_still_resolves.py",
            ],
        ),
        # ⛔⛤ AND THE JOB ABOVE CHECKS THAT THE LEDGER'S CITATIONS RESOLVE, NOT
        # THAT ITS OWN STATUS FIELDS AGREE. `architecture_census.py` printed
        # `suspect_duplicate_authority: 4` — the campaign's headline count — for
        # a day in which the census PAGE declared three of those four families
        # closed. The machine-readable copy was the stale one, which is the copy
        # a reader gets from the instrument the README tells them to run. Same
        # rule one field over: 15 of 19 `blocked_by` entries named A10, which
        # `queue.md` had marked done.
        Job(
            "the consolidation ledger's status fields agree with each other",
            [
                sys.executable,
                "scripts/checks/check_consolidation_ledger_states_are_live.py",
            ],
        ),
        # ⛔⛤ A REVIEW FOUND A NARRATIVE WRITER WITH NO LEDGER, AND THE HALF
        # THAT WAS SATISFIED IS THE HALF ANYONE CHECKS. `SetFlagRequested`'s
        # message channel is registered by the engine, so every "is this
        # message registered?" reading said yes, while the LEDGER resource its
        # `ResMut` needs was created nowhere and the authored Yarn command
        # recorded nothing.
        Job(
            "every narrative writer has an installed ledger plugin",
            [
                sys.executable,
                "scripts/checks/check_narrative_writers_have_a_ledger.py",
            ],
        ),
        # ⛔ THE CENSUS'S `LEGITIMATE_SEPARATION` ROWS DEFEND THEMSELVES WORST
        # OF THE THREE STATES: they are standing claims about the tree that one
        # convenience edit falsifies, and both documents keep printing the label
        # afterwards. Two of the four reduce to a mechanical fact.
        Job(
            "the census's legitimate separations still hold in source",
            [
                sys.executable,
                "scripts/checks/check_separated_authorities_stay_separated.py",
            ],
        ),
        # ⭐ `Q132` (decided 2026-09-19) rules that exactly one canonical live
        # `SessionRoot` may exist. Two runtime arms hold that in the shipped
        # composition; neither can see a composition that does not exist yet,
        # which is how the invariant will actually break. This pins who may
        # CONSTRUCT a root at all.
        Job(
            "every production `SessionRoot` constructor is declared",
            [
                sys.executable,
                "scripts/checks/check_session_root_construction_is_declared.py",
            ],
        ),
        # ⛔⛤ THE BLOCKING SET A MAINTAINER READS WAS WRONG TWICE IN ONE DAY,
        # and the second time because both derivations scanned row PROSE while
        # `queue.md` states the answer in a `**Blocked by:**` field. Five open
        # P0/P1 rows named eight questions the published table did not mention.
        # ⚠ One-directional: the section may name more, because four live gates
        # are stated in prose and in no field at all.
        Job(
            "the blocking set names every gate the queue states",
            [
                sys.executable,
                "scripts/checks/check_blocking_set_names_every_gate.py",
            ],
        ),
        # A rollback-registered resource that is host configuration is not in
        # the session reset, so a value written inside a session stays for the
        # next one. This fails when the first such writer arrives.
        Job(
            "no production code writes a host-configuration resource",
            [
                sys.executable,
                "scripts/checks/check_host_configuration_has_no_session_writer.py",
            ],
        ),
        # A request drained inside the rewinding schedule and written from
        # outside it is lost on every rewind. `CutsceneTriggerQueue` is safe by
        # COINCIDENCE — every producer happens to be in the sim schedule — and
        # that invariant was written nowhere until 2026-09-17. This is the
        # ratchet on the writer set, not an attribution of schedules; the script
        # says which it is and why the other is unavailable here.
        Job(
            "a request the simulation drains has no writer nobody adjudicated",
            [
                sys.executable,
                "scripts/checks/check_sim_consumed_request_writers.py",
            ],
        ),
        # ⛔⛤ A `Local` IS HOST STORAGE NOTHING SNAPSHOTS. A system registered
        # into `app.sim_schedule()` is resimulated after every rollback, so a
        # value it carries between runs in a `Local` is read by the replay as the
        # SPECULATIVE run left it, not as the restored frame held it.
        # ⚠ WHY IT IS A SEPARATE JOB rather than a case of the mutator guard:
        # that guard asks whether ROLLBACK STATE is written from a host schedule,
        # the exact opposite direction. A system that remembers privately is not a
        # multi-writer, crosses no schedule boundary and mutates nothing
        # registered — so it was invisible to every census here, three times in
        # one week. The third cost a measured `GGRS sync-test checksum mismatch`.
        Job(
            "every value remembered inside the rewinding schedule has been read",
            [
                sys.executable,
                "scripts/checks/check_sim_schedule_memory_is_adjudicated.py",
            ],
        ),
        # ⛔ AND THE RESOURCE HALF, which the guard above named as its own
        # residue: the third instance of that defect was a `Resource`, not a
        # `Local`. A green above is a statement about `Local` only.
        Job(
            "every resource accumulated inside the rewinding schedule has been read",
            [
                sys.executable,
                "scripts/checks/check_sim_schedule_resource_memory_is_adjudicated.py",
            ],
        ),
        # A global `Resource` written in the rewinding schedule is room-gated,
        # room-stamped, or ruled derived or an instrument; the rest is a
        # ratchet that may only fall (the island-rollback room-owner rule).
        Job(
            "every global resource writer in the rewinding schedule names its room rule",
            [
                sys.executable,
                "scripts/checks/check_sim_schedule_resource_writers_are_room_classified.py",
            ],
        ),
        # ⛔⛤ Q136's POPULATION, WHICH HAD NEVER BEEN ENUMERATED. An intent
        # raised outside the rewinding schedule and SPENT inside it is lost, and
        # the player's press does nothing. Two witnesses existed for two
        # resources; nobody could say whether those were the population or the
        # two somebody happened to look at.
        # ⚠ THE LOSS HAPPENS BY TWO OPPOSITE MECHANISMS, so the table records
        # which applies to each crossing: unregistered means the sim's
        # consumption stands through the rewind, registered means the rewind
        # erases the host's write. Registering an unregistered request moves it
        # from the first row to the second and fixes nothing — which is why this
        # is a population instrument and not a lint with an autofix.
        Job(
            "every host-raised, sim-spent intent has been read",
            [
                sys.executable,
                "scripts/checks/check_host_produced_sim_consumed_requests.py",
            ],
        ),
        # A body that is not square has one box, turned to its DOWN. A reader
        # outside the kernel that asks `BodyKinematics::aabb()` gets the LEVEL
        # box: right in normal gravity, wrong in a room whose gravity is turned
        # (LEVEL-BOX-READERS). Each read the search finds is classified in the
        # baseline with its reason, so a new read must be converted or
        # classified. This finds the spellings of its search and no other: it
        # stops the obvious regrowth, and it does not show there is none.
        Job(
            "each level-box read of a body is classified",
            [sys.executable, "scripts/checks/check_level_box_readers.py"],
        ),
        # A drawing placed against a camera reads the sight of its own view
        # and follows each view (`rendering::per_view`). A drawing system
        # that asks for "the" main camera draws a split around the first
        # player only. A new reader of a main camera must be classified.
        Job(
            "each reader of a main camera is classified",
            [sys.executable, "scripts/checks/check_main_camera_readers.py"],
        ),
        # `CheckpointDomainApply`'s authorization is made out of WHEN its
        # reducers run: the commit executor runs that schedule and nothing else
        # does, so a reducer living in it cannot act on an unadmitted request.
        # That replaced a one-frame `AdmittedCheckpointRestore` token every
        # reducer had to remember to read — so a second runner reintroduces the
        # token's PROBLEM with none of its visibility, because no reducer has a
        # value left to consult. The existing arm holds the schedule's
        # MEMBERSHIP and stays green through exactly that change.
        Job(
            "a commit-only schedule has exactly one production runner",
            [
                sys.executable,
                "scripts/checks/check_commit_only_schedules_have_one_runner.py",
            ],
        ),
        # ⛔ `const ALL` is a hand-written copy of an enum's variant list and
        # nothing in Rust holds the two together: adding a variant compiles, and
        # the array keeps its old length. Every consumer that ITERATES `ALL`
        # then cannot see the new variant, and the symptom is an ABSENCE — a
        # settings row that never renders, a developer toggle nothing reaches.
        # ⚠ 41 of 41 agreed when this was written, which is the argument FOR the
        # ratchet: there is nothing to repair, so the whole value is that the
        # next divergence cannot land quietly.
        Job(
            "every `const ALL` lists every variant its enum declares",
            [
                sys.executable,
                "scripts/checks/check_enum_all_constants_are_complete.py",
            ],
        ),
        # ⛔⛤ THE UNUSED-DEPENDENCY CENSUS CANNOT SEE THIS HALF. Its detector is
        # a `--lib` run and a dev-dependency never enters one -- the census page
        # says so and closed anyway, and asking properly found seven stranded
        # entries across four crates. This is the half that had no instrument.
        Job(
            "every declared dev-dependency is named by its own crate",
            [
                sys.executable,
                "scripts/checks/check_dev_dependencies_are_used.py",
            ],
        ),
        # ⛔ Q144 IS THE LAST OPEN DUPLICATE-AUTHORITY FAMILY, AND ITS OPTION 1
        # NAMES ITS OWN WEAKNESS: "nothing but review enforces that choice at a
        # new call site". Five live sites pick between a generation's frozen
        # mechanics and the App registries by choosing a CONSTRUCTOR, and the
        # choice is invisible in the type. ⚠ The floor is 1, not 5: a falling
        # count is what option 2 succeeding looks like, so a real removal must
        # reach the branch that names the row rather than the one that accuses
        # the instrument.
        Job(
            "every live `GenerationMechanics` construction declares its road",
            [
                sys.executable,
                "scripts/checks/check_generation_mechanics_construction_is_declared.py",
            ],
        ),
        # ⛔⛤ SIX PLANNING PAGES STATED THE FACADE'S DEPENDENCY CLOSURE AND GAVE
        # TWO ANSWERS. The 2026-09-10 re-measurement reached one of them, and
        # that page kept its own stale number in the sentence above its own
        # correction. Three pages also still described `facade -> host -> render`
        # as mandatory after the edge had been cut -- the dangerous half, because
        # it describes an architectural property backwards. This owns the number
        # and ratchets the absence.
        Job(
            "the facade's dependency closure has one owner and every page agrees",
            [
                sys.executable,
                "scripts/checks/check_facade_dependency_closure.py",
            ],
        ),
        # ⛔⛤ A WAIVER WHOSE SUBJECT IS GONE PRE-APPROVES WHATEVER TAKES ITS
        # NAME. `rollback_coverage.rs` asks whether each swept resource matches
        # a waiver row; nothing asked whether a row still matches anything. The
        # player-clone deletion turned `"::app::player_clone::"` into a waiver
        # for a module that does not exist and every arm in that file stayed
        # green. ⚠ This asks the SOURCE, not a live world: a resource absent
        # one frame after boot is usually lazily inserted, which is why the
        # first version of this check named fifteen live rows as dead.
        Job(
            "every rollback-coverage waiver still names a subject",
            [
                sys.executable,
                "scripts/checks/check_rollback_waivers_have_subjects.py",
            ],
        ),
        # ⛔⛤ THE PLAYER-CLONE HOTKEY SHIPPED ON A KEY TWO PRESETS BOUND, and no
        # instrument in this tree could have found it — a 2026-09-18 review read
        # `presets.rs` by hand. This is that reading, made repeatable.
        Job(
            "no raw `KeyCode` read steals a key a shipped preset binds",
            [
                sys.executable,
                "scripts/checks/check_raw_key_reads_do_not_collide_with_presets.py",
            ],
        ),
        # ⛔⛤ **A RATCHET THAT ONLY THE SLOW SUITE RAN.** This script's `main()`
        # carries "no NEW unregistered filter subject", and until 2026-09-18 the
        # only thing that invoked it was `assert guard.main() == 0` inside
        # `scripts/tests/` — which this lane does not run and which takes twelve
        # minutes. That is exactly how the day's other two defects hid: an arm
        # sat red in a suite nobody ran between a deletion and a branch. A
        # ratchet is worth what it costs to run, and this one is 3 seconds.
        Job(
            "presence-filtered state is rollback registered",
            [
                sys.executable,
                "scripts/checks/check_presence_filtered_state_is_rollback_registered.py",
            ],
        ),
        # ⛔⛤ **AND ITS SIBLING WAS IN THE SAME STATE, holding more.**
        # `check_rollback_mutators_run_in_sim.py` carries the 521-system
        # population, its `POPULATION_FLOOR`s, the `ACKNOWLEDGED` bank and the
        # `WAIVERS` table — and no lane named it and no arm called its `main()`.
        # Its unit module tests the PARTS (13 of them) and never the verdict, so
        # the shortfall check that exists precisely to catch a scan losing reach
        # ran only when somebody typed the command. 10 seconds.
        #
        # ⚠ MEASURED 2026-09-18 and the honest answer took three tries, which is
        # why this comment names a method: a static census of "which guards
        # nothing runs" gave 8, 16 and 11 depending on how an import was
        # recognised, because `scripts/tests/` loads some checks through
        # `importlib.util.spec_from_file_location` and no regex sees that. These
        # two were confirmed by hand instead.
        Job(
            "rollback state is not mutated outside the rewinding schedule",
            [sys.executable, "scripts/checks/check_rollback_mutators_run_in_sim.py"],
        ),
        # ⛔⛤ **AND THE CENSUS THAT FOUND THOSE TWO USED `check_*.py` AS ITS
        # POPULATION, SO IT COULD NOT SEE THE NEXT TWO.** One is named for the
        # sentence it asserts rather than for the verb `check`, and the other is
        # a `check_` that simply was not listed. A scan root is a citation: a
        # member outside it reads as absent rather than as unlooked-at.
        # Re-derived 2026-09-18 over every `scripts/*.py` ending in
        # `raise SystemExit(main())`, not over a name prefix. (A third, the
        # sync-test frozen-world census, was deleted on 2026-10-02: the harness
        # refuses to step an unhealthy session, so no arm can read a frozen
        # world.)
        #
        # The 10 interior-mutable test statics and their adjudications. 3 seconds.
        Job(
            "a test static is a channel between arms",
            [sys.executable, "scripts/checks/a_test_static_is_a_channel_between_arms.py"],
        ),
        # ⭐ The consolidation census calls three duplicate-authority families
        # RESOLVED, and until 2026-09-18 the only thing holding that was
        # `check_consolidation_ledger_states_are_live.py`, which checks the
        # LEDGER against the PAGE — two documents agreeing. What each row claims
        # is about the tree. This asks the tree. 1 second.
        Job(
            "a collapsed authority stays collapsed",
            [sys.executable, "scripts/checks/check_collapsed_authorities_stay_collapsed.py"],
        ),
        # ⛔⛤ **EIGHT MORE, FOUND BY ASKING `Q59` FOR A NUMBER — 2026-09-18.**
        # That row asked *"two validation ledgers can be red when no lane ran:
        # hook the lane or accept the state?"* and carried no measurement. The
        # census it needed: of 142 `scripts/*.py` whose `main()` returns a
        # verdict, 41 were named here, 24 were reached only by a pytest arm
        # calling `main()`, and 77 by nothing. Most of that 77 is `measure_*`
        # and `render_*` — REPORTS, which always exit 0 and are held by nobody
        # on purpose. The eight below are not: each carries a budget, a waiver
        # table or an absence contract, and each was green where nothing would
        # have noticed it going red.
        #
        # ⚠ The earlier sweeps this session missed them for two different
        # reasons, and both are the same mistake: the first used `check_*.py`
        # as its population (so it could not see `a_*.py`), and the second used
        # the `a_*`/`*_must_*`/`*_is_*` spellings (so it could not see these).
        # A scan root is a citation. This census is over every `scripts/*.py`
        # ending in a `main()` verdict, which is the population, not a naming
        # convention over it.
        #
        # 11 seconds for the eight.
        Job(
            "the pinned music renderer refuses the GM fallback",
            [sys.executable, "scripts/checks/check_pinned_music_renderer_refuses_gm.py"],
        ),
        Job(
            "every Option-read capability has a shipping writer",
            [sys.executable, "scripts/checks/check_capability_ships.py"],
        ),
        Job(
            "engine presentation systems are engine-installed",
            [sys.executable, "scripts/checks/check_engine_systems_are_engine_installed.py"],
        ),
        Job(
            "headless stepping arms can fail",
            [sys.executable, "scripts/checks/check_headless_arms_can_fail.py"],
        ),
        Job(
            "no retired crate name is live",
            [sys.executable, "scripts/checks/check_retired_crate_names.py"],
        ),
        Job(
            "set pins have engine members",
            [sys.executable, "scripts/checks/check_set_pins_have_engine_members.py"],
        ),
        Job(
            "quality variants are fresh",
            [sys.executable, "scripts/checks/check_quality_variants_are_fresh.py"],
        ),
        # Every authored door lands in a real area with a real arrival zone, and
        # no area is a trap. Content, not architecture — and at 0.15 s the
        # cheapest verdict in the lane. 0.2 seconds.
        Job(
            "the world graph is navigable",
            [sys.executable, "scripts/checks/check_world_graph_is_navigable.py"],
        ),
    ]


# libtest ends every binary with a line naming how long IT ran, and that number
# is the only part of a job's wall clock that is not the build graph.
LIBTEST_DURATION = re.compile(r"finished in ([0-9]+\.[0-9]+)s")
# ⛔⛔ AND NEXTEST DOES NOT SAY THAT SENTENCE, NOR ON THIS STREAM. It ends a run
# with one `Summary [ 265.439s] …` line, and it writes it to STDERR — which this
# runner deliberately leaves attached so cargo's progress bar keeps rendering. So
# the pattern is here and matches nothing today; what stops the metric LYING is
# the "not reported" arm in `format_timings`, not this regex.
NEXTEST_DURATION = re.compile(r"Summary \[\s*([0-9]+\.[0-9]+)s\]")


#: Output signatures of a job that COULD NOT RUN, paired with the remedy.
#:
#: ⛔⛔ **AN UNRUNNABLE LANE IS NOT A FAILING LANE, AND REPORTING IT AS ONE IS
#: D-LANE-UNRUNNABLE'S WHOLE SENTENCE.** Measured 2026-09-09: a `--rust` run
#: reported `5/6 jobs passed` with `workspace doctests` FAILED, and the whole
#: content of that failure was
#:
#:     error: extern location for bevy does not exist:
#:            target/debug/deps/libbevy-f87968c7af3ad766.rlib
#:
#: — a stale build artifact left by the same commit's own manifest feature
#: changes. `cargo test --workspace --doc` immediately afterwards was clean. The
#: job never executed a single doctest, so "FAILED" is a claim about the
#: repository that nothing measured, and a reader deciding whether to trust the
#: run cannot tell it from a real red.
#:
#: ⚠ INCOMPLETE IS NOT PASS. These still make the run exit non-zero and still
#: appear in the status file; what changes is that they are named as a
#: PRECONDITION rather than counted as evidence about the code.
#:
#: ⭐ NARROW ON PURPOSE. Each entry is a signature that has actually been
#: observed, with the command that clears it. A pattern broad enough to swallow a
#: genuine compile error would convert real reds into shrugs, which is the
#: failure this row is the opposite half of.
UNRUNNABLE_SIGNATURES: tuple[tuple[re.Pattern, str], ...] = (
    (
        re.compile(r"^error: extern location for \S+ does not exist:", re.M),
        "a stale build artifact: the rlib this job was linked against was "
        "rebuilt under a different hash (a manifest feature change does this). "
        "Re-run the job; cargo rebuilds it.",
    ),
)


def content_preconditions(repo: Path) -> tuple[list[str], str | None]:
    """What `scripts/content_status.py` says about the generated content.

    The first part is why a job would not measure the commit (a content
    submodule without its pinned commit, a declared source never generated):
    those jobs are recorded NOT RUN with the remedy. Measured twice
    (2026-11-19, 2026-11-28): a renderer checkout behind its pin failed tests
    for art the pin had and the checkout did not, and read as code failures.

    The second is a note of input staleness. It is not a precondition: its
    inputs include the generators' own scripts, so on a checkout where every
    family read stale the full `app_it` passed (2026-12-07). It replaces a
    `sprites.sh --check` note that cost 40 s a lane and called 2323 of the
    targets stale for shared code.
    """
    script = repo / "scripts" / "content_status.py"
    if not script.exists():
        return [], None
    try:
        check = subprocess.run([sys.executable, str(script), "--json"], cwd=repo,
                               capture_output=True, text=True, timeout=120)
        report = json.loads(check.stdout)
    except (OSError, subprocess.TimeoutExpired, ValueError) as error:
        return [], f"the content status did not run ({error})"
    stale = report.get("stale") or []
    note = (f"generated content reads stale by its recorded inputs ({', '.join(stale)}); "
            f"if a failure names a sheet row, a clip or a cue, regenerate: {report.get('make')}"
            if stale else None)
    return list(report.get("lane_blockers") or []), note


def unrunnable_reason(output: str) -> str | None:
    """The remedy for a PRECONDITION failure in this output, if it is one."""
    plain = strip_ansi(output)
    for pattern, remedy in UNRUNNABLE_SIGNATURES:
        if pattern.search(plain):
            return remedy
    return None


class FailureEvidence:
    """The lines that IDENTIFY a failure, collected as a job streams.

    ⛔⛤ **THIS EXISTS BECAUSE THE P0 FLAKY-`workspace` ROW KEPT LOSING THE ONE
    LINE THAT WOULD HAVE DIAGNOSED ITS FAILURES.** That row records three test
    NAMES and, for one of them, no message at all — and that victim
    (`composes_through_the_sdk::a_host_that_omits_boss_encounters_still_builds_and_steps`)
    contains no assertion, so it can only fail by PANICKING and **the panic text
    is the entire diagnosis.** The row's standing instruction was *"read every
    future gate failure and record its message"*, which is a human remembering
    to do something once in N runs.

    ⇒ **MADE STRUCTURAL INSTEAD OF INSTRUCTED.** The runner already held the last
    200 lines of every job to classify *unrunnable* and then threw them away;
    this keeps the evidence and puts it in the status file, so a failure records
    itself whether or not anybody was watching.

    ⚠ **IT COLLECTS AS THE JOB STREAMS, NOT FROM THE TAIL.** A panic is printed
    where it happens, which for a long suite is thousands of lines before the
    end — a tail-only scan sees the summary and misses the cause. Bounded, so a
    job that fails ten thousand times still costs a fixed amount.
    """

    #: A panic's message is on the line AFTER its location, so the location line
    #: arms a one-line carry rather than being reported alone.
    PANIC = re.compile(r"panicked at ")
    #: ⛔⛤ **BOTH RUNNERS, AND THE FIRST VERSION OF THIS ONLY KNEW ONE.** The
    #: patterns were written from libtest output and the collector recorded
    #: NOTHING for a failing pytest job — caught by running the runner against a
    #: deliberately failing test and reading the status file, not by the unit
    #: tests, which passed throughout. Roughly half this gate's jobs are Python.
    #: ⇒ `E   AssertionError: ...` and `FAILED path::test - ...` are pytest's
    #: equivalents of libtest's assertion line and `failures:` roster.
    OTHER = re.compile(
        r"^\s*(?:assertion|Error:|error\[|error:)"
        r"|^failures:"
        r"|^test result: FAILED"
        r"|^E\s{2,}\S"
        r"|^(?:FAILED|ERROR)\s+\S"
        # ⛔ THE REPO'S OWN CHECKERS ARE A THIRD PRODUCER, and the compile-cost
        # ratchet proved it: its gate failure recorded NOTHING here until this
        # line, because its verdicts are neither libtest's nor pytest's — they
        # are `REGRESSED  <metric> (<crate>): a -> b`. ⚠ THIS LIST IS A CENSUS
        # OF PRODUCERS, NOT A RULE: a checker that invents a new verdict word is
        # invisible until its word is added, and the way that surfaces is a
        # failed job whose `failure_evidence` is empty. **An empty evidence list
        # on a FAILED job is itself a finding — about this regex, not the job.**
        r"|^\s*REGRESSED\b"
    )

    def __init__(self, limit: int = 60) -> None:
        self._lines: collections.deque[str] = collections.deque(maxlen=limit)
        self._carry = 0

    def feed(self, line: str) -> None:
        # ⛔⛤ **STRIPPED BEFORE MATCHING, AND THIS RUNNER IS WHY.** Every pattern
        # below is line-anchored, and `run()` exports `CARGO_TERM_COLOR=always`
        # to the very children this reads — so `error[E0432]`, `failures:` and
        # `FAILED` all arrive behind an SGR escape and none of them match. The
        # sibling this was found in is `check_doc_link_ratchet.py`, which scored
        # 0 of 13 crates against a baseline of 141 for exactly this reason
        # (`scripts/lib/cargo_output.py`). Stored stripped as well: the evidence
        # ends up in a JSON status file that a human greps.
        text = strip_ansi(line).rstrip("\n")
        if not text.strip():
            self._carry = 0
            return
        if self.PANIC.search(text):
            self._lines.append(text)
            # The message follows the location; take it too.
            self._carry = 1
            return
        if self._carry:
            self._lines.append(text)
            self._carry -= 1
            return
        if self.OTHER.search(text):
            self._lines.append(text)

    def lines(self) -> list[str]:
        return list(self._lines)


def run_job_streaming(job: "Job", env: dict, times: "test_cost.TestTimes | None" = None) -> tuple[int, float | None, str | None, list[str]]:
    """Run one job, echoing its output live, and total libtest's own runtime.

    The third element is a PRECONDITION remedy when the job could not run at all
    — see [`UNRUNNABLE_SIGNATURES`]. Only the tail is scanned: these signatures
    are cargo/rustc diagnostics and a whole suite's output is large.

    ⚠ **live output is not negotiable**, which is why this streams rather than
    capturing: somebody watching a suite needs to see the failure as it happens.
    Both streams are piped and written straight back out, line by line, so the
    run still narrates itself while the bytes are also read.

    ⛔⛤ **STDERR IS PIPED NOW, AND IT USED NOT TO BE — WHICH MADE TWO SEPARATE
    MECHANISMS BLIND TO EVERY RUST DIAGNOSTIC.** This said *"stderr (where cargo
    writes progress) stays attached to the terminal"*, and that was true of
    progress and also true of **every error cargo and rustc emit, because they
    write diagnostics to stderr as well.** Reproduced 2026-09-12 against a job
    whose only output was `error: COMPILE FAILURE ON STDERR`: the runner returned
    `(1, None, None, [])` — a failed job with NO recorded evidence at all.

    ⚠ **AND THE SAME BLIND SPOT SAT UNDER [`UNRUNNABLE_SIGNATURES`], WHERE IT IS
    WORSE.** Its first signature is `^error: extern location for … does not
    exist:` — a RUSTC message. Scanning only stdout, that pattern could never
    match, so the `incomplete` state this runner reports for a job that could not
    RUN has been unreachable by its own main signature. Both now read the tee.

    ⚠ **THE COST, STATED RATHER THAN DISCOVERED:** cargo checks whether stderr is
    a tty, so piping it means the ANIMATED progress bar becomes plain progress
    LINES. Output stays live and complete; it just stops redrawing in place. A
    diagnostic that reaches the status file is worth more than a bar that redraws.

    ⛔ BOTH RUNNERS ARE READ, and a job never mixes them: libtest prints one
    `finished in Xs` per binary and nextest prints one `Summary [ Xs ]` per run.
    Summing whichever appears keeps the number meaning "time spent running
    tests" under either.
    """
    executed: float | None = None
    # A bounded ring of the most recent lines, so the signature scan costs a
    # fixed amount however long the job talks for.
    tail: collections.deque[str] = collections.deque(maxlen=200)
    # ⭐ SEPARATE FROM `tail`, and see `FailureEvidence` for why: the tail answers
    # "could this job run at all", which is a question about the END of the
    # output; the evidence answers "what failed", which is printed where it
    # happened.
    evidence = FailureEvidence()
    # ⭐ A SECOND COLLECTOR RATHER THAN ONE SHARED ONE, so a noisy stderr cannot
    # crowd a panic off the bounded stdout ring, and vice versa.
    stderr_evidence = FailureEvidence()
    stderr_tail: collections.deque[str] = collections.deque(maxlen=200)
    # ⭐ EVERY CHILD LEARNS IT IS INSIDE A RUN. A `run_tests.py` started by a job
    # reads this and writes its status somewhere private instead of over ours.
    env = {**env, NESTED_ENV: str(os.getpid())}
    proc = subprocess.Popen(
        job.argv,
        cwd=job.cwd or REPO,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    assert proc.stdout is not None
    assert proc.stderr is not None

    # ⛔ A THREAD, NOT AN INTERLEAVED READ. Reading the two pipes in one loop
    # means blocking on whichever is quiet while the other fills its 64K buffer
    # and the child stops — a deadlock that only appears when a job is noisy on
    # one stream, which is exactly what a failing build is.
    def pump_stderr() -> None:
        for line in proc.stderr:  # type: ignore[union-attr]
            sys.stderr.write(line)
            stderr_tail.append(line)
            stderr_evidence.feed(line)
            if times is not None:
                times.feed(line)
        sys.stderr.flush()

    stderr_pump = threading.Thread(target=pump_stderr, daemon=True)
    stderr_pump.start()
    for line in proc.stdout:
        sys.stdout.write(line)
        tail.append(line)
        evidence.feed(line)
        if times is not None:
            times.feed(line)
        match = LIBTEST_DURATION.search(line) or NEXTEST_DURATION.search(line)
        if match:
            executed = (executed or 0.0) + float(match.group(1))
    sys.stdout.flush()
    code = proc.wait()
    # The child has exited, so its stderr is at EOF and this returns promptly;
    # the timeout is a belt against a grandchild holding the pipe open.
    stderr_pump.join(timeout=30)
    return (
        code,
        executed,
        # BOTH streams: the rustc/cargo diagnostics these signatures describe are
        # written to stderr, so scanning stdout alone matched none of them.
        (
            unrunnable_reason("".join(tail) + "".join(stderr_tail))
            if code != 0
            else None
        ),
        (evidence.lines() + stderr_evidence.lines()) if code != 0 else [],
    )


def completed_rows(results: list[JobResult]) -> list[dict]:
    """The finished jobs, for a reader of the status file."""
    return [
        {"job": r.name, "ok": r.ok, "seconds": round(r.seconds, 1),
         "executed_seconds": (
             round(r.executed_seconds, 1) if r.executed_seconds is not None else None
         ),
         # Present only when the job could not run; absent is the ordinary case
         # and keeps the row the same shape every reader already parses.
         **({"unrunnable": r.unrunnable} if r.unrunnable else {}),
         # ⭐ Present only on a FAILED job, for the same reason: the row keeps
         # the shape every existing reader parses, and gains the one thing the
         # P0 flaky-`workspace` row has spent weeks not having — see
         # `FailureEvidence`.
         **({"failure_evidence": r.failure_evidence} if r.failure_evidence else {}),
         # ⛔⛤ SAY SO WHEN THERE IS NOTHING, rather than letting a reader infer
         # from an absent key that the job failed quietly. A FAILED job with no
         # captured evidence is a finding ABOUT THIS RUNNER — a producer whose
         # verdict wording `FailureEvidence` does not know yet — and it is the
         # only way that gap ever surfaces. It is how the stderr blind spot was
         # found: a failed job recorded `[]` while its whole diagnostic sat on a
         # stream nothing was reading.
         **({"failure_evidence_missing": True}
            if not r.ok and not r.unrunnable and not r.failure_evidence
            else {})}
        for r in results
    ]


def telemetry_envelope() -> dict:
    """Return best-effort metadata shared by compile-telemetry rows.

    Missing metadata yields `None`; telemetry collection must not fail the suite.
    """
    def git(*args: str) -> str | None:
        try:
            out = subprocess.run(["git", *args], cwd=REPO, capture_output=True,
                                 text=True, check=False)
            return out.stdout.strip() or None
        except OSError:
            return None

    opt_level = None
    try:
        manifest = tomllib.loads((REPO / "Cargo.toml").read_text(encoding="utf-8"))
        opt_level = str(manifest["profile"]["dev"].get("opt-level", 0))
    except (OSError, KeyError, tomllib.TOMLDecodeError):
        pass

    return {
        "schema": 1,
        "kind": "job",
        "recorded_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "commit": git("rev-parse", "--short=12", "HEAD") or "unknown",
        "dirty": bool(git("status", "--porcelain")),
        "run_id": os.urandom(6).hex(),
        "label": os.environ.get("RUN_TESTS_LABEL", ""),
        "profile": "test",
        "opt_level": opt_level,
        # `run()` defaults child Cargo jobs to `CARGO_INCREMENTAL=0` without
        # mutating the parent environment, so mirror that default here.
        # own default, and if that `setdefault` ever changes, change this with it.
        "incremental": os.environ.get("CARGO_INCREMENTAL", "0") not in ("0", ""),
    }


#: Escape hatch for a test that means to exercise the ledger writer itself.
#: Deliberately NOT the ledger-path override: redirecting the path is what a
#: test does to write somewhere safe, and that must not also re-enable writing
#: from every other test that happens to set it.
COST_LEDGER_TEST_WRITES_ENV = "RUN_TESTS_COST_LEDGER_ALLOW_TEST_WRITES"


@dataclass(frozen=True)
class RunScope:
    """WHAT THIS RUN CERTIFIES — the single authority every reporter reads.

    ⛔⛔ **IT WAS FOUR ANSWERS.** The lane string was derived from the lane
    booleans at summary time; the coverage footer was derived from them again;
    the cost ledger recorded them a third time; the status JSON a fourth. When
    `--only-job` arrived it narrowed the PLAN and none of the four, so a run of
    one selected job printed `1/1 jobs passed  [lane: --rust]`, appended a
    one-job row to a ledger of whole-lane costs, and closed with a footer
    explaining what `--rust` omits — a sentence about a lane that had not run.

    ⇒ The scope is computed ONCE, beside the filter that narrows it, and the
    reporters read it. A new reporter cannot get a different answer, because
    there is no longer a second place to derive one from.
    """

    lane: str
    planned: int
    selected: int
    only_job: str | None = None

    @property
    def narrowed(self) -> bool:
        return self.only_job is not None

    def label(self) -> str:
        """The lane string a summary line carries — narrowing included."""
        if not self.narrowed:
            return self.lane
        return (f"{self.lane} --only-job {self.only_job!r} "
                f"({self.selected} of {self.planned} jobs)")

    def narrowing_notice(self) -> str:
        """The footer a narrowed run owes its reader, or `""`."""
        if not self.narrowed:
            return ""
        return (
            f"\n  ⛔⛔ THIS RUN WAS {self.selected} SELECTED JOB(S), NOT THE "
            f"`{self.lane}` LANE.\n"
            f"      `--only-job {self.only_job!r}` dropped "
            f"{self.planned - self.selected} of the lane's {self.planned} "
            f"job(s), so the pass\n"
            f"      count below certifies the selection and says nothing about "
            f"the rest of\n"
            f"      the lane — let alone the repository. Re-run without "
            f"`--only-job` before\n"
            f"      quoting this run as a lane result."
        )


def lane_name(exhaustive: bool, filtered: bool, rust_only: bool,
              tool_tests_only: bool, maintenance_only: bool,
              rust_alone: bool) -> str:
    """The lane's own name. One derivation, read by [`RunScope`]."""
    return (
        "--rust-alone" if rust_alone
        else "--rust" if rust_only
        else "--tool-tests" if tool_tests_only
        else "--maintenance" if maintenance_only
        else "-k/-p filtered" if filtered
        else "exhaustive" if exhaustive
        else "full gate"
    )


def append_test_cost_ledger(test_times: list[tuple[str, dict]], filtered: bool, *,
                            job_limit: int | None = None,
                            scope: "RunScope | None" = None) -> Path | None:
    """Append the time of each test of this run (`scripts/lib/test_cost.py`).

    The same refusals as [`append_cost_ledger`]: no row for a narrowed run, an
    absent submodule, or a run under pytest. A run whose jobs recorded no
    test (libtest prints no time for each test) writes no row.
    """
    if scope is not None and scope.narrowed:
        return None
    ledger = Path(os.environ.get("RUN_TESTS_TEST_LEDGER", measurement_paths.TEST_LEDGER))
    if measurement_paths.unavailable_reason(ledger):
        return None
    if os.environ.get("PYTEST_CURRENT_TEST") and not os.environ.get(COST_LEDGER_TEST_WRITES_ENV):
        return None
    entry = test_cost.row(telemetry_envelope(), scope.label() if scope else "", filtered,
                          job_limit, test_times)
    if entry is None:
        return None
    try:
        test_cost.append(ledger, entry)
    except OSError as error:
        print(f"  (test times NOT recorded: {error})")
        return None
    return ledger


def append_cost_ledger(results: list[JobResult], exhaustive: bool,
                       filtered: bool, rust_only: bool = False,
                       tool_tests_only: bool = False,
                       maintenance_only: bool = False,
                       *, rust_alone: bool = False,
                       job_limit: int | None = None,
                       scope: "RunScope | None" = None) -> Path | None:
    """Append this run's cost so test-iteration trends can be compared.

    The ledger is append-only; individual runs remain available for comparison.

    ⛔⛔ **A NARROWED RUN IS NOT A LANE COST SAMPLE.** Every row here is read as
    "what this lane costs on this machine", and a `--only-job` run carries the
    lane's own flags while having run one job of it. A reader averaging
    `rust_only` rows would take a 150-second selection as evidence that the
    lane got cheaper. Refused and said out loud, on the same rule as the two
    refusals below: never fail a suite over a cost record.
    """
    if scope is not None and scope.narrowed:
        print(f"  (cost NOT recorded: --only-job {scope.only_job!r} ran "
              f"{scope.selected} of the lane's {scope.planned} job(s), and a "
              f"partial run is not a sample of `{scope.lane}`'s cost)")
        return None
    ledger = Path(os.environ.get("RUN_TESTS_COST_LEDGER",
                                 measurement_paths.JOBS_LEDGER))

    # the ledger lives in a submodule, and on a clone without `--recursive`
    # its directory exists and is EMPTY — so `open("a")` would succeed, write a
    # real row into a file inside an uninitialised submodule mount, and lose it
    # to the next `git submodule update` without ever appearing in `git status`.
    # this is the one writer that must NOT hard-fail: a cost record is worth
    # having and never worth failing a suite over (same rule as the `OSError`
    # below). It refuses to write and says why; it does not raise.
    unavailable = measurement_paths.unavailable_reason(ledger)
    if unavailable:
        print(f"  (cost NOT recorded: {unavailable}"
              f" — fix with `{measurement_paths.INIT_COMMAND}`)")
        return None

    # ⛔⛔ A TEST THAT CALLS `run()` IS A WRITER. Four fixture rows were found in
    # the ledger on 2026-09-03 — 0 and 2 jobs at 0.1 s — and had to be pruned by
    # hand before the real rows could be committed. A corpus that planning pages
    # cite for suite cost is not a place to discover fabricated points.
    #
    # ⚠ The defence used to live in the three tests that remember
    # `monkeypatch.setattr(run_tests, "append_cost_ledger", ...)`. That is a
    # hand-kept list: a NEW test calling `run()` is silently a writer, and it
    # writes into the developer's real submodule, where the row survives long
    # enough to be committed by someone reading `git status` months later.
    # Same rule as the two refusals around it — say why, never fail the suite.
    under_pytest = os.environ.get("PYTEST_CURRENT_TEST")
    if under_pytest and not os.environ.get(COST_LEDGER_TEST_WRITES_ENV):
        print(f"  (cost NOT recorded: running under pytest — {under_pytest};"
              f" set {COST_LEDGER_TEST_WRITES_ENV}=1 to record anyway)")
        return None

    row = {
        # The shared compile-telemetry envelope — `dev/compile_telemetry_schema.md` §1.
        #
        # copied by hand rather than imported from `compile_ratchet.py`: this
        # is the suite's own entry point and must not gain an import of a module
        # that itself imports a 1,500-line checker.
        **telemetry_envelope(),
        "finished": time.time(),
        "jobs": len(results),
        "seconds": round(sum(r.seconds for r in results), 1),
        **wall_time_split(results),
        "passed": sum(1 for r in results if r.ok),
        "exhaustive": exhaustive,
        "filtered": filtered,
        "rust_only": rust_only,
        "rust_alone": rust_alone,
        "tool_tests_only": tool_tests_only,
        "maintenance_only": maintenance_only,
        # ⛔⛔ A CAPPED RUN'S WALL CLOCK IS NOT THE MACHINE'S COST. `-j5` on a
        # 16-core box inflates every duration, and a reader comparing this row
        # against an uncapped baseline would read a deliberate courtesy to a
        # shared machine as a compile-time REGRESSION.
        #
        # ⭐ Passed in, never re-read from `os.environ`: `run()` sets
        # `CARGO_BUILD_JOBS` in the CHILD environment without touching the
        # parent, so an env read here answers about the wrong process -- the
        # exact trap the `incremental` field above documents. `None` means
        # no `-j`: uncapped before 2026-10-10, `DEFAULT_JOB_CAP` or the
        # exported value since.
        "job_limit": job_limit,
        "per_job": timings_payload(results),
    }
    try:
        ledger.parent.mkdir(parents=True, exist_ok=True)
        with ledger.open("a") as handle:
            handle.write(json.dumps(row) + "\n")
    except OSError as exc:
        # A cost record is worth having and never worth failing a suite over.
        print(f"  (could not append the cost ledger: {exc})")
        return None
    return ledger


def write_status(path: Path, payload: dict) -> None:
    """Rewrite the run-state file atomically.

    Atomically because this file exists to be read by another process while
    this one is running: a reader that catches a half-written file gets a
    JSON error, and the natural way to "handle" that is to retry forever.
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, indent=2) + "\n")
    tmp.replace(path)


def gated_test_count() -> tuple[int, int]:
    """`(tests, crates)` behind an opt-in `#[cfg(feature)]`, from the scanner the
    footer names. Asked at each run, so the footer cannot disagree with it."""
    from scripts.measure import feature_gated_tests as scanner
    tests = crates = 0
    for crate in scanner.crate_dirs():
        _, gated, _ = scanner.scan_crate(crate)
        if gated:
            tests, crates = tests + gated, crates + 1
    return tests, crates


def coverage_notice(
    exhaustive: bool,
    filtered: bool,
    rust_only: bool = False,
    tool_tests_only: bool = False,
    maintenance_only: bool = False,
    *,
    rust_alone: bool = False,
    web_check_planned: bool = True,
    # ⛔ `run_scope`, not `scope`: this function already binds a LOCAL named
    # `scope` for the plan-description string partway down, which silently
    # shadows a parameter of that name — the failure surfaces as an
    # AttributeError on a str, nowhere near the definition.
    run_scope: "RunScope | None" = None,
    slow_skipped: int = 0,
) -> str:
    """State the intentionally omitted validation lanes out loud.

    ⛔ `web_check_planned` is DERIVED FROM THE PLAN, not assumed. This footer
    said "(the wasm CHECK ran)" unconditionally while the CHECK job is only
    appended when `wasm_target_installed()`. On a machine without the target the
    plan silently contains no web job, every job passes, and the run reports
    that the wasm check ran. The LINK branch below has always warned; the CHECK
    branch did not.
    """
    if tool_tests_only:
        return (
            "\n  ⚠ --tool-tests ran detached developer-tool tests only. "
            "Repo-coupled validation, Rust/Cargo lanes, and periodic maintenance "
            "audits were NOT run."
        )
    if maintenance_only:
        dropped = "".join(
            f"\n      · {job.name}" for job in unchecked_by_maintenance()
        )
        return (
            "\n  ⛔⛔ --maintenance ran periodic repository-hygiene audits ONLY. "
            f"Unchecked this run:{dropped}"
            "\n      ⇒ The first of those is `pytest scripts/tests`, and it is where"
            "\n      the tests of the SCRIPTS THIS LANE RUNS live. MEASURED"
            "\n      2026-09-16: a commit changed a checker's return type and left"
            "\n      three of its own tests red for a day behind a green"
            "\n      `--maintenance`. If you edited anything under `scripts/`, this"
            "\n      lane has not tested it:\n"
            "      ./run_tests.sh --tool-tests   # detached tools\n"
            f"      {sys.executable} -m pytest scripts/tests -q   # the checkers' own tests"
            "\n      ⚠ THE INTERPRETER IS PART OF THE COMMAND. This line printed a"
            "\n      bare `python3` until 2026-09-18, and on a host where that"
            "\n      resolves outside the tool venv it fails with `No module named"
            "\n      pytest` — or, worse, runs an interpreter missing"
            "\n      `tree_sitter_rust` and degrades (see"
            "\n      docs/recipes/checks-that-did-not-run.md, member 11). It now"
            "\n      prints the interpreter running THIS lane, which by"
            "\n      construction is one that can."
        )

    notices: list[str] = [
        "\n  · detached developer-tool tests were omitted from repo-wide "
        "validation; run `./run_tests.sh --tool-tests` after editing those tools.",
        "\n  · periodic repository-hygiene audits were omitted; run "
        "`./run_tests.sh --maintenance` when auditing agent indexes, planning, "
        "or knowledge-base structure.",
    ]
    if rust_only:
        # ⛔ NAMED FROM THE PLAN, NOT FROM MEMORY. This restated the list by hand
        # and named three of four; the omitted one was the compile-cost ratchet,
        # sitting on six findings while the receipts said 49/49. See
        # `slow_python_checker_jobs`.
        dropped = "".join(
            f"\n      · {job.name}" for job in slow_python_checker_jobs()
        )
        notices.append(
            "\n  ⚠ --rust: the repo-coupled pytest guard set RAN, but the slower "
            f"Python checkers did NOT. Unchecked this run:{dropped}"
            "\n      ⇒ `49/49 jobs passed` from this lane is true of the lane that "
            "ran, not of the repository.\n      Get them with:  ./run_tests.sh"
        )
    if rust_alone:
        # ⛔ NAME WHAT IS UNGUARDED, NOT JUST WHAT WAS SKIPPED. The old notice
        # said "Python repo checkers were NOT run", which is true and was read
        # past for a whole day while a rollback ratchet, a codec-shape baseline
        # and a stale MODULES.md sat red behind a gate reporting 4/4 green.
        # ⛔ NAMED FROM THE PLAN, like `--rust`'s above — and this branch was
        # the THIRD writer that fix missed. It restated the omission as four
        # THEMES and no job names, so the lane that drops the most named the
        # fewest, and never mentioned the four slow checkers `--rust`'s own
        # notice derives. The themes stay as EXAMPLES of what has gone red
        # behind this lane; the population is derived.
        dropped = "".join(
            f"\n      · {job.name}" for job in unchecked_by_rust_alone()
        )
        notices.append(
            "\n  ⛔⛔ --rust-alone: NO repo-coupled guard ran. Unchecked this "
            f"run:{dropped}"
            "\n      The first of those carries the rollback stable-name ratchet, "
            "the\n      codec-shape baseline, per-crate MODULES.md currency and the\n"
            "      capability-ships and absence contracts — each has gone red "
            "unnoticed\n      before. One lane buys that job back:\n"
            "      ./run_tests.sh --rust"
        )
    if not exhaustive:
        scope = "this package filter" if filtered else "the default BACKBONE plan"
        gated, gated_crates = gated_test_count()
        notices.append(
            f"\n  ⚠ this was {scope}, which does NOT cover:\n"
            "      - tests behind an OPT-IN #[cfg(feature = \"...\")] — MEASURED\n"
            f"        now by `scripts/measure/feature_gated_tests.py`, {gated} tests\n"
            f"        across {gated_crates} crates, the largest single omission this\n"
            "        footer names — though the scanner counts `#[cfg(feature)]`\n"
            "        STATICALLY, and a feature another workspace member turns on\n"
            "        IS unified into `--workspace`, so some of them do run\n"
            "        here (MEASURED 2026-09-12: `ambition_characters`'\n"
            "        content_pack arms execute, via `game/ambition_content`).\n"
            "        footer names. `python3 scripts/measure/feature_gated_tests.py` prints\n"
            "        the current figure per crate (it says itself that the count is\n"
            "        approximate); `--verify <crate>` asks cargo for the exact pair.\n"
            "        ⛔ A GREEN DEFAULT RUN IS SILENT ABOUT ALL OF THEM: the union\n"
            "        job that executes them lives inside `if not only and\n"
            "        everything`, so nothing here even attempts them.\n"
            + (
                f"      - the slow tier: {slow_skipped} test(s) of 60 s or more, listed in\n"
                "        scripts/baselines/slow_tests.txt. `--with-slow` runs them.\n"
                if slow_skipped else ""
            ) +
            "      - the external-consumer fixtures (own workspace + lockfile, so\n"
            "        an umbrella API break stays invisible to a workspace build)\n"
            + (
                "      - the wasm/web build LINK (the wasm CHECK ran)\n"
                if web_check_planned
                else "      - ⛔⛔ the wasm/web build ENTIRELY. The CHECK did not run\n"
                     "        either: wasm32-unknown-unknown is not installed, so the\n"
                     "        job was never planned. `rustup target add\n"
                     "        wasm32-unknown-unknown` — a #[cfg] break on that target\n"
                     "        is invisible to every other job.\n"
            ) +
            "    All three: --run-everything-you-probably-dont-need-this (49 jobs).\n"
            "    That is the right trade for a dev cycle and the wrong one before a\n"
            "    release or after touching features, an SDK surface, or the web path."
        )
    # ⛔ FIRST, and it is first because it is the biggest omission on the page:
    # the paragraphs above name what a LANE leaves out, and this names the fact
    # that the lane itself did not run.
    narrowing = run_scope.narrowing_notice() if run_scope is not None else ""
    if narrowing:
        notices.insert(0, narrowing)
    return "\n".join(notices)


def run(jobs: list[Job], list_only: bool, timings_json: str | None = None,
        status_json: str | None = None, exhaustive: bool = False,
        filtered: bool = False, rust_only: bool = False,
        tool_tests_only: bool = False,
        maintenance_only: bool = False,
        rust_alone: bool = False,
        job_limit: int | None = None,
        only_job: str | None = None) -> int:
    # ⭐ ONE JOB OUT OF A LANE, BY NAME. An audit that reports something is
    # re-run after the fix; before this, the only spellings were "the whole lane"
    # or "the underlying script by hand", and the second one is a lane you
    # assembled yourself with no skip-list to read past.
    #
    # ⛔ IT REFUSES ON NO MATCH rather than running the empty plan. A filter that
    # silently selects nothing prints `0/0 jobs passed` — a clean bill from an
    # empty corpus, which is this repository's most repeated instrument failure.
    planned_total = len(jobs)
    if only_job is not None:
        matched = [j for j in jobs if only_job.lower() in j.name.lower()]
        if not matched:
            print(
                f"--only-job {only_job!r} matched none of the {len(jobs)} job(s) "
                "in this lane. ⇒ REFUSING: an empty plan reports `0/0 jobs "
                "passed`, which reads as success. The lane's jobs are:\n  "
                + "\n  ".join(j.name for j in jobs),
                file=sys.stderr,
            )
            return 1
        jobs = matched

    # ⭐ THE SCOPE IS BUILT HERE, beside the only thing that narrows the plan,
    # and every reporter below reads it rather than re-deriving from the lane
    # booleans. `planned` is the lane's own count, captured before the filter.
    scope = RunScope(
        lane=lane_name(exhaustive, filtered, rust_only, tool_tests_only,
                       maintenance_only, rust_alone),
        planned=planned_total,
        selected=len(jobs),
        only_job=only_job,
    )

    if not list_only:
        refuse_an_interpreter_that_cannot_run_the_suite(jobs)

    if list_only:
        print(f"Planned {len(jobs)} job(s):\n")
        for j in jobs:
            print(f"  {j.name}")
            print(f"      {' '.join(j.argv)}")
        print(coverage_notice(
            exhaustive, filtered, rust_only, tool_tests_only, maintenance_only,
            rust_alone=rust_alone,
            web_check_planned=any("web build check" in j.name and not j.missing for j in jobs),
            run_scope=scope,
            slow_skipped=slow_tier_skipped(jobs),
        ))
        return 0

    env = dict(os.environ)
    env.setdefault("RUST_BACKTRACE", "1")
    env.setdefault("CARGO_TERM_COLOR", "always")
    # This runner is the main producer: every feature job is its own variant, each variant keeps its
    # own incremental tree, and a suite that runs a dozen times a day never reuses most of them.
    #
    # Incremental buys nothing here either. A job either recompiles from a
    # feature set nothing else shares (no cache to hit) or is already fresh (no
    # compile at all). It stays ON for a developer's own `cargo run`, and for
    # `--changed`, which sets it before this point: those are the edit-rebuild
    # loops. `setdefault`, so anyone who wants it back exports
    # `CARGO_INCREMENTAL=1`.
    env.setdefault("CARGO_INCREMENTAL", "0")
    # ⭐ ONE WRITER FOR THE CAP, and it is the environment rather than the ~20
    # `[CARGO, ...]` argv sites. Cargo reads `CARGO_BUILD_JOBS` natively, so a
    # single assignment here covers every job -- test, check, build, run, doc,
    # nextest -- including any added later, which an argv edit would silently
    # miss. Jobs run SEQUENTIALLY in this runner, so cargo's own parallelism is
    # the whole of the CPU story.
    #
    # ⚠ Compiling and TEST-RUNNING are two different consumers and `-j` caps
    # both: `CARGO_BUILD_JOBS` bounds rustc processes, and the test-thread
    # variables bound the threads a test binary then spawns. Capping only the
    # first still lets a single binary saturate the machine.
    #
    # ⛔ Assigned, not `setdefault`: an explicit `-j` is the caller telling this
    # machine what it may use, and it must beat an ambient value.
    # The pytest workers of the repo tooling job (`-n auto`) obey the same
    # cap. With no `-j`, each consumer gets at most DEFAULT_JOB_CAP: a pool does
    # not take every core of a shared machine by default. `setdefault`: a value
    # the caller exported still wins when no flag is given.
    default_cap = str(min(DEFAULT_JOB_CAP, os.cpu_count() or 1))
    for name in ("CARGO_BUILD_JOBS", "RUST_TEST_THREADS", "NEXTEST_TEST_THREADS", "PYTEST_XDIST_AUTO_NUM_WORKERS"):
        env.setdefault(name, default_cap)
    if job_limit is not None:
        env["CARGO_BUILD_JOBS"] = str(job_limit)
        env["RUST_TEST_THREADS"] = str(job_limit)
        env["NEXTEST_TEST_THREADS"] = str(job_limit)
        env["PYTEST_XDIST_AUTO_NUM_WORKERS"] = str(job_limit)
        print(f"run_tests: capped at {job_limit} build job(s) and "
              f"{job_limit} test thread(s) [-j{job_limit}]. "
              "⚠ Wall-clock timings from this run are NOT comparable with an "
              "uncapped baseline.")
    # ⛔⛔ A CPU WITHOUT AN INVARIANT TSC ABORTS THE UNION JOB BEFORE ANY TEST
    # RUNS, and the failure reads like a build problem: *"Tracy Profiler
    # initialization failure: CPU doesn't support invariant TSC"*. The union
    # enables every headless-safe feature, so it can pull a Tracy-linked build
    # in on a machine whose CPU does not advertise `constant_tsc + nonstop_tsc`
    # — measured 2026-09-05 on a peer's VM, where it cost an hour.
    #
    # ⭐ `setdefault`, and it is safe here for a reason worth stating: this lane
    # RUNS TESTS, it does not measure time. `scripts/measure/profile_desktop.sh` sets the
    # same variable and records the caveat that matters where it does matter —
    # zone RATIOS stay sound, absolute microseconds do not. A test suite reads
    # neither.
    env.setdefault("TRACY_NO_INVARIANT_CHECK", "1")

    # **REFUSE ON A FULL DISK RATHER THAN DYING HALFWAY THROUGH IT.**
    #
    # One refusal up front, naming the remedy, is worth more than any amount of diagnosing that.
    free_gb = free_gb_on_target()
    # ⚠ THE EXEMPTION IS FOR LANES THAT DO NOT BUILD, and membership in one is
    # not proof of that: `--maintenance`'s intra-doc-link ratchet runs
    # `cargo doc` per crate. The lane still gets its exemption, but only while
    # nothing in its plan writes to the target directory.
    lane_exempt = tool_tests_only or maintenance_only
    dropped_for_disk: list[str] = []
    if lane_exempt and free_gb < MIN_FREE_GB and any(j.builds for j in jobs):
        # ⭐ DROP THE BUILDING JOBS, DO NOT REFUSE THE LANE.
        #
        # Refusing outright would deny a full-disk box the audits that are the
        # only checks still POSSIBLE on it — the pure-Python half of this lane
        # runs fine at 1 GB free and can find real things. Running the building
        # job is not an option either. So: run what can run, and be loud.
        #
        # ⛔ The result is NOT `done`. That is the whole lesson of the abort
        # reporting fixed the same day — a plan that did not fully run must not
        # serialize as one that did — so this reuses the `aborted` contract
        # rather than inventing a quieter one, and `last_test_run.py` refuses it.
        dropped_for_disk = [j.name for j in jobs if j.builds]
        jobs = [j for j in jobs if not j.builds]
        print(
            f"\033[31m  DROPPING {len(dropped_for_disk)} BUILDING job(s): "
            f"{free_gb:.1f} GB free on {target_dir()}, floor is "
            f"{MIN_FREE_GB:.0f}.\033[0m\n"
            f"    {', '.join(dropped_for_disk)}\n"
            f"  The read-only audits in this lane still run — they are the "
            f"checks a full volume cannot take away. This run will NOT report "
            f"as complete.",
            file=sys.stderr,
        )
    exempt = lane_exempt and not any(j.builds for j in jobs)
    if not exempt and free_gb < MIN_FREE_GB:
        print(
            f"REFUSING: {free_gb:.1f} GB free on {target_dir()}, and a full suite "
            f"needs about "
            f"{MIN_FREE_GB:.0f}.\n"
            f"  Every feature job builds its own variant of the graph and cargo "
            f"never prunes the last one.\n"
            f"  Check first:  scripts/setup/target_bindmount.sh --status\n"
            f"  If it is bound and genuinely full: report it and STOP -- the\n"
            f"  reclaim is Jon's call on Jon's machine (AGENTS.md).\n"
            f"  Meanwhile:  ./run_tests.sh -p <crate>   (a subset fits)",
            file=sys.stderr,
        )
        return 1

    # ⛔⛔ A NESTED RUN MUST NOT NARRATE THE OUTER ONE. `scripts/tests` shells out
    # to this script, and the repo-tooling job runs those tests -- so an inner run
    # used to overwrite `target/run_tests_status.json` DURING the outer run's very
    # first job. A poller then read `{"jobs": 1, "state": "done"}` while a six-job
    # lane was mid-flight, and the outer run silently corrected it moments later.
    # ⚠ THE WINDOW IS WHAT MAKES IT DANGEROUS: the bad value is transient, so a
    # reader either side of it sees nothing wrong, and it lies in the GREEN
    # direction -- a waiter fires early and reports a lane that never finished.
    # Found by the fighter lane polling this file during its own `--rust` run.
    #
    # ⭐ FIXED HERE RATHER THAN AT THE CALL SITES. One test already passed
    # `--status-json` to a tmp path, so the hazard was known and handled ONCE
    # while every other caller inherited the default -- a constraint filed on the
    # first case that suffered it. Making the DEFAULT safe means a new test cannot
    # reintroduce it by simply not knowing.
    # ⚠ An EXPLICIT `--status-json` is always honoured: a caller that asks for a
    # path has said where it wants the narration.
    nested = os.environ.get(NESTED_ENV) not in (None, str(os.getpid()))
    if status_json:
        status = Path(status_json)
    elif nested:
        status = Path(tempfile.gettempdir()) / f"run_tests_status.nested.{os.getpid()}.json"
    else:
        status = REPO / "target" / STATUS_NAME
    # The ledger is the evidence `required_checks.py` reports from, so
    # only the run that writes the default status writes it. A test drives
    # this loop with fake jobs under real job names and a status of its own;
    # its rows would certify checks that never ran.
    records_evidence = status == REPO / "target" / STATUS_NAME
    # Check content once for jobs that use it. Test fixtures supply their own status.
    blockers, content_note = (content_preconditions(REPO)
                               if any(j.reads_content for j in jobs)
                               and not os.environ.get("PYTEST_CURRENT_TEST") else ([], None))
    if content_note:
        print(f"\033[33m  note: {content_note}\033[0m")
    if blockers:
        remedy = "the checkout does not hold the content this commit pins: " + "; ".join(blockers)
        for j in jobs:
            if j.reads_content and not j.missing:
                j.missing = remedy
    results: list[JobResult] = []
    #: Each job's tests and their times (nextest only), for `test_cost.jsonl`.
    test_times: list[tuple[str, dict]] = []
    # `free_gb` travels in the status file so a long autonomous run can WATCH
    # the headroom fall instead of discovering it at zero.
    base = {"pid": os.getpid(), "started": time.time(), "jobs": len(jobs),
            "free_gb_at_start": round(free_gb, 1), "rust_only": rust_only,
            "rust_alone": rust_alone,
            "tool_tests_only": tool_tests_only,
            "maintenance_only": maintenance_only,
            # ⛔ A POLLER READS THIS FILE INSTEAD OF THE TERMINAL, so the
            # narrowing has to be here too: `{"rust_only": true, "jobs": 1}`
            # with no `only_job` reads as a lane that collapsed, not as a lane
            # that was filtered.
            "lane": scope.lane,
            "only_job": scope.only_job,
            "planned_jobs": scope.planned}
    write_status(status, {**base, "state": "running", "finished_jobs": 0})
    # Not a happy-path write: a suite that dies mid-run (Ctrl-C, an unhandled
    # exception) must not leave `"running"` behind, or a future reader waits on
    # a run that no longer exists. SIGKILL still can, hence the `pid` above.
    # A job dropped before the loop is the same fact as a job the loop refused
    # to start: the plan did not fully run. One vocabulary for both.
    aborted_on_disk: str | None = dropped_for_disk[0] if dropped_for_disk else None
    # What the parts of each split `cargo test` did so far.
    groups: dict[str, dict] = {}
    try:
        for j in jobs:
            if j.missing:
                print(f"\033[33m    INCOMPLETE ({j.name}) — {j.missing}\033[0m")
                results.append(JobResult(j.name, j.argv, False, 0.0, None, j.missing))
                continue
            # ⛔⛔ CHECK THE DISK BETWEEN JOBS, NOT ONLY BEFORE THE FIRST.
            #
            # The up-front refusal above is the one that gets read; it is also
            # the one that cannot help a LONG run. Measured 2026-09-03: the
            # 49-job exhaustive plan takes 68 minutes and exhausted a 290 GB
            # volume PARTWAY THROUGH, because every feature job builds its own
            # variant of the graph and cargo never prunes the last one. Three of
            # that run's seven failures are the result, and they do not look
            # like a disk problem: the loudest was a bare `error: linking with
            # clang failed` whose reason line never reached the log, under a job
            # header that belonged to something else entirely.
            #
            # ⇒ Refusing to START the next job converts an incoherent
            # mid-suite death into one sentence naming the cause. It cannot
            # save the job that is already running, which is why the floor here
            # is a HARD one rather than `MIN_FREE_GB`: a suite that has dipped
            # below the full-suite floor is normal and finishing it is usually
            # right, but a suite below the hard floor is about to fail for a
            # reason nobody will be able to read.
            free_now = free_gb_on_target()
            guarded = j.builds or not (tool_tests_only or maintenance_only)
            if free_now < ABORT_FREE_GB and guarded:
                print(
                    f"\n\033[31m  REFUSING TO START `{j.name}`: "
                    f"{free_now:.1f} GB free on {target_dir()}.\033[0m\n"
                    f"  The suite started with {free_gb:.0f} GB and has spent "
                    f"{free_gb - free_now:.0f} GB over {len(results)} job(s).\n"
                    f"  Stopping here rather than letting the next job die of "
                    f"ENOSPC and report it as a compile or link error.\n"
                    f"  Check first:  scripts/setup/target_bindmount.sh "
                    f"--status\n"
                    f"  If it is bound and genuinely full: report it and STOP "
                    f"-- the reclaim is Jon's call (AGENTS.md).\n"
                    f"  Meanwhile:  ./run_tests.sh -p <crate>",
                    file=sys.stderr,
                )
                aborted_on_disk = j.name
                break
            print(f"\n\033[1m==> {j.name}\033[0m")
            print("    " + " ".join(j.argv))
            start = time.monotonic()
            # **WHICH job, and since WHEN** — written BEFORE the job runs.
            write_status(status, {**base, "state": "running",
                                  "finished_jobs": len(results),
                                  "current_job": j.name,
                                  "current_started": time.time(),
                                  "completed": completed_rows(results)})
            tree_before = lane_ledger.tested_tree(REPO) if records_evidence else None
            times = test_cost.TestTimes(j.test_binary, j.test_package)
            rc, executed, blocked, evidence = run_job_streaming(j, env, times)
            test_times.append((j.name, times.tests))
            results.append(
                JobResult(j.name, j.argv, rc == 0, time.monotonic() - start,
                          executed, blocked, evidence))
            # Both trees: a file can change while the job runs (an editor, or
            # the host of a shared folder). The gate asks whether BOTH trees
            # hold the paths of a change, so a docs edit during a test run does
            # not void the run, and an edit to the change itself does.
            tree_after = lane_ledger.tested_tree(REPO) if tree_before is not None else None
            job_content_note = content_note if j.reads_content else None
            if tree_before is not None and tree_after is not None:
                lane_ledger.record(REPO, tree_before, j.name, j.argv, rc == 0, blocked,
                                   tree_after=tree_after, failure_evidence=evidence,
                                   environment=job_content_note)
                if j.group is not None and j.whole is not None:
                    part = groups.setdefault(j.group, {"tree": tree_before, "ok": True,
                                                       "blocked": None, "ran": 0, "evidence": []})
                    part["ok"] = part["ok"] and rc == 0
                    part["blocked"] = part["blocked"] or blocked
                    part["ran"] += 1
                    part["evidence"] += evidence or []
                    if part["ran"] == j.parts:
                        lane_ledger.record(REPO, part["tree"], f"{j.group}: every part", j.whole, part["ok"],
                                           part["blocked"], tree_after=tree_after,
                                           failure_evidence=part["evidence"],
                                           environment=job_content_note)
            if blocked:
                print(f"\033[33m    INCOMPLETE ({j.name}) — {blocked}\033[0m")
            elif rc != 0:
                print(f"\033[31m    FAILED ({j.name})\033[0m")
                if job_content_note:
                    print(f"\033[33m    and {job_content_note}\033[0m")
            write_status(status, {**base, "state": "running",
                                  "finished_jobs": len(results),
                                  "current_job": None,
                                  "completed": completed_rows(results)})
    except BaseException:
        write_status(status, {**base, "state": "crashed",
                              "finished_jobs": len(results),
                              "completed": completed_rows(results),
                              "failed": [r.name for r in results if not r.ok]})
        raise

    passed = sum(1 for r in results if r.ok)
    # ⛔ SEPARATED, NOT MERGED. A job that could not run is not evidence about the
    # repository; counting it beside a real red makes both unreadable.
    blocked_jobs = [(r.name, r.unrunnable) for r in results if r.unrunnable]
    failed = [r.name for r in results if not r.ok and not r.unrunnable]
    total = sum(r.seconds for r in results)
    print("\n" + "=" * 60)
    # ⛔⛔ THE COUNT CARRIES ITS LANE, because the count is what gets quoted.
    # This printed a bare `N/M jobs passed`, and the notice naming what the lane
    # SKIPS prints further down — so the summary line travels into a commit
    # message, a planning row or a review on its own, with nothing attached
    # saying which guards were never asked. It cost three sessions in one day
    # (2026-09-04): two union receipts recorded as "everything passes" when
    # `--rust` had dropped the compile-cost ratchet and `check_no_warnings`, and
    # one commit pushed against a hand-picked set believed complete.
    # ⇒ A reader who quotes the number now quotes the scope with it.
    print(f"  {passed}/{len(results)} jobs passed in {total:.0f}s  "
          f"[lane: {scope.label()}]")
    if failed:
        print("  FAILED jobs:")
        for n in failed:
            print(f"    - {n}")
    if blocked_jobs:
        print("  INCOMPLETE jobs (a precondition, not a result):")
        for n, remedy in blocked_jobs:
            print(f"    - {n} — {remedy}")
    print(timing_report(results))
    notice = coverage_notice(
        exhaustive, filtered, rust_only, tool_tests_only, maintenance_only,
        rust_alone=rust_alone,
        web_check_planned=any("web build check" in j.name and not j.missing for j in jobs),
        run_scope=scope,
        slow_skipped=slow_tier_skipped(jobs),
    )
    if notice:
        print(notice)
    print("=" * 60)

    if timings_json:
        Path(timings_json).write_text(
            json.dumps(timings_payload(results), indent=2) + "\n")
        print(f"  timings written to {timings_json}")

    # Keep the persistent suite-cost ledger separate from the optional per-run timing export.
    ledger = append_cost_ledger(
        results, exhaustive, filtered, rust_only, tool_tests_only, maintenance_only,
        rust_alone=rust_alone, job_limit=job_limit, scope=scope,
    )
    if ledger:
        print(f"  cost appended to {ledger.relative_to(REPO) if ledger.is_relative_to(REPO) else ledger}")
    tests_ledger = append_test_cost_ledger(test_times, filtered, job_limit=job_limit, scope=scope)
    if tests_ledger:
        print(f"  test times appended to {tests_ledger.relative_to(REPO) if tests_ledger.is_relative_to(REPO) else tests_ledger}"
              f"  (report: scripts/measure/test_cost_report.py)")

    # Report disk delta because the selected build graph can materially change target usage.
    free_after = free_gb_on_target()
    spent = free_gb - free_after
    print(f"  disk: {free_after:.0f} GB free "
          f"({spent:+.0f} GB this run, {free_gb:.0f} GB before)")
    if free_after < MIN_FREE_GB:
        print(f"  ⚠ below the {MIN_FREE_GB:.0f} GB floor — the NEXT suite run will "
              f"refuse. Check scripts/setup/target_bindmount.sh --status; if the "
              f"bind is present and the volume is genuinely full, report it and "
              f"stop rather than reclaiming (AGENTS.md).")

    # ⛔⛔ AN ABANDONED RUN IS NOT A PASSING RUN, AND THE STATUS FILE IS WHERE
    # THAT GETS DECIDED — not the shell exit code.
    #
    # The jobs that DID run all passed, so `failed` is empty and both the
    # terminal state and the serialized `exit_code` would otherwise say `done`
    # / `0`. The shell sees the `return 1` below either way; a WAITER does not.
    # ⚠ This file exists precisely for readers who are not the shell — the
    # autonomous runs poll it — so a green record of a suite that stopped two
    # thirds of the way through is the same "silence reads as success" failure
    # the disk check exists to prevent, moved one level out. Caught in review
    # 2026-09-03, after the between-jobs abort shipped with only the `return 1`.
    incomplete = aborted_on_disk is not None
    # ⚠ A BLOCKED JOB STILL MAKES THE RUN NON-ZERO. "Incomplete, not pass" is the
    # row's phrasing and both halves are load-bearing: the lane did not certify
    # what it was asked to, so nothing may quote it as green.
    exit_code = 1 if (failed or incomplete or blocked_jobs) else 0
    # ⛔⛔ **`done` MEANS THE PLAN RAN, AND A BLOCKED LANE MEANS IT DID NOT.**
    # This wrote `done` for a run carrying `unrunnable` jobs, contradicting this
    # module's own header two ways: the plan did not run, and the readers told
    # to trust `done` therefore trusted a partial certification. `aborted` was
    # not available to say so -- it names the DISK floor specifically, in
    # `aborted_on_disk` -- so a blocked lane gets its own terminal state.
    # ⚠ The reader (`last_test_run.py`) also honors the `unrunnable` rows
    # directly, so a status written before this change still reads as
    # incomplete rather than failed.
    write_status(status, {**base,
                          "state": ("aborted" if incomplete
                                    else "incomplete" if blocked_jobs
                                    else "done"),
                          "finished_jobs": len(results),
                          "passed": passed, "failed": failed,
                          "seconds": round(total, 1),
                          **wall_time_split(results),
                          "completed": completed_rows(results),
                          "current_job": None,
                          # Named, not just counted: a reader deciding whether
                          # to trust the run needs to know WHERE it stopped and
                          # how much of the plan never happened.
                          "aborted_on_disk": aborted_on_disk,
                          # Named separately for the readers that poll this file:
                          # a run with an unrunnable job certified less than its
                          # plan, and that is a different fact from a red.
                          "unrunnable": [
                              {"job": name, "remedy": remedy}
                              for name, remedy in blocked_jobs
                          ],
                          "never_ran": len(jobs) - len(results) + len(dropped_for_disk),
                          "free_gb_at_end": round(free_after, 1),
                          "disk_gb_spent": round(spent, 1),
                          "exit_code": exit_code})
    print(f"  status written to {status}")
    if incomplete:
        missed = len(jobs) - len(results) + len(dropped_for_disk)
        print(f"\n\033[31m  INCOMPLETE: `{aborted_on_disk}` did not run — "
              f"{missed} job(s) of the plan never ran.\033[0m")
    return exit_code


#: What `scripts/tests` and the repo's checkers import AT MODULE SCOPE, so a
#: missing one is a COLLECTION error that takes a whole job down rather than
#: skipping a test. `scripts/setup/python_tools.sh` installs exactly these.
SCRIPTS_ENV_MODULES = ("pytest", "numpy", "soundfile", "rich", "yaml", "tree_sitter_rust")


def refuse_an_interpreter_that_cannot_run_the_suite(jobs: list[Job]) -> None:
    """Stop before the Python lane runs on an interpreter that cannot host it.

    ⛔⛔ TWO RED JOBS AT 0.0s IS NOT A DIAGNOSIS. The runner launches the Python
    suites as `sys.executable -m pytest`, so whichever interpreter started this
    file decides whether they can run at all — and when it cannot, the report is
    two failures among twenty greens with no cause named. Reported from another
    machine 2026-09-02: an in-repo `.venv` from July, predating the per-machine
    store, resolved ahead of nothing (no store existed yet) and had no pytest.
    That is the fresh-clone-adjacent state this runner is supposed to survive.

    ⚠ Only refuses when the PLAN actually contains Python jobs; `--rust-alone`
    runs none and is unaffected.
    """
    import importlib.util

    missing = [m for m in SCRIPTS_ENV_MODULES if importlib.util.find_spec(m) is None]
    if not missing:
        return
    python_jobs = [job for job in jobs if job.argv and job.argv[0] == sys.executable]
    if not python_jobs:
        return
    print(
        f"run_tests: this interpreter cannot run the Python lane.\n"
        f"  interpreter : {sys.executable}\n"
        f"  missing     : {', '.join(missing)}\n"
        f"  affected    : {len(python_jobs)} planned job(s)\n"
        f"  fix         : scripts/setup/python_tools.sh\n"
        f"  (an in-repo .venv predating the per-machine venv store is the usual "
        f"cause; the store wins once it exists.)",
        file=sys.stderr,
    )
    raise SystemExit(2)


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Ambition full test suite runner (pytest-like).",
        formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    ap.add_argument("--heavy", action="store_true",
                    help="also run #[ignore]d tests and app acceptance cycles "
                         "(implies the exhaustive plan)")
    # Keep the exhaustive flag deliberately explicit; it is not the edit-loop default.
    ap.add_argument("--run-everything-you-probably-dont-need-this",
                    dest="run_everything", action="store_true",
                    help="the exhaustive plan: a cargo test -p per crate with "
                         "its feature-gated tests, the external-consumer "
                         "fixtures, the wasm check. `--list` prints today's "
                         "job count -- it was 49 on 2026-09-03 and 52 by that "
                         "evening, because it grows with the crate count and "
                         "five crates were carved that day. Measured end to "
                         "end at 49 jobs: 68 minutes wall on a warm tree, "
                         "~17%% of it actually executing tests. "
                         "There is no CI and Jon "
                         "sweeps this periodically himself, so in a dev cycle "
                         "the default plan or a focused test is what you want.")
    # Compatibility flag: the backbone is now the default, so `--fast` is a reported no-op.
    ap.add_argument("--fast", action="store_true",
                    help="DEPRECATED no-op: the backbone is the default now")
    ap.add_argument("--with-slow", action="store_true",
                    help="also run the slow tier (scripts/baselines/slow_tests.txt), "
                         "which the default backbone skips; --heavy and the "
                         "exhaustive plan always run it")
    ap.add_argument("--rust", action="store_true",
                    help="run the Rust/Cargo lane plus the 43s repo-coupled "
                         "pytest guard set; skip the slower Python checkers")
    ap.add_argument("--rust-alone", action="store_true",
                    help="⛔ run NOTHING but the Rust/Cargo lane. The repo-coupled "
                         "guard set (rollback ratchets, codec shape, schema "
                         "baselines) is skipped, and those went red unnoticed for "
                         "a day the last time that happened. Prefer --rust.")
    ap.add_argument("--tool-tests", action="store_true",
                    help="run detached developer-tool tests only; these are "
                         "excluded from repo-wide validation because ordinary "
                         "engine/game edits cannot invalidate them")
    ap.add_argument("--maintenance", action="store_true",
                    help="run periodic repository-hygiene audits only; these "
                         "maintainer checks do not block ordinary code validation")
    ap.add_argument("-j", "--jobs", type=int, default=None, metavar="N",
                    help="cap CPU use: at most N cargo build jobs AND N test "
                         "threads. Unset means a value exported in "
                         "CARGO_BUILD_JOBS and the test-thread variables, or "
                         f"at most {DEFAULT_JOB_CAP} (the shared machine's rule).")
    ap.add_argument("--list", action="store_true", help="print job plan, run nothing")
    ap.add_argument("--only-job", metavar="SUBSTR", default=None,
                    help="run only the jobs in this lane whose NAME contains "
                         "SUBSTR. Re-run one audit after fixing what it "
                         "reported, without paying for its four siblings. "
                         "Refuses when it matches nothing.")
    ap.add_argument("--changed", nargs="?", const="origin/main", default=None, metavar="BASE",
                    help="the routine check of a change: only the tests the change since "
                         "BASE (default origin/main) selects, by the crate graph and what "
                         "each app_it module names. `scripts/select_tests.py` explains "
                         "the selection. A change the graph cannot see runs the default plan.")
    ap.add_argument("--local", nargs="?", const="origin/main", default=None, metavar="BASE",
                    help="the edit loop, not a gate: only the cheapest check that exercises "
                         "each path changed since BASE (default origin/main), or each -p crate's "
                         "unit tests; then what the routine lane would still run. A check that "
                         "runs no test, or a path no rule places, is NOT VERIFIED (exit 3). "
                         "`scripts/lib/local_check.py` states the rules.")
    ap.add_argument("-k", metavar="SUBSTR", default=None,
                    help="only tests whose name contains SUBSTR (libtest filter)")
    ap.add_argument("-p", "--package", action="append", default=[],
                    help="restrict to this crate's job (repeatable)")
    ap.add_argument("--timings-json", metavar="PATH",
                    default=os.environ.get("RUN_TESTS_TIMINGS_JSON"),
                    help="also write per-job timings as JSON to PATH "
                         "(or set RUN_TESTS_TIMINGS_JSON)")
    ap.add_argument("--status-json", metavar="PATH",
                    default=os.environ.get("RUN_TESTS_STATUS_JSON"),
                    help="run-state file to rewrite as the suite progresses "
                         f"(default target/{STATUS_NAME}); read this to wait "
                         "for a run instead of scanning for the process")
    ap.add_argument("cargo_extra", nargs="*",
                    help="args after `--` forwarded to libtest")
    args = ap.parse_args()

    if args.jobs is not None and args.jobs < 1:
        ap.error("-j/--jobs must be at least 1")

    scope_flags = [args.rust, args.rust_alone, args.tool_tests, args.maintenance]
    if sum(bool(flag) for flag in scope_flags) > 1:
        ap.error("--rust, --tool-tests, and --maintenance are mutually exclusive scopes")
    if (args.tool_tests or args.maintenance) and args.package:
        ap.error("--tool-tests/--maintenance do not accept -p/--package")
    if (args.tool_tests or args.maintenance) and (args.heavy or args.run_everything):
        ap.error("focused tool/maintenance lanes cannot be combined with exhaustive modes")
    if (args.tool_tests or args.maintenance) and args.cargo_extra:
        ap.error("arguments after -- are libtest arguments and do not apply to tool/maintenance lanes")
    if args.maintenance and args.k:
        ap.error("--maintenance does not accept -k; run the maintenance checker directly to focus it")

    if args.tool_tests:
        jobs = build_detached_tool_jobs(args.k)
        print("run_tests: DETACHED TOOL lane requested; repo-coupled Python and "
              "Rust/Cargo jobs are omitted.")
        return run(
            jobs, args.list, timings_json=args.timings_json,
            status_json=args.status_json, exhaustive=False, filtered=False,
            tool_tests_only=True, job_limit=args.jobs, only_job=args.only_job,
        )

    if args.maintenance:
        jobs = build_maintenance_jobs()
        print("run_tests: MAINTENANCE lane requested; routine repo tests, detached "
              "tool suites, and Rust/Cargo jobs are omitted.")
        return run(
            jobs, args.list, timings_json=args.timings_json,
            status_json=args.status_json, exhaustive=False, filtered=False,
            maintenance_only=True, job_limit=args.jobs, only_job=args.only_job,
        )

    libtest_args = list(args.cargo_extra)
    if args.k:
        libtest_args.insert(0, args.k)

    if args.local is not None:
        if args.changed is not None or args.heavy or args.run_everything or args.with_slow:
            ap.error("--local is the edit loop; it does not combine with --changed or the full plans")
        import local_check
        paths = test_selection.changed_paths(REPO, args.local)
        plan = local_check.plan_for(REPO, paths, args.package, args.k)
        remaining = test_selection.select(REPO, paths, changes=test_selection.changed_lines(REPO, args.local, paths))
        if remaining.everything is None and not plan.steps and not plan.unverified:
            print(f"run_tests: --local: nothing a check reads has changed since {args.local}.")
            return 0
        estimate = (test_selection.estimate(REPO, remaining, skip=set(read_tier(ROUTINE)))
                    if remaining.everything is None and ROUTINE.exists() else None)
        os.environ.setdefault("CARGO_INCREMENTAL", "1")
        blockers = content_preconditions(REPO)[0] if any(s.argv[0] == local_check.CARGO for s in plan.steps) else []
        return local_check.run(plan, remaining, REPO, args.list, estimate, blockers)

    if args.changed is not None:
        if args.package or args.k or args.heavy or args.run_everything or args.with_slow:
            ap.error("--changed chooses its own tests; it does not take -p, -k, --heavy, "
                     "--with-slow or the exhaustive plan")
        paths = test_selection.changed_paths(REPO, args.changed)
        selection = test_selection.select(REPO, paths, changes=test_selection.changed_lines(REPO, args.changed, paths))
        # ⭐ THE ROUTINE LANE IS BOUNDED. A change to a crate the whole game
        # composes selects nearly every `app_it` module, and the dependency
        # graph alone made that a 65-minute check (2026-12-07). The routine
        # tier skips each test that took ROUTINE_THRESHOLD seconds or more in
        # the last full run, and a change that selects everything runs the
        # whole workspace under the same tier instead of the comprehensive
        # plan. The comprehensive `./run_tests.sh` runs every test.
        #
        # A change that reaches more than half the workspace's crates (a core
        # crate, a manifest) also rebuilds most of it, about 11 minutes, so its
        # tests run under the wide tier (WIDE_THRESHOLD seconds): under the
        # routine tier it was a 31-minute check (2026-12-08).
        routine = read_tier(ROUTINE) if ROUTINE.exists() else read_tier()
        if selection.everything is not None:
            print(f"run_tests: --changed selects everything: {selection.everything}. "
                  "Running every crate and app_it module.")
            selection = test_selection.everything_selection(REPO, selection)
        workspace = len(test_selection.load_workspace(REPO).members)
        wide = len(selection.packages) * 2 > workspace and WIDE.exists()
        tier, threshold = (read_tier(WIDE), WIDE_THRESHOLD) if wide else (routine, ROUTINE_THRESHOLD)
        jobs = changed_jobs(selection, libtest_args, skip=tier, python=not args.rust_alone)
        print(f"run_tests: --changed: {len(paths)} changed path(s) since {args.changed} select "
              f"{len(selection.packages)} of {workspace} crate(s) and {len(selection.app_modules)} "
              f"app_it module(s); the {'wide' if wide else 'routine'} tier ({len(tier)} tests of "
              f"{threshold:.0f} s or more), doctests, clippy and the slower Python checkers are "
              "left to the full run. `python3 scripts/select_tests.py` says why.")
        if not jobs:
            print("run_tests: --changed: nothing a test reads has changed.")
            return 0
        # The routine lane IS an edit-rebuild loop: one feature set, rerun
        # after each change, so incremental compilation hits. Measured
        # 2026-12-08, a one-line `ambition_combat` edit: the test build took
        # 133 s incremental and 354 s without. The full run keeps it off.
        os.environ.setdefault("CARGO_INCREMENTAL", "1")
        return run(jobs, args.list, timings_json=args.timings_json,
                   status_json=args.status_json, filtered=True, rust_only=args.rust,
                   rust_alone=args.rust_alone, job_limit=args.jobs, only_job=args.only_job)

    if args.fast:
        print("run_tests: --fast is a no-op now — the backbone IS the default. "
              "The exhaustive plan is "
              "--run-everything-you-probably-dont-need-this.")

    # The slow tier leaves only the unfiltered backbone. A `-k` or `-p` run asked
    # for its tests by name, and `--heavy` and the exhaustive plan run everything.
    skip_slow = not (args.with_slow or args.k or args.package or args.heavy or args.run_everything)
    slow = read_tier() if skip_slow else []
    jobs = build_jobs(args.package, args.heavy, libtest_args,
                      everything=args.run_everything,
                      include_python_tooling=not args.rust_alone,
                      include_slow_python_checkers=not (args.rust or args.rust_alone),
                      skip=slow)
    if slow:
        print(f"run_tests: the slow tier is skipped: {len(slow)} test(s) listed in "
              f"{TIER.relative_to(REPO)}. `--with-slow` runs them.")
    if args.rust:
        # ⭐ 43.6s MEASURED against a Rust lane of ~894s -- 4.9%, which is noise.
        # `--rust` used to drop this too, and the rollback ratchet, the codec
        # shape baseline and a stale MODULES.md all sat red for a day behind a
        # gate that reported 4/4 green. The cheap guards ride along now.
        # ⛔⛔ NAMED FROM THE PLAN, like the footer -- and this line was the
        # SECOND WRITER the footer fix missed. `coverage_notice` was repaired to
        # name all four dropped checkers on 2026-09-04; this banner, at the other
        # end of the same run, went on naming three. The compile-cost ratchet was
        # the omission in BOTH places, which is what one-fact-several-writers
        # looks like when you fix the writer you were looking at.
        dropped = ", ".join(job.name for job in slow_python_checker_jobs())
        print("run_tests: RUST/CARGO lane + the repo-coupled pytest guard set. "
              f"Omitted here: {dropped}. "
              "Run `./run_tests.sh` for those.")
    if args.rust_alone:
        # ⛔⛔ THE SECOND WRITER FOR THIS LANE, and the `--rust` fix on
        # 2026-09-04 repaired only the `--rust` pair. Derived here for the same
        # reason: a banner that names a subset of what the run skipped is read
        # as the whole of it.
        dropped = ", ".join(job.name for job in unchecked_by_rust_alone())
        print("run_tests: ⛔ --rust-alone: NOTHING but Rust/Cargo. Omitted here: "
              f"{dropped}. Rollback ratchets, codec shape and schema baselines "
              "can go red without this run noticing. "
              "Run `./run_tests.sh --rust` unless you have a reason.")
    if args.run_everything or args.heavy:
        print("run_tests: EXHAUSTIVE plan requested. "
              f"{len(jobs)} jobs planned today; MEASURED END TO END "
              "2026-09-03 on the calculex VM at 49 jobs: 68 minutes wall, "
              "~17% of it executing tests. \u26d4 THE COUNT IS PRINTED, NOT "
              "TYPED, because a typed one is wrong within hours -- this line "
              "said '~33 jobs, ~25 minutes' from 2026-08-03, and it went 49 -> "
              "52 in the single day five crates were carved out of the actor "
              "monolith. Scale the minutes by the job count, not by the date. "
              "\u26a0 THAT WAS A WARM TREE -- a cold one pays a full build on "
              "top. And it needs DISK: the run exhausted a 290 GB volume "
              "mid-suite, because every feature job builds its own variant of "
              "the graph and cargo never prunes the last one. "
              f"`check_disk_headroom.py` refuses below {MIN_FREE_GB:.0f} GB "
              f"before the first job, and this runner now re-checks BETWEEN "
              f"jobs against a hard {ABORT_FREE_GB:.0f} GB floor -- it stops "
              "and names the job it would not start, rather than letting the "
              "next one die of ENOSPC and report it as a link error. A stopped "
              "suite exits nonzero and its status file says `aborted`. If you "
              "are mid-edit, a focused test "
              "almost certainly answers your question faster and just as "
              "well.")
    # ⛔ THE PREFLIGHT MOVED INTO `run()`, BEHIND THE SELECTION. Asked here it
    # read the LANE's jobs, so `--only-job` on a pure-Rust job still aborted the
    # process over Python jobs the plan no longer contained — the preflight's own
    # docstring promises it refuses only when the PLAN holds Python jobs, and
    # `jobs` at this point is the plan before the filter. One selection site.
    return run(jobs, args.list, timings_json=args.timings_json,
               status_json=args.status_json,
               exhaustive=args.run_everything or args.heavy,
               filtered=bool(args.package), rust_only=args.rust,
               rust_alone=args.rust_alone, job_limit=args.jobs,
               only_job=args.only_job)


if __name__ == "__main__":
    sys.exit(main())
