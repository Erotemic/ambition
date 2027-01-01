"""Find where the places of a resident's day are, and name those that are nowhere.

The game looks for a place in the room that the body is in
(`ambition_platformer2d_actor::body::place::place_named`). This is the same
search over the maps, so that an author sees a stop that does not exist before
the resident stands still for an hour.
"""
from __future__ import annotations

import json
from pathlib import Path

#: The prefix of a place that is a body (`body/follow.rs`).
FOLLOW = "follow:"
_index: dict[Path, tuple[tuple, dict]] = {}


def _fields(entity):
    return {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}


def _level(level):
    marks, names, people, doors = set(), {level["identifier"]}, set(), []
    for layer in level.get("layerInstances") or []:
        for entity in layer.get("entityInstances") or []:
            f = _fields(entity)
            if entity["__identifier"] == "DebugLabel":
                marks.add(f.get("name"))
            names.update(value for value in (f.get("name"), f.get("id"), entity["iid"]) if isinstance(value, str))
            if f.get("character_id"):
                people.add(f["character_id"])
            if entity["__identifier"] == "LoadingZone" and f.get("target_room"):
                doors.append(f["target_room"])
    return dict(marks=marks - {None, ""}, names=names, people=people, doors=doors)


def rooms(repo: Path) -> dict[str, dict]:
    """Each room of the maps: its marks, its names, who starts there, and where its doors go."""
    out = {}
    for path in sorted((repo / "game/ambition_map_assets").rglob("*.ldtk")):
        if "backup" in str(path.relative_to(repo)):
            continue
        st = path.stat()
        version = (st.st_mtime_ns, st.st_size)
        if _index.get(path, (None,))[0] != version:
            _index[path] = version, {lv["identifier"]: _level(lv) for lv in json.loads(path.read_bytes())["levels"]}
        out.update(_index[path][1])
    return out


def where(maps: dict, place: str) -> list[str]:
    """The rooms that have `place`. A body to follow is in every room."""
    if place.startswith(FOLLOW):
        return list(maps)
    if place.startswith("@"):
        return sorted(room for room, has in maps.items() if place[1:] in has["marks"])
    if ":" in place:
        room, place = place.split(":", 1)
        return [room] if room in maps and place.removeprefix("@") in maps[room]["names"] else []
    return sorted(room for room, has in maps.items() if place in has["names"])


def _uses(value, out):
    """The roles (`$stage`) that a schedule sends its resident to."""
    if isinstance(value, str) and value.startswith("$"):
        out.add(value[1:])
    elif isinstance(value, dict):
        for part in value.values():
            _uses(part, out)
    elif isinstance(value, list):
        for part in value:
            _uses(part, out)
    return out


def _resolve(book: dict, place: str, seen=()) -> str:
    """A place of the book is where its `arrival` is, and `$who.role` is the place of another resident."""
    if place in seen:
        return place
    seen = (*seen, place)
    if place.startswith("$") and "." in place:
        who, role = place[1:].split(".", 1)
        other = book["lives"].get(who, {}).get("places", {}).get(role)
        return _resolve(book, other, seen) if other else place
    row = book["places"].get(place)
    return _resolve(book, row["arrival"], seen) if isinstance(row, dict) and row.get("arrival") else place


def check(repo: Path, person: str, book: dict) -> dict:
    """Where each place is, and what is wrong with the day."""
    life = book["lives"][person]
    places, schedule = life.get("places", {}), book["schedules"].get(life["domain"])
    maps = rooms(repo)
    home = sorted(room for room, has in maps.items() if person in has["people"])
    found, wrong = {}, []
    for role, place in places.items():
        at = _resolve(book, place)
        found[role] = where(maps, at)
        if not found[role]:
            wrong.append(f"{role}: no room has the place {place!r}" + (f", which is at {at!r}" if at != place else ""))
    for role in sorted(_uses(schedule, set()) - set(places)):
        wrong.append(f"{role}: the schedule goes there, and this resident has no such place")
    if not home:
        wrong.append("No room has this resident in it")
    return dict(home=home, places=found, wrong=wrong)
