"""The parts of a town: drawn houses that are a climb, residents at their posts,
and the homes that they go to at night. The generators of the towns
(`game/ambition_map_assets/ambition_content/generators/`) share it.

A town's art gives the frame and the walks of each of its pieces
(`export_pieces.py` of the generator writes them from the sprite renderer).
A resident's days are in `npc_lives.ron`; the marks here are its places."""
from __future__ import annotations

import json
from pathlib import Path

from district_kit import entity, ledge, prop, resident, sign
from district_scenery import body_box, piece


def unseen(line):
    """A block that the art draws: it draws nothing itself."""
    return line.replace("fields: ( ", 'fields: ( color: "#00000000", ', 1)


def words(name, x, floor, text, up=250):
    return sign(name, round(x), floor - up, text, max(160, min(640, len(text) * 10)))


def chest(name, reward, x, floor):
    return entity("ChestSpawn", x - 38, floor - 58, 76, 58, name=name, reward=reward)


def spot(name, x, floor):
    """A mark with no text: a place that a routine names (`npc_lives.ron`)."""
    return entity("DebugLabel", round(x), floor - 1, 1, 1, name=name, category="Custom")


def scaled(kind, x, floor, high, n=0):
    """An existing prop, `high` tall, its foot on `floor`."""
    _x, _y, bw, bh = body_box(kind)
    w = bw * high / bh
    return prop(f"{kind}_{n or round(x)}", kind, round(x - w / 2), floor - high, round(w), high)


COTS = ("canvas", "slate", "rust", "plum", "moss")


class Town:
    """The pieces of a town's art, and the names of its people. `pieces` is the
    generator's `pieces.json`, `art` the prefix of the sprites, `people` the
    prefix of the marks and the dialogue nodes (`npc_<people>_<who>`). A town
    whose houses come from other art has no `pieces`."""

    def __init__(self, pieces: Path | None, art: str, people: str):
        self.pieces = json.loads(pieces.read_text()) if pieces else {}
        self.prefix, self.people = art, people

    def art(self, kind, x, y, n=0):
        """A piece with the middle of its foot at `x`, `y`."""
        x0, y0, _x1, _y1 = self.pieces[kind]["frame"]
        return piece(f"{self.prefix}_{kind}", x + x0, y + y0, name=f"{kind}_{n or round(x)}")

    def house(self, kind, x, floor, name=""):
        """A building: its picture, its walks, and the name on its board."""
        e = [self.art(kind, x, floor)]
        for i, (a, b, up) in enumerate(self.pieces[kind]["walks"]):
            x0, x1 = -(-(x + a) // 16) * 16, (x + b) // 16 * 16
            e.append(unseen(ledge(f"{kind}_{round(x)}_walk_{i}", x0, floor - up, x1 - x0)))
        if name:
            # The board is on the side that the first balcony is not on.
            half = self.pieces[kind]["frame"][2] - 32
            side = -1 if self.pieces[kind]["walks"][0][0] < 0 else 1
            e.append(sign(f"{kind}_name", round(x + side * (half + 12) / 2), floor - 156, name, half - 20))
        return e

    def lives(self, who, x, floor, round_x, *, talk="", brain="walks_to_town", h=64):
        """A resident at their post, with the two marks of their round."""
        own = f"{self.people}_{who}"
        return [resident(f"npc_{own}", talk or own, x, floor, brain=brain, h=h), spot(f"{own}_post", x, floor), spot(f"{own}_round", round_x, floor)]

    def beds(self, people, x0, floor, step=132):
        """A cot for each of `people`, the first at `x0`."""
        return [prop(f"{self.people}_{who}_cot", f"lodging_cot_{COTS[i % 5]}", x0 + i * step, floor - 42, 104, 42, draw="Structure", breakable=False)
                for i, who in enumerate(people)]

    def evenings(self, people, x0, floor, step=72):
        """Where each of `people` is after supper."""
        return [spot(f"{self.people}_{who}_evening", x0 + i * step, floor) for i, who in enumerate(people)]
