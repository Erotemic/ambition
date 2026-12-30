#!/usr/bin/env python3
"""Profile many parts of the game in one unattended tour, and rank them.

One route shows the cost of one route. The tour plays short cases that use
different systems, each through `profile_desktop.sh`, and then prints one table
with the slowest case first. All cases use one build.

    scripts/measure/profile_tour.py                    # every case
    scripts/measure/profile_tour.py --only railway_road,castle_boss
    scripts/measure/profile_tour.py --list
    scripts/measure/profile_tour.py --report DIR...    # rank old bundles again
    # Compare the values of one environment setting in one build, in alternating runs:
    scripts/measure/profile_tour.py --only mary_o --compare AMBITION_QUALITY_PROFILE=high,potato

Do not use the computer while it runs, and keep the window visible.
"""

from __future__ import annotations

import argparse
import csv
import datetime
import os
import re
import statistics
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PROFILES = REPO / "dev/ambition_dev_measurements/profiles"
SUMMARIES = REPO / "dev/ambition_dev_measurements/summaries"
# After the session starts, art still arrives: that is loading, not play.
SETTLE_SECONDS = 6.0
# A second is a dip when its mean frame is this much longer than the case's median second.
DIP = 1.5


@dataclass(frozen=True)
class Case:
    name: str
    covers: str
    autoplay: str
    start_room: str | None = None
    boot_route: str | None = None


CASES = [
    Case("rooms", "hub, a crowded hall, jungle; many room changes", "ambition"),
    Case("railway_rails", "the largest room, along the rails", "railway", "frontier_siding_rail_station"),
    Case("railway_road", "the largest room, under the trains", "railway_road", "frontier_capital_lower_wards"),
    Case("portals", "portal views, then the hall", "portal_profile", "portal_lab"),
    Case("castle_boss", "a boss fight: AI, hits, shots, effects", "wolfenstein", "castle_godwin_throne"),
    Case("math_town", "a town street, standing still", "math_town", "math_town_street"),
    Case("smash_4p", "four CPU fighters", "smash_4p", boot_route="smash_select"),
    Case("mary_o", "the side-scroller demo", "mary_o", boot_route="mary_o_gameplay"),
]


def run_case(case: Case, tour: str, args: argparse.Namespace, extra: dict[str, str] | None = None, tag: str = "") -> Path | None:
    name = f"tour-{tour}-{case.name}{tag}"
    env = dict(os.environ, AMBITION_AUTOPLAY=case.autoplay)
    # An uncapped run needs X11: Wayland paces the window to the screen.
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("AMBITION_BOOT_ROUTE", None)
    if case.boot_route:
        env["AMBITION_BOOT_ROUTE"] = case.boot_route
    env.update(extra or {})
    command = [str(REPO / "scripts/measure/profile_desktop.sh"), "--autoplay", "--duration", str(args.seconds),
               "--uncapped", "--no-tracy", "--jobs", str(args.jobs), "--name", name]
    if case.start_room:
        command += ["--", "--", "--start-room", case.start_room]
    # The profiler adds a UTC time and then a counter if the name is in use.
    directory = re.compile(re.escape(f"desktop-{name}") + r"(?:-\d{8}T\d{6}Z(?:-\d+)?)?")

    def captures() -> set[Path]:
        return {p for p in PROFILES.glob("desktop-*") if directory.fullmatch(p.name) and p.is_dir()}

    before = captures()
    status = subprocess.run(command, cwd=REPO, env=env).returncode
    if status != 0:
        print(f"[tour] {case.name}: the profiler stopped with status {status}", file=sys.stderr)
        return None
    created = captures() - before
    if len(created) != 1:
        print(f"[tour] {name}: expected one new profile, found {len(created)}", file=sys.stderr)
        return None
    return created.pop()


def rows(bundle: Path, name: str) -> list[dict[str, str]]:
    path = bundle / name
    if not path.is_file():
        return []
    with path.open(newline="", errors="replace") as handle:
        return list(csv.DictReader(handle))


