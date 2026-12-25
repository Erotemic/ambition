#!/usr/bin/env python3
"""How often `--changed` would have run the app test a commit's author wrote for it.

    python3 scripts/measure/selection_recall.py [--commits 400]

For each recent non-merge commit that changed crate sources and an `app_it`
module together, select on the source paths alone and ask whether the module
the author edited is selected. That module is the author's own judgement of
which app test the change bears on, so a miss is a module the selection would
have left out of the routine run.

The selection is computed on today's tree: a crate the commit names that no
longer exists cannot be placed (counted apart as "unplaceable"), and a module
that no longer exists is skipped.
"""
from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import test_selection  # noqa: E402


def commits(count: int) -> list[tuple[str, list[str]]]:
    out = subprocess.run(["git", "log", "--no-merges", f"-{count}", "--name-only", "--format=@%h"],
                         cwd=REPO, capture_output=True, text=True, check=True).stdout
    found, current = [], None
    for line in out.splitlines():
        if line.startswith("@"):
            current = (line[1:], [])
            found.append(current)
        elif line and current:
            current[1].append(line)
    return found


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--commits", type=int, default=400)
    args = ap.parse_args(argv)
    existing = set(test_selection.app_modules(REPO))
    tally = {"pairs": 0, "selected": 0, "everything": 0, "smoke": 0, "missed": 0}
    misses = []
    for sha, paths in commits(args.commits):
        modules = {test_selection.app_module_of(p) for p in paths} - {None, "app_it", "common", "dev_checks"}
        modules &= existing
        sources = [p for p in paths if p.endswith(".rs") and test_selection.app_module_of(p) is None
                   and "/tests/" not in p]
        if not modules or not sources:
            continue
        selection = test_selection.select(REPO, sources)
        for module in sorted(modules):
            tally["pairs"] += 1
            if selection.everything:
                tally["everything"] += 1
            elif module in selection.app_modules:
                reasons = selection.app_modules[module]
                tally["smoke" if all(r.startswith("smoke set") for r in reasons) else "selected"] += 1
            else:
                tally["missed"] += 1
                misses.append((sha, module, sources[:3]))
    print(f"{tally['pairs']} (commit, app_it module) pair(s) in the last {args.commits} commits:")
    print(f"  selected by what the module names: {tally['selected']}")
    print(f"  selected only as the smoke set:    {tally['smoke']}")
    print(f"  the whole plan (unplaceable path): {tally['everything']}")
    print(f"  missed:                            {tally['missed']}")
    for sha, module, sources in misses:
        print(f"    {sha} {module}: {', '.join(sources)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
