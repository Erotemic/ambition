"""Room records for the scenery edge-visibility audit.

Reuses the sanctioned readers: `scene_authoring.room_geometry` turns an LDtk
room into world-space card quads and terrain overlays, and `shared_assets`
resolves each card kind to its published frame. This module only reshapes that
output into audit records; it never writes to authored content.

World convention (matches room_geometry): X right, Y up, Z toward the camera.
The play plane is z=0; card `depth` is the authored SceneryCard depth field.
"""
from __future__ import annotations

import base64
import io
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image


@dataclass
class CardRecord:
    """One placed SceneryCard with its exact world-space quad and art."""
    iid: str
    kind: str
    room: str
    # Authored box in LDtk room units (y down), before world conversion.
    box: tuple[float, float, float, float]  # x, y, w, h
    depth: float
    plane: str
    paint: int
    opacity: float
    repeat: tuple[int, int]
    flip: bool
    clip: list[float] | None
    haze: float
    # World-space quad corners in order (0,0) (1,0) (1,1) (0,1) of the box,
    # as room_geometry computed them (Y up).
    corners: list[list[float]] = field(default_factory=list)
    image: Image.Image | None = None
    # Authored occlusion metadata (normalized cover/core rects, v down),
    # joined from the LDtk reader by iid when present.
    cover: list[list[float]] = field(default_factory=list)
    core: list[list[float]] = field(default_factory=list)
    skirt: float = 0.0
    foot: float = 1.0

    @property
    def pick_key(self) -> str:
        return f'{self.room}:{self.iid}'


def _decode_png(data_url: str) -> Image.Image:
    return Image.open(io.BytesIO(base64.b64decode(data_url.split(',', 1)[1]))).convert('RGBA')


def room_records(repo: Path, world: str, room_id: str, ldtk: Path | None = None) -> dict:
    """Load one room's cards, terrain overlay and camera defaults.

    Returns {'cards': [CardRecord], 'overlay': [...], 'camera': {...},
    'level': (pxWid, pxHei), 'skipped': [...]}.
    """
    import sys
    editor = Path(repo) / 'tools' / 'ambition_editor'
    if str(editor) not in sys.path:
        sys.path.insert(0, str(editor))
    from asset_index.scene_authoring import room_geometry  # noqa: PLC0415

    doc = room_geometry(Path(repo), world, room_id, ldtk=ldtk)
    textures = {k: _decode_png(v) for k, v in doc['textures'].items()}
    cards = []
    for c in doc['cards']:
        key = c['texture']
        # room_geometry keys textures as "kind|idle|frame"; recover the kind.
        kind = key.split('|', 1)[0]
        cards.append(CardRecord(
            iid=c['id'] or '', kind=kind, room=room_id,
            box=tuple(c['corners'][0][:2]) + (0.0, 0.0),  # placeholder; real box below
            depth=c['corners'][0][2], plane=c['plane'], paint=c['paint'],
            opacity=c['opacity'], repeat=tuple(c['repeat']), flip=c['flip'],
            clip=c['clip'], haze=c['haze'][3], corners=c['corners'],
            image=textures.get(key),
        ))
    # Recover the authored LDtk box (x, y, w, h, y down) from the world corners:
    # xy-plane cards have corners [x0, -y0], [x1, -y0], [x1, -y1], [x0, -y1].
    for c, raw in zip(cards, doc['cards']):
        xs = [p[0] for p in raw['corners']]
        ys = [-p[1] for p in raw['corners']]
        c.box = (min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys))
    # Join authored cover/core/skirt metadata from the direct LDtk reader.
    from sea.ldtk import load_world, cards_of  # noqa: PLC0415
    world_path = Path(ldtk) if ldtk else next(Path(repo, 'game/ambition_map_assets/ambition_content/worlds').glob(f'{world}.ldtk'))
    authored = {c.iid: c for c in cards_of(load_world(str(world_path))) if c.level == room_id}
    for c in cards:
        src = authored.get(c.iid)
        if src is not None:
            c.cover, c.core = src.cover, src.core
            c.skirt, c.foot = src.skirt, src.foot
    # Real room bounds in LDtk pixels (room units), for camera sampling.
    from sea.ldtk import load_world  # noqa: PLC0415
    world_doc = load_world(str(world_path))
    level = next(l for l in world_doc['levels'] if l['identifier'] == room_id)
    return {
        'cards': cards,
        'overlay': doc['overlay'],
        'camera': doc['camera'],
        'level': (int(level['pxWid']), int(level['pxHei'])),
        'skipped': doc['skipped'],
        'world': world,
        'room': room_id,
    }