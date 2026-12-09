#!/usr/bin/env python3
"""The slow tier: the tests the default backbone skips because each takes long.

The default `./run_tests.sh` plan skips each test in
`scripts/baselines/slow_tests.txt`. `--with-slow`, `--heavy` and the exhaustive
plan run them. The list is written from the last full, unfiltered row of the
per-test ledger (`dev/ambition_dev_measurements/test_cost.jsonl`): every test
that took `--threshold` seconds or more.

    python3 scripts/measure/slow_tier.py            # print the tier and its cost
    python3 scripts/measure/slow_tier.py --write    # rewrite the baseline file

A test that becomes slow joins the tier only when the file is written again, and
a test that becomes fast leaves it the same way. The file is a decision, so a
change to it shows in review.

The default run skips the tier, so its ledger row does not measure the tier's
tests. A write keeps each listed test that the row did not measure, with its old
seconds; only a row that ran it (`--with-slow`, `--heavy`) can move it out. The
ledger keeps only the tests of one second or more, so a test that became faster
than that also stays until somebody removes its line.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import test_cost  # noqa: E402

REPORT_TIME = re.compile(r"^test (\S+) \.\.\. (?:ok|FAILED) <([0-9.]+)s>")

LEDGER = REPO / "dev" / "ambition_dev_measurements" / "test_cost.jsonl"
TIER = REPO / "scripts" / "baselines" / "slow_tests.txt"
THRESHOLD = 60.0
#: The routine tier: what `./run_tests.sh --changed` skips, so the routine
#: check of a change stays under 20 minutes however much it selects. Written
#: with `--routine`; the comprehensive run still runs every test.
ROUTINE = REPO / "scripts" / "baselines" / "routine_skip.txt"
ROUTINE_THRESHOLD = 10.0
#: The wide tier: what `./run_tests.sh --changed` skips when the change reaches
#: more than half the workspace's crates (a core crate, a manifest). Such a
#: change rebuilds most of the workspace, about 11 minutes, so its tests get the
#: rest of the 20; the routine tier left it a 31-minute check (2026-12-08).
#: Written with `--wide`; it holds the routine tier as well.
WIDE = REPO / "scripts" / "baselines" / "routine_skip_wide.txt"
WIDE_THRESHOLD = 6.0
#: The repo tooling tier: the `scripts/tests` tests `./run_tests.sh --changed`
#: deselects, each of whose call took ROUTINE_THRESHOLD seconds or more in a
#: full pytest run. Most scan the whole tree; the full run still runs them.
#: Written with `--python --from-log <pytest log with --durations=0>`.
PYTHON = REPO / "scripts" / "baselines" / "routine_skip_python.txt"
PYTHON_HEADER = """\
# The repo tooling tier: the `scripts/tests` tests `./run_tests.sh --changed`
# deselects, each of whose call took ROUTINE_THRESHOLD seconds or more in the
# measured run (`pytest -n 6 --durations=0`). The comprehensive
# `./run_tests.sh` runs them. Written by
# `python3 scripts/measure/slow_tier.py --python --from-log <log> --write`.
# One test per line: pytest, node id, seconds in the measured run.
"""
PYTEST_CALL = re.compile(r"^\s*([\d.]+)s call\s+(\S+)\s*$")

#: Binaries the tier never takes. The workspace policies are structural checks
#: that execute no simulation; they stay in the default lane, and their cost is
#: fixed in their scanner, not by running them less.
KEPT = {"ambition_workspace_policy::policy"}

HEADER = """\
# The slow tier: the tests the default `./run_tests.sh` backbone skips.
# `--with-slow`, `--heavy` and the exhaustive plan run them.
# Written by `python3 scripts/measure/slow_tier.py --write` from the per-test
# ledger. One test per line: binary, test, seconds in the measured run.
"""
WIDE_HEADER = """\
# The wide tier: the tests `./run_tests.sh --changed` skips when the change
# reaches more than half the workspace's crates. It holds the routine tier and
# each test that took WIDE_THRESHOLD seconds or more in the measured run (six
# threads, the whole binary running). The comprehensive `./run_tests.sh` runs
# them. Written by `python3 scripts/measure/slow_tier.py --wide --write`.
# One test per line: binary, test, seconds in the measured run.
"""
ROUTINE_HEADER = """\
# The routine tier: the tests `./run_tests.sh --changed` skips, each of which
# took ROUTINE_THRESHOLD seconds or more in the measured run (six threads, the
# whole binary running). The comprehensive `./run_tests.sh` runs them.
# Written by `python3 scripts/measure/slow_tier.py --routine --write`.
# One test per line: binary, test, seconds in the measured run.
"""


def with_log(row: dict, log: Path, binary_name: str) -> dict:
    """`row` with `binary_name`'s times replaced by a libtest `--report-time`
    log of a full run of that binary, which is newer than the ledger's row."""
    times = {}
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        match = REPORT_TIME.match(line)
        if match:
            times[match.group(1)] = float(match.group(2))
    if not times:
        raise SystemExit(f"slow_tier: no `test ... ok <Ns>` line in {log}")
    entry = {"binary": binary_name, "count": len(times), "seconds": sum(times.values()),
             "slow": {test: seconds for test, seconds in times.items() if seconds >= test_cost.SLOW_SECONDS}}
    binaries = [binary for binary in row["binaries"] if binary["binary"] != binary_name]
    return {**row, "binaries": [*binaries, entry], "commit": f"{row.get('commit', '?')} + {log.name}"}


