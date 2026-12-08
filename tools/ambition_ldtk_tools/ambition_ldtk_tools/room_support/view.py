"""A text picture of a rectangle of a level: terrain cells and entity boxes.

One character is one `cell` px square (default: the level's grid). Terrain
glyphs: `#` solid, `=` one-way, `!` hazard, `b` blink, `H` ladder, `v` vine,
`|` climbable wall, `~` water, `.` empty. Each entity in view gets a letter
that fills its box. A mover's sweep beyond its box shows as `:`. The legend
lists each letter with its iid and box.
"""

from __future__ import annotations

from ambition_ldtk_tools.room_support.geometry import Rect, RoomGeometry

TERRAIN = {
    ("Collision", "Solid"): "#",
    ("Collision", "OneWayUp"): "=",
    ("Collision", "Hazard"): "!",
    ("Collision", "BlinkSoft"): "b",
    ("Collision", "BlinkHard"): "b",
    ("Climbable", "Ladder"): "H",
    ("Climbable", "Vine"): "v",
    ("Climbable", "Wall"): "|",
}
# Letters that are no terrain glyph.
LETTERS = "ABCDEFGIJKLMNOPQRSTUWXYZacdefghijkmnopqrstuwxyz0123456789"
#: Boxes that frame a room rather than sit in it.
FRAMING = {"CameraZone", "GravityZone"}


def render(geo: RoomGeometry, rect: Rect, cell: int | None = None, *, show_backdrops: bool = False) -> str:
    cell = cell or geo.grid
    cols = max(1, -(-rect.w // cell))
    rows = max(1, -(-rect.h // cell))
    grid = [["." for _ in range(cols)] for _ in range(rows)]

    def paint(r: Rect, ch: str, *, over: str | None = None, outline: bool = False) -> None:
        r0, r1 = (r.y0 - rect.y0) // cell, -(-(r.y1 - rect.y0) // cell) - 1
        c0, c1 = (r.x0 - rect.x0) // cell, -(-(r.x1 - rect.x0) // cell) - 1
        for row in range(max(0, r0), min(rows, r1 + 1)):
            for col in range(max(0, c0), min(cols, c1 + 1)):
                if outline and r0 < row < r1 and c0 < col < c1:
                    continue
                if over is None or grid[row][col] in over:
                    grid[row][col] = ch

    for row in range(rows):
        for col in range(cols):
            x, y = rect.x0 + col * cell + cell // 2, rect.y0 + row * cell + cell // 2
            if geo.value_name("Water", x, y):
                grid[row][col] = "~"
            for layer in ("Climbable", "Collision"):
                name = geo.value_name(layer, x, y)
                if name:
                    grid[row][col] = TERRAIN.get((layer, name), "?")

    legend = []
    shown = [e for e in geo.entities if e.reach.intersects(rect) and e.identifier not in FRAMING]
    backdrops = []
    if not show_backdrops:
        # A non-surface box that covers the whole view is scenery behind it.
        backdrops = [e for e in shown if not e.surface and not e.swept and e.rect.union(rect) == e.rect]
        shown = [e for e in shown if e not in backdrops]
    shown.sort(key=lambda e: -(e.rect.w * e.rect.h))  # small boxes drawn last stay visible
    # A box over a quarter of the view is drawn as its outline, over open
    # cells only, so the terrain and the boxes inside it stay readable.
    big = {id(e) for e in shown if e.rect.w * e.rect.h * 4 >= rect.w * rect.h}
    lettered = list(zip(LETTERS, shown))
    for letter, e in lettered:
        if id(e) in big:
            paint(e.rect, letter, over=".~", outline=True)
    for letter, e in lettered:
        if e.swept:
            paint(e.swept, ":", over=".~" + "".join(l for l, x in lettered if id(x) in big))
    for letter, e in lettered:
        if id(e) not in big:
            paint(e.rect, letter)
        extra = f"; {e.motion}, reach {e.swept}" if e.swept else ""
        shape = " (outline)" if id(e) in big else ""
        legend.append(f"  {letter} {e.label} {e.rect} ({e.rect.w}x{e.rect.h}){shape}{extra}")
    if len(shown) > len(LETTERS):
        legend.append(f"  (+{len(shown) - len(LETTERS)} more not lettered)")

    ruler_every = 8
    head = f"{geo.level.get('identifier')} {rect}, 1 char = {cell} px"
    top = "      " + "".join(
        f"{rect.x0 + c * cell:<{ruler_every}}"[:ruler_every] if c % ruler_every == 0 else "" for c in range(0, cols, ruler_every)
    )
    lines = [head, top]
    for row in range(rows):
        lines.append(f"{rect.y0 + row * cell:>5} " + "".join(grid[row]))
    lines.append("legend: # solid  = one-way  ! hazard  H ladder  v vine  ~ water  : sweep")
    lines += legend
    if backdrops:
        lines.append(f"  (not drawn: {len(backdrops)} backdrop box(es) covering the view: " + ", ".join(e.iid for e in backdrops[:4]) + ")")
    return "\n".join(lines) + "\n"
