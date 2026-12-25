#!/usr/bin/env python3
"""Load each room of Ambition once, with no picture, and list the ones that stop the game.

    cargo build -p ambition_app_tools --features game --bin headless
    python3 scripts/measure/load_every_room.py [ROOM ...] [--jobs 3]

Use it after the maps and the content move apart (a merge, a submodule update): a
map can name something that the content does not have, and the game then stops
when a player goes into the room. About 25 minutes for all rooms with 3 jobs.
A stretch of a joined room (`frontier_belt_*`) has no room of its own: it is skipped.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
WORLDS = REPO / "game/ambition_map_assets/ambition_content/worlds"
TICKS = "90"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("rooms", nargs="*")
    parser.add_argument("--jobs", type=int, default=3)
    args = parser.parse_args()
    rooms = args.rooms or [level["identifier"] for world in sorted(WORLDS.glob("*.ldtk"))
                           for level in json.loads(world.read_text())["levels"]]
    app = REPO / "game/ambition_app"
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True, cwd=REPO).strip()
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(app), LD_LIBRARY_PATH=f"{sysroot}/lib:{REPO}/target/debug/deps")

    def load(room: str) -> tuple[str, str]:
        command = ["nice", str(REPO / "target/debug/headless"), TICKS, "--bench", "--start-room", room]
        try:
            run = subprocess.run(command, cwd=app, env=env, capture_output=True, text=True, errors="replace", timeout=300)
        except subprocess.TimeoutExpired:
            return room, "no answer in 300 s"
        if run.returncode == 0:
            return room, ""
        if "did not match any room" in run.stderr:
            return room, "skipped"
        why = re.search(r"panicked at .*?\n.*?\n", run.stderr)
        return room, why.group(0).strip() if why else run.stderr[-300:]

    failed = skipped = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for room, why in pool.map(load, rooms):
            skipped += why == "skipped"
            if why and why != "skipped":
                failed += 1
                print(f"{room}: {why}", flush=True)
    print(f"{len(rooms)} rooms, {failed} failed, {skipped} not a room of this game")
    return int(failed > 0)


if __name__ == "__main__":
    raise SystemExit(main())