#: A nextest result line: `PASS [  1.234s] (12/34) package::binary test::name`.
NEXTEST_TIME = re.compile(r"^\s+(?:PASS|FAIL) \[\s*([0-9.]+)s\]\s+(?:\(\d+/\d+\)\s+)?(\S+::\S+)\s+(\S+)")
RUNNING = re.compile(r"^\s*Running (?:unittests )?\S+ \((?:.*/)?deps/(\w+?)-[0-9a-f]+\)")


def binary_ids() -> dict[str, str]:
    """Each workspace test target's name -> its binary id (`package::target`)."""
    meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                                     cwd=REPO, capture_output=True, text=True, check=True).stdout)
    return {target["name"]: f"{package['name']}::{target['name']}"
            for package in meta["packages"] for target in package["targets"]
            if "test" in target["kind"]}


def log_times(logs: list[Path], default_binary: str) -> dict[str, dict[str, float]]:
    """binary id -> {test: seconds} from libtest `--report-time` logs.

    A `cargo test` log names each binary in its `Running` line; a log of one
    binary run directly has none and is `default_binary`'s. A nextest line
    names its own binary.
    """
    ids, out = None, {}
    for log in logs:
        binary = default_binary
        for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
            if running := RUNNING.match(line):
                ids = binary_ids() if ids is None else ids
                binary = ids.get(running.group(1), running.group(1))
            elif match := REPORT_TIME.match(line):
                out.setdefault(binary, {})[match.group(1)] = float(match.group(2))
            elif match := NEXTEST_TIME.match(line):
                out.setdefault(match.group(2), {})[match.group(3)] = float(match.group(1))
    if not out:
        raise SystemExit(f"slow_tier: no `test ... ok <Ns>` line in {', '.join(map(str, logs))}")
    return out


def last_full_row(ledger: Path) -> dict:
    row = test_cost.last_full_row(ledger)
    if row is None:
        raise SystemExit(f"slow_tier: no full, unfiltered run in {ledger}")
    return row


def tier(row: dict, threshold: float,
         previous: list[tuple[str, str, float]] = ()) -> list[tuple[str, str, float]]:
    """(binary, test, seconds) for each test of `row` at or over `threshold`, slowest first.

    Each `previous` entry that `row` did not measure stays, with its old seconds.
    """
    measured = {(binary["binary"], name): seconds
                for binary in row["binaries"]
                for name, seconds in binary.get("slow", {}).items()
                if binary["binary"] not in KEPT}
    found = {key: seconds for key, seconds in measured.items() if seconds >= threshold}
    for binary, name, seconds in previous:
        if (binary, name) not in measured and binary not in KEPT:
            found[(binary, name)] = seconds
    entries = [(binary, name, seconds) for (binary, name), seconds in found.items()]
    return sorted(entries, key=lambda entry: (-entry[2], entry[0], entry[1]))


def read_tier_seconds(path: Path = TIER) -> list[tuple[str, str, float]]:
    """(binary, test, seconds) for each line of the baseline file; empty when it does not exist."""
    if not path.exists():
        return []
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        binary, name, seconds = line.split("\t")
        out.append((binary, name, float(seconds)))
    return out


