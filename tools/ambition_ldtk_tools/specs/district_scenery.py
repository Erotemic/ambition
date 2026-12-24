"""Place a district's scenery props where the sprite tools drew them.

The district props (`targets/props/pirate_port_props.py`,
`ninja_village_props.py` in the sprite renderer) are drawn in their room's
own coordinates: each sheet's frame is a window of the room. A room places a
prop over the art's body box in that frame, so the art lands on the room's
walk lines. `piece(kind, frame_x, frame_y)` is that placement: the frame's
top left in the room, and the body box the published sheet records.
"""
from __future__ import annotations

from district_kit import prop

# The accepted art publication's body boxes: one reader, shared with
# `asset describe` (`ambition_ldtk_tools.edit.look`).
from ambition_ldtk_tools.edit.look import body_box, pixels_per_unit  # noqa: E402,F401


def piece(kind: str, frame_x: float, frame_y: float, px: float = 2.0, name: str | None = None, **fields) -> str:
    """Place the sheet frame at (frame_x, frame_y) in room coordinates.

    The sheet states its pixels per world unit. `px` is the value for a sheet
    that does not. `fields` sets Prop fields.
    """
    bx, by, bw, bh = body_box(kind)
    px = pixels_per_unit(kind) or px
    return prop(name or kind, kind, frame_x + bx / px, frame_y + by / px, bw / px, bh / px, **fields)
