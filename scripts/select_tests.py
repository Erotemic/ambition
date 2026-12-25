#!/usr/bin/env python3
"""Which tests a change selects, and why (`scripts/lib/test_selection.py`).

    python3 scripts/select_tests.py                  # this checkout against origin/main
    python3 scripts/select_tests.py --base <rev>
    python3 scripts/select_tests.py --paths a.rs b.ron   # a hypothetical change
    python3 scripts/select_tests.py --json

The change is what the checkout adds since it left `--base`: the commits
(`git diff base...HEAD`), the staged and unstaged edits, and new files.
`./run_tests.sh --changed` runs this selection.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import test_selection  # noqa: E402


def tier() -> set[tuple[str, str]]:
    """The routine tier (the slow tier where none is written): tests the routine run skips."""
    path = REPO / "scripts/baselines/routine_skip.txt"
    if not path.exists():
        path = REPO / "scripts/baselines/slow_tests.txt"
    out = set()
    for line in path.read_text().splitlines() if path.exists() else ():
        if line and not line.startswith("#"):
            binary, test, *_ = line.split("\t")
            out.add((binary, test))
    return out


def report(selection: test_selection.Selection, paths: list[str]) -> str:
    lines = [f"{len(paths)} changed path(s)."]
    if selection.everything:
        lines.append(f"EVERYTHING: {selection.everything}. `./run_tests.sh --changed` runs every crate and "
                     "app_it module under the routine tier; ./run_tests.sh is the comprehensive run.")
        selection = test_selection.everything_selection(REPO, selection)
    if not selection.packages and not selection.tooling and not selection.tools:
        lines.append("Nothing to run: no change that a test reads.")
    if selection.tooling:
        lines.append(f"repo tooling job (scripts/tests): {len(selection.tooling)} path(s), e.g. {selection.tooling[0]}")
    for job, reasons in sorted(selection.tools.items()):
        lines.append(f"{job}: {len(reasons)} path(s), e.g. {reasons[0]}")
    if selection.packages:
        lines.append(f"{len(selection.packages)} package(s), their unit tests and integration binaries:")
        for package, reasons in sorted(selection.packages.items()):
            lines.append(f"  {package}: {reasons[0]}" + (f" (+{len(reasons) - 1})" if len(reasons) > 1 else ""))
    seconds = test_selection.estimate(REPO, selection, skip=tier())
    if seconds is not None:
        lines.append(f"About {seconds:.0f} s of test time by the ledger: {seconds / 6 / 60:.0f} min with six threads, "
                     "before the build. Unit tests are counted at their nextest cost, far above what libtest takes.")
    if selection.app_modules:
        lines.append(f"app_it: {len(selection.app_modules)} module(s):")
        for module, reasons in sorted(selection.app_modules.items()):
            lines.append(f"  {module}: {'; '.join(reasons[:2])}" + (f" (+{len(reasons) - 2})" if len(reasons) > 2 else ""))
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--paths", nargs="+", help="select for these paths instead of the checkout's change")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    paths = args.paths or test_selection.changed_paths(REPO, args.base)
    # A hypothetical change has no lines: it selects by the crate graph alone.
    changes = None if args.paths else test_selection.changed_lines(REPO, args.base, paths)
    selection = test_selection.select(REPO, paths, changes=changes)
    if args.json:
        print(json.dumps(selection.__dict__, indent=1, sort_keys=True))
    else:
        print(report(selection, paths))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