def crash(bundle: Path) -> str:
    """The message of the first panic in the game's log, or nothing."""
    path = bundle / "game-stderr-stamped.txt"
    if not path.is_file():
        return ""
    lines = path.read_text(errors="replace").splitlines()
    at = next((i for i, line in enumerate(lines) if "panicked at" in line), None)
    if at is None:
        return ""
    message = re.sub(r"^\[[^]]*\]\s*", "", lines[at + 1]) if at + 1 < len(lines) else ""
    return f"the game crashed: {message}"


@dataclass
class Result:
    name: str
    seconds: float = 0.0
    fps: float = 0.0
    p95: float = 0.0
    dips: float = 0.0
    freeze: float = 0.0
    phases: dict[str, float] = field(default_factory=dict)
    gpu: float = 0.0
    # For each frame: the main thread's wait for the render thread, and the render thread's own work.
    wait: float | None = None
    handover: float | None = None
    render: float | None = None
    main_room: str = "-"
    slow_room: str = "-"
    slow_fps: float = 0.0
    problem: str = ""

    @property
    def main_thread(self) -> float:
        return sum(ms for phase, ms in self.phases.items() if phase != "outside")

    @property
    def limit(self) -> str:
        """The larger of the two sides. A hint: the two overlap in a frame."""
        if not self.phases:
            return "?"
        if self.gpu > self.main_thread:
            return "graphics"
        phase = max((p for p in self.phases if p != "outside"), key=self.phases.__getitem__)
        return {"PreUpdate": "simulation", "PostUpdate": "layout and visibility"}.get(phase, phase)


def measure(bundle: Path) -> Result:
    found = re.search(r"tour-[0-9TZ]+-(\w+)", bundle.name)
    result = Result(found.group(1) if found else bundle.name)
    events = rows(bundle, "world_events.csv")
    start = next((float(e["wall_s"]) for e in events if e["kind"] == "session-start"), None)
    if start is None:
        result.problem = crash(bundle) or "no session started"
        return result
    start += SETTLE_SECONDS
    play = [r for r in rows(bundle, "frame_times.csv") if float(r["wall_s"]) >= start and int(r["frames"]) > 0]
    if not play:
        result.problem = "the capture ended before play"
        return result
    frames = sum(int(r["frames"]) for r in play)
    time_ms = sum(int(r["frames"]) * float(r["mean"]) for r in play)
    result.seconds = time_ms / 1000
    result.fps = 1000 * frames / time_ms
    result.p95 = sum(int(r["frames"]) * float(r["p95"]) for r in play) / frames
    result.freeze = max(float(r["max"]) for r in play)
    typical = statistics.median(float(r["mean"]) for r in play)
    slow = [r for r in play if float(r["mean"]) > DIP * typical]
    result.dips = sum(int(r["frames"]) * float(r["mean"]) for r in slow) / time_ms

    phases = [r for r in rows(bundle, "schedule_phases.csv") if float(r["wall_s"]) >= start]
    weight = sum(int(r["frames"]) for r in phases)
    if weight:
        names = [n for n in phases[0] if n not in ("wall_s", "t", "frames")]
        result.phases = {n: sum(int(r["frames"]) * float(r[n] or 0) for r in phases) / weight for n in names}

    handover = [r for r in rows(bundle, "render_handover.csv") if float(r["wall_s"]) >= start]
    drawn = sum(int(r["frames"]) for r in handover)
    if drawn:
        result.wait, result.handover, result.render = (
            sum(int(r["frames"]) * float(r[n]) for r in handover) / drawn for n in ("wait", "handover", "render"))

    passes: dict[str, list[float]] = {}
    for r in rows(bundle, "render_diagnostics.csv"):
        if r["path"].endswith("/elapsed_gpu") and float(r["wall_s"]) >= start:
            passes.setdefault(r["path"], []).append(float(r["value"]))
    # A pass that did not run in a sample has no row, so divide by the samples of the busiest pass.
    samples = max(map(len, passes.values()), default=0)
    result.gpu = sum(map(sum, passes.values())) / samples if samples else 0.0

    # The room of each second. The one with the lowest frame rate over at least 3 seconds.
    entered = [(float(e["wall_s"]), e["detail"].split()[0]) for e in events if e["kind"] in ("room-loaded", "room-materialized")]
    rooms: dict[str, list[tuple[int, float]]] = {}
    for r in play:
        room = next((name for at, name in reversed(entered) if at <= float(r["wall_s"])), "?")
        rooms.setdefault(room, []).append((int(r["frames"]), float(r["mean"])))
    rates = {room: 1000 * sum(n for n, _ in s) / sum(n * ms for n, ms in s) for room, s in rooms.items() if len(s) >= 3}
    result.main_room = max(rooms, key=lambda room: sum(n * ms for n, ms in rooms[room]))
    if rates:
        result.slow_room = min(rates, key=rates.__getitem__)
        result.slow_fps = rates[result.slow_room]
    return result


