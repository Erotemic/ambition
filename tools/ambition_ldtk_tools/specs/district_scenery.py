"""Place a district's scenery props where the sprite tools drew them.

The district props (`targets/props/pirate_port_props.py`,
`ninja_village_props.py` in the sprite renderer) are drawn in their room's
own coordinates: each sheet's frame is a window of the room. A room places a
prop over the art's body box in that frame, so the art lands on the room's
walk lines. `piece(kind, frame_x, frame_y)` is that placement: the frame's
top left in the room, and the body box the published sheet records.
"""
from __future__ import annotations

import re
from pathlib import Path

from district_kit import prop

#: The accepted art publication: `published.json` names the bundle file of
#: each runtime file, and the sheets' body boxes say where each prop's art is
#: in its frame.
PUBLICATION = Path(__file__).resolve().parents[3] / "game/ambition_content_library/generated/art_publication"


def _published_sheet(kind: str) -> Path:
    """The accepted publication's sheet RON of `kind` (full tier)."""
    import json

    files = json.loads((PUBLICATION / "published.json").read_text())["files"]
    entry = files.get(f"sprites/full/{kind}_spritesheet.ron")
    if entry is None:
        raise SystemExit(f"{kind}: not in the accepted art publication; publish the sprite first (scripts/regen/sprites.sh --target ...)")
    return PUBLICATION / entry["path"]


def body_box(kind: str) -> tuple[int, int, int, int]:
    """The body box of `kind`'s published sheet in frame pixels (x, y, w, h)."""
    text = _published_sheet(kind).read_text()
    m = re.search(r"body_pixel_bbox: Some\(\(x: (\d+), y: (\d+), w: (\d+), h: (\d+)\)\)", text)
    if not m:
        raise SystemExit(f"{kind}: no body_pixel_bbox in its published RON; publish the sprite first")
    return tuple(int(v) for v in m.groups())


def piece(kind: str, frame_x: float, frame_y: float, px: float = 2.0, name: str | None = None, **fields) -> str:
    """Place the sheet frame at (frame_x, frame_y) in room coordinates.

    `px` gives the sheet pixels per world unit. `fields` sets Prop fields.
    """
    bx, by, bw, bh = body_box(kind)
    return prop(name or kind, kind, frame_x + bx / px, frame_y + by / px, bw / px, bh / px, **fields)
