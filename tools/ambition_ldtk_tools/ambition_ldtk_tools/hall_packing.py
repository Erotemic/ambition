"""Pack gallery exhibits from published sprite geometry."""

from __future__ import annotations

import math
import re
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

from .ldtk.paths import published_runtime_files
from .ron_parse import load as ron_load

GRID = 16
GAP_X = 32
GAP_Y = 32
MIN_ROW_HEIGHT = 128
#: The air between the floor and the lowest drawn part of a flying exhibit.
HOVER = 24
REST_ROWS = ("idle", "rest", "opening", "front_idle", "side_idle")


def without_some(value):
    """``value`` with each ``Some(x)`` as ``x``. The RON reader gives a
    ``Some`` as a tuple of one, and a sheet record has no other such tuple."""
    if isinstance(value, dict):
        return {key: without_some(item) for key, item in value.items()}
    if isinstance(value, tuple) and len(value) == 1:
        return without_some(value[0])
    if isinstance(value, (list, tuple)):
        return type(value)(without_some(item) for item in value)
    return value


def grid_up(value: float) -> int:
    return math.ceil(value / GRID) * GRID


@dataclass(frozen=True)
class Exhibit:
    id: str
    width: int
    height: int
    spawn_width: int
    spawn_height: int
    #: How far above the floor the exhibit starts. Only a body that flies has it.
    lift: int = 0


