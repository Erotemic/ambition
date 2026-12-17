#!/usr/bin/env python3
"""Run a hosted world's host and guest as two headless processes over UDP.

The binary is the visible game with the `hosted_world` feature, stepped with
no window (`--headless-ticks`). Each case boots a host in one room and a guest
in another room or the same room, links them over loopback, and reads both
logs. A case fails when:

* either process panics or exits with an error;
* either App holds two bodies on one seat (`control invariant`);
* the guest cannot build or plan a body the host sent;
* the guest never gets a seat, or holds no body rows;
* a case that expects the guest to build bodies from the host's spawn rows
  reports none built (the split-room cases: the guest does not hold the host's
  room, so the bodies there reach it only as rows).

The owner is `docs/planning/engine/hosted-world-networking-experiment.md`.

Usage::

    python3 scripts/checks/check_hosted_world_link.py --build
    python3 scripts/checks/check_hosted_world_link.py --case inn-split
    python3 scripts/checks/check_hosted_world_link.py --host-room switch_lab --guest-room switch_lab
"""

from __future__ import annotations

import argparse
import os
import re
import socket
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
BINARY = REPO / "target" / "debug" / "ambition_game_bin"
BUILD = ["cargo", "build", "-p", "ambition_app", "--features", "hosted_world", "--bin", "ambition_game_bin"]

HUB = "central_hub_complex"
INN = "frontier_lie_down_inn"


@dataclass(frozen=True)
class Case:
    name: str
    host_room: str
    guest_room: str
    predicts: bool = False
    # The guest must build at least one body from the host's spawn rows.
    builds_rows: bool = False


CASES = [
    # The inn holds a placed townsperson with no authored locomotion (its
    # innkeeper). A guest in the hub gets the inn's bodies as spawn rows.
    Case("inn-split", INN, HUB, builds_rows=True),
    Case("inn-same", INN, INN),
    Case("inn-same-predicts", INN, INN, predicts=True),
    Case("hub-same", HUB, HUB),
]

FAULTS = [
    (re.compile(r"panicked at"), "a panic"),
    (re.compile(r"control invariant:"), "two bodies on one seat"),
    (re.compile(r"could not build the host's spawn rows"), "a spawn row the guest could not build"),
    (re.compile(r"could not plan the authored placement"), "a placement the guest could not plan"),
    (re.compile(r"the link did not open"), "a link that did not open"),
]

GUEST_REPORT = re.compile(
    r"guest at seat Some\((\d+)\), simulation (\w+), (\d+) body row\(s\) held, (\d+) built from spawn rows"
)


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_for(log: Path, needle: str, process: subprocess.Popen, seconds: float) -> bool:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if needle in log.read_text(errors="replace"):
            return True
        if process.poll() is not None:
            return False
        time.sleep(0.5)
    return False


def faults_in(text: str) -> list[str]:
    found = []
    for pattern, what in FAULTS:
        line = next((line for line in text.splitlines() if pattern.search(line)), None)
        if line is not None:
            found.append(f"{what}: {line.strip()[:240]}")
    return found


