"""Main audit: sample reachable camera positions, classify each placement.

For every calibration placement the audit samples camera centers across the
room (the follow camera pans with the player and clamps to room bounds), and
at each center where the card is on screen it classifies the placement into
one of three outcomes:

  attached             the attach band meets ground or nearer art on screen
  floating_visible_gap the probe outside the attach edge shows background:
                       the separation is visible to the player
  floating_concealed   the separation is covered by nearer opaque art

The geometric attachment gap (world-space distance from the attach band to
terrain solids, from candidates.json) is reported alongside: geometric vs
apparent attachment are different facts (plan section 4).

Writes audit_report.json. Read-only with respect to authored content.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / 'tools' / 'ambition_editor'))

from sea.room import room_records
from sea.driver import audit_render
from sea.check import check_region
from asset_index import scene_preview as sp

DEFAULT_VIEW_HEIGHT = 320.0    # world units; design-view readability floor
AUDIT_RESOLUTION = (960, 540)  # same 16:9 aspect as the gameplay viewport
GRID = (5, 4)                  # camera-center samples across the room


def load_view_heights() -> dict:
    """Per-room gameplay view height from engine snapshots (view_heights.py)."""
    path = HERE / 'view_heights.json'
    if not path.exists():
        return {}
    return {k: v['view_height'] for k, v in json.loads(path.read_text()).items()}


def load_annotations() -> dict:
    return json.loads((HERE / 'annotations.json').read_text())['kinds']


def sample_centers(room: dict, view_height: float, grid=GRID) -> list[tuple[float, float]]:
    """Camera-center targets across the room, clamped like the follow camera."""
    W, H = room['level']
    aspect = AUDIT_RESOLUTION[0] / AUDIT_RESOLUTION[1]
    vp_w = view_height * aspect
    vp_h = view_height
    xs = [W / 2] if W <= vp_w else np.linspace(vp_w / 2, W - vp_w / 2, grid[0])
    ys = [-H / 2] if H <= vp_h else np.linspace(-H + vp_h / 2, -vp_h / 2, grid[1])
    return [(float(x), float(y)) for x in xs for y in ys]


def _mask_for_quad(sp, cam, corners: np.ndarray, res) -> np.ndarray:
    xy, _ = cam.project(corners, res)
    img = Image.new('1', res, 0)
    ImageDraw.Draw(img).polygon([(float(x), float(y)) for x, y in xy], fill=1)
    return np.asarray(img) > 0


def probe_world_rect(rec, ann) -> np.ndarray:
    """World-space probe band just outside the attach edge, spanning the
    attach band's u range."""
    x0, y0, w, h = rec.box          # room units, y down
    band = ann['attach']['band']    # [u0, v0, u1, v1]
    pu0, pu1 = band[0], band[2]
    side = ann['probe']['side']
    ph = ann['probe']['height']
    px0 = x0 + pu0 * w
    px1 = x0 + pu1 * w
    if side == 'below':
        wy_top = -(y0 + h)          # world y of the box bottom edge
        corners = np.array([
            [px0, wy_top, rec.depth], [px1, wy_top, rec.depth],
            [px1, wy_top - ph, rec.depth], [px0, wy_top - ph, rec.depth],
        ])
    else:  # above
        wy_top = -y0                # world y of the box top edge
        corners = np.array([
            [px0, wy_top + ph, rec.depth], [px1, wy_top + ph, rec.depth],
            [px1, wy_top, rec.depth], [px0, wy_top, rec.depth],
        ])
    return corners


GEOMETRIC_ATTACH_TOL = 2.0  # world units; below this the foot touches ground

# Card kinds whose art reads as ground: a foot meeting one of these is an
# apparent attachment even without 3D contact with a collision solid.
GROUND_KIND_PARTS = ('floor', 'verge', 'bank', 'meadow', 'ground', 'grass', 'path')


def _is_ground_kind(kind: str) -> bool:
    return ('fringe' not in kind
            and any(p in kind for p in GROUND_KIND_PARTS))


