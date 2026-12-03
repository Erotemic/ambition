#!/usr/bin/env python3
"""How many tests each binary has, how long they take, and what changed.

Reads `dev/ambition_dev_measurements/test_cost.jsonl`, which `run_tests.py`
appends to after each run that nextest executes (`scripts/lib/test_cost.py`).

Usage:
  scripts/measure/test_cost_report.py                    # the newest unfiltered row
  scripts/measure/test_cost_report.py --binary app_it    # one binary
  scripts/measure/test_cost_report.py --top 40           # more slow tests and modules
  scripts/measure/test_cost_report.py --history          # count and time of each row

  # Record a libtest run (no nextest): run the test binary with
  #   RUSTC_BOOTSTRAP=1 <binary> -Z unstable-options --report-time --format json
  # and import its output.
  scripts/measure/test_cost_report.py --import-libtest-json run.jsonl --binary-name ambition_app::app_it

A row is compared with the newest earlier unfiltered row that has the same
binary. The times of two rows are comparable only on one machine with the
same thread count; the counts are comparable everywhere.
"""

from __future__ import annotations

import argparse
import datetime
import json
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import measurement_paths  # noqa: E402
import test_cost  # noqa: E402


def when(entry: dict) -> str:
    stamp = entry.get("recorded_at") or entry.get("finished")
    if isinstance(stamp, (int, float)):
        return datetime.datetime.fromtimestamp(stamp).isoformat(timespec="minutes")
    return str(stamp or "?")


def label(entry: dict) -> str:
    commit = (entry.get("commit") or "?")[:9]
    dirty = "+dirty" if entry.get("dirty") else ""
    return f"{when(entry)} {commit}{dirty} threads={entry.get('threads')}"


def binaries_of(entry: dict, binary: str | None) -> list[dict]:
    return [b for b in entry.get("binaries", []) if binary is None or binary in b["binary"]]


def previous_with(rows: list[dict], before: int, binary: str, include_filtered: bool) -> dict | None:
    for entry in reversed(rows[:before]):
        if entry.get("filtered") and not include_filtered:
            continue
        for candidate in entry.get("binaries", []):
            if candidate["binary"] == binary:
                return candidate | {"_row": entry}
    return None


def minutes(seconds: float) -> str:
    return f"{seconds / 60:.1f} min" if seconds >= 120 else f"{seconds:.1f} s"


def report(rows: list[dict], binary: str | None, top: int, include_filtered: bool) -> int:
    chosen = [i for i, entry in enumerate(rows) if include_filtered or not entry.get("filtered")]
    if not chosen:
        print("no row to report: run the suite with `scripts/run_tests.py` and nextest installed, "
              "or import a libtest run (see --help)")
        return 1
    index = chosen[-1]
    entry = rows[index]
    print(f"row {index + 1} of {len(rows)}: {label(entry)}  lane: {entry.get('lane') or '?'}"
          f"{'  (FILTERED)' if entry.get('filtered') else ''}")
    for b in binaries_of(entry, binary):
        print(f"\n== {b['binary']}  ({b['job']})")
        print(f"   {b['count']} tests, {b['failed']} failed, {minutes(b['seconds'])} of test time"
              f" (the sum over tests; a run with N threads takes about 1/N of it)")
        before = previous_with(rows, index, b["binary"], include_filtered)
        if before:
            old_slow, new_slow = before["slow"], b["slow"]
            print(f"   since {label(before['_row'])}: "
                  f"{b['count'] - before['count']:+d} tests, {b['seconds'] - before['seconds']:+.0f} s of test time")
            modules_added = sorted(set(b["modules"]) - set(before["modules"]))
            modules_gone = sorted(set(before["modules"]) - set(b["modules"]))
            if modules_added:
                print(f"   modules added: {', '.join(modules_added)}")
            if modules_gone:
                print(f"   modules removed: {', '.join(modules_gone)}")
            grew = sorted(((test, seconds - old_slow.get(test, 0.0)) for test, seconds in new_slow.items()),
                          key=lambda pair: -pair[1])[:min(top, 10)]
            grew = [(test, delta) for test, delta in grew if delta >= 5.0]
            if grew:
                print("   slow tests that grew most:")
                for test, delta in grew:
                    print(f"     {delta:+8.1f} s  {test}")
        modules = sorted(b["modules"].items(), key=lambda pair: -pair[1][1])[:top]
        print(f"   the {len(modules)} costliest of {len(b['modules'])} modules:")
        for name, (count, seconds) in modules:
            share = 100 * seconds / b["seconds"] if b["seconds"] else 0.0
            print(f"     {seconds:9.1f} s {share:5.1f}%  {count:4d} tests  {name}")
        slow = sorted(b["slow"].items(), key=lambda pair: -pair[1])[:top]
        print(f"   the {len(slow)} slowest of {len(b['slow'])} tests over {entry.get('slow_seconds', test_cost.SLOW_SECONDS)} s:")
        for test, seconds in slow:
            print(f"     {seconds:9.1f} s  {test}")
    return 0


def history(rows: list[dict], binary: str | None, include_filtered: bool) -> int:
    for entry in rows:
        if entry.get("filtered") and not include_filtered:
            continue
        for b in binaries_of(entry, binary):
            print(f"{label(entry)}  {b['binary']:40s} {b['count']:6d} tests {minutes(b['seconds']):>10s}")
    return 0


def import_libtest(path: Path, binary_name: str, job: str, threads: int | None, ledger: Path) -> int:
    """One row from libtest's JSON report (`--report-time --format json`)."""
    tests: dict[tuple[str, str], tuple[float, str]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if event.get("type") != "test" or event.get("event") not in ("ok", "failed"):
            continue
        status = "PASS" if event["event"] == "ok" else "FAIL"
        tests[(binary_name, event["name"])] = (float(event.get("exec_time", 0.0)), status)
    if not tests:
        print(f"{path}: no timed test (was the binary run with `--report-time --format json`?)")
        return 1

    def git(*args: str) -> str | None:
        result = subprocess.run(["git", *args], cwd=REPO, capture_output=True, text=True)
        return result.stdout.strip() or None if result.returncode == 0 else None

    envelope = {
        "schema": 1,
        "recorded_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "commit": git("rev-parse", "HEAD"),
        "dirty": bool(git("status", "--porcelain", "--untracked-files=no")),
        "runner": "libtest-json",
    }
    entry = test_cost.row(envelope, f"imported: {path.name}", False, threads, [(job, tests)])
    test_cost.append(ledger, entry)
    print(f"appended {len(tests)} tests of {binary_name} to {ledger}")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ledger", type=Path, default=measurement_paths.TEST_LEDGER)
    parser.add_argument("--binary", help="only binaries whose name contains this")
    parser.add_argument("--top", type=int, default=20)
    parser.add_argument("--history", action="store_true")
    parser.add_argument("--include-filtered", action="store_true")
    parser.add_argument("--import-libtest-json", type=Path)
    parser.add_argument("--binary-name", help="the binary of an imported run, e.g. ambition_app::app_it")
    parser.add_argument("--job", default="imported libtest run")
    parser.add_argument("--threads", type=int)
    args = parser.parse_args(argv)
    if args.import_libtest_json:
        if not args.binary_name:
            parser.error("--import-libtest-json needs --binary-name")
        return import_libtest(args.import_libtest_json, args.binary_name, args.job, args.threads, args.ledger)
    rows = test_cost.read(args.ledger)
    if args.history:
        return history(rows, args.binary, args.include_filtered)
    return report(rows, args.binary, args.top, args.include_filtered)


if __name__ == "__main__":
    raise SystemExit(main())
