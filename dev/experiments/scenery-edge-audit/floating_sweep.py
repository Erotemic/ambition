"""Sweep every fantasy fringe/tree/drape placement for a naturally floating one.

Each card gets a camera that frames it (card center clamped into the room);
cameras are deduped so each room renders once per distinct view. Classify the
seam probe and report placements whose probe shows clear space — the
floating_visible_gap candidates the audit exists to find.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

from asset_index import scene_preview as sp  # noqa: E402
import audit as A  # noqa: E402
from sea.room import room_records  # noqa: E402
from sea.driver import audit_render  # noqa: E402
from sea.ldtk import load_world  # noqa: E402

RES = (640, 360)
KIND_WORDS = ('fringe', 'tree', 'drape', 'oak', 'fir', 'birch', 'pine', 'scrub', 'brush')


def main() -> None:
    world = load_world(str(REPO / 'game/ambition_map_assets/'
                             'ambition_content/worlds/fantasy.ldtk'))
    annotations = A.load_annotations()
    view_heights = A.load_view_heights()
    hits = []
    scanned = 0
    for level in world['levels']:
        lid = level['identifier']
        recs = room_records(REPO, 'fantasy', lid)
        if not recs['cards']:
            continue
        W, H = recs['level']
        vh = view_heights.get(lid, A.DEFAULT_VIEW_HEIGHT)
        vp_w = vh * RES[0] / RES[1]
        vp_h = vh

        # Group in-bounds fringe/tree/drape cards by their framing camera.
        by_cam: dict[tuple, list] = {}
        for idx, rec in enumerate(recs['cards']):
            if not rec.image:
                continue
            kind = (rec.kind or '').lower()
            if not any(wd in kind for wd in KIND_WORDS):
                continue
            if rec.kind not in annotations:
                continue  # no marked regions for this kind
            x, y, w, h = rec.box
            if x < 0 or y < 0 or x + w > W or y + h > H:
                continue  # out of bounds under RoomBounds clamp
            scanned += 1
            ccx = x + w / 2
            ccy = -(y + h / 2)  # world y is up
            cam_x = W / 2 if W <= vp_w else min(max(ccx, vp_w / 2), W - vp_w / 2)
            cam_y = -H / 2 if H <= vp_h else min(max(ccy, -H + vp_h / 2), -vp_h / 2)
            key = (round(cam_x), round(cam_y))
            by_cam.setdefault(key, (cam_x, cam_y, []))[2].append((idx, rec))

        for cam_x, cam_y, group in by_cam.values():
            cam = sp.Camera(target=(cam_x, cam_y), view_height=vh,
                            fov=22.0, projection='perspective')
            render = audit_render(REPO, recs, camera=cam, resolution=RES)
            for idx, rec in group:
                ann = annotations[rec.kind]
                res = A.classify(sp, cam, render, rec, idx, ann, RES)
                probe = res.get('probe', {})
                if probe.get('empty_fraction', 0.0) > 0.5:
                    hits.append((lid, rec.iid, rec.kind, probe['empty_fraction'],
                                 probe.get('covered_by'), res['outcome']))
                    print(f'FLOATING? {lid} {rec.iid} {rec.kind} '
                          f'empty={probe["empty_fraction"]:.2f} '
                          f'covers={probe.get("covered_by")} '
                          f'outcome={res["outcome"]}', flush=True)
    print(f'\nswept {scanned} in-bounds fringe/tree/drape cards; '
          f'{len(hits)} floating candidates')


if __name__ == '__main__':
    main()