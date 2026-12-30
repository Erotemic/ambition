"""Film a scenario with `capture_scene`, for the checks that measure pictures.

A check states its cases and its measure. This module has the parts that each
of them needs: the command-line arguments, the binary, a fresh folder, one
film, and the report.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Callable, Sequence

REPO = Path(__file__).resolve().parent.parent.parent
CAPTURE = Path(os.environ.get("CARGO_TARGET_DIR", REPO / "target")) / "debug" / "capture_scene"
BUILD = ["cargo", "build", "-j", "6", "-p", "ambition_app_tools", "--features", "game", "--bin", "capture_scene"]


def arguments(parser: argparse.ArgumentParser, *, name: str, cases: Sequence, tiers: Sequence[str], jobs: int) -> None:
    """The arguments of every film check. `name` is its folder below `target/`."""
    parser.add_argument("--tiers", default=",".join(tiers))
    parser.add_argument("--cases", default=",".join(case.name for case in cases))
    parser.add_argument("--out", default=str(REPO / "target" / name))
    parser.add_argument("--jobs", type=int, default=jobs, help="cases run at once; each runs two renders or more")
    parser.add_argument("--build", action="store_true", help="build capture_scene first")
    parser.add_argument("--renderer", default="perspective", choices=("perspective", "orthographic", "side-on", "plane"),
                        help="the gameplay view the films are drawn in")


def ready(args: argparse.Namespace) -> int:
    """Build the binary when asked. Not 0: the check cannot run, and why is printed."""
    if args.build:
        code = subprocess.run(BUILD, cwd=REPO).returncode
        if code != 0:
            return code
    if not CAPTURE.exists():
        print(f"{CAPTURE} is missing: {' '.join(BUILD)}", file=sys.stderr)
        return 2
    return 0


def fresh(folder: Path) -> Path:
    """An empty `folder`. ⛔ A shot or a record that an earlier, longer run left
    would be read as this run's."""
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    return folder


def film(
    room: str, focus: tuple[float, float], shot: Path, size: tuple[int, int], options: Sequence[str],
    *, log: Path, tier: str, renderer: str, rust_log: str | None = None, timeout: int = 3600,
) -> int:
    """Run `capture_scene`, under `xvfb-run` when there is no display. Its exit code."""
    cmd = [
        str(CAPTURE), room, f"{focus[0]},{focus[1]}", str(shot), f"{size[0]}x{size[1]}",
        *options, "--renderer", renderer,
    ]
    if not os.environ.get("DISPLAY") and shutil.which("xvfb-run"):
        cmd = ["xvfb-run", "-a", *cmd]
    env = dict(os.environ, AMBITION_QUALITY_PROFILE=tier)
    if rust_log is not None:
        env["RUST_LOG"] = rust_log
    with open(log, "w") as out:
        return subprocess.run(cmd, env=env, stdout=out, stderr=subprocess.STDOUT, timeout=timeout).returncode


def shots(log: Path) -> dict[int, int]:
    """The shot number of each sim tick that the film at `log` drew."""
    return {int(tick): int(shot) for shot, tick in
            re.findall(r"capture_scene: shot (\d+) at sim tick (\d+)", log.read_text(errors="replace"))}


def run(args: argparse.Namespace, cases: Sequence, run_case: Callable, *, most_jobs: int) -> list[dict]:
    """`run_case(case, tier, out)` for each case and tier asked for. Writes `report.json`."""
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    wanted = set(args.cases.split(","))
    jobs = [(case, tier) for case in cases if case.name in wanted for tier in args.tiers.split(",")]
    with ThreadPoolExecutor(max_workers=max(1, min(args.jobs, most_jobs))) as pool:
        results = list(pool.map(lambda job: run_case(job[0], job[1], out), jobs))
    (out / "report.json").write_text(json.dumps(results, indent=2))
    return results
