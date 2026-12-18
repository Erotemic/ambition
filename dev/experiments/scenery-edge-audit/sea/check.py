"""Edge-region occlusion checks for placed scenery cards.

A "marked region" is a normalized rectangle of a card's box, v down from the
texture top — the same convention the authored `cover`/`core` fields use. For
each region the checker projects it through the production camera into the
pick buffer of `audit_render` and classifies every pixel:

  self      the card's own opaque art wins the pixel (edge visible)
  other     a nearer card covers it (name the covering kind)
  terrain   a terrain solid / one-way platform covers it
  clear     nothing opaque wins (the card's own art is transparent there, or
            the region sits outside every surface)

The verdict for a placement follows from the hidden fraction of its marked
regions; the checker reports the fraction, the occluder breakdown and the
per-region rows so a human can audit the decision.
"""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


@dataclass
class Region:
    rect: tuple[float, float, float, float]  # u0, v0, u1, v1 normalized, v down
    note: str = ''


@dataclass
class CardAnnotation:
    iid: str
    kind: str
    room: str
    regions: list[Region] = field(default_factory=list)
    source: str = 'manual'  # 'cover' | 'core' | 'manual' | 'seeded'

    def to_json(self) -> dict:
        return {'iid': self.iid, 'kind': self.kind, 'room': self.room,
                'source': self.source,
                'regions': [{'rect': list(r.rect), 'note': r.note} for r in self.regions]}


def seed_from_card(rec) -> CardAnnotation:
    """Seed marked regions from the card's authored cover/core rectangles."""
    regions = []
    for r in getattr(rec, 'cover', []) or []:
        regions.append(Region(tuple(r), 'cover'))
    for r in getattr(rec, 'core', []) or []:
        regions.append(Region(tuple(r), 'core'))
    return CardAnnotation(rec.iid, rec.kind, rec.room, regions, 'cover')


def _bilinear(corners: np.ndarray, u: float, v: float) -> np.ndarray:
    """World point at normalized box coords (u right, v down) of a card quad."""
    c0, c1, c2, c3 = corners  # (0,0) (1,0) (1,1) (0,1)
    top = c0 * (1 - u) + c1 * u
    bottom = c3 * (1 - u) + c2 * u
    return top * (1 - v) + bottom * v


def region_screen_quad(sp, cam, corners: np.ndarray, rect: tuple[float, float, float, float],
                       resolution: tuple[int, int]) -> np.ndarray:
    u0, v0, u1, v1 = rect
    pts = [_bilinear(corners, u, v) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
    xy, _ = cam.project(np.asarray(pts), resolution)
    return xy


def check_region(sp, cam, render, corners: np.ndarray, rect: tuple[float, float, float, float],
                 own_number: int, resolution: tuple[int, int]) -> dict:
    """Classify every pixel of one marked region in the pick buffer."""
    xy = region_screen_quad(sp, cam, corners, rect, resolution)
    w, h = resolution
    # Rasterize the projected quad as a pixel mask.
    mask_img = Image.new('1', (w, h), 0)
    draw = ImageDraw.Draw(mask_img)
    poly = [(float(x), float(y)) for x, y in xy]
    draw.polygon(poly, fill=1)
    mask = np.asarray(mask_img) > 0
    if not mask.any():
        return {'region': list(rect), 'pixels': 0, 'hidden_fraction': None,
                'note': 'off-screen or degenerate'}
    pick = render.pick
    win = pick[mask]
    total = int(win.size)
    self_px = int((win == own_number).sum())
    zero = int((win == 0).sum())
    other = win[(win != 0) & (win != own_number)]
    occluders: dict[str, int] = {}
    for n in np.unique(other):
        label = render.numbers.get(int(n), ('unknown', str(n), ''))
        if label[0] == 'card':
            key = f'card:{label[2] or label[1]}'
        elif label[0] == 'solid':
            key = f'terrain:{label[1]}'
        else:
            key = 'unknown'
        occluders[key] = occluders.get(key, 0) + int((other == n).sum())
    covered = total - self_px - zero
    return {
        'region': list(rect), 'pixels': total,
        'self_fraction': round(self_px / total, 4),
        'transparent_fraction': round(zero / total, 4),
        'hidden_fraction': round(covered / total, 4),
        'occluders': dict(sorted(occluders.items(), key=lambda kv: -kv[1])),
    }


def check_card(sp, cam, render, rec, annotation: CardAnnotation,
               resolution: tuple[int, int], hidden_threshold: float = 0.5) -> dict:
    """Full check of one annotated card: per-region rows plus a verdict."""
    own_number = next((r['number'] for r in render.rows
                       if r['id'] == annotation.iid), None)
    corners = np.asarray(rec.corners, dtype=float)
    rows = []
    for reg in annotation.regions:
        row = check_region(sp, cam, render, corners, reg.rect, own_number, resolution)
        row['note'] = reg.note
        rows.append(row)
    scored = [r for r in rows if r['hidden_fraction'] is not None]
    if not scored:
        verdict = 'unverifiable'
    else:
        worst = max(scored, key=lambda r: r['hidden_fraction'])
        frac = worst['hidden_fraction']
        verdict = 'covered' if frac >= hidden_threshold else (
            'borderline' if frac >= 0.15 else 'visible')
    return {'iid': annotation.iid, 'kind': annotation.kind, 'verdict': verdict,
            'worst_hidden_fraction': max((r['hidden_fraction'] or 0) for r in rows),
            'regions': rows}