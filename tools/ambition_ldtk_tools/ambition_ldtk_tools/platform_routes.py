"""Where a moving platform goes, and what must move with it.

A `MovingPlatform` can have its route in another place than its box: a
`KinematicPath` holds points of the room, and `loop_min_x` and `loop_min_y` are
positions. A resident who rides a platform, and the `Prop` that is the picture
of one (it has the platform's `id` as its name), stand where the platform is
drawn. A move of the box alone breaks each of these. So the editor moves them as
one, and the writer finds them here when an operation names only the platform.
"""

from __future__ import annotations

#: A move of one of these takes its links along, and so does a move of the
#: picture of a platform. A rider can move alone.
LEADERS = ("MovingPlatform", "KinematicPath")
#: The end of the kind of a `Prop` that is the picture of a charger. The
#: `ShrineSpawn` that it covers is where a body charges.
STATION = "_charge_station"
#: What `AuthoredPlatformMotion::classify` gives a platform without a field.
SWEEP_DX = 240.0


def _entities(level: dict) -> list[dict]:
    return [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []]


def _fields(entity: dict) -> dict:
    return {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}


def _names(value) -> str | None:
    """What a field refers to: a key as text, or the iid of an `EntityRef`."""
    if isinstance(value, dict):
        return value.get("entityIid")
    return value.strip() if isinstance(value, str) else None


def points(text) -> list[list[str]]:
    """Each point as it is written: `x,y`, or `x,y,seconds` where it stops."""
    return [pair.split(",") for pair in str(text or "").split(";") if pair.count(",") >= 1]


def shifted_points(text, dx, dy) -> str:
    return ";".join(",".join([f"{float(x) + dx:.10g}", f"{float(y) + dy:.10g}", *stop]) for x, y, *stop in points(text))


#: Fields that hold points of the room, so they go along with the box.
POINTS = {"KinematicPath": "points", "SurfaceChain": "points", "DamageVolume": "path_points"}


def shifted_fields(kind: str, fields: dict, dx, dy) -> dict:
    """The fields of an entity that hold a place of the room, moved by `dx, dy`."""
    out = {}
    name = POINTS.get(kind)
    if name and fields.get(name) and (dx, dy) != (0, 0):
        out[name] = shifted_points(fields[name], dx, dy)
    if kind == "MovingPlatform":
        for name, by in (("loop_min_x", dx), ("loop_min_y", dy)):
            if fields.get(name) is not None and by:
                out[name] = fields[name] + by
    return out