def run_case(case: Case, binary: Path, ticks: int, timeout: float, logs: Path) -> list[str]:
    port = free_port()
    host_log = logs / f"{case.name}.host.log"
    guest_log = logs / f"{case.name}.guest.log"
    env = dict(os.environ)
    with host_log.open("w") as host_out, guest_log.open("w") as guest_out:
        # The host outlives the guest: it is stopped once the guest is done.
        host = subprocess.Popen(
            [str(binary), "--headless-ticks", str(ticks * 1000), "--host-world", str(port)],
            env={**env, "AMBITION_HEADLESS_GAMEPLAY_ROOM": case.host_room},
            stdout=host_out,
            stderr=subprocess.STDOUT,
        )
        try:
            if not wait_for(host_log, "hosting on", host, timeout):
                return [f"the host never opened its socket (see {host_log})"] + faults_in(host_log.read_text(errors="replace"))
            command = [str(binary), "--headless-ticks", str(ticks), "--join-world", f"127.0.0.1:{port}"]
            if case.predicts:
                command.append("--predict-own-body")
            guest = subprocess.Popen(
                command,
                env={**env, "AMBITION_HEADLESS_GAMEPLAY_ROOM": case.guest_room},
                stdout=guest_out,
                stderr=subprocess.STDOUT,
            )
            try:
                guest_code = guest.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                guest.kill()
                guest.wait()
                guest_code = None
            host_code = host.poll()
        finally:
            if host.poll() is None:
                host.terminate()
                try:
                    host.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    host.kill()
                    host.wait()

    host_text = host_log.read_text(errors="replace")
    guest_text = guest_log.read_text(errors="replace")
    problems = [f"host: {fault}" for fault in faults_in(host_text)]
    problems += [f"guest: {fault}" for fault in faults_in(guest_text)]
    if guest_code is None:
        problems.append(f"the guest did not finish {ticks} ticks in {timeout:.0f} s")
    elif guest_code != 0:
        problems.append(f"the guest exited with {guest_code}")
    if host_code is not None:
        problems.append(f"the host exited before its guest was done, with {host_code}")
    reports = [match.groups() for match in GUEST_REPORT.finditer(guest_text)]
    if not reports:
        problems.append("the guest never reported a seat")
    else:
        seat, simulation, held, built = reports[-1]
        expected = "awake" if case.predicts else "asleep"
        if simulation != expected:
            problems.append(f"the guest's simulation is {simulation}, not {expected}")
        if int(held) == 0:
            problems.append("the guest holds no body rows")
        if case.builds_rows and int(built) == 0:
            problems.append("the guest built no body from a spawn row, so the case did not reach the road it is for")
        print(f"  guest seat {seat}, {simulation}, {held} body rows, {built} built from spawn rows")
    if "guests at seats [1" not in host_text:
        problems.append("the host never reported its guest at a seat")
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--build", action="store_true", help="build the binary with the `hosted_world` feature first")
    parser.add_argument("--binary", type=Path, default=BINARY)
    parser.add_argument("--case", action="append", choices=[case.name for case in CASES], help="run only these cases")
    parser.add_argument("--host-room", help="a custom case: the host's room")
    parser.add_argument("--guest-room", help="a custom case: the guest's room (default: the host's)")
    parser.add_argument("--predicts", action="store_true", help="the custom case's guest predicts its own body")
    parser.add_argument("--ticks", type=int, default=1500, help="the guest's ticks (default 1500)")
    parser.add_argument("--timeout", type=float, default=300.0, help="seconds for each process to boot or finish")
    parser.add_argument("--logs", type=Path, help="keep the logs here (default: a temporary directory)")
    args = parser.parse_args()

    if args.build:
        subprocess.run(BUILD, cwd=REPO, check=True)
    if not args.binary.exists():
        print(f"no binary at {args.binary}; run with --build", file=sys.stderr)
        return 2

    if args.host_room:
        cases = [Case("custom", args.host_room, args.guest_room or args.host_room, args.predicts)]
    else:
        cases = [case for case in CASES if not args.case or case.name in args.case]

    logs = args.logs or Path(tempfile.mkdtemp(prefix="hosted_world_link."))
    logs.mkdir(parents=True, exist_ok=True)
    failed = 0
    for case in cases:
        print(f"{case.name}: host in {case.host_room}, guest in {case.guest_room}"
              + (", predicting" if case.predicts else ""), flush=True)
        problems = run_case(case, args.binary, args.ticks, args.timeout, logs)
        if problems:
            failed += 1
            for problem in problems:
                print(f"  FAIL {problem}")
        else:
            print("  ok")
    print(f"{len(cases) - failed}/{len(cases)} cases passed; logs in {logs}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