class SpriteSizes:
    """Read the same catalog and published sheet metrics that size a body."""

    def __init__(self, roster):
        self.characters = {c.id: c for c in roster.characters.values()}
        self.files = published_runtime_files()
        self.packs = {c.pack.root: c.pack for c in self.characters.values()}

    @lru_cache(maxsize=None)
    def units_per_metre(self, root) -> float:
        """The scale that the cast of a pack states, for each `height_cm`."""
        for path in self.packs[root].sources_of("character_catalog"):
            found = re.search(r"^\s*world_units_per_metre: Some\(([\d.]+)\)", path.read_text(encoding="utf-8"), re.M)
            if found:
                return float(found[1])
        raise ValueError(f"{root}: a character states `height_cm`, and the cast states no `world_units_per_metre`")

    @lru_cache(maxsize=None)
    def record(self, character_id: str) -> dict:
        character = self.characters[character_id]
        manifest = character.get("manifest")
        path = self.files.get(manifest) or character.pack.root / (manifest or "")
        if not path.is_file():
            raise ValueError(f"{character_id}: published sheet {manifest!r} is missing; run scripts/setup/generated_content.sh")
        records = ron_load(path.read_text())
        if not isinstance(records, list) or not records:
            raise ValueError(f"{character_id}: {path} has no sheet record")
        return without_some(records[0])

    @lru_cache(maxsize=None)
    def pose_box(self, character_id: str) -> dict:
        record = self.record(character_id)
        metrics = record.get("body_metrics") or {}
        animations = metrics.get("animations") or {}
        box = None
        for row in record.get("rows") or []:
            name = row.get("animation")
            if name in REST_ROWS:
                box = ((animations.get(name) or {}).get("hurtbox") or {}).get("bbox")
                if box:
                    break
        box = box or metrics.get("body_pixel_bbox")
        if not box or not box.get("w") or not box.get("h"):
            raise ValueError(f"{character_id}: published sheet has no body dimensions")
        return box

    @lru_cache(maxsize=None)
    def body_pixels(self, character_id: str) -> tuple[float, float]:
        metrics = self.record(character_id).get("body_metrics") or {}
        parts = metrics.get("body_pixel_parts") or []
        if parts:
            return (max(p["x"] + p["w"] for p in parts) - min(p["x"] for p in parts),
                    max(p["y"] + p["h"] for p in parts) - min(p["y"] for p in parts))
        box = self.pose_box(character_id)
        return float(box["w"]), float(box["h"])

    def pose_pixels(self, character_id: str) -> tuple[float, float]:
        box = self.pose_box(character_id)
        return float(box["w"]), float(box["h"])

    @lru_cache(maxsize=None)
    def scale(self, character_id: str) -> float:
        character = self.characters[character_id]
        posed = character.get("posed_body")
        body_w, body_h = self.pose_pixels(character_id) if posed else self.body_pixels(character_id)
        if isinstance(posed, dict):
            kind, args = next(iter(posed.items()))
            if kind == "SameAs":
                return self.scale(args[0])
            if kind == "WorldPerPixel":
                return float(args[0])
            if kind == "Width":
                return float(args[0]) / body_w
            if kind == "TimesAsWideAs":
                return float(args[0]) * self.pose_pixels(args[1])[0] * self.scale(args[1]) / body_w
            raise ValueError(f"{character_id}: unknown body scale {posed!r}")
        height = character.get("standing_height")
        if height is None and character.get("height_cm") is not None:
            height = float(character.get("height_cm")) * self.units_per_metre(character.pack.root) / 100
        if height is None and character.get("body_kind", "Standard") == "Standard":
            height = 48.0
        if height is not None:
            return float(height) / body_h
        record = self.record(character_id)
        placement = 48 if (character.get("tier") or "MainHall") == "MainHall" else 80
        tuning = character.get("sprite_tuning") or {}
        record_tuning = record.get("tuning") or {}
        collision_scale = record_tuning.get("collision_scale", tuning.get("collision_scale", 1.5))
        return placement * float(collision_scale) / max(float(record["frame_height"]), 1.0)

    def flies(self, character_id: str) -> bool:
        """Whether gravity leaves the body where the room puts it."""
        locomotion = without_some(self.characters[character_id].get("locomotion")) or {}
        return locomotion.get("baseline_free_flight") is True

    def feet_y(self, character_id: str) -> float:
        """The pixel row of the frame that the room puts at the spawn's foot."""
        record = self.record(character_id)
        anchor = (record.get("body_metrics") or {}).get("feet_anchor_norm") or {}
        return float(record["frame_height"]) * (0.5 - float(anchor.get("y", -0.5)))

    def drawn_bottom(self, character_id: str) -> float:
        """The lowest pixel row drawn while the character rests. The art of a
        flyer can hang below its body (roots, a tail, a cloud)."""
        record = self.record(character_id)
        for row in record.get("rows") or []:
            if row.get("animation") in REST_ROWS and row.get("rects"):
                return max(float((rect.get("off") or (0, 0))[1]) + float(rect["h"]) for rect in row["rects"])
        return float(record["frame_height"])

    def exhibit(self, character_id: str) -> Exhibit:
        character = self.characters[character_id]
        record = self.record(character_id)
        scale = self.scale(character_id)
        frame_width = float(record["frame_width"])
        metrics = record.get("body_metrics") or {}
        if character.get("posed_body"):
            box = self.pose_box(character_id)
            anchor_x = float(box["x"]) + float(box["w"]) / 2
        else:
            anchor = metrics.get("feet_anchor_norm") or {}
            anchor_x = frame_width * (0.5 + float(anchor.get("x", 0.0)))
        width = grid_up(2 * max(anchor_x, frame_width - anchor_x) * scale + GAP_X)
        height = grid_up(max(MIN_ROW_HEIGHT, float(record["frame_height"]) * scale + GAP_Y))
        spawn = (32, 48) if (character.get("tier") or "MainHall") == "MainHall" else (48, 80)
        lift = 0
        if self.flies(character_id):
            feet = self.feet_y(character_id)
            lift = grid_up(max(0.0, self.drawn_bottom(character_id) - feet) * scale + HOVER)
            height = max(height, grid_up(lift + feet * scale + GAP_Y))
        return Exhibit(character_id, width, height, *spawn, lift)


def pack_rows(exhibits: list[Exhibit], available: int, first_available: int) -> list[list[Exhibit]]:
    """Put similarly sized exhibits together and keep each row within its width."""
    ordered = sorted(exhibits, key=lambda e: (math.ceil(e.height / 96),))
    rows: list[list[Exhibit]] = [[]]
    used = 0
    for exhibit in ordered:
        limit = first_available if len(rows) == 1 else available
        if rows[-1] and used + exhibit.width > limit:
            rows.append([])
            used = 0
        rows[-1].append(exhibit)
        used += exhibit.width
    return rows