def read_tier(path: Path = TIER) -> list[tuple[str, str]]:
    """(binary, test) for each line of the baseline file; empty when it does not exist."""
    return [(binary, name) for binary, name, _ in read_tier_seconds(path)]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--ledger", type=Path, default=LEDGER)
    ap.add_argument("--threshold", type=float)
    ap.add_argument("--routine", action="store_true",
                    help=f"the routine tier ({ROUTINE.relative_to(REPO)}, {ROUTINE_THRESHOLD:.0f} s) "
                         "instead of the slow tier")
    ap.add_argument("--wide", action="store_true",
                    help=f"the wide tier ({WIDE.relative_to(REPO)}, {WIDE_THRESHOLD:.0f} s), "
                         "which holds the routine tier")
    ap.add_argument("--python", action="store_true",
                    help=f"the repo tooling tier ({PYTHON.relative_to(REPO)}) from a pytest "
                         "`--durations=0` log given as --from-log")
    ap.add_argument("--from-log", type=Path, action="append",
                    help="a libtest `--report-time` log of full runs of whole binaries (repeatable); "
                         "a log without cargo's `Running` lines is --log-binary's")
    ap.add_argument("--log-binary", default="ambition_app::app_it")
    ap.add_argument("--write", action="store_true", help="rewrite the tier's baseline file")
    args = ap.parse_args(argv)
    if args.python:
        if not args.from_log:
            ap.error("--python takes its times from --from-log")
        threshold = args.threshold if args.threshold is not None else ROUTINE_THRESHOLD
        calls: dict[str, float] = {}
        for log in args.from_log:
            for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
                match = PYTEST_CALL.match(line)
                if match:
                    calls[match.group(2)] = max(calls.get(match.group(2), 0.0), float(match.group(1)))
        entries = sorted(((node, seconds) for node, seconds in calls.items() if seconds >= threshold),
                         key=lambda item: (-item[1], item[0]))
        print(f"{len(entries)} test(s) at or over {threshold:.0f} s, "
              f"{sum(s for _, s in entries):.0f} test-seconds")
        if args.write:
            PYTHON.write_text(
                PYTHON_HEADER.replace("ROUTINE_THRESHOLD", f"{threshold:.0f}")
                + "".join(f"pytest\t{node}\t{seconds:.0f}\n" for node, seconds in entries),
                encoding="utf-8")
            print(f"wrote {PYTHON.relative_to(REPO)}")
        else:
            for node, seconds in entries:
                print(f"  {seconds:6.0f}  {node}")
        return 0
    path, header = ((WIDE, WIDE_HEADER) if args.wide else
                    (ROUTINE, ROUTINE_HEADER) if args.routine else (TIER, HEADER))
    threshold = args.threshold if args.threshold is not None else (
        WIDE_THRESHOLD if args.wide else ROUTINE_THRESHOLD if args.routine else THRESHOLD)

    if args.routine or args.wide:
        # Only a fresh full run of a binary measures it for this tier: the
        # ledger's rows can predate a runner change (the nextest rows paid a
        # process start per test). A test the logs do not time keeps its row
        # of the routine file: a lane log skips the tier it ran under, so its
        # silence about a tiered test is not a measurement. The slow tier
        # rides along, since the routine lane skips it too.
        if not args.from_log:
            ap.error("--routine and --wide take their times from --from-log")
        times = log_times(args.from_log, args.log_binary)
        row = {"commit": " + ".join(log.name for log in args.from_log),
               "binaries": [{"binary": binary, "count": len(tests), "seconds": sum(tests.values()),
                             "slow": tests} for binary, tests in times.items()]}
        kept = [*read_tier_seconds(TIER),
                *(entry for entry in read_tier_seconds(ROUTINE)
                  if args.wide or entry[1] not in times.get(entry[0], {})),
                *(entry for entry in (read_tier_seconds(WIDE) if args.wide else ())
                  if entry[1] not in times.get(entry[0], {}))]
        entries = sorted({(b, n): t for b, n, t in [*kept, *tier(row, threshold)]}.items(),
                         key=lambda item: (-item[1], item[0]))
        entries = [(binary, name, seconds) for (binary, name), seconds in entries]
    else:
        row = last_full_row(args.ledger)
        for log in args.from_log or ():
            row = with_log(row, log, args.log_binary)
        previous = [entry for entry in read_tier_seconds(path)
                    if not (args.from_log and entry[0] == args.log_binary)]
        entries = tier(row, threshold, previous)
    total = sum(binary["seconds"] for binary in row["binaries"])
    measured = {(binary["binary"], name) for binary in row["binaries"] for name in binary.get("slow", {})}
    skipped = sum(seconds for binary, name, seconds in entries if (binary, name) in measured)
    print(f"run {row.get('commit', '?')}: {len(entries)} test(s) at or over {threshold:.0f} s, "
          f"{skipped:.0f} of {total:.0f} test-seconds ({skipped / total * 100:.0f}%)")
    if args.write:
        lines = [f"{binary}\t{name}\t{seconds:.0f}" for binary, name, seconds in entries]
        path.write_text(header.replace("ROUTINE_THRESHOLD", f"{threshold:.0f}")
                        .replace("WIDE_THRESHOLD", f"{threshold:.0f}") + "\n".join(lines) + "\n",
                        encoding="utf-8")
        print(f"wrote {path.relative_to(REPO)}")
    else:
        for binary, name, seconds in entries:
            print(f"  {seconds:6.0f}  {binary}  {name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