class Links:
    """The platforms, paths and riders of one level."""

    def __init__(self, level: dict):
        self.entities = {e["iid"]: e for e in _entities(level)}
        self.fields = {iid: _fields(e) for iid, e in self.entities.items()}
        self.path_of: dict[str, str] = {}
        for iid, e in self.entities.items():
            if e["__identifier"] == "KinematicPath":
                for key in (self.fields[iid].get("name"), self.fields[iid].get("id"), iid):
                    if key:
                        self.path_of[key] = iid

    def _path(self, iid: str) -> str | None:
        fields = self.fields[iid]
        for name in ("path_id", "path_ref"):
            key = _names(fields.get(name))
            if key in self.path_of:
                return self.path_of[key]
        return None

    def _platform_of(self, iid: str) -> str | None:
        """The platform that a prop is the picture of."""
        prop = self.entities[iid]
        name = self.fields[iid].get("name")
        if prop["__identifier"] != "Prop" or not name:
            return None
        return next((other for other, e in self.entities.items() if e["__identifier"] == "MovingPlatform"
                     and name in (other, self.fields[other].get("id")) and list(e["px"]) == list(prop["px"])), None)

    def _station(self, iid: str) -> list[str]:
        """The other half of a charger: the picture of a shrine, or its shrine."""
        one = self.entities[iid]
        kind = one["__identifier"]
        if kind != "ShrineSpawn" and not (kind == "Prop" and str(self.fields[iid].get("kind")).endswith(STATION)):
            return []

        def over(a, b):
            return all(a["px"][n] < b["px"][n] + b[side] and b["px"][n] < a["px"][n] + a[side] for n, side in enumerate(("width", "height")))
        return [other for other, e in self.entities.items() if over(one, e) and (
            e["__identifier"] == "ShrineSpawn" if kind == "Prop"
            else e["__identifier"] == "Prop" and str(self.fields[other].get("kind")).endswith(STATION))]

    def group(self, iid: str) -> list[str]:
        """All that a move of this platform, path or charger takes along, itself first."""
        entity = self.entities.get(iid)
        if entity and (station := self._station(iid)):
            return [iid, *station]
        platform = self._platform_of(iid) if entity else None
        if platform:
            return list(dict.fromkeys([iid, *self.group(platform)]))
        if entity is None or entity["__identifier"] not in LEADERS:
            return [iid]
        path = iid if entity["__identifier"] == "KinematicPath" else self._path(iid)
        out = [iid]
        if path:
            out += [path, *(other for other in self.entities if self._path(other) == path)]
        for platform in [i for i in out if self.entities[i]["__identifier"] == "MovingPlatform"]:
            keys = {platform, self.fields[platform].get("id")} - {None, ""}
            for other, e in self.entities.items():
                f = self.fields[other]
                rides = _names(f.get("rides")) in keys or _names(f.get("voice_of")) in keys
                if rides or self._platform_of(other) == platform:
                    out.append(other)
        return list(dict.fromkeys(out))

    def route(self, iid: str) -> dict | None:
        """The way of the middle of a platform, in pixels of its level."""
        entity = self.entities[iid]
        f = self.fields[iid]
        kind = entity["__identifier"]
        path = iid if kind == "KinematicPath" else self._path(iid)
        if path:
            f = self.fields[path]
            way = [(float(x), float(y)) for x, y, *_ in points(f.get("points"))]
            return {"points": way, "closed": f.get("mode") in ("Loop", "Timetable"), "of": path, "free": "xy"} if len(way) > 1 else None
        if kind != "MovingPlatform" or f.get("speed") == 0:
            return None
        x, y = entity["px"][0] + entity["width"] / 2, entity["px"][1] + entity["height"] / 2
        free, first = "x", True
        if f.get("loop_dx"):
            a = f["loop_min_x"] if f.get("loop_min_x") is not None else min(x, x + f["loop_dx"])
            way = [(a, y), (a + abs(f["loop_dx"]), y)]
        elif f.get("loop_dy"):
            a = f["loop_min_y"] if f.get("loop_min_y") is not None else min(y, y + f["loop_dy"])
            way = [(x, a), (x, a + abs(f["loop_dy"]))]
            free = "y"
        elif f.get("lift_dy"):
            way = [(x, y), (x, y + f["lift_dy"])]
            free, first = "y", False
        else:
            dx = f["sweep_dx"] if f.get("sweep_dx") is not None else SWEEP_DX
            way = [(x, y), (x + dx, y)]
            first = False
        # `first`: the first point can move alone. Without it, it is the box.
        return {"points": way, "closed": False, "of": iid, "free": free, "first": first}

    def with_points(self, iid: str, by: tuple[int, int], moved: dict[int, tuple[int, int]]) -> dict:
        """The fields of a route that goes along by `by`, and has some points
        moved further: `{index: (dx, dy)}`."""
        f, route = self.fields[iid], self.route(iid)
        if route is None or route["of"] != iid:
            raise SystemExit(f"{iid} has no route of its own")
        if any(not 0 <= n < len(route["points"]) for n in moved) or (0 in moved and not route.get("first", True)):
            raise SystemExit(f"{iid}: its route has no such point to move")
        if self.entities[iid]["__identifier"] == "KinematicPath":
            out = []
            for n, (x, y, *stop) in enumerate(points(f.get("points"))):
                dx, dy = (a + b for a, b in zip(by, moved.get(n, (0, 0))))
                out.append(",".join([f"{float(x) + dx:.10g}", f"{float(y) + dy:.10g}", *stop]))
            return {"points": ";".join(out)}
        axis = "xy".index(route["free"])
        a, b = (route["points"][n][axis] + moved.get(n, (0, 0))[axis] for n in (0, 1))
        if a == b:
            raise SystemExit(f"{iid}: the two ends of its route are at one place")
        if route["first"]:
            name = "xy"[axis]
            return {f"loop_min_{name}": min(a, b) + by[axis], f"loop_d{name}": abs(b - a)}
        return {"lift_dy" if axis else "sweep_dx": b - a}


