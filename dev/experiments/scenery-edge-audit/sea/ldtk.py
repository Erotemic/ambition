"""Read placed SceneryCard / Prop entities and terrain from an LDtk world.

Experiment-only reader for the scenery edge-visibility audit. It mirrors the
fields the engine converter reads (ambition_platformer2d_ldtk entity_converters)
so the Python checker works on the same data the game lowers.
"""
from __future__ import annotations

import json
from pathlib import Path
from dataclasses import dataclass, field


@dataclass
class Card:
    level: str
    iid: str
    kind: str
    plane: str
    # Room-space box, y down, in room units (LDtk px are room units here).
    x: float
    y: float
    w: float
    h: float
    depth: float = 0.0
    flip_x: bool = False
    paint: int = 0
    opacity: float = 1.0
    repeat: tuple[int, int] = (1, 1)
    clip: list[float] | None = None
    core: list[list[float]] = field(default_factory=list)
    cover: list[list[float]] = field(default_factory=list)
    skirt: float = 0.0
    foot: float = 1.0
    tint: list[float] | None = None
    haze: list[float] | None = None

    def rect(self) -> tuple[float, float, float, float]:
        return (self.x, self.y, self.x + self.w, self.y + self.h)


@dataclass
class Prop:
    level: str
    iid: str
    kind: str
    x: float
    y: float
    w: float
    h: float
    draw: str = "Decoration"
    scenery_depth: float | None = None


def _fields(entity: dict) -> dict:
    out = {}
    for fv in entity.get("fieldInstances", []):
        name = fv.get("__identifier")
        value = fv.get("__value", fv.get("value"))
        if name is not None:
            out[name] = value
    return out


def _rects(text: str | None) -> list[list[float]]:
    if not text or not text.strip():
        return []
    out = []
    for part in text.split(";"):
        vals = [float(v) for v in part.split(",") if v.strip()]
        if len(vals) == 4:
            out.append(vals)
    return out


def _f(text, default=0.0):
    try:
        return float(text)
    except (TypeError, ValueError):
        return default


def load_world(path: str) -> dict:
    """The world with each room's SceneryCards, which live in the world's
    card file (`<world>.scenery.json`) since 2026-12-18, not in the LDtk file."""
    with open(path) as fh:
        world = json.load(fh)
    real = Path(path).resolve()
    cards_file = real.with_name(real.stem + ".scenery.json")
    rooms = json.loads(cards_file.read_text()).get("rooms", {}) if cards_file.is_file() else {}
    for level in world.get("levels", []):
        cards = rooms.get(level.get("identifier"))
        layers = [li for li in level.get("layerInstances") or [] if li.get("__type") == "Entities"]
        if cards and layers:
            layers[0].setdefault("entityInstances", []).extend(
                {"__identifier": "SceneryCard", "iid": c["iid"], "px": c["px"], "width": c["size"][0],
                 "height": c["size"][1], "fieldInstances": [{"__identifier": k, "__value": v} for k, v in c["fields"].items()]}
                for c in cards)
    return world


def cards_of(world: dict) -> list[Card]:
    cards = []
    for level in world.get("levels", []):
        for layer in level.get("layerInstances", []):
            for ent in layer.get("entityInstances", []):
                if ent.get("__identifier") != "SceneryCard":
                    continue
                f = _fields(ent)
                kind = f.get("kind")
                if not kind:
                    continue
                clip = None
                if f.get("clip"):
                    clip = [_f(v) for v in str(f["clip"]).split(",")]
                box = None
                if f.get("box"):
                    box = [_f(v) for v in str(f["box"]).split(",")]
                x, y = ent.get("px", [0, 0])
                w, h = ent.get("width", 0), ent.get("height", 0)
                if box and box[2] > 0 and box[3] > 0:
                    # The authored `box` field is the exact box; the LDtk box is its rounding.
                    x, y, w, h = x + box[0], y + box[1], box[2], box[3]
                cards.append(Card(
                    level=level["identifier"], iid=ent.get("iid", ""), kind=kind,
                    plane=str(f.get("plane", "xy")).lower(),
                    x=float(x), y=float(y), w=float(w), h=float(h),
                    depth=_f(f.get("depth")), flip_x=bool(f.get("flip_x")),
                    paint=int(_f(f.get("paint"))), opacity=_f(f.get("opacity"), 1.0),
                    repeat=(max(1, int(_f(f.get("repeat_x"), 1))), max(1, int(_f(f.get("repeat_y"), 1)))),
                    clip=clip, core=_rects(f.get("core")), cover=_rects(f.get("cover")),
                    skirt=max(0.0, _f(f.get("skirt"))), foot=_f(f.get("foot"), 1.0),
                    tint=[_f(v) for v in str(f["tint"]).split(",")] if f.get("tint") else None,
                    haze=[_f(v) for v in str(f["haze"]).split(",")] if f.get("haze") else None,
                ))
    return cards


def props_of(world: dict) -> list[Prop]:
    props = []
    for level in world.get("levels", []):
        for layer in level.get("layerInstances", []):
            for ent in layer.get("entityInstances", []):
                if ent.get("__identifier") != "Prop":
                    continue
                f = _fields(ent)
                kind = f.get("kind")
                if not kind:
                    continue
                x, y = ent.get("px", [0, 0])
                props.append(Prop(
                    level=level["identifier"], iid=ent.get("iid", ""), kind=kind,
                    x=float(x), y=float(y),
                    w=float(ent.get("width", 0)), h=float(ent.get("height", 0)),
                    draw=str(f.get("draw", "Decoration")),
                    scenery_depth=_f(f.get("scenery_depth")) if f.get("scenery_depth") is not None else None,
                ))
    return props


def intgrid_layers(world: dict, level_id: str) -> dict[str, list[tuple[int, int, int]]]:
    """IntGrid layers of one level as {(layer identifier): [(gx, gy, value)]}.

    Grid origins and sizes come from the level; cell size from defs.gridSize.
    """
    size = world.get("gridSize", 0) or world["defs"].get("gridSize", 0)
    out: dict[str, list[tuple[int, int, int]]] = {}
    for level in world.get("levels", []):
        if level["identifier"] != level_id:
            continue
        for layer in level.get("layerInstances", []):
            if layer.get("__type") != "IntGrid":
                continue
            cells = layer.get("intGridCsv") or layer.get("intGrids") or []
            name = layer.get("identifier") or f"intgrid_{layer.get('layerDefUid')}"
            parsed = []
            for row_i, row in enumerate(cells):
                vals = row if isinstance(row, list) else str(row).split(",")
                for col_i, v in enumerate(vals):
                    v = int(v)
                    if v:
                        parsed.append((col_i, row_i, v))
            out[name] = parsed
    return out