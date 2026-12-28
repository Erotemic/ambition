"""Where each tile of the starter tileset is, and the LDtk rules for it.

The picture is `starter_tileset` of the sprite renderer
(`targets/tiles/starter_tileset.py`), which has the same places. An author can
draw over it and keep the rules.
"""

from __future__ import annotations

from typing import Any, Callable

TILE, COLUMNS, ROWS = 16, 8, 10

N, NE, E, SE, S, SW, W, NW = (1 << bit for bit in range(8))
_CORNERS = {NE: N | E, SE: S | E, SW: S | W, NW: N | W}
#: Tile `i` is earth with these neighbours. A corner counts only when both
#: sides beside it are earth.
EARTH_MASKS = sorted({
    sum(bit for bit in (N, E, S, W) if mask & bit)
    | sum(corner for corner, sides in _CORNERS.items() if mask & corner and mask & sides == sides)
    for mask in range(256)
})
PLANK_ALONE, PLANK_LEFT, PLANK, PLANK_RIGHT = 48, 49, 50, 51
LADDER, LADDER_TOP = 52, 53

#: The bit of each cell of a 3 by 3 pattern, row by row.
_PATTERN = (NW, N, NE, W, 0, E, SW, S, SE)


def rule(uid: int, tile: int, pattern: list[int], outside: int | None = None) -> dict[str, Any]:
    return {
        "uid": uid, "active": True, "size": 3 if len(pattern) == 9 else 1, "tileRectsIds": [[tile]], "alpha": 1,
        "chance": 1, "breakOnMatch": True, "pattern": pattern, "flipX": False, "flipY": False, "xModulo": 1,
        "yModulo": 1, "xOffset": 0, "yOffset": 0, "tileXOffset": 0, "tileYOffset": 0, "tileRandomXMin": 0,
        "tileRandomXMax": 0, "tileRandomYMin": 0, "tileRandomYMax": 0, "checker": "None", "tileMode": "Single",
        "pivotX": 0, "pivotY": 0, "outOfBoundsValue": outside, "invalidated": False, "perlinActive": False,
        "perlinSeed": 0, "perlinScale": 0.2, "perlinOctaves": 2,
    }


def earth_rules(value: int, alloc: Callable[[], int]) -> list[dict[str, Any]]:
    """One rule for each earth tile. The earth goes on outside the room."""
    rules = []
    for tile, mask in enumerate(EARTH_MASKS):
        def cell(bit: int) -> int:
            if bit == 0 or mask & bit:
                return value
            sides = _CORNERS.get(bit, 0)
            return -value if mask & sides == sides else 0
        rules.append(rule(alloc(), tile, [cell(bit) for bit in _PATTERN], outside=value))
    return rules


def plank_rules(value: int, alloc: Callable[[], int]) -> list[dict[str, Any]]:
    """A run of planks has an end where the next cell is not a plank."""
    def row(left: int, right: int) -> list[int]:
        return [0, 0, 0, left, value, right, 0, 0, 0]

    return [
        rule(alloc(), PLANK_ALONE, row(-value, -value), outside=value),
        rule(alloc(), PLANK_LEFT, row(-value, value), outside=value),
        rule(alloc(), PLANK_RIGHT, row(value, -value), outside=value),
        rule(alloc(), PLANK, [value]),
    ]


def ladder_rules(value: int, alloc: Callable[[], int]) -> list[dict[str, Any]]:
    return [
        rule(alloc(), LADDER_TOP, [0, -value, 0, 0, value, 0, 0, 0, 0], outside=0),
        rule(alloc(), LADDER, [value]),
    ]