def report(bundles: list[Path]) -> str:
    results = [measure(bundle) for bundle in bundles]
    good = sorted((r for r in results if not r.problem), key=lambda r: r.fps)
    lines = [
        "| case | fps | p95 ms | time in dips | worst freeze ms | larger side | main thread ms | simulation | Update | PostUpdate | waits for render thread | render thread ms | graphics ms | most time in | slowest room |",
        "| --- | --: | --: | --: | --: | --- | --: | --: | --: | --: | --: | --: | --: | --- | --- |",
    ]
    for r in good:
        side = lambda ms: "-" if ms is None else f"{ms:.1f}"
        phase = lambda name: f"{r.phases.get(name, 0):.1f}"
        lines.append(
            f"| {r.name} | {r.fps:.0f} | {r.p95:.1f} | {r.dips:.0%} | {r.freeze:.0f} | {r.limit} | {r.main_thread:.1f} |"
            f" {phase('PreUpdate')} | {phase('Update')} | {phase('PostUpdate')} | {side(r.wait)} | {side(r.render)} | {r.gpu:.1f} | {r.main_room} | {r.slow_room} ({r.slow_fps:.0f} fps) |"
        )
    lines += [f"\nNot measured: {r.name}: {r.problem}." for r in results if r.problem]
    lines += [
        "",
        f"The first {SETTLE_SECONDS:.0f} s after the session starts are not counted. A dip is a second with a mean frame"
        f" {DIP} times that of the case's median second. `larger side` is a hint: graphics and the main thread overlap.",
        "",
    ]
    lines += [f"- {r.name}: `{b.name}`, {r.seconds:.0f} s of play" for r, b in zip(results, bundles)]
    return "\n".join(lines)


def compare(cases: list[Case], args: argparse.Namespace, tour: str) -> int:
    """Run each case with each value, in an order that turns round after each round,
    so a computer that gets warmer or slower does not favour one value."""
    setting, _, listed = args.compare.partition("=")
    values = listed.split(",")
    runs: dict[tuple[str, str], list[Result]] = {}
    try:
        for number in range(args.rounds):
            for case in cases:
                for value in values if number % 2 == 0 else values[::-1]:
                    print(f"\n[tour] round {number + 1} of {args.rounds}: {case.name}, {setting}={value}", flush=True)
                    bundle = run_case(case, tour, args, {setting: value}, f"-r{number + 1}-{value}")
                    result = measure(bundle) if bundle else Result(case.name, problem="no profile")
                    if result.problem:
                        print(f"[tour] {case.name}: {result.problem}", file=sys.stderr)
                        if not runs:
                            return 1
                        continue
                    runs.setdefault((case.name, value), []).append(result)
    except KeyboardInterrupt:
        print("\n[tour] stopped; the finished runs are compared below", file=sys.stderr)
    text = comparison(runs, setting, values)
    path = SUMMARIES / f"compare-{tour}.md"
    path.write_text(f"# {setting}, compared {tour}\n\n{text}\n")
    print(f"\n{text}\n\n[tour] saved: {path}")
    return 0


