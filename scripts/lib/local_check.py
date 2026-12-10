"""The local edit loop: the cheapest check that exercises what a change touched.

    ./run_tests.sh --local            # this checkout's change since origin/main
    ./run_tests.sh --local -p ambition_combat -k hitbox
    ./run_tests.sh --local --list     # the plan, run nothing

It is not the routine lane. `./run_tests.sh --changed` runs the changed
crates, their dependents and the `app_it` modules that name them; this runs
only what owns each changed path, and then says what the routine lane would
still run. Rules, one per kind of path:

- **Rust in a crate's `src/`** (or its `build.rs`, its manifest, a file a
  source embeds): that crate's unit tests, `cargo test -p <crate> --lib`. A
  crate built alone has its own feature set, so the first local run of a
  crate builds its dependencies once (about a minute for `ambition_combat`);
  later edits are incremental.
- **A crate's integration test file**: that test binary. An `app_it` module
  runs as a filter of `app_it`, built with the routine lane's workspace
  features so the two share one build.
- **Authored content** (a crate's non-Rust files outside `src/`, or a
  submodule a crate reads through a symlink): the reading crate's declared
  content check, `[package.metadata.ambition] content_check` in its
  manifest. Dev builds read content from disk, so this needs no build after
  the first. A reader without a declared check runs its unit tests.
- **Scripts**: `py_compile`, and the `scripts/tests` modules that name the
  script.
- **Docs**: the link and planning-anchor checks.

A check that ran no test is NOT VERIFIED, not green, and so is a path no
rule places (the workspace manifest, an `app_it` helper, a script no test
names, and a Cargo step while a content checkout lacks its pinned commit,
the lane's content precondition). The exit code is 0 only when every step
passed with at least one test and every path was placed; 1 when a step
failed; 3 when nothing failed but something was not verified.
"""
from __future__ import annotations

import re
import subprocess
import sys
import time
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import test_selection as ts

