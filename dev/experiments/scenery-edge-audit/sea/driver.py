"""Depth-composited audit renderer for placed scenery.

Drives the sanctioned offline card-view compositor (`scene_preview`) with the
exact world-space quads from `room_records`, so the audit sees the same
projection and depth rules as the authoring preview. Returns the per-pixel
pick buffer: which object (card or terrain solid) wins each pixel's opaque
depth test. That buffer is the occlusion ground truth for edge audits.
"""
from __future__ import annotations

import sys
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image

_EDITOR = None


def _preview_mod(repo: Path):
    global _EDITOR
    editor = Path(repo) / 'tools' / 'ambition_editor'
    if str(editor) not in sys.path:
        sys.path.insert(0, str(editor))
    from asset_index import scene_preview  # noqa: PLC0415
    return scene_preview


def prepare_image(record, sp) -> Image.Image:
    """Apply repeat/flip/clip exactly as scene_preview.render does for cards."""
    image = record.image.convert('RGBA')
    nx, ny = record.repeat
    if (nx, ny) != (1, 1):
        w, h = image.size
        tiled = Image.new('RGBA', (w * nx, h * ny))
        for iy in range(ny):
            for ix in range(nx):
                tiled.paste(image, (ix * w, iy * h))
        image = tiled
    if record.flip:
        image = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if record.clip:
        x0, y0, x1, y1 = record.clip
        box = (int(x0 * image.width), int(y0 * image.height),
               int(x1 * image.width), int(y1 * image.height))
        clipped = Image.new('RGBA', image.size)
        clipped.paste(image.crop(box), box[:2])
        image = clipped
    return image


SOLID_COLOR = (96, 104, 112, 255)
ONEWAY_COLOR = (96, 104, 112, 160)


@dataclass
class AuditRender:
    pick: np.ndarray          # uint32 (h, w); 0 = background, else object number
    eye: np.ndarray           # float eye depth per pixel
    numbers: dict             # object number -> ('card', iid) | ('solid', kind, rect)
    rows: list                # per-object report rows
    resolution: tuple[int, int]
    card_numbers: list = None  # room['cards'] index -> object number (-1 if absent)


def _quad_on_screen(quad: np.ndarray, size: tuple[int, int], margin: float = 64.0) -> bool:
    w, h = size
    if quad[:, 0].max() < -margin or quad[:, 0].min() > w + margin:
        return False
    if quad[:, 1].max() < -margin or quad[:, 1].min() > h + margin:
        return False
    return True


def audit_render(repo: Path, room: dict, camera=None, resolution=(1440, 810),
                 with_terrain: bool = True, hide_numbers: frozenset = frozenset(),
                 cull: bool = True) -> AuditRender:
    """Compose room cards (and terrain overlays) into a pick buffer.

    `camera` is a scene_preview.Camera; defaults to the room document's study
    camera. Cards keep their authored depth; terrain overlay rects are opaque
    occluder quads at their overlay z. `hide_numbers` skips objects (used to
    see what lies behind a card). `cull` drops objects whose projected quad
    misses the viewport, which keeps per-camera-sample renders cheap.
    """
    sp = _preview_mod(repo)
    cam = camera or sp.Camera(**room['camera'])
    size = tuple(resolution)
    scene = sp.Scene(
        camera=cam, cards=(), resolution=size,
        background=('#2b2f36', '#2b2f36'),
        fog_distance=1e9, fog_max=0.0,
    )
    fragments = []
    numbers: dict[int, tuple] = {}
    rows = []
    card_numbers: list[int] = []
    number = 0
    for idx, rec in enumerate(room['cards']):
        number += 1
        card_numbers.append(number)
        if rec.image is None or number in hide_numbers:
            continue
        corners = np.asarray(rec.corners, dtype=float)
        if cull:
            try:
                quad, _ = cam.project(corners, size)
            except ValueError:
                continue  # behind the near plane
            if not _quad_on_screen(quad, size):
                continue
        image = prepare_image(rec, sp)
        f, quad, depth = sp._fragment(cam, size, corners, image, number, rec.paint)
        if f is not None:
            fragments.append(f)
            numbers[number] = ('card', rec.iid, rec.kind)
        rows.append({'number': number, 'id': rec.iid, 'kind': rec.kind,
                     'depth': rec.depth, 'projected': f is not None})
    if with_terrain:
        for o in room['overlay']:
            if o['kind'] not in ('Solid', 'OneWayPlatform'):
                continue
            x, y, w, h = o['rect']
            z = o.get('z', 0.0)
            # Overlay rects are [x, y_top_world, w, h] with y up: top edge y,
            # bottom edge y - h. Corners ordered like card quads (v down).
            corners = np.array([
                [x, y, z], [x + w, y, z], [x + w, y - h, z], [x, y - h, z],
            ], dtype=float)
            number += 1
            if cull:
                try:
                    quad, _ = cam.project(corners, size)
                except ValueError:
                    continue
                if not _quad_on_screen(quad, size):
                    continue
            color = SOLID_COLOR if o['kind'] == 'Solid' else ONEWAY_COLOR
            image = Image.new('RGBA', (8, 8), color)
            f, quad, depth = sp._fragment(cam, size, corners, image, number, 0)
            if f is not None:
                fragments.append(f)
                numbers[number] = ('solid', o['kind'], tuple(o['rect']))
    canvas, pick, eye = sp._compose(scene, fragments)
    return AuditRender(pick=pick, eye=eye, numbers=numbers, rows=rows,
                       resolution=size, card_numbers=card_numbers)