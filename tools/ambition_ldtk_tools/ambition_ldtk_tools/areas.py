"""A room that is made of several levels, for the room editors.

The game makes one room of each level with the same `activeArea`, and an
editor in the game knows only that room. `parts` finds its levels, and
`by_level` gives each operation of `dressing` to the level that owns its
subject, in the pixels of that level.

An entity whose middle is moved into another level of the room goes to that
level with its iid, so its ground and its generator are those of the place
where it stands. It keeps its level when a reference names it, or when a field
holds a place in the pixels of that level (a route). `CameraZone` states its
bounds in the pixels of the whole room, so those fields are not changed.
"""

from __future__ import annotations

import json
from pathlib import Path

from .ldtk.locate import display, world_files

#: Fields that hold places in the pixels of their own level.
LEVEL_PLACES = {"points", "route", "path", "loop_min_x", "loop_min_y", "box"}
ENTITY_OPS = {"copy_prop", "move_point", "add_point", "drop_point", "move_prop", "set_prop", "remove_prop", "move_exit"}


def _fields(instances) -> dict:
    return {f["__identifier"]: f.get("__value") for f in instances or []}


def area_of(level: dict) -> str:
    return str(_fields(level.get("fieldInstances")).get("activeArea") or "").strip() or level["identifier"]


def levels_in(project: dict, room: str) -> list[dict]:
    """The levels of `room`: those of its area, in the order that the game
    joins them, or the one level of that name."""
    levels = project.get("levels") or []
    return [lv for lv in levels if area_of(lv) == room] or [lv for lv in levels if lv["identifier"] == room]


#: Each world file as it was last read: its stamp, its levels, its areas.
_NAMES: dict[Path, tuple[tuple, set[str], set[str]]] = {}


def _names(path: Path) -> tuple[set[str], set[str]]:
    """The levels of a world and the areas that they make. A file is read
    again only when it changed: an editor asks for the world of a room on
    each request, and all the worlds together take half a second to read."""
    stat = path.stat()
    stamp = (stat.st_ino, stat.st_mtime_ns, stat.st_size)
    kept = _NAMES.get(path)
    if kept is None or kept[0] != stamp:
        levels = json.loads(path.read_text()).get("levels") or []
        kept = _NAMES[path] = (stamp, {lv["identifier"] for lv in levels}, {area_of(lv) for lv in levels})
    return kept[1], kept[2]


def world_of(room: str) -> Path:
    """The world file that holds `room`, a level or an area of levels."""
    worlds = world_files()
    hits = [path for path in worlds if room in _names(path)[0]]
    if len(hits) > 1:
        raise SystemExit(f"level {room!r} is in several worlds: {', '.join(display(path) for path in hits)}")
    if hits := hits or [path for path in worlds if room in _names(path)[1]]:
        return hits[0]
    raise SystemExit(f"no world under game/*/(assets|authoring)/worlds holds a room {room!r}; check the name")


def offsets(levels: list[dict]) -> list[tuple[int, int]]:
    """Where each level starts in the room."""
    left, top = min(lv["worldX"] for lv in levels), min(lv["worldY"] for lv in levels)
    return [(lv["worldX"] - left, lv["worldY"] - top) for lv in levels]


def _entities(level: dict) -> list[dict]:
    return [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []]


