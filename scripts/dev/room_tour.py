#!/usr/bin/env python3
"""Photograph rooms in the running game: what each one looks like, as played.

    python3 scripts/dev/room_tour.py intro_hobford hobford_plough      # these rooms
    python3 scripts/dev/room_tour.py --prefix intro_ --world fantasy     # every intro room
    python3 scripts/dev/room_tour.py --launch --prefix intro_ --world fantasy

Each room gets two pictures: where the player arrives, and the whole room
through the developer overview camera (`--overview` scale, default: the room
over the view, with a margin). They go to `.agent/room_tour/<time>/`, with an
`index.html` that shows them side by side.

The game must be a development build started from this checkout (it reads
`.agent/game_requests/`, or `AMBITION_DEV_REQUESTS`). `--launch` starts one
in a private virtual display (Xvfb) with its own request directory, so a game
someone is playing is not moved; it uses `target/release/ambition_game_bin`
(or `--binary`) at `--quality` (default `high`: art is judged at high).
"""
from __future__ import annotations

import argparse
import html
import json
import os
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
VIEW = (640.0, 360.0)  # the ordinary gameplay view, room units (approximate)


def rooms_of(world: str, prefix: str) -> list[tuple[str, tuple[int, int]]]:
    path = REPO / "game" / "ambition_content" / "assets" / "worlds" / f"{world}.ldtk"
    data = json.loads(path.read_text())
    levels = data.get("levels") or [lv for w in data.get("worlds") or [] for lv in w.get("levels") or []]
    return [(lv["identifier"], (lv["pxWid"], lv["pxHei"])) for lv in levels if lv["identifier"].startswith(prefix)]


def size_of(room: str) -> tuple[int, int] | None:
    for path in (REPO / "game" / "ambition_content" / "assets" / "worlds").glob("*.ldtk"):
        try:
            data = json.loads(path.read_text())
        except (OSError, ValueError):
            continue
        for lv in data.get("levels") or []:
            if lv["identifier"] == room:
                return lv["pxWid"], lv["pxHei"]
    return None


def ask(requests: Path, room: str, shot: Path, overview: float | None, timeout: float) -> str:
    """One goto request; the game's final state for it."""
    rid = f"tour-{time.time_ns()}"
    body = {"id": rid, "room": room, "screenshot": str(shot)}
    if overview:
        body["overview"] = overview
    staged = requests / ".goto_room.json.tmp"
    staged.write_text(json.dumps(body))
    staged.replace(requests / "goto_room.json")
    status = requests / "goto_room.status.json"
    deadline = time.time() + timeout
    while time.time() < deadline:
        time.sleep(0.5)
        try:
            now = json.loads(status.read_text())
        except (OSError, ValueError):
            continue
        if now.get("id") != rid:
            continue
        if now.get("state") in ("photographed", "failed", "refused"):
            if now["state"] == "photographed":
                # The file is written a few frames after the status.
                for _ in range(40):
                    if shot.is_file() and shot.stat().st_size > 0:
                        break
                    time.sleep(0.25)
            return now["state"] + (f": {now.get('detail')}" if now.get("detail") and now["state"] != "photographed" else "")
    return "timed out"


def launch(binary: Path, requests: Path, quality: str, display: str, room: str) -> subprocess.Popen:
    if subprocess.run(["pgrep", "-f", f"Xvfb {display}"], capture_output=True).returncode != 0:
        subprocess.Popen(["Xvfb", display, "-screen", "0", "1600x900x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
    env = {**os.environ, "DISPLAY": display, "AMBITION_DEV_REQUESTS": str(requests), "AMBITION_QUALITY_PROFILE": quality}
    log = open(requests / "game.log", "w")
    # A room to start in: without one the game opens on its menu, with no
    # session to travel in.
    return subprocess.Popen([str(binary), "--start-room", room], cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("rooms", nargs="*")
    ap.add_argument("--world", default="fantasy")
    ap.add_argument("--prefix", help="every room of --world whose id starts with this")
    ap.add_argument("--overview", type=float, help="overview scale (default: fit the room)")
    ap.add_argument("--no-overview", action="store_true", help="only the arrival picture")
    ap.add_argument("--launch", action="store_true", help="start a private game under Xvfb")
    ap.add_argument("--binary", default=str(REPO / "target" / "release" / "ambition_game_bin"))
    ap.add_argument("--quality", default="high")
    ap.add_argument("--display", default=":97")
    ap.add_argument("--timeout", type=float, default=120.0)
    ap.add_argument("--out", help="output directory")
    args = ap.parse_args(argv)

    rooms = [(r, size_of(r)) for r in args.rooms]
    if args.prefix:
        rooms += rooms_of(args.world, args.prefix)
    if not rooms:
        ap.error("name rooms, or --prefix")
    out = Path(args.out) if args.out else REPO / ".agent" / "room_tour" / time.strftime("%Y%m%d-%H%M%S")
    out.mkdir(parents=True, exist_ok=True)
    game = None
    if args.launch:
        requests = out / "requests"
        requests.mkdir(exist_ok=True)
        game = launch(Path(args.binary), requests, args.quality, args.display, rooms[0][0])
        print(f"launched the game (log {requests / 'game.log'}); waiting for it to start…", flush=True)
        time.sleep(20)
    else:
        requests = Path(os.environ.get("AMBITION_DEV_REQUESTS", REPO / ".agent" / "game_requests"))
        requests.mkdir(parents=True, exist_ok=True)
    rows = []
    try:
        for room, size in rooms:
            shots = {}
            plans = [("arrival", None)]
            if not args.no_overview:
                fit = args.overview or (max(size[0] / VIEW[0], size[1] / VIEW[1]) * 1.15 if size else 4.0)
                plans.append(("overview", round(max(1.0, fit), 2)))
            for name, scale in plans:
                shot = out / f"{room}-{name}.png"
                state = ask(requests, room, shot, scale, args.timeout)
                shots[name] = (shot, state)
                print(f"{room} {name}: {state}", flush=True)
            rows.append((room, size, shots))
    finally:
        if game is not None:
            game.terminate()
    page = ["<!doctype html><meta charset=utf-8><title>Room tour</title><style>body{font:14px sans-serif;background:#222;color:#ddd}"
            "img{max-width:49%;vertical-align:top;margin:2px}h2{margin:1.2em 0 .3em}</style>"]
    for room, size, shots in rows:
        page.append(f"<h2>{html.escape(room)} <small>{size[0]}×{size[1]}</small></h2>" if size else f"<h2>{html.escape(room)}</h2>")
        for name, (shot, state) in shots.items():
            page.append(f'<img src="{html.escape(shot.name)}" title="{name}">' if state == "photographed" else f"<p>{name}: {html.escape(state)}</p>")
    (out / "index.html").write_text("\n".join(page))
    print(f"pictures: {out}/index.html")
    return 0 if all(s == "photographed" for _, _, shots in rows for _, s in shots.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
