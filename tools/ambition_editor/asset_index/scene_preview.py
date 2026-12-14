"""Offline spatial scene preview. Not a simulation or runtime scene importer.

Coordinates: X right, Y up, Z toward the reference camera. Cards use
world-aligned planes. Spatial props have camera-independent textured faces.
Both use the same per-pixel depth and alpha composition.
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


# Texture-local right and up axes in world space. On a horizontal surface,
# the top of the texture is farther from the reference camera.
CARD_AXES = {
    'xy': ((1,0,0),(0,1,0)),
    'xz': ((1,0,0),(0,0,-1)),
    'zy': ((0,0,1),(0,1,0)),
}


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
    repeat: tuple[int, int] = (1, 1)
    loop_frames: int | None = None
    frame_ms: int = 120
    clip_rect: tuple[float,float,float,float] | None = None
    plane: str = 'xy'

    def __post_init__(self):
        if self.plane not in CARD_AXES:
            raise ValueError(f'{self.id}: plane must be xy, xz or zy')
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
        if len(self.repeat)!=2 or any(type(n) is not int or not 1<=n<=32 for n in self.repeat):
            raise ValueError(f'{self.id}: repeat requires two integers in [1,32]')
        if self.clip_rect is not None:
            if len(self.clip_rect)!=4 or not all(math.isfinite(v) for v in self.clip_rect):
                raise ValueError(f'{self.id}: clip_rect requires four normalized coordinates')
            x0,y0,x1,y1=self.clip_rect
            if not (0<=x0<x1<=1 and 0<=y0<y1<=1):
                raise ValueError(f'{self.id}: clip_rect must be a nonempty normalized rectangle')
        if type(self.frame_ms) is not int or self.frame_ms<=0:
            raise ValueError(f'{self.id}: frame_ms must be a positive integer')
        if self.loop_frames is not None and (self.image or type(self.loop_frames) is not int or not 1<=self.loop_frames<=256 or self.frame>=self.loop_frames):
            raise ValueError(f'{self.id}: invalid loop frame count or start frame')

    def at_time(self, time_ms):
        if self.loop_frames is None:
            return self
        return replace(self,frame=(self.frame+time_ms//self.frame_ms)%self.loop_frames)

    def clip_pixels(self, size):
        """Visible raster rectangle after repeat and flip; logical frame is unchanged."""
        if self.clip_rect is None: return (0,0,*size)
        w,h=size;x0,y0,x1,y1=self.clip_rect
        return round(x0*w),round(y0*h),round(x1*w),round(y1*h)

    def corners(self, size):
        w, h = (d * self.scale for d in size)
        ax, ay = self.anchor
        if self.flip:
            ax = 1-ax
        right, up = CARD_AXES[self.plane]
        return [tuple(p+u*r+v*t for p,r,t in zip(self.pos,right,up))
                for u,v in ((-ax*w,ay*h),((1-ax)*w,ay*h),
                            ((1-ax)*w,(ay-1)*h),(-ax*w,(ay-1)*h))]


@dataclass(frozen=True)
class Solid:
    id: str
    model: str
    pos: tuple[float, float, float]
    module: str = 'spatial_noodle'
    scale: float = 1
    density: int = 2
    band: str = 'scenery'
    paint: int = 0
    tint: str = '#ffffff'
    opacity: float = 1

    def __post_init__(self):
        if not self.id or not self.model or not self.module.isidentifier():
            raise ValueError('Solid needs an ID, model and authoring module')
        if len(self.pos) != 3 or not all(math.isfinite(v) for v in (*self.pos,self.scale,self.opacity)):
            raise ValueError(f'{self.id}: invalid position or scale')
        if self.scale <= 0 or not 0 <= self.opacity <= 1 or type(self.paint) is not int:
            raise ValueError(f'{self.id}: invalid scale, opacity or paint')
        if type(self.density) is not int or not 1 <= self.density <= 4:
            raise ValueError(f'{self.id}: invalid texture density')


@dataclass(frozen=True)
class CardLight:
    """Preview-only light in world coordinates, independent of the camera."""
    pos: tuple[float, float, float]
    radius: float
    color: str = '#ffd494'
    strength: float = .65

    def __post_init__(self):
        if len(self.pos) != 3 or not all(math.isfinite(v) for v in (*self.pos,self.radius,self.strength)):
            raise ValueError('Light needs finite world coordinates and parameters')
        if self.radius <= 0 or not 0 <= self.strength <= 2:
            raise ValueError('Invalid light radius or strength')
        if len(_color(self.color)) != 3:
            raise ValueError('Light color must be RGB')


@dataclass(frozen=True)
class Scene:
    camera: Camera
    cards: tuple[Card, ...]
    resolution: tuple[int, int] = (1440, 810)
    background: tuple[str, str] = ('#243f43', '#729b8b')
    fog_color: str = '#749c91'
    fog_distance: float = 600
    fog_max: float = .65
    solids: tuple[Solid, ...] = ()
    card_ambient: tuple[float, float, float] = (1., 1., 1.)
    card_lights: tuple[CardLight, ...] = ()

    def __post_init__(self):
        if len(self.resolution) != 2 or any(type(n) is not int or not 1 <= n <= 8192 for n in self.resolution):
            raise ValueError('Resolution must be two integers from 1 to 8192')
        if len(self.background) != 2 or not math.isfinite(self.fog_distance) or self.fog_distance <= 0 or not 0 <= self.fog_max <= 1:
            raise ValueError('Invalid background or fog')
        if len(self.card_ambient) != 3 or not all(math.isfinite(v) and 0 <= v <= 1 for v in self.card_ambient):
            raise ValueError('Card ambient must have three values in [0,1]')
        if len(self.card_lights) > 32:
            raise ValueError('At most 32 card lights are supported')
        if len({c.id for c in (*self.cards,*self.solids)}) != len(self.cards)+len(self.solids):
            raise ValueError('Duplicate card ID')


def load_scene(path: Path) -> Scene:
    return parse_scene(json.loads(path.read_text()))


def parse_scene(document: dict) -> Scene:
    # Support relationships are authoring metadata; render uses settled coordinates.
    data = dict(document)
    data.pop('supports', None)
    version = data.pop('version')
    if version not in (1, 2) or (version == 1 and 'solids' in data):
        raise ValueError('Unsupported scene version')
    camera = Camera(**data.pop('camera'))
    cards = tuple(Card(**card) for card in data.pop('cards'))
    solids = tuple(Solid(**solid) for solid in data.pop('solids', []))
    lights = tuple(CardLight(**light) for light in data.pop('card_lights', []))
    return Scene(camera, cards, solids=solids, card_lights=lights, **data)


@dataclass(frozen=True)
class Frame:
    image: Image.Image
    provenance: str
    logical_size: tuple[int, int] | None = None


class Assets:
    """Load exact logical frames. Never silently substitute source for published art."""
    def __init__(self, repo: Path, scene_dir: Path, mode: str, source_density: int = 1):
        self.repo = repo
        self.scene_dir = scene_dir
        self.mode = mode
        if type(source_density) is not int or source_density not in (1,2,3) or (mode != 'source' and source_density != 1):
            raise ValueError('Source density must be 1, 2 or 3; only source mode supports dense frames')
        self.source_density = source_density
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

    def model(self, solid: Solid):
        if self.mode != 'source':
            raise ValueError(f'{solid.id}: spatial models are source-only; use --assets source')
        mod = importlib.import_module(f'ambition_sprite2d_renderer.authoring.{solid.module}')
        return mod.build(solid.model, solid.density)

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
            if category == 'props' and hasattr(mod, 'source_frame'):
                image,size=mod.source_frame(target,row,index,self.source_density)
                return Frame(image,f'source:{category}/{module}/{target}:{row}[{index}]@{self.source_density}x',size)
            if category == 'props' and row == 'idle' and index == 0 and hasattr(mod, 'ART'):
                spec = mod.ART[target]
                if self.source_density > 1 and hasattr(spec, 'preview_frame'):
                    image=spec.preview_frame(self.source_density)
                    return Frame(image, f'source:{category}/{module}/{target}:{row}[{index}]@{self.source_density}x',spec.size)
                image = spec.assemble()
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
        # V13 scenery recipes can still request any of their former eight
        # frames after the sway IDs have been republished as static props.
        if (category == 'props' and module == 'noodle_ambient_loops'
                and target.startswith('noodle_sway_') and row == 'idle'
                and row in sheet.rows and sheet.rows[row]['frame_count'] == 1
                and 0 <= index < 8):
            index = 0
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


def _card_lighting(rgb, scene, placement, logical_size):
    """Apply ambient and finite-radius light in the card plane.

    This is a color study in RGB, not a physical lighting or shadow solver.
    Compute the field before projection, so turning the camera cannot move
    light across an asset. Light neither changes alpha nor emits pick pixels.
    """
    if not scene.card_lights and tuple(scene.card_ambient)==(1.,1.,1.):
        return rgb
    w,h=rgb.size
    lw,lh=logical_size
    origin=np.asarray(placement.corners(logical_size)[0])
    right,up=map(np.asarray,CARD_AXES[placement.plane])
    normal=np.cross(right,up)
    left,top,z=map(float,(origin@right,origin@up,origin@normal))
    xx=left+(np.arange(w,dtype=np.float32)+.5)*placement.scale*lw/w
    yy=top-(np.arange(h,dtype=np.float32)+.5)*placement.scale*lh/h
    field=np.broadcast_to(np.asarray(scene.card_ambient,dtype=np.float32),(h,w,3)).copy()
    for source in scene.card_lights:
        pos=np.asarray(source.pos)
        x,y,lz=map(float,(pos@right,pos@up,pos@normal))
        dz=z-lz
        if abs(dz)>=source.radius:
            continue
        if x+source.radius<xx[0] or x-source.radius>xx[-1] or y+source.radius<yy[-1] or y-source.radius>yy[0]:
            continue
        distance2=(xx[None,:]-x)**2+(yy[:,None]-y)**2+dz**2
        weight=np.maximum(0,1-distance2/source.radius**2)**2*source.strength
        field+=weight[...,None]*(np.asarray(_color(source.color),dtype=np.float32)/255)
    return Image.fromarray(np.rint(np.clip(np.asarray(rgb,dtype=np.float32)*field,0,255)).astype(np.uint8))


def _appearance(image, scene, placement, z, light=1, *, logical_size=None):
    """Apply preview light and fog to RGB; preserve source alpha."""
    image = image.convert('RGBA')
    fog = min(scene.fog_max, max(0, -z / scene.fog_distance))
    alpha = image.getchannel('A').point(lambda a: round(a*placement.opacity))
    rgb = image.convert('RGB')
    if placement.tint != '#ffffff':
        rgb = ImageChops.multiply(rgb, Image.new('RGB', image.size, _color(placement.tint)))
    if isinstance(placement,Card):
        rgb = _card_lighting(rgb,scene,placement,logical_size or image.size)
    if light != 1:
        rgb = rgb.point(lambda a: round(a*light))
    if isinstance(placement,Card) and placement.plane != 'xy':
        # The depth varies along one texture axis. Use the world Z of each
        # texel, rather than the depth of the placement anchor.
        right,up=CARD_AXES[placement.plane]
        w,h=image.size; lw,lh=logical_size or image.size
        origin_z=placement.corners((lw,lh))[0][2]
        if right[2]:
            zs=origin_z+right[2]*(np.arange(w)[None,:]+.5)*placement.scale*lw/w
        else:
            zs=origin_z-up[2]*(np.arange(h)[:,None]+.5)*placement.scale*lh/h
        fog_field=np.clip(-zs/scene.fog_distance,0,scene.fog_max)
        if np.any(fog_field):
            mask=Image.fromarray(np.broadcast_to(np.rint(fog_field*255).astype(np.uint8),(h,w)).copy())
            rgb=Image.composite(Image.new('RGB',image.size,_color(scene.fog_color)),rgb,mask)
    elif fog:
        rgb = Image.blend(rgb, Image.new('RGB', image.size, _color(scene.fog_color)), fog)
    image = rgb.convert('RGBA'); image.putalpha(alpha)
    return image, fog


@dataclass
class Fragment:
    x: int
    y: int
    rgba: np.ndarray
    depth: np.ndarray
    number: int
    paint: int


def _fragment(camera, resolution, corners, image, number, paint, *, cull=False):
    quad, depths = camera.project(corners, resolution)
    # Clockwise in screen coordinates is the front of the texture face.
    a,b = quad[1]-quad[0],quad[3]-quad[0]
    area = a[0]*b[1]-a[1]*b[0]
    if abs(area)<1e-6 or (cull and area<0):
        return None, quad, depths
    warped = _warp(image, quad, resolution)
    if not warped:
        return None, quad, depths
    (x,y), patch = warped
    rgba = np.asarray(patch)
    # In screen space inverse eye depth is affine for a perspective plane.
    # Eye depth itself is affine for an orthographic plane. Fit the three
    # noncollinear corners, then evaluate at the pixel centers.
    points = quad[[0,1,3]] - (x,y)
    m = np.column_stack((points,np.ones(3)))
    values = depths[[0,1,3]]
    if camera.projection == 'perspective':
        values = 1/values
    u,v,k = np.linalg.solve(m,values)
    yy,xx=np.ogrid[:patch.height,:patch.width]
    field = u*(xx+.5)+v*(yy+.5)+k
    if camera.projection == 'perspective':
        field = np.divide(1,field,out=np.full_like(field,np.inf),where=field>0)
    field = np.where(rgba[...,3]>0,np.round(field,6),np.inf)
    return Fragment(x,y,rgba,field,number,paint),quad,depths


def _triangle_fragment(scene, placement, corners, data, uv, normals, light_dir,
                       number, paint, *, cull=False):
    """Rasterize a triangle with perspective-correct UVs and smooth normals.

    A half-open edge rule gives shared edges to only one triangle. This also
    prevents double alpha composition on transparent mesh surfaces.
    """
    camera, resolution = scene.camera, scene.resolution
    xy, depths = camera.project(corners, resolution)
    world_z = np.asarray(corners)[:,2]
    uv = np.asarray(uv, dtype=float)
    normals = np.asarray(normals, dtype=float)
    def cross(a, b):
        return a[..., 0]*b[..., 1] - a[..., 1]*b[..., 0]
    area = cross(xy[1]-xy[0], xy[2]-xy[0])
    if abs(area) < 1e-6 or (cull and area < 0):
        return None, xy, depths
    if area < 0:
        xy, depths, uv, normals, world_z = (v[[0,2,1]] for v in (xy,depths,uv,normals,world_z))
        area = -area
    x0,y0 = np.maximum(0, np.floor(xy.min(axis=0)).astype(int))
    x1,y1 = np.minimum(resolution, np.ceil(xy.max(axis=0)).astype(int))
    if x1 <= x0 or y1 <= y0:
        return None, xy, depths
    yy,xx = np.mgrid[y0:y1,x0:x1]
    at = np.stack((xx+.5, yy+.5), axis=-1)
    edges = []
    inside = np.ones(xx.shape, dtype=bool)
    for i,j in ((1,2),(2,0),(0,1)):
        d = xy[j]-xy[i]
        e = cross(d, at-xy[i]); edges.append(e)
        inclusive = d[1] < 0 or (abs(d[1]) < 1e-10 and d[0] > 0)
        inside &= (e > 1e-8) | ((np.abs(e) <= 1e-8) & inclusive)
    if not inside.any():
        return None, xy, depths
    weight = np.stack(edges, axis=-1)[inside]/area
    if camera.projection == 'perspective':
        weight /= depths
        reciprocal = weight.sum(axis=-1)
        distance = 1/reciprocal
        weight /= reciprocal[:,None]
    else:
        distance = weight @ depths
    coords = np.clip(weight @ uv, 0, 1)
    height,width = data.shape[:2]
    u,v = np.clip(coords * (width,height)-.5,0,(width-1,height-1)).T
    ix,iy = u.astype(int),v.astype(int)
    fx,fy = (u-ix)[:,None],(v-iy)[:,None]
    jx,jy = np.minimum(ix+1,width-1),np.minimum(iy+1,height-1)
    samples = ((1-fy)*((1-fx)*data[iy,ix]+fx*data[iy,jx]) +
               fy*((1-fx)*data[jy,ix]+fx*data[jy,jx]))
    n = weight @ normals
    n /= np.maximum(1e-8,np.linalg.norm(n,axis=-1,keepdims=True))
    diffuse = np.maximum(0,n @ light_dir)
    samples[:,:3] *= (.70+.30*diffuse)[:,None] * (np.asarray(_color(placement.tint))/255)
    fog = np.clip(-(weight @ world_z)/scene.fog_distance,0,scene.fog_max)[:,None]
    samples[:,:3] = samples[:,:3]*(1-fog) + np.asarray(_color(scene.fog_color))*fog
    samples[:,3] *= placement.opacity
    rgba = np.zeros((*xx.shape,4),np.uint8)
    rgba[inside] = np.rint(np.clip(samples,0,255)).astype(np.uint8)
    field = np.full(xx.shape,np.inf)
    field[inside] = np.round(distance,6)
    field[rgba[...,3]==0] = np.inf
    return Fragment(int(x0),int(y0),rgba,field,number,paint),xy,depths


def _compose(scene, fragments):
    """Depth-test opaque pixels, then blend visible translucent pixels.

    Paint and declaration order break exact depth ties. Sort only partial
    alpha pixels that can contribute in front of the nearest opaque pixel.
    The same rule applies to cards and mesh fragments.
    """
    w,h=scene.resolution
    canvas=np.asarray(_gradient((w,h),scene.background)).copy()
    pick=np.zeros((h,w),np.uint32)
    eye=np.full((h,w),np.inf)
    opaque_order=np.full((h,w),-1,dtype=np.int32)
    fragments=sorted(fragments,key=lambda f:(f.paint,f.number))
    partial=[]
    for order,f in enumerate(fragments):
        sh,sw=f.rgba.shape[:2]
        sl=(slice(f.y,f.y+sh),slice(f.x,f.x+sw))
        alpha=f.rgba[...,3]
        old=eye[sl]
        mask=(alpha==255)&(f.depth<=old)
        canvas[sl][mask]=f.rgba[mask]
        old[mask]=f.depth[mask]
        pick[sl][mask]=f.number
        opaque_order[sl][mask]=order
        if np.any((alpha>0)&(alpha<255)):
            partial.append((order,f))
    # The opaque depth must remain fixed while transparent picking changes eye.
    opaque_depth=eye.copy()
    for y in range(0,h,96):
        for x in range(0,w,96):
            x1,y1=min(x+96,w),min(y+96,h); tw,th=x1-x,y1-y
            active=[(o,f) for o,f in partial if f.x<x1 and f.y<y1 and
                    f.x+f.rgba.shape[1]>x and f.y+f.rgba.shape[0]>y]
            if not active:
                continue
            depths=np.full((len(active),th,tw),np.inf)
            rgba=np.zeros((len(active),th,tw,4),np.uint8)
            numbers=np.asarray([f.number for _,f in active],np.uint32)
            for i,(o,f) in enumerate(active):
                l,t=max(x,f.x),max(y,f.y)
                r,b=min(x1,f.x+f.rgba.shape[1]),min(y1,f.y+f.rgba.shape[0])
                dst=(slice(t-y,b-y),slice(l-x,r-x))
                src=(slice(t-f.y,b-f.y),slice(l-f.x,r-f.x))
                patch=f.rgba[src]; d=f.depth[src]; a=patch[...,3]
                nearest=opaque_depth[t:b,l:r]; tie=opaque_order[t:b,l:r]
                visible=(a>0)&(a<255)&((d<nearest)|((d==nearest)&(o>tie)))
                rgba[i][dst][visible]=patch[visible]
                depths[i][dst][visible]=d[visible]
            order=np.argsort(-depths,axis=0,kind='stable')
            yy,xx=np.ogrid[:th,:tw]
            rgb=canvas[y:y1,x:x1,:3].astype(float)
            picked=pick[y:y1,x:x1]; distance=eye[y:y1,x:x1]
            for rank in order:
                pixels=rgba[rank,yy,xx]
                alpha=pixels[...,3:4]/255.
                rgb=rgb*(1-alpha)+pixels[...,:3]*alpha
                mask=pixels[...,3]>=128
                picked[mask]=numbers[rank[mask]]
                distance[mask]=depths[rank,yy,xx][mask]
            canvas[y:y1,x:x1,:3]=np.rint(rgb).astype(np.uint8)
    return Image.fromarray(canvas),pick,eye


def render(scene: Scene, load: Callable[[Card], Frame], *, load_model=None, only=(), hide=(), bands=(), time_ms=0) -> Result:
    """Project cards and solid faces into one depth-aware compositor."""
    if type(time_ms) is not int or time_ms<0:
        raise ValueError('time_ms must be a nonnegative integer')
    objects=(*(card.at_time(time_ms) for card in scene.cards),*scene.solids)
    if (set(only)|set(hide))-{c.id for c in objects}:
        raise ValueError('Unknown card ID in selection')
    if set(bands)-{c.band for c in objects}:
        raise ValueError('Unknown band in selection')
    if len(objects)>=2**24:
        raise ValueError('Too many objects for a 24-bit pick image')
    size=tuple(scene.resolution)
    fragments=[]; rows=[]; solid_rows=[]
    light_dir=np.asarray((-.36,.86,.36)); light_dir/=np.linalg.norm(light_dir)
    for number,obj in enumerate(objects,1):
        if (only and obj.id not in only) or obj.id in hide or (bands and obj.band not in bands):
            continue
        row=dict(id=obj.id,band=obj.band,z=obj.pos[2],position=list(obj.pos),paint=obj.paint,
                 pick_id=number,tint=obj.tint,opacity=obj.opacity)
        try:
            if isinstance(obj,Card):
                frame=load(obj); image=frame.image.convert('RGBA')
                logical_size=frame.logical_size or image.size
                if tuple(obj.repeat)!=(1,1):
                    nx,ny=obj.repeat; w,h=image.size
                    if w*h*nx*ny>32_000_000:
                        raise ValueError('Repeated raster exceeds 32 million pixels')
                    tiled=Image.new('RGBA',(w*nx,h*ny))
                    for iy in range(ny):
                        for ix in range(nx): tiled.paste(image,(ix*w,iy*h))
                    image=tiled
                    logical_size=(logical_size[0]*nx,logical_size[1]*ny)
                if obj.flip:
                    image=image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
                if obj.clip_rect is not None:
                    # Alpha clipping, not scaling: preserve anchors and tile seams.
                    box=obj.clip_pixels(image.size)
                    clipped=Image.new('RGBA',image.size)
                    clipped.paste(image.crop(box),box[:2]);image=clipped
                image,fog=_appearance(image,scene,obj,obj.pos[2],logical_size=logical_size)
                f,quad,depth=_fragment(scene.camera,size,obj.corners(logical_size),image,number,obj.paint)
                if f is not None: fragments.append(f)
                row.update(target=obj.target,image=obj.image,source=frame.provenance,frame=obj.frame,repeat=list(obj.repeat),plane=obj.plane,
                           frame_size=list(logical_size),raster_size=list(image.size),screen_quad=quad.round(2).tolist(),
                           camera_depth=depth.round(2).tolist(),fog=round(fog,3),
                           projected_opaque_pixels=int((f.rgba[...,3]>=128).sum()) if f is not None else 0)
                rows.append(row)
            else:
                loader=load_model or getattr(load,'model',None)
                if loader is None:
                    raise ValueError('No spatial model loader supplied')
                model=loader(obj); faces=[]; texture_arrays={}
                for surface in model.surfaces:
                    corners=np.asarray(surface.corners)*obj.scale+obj.pos
                    # World-fixed light, not a painted projection. Face textures
                    # retain their appearance when the camera moves.
                    if len(corners) == 3:
                        key = id(surface.texture)
                        if key not in texture_arrays:
                            texture_arrays[key] = np.asarray(surface.texture)
                        normals = surface.normals if surface.normals is not None else (surface.normal,)*3
                        f,quad,depth = _triangle_fragment(
                            scene,obj,corners,texture_arrays[key],surface.uv,normals,light_dir,
                            number,obj.paint,cull=not surface.two_sided)
                    else:
                        shade=.70+.30*max(0,float(surface.normal@light_dir))
                        image,_=_appearance(surface.texture,scene,obj,corners[:,2].mean(),shade)
                        f,quad,depth=_fragment(scene.camera,size,corners,image,number,obj.paint,cull=not surface.two_sided)
                    if f is not None:
                        fragments.append(f)
                        faces.append(dict(name=surface.name,screen_polygon=quad.round(2).tolist(),
                                          camera_depth=depth.round(2).tolist()))
                row.update(model=obj.model,source=f'source:authoring/{obj.module}/{obj.model}',
                           density=obj.density,face_count=len(model.surfaces),visible_faces=faces,
                           local_bounds=[list(b) for b in model.bounds])
                solid_rows.append(row)
        except ValueError as e:
            raise ValueError(f'{obj.id}: {e}') from e
    canvas,pick,eye=_compose(scene,fragments)
    counts=np.bincount(pick.ravel(),minlength=len(objects)+1)
    for r in (*rows,*solid_rows):
        r['topmost_opaque_pixels']=int(counts[r['pick_id']])
    # Use actual eye depth of the selected pixel, not an object's center.
    mask=pick!=0
    near,far=(float(eye[mask].min()),float(eye[mask].max())) if mask.any() else (0.,0.)
    t=np.clip((far-eye)/max(far-near,1e-6),0,1) if far!=near else np.full(eye.shape,.5)
    depth_rgb=np.rint(np.array((55,113,153))+t[...,None]*np.array((200,79,-80))).astype(np.uint8)
    depth_rgb[~mask]=(22,33,40)
    encoded=np.stack((pick&255,(pick>>8)&255,(pick>>16)&255),axis=-1).astype(np.uint8)
    report=dict(version=3,time_ms=time_ms,resolution=list(size),camera=scene.camera.__dict__,
                card_ambient=list(scene.card_ambient),card_lights=[light.__dict__ for light in scene.card_lights],
                camera_depth_range=[near,far],cards=rows,solids=solid_rows,
                pick_encoding='R + 256*G + 65536*B; zero is background; top alpha >=128; lookup cards or solids')
    return Result(canvas,Image.fromarray(depth_rgb),Image.fromarray(encoded),report)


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
    parser.add_argument('--source-density',type=int,choices=(1,2,3),default=1,help='Repaint supported source cards at a higher density')
    parser.add_argument('--time-ms',type=int,default=0,help='Sample animated cards at this elapsed time')
    parser.add_argument('--loop-ms',type=int,help='Additionally render a looping GIF of this duration')
    parser.add_argument('--step-ms',type=int,default=120,help='GIF sampling interval in milliseconds')
    parser.add_argument('--size',type=int,nargs=2,metavar=('WIDTH','HEIGHT'),help='Override preview resolution')
    parser.add_argument('--no-card-lighting', action='store_true', help='Disable preview-only card illumination')
    parser.add_argument('--only', action='append', default=[])
    parser.add_argument('--hide', action='append', default=[])
    parser.add_argument('--band', action='append', default=[])
    args = parser.parse_args(argv)
    try:
        scene = load_scene(args.scene)
        overrides = {k: getattr(args,k) for k in ('yaw','pitch','projection') if getattr(args,k) is not None}
        scene = replace(scene, camera=replace(scene.camera, **overrides))
        if args.no_card_lighting:
            scene=replace(scene,card_ambient=(1.,1.,1.),card_lights=())
        if args.size:
            scene=replace(scene,resolution=tuple(args.size))
        assets=Assets(args.repo.resolve(),args.scene.resolve().parent,args.assets,args.source_density)
        selection=dict(only=args.only,hide=args.hide,bands=args.band)
        if args.loop_ms is not None and (args.loop_ms<=0 or args.step_ms<=0 or args.step_ms%10 or args.loop_ms%args.step_ms or args.loop_ms//args.step_ms>120):
            raise ValueError('GIF needs 1-120 complete steps in multiples of 10 ms')
        result=render(scene,assets,time_ms=args.time_ms,**selection)
        write(result,args.out)
        if args.loop_ms is not None:
            images=[result.image.convert('RGB')]
            for t in range(args.step_ms,args.loop_ms,args.step_ms):
                images.append(render(scene,assets,time_ms=args.time_ms+t,**selection).image.convert('RGB'))
            images[0].save(args.out/'loop.gif',save_all=True,append_images=images[1:],duration=args.step_ms,loop=0,disposal=2)
    except (OSError, ValueError, KeyError, TypeError, ImportError, np.linalg.LinAlgError) as e:
        parser.exit(2, f'scene-preview: {e}\n')
    print(f'{len(result.report["cards"])} cards, {len(result.report["solids"])} solids: {args.out / "scene.png"}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
