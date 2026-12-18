"""Annotated capture_scene screenshots for calibration controls and offenders.

For one placement: put the player near the card, capture the production
perspective view with --art-snapshot (the snapshot carries the real camera
center and visible size), project the card's box and its marked regions with
the production fronto-parallel perspective model, and draw them on the shot:

  red    attachment band (the seam that must meet ground)
  yellow marked edge regions (exposure is measured here)
  green  the gap probe just outside the attach edge

Also prints an alignment score: how much of the card's sheet art colour
actually lands inside the predicted quad, which detects a mis-set projection
before the images are trusted.

Usage: python3 capture_overlay.py ROOM IID [--out DIR] [--warmup 60]
"""
from __future__ import annotations

import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))

from sea.room import room_records
from sea.ldtk import load_world

FOV_DEG = 22.0
CAPTURE_RES = (1440, 810)


def card_box_room(rec) -> tuple[float, float, float, float]:
    return rec.box  # x, y (room, y down), w, h


def project_point(x: float, y: float, z: float, cam: dict, res=CAPTURE_RES) -> tuple[float, float]:
    """Production fronto-parallel perspective projection, room coords (y down).

    cam: {'center': [cx, cy], 'visible_size': [vw, vh], 'fov_deg': 22}.
    Screen px: x right, y down; depth z toward the viewer magnifies by D/(D-z).
    """
    cx, cy = cam['center']
    vw, vh = cam['visible_size']
    W, H = res
    f = (H / 2.0) / math.tan(math.radians(FOV_DEG / 2.0))  # focal px
    D = vh / (2.0 * math.tan(math.radians(FOV_DEG / 2.0)))  # eye distance
    m = D / (D - z)
    sx = W / 2.0 + (x - cx) * (f / D) * m
    sy = H / 2.0 + (y - cy) * (f / D) * m
    return sx, sy


def uv_to_world(box, u: float, v: float) -> tuple[float, float]:
    x, y, w, h = box
    return x + u * w, y + v * h


def region_quad(box, rect, z, cam, res=CAPTURE_RES):
    u0, v0, u1, v1 = rect
    pts = [uv_to_world(box, u, v) for u, v in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))]
    return [project_point(px, py, z, cam, res) for px, py in pts]


def main() -> None:
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument('room')
    ap.add_argument('iid')
    ap.add_argument('--out', default=None)
    ap.add_argument('--warmup', type=int, default=60)
    args = ap.parse_args()

    out_dir = Path(args.out) if args.out else HERE / 'captures'
    out_dir.mkdir(parents=True, exist_ok=True)

    room = room_records(REPO, 'fantasy', args.room)
    rec = next((c for c in room['cards'] if c.iid == args.iid), None)
    if rec is None:
        sys.exit(f'card {args.iid} not in {args.room}')
    annotations = json.loads((HERE / 'annotations.json').read_text())['kinds']
    ann = annotations.get(rec.kind, {})

    # Player target: the card's centre, so the follow camera frames it.
    x, y, w, h = rec.box
    px, py = x + w / 2, y + h / 2
    cap_png = out_dir / f'{args.room}__{args.iid.replace(":", "_")}.png'
    cmd = [str(REPO / 'target/debug/capture_scene'), args.room, f'{px:.1f},{py:.1f}',
           str(cap_png), f'{CAPTURE_RES[0]}x{CAPTURE_RES[1]}',
           '--renderer', 'perspective', '--warmup', str(args.warmup), '--art-snapshot']
    print('running:', ' '.join(cmd))
    subprocess.run(cmd, check=True, cwd=REPO, capture_output=True)

    # Camera ground truth from the art snapshot; capture_scene writes it next
    # to the png with the shot stem.
    art_path = cap_png.parent / (cap_png.stem + '.0000.art.json')
    if not art_path.exists():
        art_path = cap_png.parent / (cap_png.stem + '.art.json')
    cam_doc = json.loads(art_path.read_text())
    view = cam_doc['views'][0]
    cam = {'center': view['center'], 'visible_size': view['visible_size'],
           'fov_deg': FOV_DEG}
    print('camera:', cam)

    shot = Image.open(cap_png).convert('RGB')
    draw = ImageDraw.Draw(shot)

    # Card box outline.
    box = card_box_room(rec)
    z = rec.depth
    box_quad = region_quad(box, (0, 0, 1, 1), z, cam)
    draw.polygon(box_quad, outline=(255, 255, 255), width=1)

    # Attachment band (red), edges (yellow), probe (green).
    if ann:
        band = ann.get('attach', {}).get('band')
        if band:
            draw.polygon(region_quad(box, band, z, cam), outline=(255, 64, 64), width=3)
        for rect in ann.get('edges', []):
            draw.polygon(region_quad(box, rect, z, cam), outline=(255, 220, 0), width=2)
        probe = ann.get('probe')
        if probe:
            # Probe world rect mirrors audit.probe_world_rect (y-down room coords).
            pu0, pu1 = probe_band_u(ann)
            ph = probe['height']
            if probe['side'] == 'below':
                rect = (pu0, 1.0, pu1, 1.0 + ph / h)
            else:
                rect = (pu0, -ph / h, pu1, 0.0)
            draw.polygon(region_quad(box, rect, z, cam), outline=(64, 255, 64), width=2)

    annotated = cap_png.with_name(cap_png.stem + '.annotated.png')
    shot.save(annotated)
    print('wrote', annotated)

    # Alignment score: sheet art colour vs the pixels inside the predicted quad.
    score = alignment_score(rec, box, z, cam, cap_png)
    print('alignment score (colour overlap in predicted quad):', score)


def probe_band_u(ann) -> tuple[float, float]:
    band = ann.get('attach', {}).get('band', (0, 0, 1, 1))
    return band[0], band[2]


def alignment_score(rec, box, z, cam, cap_png) -> float:
    """Fraction of the capture's predicted-quad pixels that resemble the sheet
    art's colour distribution. A mis-set projection scores near chance."""
    if rec.image is None:
        return 0.0
    quad = np.array(region_quad(box, (0, 0, 1, 1), z, cam))
    x0, y0 = np.floor(quad.min(axis=0)).astype(int)
    x1, y1 = np.ceil(quad.max(axis=0)).astype(int)
    shot = np.asarray(Image.open(cap_png).convert('RGB')).astype(float)
    H, W = shot.shape[:2]
    x0, y0 = max(0, x0), max(0, y0)
    x1, y1 = min(W, x1), min(H, y1)
    if x1 <= x0 or y1 <= y0:
        return 0.0
    patch = shot[y0:y1, x0:x1]
    art = np.asarray(rec.image.convert('RGB')).astype(float)
    # Coarse 4x4x4 colour histogram overlap.
    def hist(a):
        idx = (a // 64).astype(int)
        flat = idx[..., 0] * 16 + idx[..., 1] * 4 + idx[..., 2]
        h = np.bincount(flat.ravel(), minlength=64).astype(float)
        return h / max(h.sum(), 1)
    ha, hp = hist(art), hist(patch)
    return round(float(np.minimum(ha, hp).sum()), 4)


if __name__ == '__main__':
    main()