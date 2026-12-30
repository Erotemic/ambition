"""Room and art notes for the editor, inspector and command line."""

from datetime import datetime, timezone
import math
from pathlib import Path
import re
import subprocess
import sys
from tempfile import NamedTemporaryFile

import yaml

TAGS = ("looks_wrong", "place", "size", "depth", "motion", "words", "idea", "mara_town")
DIRECTORY = Path("docs/planning/notes")


def _revision(repo):
    if not (repo / ".git").exists():
        return None
    result = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def _pin(repo, commit):
    if isinstance(commit, str) and re.fullmatch(r"[a-f0-9]{7,40}", commit) and (repo / ".git").exists():
        line = subprocess.run(["git", "ls-tree", commit, "game/ambition_map_assets"],
                              cwd=repo, capture_output=True, text=True).stdout.split()
        if len(line) >= 3:
            return line[2]
    return _revision(repo / "game/ambition_map_assets")


def _owners(repo, note):
    """Use the room editor's routes. An area can contain several levels."""
    tool = repo / "tools/ambition_ldtk_tools"
    if not tool.is_dir() or "asset" in note:
        return
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools import areas, room_model, room_owners
    path = areas.world_of(note["room"])
    project = room_model.project(path)
    note["world"] = path.stem
    table = room_owners._rows_of_table()
    reach = room_owners._recipe_reach(table)
    routes = {}
    for level in areas.levels_in(project, note["room"]):
        rows = room_owners.owners(path, level, table, reach, project)
        by_id = {r.object.split()[-1]: r for r in rows if r.kind in ("card", "entity")}
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances") or []:
                fields = {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}
                iid = entity.get("iid")
                row = by_id.get(iid) or by_id.get(fields.get("id")) or rows[0]
                for key in (iid, fields.get("id"), fields.get("name")):
                    if key:
                        routes[key] = (row, fields)
        for key, row in by_id.items():
            routes.setdefault(key, (row, {}))
    for thing in note["things"]:
        if thing.get("id") in routes:
            row, fields = routes[thing["id"]]
            thing.update(owner=row.owner, edit=row.edit)
            if row.issue:
                thing["issue"] = row.issue
            for name in ("character", "character_id", "kind", "picture"):
                if fields.get(name):
                    thing["source_" + name] = fields[name]


def _room(name):
    if not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9_-]+", name):
        raise ValueError("Select a room or an asset.")
    return name


def read(repo, key):
    if not isinstance(key, str) or not re.fullmatch(r"\d{4}-\d\d-\d\d-[A-Za-z0-9_-]+-\d+", key):
        raise ValueError("Invalid note id.")
    try:
        note = yaml.safe_load((repo / DIRECTORY / f"{key}.yaml").read_text(encoding="utf8"))
    except yaml.YAMLError as exc:
        raise ValueError(f"Cannot read note {key}: {exc}") from exc
    if not isinstance(note, dict) or note.get("id") != key:
        raise ValueError(f"Check the id in {key}.yaml.")
    return note


def opened(repo, room=None):
    pattern = f"*-{_room(room)}-*.yaml" if room else "*.yaml"
    rows = (read(repo, p.stem) for p in (repo / DIRECTORY).glob(pattern))
    return sorted((n for n in rows if n["state"] == "open" and (not room or n["room"] == room)),
                  key=lambda n: (n["room"], n["at"], n["id"]))


def _write(repo, note, *, create=False):
    directory = repo / DIRECTORY
    directory.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(mode="w", encoding="utf8", dir=directory, delete=False) as stream:
        tmp = Path(stream.name)
        try:
            yaml.safe_dump(note, stream, sort_keys=False, allow_unicode=True, width=100)
            stream.close()
            path = directory / (note["id"] + ".yaml")
            if create:
                path.hardlink_to(tmp)
            else:
                tmp.replace(path)
        finally:
            tmp.unlink(missing_ok=True)
    return note


def save(repo, data):
    """Only an open note can change. Keep the original view on edits."""
    if "id" in data:
        note = read(repo, data["id"])
        if note["state"] != "open":
            raise ValueError("This note is already closed.")
        state = data.get("state", "open")
        if state == "fixed":
            commit = data.get("fixed_by", "")
            if not re.fullmatch("[0-9a-fA-F]{7,40}", commit):
                raise ValueError("Give the commit that fixed the problem.")
            note["fixed_by"] = commit
        elif state == "declined":
            reason = data.get("reason", "").strip()
            if not reason:
                raise ValueError("Give a reason to decline the note.")
            note["reason"] = reason
        elif state != "open":
            raise ValueError("Unknown note state.")
        note["state"] = state
    else:
        room = _room(data.get("room"))
        now = datetime.now(timezone.utc)
        commit = data.get("commit") or _revision(repo)
        note = dict(at=now.isoformat(timespec="seconds"), room=room, state="open",
                    commit=commit,
                    map_pin=data.get("map_pin") or _pin(repo, commit))
        for field in ("world", "point", "rect", "things", "player", "camera", "quality", "clock",
                      "weather", "flags", "dialogue", "pictures", "asset"):
            if field in data:
                note[field] = data[field]
        if not note.get("asset"):
            coords = note.get("rect", note.get("point"))
            if not isinstance(coords, list) or len(coords) != (4 if "rect" in note else 2) or not all(
                isinstance(x, (float, int)) and math.isfinite(x) for x in coords
            ):
                raise ValueError("Give a point or a rectangle in room pixels.")
        note.setdefault("things", [])
        note.setdefault("pictures", [])
        if not isinstance(note["things"], list) or not all(isinstance(t, dict) for t in note["things"]):
            raise ValueError("Each thing must be an object.")
        try:
            _owners(repo, note)
        except (ImportError, OSError, SystemExit, ValueError, KeyError) as exc:
            note["owner_issue"] = str(exc)
    text = data.get("text", note.get("text", ""))
    if not isinstance(text, str) or not text.strip():
        raise ValueError("Write a note first.")
    note["text"] = text.strip()
    tag = data.get("tag", note.get("tag"))
    if tag and tag not in TAGS:
        raise ValueError("Unknown note tag.")
    note["tag"] = tag or None
    if "id" in data:
        return _write(repo, note)
    prefix = f"{now.date()}-{room}-"
    numbers = [int(p.stem[len(prefix):]) for p in (repo / DIRECTORY).glob(prefix + "*.yaml")
               if p.stem[len(prefix):].isdigit()]
    index = max(numbers, default=0) + 1
    while True:
        note["id"] = prefix + str(index)
        if data.get("capture"):
            note["pictures"] = [f"untracked/notes/{prefix}{index}-{suffix}.png" for suffix in ("view", "outline")]
        try:
            return _write(repo, note, create=True)
        except FileExistsError:
            index += 1
