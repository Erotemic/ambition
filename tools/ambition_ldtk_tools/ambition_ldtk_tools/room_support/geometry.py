"""A level's solid, one-way and moving geometry, for answering spatial questions.

Coordinates are level pixels, y down; a `Rect` is `x0..x1, y0..y1` with the
far edges exclusive (a 16 px cell at 0 is `0..16`). The reader takes its value
names from the world's own IntGrid definitions, so `Solid`, `OneWayUp` or
`Ladder` mean what the world says.

What counts as standing surface (the converters' meaning):
- Collision `Solid` and the blink values: solid from every side;
- Collision `OneWayUp`, a `OneWayPlatform`, or a `MovingPlatform` with
  `one_way`: you land on the top and pass through from below;
- `Solid`, `LockWall`, a `BreakablePlatform` (its `collision` field) and other
  `MovingPlatform`s: solid boxes.

A mover's swept box is where it can be: a `MovingPlatform` sweep ping-pongs
across `sweep_dx` from its box, `loop_dy`/`loop_dx`/`lift_dy` span from it, and a
`DamageVolume`'s `path_points` are the centres its box travels through.

This module reports facts only; it does not judge a placement.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Iterator

#: The player's body and jump, as `specs/district_kit.py` records them
#: (the robot, measured in the game from `platformer_defaults.ron`).
PLAYER_BODY = (30, 48)
PLAYER_JUMP = 83
PLAYER_DOUBLE_JUMP = 139

SOLID_VALUES = {"Solid", "BlinkSoft", "BlinkHard"}
ONE_WAY_VALUES = {"OneWayUp"}


@dataclass(frozen=True)
class Rect:
    x0: int
    y0: int
    x1: int
    y1: int

    @property
    def w(self) -> int:
        return self.x1 - self.x0

    @property
    def h(self) -> int:
        return self.y1 - self.y0

    def union(self, other: Rect) -> Rect:
        return Rect(min(self.x0, other.x0), min(self.y0, other.y0), max(self.x1, other.x1), max(self.y1, other.y1))

    def intersects(self, other: Rect) -> bool:
        return self.x0 < other.x1 and other.x0 < self.x1 and self.y0 < other.y1 and other.y0 < self.y1

    def grow(self, d: int) -> Rect:
        return Rect(self.x0 - d, self.y0 - d, self.x1 + d, self.y1 + d)

    def __str__(self) -> str:
        return f"x={self.x0}..{self.x1} y={self.y0}..{self.y1}"


@dataclass
class Placed:
    """One entity of the level."""

    identifier: str
    iid: str
    rect: Rect
    fields: dict
    surface: str | None = None  # "solid" | "one-way" | None
    swept: Rect | None = None
    motion: str | None = None  # how it moves, in words

    @property
    def label(self) -> str:
        name = self.fields.get("id") or self.fields.get("name") or self.fields.get("kind")
        return f"{self.identifier} {self.iid}" + (f" '{name}'" if name else "")

    @property
    def reach(self) -> Rect:
        """Where it can be: its swept box when it moves, else its box."""
        return self.swept or self.rect


@dataclass
class Hit:
    y: int
    kind: str
    what: str  # "Collision cells" or an entity label


@dataclass
class RoomGeometry:
    project: dict
    level: dict
    grid: int = 16
    width: int = 0
    height: int = 0
    layers: dict = field(default_factory=dict)  # name -> (csv, c_wid, c_hei, grid)
    names: dict = field(default_factory=dict)  # name -> {value: name}
    entities: list = field(default_factory=list)

    @classmethod
    def of(cls, project: dict, level: dict) -> RoomGeometry:
        from ambition_ldtk_tools.edit.intgrid import value_names

        geo = cls(project, level, width=int(level.get("pxWid", 0)), height=int(level.get("pxHei", 0)))
        for li in level.get("layerInstances") or []:
            if li.get("__type") == "IntGrid":
                name = li["__identifier"]
                geo.layers[name] = (li.get("intGridCsv") or [], int(li["__cWid"]), int(li["__cHei"]), int(li["__gridSize"]))
                geo.names[name] = value_names(project, name)
                if name == "Collision":
                    geo.grid = int(li["__gridSize"])
            elif li.get("__type") == "Entities":
                for e in li.get("entityInstances") or []:
                    geo.entities.append(_placed(e))
        return geo

    # -- cells ---------------------------------------------------------------

    def value_name(self, layer: str, x: int, y: int) -> str | None:
        """The name of the `layer` value at pixel (x, y), or None when empty."""
        if layer not in self.layers:
            return None
        csv, c_wid, c_hei, grid = self.layers[layer]
        cx, cy = x // grid, y // grid
        if not (0 <= cx < c_wid and 0 <= cy < c_hei):
            return None
        v = csv[cy * c_wid + cx]
        return self.names[layer].get(v, f"value{v}") if v else None

    def cell_counts(self, rect: Rect, layer: str = "Collision") -> dict[str, int]:
        """How many cells of each named value of `layer` overlap `rect`."""
        out: dict[str, int] = {}
        if layer not in self.layers:
            return out
        csv, c_wid, c_hei, grid = self.layers[layer]
        for cy in range(max(0, rect.y0 // grid), min(c_hei, -(-rect.y1 // grid))):
            for cx in range(max(0, rect.x0 // grid), min(c_wid, -(-rect.x1 // grid))):
                v = csv[cy * c_wid + cx]
                if v:
                    name = self.names[layer].get(v, f"value{v}")
                    out[name] = out.get(name, 0) + 1
        return out

    def _cell_kind(self, x: int, y: int) -> str | None:
        name = self.value_name("Collision", x, y)
        if name in SOLID_VALUES:
            return "solid"
        if name in ONE_WAY_VALUES:
            return "one-way"
        return None

    # -- surfaces ------------------------------------------------------------

    def floor_below(self, x: int, y: int, *, skip: Placed | None = None) -> Hit | None:
        """The first surface at or below `y` in column `x` that a body falling
        there would land on (solid or one-way, cells or entities)."""
        best: Hit | None = None
        grid = self.grid
        for cy in range(max(0, y // grid), self.height // grid + 1):
            kind = self._cell_kind(x, cy * grid)
            if kind and cy * grid >= y:
                best = Hit(cy * grid, kind, "Collision cells")
                break
        for e in self.entities:
            if e is skip or not e.surface or not (e.rect.x0 <= x < e.rect.x1) or e.rect.y0 < y:
                continue
            if best is None or e.rect.y0 < best.y:
                best = Hit(e.rect.y0, e.surface + (" moving" if e.motion else ""), e.label)
        return best

    def ceiling_above(self, x: int, y: int, *, skip: Placed | None = None) -> Hit | None:
        """The first solid underside at or above `y` in column `x` (a one-way
        surface is no ceiling)."""
        best: Hit | None = None
        grid = self.grid
        for cy in range(min(self.height, y) // grid - 1, -1, -1):
            if self._cell_kind(x, cy * grid) == "solid":
                best = Hit((cy + 1) * grid, "solid", "Collision cells")
                break
        for e in self.entities:
            if e is skip or e.surface != "solid" or not (e.rect.x0 <= x < e.rect.x1) or e.rect.y1 > y:
                continue
            if best is None or e.rect.y1 > best.y:
                best = Hit(e.rect.y1, "solid" + (" moving" if e.motion else ""), e.label)
        return best

    def movers_crossing(self, rect: Rect, *, skip: Placed | None = None) -> Iterator[Placed]:
        """Each moving entity whose swept box overlaps `rect`'s columns."""
        for e in self.entities:
            if e is not skip and e.swept and e.swept.x0 < rect.x1 and rect.x0 < e.swept.x1:
                yield e

    def near(self, rect: Rect, distance: int, *, skip: Placed | None = None) -> list[Placed]:
        """Entities whose box, or swept box, is within `distance` px of `rect`."""
        zone = rect.grow(distance)
        return [e for e in self.entities if e is not skip and e.reach.intersects(zone)]

    def find(self, iid: str) -> Placed:
        for e in self.entities:
            if e.iid == iid:
                return e
        raise SystemExit(f"no entity {iid!r} in level {self.level.get('identifier')!r}")


