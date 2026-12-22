"""Play that a prop draws over: a periodic check of the worlds' placements.

The renderer draws every feature (a hazard, a breakable, a pickup, a chest,
a switch, a spawn) over the room's scenery. Only a prop drawn over the cast
draws over them too: one placed with `draw: Enclosure`, or one whose sheet
says `over: Cast` in `prop_sheets.ron` (a cave's vault, a curtain). Such a
prop over a feature hides what can hurt, stop or reward the player.

A feature is COVERED when the prop's drawn box holds at least `--share` of
its box (an Enclosure fills its box; any other prop is drawn at its sheet's
aspect, as `prop_support` reads it). Hazard collision cells count as one
feature per run of cells in a row.

    scripts/checks/play_cover.sh [--world WORLD ...] [--room PREFIX] [--share 0.5]

prints each covered feature (room, the feature, the prop, the share) and
exits 1 if there is any. It is a periodic check, not a gate. It reads boxes,
not pixels: a covered feature can still show through a hole in the art.
"""

from __future__ import annotations

import argparse
import re
import json
import sys
from pathlib import Path

from .prop_support import WORLDS, body_boxes, drawn, fields

REPO = Path(__file__).resolve().parents[3]
PROP_SHEETS = REPO / "game/ambition_content/assets/data/prop_sheets.ron"
#: The entities a player must see: what hurts, stops, carries, rewards,
#: talks or is a way through.
FEATURES = frozenset({
    "DamageVolume", "HazardBlock", "PickupSpawn", "ChestSpawn", "Switch", "EnemySpawn", "BossSpawn",
    "NpcSpawn", "LoadingZone", "PlayerStart", "LockWall", "BreakablePlatform", "BreakablePogoOrb",
    "PogoOrb", "ReboundPad", "GroundItem", "ShrineSpawn", "PortalGunSpawn", "MovingPlatform", "Portal",
})
#: The collision value of a hazard cell (`Collision` IntGrid).
HAZARD_CELL = 5
OVER_CAST = re.compile(r'"([^"]+)"\s*:\s*\([^)]*\bover:\s*Cast\b')


def is_feature(entity) -> bool:
    """Whether a placed entity is a feature the player must see. An edge
    exit is a room's side, not a drawn door: art may cover it."""
    if entity["__identifier"] not in FEATURES or entity["width"] <= 0 or entity["height"] <= 0:
        return False
    return not (entity["__identifier"] == "LoadingZone" and fields(entity).get("activation") == "EdgeExit")


def over_cast_kinds(text: str | None = None) -> set[str]:
    """The prop kinds whose sheet draws them over the cast."""
    return set(OVER_CAST.findall(PROP_SHEETS.read_text() if text is None else text))


def hazard_runs(level) -> list[tuple[float, float, float, float]]:
    """`(x, y, w, h)` of each row run of hazard cells in `level`."""
    out = []
    for li in level.get("layerInstances") or []:
        if li["__type"] != "IntGrid" or li["__identifier"] != "Collision":
            continue
        g, cw, csv = li["__gridSize"], li["__cWid"], li["intGridCsv"]
        for r in range(len(csv) // cw):
            start = None
            for c in range(cw + 1):
                hot = c < cw and csv[r * cw + c] == HAZARD_CELL
                if hot and start is None:
                    start = c
                elif not hot and start is not None:
                    out.append((start * g, r * g, (c - start) * g, g))
                    start = None
    return out


def covers(level, bodies, cast_kinds, share: float):
    """Each covered feature of `level`: `(feature, prop, share)`, both
    described for a report."""
    props, features = [], []
    for li in level.get("layerInstances") or []:
        for e in li.get("entityInstances") or []:
            f = fields(e)
            (x, y), w, h = e["px"], e["width"], e["height"]
            if e["__identifier"] == "Prop":
                kind = str(f.get("kind") or "")
                if f.get("draw") == "Enclosure":
                    props.append(((x, y, w, h), f"{kind} {f.get('name')!r} (Enclosure)"))
                elif kind in cast_kinds:
                    if f.get("draw") in (None, "", "Decoration"):
                        dw, dh = drawn(bodies.get(kind), w, h)
                        props.append(((x + (w - dw) / 2, y + h - dh, dw, dh), f"{kind} {f.get('name')!r} (over: Cast)"))
                    else:
                        props.append(((x, y, w, h), f"{kind} {f.get('name')!r} (over: Cast)"))
            elif is_feature(e):
                features.append(((x, y, w, h), f"{e['__identifier']} {f.get('name') or f.get('id') or e['iid']!r} at {x},{y}"))
    features += [(box, f"hazard cells at {box[0]:.0f},{box[1]:.0f} ({box[2]:.0f} wide)") for box in hazard_runs(level)]
    out = []
    for (fx, fy, fw, fh), what in features:
        for (px, py, pw, ph), prop in props:
            ix = max(0.0, min(fx + fw, px + pw) - max(fx, px))
            iy = max(0.0, min(fy + fh, py + ph) - max(fy, py))
            covered = ix * iy / (fw * fh)
            if covered >= share:
                out.append((what, prop, covered))
    return out


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--world", action="append", help="a world file (default: every world)")
    parser.add_argument("--room", default="", help="only rooms whose id starts with this")
    parser.add_argument("--share", type=float, default=0.5, help="the least share of a feature's box that is covered")
    args = parser.parse_args(argv)
    worlds = [Path(w) for w in args.world] if args.world else sorted(WORLDS.glob("*/worlds/*.ldtk"))
    bodies = body_boxes()
    cast_kinds = over_cast_kinds()
    total = 0
    for world in worlds:
        for level in json.loads(world.read_text())["levels"]:
            if not level["identifier"].startswith(args.room):
                continue
            for what, prop, covered in covers(level, bodies, cast_kinds, args.share):
                total += 1
                print(f"{world.stem}/{level['identifier']}: {what} is {covered:.0%} under {prop}")
    print(f"{total} covered feature(s)")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