def reshaped(links: Links, ops: list[dict], lines: list[str]) -> list[dict]:
    """The `points` of each path that gets or loses a point."""
    ways: dict[str, list[list[str]]] = {}
    for op in ops:
        iid = op["iid"]
        if links.entities[iid]["__identifier"] != "KinematicPath":
            raise SystemExit(f"{iid}: only a KinematicPath has points to add or drop")
        way = ways.setdefault(iid, points(links.fields[iid].get("points")))
        at = int(op["after"] if op["op"] == "add_point" else op["index"])
        if not 0 <= at < len(way):
            raise SystemExit(f"{iid}: its route has no point {at}")
        if op["op"] == "add_point":
            x, y = (float(way[at][n]) + int(op.get(d, 0)) for n, d in enumerate(("dx", "dy")))
            way.insert(at + 1, [f"{x:.10g}", f"{y:.10g}"])
            lines.append(f"{iid}: a point at {x:.10g}, {y:.10g} after point {at}")
        else:
            if len(way) <= 2:
                raise SystemExit(f"{iid}: a route needs two points")
            way.pop(at)
            lines.append(f"{iid}: point {at} of its route is out")
    return [{"op": "set_prop", "iid": iid, "fields": {"points": ";".join(",".join(p) for p in way)}} for iid, way in ways.items()]


def expand(level: dict, ops: list[dict], lines: list[str]) -> list[dict]:
    """Add to each move of a platform or a path the moves of what goes with it,
    and turn each `move_point` into the fields of its route."""
    shaped = [op for op in ops if op["op"] in ("add_point", "drop_point")]
    links = Links(level) if shaped or any(op["op"] == "move_point" for op in ops) else None
    if shaped:
        if any(op["op"] in ("move_point", "move_prop") for op in ops):
            raise SystemExit("Add or drop the points of a path in an edit of their own")
        return [*(op for op in ops if op not in shaped), *reshaped(links, shaped, lines)]
    turned: dict[str, dict[int, tuple[int, int]]] = {}
    for op in ops:
        if op["op"] == "move_point":
            turned.setdefault(op["iid"], {})[int(op["index"])] = (int(op.get("dx", 0)), int(op.get("dy", 0)))
            lines.append(f"{op['iid']}: point {op['index']} of its route moved by {op.get('dx', 0)}, {op.get('dy', 0)}")
    ops = [op for op in ops if op["op"] != "move_point"]
    moves: dict[str, tuple[int, int]] = {}
    for op in ops:
        if op["op"] == "move_prop":
            links = links or Links(level)
            entity = links.entities.get(op["iid"])
            if entity is not None:
                px = op.get("px") or [entity["px"][0] + int(op.get("dx", 0)), entity["px"][1] + int(op.get("dy", 0))]
                moves[op["iid"]] = (int(px[0]) - entity["px"][0], int(px[1]) - entity["px"][1])
    added: dict[str, tuple[int, int]] = {}
    changes = []
    for iid, by in moves.items():
        if by == (0, 0):
            continue
        for other in links.group(iid):
            leads = links.entities[other]["__identifier"] in LEADERS
            asked = moves.get(other, added.get(other))
            if asked is None:
                added[other] = by
                changes.append({"op": "move_prop", "iid": other, "dx": by[0], "dy": by[1]})
                lines.append(f"{other}: goes with {iid}")
            elif leads and asked != by:
                raise SystemExit(f"{iid} and {other} have one route, so they move together: {by} is not {asked}")
    every = {**{iid: (0, 0) for iid in turned}, **moves, **added}
    for iid, (dx, dy) in every.items():
        entity, f = links.entities[iid], links.fields[iid]
        if iid in turned:
            changes.append({"op": "set_prop", "iid": iid, "fields": links.with_points(iid, (dx, dy), turned[iid])})
            continue
        fields = shifted_fields(entity["__identifier"], f, dx, dy)
        if fields:
            changes.append({"op": "set_prop", "iid": iid, "fields": fields})
    return [*ops, *changes]