def classify(sp, cam, render, rec, idx, ann, res, geometric_gap=None) -> dict:
    """Classify one placement at one camera center.

    Outcome (the attachment story):
      attached_geometric   the attach band touches terrain in world space
      attached_apparent    it does not, but the probe meets ground/nearer art
      floating_visible_gap it does not, and the separation is visible
      floating_concealed   it does not, but nearer opaque art covers the seam
    Visibility is an orthogonal note: whether the attach band and the marked
    edges are actually on screen and uncovered at this camera.
    """
    own = render.card_numbers[idx]
    corners = np.asarray(rec.corners, dtype=float)
    # Is the card on screen at all for this camera?
    try:
        quad, _ = cam.project(corners, res)
    except ValueError:
        return {'outcome': 'off-screen', 'reason': 'near-plane'}
    if quad[:, 0].max() < 0 or quad[:, 0].min() > res[0] or \
       quad[:, 1].max() < 0 or quad[:, 1].min() > res[1]:
        return {'outcome': 'off-screen', 'reason': 'outside-viewport'}
    if own <= 0:
        return {'outcome': 'no-art', 'reason': 'card not drawn'}

    out = {'outcome': None}
    # 1. Attach band: is it visible, or covered by nearer art?
    band_rect = tuple(ann['attach']['band'])
    band = check_region(sp, cam, render, corners, band_rect, own, res)
    out['attach_band'] = {'self_fraction': band.get('self_fraction'),
                          'hidden_fraction': band.get('hidden_fraction'),
                          'occluders': list(band.get('occluders', {}))[:3]}
    # 2. Probe outside the attach edge.
    probe_corners = probe_world_rect(rec, ann)
    pmask = _mask_for_quad(sp, cam, probe_corners, res)
    if not pmask.any():
        # The probe is entirely off screen for this camera: the attachment
        # story cannot be judged here. Not "uncertain art" — insufficient view.
        out['outcome'] = 'probe_offscreen'
        out['attach_visible'] = (band.get('self_fraction') or 0.0) > 0.2
        return out
    if pmask.any():
        win = render.pick[pmask]
        total = int(win.size)
        empty = int((win == 0).sum())
        other = win[win != 0]
        kinds: dict[str, int] = {}
        cover_kinds: dict[str, int] = {}
        ground_px = 0
        for n in np.unique(other):
            label = render.numbers.get(int(n), ('unknown',))
            if label[0] == 'solid':
                key = 'terrain'
                ground_px += int((other == n).sum())
            elif label[0] == 'card':
                key = f'card:{label[2]}'
                cover_kinds[label[2]] = cover_kinds.get(label[2], 0) + int((other == n).sum())
                if _is_ground_kind(label[2]):
                    ground_px += int((other == n).sum())
            else:
                key = 'unknown'
            kinds[key] = kinds.get(key, 0) + int((other == n).sum())
        out['probe'] = {'empty_fraction': round(empty / total, 4),
                        'covered_by': kinds,
                        'ground_fraction': round(ground_px / total, 4),
                        'cover_card_kinds': dict(sorted(cover_kinds.items(), key=lambda kv: -kv[1])[:4])}
    # 3. Edge exposure.
    edges = []
    for rect in ann.get('edges', []):
        r = check_region(sp, cam, render, corners, tuple(rect), own, res)
        edges.append({'rect': list(rect), 'hidden_fraction': r.get('hidden_fraction'),
                      'self_fraction': r.get('self_fraction')})
    out['edges'] = edges

    # Outcome: geometric attachment first, then the screen story. A foot that
    # meets ground-like art (verge/floor/bank cards or terrain) is an apparent
    # attachment; a seam covered by arbitrary nearer art is floating_concealed.
    band_hidden = band.get('hidden_fraction') or 0.0
    probe = out.get('probe', {})
    probe_empty = probe.get('empty_fraction', 0.0)
    probe_ground = probe.get('ground_fraction', 0.0)
    if geometric_gap is not None and geometric_gap <= GEOMETRIC_ATTACH_TOL:
        out['outcome'] = 'attached_geometric'
    elif probe_empty > 0.5:
        out['outcome'] = 'floating_visible_gap'
    elif probe_ground >= 0.5:
        out['outcome'] = 'attached_apparent'
    elif band_hidden >= 0.6:
        out['outcome'] = 'floating_concealed'
    else:
        out['outcome'] = 'uncertain'
    # Visibility note: is the attach band and the marked edges actually seen?
    out['attach_visible'] = (band.get('self_fraction') or 0.0) > 0.2
    scored = [e for e in edges if e.get('hidden_fraction') is not None]
    if scored:
        out['edge_hidden_mean'] = round(
            sum(e['hidden_fraction'] for e in scored) / len(scored), 4)
        out['edge_self_mean'] = round(
            sum(e.get('self_fraction') or 0.0 for e in scored) / len(scored), 4)
    return out


