"""Synthetic known-truth witness for the edge-visibility classifier.

The floating sweep found no naturally floating-visible placement across all
fantasy levels, so the bad class needs a constructed control. This builds a
tiny scene in memory (no authored content touched): terrain plus three tree
quads with known geometry, and classifies each against its constructed truth.

Cards are opaque quads (the witness tests projection/depth/occlusion logic,
not art). Expected verdicts:

    planted    foot meets terrain, gap 0            -> attached_geometric
    floating   foot 150 above terrain, clear behind -> floating_visible_gap
    concealed  foot 150 above terrain, seam covered
               by a nearer opaque card              -> floating_concealed
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

from asset_index import scene_preview as sp  # noqa: E402
import audit as A  # noqa: E402
from sea.driver import audit_render  # noqa: E402
from sea.room import CardRecord  # noqa: E402

RES = (640, 360)
VIEW_HEIGHT = 500.0
TREE_KIND = 'fantasy_forest_old_oak'
COVER_KIND = 'fantasy_cave_granite_eroded_roof'  # non-ground nearer art


def _quad(x0, y0, x1, y1, z):
    """World-space quad corners (Y up), ordered (0,0)(1,0)(1,1)(0,1)."""
    return [[x0, y1, z], [x1, y1, z], [x1, y0, z], [x0, y0, z]]


def _box_from(corners):
    xs = [p[0] for p in corners]
    ys = [-p[1] for p in corners]
    return (min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys))


def _card(iid, kind, corners, depth, color):
    w, h = 64, 64
    image = Image.new('RGBA', (w, h), color + (255,))
    return CardRecord(
        iid=iid, kind=kind, room='synthetic', box=_box_from(corners),
        depth=depth, plane='xy', paint=0, opacity=1.0, repeat=(1, 1),
        flip=False, clip=None, haze=0.0, corners=corners, image=image,
    )


GREEN = (60, 140, 60)
GRAY = (120, 120, 130)


def build_room() -> dict:
    cards = [
        # planted: foot at world y=0, touching the terrain top.
        _card('planted', TREE_KIND, _quad(200, 0, 400, 300, 0.0), 0.0, GREEN),
        # floating: foot 150 above terrain, clear space behind the seam.
        _card('floating', TREE_KIND, _quad(700, 150, 900, 450, 0.0), 0.0, GREEN),
        # concealed: foot 150 above terrain, seam covered by nearer card.
        _card('concealed', TREE_KIND, _quad(1000, 150, 1200, 450, 0.0), 0.0, GREEN),
        # cover: nearer (z=50), opaque, non-ground, spans the concealed seam.
        _card('cover', COVER_KIND, _quad(950, 100, 1250, 200, 50.0), 50.0, GRAY),
    ]
    overlay = [{'kind': 'Solid', 'rect': [0, 0, 1300, 300], 'z': 0.0}]
    return {'cards': cards, 'overlay': overlay, 'level': (1300, 800),
            'room': 'synthetic', 'camera': {}}


# (iid, camera center, geometric gap, expected verdict)
CASES = [
    ('planted', (300, 150), 0.0, 'attached_geometric'),
    ('floating', (800, 300), 150.0, 'floating_visible_gap'),
    ('concealed', (1100, 300), 150.0, 'floating_concealed'),
]


def main() -> None:
    room = build_room()
    annotations = A.load_annotations()
    ann = annotations[TREE_KIND]
    failures = 0
    for iid, (cx, cy), gap, expected in CASES:
        idx = next(i for i, c in enumerate(room['cards']) if c.iid == iid)
        rec = room['cards'][idx]
        cam = sp.Camera(target=(cx, cy), view_height=VIEW_HEIGHT,
                        fov=22.0, projection='perspective')
        render = audit_render(REPO, room, camera=cam, resolution=RES)
        out = A.classify(sp, cam, render, rec, idx, ann, RES, geometric_gap=gap)
        got = out['outcome']
        ok = got == expected
        failures += (not ok)
        probe = out.get('probe', {})
        print(f"{'PASS' if ok else 'FAIL'} {iid:10} expected={expected:22} "
              f"got={got:22} probe_empty={probe.get('empty_fraction')} "
              f"ground={probe.get('ground_fraction')} "
              f"covers={probe.get('covered_by')}")
    print(f'\n{len(CASES) - failures}/{len(CASES)} witness cases match truth')
    sys.exit(1 if failures else 0)


if __name__ == '__main__':
    main()