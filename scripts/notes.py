#!/usr/bin/env python3
"""Find and update notes from the room editor."""

import argparse
import json
from pathlib import Path
import shlex
import sys

import yaml

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools/ambition_editor"))
from asset_index import notes


def show(note):
    print(yaml.safe_dump(note, sort_keys=False, allow_unicode=True), end="")
    if "asset" in note:
        return
    room = note["room"]
    quality = note.get("quality") or "medium"
    print(shlex.join(["cargo", "run", "-p", "ambition_app", "--", "--start-room", room]))
    camera = note.get("camera") or {}
    point = camera.get("center") or note.get("point")
    if not point:
        x, y, width, height = note["rect"]
        point = [x + width / 2, y + height / 2]
    args = ["env", f"AMBITION_QUALITY_PROFILE={quality}", "target/debug/capture_scene", room,
            f"{point[0]},{point[1]}", f"untracked/notes/{note['id']}-check.png",
            camera.get("resolution") or "1280x720", "--at-tick", "28"]
    if camera.get("zoom"):
        args.extend(["--camera-zoom", camera["zoom"]])
    player = note.get("player") or {}
    if player.get("character"):
        args.extend(["--character", player["character"]])
    hour = (note.get("clock") or {}).get("hour")
    if hour is not None:
        args.extend(["--hour", hour])
    weather = note.get("weather")
    if isinstance(weather, dict) and weather.get("preset"):
        args.extend(["--weather", weather["preset"]])
    for flag in note.get("flags") or []:
        args.extend(["--save-flag", flag])
    pos = player.get("position")
    if pos:
        args.extend(["--player-at", f"{pos[0]},{pos[1]}@1"])
    print(shlex.join(map(str, args)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    tasks = parser.add_subparsers(dest="action", required=True)
    listing = tasks.add_parser("list")
    listing.add_argument("--room")
    listing.add_argument("--json", action="store_true")
    tasks.add_parser("show").add_argument("id")
    close = tasks.add_parser("close")
    close.add_argument("id")
    why = close.add_mutually_exclusive_group(required=True)
    why.add_argument("--commit")
    why.add_argument("--decline", metavar="REASON")
    tasks.add_parser("save", help="Read a note as JSON from standard input.")
    args = parser.parse_args()
    try:
        if args.action == "save":
            print(json.dumps({"saved": notes.save(ROOT, json.load(sys.stdin))}))
        elif args.action == "list":
            rows = notes.opened(ROOT, args.room)
            if args.json:
                print(json.dumps({"notes": rows}))
                return
            room = None
            for note in rows:
                if room != note["room"]:
                    room = note["room"]
                    print(room)
                print(" ", note["id"], note.get("tag") or "", note["text"].splitlines()[0])
            if not rows:
                print("No open notes.")
        elif args.action == "show":
            show(notes.read(ROOT, args.id))
        else:
            row = notes.save(ROOT, dict(id=args.id, state="fixed" if args.commit else "declined",
                                        fixed_by=args.commit, reason=args.decline))
            print(row["id"], row["state"])
    except (ValueError, OSError, TypeError, KeyError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