def comparison(runs: dict[tuple[str, str], list[Result]], setting: str, values: list[str]) -> str:
    lines = [f"| case | {setting} | frame ms, each run | mean | against `{values[0]}` | p95 ms | main thread ms | wait | handover | render |",
             "| --- | --- | --- | --: | --: | --: | --: | --: | --: | --: |"]
    mean = lambda numbers: statistics.mean(numbers) if numbers else float("nan")
    for name in dict.fromkeys(case for case, _ in runs):
        base = mean([1000 / r.fps for r in runs.get((name, values[0]), [])])
        for value in values:
            found = runs.get((name, value), [])
            if not found:
                continue
            frames = [1000 / r.fps for r in found]
            sides = " | ".join(f"{mean([getattr(r, n) for r in found if getattr(r, n) is not None]):.2f}" for n in ("wait", "handover", "render"))
            lines.append(f"| {name} | {value} | {', '.join(f'{ms:.2f}' for ms in frames)} | {mean(frames):.2f} | {mean(frames) / base - 1:+.1%} |"
                         f" {mean([r.p95 for r in found]):.1f} | {mean([r.main_thread for r in found]):.2f} | {sides} |")
    return "\n".join(lines + ["", "A difference counts only when the runs of one value do not overlap the runs of the other."])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", help="names of cases, with commas between them")
    parser.add_argument("--seconds", type=int, default=90, help="capture time of a case, loading included (default: 90)")
    parser.add_argument("--jobs", type=int, default=4, help="build jobs (default: 4)")
    parser.add_argument("--compare", metavar="NAME=A,B", help="run each case with each value of an environment setting, in turn")
    parser.add_argument("--rounds", type=int, default=3, help="rounds of --compare (default: 3)")
    parser.add_argument("--list", action="store_true", help="print the cases and stop")
    parser.add_argument("--report", nargs="+", type=Path, metavar="DIR", help="rank these bundles, run nothing")
    args = parser.parse_args()
    if args.list:
        for case in CASES:
            print(f"{case.name:15} {case.covers}")
        return 0
    if args.report:
        print(report(args.report))
        return 0
    cases = CASES
    if args.only:
        names = args.only.split(",")
        unknown = set(names) - {case.name for case in CASES}
        if unknown:
            parser.error(f"no such case: {', '.join(sorted(unknown))}")
        cases = [case for case in CASES if case.name in names]
    tour = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    if args.compare:
        if "=" not in args.compare or "," not in args.compare:
            parser.error("--compare takes NAME=A,B")
        return compare(cases, args, tour)
    bundles = []
    try:
        for number, case in enumerate(cases, 1):
            print(f"\n[tour] {number} of {len(cases)}: {case.name} ({case.covers})", flush=True)
            bundle = run_case(case, tour, args)
            if bundle is None and not bundles:
                print("[tour] the first case made no profile, so the tour stops", file=sys.stderr)
                return 1
            if bundle:
                problem = measure(bundle).problem
                if problem:
                    print(f"[tour] {case.name}: {problem}; see {bundle}/game-stderr-stamped.txt", file=sys.stderr)
                    if not bundles:
                        print("[tour] the first case did not reach play, so the tour stops", file=sys.stderr)
                        return 1
                bundles.append(bundle)
    except KeyboardInterrupt:
        print("\n[tour] stopped; the finished cases are ranked below", file=sys.stderr)
    if not bundles:
        return 1
    text = report(bundles)
    SUMMARIES.mkdir(parents=True, exist_ok=True)
    path = SUMMARIES / f"tour-{tour}.md"
    path.write_text(f"# Profile tour {tour}\n\n{text}\n")
    print(f"\n{text}\n\n[tour] saved: {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