def main() -> None:
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument('--room', help='audit only this room (parallel runs)')
    ap.add_argument('--tag', default='', help='suffix for the report file')
    args = ap.parse_args()

    calib = json.loads((HERE / 'calibration.json').read_text())
    if args.room:
        calib = [c for c in calib if c['room'] == args.room]
    annotations = load_annotations()
    view_heights = load_view_heights()
    gaps = {(c['room'], c['iid']): c['gap'] for c in json.loads((HERE / 'candidates.json').read_text())}

    rooms: dict[str, dict] = {}
    report = []
    for n, place in enumerate(calib, 1):
        room_id = place['room']
        if room_id not in rooms:
            rooms[room_id] = room_records(REPO, 'fantasy', room_id)
        room = rooms[room_id]
        ann = annotations.get(place['kind'])
        if ann is None:
            report.append({'room': room_id, 'iid': place['iid'], 'kind': place['kind'],
                           'error': 'no annotation'})
            continue
        idx = next(i for i, c in enumerate(room['cards']) if c.iid == place['iid'])
        rec = room['cards'][idx]
        gap = gaps.get((room_id, place['iid']))
        view_height = view_heights.get(room_id, DEFAULT_VIEW_HEIGHT)
        res = AUDIT_RESOLUTION
        corners = np.asarray(rec.corners, dtype=float)
        samples = []
        offscreen = 0
        centers = sample_centers(room, view_height)
        for cx, cy in centers:
            cam = sp.Camera(target=(cx, cy), view_height=view_height,
                            fov=22.0, projection='perspective')
            # Cheap analytic visibility pre-check: skip the full render when the
            # card's quad misses the viewport entirely.
            try:
                quad, _ = cam.project(corners, res)
                if quad[:, 0].max() < -64 or quad[:, 0].min() > res[0] + 64 or \
                   quad[:, 1].max() < -64 or quad[:, 1].min() > res[1] + 64:
                    offscreen += 1
                    continue
            except ValueError:
                offscreen += 1
                continue
            render = audit_render(REPO, room, camera=cam, resolution=res)
            outcome = classify(sp, cam, render, rec, idx, ann, res, geometric_gap=gap)
            if outcome['outcome'] in ('off-screen', 'probe_offscreen'):
                offscreen += 1
            else:
                samples.append(outcome)
        onscreen = len(samples)
        counts: dict[str, int] = {}
        for s in samples:
            counts[s['outcome']] = counts.get(s['outcome'], 0) + 1
        # Exposure: share of on-screen samples where a separation is visible.
        exposure = round(counts.get('floating_visible_gap', 0) / onscreen, 3) if onscreen else None
        if not onscreen:
            verdict = 'never-on-screen'
        elif counts.get('floating_visible_gap', 0) > onscreen / 2:
            verdict = 'floating_visible_gap'
        elif counts.get('attached_geometric', 0) + counts.get('attached_apparent', 0) > onscreen / 2:
            verdict = 'attached'
        elif counts.get('floating_concealed', 0) > onscreen / 2:
            verdict = 'floating_concealed'
        else:
            verdict = 'mixed'
        report.append({
            'room': room_id, 'iid': place['iid'], 'kind': place['kind'],
            'hypothesis': place['hypothesis'],
            'geometric_gap': gap,
            'onscreen_samples': onscreen, 'offscreen_samples': offscreen,
            'total_samples': len(centers), 'view_height': view_height,
            'outcome_counts': counts, 'verdict': verdict, 'exposure': exposure,
            'sample_details': samples[:6],
        })
        print(f"[{n}/{len(calib)}] {room_id}:{place['iid']} ({place['kind']}) "
              f"gap={gap} -> {verdict} exposure={exposure} {counts}")

    out = HERE / f'audit_report{args.tag}.json'
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(f'wrote {out}')


if __name__ == '__main__':
    main()