def gap(a: Rect, b: Rect) -> tuple[int, int]:
    """`(dx, dy)` between two boxes: the empty space between them on each axis,
    negative when their ranges overlap by that much."""
    dx = max(b.x0 - a.x1, a.x0 - b.x1)
    dy = max(b.y0 - a.y1, a.y0 - b.y1)
    return dx, dy


def _num(value, default=0.0) -> float:
    try:
        return float(value)
    except (TypeError, ValueError):
        return default


def _placed(e: dict) -> Placed:
    x, y = (int(v) for v in e.get("px") or (0, 0))
    w, h = int(e.get("width") or 0), int(e.get("height") or 0)
    rect = Rect(x, y, x + w, y + h)
    fields = {f.get("__identifier"): f.get("__value") for f in e.get("fieldInstances") or []}
    kind = e.get("__identifier", "?")
    p = Placed(kind, e.get("iid", "?"), rect, fields)
    if kind in {"Solid", "LockWall"}:
        p.surface = "solid"
    elif kind == "OneWayPlatform":
        p.surface = "one-way"
    elif kind == "BreakablePlatform":
        p.surface = "one-way" if "oneway" in str(fields.get("collision") or "").lower().replace("_", "") else "solid"
    elif kind == "MovingPlatform":
        p.surface = "one-way" if fields.get("one_way") else "solid"
        p.swept, p.motion = _platform_sweep(rect, fields)
    elif kind == "DamageVolume":
        p.swept, p.motion = _path_sweep(rect, fields)
    return p


