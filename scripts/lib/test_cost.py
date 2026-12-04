"""The time of each test, so that the growth of the suites can be seen.

`run_tests.py` gives each job a [`TestTimes`] and feeds it every output line.
nextest prints one status line when a test ends, with its duration. libtest
prints a duration only with `-Z unstable-options --report-time`
(`test NAME ... ok <1.250s>`), which a job that libtest runs must ask for, or
it records no tests. After the run, one
row goes to `dev/ambition_dev_measurements/test_cost.jsonl`
(`measurement_paths.TEST_LEDGER`). `scripts/measure/test_cost_report.py`
reads the rows: how many tests each binary has, how long they take, which
are slowest, and what changed since an earlier run.

The job ledger (`run_tests_cost.jsonl`) records one time for each job. A job
such as `cargo test -p ambition_app` holds about 1,800 tests, so that time
cannot show which tests grow. This ledger records the tests.

A row keeps the count and the total time of each binary and of each module,
and the time of each test that takes at least [`SLOW_SECONDS`]. Most unit
tests take some milliseconds, so a row for the whole workspace stays small.
"""

from __future__ import annotations

import json
import re
import threading
from pathlib import Path

#: A test that takes this long or longer is kept by name in a row.
SLOW_SECONDS = 1.0

#: The status words that nextest prints when a test ENDS. `SLOW` and
#: `TERMINATING` lines are printed while a test runs, so they are not here.
END_STATUSES = ("PASS", "FAIL", "FLAKY", "TIMEOUT", "ABORT", "LEAK", "LEAK-FAIL",
                "SIGSEGV", "SIGABRT", "SIGBUS", "SIGILL", "SIGFPE", "SIGKILL", "SIGTERM")

#: `        PASS [   0.011s] ( 1/72) ambition_geometry combat_volume::tests::name`
#: The progress counter `( 1/72)` is printed by newer nextest versions only.
STATUS_LINE = re.compile(
    r"^\s*(?P<status>[A-Z][A-Z-]*)\s+\[\s*(?P<seconds>[0-9]+(?:\.[0-9]+)?)s\]\s+"
    r"(?:\(\s*\d+/\d+\)\s+)?(?P<binary>\S+)\s+(?P<test>\S+)\s*$"
)

#: `test a::b ... ok <1.250s>`: libtest's result line with `--report-time`.
LIBTEST_LINE = re.compile(r"^test (?P<test>\S+) \.\.\. (?P<status>ok|FAILED|ignored)\s+<(?P<seconds>[0-9]+(?:\.[0-9]+)?)s>\s*$")
LIBTEST_STATUS = {"ok": "PASS", "FAILED": "FAIL"}

#: `     Running tests/app_it.rs (target/debug/deps/app_it-1a2b)`, or
#: `     Running unittests src/lib.rs (target/debug/deps/ambition_geometry-1a2b)`:
#: cargo names the binary that libtest runs next.
RUNNING_LINE = re.compile(r"^\s*Running (?P<kind>unittests )?\S+ \((?:.*/)?(?P<stem>[A-Za-z0-9_]+)-[0-9a-f]+\)\s*$")

#: `running 12 tests`: libtest starts a binary.
STARTED_LINE = re.compile(r"^running \d+ tests?\s*$")

#: Terminal colour codes; a run on a terminal can colour its status lines.
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def parse_status_line(line: str) -> tuple[str, str, float, str] | None:
    """`(binary, test, seconds, status)` of a nextest end-of-test line."""
    match = STATUS_LINE.match(ANSI.sub("", line))
    if not match or match.group("status") not in END_STATUSES:
        return None
    return match.group("binary"), match.group("test"), float(match.group("seconds")), match.group("status")


def module_of(test: str) -> str:
    """The first path segment of a test name: its file in an aggregate binary
    such as `app_it`, or its top module in a library."""
    return test.split("::", 1)[0]


