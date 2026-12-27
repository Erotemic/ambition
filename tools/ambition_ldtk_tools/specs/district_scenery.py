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


#: The scale of the game (`world_units_per_metre`, `character_catalog.ron`).
UNITS_PER_CM = 0.485

#: How high the whole drawing of a loose piece is, in centimetres: a desk with
#: its letter rack, a washstand with its mirror. A person is 150 to 190
#: (docs/planning/game/rescaling-campaign.md). The piece keeps its shape.
HEIGHT_CM = {
    "math_hotel_armchair": 112, "math_hotel_bed_double_claret": 128, "math_hotel_bed_double_green": 128,
    "math_hotel_bed_single_blue": 124, "math_hotel_bed_single_cream": 124, "math_hotel_chair": 95, "math_hotel_desk_chair": 102,
    "math_hotel_dresser": 215, "math_hotel_floor_lamp": 180, "math_hotel_housekeeping_cart": 130, "math_hotel_kitchen_table": 108,
    "math_hotel_luggage": 95, "math_hotel_nightstand": 64, "math_hotel_painting_harbour": 80, "math_hotel_painting_hylbert": 102,
    "math_hotel_painting_proof": 112, "math_hotel_planter": 80, "math_hotel_radiator": 82, "math_hotel_stove": 205,
    "math_hotel_table_lamp": 58, "math_hotel_telephone": 30, "math_hotel_trunk": 68, "math_hotel_wardrobe": 220,
    "math_hotel_washstand": 200, "math_hotel_writing_desk": 125,
    "math_cafe_chair": 98, "math_office_cabinet": 195, "math_office_drafting": 118, "math_office_theodolite": 155, "math_obs_desk": 105,
}


def foot(kind: str, px: float = 2.0) -> float:
    """How far below the top of its frame the art of `kind` ends, in world
    units: what stands on a floor is placed by it, so a piece that is drawn
    again at another height still stands there."""
    _x, y, _w, h = body_box(kind)
    return (y + h) / (pixels_per_unit(kind) or px)


def units(cm):
    """Centimetres in world units."""
    return round(cm * UNITS_PER_CM)


def furniture_size(kind):
    """The width and height in world units of a piece in `HEIGHT_CM`."""
    _x, _y, w, h = body_box(kind)
    height = HEIGHT_CM[kind] * UNITS_PER_CM
    return round(w * height / h), round(height)