CARGO = "cargo"
#: The routine lane's workspace features (`run_tests.WORKSPACE_FEATURES`): an
#: `app_it` filter built with them shares the lane's build.
WORKSPACE_ARGS = ["--workspace", "--features", "ambition_app_tools/game"]
RESULT = re.compile(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored")
PYTEST = re.compile(r"(\d+) passed")


@dataclass
class Step:
    name: str
    argv: list[str]
    reasons: list[str]
    #: libtest or pytest: the step must run at least one test to verify anything.
    counts_tests: bool = True


@dataclass
class Plan:
    steps: list[Step] = field(default_factory=list)
    #: (path, why no local check verifies it)
    unverified: list[tuple[str, str]] = field(default_factory=list)

    def add(self, name: str, argv: list[str], reason: str, counts_tests: bool = True) -> None:
        for step in self.steps:
            if step.argv == argv:
                step.reasons.append(reason)
                return
        self.steps.append(Step(name, argv, [reason], counts_tests))


def content_check(root: Path, workspace: ts.Workspace, package: str) -> str | None:
    """The test a crate names as its content check, or None."""
    manifest = tomllib.loads((root / workspace.members[package] / "Cargo.toml").read_text())
    return manifest.get("package", {}).get("metadata", {}).get("ambition", {}).get("content_check")


def has_lib(root: Path, workspace: ts.Workspace, package: str) -> bool:
    directory = root / workspace.members[package]
    manifest = tomllib.loads((directory / "Cargo.toml").read_text())
    return "lib" in manifest or (directory / "src" / "lib.rs").exists()


def unit_tests(plan: Plan, root: Path, workspace: ts.Workspace, package: str, reason: str,
               k: str | None) -> None:
    if has_lib(root, workspace, package):
        plan.add(f"{package}: unit tests", [CARGO, "test", "-p", package, "--lib", "--", *([k] if k else [])],
                 reason)
    else:
        plan.add(f"{package}: build every target", [CARGO, "check", "-p", package, "--all-targets"],
                 f"{reason} (a crate with no library: compiled, not exercised)", counts_tests=False)


def content(plan: Plan, root: Path, workspace: ts.Workspace, package: str, reason: str,
            k: str | None) -> None:
    check = content_check(root, workspace, package)
    if check:
        plan.add(f"{package}: content check", [CARGO, "test", "-p", package, "--lib", "--", check, "--exact"],
                 reason)
    else:
        unit_tests(plan, root, workspace, package, f"{reason}; no declared content check", k)


def app_modules_of(plan: Plan, modules: list[str], reason: str, k: str | None) -> None:
    argv = [CARGO, "test", *WORKSPACE_ARGS, "--test", "app_it", "--", *[f"{m}::" for m in modules]]
    plan.add(f"app_it: {', '.join(modules)}", argv,
             reason + (f" (-k {k!r} does not narrow a module filter)" if k else ""))


def test_target(root: Path, workspace: ts.Workspace, package: str, path: str) -> str | None:
    """The integration test binary a file under `tests/` belongs to, or None for a shared helper."""
    rest = path[len(workspace.members[package]) + len("/tests/"):]
    head = rest.split("/", 1)[0]
    if "/" not in rest:
        return head.removesuffix(".rs")
    if (root / workspace.members[package] / "tests" / head / "main.rs").exists():
        return head
    return None


def python_tests(root: Path, path: str) -> list[str]:
    """The `scripts/tests` modules that name the script `path` (or are it)."""
    if path.startswith("scripts/tests/test_") and path.endswith(".py"):
        return [path]
    stem = Path(path).stem
    found = subprocess.run(["git", "grep", "-l", "-w", "-e", stem, "--", "scripts/tests/*.py"], cwd=root,
                           capture_output=True, text=True).stdout.split()
    return sorted(found)


def plan_for(root: Path, paths: list[str], packages: list[str], k: str | None) -> Plan:
    workspace = ts.load_workspace(root)
    plan = Plan()
    for package in packages:
        if package not in workspace.members:
            plan.unverified.append((package, "not a workspace crate"))
        else:
            unit_tests(plan, root, workspace, package, "named with -p", k)
    for path in paths:
        if path.endswith(".md"):
            plan.add("doc links", [sys.executable, "scripts/checks/check_doc_links.py"], path, counts_tests=False)
            if path.startswith(("docs/planning/", "docs/recipes/")):
                plan.add("planning anchors", [sys.executable, "scripts/checks/check_planning_anchors_resolve.py"],
                         path, counts_tests=False)
            continue
        if path.endswith(ts.PROSE):
            continue
        if path.startswith(ts.TOOLING_PREFIXES):
            if path.endswith(".py"):
                plan.add("python syntax", [sys.executable, "-m", "py_compile", path], path, counts_tests=False)
                tests = python_tests(root, path)
                if tests:
                    plan.add(f"pytest: {len(tests)} module(s)", [sys.executable, "-m", "pytest", "-q", "-x",
                                                                       *(["-n", "6"] if len(tests) > 2 else []), *tests],
                             f"{path}: named by {', '.join(Path(t).name for t in tests[:3])}"
                             + (f" (+{len(tests) - 3})" if len(tests) > 3 else ""))
                    continue
            plan.unverified.append((path, "no scripts/tests module names it"))
            continue
        if path in ts.EVERYTHING_PATHS:
            plan.unverified.append((path, "what every crate is built from; only --changed bounds it"))
            continue
        package = workspace.package_of(path)
        if package is None:
            # A submodule or a project outside the workspace: what reads it, by
            # the routine selection's rule (a symlink into it, or a string
            # literal that names it).
            found, readers = ts.Selection(), set()
            if not ts.read_from_outside(path, workspace, found, readers):
                plan.unverified.append((path, "nothing is known to read it"))
                continue
            if found.everything:
                plan.unverified.append((path, f"{found.everything}; only --changed bounds it"))
                continue
            for reader in sorted(readers):
                content(plan, root, workspace, reader, f"{path}: {found.packages[reader][0].split(': ', 1)[-1]}", k)
            if found.app_modules:
                app_modules_of(plan, sorted(found.app_modules), f"{path}: named in their source", k)
            for reader in sorted(set(found.packages) - readers - {ts.APP_PACKAGE}):
                plan.add(f"{reader}: integration tests", [CARGO, "test", "-p", reader, "--tests"],
                         f"{path}: named in its tests")
            continue
        directory = workspace.members[package]
        rest = path[len(directory) + 1:]
        if rest.startswith("tests/"):
            if package == ts.APP_PACKAGE:
                module = ts.app_module_of(path)
                if module in (None, "common", "app_it"):
                    plan.unverified.append((path, "an app_it helper every module can use; only --changed bounds it"))
                elif module == ts.DEV_CHECKS:
                    plan.unverified.append((path, "ignored dev checks: run the one you changed by name"))
                else:
                    app_modules_of(plan, [module], f"{path}: its own source", k)
                continue
            target = test_target(root, workspace, package, path)
            if target is None:
                plan.add(f"{package}: integration tests", [CARGO, "test", "-p", package, "--tests"],
                         f"{path}: a helper its integration tests share")
            else:
                plan.add(f"{package}: test {target}", [CARGO, "test", "-p", package, "--test", target, "--",
                                                       *([k] if k else [])], f"{path}: its own test")
            continue
        if rest.startswith("examples/"):
            plan.add(f"{package}: examples", [CARGO, "check", "-p", package, "--examples"], path, counts_tests=False)
            continue
        if rest.startswith("benches/"):
            plan.add(f"{package}: benches", [CARGO, "check", "-p", package, "--benches"], path, counts_tests=False)
            continue
        if path.endswith(".rs") or rest.startswith("src/") or rest in ("Cargo.toml", "build.rs"):
            if package == ts.APP_PACKAGE:
                unit_tests(plan, root, workspace, package, f"{path}: the app crate (app_it composes it: --changed)", k)
            else:
                unit_tests(plan, root, workspace, package, f"{path}: its crate", k)
            continue
        content(plan, root, workspace, package, f"{path}: authored content of {package}", k)
    return plan


def count_tests(output: str) -> int | None:
    libtest = [int(m.group(1)) + int(m.group(2)) for m in RESULT.finditer(output)]
    if libtest:
        return sum(libtest)
    summary = [line for line in output.splitlines() if re.search(r"\b(passed|failed|error)\b", line)]
    if summary and (m := PYTEST.search(summary[-1])):
        return int(m.group(1))
    return None


def run(plan: Plan, remaining: ts.Selection, root: Path, list_only: bool, estimate: float | None,
        blockers: list[str] = ()) -> int:
    """Run the plan. `blockers` are the content preconditions the lane reads
    (`run_tests.content_preconditions`): the checks still run, since their
    output helps the edit, but nothing they say is verified."""
    print(f"local: {len(plan.steps)} step(s); not the routine lane.")
    for blocker in blockers:
        print(f"  ⚠ content precondition: {blocker}. A Cargo step's result is NOT VERIFIED until it holds.")
    for step in plan.steps:
        shown = step.argv if len(step.argv) <= 12 else [*step.argv[:9], f"... (+{len(step.argv) - 9})"]
        print(f"  {step.name}: {' '.join(shown)}\n      because {'; '.join(step.reasons[:3])}"
              + (f" (+{len(step.reasons) - 3})" if len(step.reasons) > 3 else ""))
    if list_only:
        report_rest(plan, remaining, estimate)
        return 0
    results = []
    for step in plan.steps:
        print(f"\nlocal: {step.name}", flush=True)
        start = time.monotonic()
        done = subprocess.run(step.argv, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                              errors="replace")
        sys.stdout.write(done.stdout[-6000:] if done.returncode else _tail_results(done.stdout))
        seconds = time.monotonic() - start
        tests = count_tests(done.stdout)
        if done.returncode:
            verdict = "FAIL"
        elif step.counts_tests and not tests:
            verdict = "NOT VERIFIED (no test ran)"
        else:
            verdict = "PASS"
        results.append((step, verdict, tests, seconds))
    print("\nlocal: results")
    for step, verdict, tests, seconds in results:
        count = f"{tests} test(s), " if tests is not None else ""
        print(f"  {verdict:<26} {step.name} ({count}{seconds:.1f} s)")
    report_rest(plan, remaining, estimate)
    if any(verdict == "FAIL" for _, verdict, _, _ in results):
        return 1
    for blocker in blockers:
        print(f"  NOT VERIFIED{'':<14} content precondition: {blocker}")
    if blockers or plan.unverified or any(verdict != "PASS" for _, verdict, _, _ in results):
        return 3
    return 0


def _tail_results(output: str) -> str:
    """A passing step's libtest summary lines, not every dot."""
    keep = [line for line in output.splitlines() if RESULT.search(line) or line.startswith(("warning: unused",))]
    return "\n".join(keep[-20:]) + ("\n" if keep else "")


def report_rest(plan: Plan, remaining: ts.Selection, estimate: float | None) -> None:
    for path, why in plan.unverified:
        print(f"  NOT VERIFIED{'':<14} {path}: {why}")
    if remaining.everything:
        print(f"Still for the routine lane: everything ({remaining.everything}). Run ./run_tests.sh --changed.")
        return
    if remaining.packages or remaining.app_modules or remaining.tooling:
        about = (f", about {estimate / 6 / 60:.0f} min of tests with six threads by the ledger, before the build"
                 if estimate else "")
        print(f"Still for the routine lane: {len(remaining.packages)} crate(s), {len(remaining.app_modules)} app_it "
              f"module(s){' and the repo tooling job' if remaining.tooling else ''}{about}. "
              "Run ./run_tests.sh --changed before a push.")
