"""Candidate selection for the edge-visibility calibration experiment.

Census the plan's three groups (hillside fringes, one tree kind, root
curtain) across fantasy levels, then screen each placement geometrically:
where does its attachment band sit relative to terrain solids? That screening
is camera-invariant world geometry and seeds the known-good / known-bad /
borderline sets the experiment needs.

Writes candidates.json; never touches authored content.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

from sea.room import room_records
from sea.ldtk import load_world, cards_of

GROUPS = {
    'hill_fringe': lambda k: 'turf_fringe' in k or 'valley_wall' in k,
    'tree': lambda k: 'forest_oak' in k or 'spreading_oak' in k or 'old_oak' in k,
    'root_curtain': lambda k: 'root_drape' in k or 'root_curtain' in k,
}

# Attachment band as a fraction of the card box: tree/trunk attaches at the
# foot (bottom), root drape hangs from its top edge, fringe meets ground at
# its bottom. Band height in box fractions.
ATTACH_BAND = {
    'tree': ('bottom', 0.0, 0.12),
    'root_curtain': ('top', 0.0, 0.10),
    'hill_fringe': ('bottom', 0.0, 0.15),
}


def terrain_solids(room: dict) -> list[tuple[float, float, float, float]]:
    """Solid overlay rects as world-space (x0, y_bottom, x1, y_top), Y up."""
    out = []
    for o in room['overlay']:
        if o['kind'] != 'Solid':
            continue
        x, y, w, h = o['rect']
        out.append((x, y - h, x + w, y))
    return out


def band_rect(rec, group: str) -> tuple[float, float, float, float]:
    """World-space attachment band of a card for its group, Y up."""
    x0, y0, w, h = rec.box  # y0 is room-y (down) of the box top
    side, f0, f1 = ATTACH_BAND[group]
    if side == 'bottom':
        # Band hugging the foot: world y from the box bottom up by f1*h.
        wy0, wy1 = -(y0 + h), -(y0 + h) + f1 * h
    else:
        # Band hugging the top edge: room y from f0*h to f1*h below the top.
        wy0, wy1 = -(y0 + f1 * h), -(y0 + f0 * h)
    return (x0, wy0, x0 + w, wy1)


def gap_to_solids(band, solids) -> tuple[float, str]:
    """Smallest distance from band to any solid rect, and the nearest kind.

    Distance 0 means the band touches or overlaps a solid. Negative is not
    produced; overlap reports 0.
    """
    bx0, by0, bx1, by1 = band
    best = None
    for (sx0, sy0, sx1, sy1) in solids:
        dx = max(sx0 - bx1, bx0 - sx1, 0.0)
        dy = max(sy0 - by1, by0 - sy1, 0.0)
        d = (dx * dx + dy * dy) ** 0.5
        if best is None or d < best[0]:
            best = (d, (sx0, sy0, sx1, sy1))
    if best is None:
        return (float('inf'), None)
    return best


def main() -> None:
    world_path = REPO / 'game/ambition_map_assets/ambition_content/worlds/fantasy.ldtk'
    world = load_world(str(world_path))
    all_cards = cards_of(world)

    # Which rooms hold each group?
    rooms_by_group: dict[str, dict[str, int]] = {g: {} for g in GROUPS}
    for c in all_cards:
        for g, match in GROUPS.items():
            if match(c.kind):
                rooms_by_group[g][c.level] = rooms_by_group[g].get(c.level, 0) + 1
    for g, rooms in rooms_by_group.items():
        top = sorted(rooms.items(), key=lambda kv: -kv[1])[:5]
        print(f'{g}: {top}')

    # Screen the top rooms of each group.
    candidates = []
    for g, rooms in rooms_by_group.items():
        for room_id, _count in sorted(rooms.items(), key=lambda kv: -kv[1])[:3]:
            room = room_records(REPO, 'fantasy', room_id)
            solids = terrain_solids(room)
            for rec in room['cards']:
                if not GROUPS[g](rec.kind):
                    continue
                band = band_rect(rec, g)
                d, nearest = gap_to_solids(band, solids)
                candidates.append({
                    'group': g, 'room': room_id, 'iid': rec.iid, 'kind': rec.kind,
                    'box': list(rec.box), 'depth': rec.depth,
                    'attach_band': list(band),
                    'gap': None if d == float('inf') else round(d, 2),
                    'has_cover': bool(rec.cover), 'skirt': rec.skirt,
                })
    out = HERE / 'candidates.json'
    out.write_text(json.dumps(candidates, indent=2) + '\n')
    print(f'\nwrote {len(candidates)} candidates to {out}')
    # Preview the screening spread.
    for g in GROUPS:
        gaps = sorted(c['gap'] if c['gap'] is not None else 1e9 for c in candidates if c['group'] == g)
        if gaps:
            print(f'{g}: gap min={gaps[0]:.1f} med={gaps[len(gaps)//2]:.1f} max={gaps[-1]:.1f} n={len(gaps)}')


if __name__ == '__main__':
    main()