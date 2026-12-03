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
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import test_cost  # noqa: E402

LEDGER = REPO / "dev" / "ambition_dev_measurements" / "test_cost.jsonl"
TIER = REPO / "scripts" / "baselines" / "slow_tests.txt"
THRESHOLD = 60.0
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


def last_full_row(ledger: Path) -> dict:
    """The last row of a full, unfiltered run: a filtered run is not the size of the suite."""
    rows = [row for row in test_cost.read(ledger)
            if not row.get("filtered") and row.get("lane") == "full gate"]
    if not rows:
        raise SystemExit(f"slow_tier: no full, unfiltered run in {ledger}")
    return rows[-1]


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
    ap.add_argument("--threshold", type=float, default=THRESHOLD)
    ap.add_argument("--write", action="store_true", help=f"rewrite {TIER.relative_to(REPO)}")
    args = ap.parse_args(argv)

    row = last_full_row(args.ledger)
    entries = tier(row, args.threshold, read_tier_seconds())
    total = sum(binary["seconds"] for binary in row["binaries"])
    skipped = sum(seconds for _, _, seconds in entries)
    print(f"run {row.get('commit', '?')}: {len(entries)} test(s) at or over {args.threshold:.0f} s, "
          f"{skipped:.0f} of {total:.0f} test-seconds ({skipped / total * 100:.0f}%)")
    if args.write:
        lines = [f"{binary}\t{name}\t{seconds:.0f}" for binary, name, seconds in entries]
        TIER.write_text(HEADER + "\n".join(lines) + "\n", encoding="utf-8")
        print(f"wrote {TIER.relative_to(REPO)}")
    else:
        for binary, name, seconds in entries:
            print(f"  {seconds:6.0f}  {binary}  {name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