class _Room:
    def __init__(self, room: str, levels: list[dict], rows: list[dict]):
        self.room, self.levels, self.at = room, levels, offsets(levels)
        self.rows = {row["room"]: row for row in rows}
        self.out: list[tuple[str, dict]] = []

    def give(self, index: int, op: dict) -> None:
        self.out.append((self.levels[index]["identifier"], op))

    def level_at(self, x: float, y: float) -> int | None:
        for index, (level, (left, top)) in enumerate(zip(self.levels, self.at)):
            if left <= x < left + level["pxWid"] and top <= y < top + level["pxHei"]:
                return index
        return None

    def must_be_at(self, op: dict, x: float, y: float) -> int:
        index = self.level_at(x, y)
        if index is None:
            raise SystemExit(f"{op['op']}: ({x:.0f}, {y:.0f}) is in no level of {self.room}")
        return index

    def owner_of_entity(self, op: dict) -> tuple[int, dict, dict]:
        """The level, the operation with the iid, and the entity it names."""
        from .dressing import resolve_targets

        hits, why = [], ""
        for index, level in enumerate(self.levels):
            try:
                [named] = resolve_targets(level, [op])
            except SystemExit as error:
                why = why or str(error)
                continue
            entity = next(e for e in _entities(level) if e["iid"] == named["iid"])
            hits.append((index, named, entity))
        if len(hits) == 1:
            return hits[0]
        if hits:
            raise SystemExit(f"{op['op']}: {len(hits)} levels of {self.room} have it "
                             f"({', '.join(self.levels[i]['identifier'] for i, _, _ in hits)}); give its iid")
        raise SystemExit(why)

    def entity(self, op: dict) -> None:
        index, op, entity = self.owner_of_entity(op)
        if op["op"] != "move_prop":
            return self.give(index, op)
        left, top = self.at[index]
        op = dict(op)
        if op.get("px"):
            op["px"] = [op["px"][0] - left, op["px"][1] - top]
        x, y = op.get("px") or [entity["px"][0] + op.get("dx", 0), entity["px"][1] + op.get("dy", 0)]
        w, h = op.get("size") or (entity["width"], entity["height"])
        to = self.level_at(left + x + w / 2, top + y + h / 2)
        named = any(isinstance(v, dict) and v.get("entityIid") == entity["iid"]
                    for level in self.levels for e in _entities(level) for v in _fields(e.get("fieldInstances")).values())
        placed = {k for k, v in _fields(entity.get("fieldInstances")).items() if v not in (None, "")}
        if to in (None, index) or named or placed & LEVEL_PLACES:
            return self.give(index, op)
        self.carry(index, to, entity, (x, y), (w, h), bool(op.get("snap_to_floor")))

    def carry(self, index: int, to: int, entity: dict, px, size, snap: bool) -> None:
        """Take `entity` to the level `to`; a building takes its doors."""
        from .dressing import _doors_inside

        doors = _doors_inside(self.levels[index], entity["px"], entity["width"], entity["height"]) if entity["__identifier"] == "Prop" else []
        shift = (px[0] - entity["px"][0], px[1] - entity["px"][1])
        moved = [(entity, px, size)] + [(d, (d["px"][0] + shift[0], d["px"][1] + shift[1]), (d["width"], d["height"])) for d in doors]
        dx, dy = (a - b for a, b in zip(self.at[index], self.at[to]))
        for thing, (x, y), extent in moved:
            fields = {k: v for k, v in _fields(thing.get("fieldInstances")).items() if v is not None}
            self.give(index, {"op": "remove_prop", "iid": thing["iid"]})
            self.give(to, {"op": "add_prop", "iid": thing["iid"], "entity": {
                "type": thing["__identifier"], "px": [round(x + dx), round(y + dy)], "size": [round(v) for v in extent], "fields": fields}})
        if snap:
            # The doors are in the new level by now, so they rest with it.
            self.give(to, {"op": "move_prop", "iid": entity["iid"], "dx": 0, "dy": 0, "snap_to_floor": True})

    def add(self, op: dict) -> None:
        entity = dict(op["entity"])
        key = "foot" if entity.get("foot") else "px"
        x, y = entity[key]
        w, h = entity.get("size") or (0, 0)
        # The feet stand on the ground of a level, which can be its last pixel.
        middle = (x, y - 1) if key == "foot" else (x + w / 2, y + h / 2)
        index = self.must_be_at(op, *middle)
        entity[key] = [x - self.at[index][0], y - self.at[index][1]]
        self.give(index, {**op, "entity": entity})

    def paint(self, op: dict) -> None:
        x, y, w, h = op["rect"]
        for index, (level, (left, top)) in enumerate(zip(self.levels, self.at)):
            x0, y0 = max(x, left), max(y, top)
            x1, y1 = min(x + w, left + level["pxWid"]), min(y + h, top + level["pxHei"])
            if x0 < x1 and y0 < y1:
                self.give(index, {**op, "rect": [x0 - left, y0 - top, x1 - x0, y1 - y0]})

    def room_fields(self, op: dict) -> None:
        """A field is changed on each level that states it, because the levels
        of a room may not disagree. A new one goes on the first level."""
        for name, value in (op.get("fields") or {}).items():
            holders = [i for i, level in enumerate(self.levels) if _fields(level.get("fieldInstances")).get(name) is not None]
            for index in holders or [0]:
                self.give(index, {"op": "set_room", "fields": {name: value}})

    def card(self, op: dict) -> None:
        def key(value):
            return str(value) if op["op"] in ("move_local_card", "copy_card") else str(value).split("@")[0]
        card_id = key(op["id"])
        at = op.get("at")
        found: list[tuple[float, int]] = []
        for index, (level, (left, top)) in enumerate(zip(self.levels, self.at)):
            for e in _entities(level):
                if e.get("__identifier") != "SceneryCard" or key(_fields(e.get("fieldInstances")).get("id", "")) != card_id:
                    continue
                x, y = left + e["px"][0] + e["width"] / 2, top + e["px"][1] + e["height"] / 2
                found.append((abs(x - at[0]) + abs(y - at[1]) if at else 0.0, index))
        if not found:
            hidden = [i for i, level in enumerate(self.levels)
                      if card_id in (self.rows.get(level["identifier"], {}).get("exclude_ids") or [])]
            found = [(0.0, index) for index in hidden]
        if not found:
            raise SystemExit(f"{self.room} has no card {card_id!r}")
        owners = {index for _, index in found}
        if op["op"] in ("hide_card", "show_card", "move_local_card", "copy_card") and not at and len(owners) > 1:
            raise SystemExit(f"{op['op']}: {len(owners)} levels of {self.room} have the card {card_id!r}; "
                             "give `at`: [x, y], its middle in the room")
        self.give(min(found)[1], {k: v for k, v in op.items() if k != "at"})

    def add_card(self, op: dict) -> None:
        x, y = op["room_px"]
        # A view sees past the edge of a room, so a card can stand there.
        index = 0 if len(self.levels) == 1 else self.must_be_at(op, x, y - 1)
        self.give(index, {**op, "room_px": [x - self.at[index][0], y - self.at[index][1]]})

    def split(self, op: dict) -> None:
        kind = op["op"]
        if kind in ENTITY_OPS:
            self.entity(op)
        elif kind == "add_prop":
            self.add(op)
        elif kind == "paint":
            self.paint(op)
        elif kind == "set_room":
            self.room_fields(op)
        elif kind == "add_card":
            if "room_px" not in op:
                raise SystemExit(f"add_card needs `room_px`: {json.dumps(op)}")
            self.add_card(op)
        elif kind in ("move_local_card", "copy_card", "move_card", "set_card", "remove_card", "hide_card", "show_card"):
            self.card(op)
        elif kind == "backdrop":
            for index, level in enumerate(self.levels):
                if level["identifier"] in self.rows:
                    self.give(index, op)
        else:
            self.give(0, op)


def by_level(room: str, levels: list[dict], ops: list[dict], rows: list[dict]) -> dict[str, list[dict]]:
    """The operations of each level, in order, with the iid of each entity
    that they name."""
    if len(levels) == 1:
        from .dressing import resolve_targets

        ops = [{k: v for k, v in op.items() if k != "at"} for op in ops]
        return {levels[0]["identifier"]: resolve_targets(levels[0], ops)}
    made = _Room(room, levels, rows)
    for op in ops:
        made.split({k: v for k, v in op.items() if k != "at" or op["op"].endswith("_card")})
    out: dict[str, list[dict]] = {}
    for name, op in made.out:
        out.setdefault(name, []).append(op)
    return out


def one_level(room: str, ops: list[dict], rows: list[dict]) -> tuple[str, list[dict]]:
    """For a command that shows or checks one level: the level that all of
    `ops` are for."""
    from . import room_model

    levels = levels_in(room_model.project(world_of(room)), room)
    split = by_level(room, levels, ops, rows)
    if len(split) != 1:
        raise SystemExit(f"{room} is made of {len(levels)} levels, and this edit changes {len(split)} of them "
                         f"({', '.join(split) or 'none'}): make one edit for each")
    return next(iter(split.items()))