class TestTimes:
    """The tests that ended in one job. Two threads feed it: the job's stdout
    and its stderr (nextest writes its status lines to stderr).

    A libtest line does not name its binary. Cargo names each binary on stderr
    before it runs it, and libtest starts each one with `running N tests` on
    stdout. A job can run many binaries (the unit tests of every crate), and
    the two streams are read by two threads, so a result is filed under the
    binary that libtest STARTED (its count of `running` lines) and is named by
    the binary cargo named in the same place of its order. A job that runs one
    test binary gives it, for a run with no cargo line. An integration binary
    is named as nextest names it, `<package>::<binary>`, when the job gives its
    `package`."""

    def __init__(self, binary: str | None = None, package: str | None = None) -> None:
        self._lock = threading.Lock()
        self._package = package
        self._given = binary or "?"
        #: The binaries cargo named, in the order it ran them.
        self._named: list[str] = []
        #: How many binaries libtest has started.
        self._started = 0
        #: `(binary or start index, test) -> (seconds, status)`.
        self._results: dict[tuple[str | int, str], tuple[float, str]] = {}

    def feed(self, line: str) -> None:
        line = ANSI.sub("", line)
        parsed = parse_status_line(line)
        if parsed is not None:
            binary, test, seconds, status = parsed
            with self._lock:
                self._results[(binary, test)] = (seconds, status)
            return
        running = RUNNING_LINE.match(line)
        if running:
            stem = running.group("stem")
            integration = not running.group("kind") and self._package
            with self._lock:
                self._named.append(f"{self._package}::{stem}" if integration else stem)
            return
        if STARTED_LINE.match(line):
            with self._lock:
                self._started += 1
            return
        result = LIBTEST_LINE.match(line)
        if result and result.group("status") in LIBTEST_STATUS:
            with self._lock:
                # With no `running` line yet, the binary is the last one named.
                where: str | int = (self._started - 1 if self._started
                                    else (self._named[-1] if self._named else self._given))
                self._results[(where, result.group("test"))] = (
                    float(result.group("seconds")), LIBTEST_STATUS[result.group("status")])

    @property
    def tests(self) -> dict[tuple[str, str], tuple[float, str]]:
        """`(binary, test) -> (seconds, status)`. A retried test keeps its last result."""
        with self._lock:
            def name(where: str | int) -> str:
                if isinstance(where, str):
                    return where
                return self._named[where] if where < len(self._named) else self._given
            return {(name(where), test): value for (where, test), value in self._results.items()}

    def __len__(self) -> int:
        return len(self._results)


def summarize(job: str, tests: dict[tuple[str, str], tuple[float, str]]) -> list[dict]:
    """One entry for each binary of one job: its count, failures, total time,
    each module's count and time, and each slow test's time."""
    binaries: dict[str, dict] = {}
    for (binary, test), (seconds, status) in sorted(tests.items()):
        entry = binaries.setdefault(binary, {
            "job": job, "binary": binary, "count": 0, "failed": 0, "seconds": 0.0,
            "modules": {}, "slow": {},
        })
        entry["count"] += 1
        entry["seconds"] += seconds
        if status not in ("PASS", "FLAKY"):
            entry["failed"] += 1
        module = entry["modules"].setdefault(module_of(test), [0, 0.0])
        module[0] += 1
        module[1] += seconds
        if seconds >= SLOW_SECONDS:
            entry["slow"][test] = round(seconds, 3)
    for entry in binaries.values():
        entry["seconds"] = round(entry["seconds"], 3)
        entry["modules"] = {name: [count, round(seconds, 3)] for name, (count, seconds) in sorted(entry["modules"].items())}
    return list(binaries.values())


def row(envelope: dict, lane: str, filtered: bool, threads: int | None,
        jobs: list[tuple[str, dict[tuple[str, str], tuple[float, str]]]]) -> dict | None:
    """The ledger row of one run, or `None` when no job recorded a test."""
    binaries = [entry for job, tests in jobs if tests for entry in summarize(job, tests)]
    if not binaries:
        return None
    return {
        **envelope,
        "kind": "tests",
        "lane": lane,
        #: A filtered run can leave out tests of a binary, so its counts are
        #: not the binary's size. The report compares unfiltered rows only,
        #: unless it is told otherwise.
        "filtered": filtered,
        "threads": threads,
        "slow_seconds": SLOW_SECONDS,
        "binaries": binaries,
    }


def append(ledger: Path, entry: dict) -> None:
    with ledger.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(entry, sort_keys=True) + "\n")


def read(ledger: Path) -> list[dict]:
    """Every row, oldest first. A line that does not parse is skipped: one
    damaged row must not hide the others."""
    rows = []
    if not ledger.exists():
        return rows
    for line in ledger.read_text(encoding="utf-8").splitlines():
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if entry.get("kind") == "tests":
            rows.append(entry)
    return rows


def last_full_row(ledger: Path) -> dict | None:
    """The newest row the full gate recorded unfiltered; None without one. A
    filtered run is not the size of the suite."""
    rows = [row for row in read(ledger) if not row.get("filtered") and row.get("lane") == "full gate"]
    return rows[-1] if rows else None