def _platform_sweep(rect: Rect, f: dict) -> tuple[Rect | None, str | None]:
    """Where a MovingPlatform can be (the converter's `classify`)."""

    def shifted(dx=0.0, dy=0.0) -> Rect:
        return rect.union(Rect(rect.x0 + int(dx), rect.y0 + int(dy), rect.x1 + int(dx), rect.y1 + int(dy)))

    if f.get("loop_dx"):
        dx, bob = _num(f["loop_dx"]), abs(_num(f.get("bob")))
        anchor = f.get("loop_min_x")
        lane = Rect(int(_num(anchor)), rect.y0, int(_num(anchor) + abs(dx)) + rect.w, rect.y1) if anchor is not None else shifted(dx)
        return Rect(lane.x0, lane.y0 - int(bob), lane.x1, lane.y1 + int(bob)), f"horizontal loop dx={dx:g}" + (f" bob={bob:g}" if bob else "")
    if f.get("lift_dy"):
        return shifted(dy=_num(f["lift_dy"])), f"lift dy={_num(f['lift_dy']):g}"
    if f.get("loop_dy"):
        dy, anchor = _num(f["loop_dy"]), f.get("loop_min_y")
        if anchor is not None:
            return Rect(rect.x0, int(_num(anchor)), rect.x1, int(_num(anchor) + abs(dy)) + rect.h), f"vertical loop dy={dy:g}"
        return shifted(dy=dy), f"vertical loop dy={dy:g}"
    if str(f.get("path_id") or "").strip():
        return None, f"follows path {f['path_id']!r} (a KinematicPath; not swept here)"
    dx = _num(f.get("sweep_dx"), 240.0) if f.get("sweep_dx") is not None else 240.0
    return shifted(dx), f"sweep dx={dx:g}" + ("" if f.get("sweep_dx") is not None else " (engine default)")


def _path_sweep(rect: Rect, f: dict) -> tuple[Rect | None, str | None]:
    points = []
    for pair in str(f.get("path_points") or "").split(";"):
        parts = pair.split(",")
        if len(parts) == 2:
            try:
                points.append((float(parts[0]), float(parts[1])))
            except ValueError:
                pass
    if len(points) < 2:
        return None, None
    hw, hh = rect.w / 2, rect.h / 2
    out = None
    for cx, cy in points:
        r = Rect(int(cx - hw), int(cy - hh), int(cx + hw), int(cy + hh))
        out = r if out is None else out.union(r)
    pts = " ".join(f"{x:g},{y:g}" for x, y in points)
    return out, f"path {f.get('path_mode') or 'PingPong'} through centres {pts}"
