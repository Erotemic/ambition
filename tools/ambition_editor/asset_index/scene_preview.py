"""Offline scene-card preview. Not a simulation or a runtime scene importer.

Coordinates: X right, Y up, Z toward the reference camera. All cards are
parallel to XY; the camera can orbit the play plane. Rendering and asset
loading are separate so the editor can reuse the renderer without a CLI.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, replace
from functools import lru_cache
import importlib
import json
import math
from pathlib import Path
import sys
from typing import Callable

import numpy as np
from PIL import Image, ImageChops


@dataclass(frozen=True)
class Camera:
    target: tuple[float, float] = (0, 0)
    view_height: float = 540
    fov: float = 22
    yaw: float = 0
    pitch: float = 0
    projection: str = 'perspective'
    near: float = 1

    def __post_init__(self):
        values = (*self.target, self.view_height, self.fov, self.yaw, self.pitch, self.near)
        if len(self.target) != 2 or not all(math.isfinite(v) for v in values):
            raise ValueError('Camera requires finite coordinates and lens values')
        if self.view_height <= 0 or self.near <= 0 or not 1 < self.fov < 120:
            raise ValueError('Invalid camera lens')
        if abs(self.yaw) >= 75 or abs(self.pitch) >= 75:
            raise ValueError('Camera must look at the front of the XY cards')
        if self.projection not in ('perspective', 'orthographic'):
            raise ValueError('Unknown camera projection')

    @property
    def distance(self):
        return self.view_height / (2 * math.tan(math.radians(self.fov / 2)))

    def project(self, points, resolution):
        """Project world points. Reject cards that intersect the near plane."""
        yaw, pitch = map(math.radians, (self.yaw, self.pitch))
        cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)
        back = np.array((sy * cp, sp, cy * cp))
        right = np.array((cy, 0, -sy))
        up = np.cross(back, right)
        rel = np.asarray(points, dtype=float) - (*self.target, 0)
        depth = self.distance - rel @ back
        if np.any(depth <= self.near):
            raise ValueError('Card intersects or lies behind the near plane')
        w, h = resolution
        scale = h / self.view_height
        if self.projection == 'perspective':
            scale = scale * self.distance / depth
        xy = np.column_stack((w / 2 + (rel @ right) * scale,
                              h / 2 - (rel @ up) * scale))
        return xy, depth


@dataclass(frozen=True)
class Card:
    id: str
    pos: tuple[float, float, float]
    target: str | None = None
    module: str | None = None
    category: str = 'props'
    image: str | None = None
    row: str = 'idle'
    frame: int = 0
    scale: float = 1
    anchor: tuple[float, float] = (.5, 1)
    band: str = 'scenery'
    paint: int = 0
    opacity: float = 1
    tint: str = '#ffffff'
    flip: bool = False

    def __post_init__(self):
        if not self.id or bool(self.target) == bool(self.image):
            raise ValueError('Card needs an ID and exactly one of target or image')
        if len(self.pos) != 3 or len(self.anchor) != 2:
            raise ValueError(f'{self.id}: invalid position or anchor')
        if not all(math.isfinite(v) for v in (*self.pos, *self.anchor, self.scale, self.opacity)):
            raise ValueError(f'{self.id}: nonfinite placement')
        if self.scale <= 0 or not 0 <= self.opacity <= 1 or any(not 0 <= a <= 1 for a in self.anchor):
            raise ValueError(f'{self.id}: invalid scale, opacity or anchor')
        if type(self.frame) is not int or self.frame < 0 or type(self.paint) is not int:
            raise ValueError(f'{self.id}: invalid frame or paint order')

    def corners(self, size):
        w, h = (d * self.scale for d in size)
        x, y, z = self.pos
        ax, ay = self.anchor
        if self.flip:
            ax = 1-ax
        left, top = x - ax*w, y + ay*h
        return [(left, top, z), (left+w, top, z), (left+w, top-h, z), (left, top-h, z)]


@dataclass(frozen=True)
class Scene:
    camera: Camera
    cards: tuple[Card, ...]
    resolution: tuple[int, int] = (1440, 810)
    background: tuple[str, str] = ('#243f43', '#729b8b')
    fog_color: str = '#749c91'
    fog_distance: float = 600
    fog_max: float = .65

    def __post_init__(self):
        if len(self.resolution) != 2 or any(type(n) is not int or not 1 <= n <= 8192 for n in self.resolution):
            raise ValueError('Resolution must be two integers from 1 to 8192')
        if len(self.background) != 2 or not math.isfinite(self.fog_distance) or self.fog_distance <= 0 or not 0 <= self.fog_max <= 1:
            raise ValueError('Invalid background or fog')
        if len({c.id for c in self.cards}) != len(self.cards):
            raise ValueError('Duplicate card ID')


def load_scene(path: Path) -> Scene:
    data = json.loads(path.read_text())
    if data.pop('version') != 1:
        raise ValueError('Unsupported scene version')
    camera = Camera(**data.pop('camera'))
    cards = tuple(Card(**card) for card in data.pop('cards'))
    return Scene(camera, cards, **data)


@dataclass(frozen=True)
class Frame:
    image: Image.Image
    provenance: str


class Assets:
    """Load exact logical frames. Never silently substitute source for published art."""
    def __init__(self, repo: Path, scene_dir: Path, mode: str):
        self.repo = repo
        self.scene_dir = scene_dir
        self.mode = mode
        sys.path.insert(0, str(repo / 'tools/ambition_sprite2d_renderer'))
        self.store = None
        if mode == 'published':
            from .paths import publication_store
            self.store = publication_store(repo)
            self.selection = self.store.selected(verify_identity=False) if self.store else {'bundles': {}, 'files': {}}
        elif mode != 'source':
            raise ValueError(f'Unknown asset mode: {mode}')

    def __call__(self, card: Card) -> Frame:
        if card.image:
            path = (self.scene_dir / card.image).resolve()
            return self.read_png(path)
        return self.read_target(card.target, card.module, card.category, card.row, card.frame)

    @lru_cache(maxsize=256)
    def read_png(self, path):
        with Image.open(path) as image:
            return Frame(image.convert('RGBA'), str(path))

    @lru_cache(maxsize=256)
    def read_target(self, target, module, category, row, index):
        if self.mode == 'source':
            if not module or not module.isidentifier() or category not in ('props', 'characters'):
                raise ValueError(f'{target}: source mode requires an explicit authoring module')
            mod = importlib.import_module(f'ambition_sprite2d_renderer.targets.{category}.{module}')
            if category == 'props' and row == 'idle' and index == 0 and hasattr(mod, 'ART'):
                image = mod.ART[target].assemble()
            elif category == 'characters' and getattr(mod, 'TARGET_NAME', None) == target and hasattr(mod, 'published_frame'):
                # This is an opt-in source frame API, not a full character build.
                count = next((n for name,n,_ in mod.ROWS if name == row), 0)
                if index >= count:
                    raise ValueError(f'{target}: missing {row}[{index}]')
                image = mod.published_frame(row,index,count)
            else:
                raise ValueError(f'{target}: no source frame adapter for {row}[{index}]; use published assets')
            return Frame(image, f'source:{category}/{module}/{target}:{row}[{index}]')
        from ambition_sprite2d_renderer.core.equivalence import parse_ron
        from ambition_sprite2d_renderer.published_frames import PublishedFrames
        key = self.selection['bundles'].get(f'target:{target}')
        if not key:
            raise ValueError(f'{target}: no selected publication; regenerate or use --assets source')
        bundle = self.store.bundle(key)
        folder = self.store.root / 'bundles' / key
        members = {Path(logical).name: folder / item['path']
                   for logical, item in bundle['files'].items()
                   if item['role'] == 'runtime' and item['tier'] == 'full'}
        path = members[f'{target}_spritesheet.ron']
        manifest = parse_ron(path.read_text())
        if isinstance(manifest, list):
            manifest = manifest[0] if len(manifest) == 1 else next(x for x in manifest if x.get('target') == target)
        # The part table reader expects its sidecar beside the manifest. All
        # full-tier runtime members in a normal bundle share that directory.
        sheet = PublishedFrames(path, target, manifest, {}, resolve_page=lambda name: members[Path(name).name])
        if row not in sheet.rows or index >= sheet.rows[row]['frame_count']:
            raise ValueError(f'{target}: missing {row}[{index}]')
        return Frame(sheet.frame_at(row, index).convert('RGBA'), f'published:{key}/{target}:{row}[{index}]')


def _color(value):
    from PIL import ImageColor
    return ImageColor.getrgb(value)


def _gradient(size, colors):
    top, bottom = [np.asarray(_color(c), dtype=float) for c in colors]
    t = np.linspace(0, 1, size[1])[:, None]
    rows = np.rint(top + (bottom-top)*t).astype(np.uint8)
    return Image.fromarray(np.broadcast_to(rows[:, None, :], (size[1], size[0], 3)).copy()).convert('RGBA')


def _warp(image, quad, size):
    """Inverse homography in a clipped output rectangle; avoids huge offscreen buffers."""
    w, h = size
    x0, y0 = np.floor(quad.min(axis=0)).astype(int)
    x1, y1 = np.ceil(quad.max(axis=0)).astype(int)
    x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1), min(h, y1)
    if x1 <= x0 or y1 <= y0:
        return None
    src = [(0, 0), (image.width, 0), (image.width, image.height), (0, image.height)]
    # Normalize output coordinates to reduce conditioning problems at large offsets.
    q = (quad - (x0, y0)) / (x1-x0, y1-y0)
    A, B = [], []
    for (x, y), (u, v) in zip(q, src):
        A += [[x, y, 1, 0, 0, 0, -u*x, -u*y], [0, 0, 0, x, y, 1, -v*x, -v*y]]
        B += [u, v]
    a,b,c,d,e,f,g,k = np.linalg.solve(A, B)
    dx, dy = x1-x0, y1-y0
    patch = image.transform((dx, dy), Image.Transform.PERSPECTIVE,
                            (a/dx,b/dy,c,d/dx,e/dy,f,g/dx,k/dy),
                            Image.Resampling.BICUBIC)
    return (x0, y0), patch


@dataclass
class Result:
    image: Image.Image
    depth: Image.Image
    pick: Image.Image
    report: dict


def render(scene: Scene, load: Callable[[Card], Frame], *, only=(), hide=(), bands=()) -> Result:
    """Render parallel cards far-to-near. Same-plane ties use paint then scene order."""
    ids = {c.id for c in scene.cards}
    if (set(only) | set(hide)) - ids:
        raise ValueError('Unknown card ID in selection')
    if set(bands) - {c.band for c in scene.cards}:
        raise ValueError('Unknown band in selection')
    size = tuple(scene.resolution)
    canvas = _gradient(size, scene.background)
    pick = np.zeros((size[1], size[0]), dtype=np.uint32)
    rows = []
    cards = [(i+1, c) for i,c in enumerate(scene.cards) if (not only or c.id in only)
             and c.id not in hide and (not bands or c.band in bands)]
    if len(scene.cards) >= 2**24:
        raise ValueError('Too many cards for a 24-bit pick image')
    for number, card in sorted(cards, key=lambda item: (item[1].pos[2], item[1].paint, item[0])):
        frame = load(card)
        image = frame.image.convert('RGBA')
        if card.flip:
            image = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        # Fog blends material RGB, never the alpha or the source raster.
        fog = min(scene.fog_max, max(0, -card.pos[2] / scene.fog_distance))
        alpha = image.getchannel('A').point(lambda a: round(a*card.opacity))
        rgb = image.convert('RGB')
        if card.tint != '#ffffff':
            rgb = ImageChops.multiply(rgb, Image.new('RGB', image.size, _color(card.tint)))
        if fog:
            rgb = Image.blend(rgb, Image.new('RGB', image.size, _color(scene.fog_color)), fog)
        image = rgb.convert('RGBA')
        image.putalpha(alpha)
        try:
            quad, depth = scene.camera.project(card.corners(image.size), size)
        except ValueError as e:
            raise ValueError(f'{card.id}: {e}') from e
        warped = _warp(image, quad, size)
        coverage = 0
        if warped:
            (x, y), patch = warped
            canvas.alpha_composite(patch, (x, y))
            mask = np.asarray(patch.getchannel('A')) >= 128
            coverage = int(mask.sum())
            pick[y:y+patch.height, x:x+patch.width][mask] = number
        rows.append(dict(id=card.id, target=card.target, image=card.image, source=frame.provenance,
                         band=card.band, z=card.pos[2], position=list(card.pos), paint=card.paint,
                         frame_size=list(image.size), screen_quad=quad.round(2).tolist(),
                         camera_depth=depth.round(2).tolist(), pick_id=number,
                         projected_opaque_pixels=coverage, fog=round(fog, 3), tint=card.tint, opacity=card.opacity))
    counts = np.bincount(pick.ravel(), minlength=len(scene.cards)+1)
    # Quantized depth view is a diagnostic only; alpha >= 128 selects the top card.
    depth_lut = np.zeros((len(scene.cards)+1, 3), dtype=np.uint8)
    depth_lut[0] = (22, 33, 40)
    zmin = min((r['z'] for r in rows), default=0)
    zmax = max((r['z'] for r in rows), default=0)
    for r in rows:
        n = r['pick_id']
        r['topmost_opaque_pixels'] = int(counts[n])
        t = (r['z']-zmin)/(zmax-zmin) if zmax != zmin else .5
        depth_lut[n] = tuple(round(a+(b-a)*t) for a,b in zip((55,113,153), (255,192,73)))
    encoded = np.stack((pick & 255, (pick >> 8) & 255, (pick >> 16) & 255), axis=-1).astype(np.uint8)
    report = dict(version=1, resolution=list(size), camera=scene.camera.__dict__,
                  depth_range=[zmin,zmax], cards=rows,
                  pick_encoding='R + 256*G + 65536*B; zero is background; top alpha >=128')
    return Result(canvas, Image.fromarray(depth_lut[pick]), Image.fromarray(encoded), report)


def write(result: Result, out: Path):
    out.mkdir(parents=True, exist_ok=True)
    result.image.save(out/'scene.png')
    result.depth.save(out/'depth.png')
    result.pick.save(out/'pick.png')
    (out/'report.json').write_text(json.dumps(result.report, indent=2)+'\n')


def main(argv=None):
    from .paths import repo_root
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('scene', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--repo', type=Path, default=repo_root())
    parser.add_argument('--assets', choices=('published','source'), default='published')
    parser.add_argument('--yaw', type=float)
    parser.add_argument('--pitch', type=float)
    parser.add_argument('--projection', choices=('perspective','orthographic'))
    parser.add_argument('--only', action='append', default=[])
    parser.add_argument('--hide', action='append', default=[])
    parser.add_argument('--band', action='append', default=[])
    args = parser.parse_args(argv)
    try:
        scene = load_scene(args.scene)
        overrides = {k: getattr(args,k) for k in ('yaw','pitch','projection') if getattr(args,k) is not None}
        scene = replace(scene, camera=replace(scene.camera, **overrides))
        result = render(scene, Assets(args.repo.resolve(), args.scene.resolve().parent,args.assets),
                        only=args.only, hide=args.hide, bands=args.band)
        write(result,args.out)
    except (OSError, ValueError, KeyError, TypeError, ImportError, np.linalg.LinAlgError) as e:
        parser.exit(2, f'scene-preview: {e}\n')
    print(f'{len(result.report["cards"])} cards: {args.out / "scene.png"}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
