"""The posts, beams and railings of a built structure, for an area spec.

A walk of a structure (a gallery, a catwalk, a scaffold deck) is a one-way
platform or a solid. What holds it up and what keeps a body on it are not
props: they are cells of the `Structure` IntGrid layer, which the room draws
in the build of its theme and no body touches (1=Post, 2=Beam, 3=Rail).

Each helper returns cells as `{kind, px, size}`; `intgrid_ron` writes them
as the `intgrid:` field of a spec:

    cells = trestle(880, floor - 160, 224, floor)
    spec = f"( ... {intgrid_ron(structure=cells)} entities: [...] )"
"""

from __future__ import annotations

GRID = 16
#: The most a deck spans between two posts.
POST_SPACING = 192
#: The thickest solid deck, in cells, that is a walk of a structure.
THIN_DECK = 2
#: A trestle at least this high has a brace between its posts.
BRACE_HEIGHT = 96
#: How far below its line a sloped walk is drawn: a post may start this low.
WALK_THICKNESS = 8


def cell(kind: str, x: int, y: int, w: int, h: int) -> dict:
    for name, value in (("x", x), ("y", y), ("w", w), ("h", h)):
        if value % GRID:
            raise ValueError(f"{kind} {name}={value} is not on the {GRID} px grid")
    if w <= 0 or h <= 0:
        raise ValueError(f"{kind} has no area: {w}x{h}")
    return {"kind": kind, "px": [x, y], "size": [w, h]}


def post(x: int, top: int, bottom: int, w: int = GRID) -> dict:
    """An upright from `top` down to `bottom`."""
    return cell("Post", x, top, w, bottom - top)


def beam(x: int, y: int, w: int, h: int = GRID) -> dict:
    return cell("Beam", x, y, w, h)


def rail(x: int, deck_top: int, w: int, h: int = GRID) -> dict:
    """A railing along `w` standing on a walk whose top is `deck_top`."""
    return cell("Rail", x, deck_top - h, w, h)


def trestle(x: int, y: int, w: int, floor: int, *, deck: int = GRID, rails: bool = False,
            skip: tuple[tuple[int, int], ...] = (), spacing: int = POST_SPACING) -> list[dict]:
    """What holds up a walk at `x..x+w` whose top is `y` and that is `deck`
    thick: a post at each end and one at most each `spacing` between them,
    down to `floor`; a brace between the posts when the trestle is high; a
    railing along its top when `rails`.

    `skip`: the spans of x (a hole in the floor, a door) no post stands in.
    """
    # A post starts at the top of the deck, behind it: a skin draws its deck
    # higher or lower in the cell, and the post meets it either way.
    top, out = y, []
    if floor - (y + deck) < GRID:
        return [rail(x, y, w)] if rails else []
    bays = max(1, -(-(w - GRID) // spacing))
    xs = sorted({x + round((w - GRID) * i / bays / GRID) * GRID for i in range(bays + 1)})
    xs = [px for px in xs if not any(a < px + GRID and px < b for a, b in skip)]
    out += [post(px, top, floor) for px in xs]
    under = y + deck
    if floor - under >= BRACE_HEIGHT and len(xs) > 1:
        mid = under + ((floor - under) // 2 // GRID) * GRID
        out += [beam(a + GRID, mid, b - a - GRID) for a, b in zip(xs, xs[1:]) if b - a > GRID]
    if rails:
        out.append(rail(x, y, w))
    return out


def chain_post_tops(points: list[tuple[int, int]], *, spacing: int = POST_SPACING) -> list[tuple[int, int]]:
    """Where the posts under a sloped walk (a `SurfaceChain` through
    `points`, in px of the level) stand: (x, top) of each, one at each end of
    each segment and one at most each `spacing` between.

    A post is made of cells and a slope is not, so a post moves by up to three
    cells along the walk to where its top meets the walk best. Two segments
    share the post at their joint."""
    def fit(x0, y0, x1, y1, want):
        best = None
        for x in range(want - 3 * GRID, want + 4 * GRID, GRID):
            if x < x0 - GRID / 2 or x + GRID > x1 + GRID / 2:
                continue
            ends = [y0 + (y1 - y0) * (min(max(e, x0), x1) - x0) / (x1 - x0) for e in (x, x + GRID)]
            high, low = min(ends), max(ends)
            for top in (int(high // GRID) * GRID, int(-(-high // GRID)) * GRID):
                over, under = max(0.0, low - top), max(0.0, top - high - WALK_THICKNESS)
                cost = over + 1.5 * under + 0.5 * abs(x - want) / GRID
                if best is None or cost < best[0]:
                    best = (cost, x, top)
        return best[1:] if best else None

    tops: dict[int, int] = {}
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if x1 < x0:
            (x0, y0), (x1, y1) = (x1, y1), (x0, y0)
        if x1 - x0 < GRID:
            continue
        bays = max(1, -(-(x1 - x0 - GRID) // spacing))
        for i in range(bays + 1):
            x = x0 + round((x1 - x0 - GRID) * i / bays / GRID) * GRID
            x -= x % GRID
            found = fit(x0, y0, x1, y1, x)
            if found and all(abs(found[0] - other) > 2 * GRID for other in tops):
                tops[found[0]] = found[1]
    return sorted(tops.items())


def chain_y(points: list[tuple[int, int]], x: float) -> float | None:
    """The y of the chain through `points` at `x`, or None off its ends."""
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if x1 < x0:
            (x0, y0), (x1, y1) = (x1, y1), (x0, y0)
        if x0 <= x <= x1 and x1 > x0:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return None


def chain_posts(points: list[tuple[int, int]], floor: int, *, spacing: int = POST_SPACING,
                skip: tuple[tuple[int, int], ...] = ()) -> list[dict]:
    """The posts under a sloped walk down to `floor` (`chain_post_tops`).

    `skip`: the spans of x (a hole in the floor, a door) no post stands in.
    """
    return [post(x, top, floor) for x, top in chain_post_tops(points, spacing=spacing)
            if floor - top >= 2 * GRID and not any(a < x + GRID and x < b for a, b in skip)]


def parse_points(text: str) -> list[tuple[int, int]]:
    """A `SurfaceChain`'s `points` field ("x,y; x,y; ...") as (x, y) pairs."""
    out = []
    for pair in (text or "").split(";"):
        if pair.strip():
            x, y = pair.split(",")
            out.append((round(float(x)), round(float(y))))
    return out


def intgrid_ron(*, structure: list[dict] = (), climbable: list[dict] = ()) -> str:
    """The `intgrid:` field of an area spec, or "" when it has no cells."""
    if not structure and not climbable:
        return ""

    def rows(cells):
        return "".join(f'\n        (kind: "{c["kind"]}", px: [{c["px"][0]}, {c["px"][1]}], '
                       f'size: [{c["size"][0]}, {c["size"][1]}]),' for c in cells)

    parts = []
    if structure:
        parts.append(f"structure: [{rows(structure)}\n    ]")
    if climbable:
        parts.append(f"climbable: [{rows(climbable)}\n    ]")
    return f"intgrid: ({', '.join(parts)}),"


def derive_supports(collision: list[int], climbable: list[int] | None, c_wid: int, c_hei: int,
                    box: tuple[int, int, int, int], *, rails: bool = True, grid: int = GRID,
                    spacing: int = POST_SPACING, clip: bool = False, chains: list[list[tuple[int, int]]] = (),
                    grounds: list[list[tuple[int, int]]] = ()) -> list[dict]:
    """The posts, braces and railings of each one-way walk in `box` (x, y, w,
    h in px of the level), from the level's own cells.

    A walk is a run of at least two one-way cells (value 2), or a deck of
    solid cells (value 1) at most `THIN_DECK` cells thick with open cells
    under it, with an open cell over each, most of whose length is in `box`. Its posts stand at its ends
    and at most each `spacing` between, under it down to the first cell that
    is not open (or the bottom of `box`); a post is moved in by a cell from
    a ladder in its way. Two posts higher than `BRACE_HEIGHT` have a brace
    between them. With `rails`, a walk higher than `BRACE_HEIGHT` over what
    is under it has a railing, except over a ladder that comes up to it.
    With `clip`, a walk is cut to `box` and built there however little of
    it is in the box (a deck that runs on into a roof drawn by a prop).

    A sloped walk is a `SurfaceChain`, not cells: each of `chains` (its
    points, in px of the level) most of whose width is in `box` has posts
    (`chain_post_tops`) down to the first cell that is not open. Each of
    `grounds` (every chain of the room, the filled ones too) is ground: a
    post stops at the first one under it.
    """
    one_way, solid, solidish = 2, 1, (1, 2, 3, 4, 5)

    def at(grid_csv, cx, cy):
        if grid_csv is None or not (0 <= cx < c_wid and 0 <= cy < c_hei):
            return 0
        return grid_csv[cy * c_wid + cx]

    bx, by, bw, bh = box
    cx0, cy0 = max(0, bx // grid), max(0, by // grid)
    cx1, cy1 = min(c_wid, -(-(bx + bw) // grid)), min(c_hei, -(-(by + bh) // grid))
    def _open_below(col, y):
        n = 0
        while y + n < c_hei and at(collision, col, y + n) == 0:
            n += 1
        return n

    def chain_ground(col, y, limit):
        """The row of the first chain under row `y` in column `col`."""
        best = limit
        for points in [*chains, *grounds]:
            cy = chain_y(points, col * grid + grid / 2)
            if cy is not None and cy >= (y + 1) * grid:
                best = min(best, int(cy // grid))
        return best

    out: list[dict] = []
    for points in chains:
        xs = [x for x, _ in points]
        inside = min(max(xs), bx + bw) - max(min(xs), bx)
        if max(xs) - min(xs) < grid or inside < 0.6 * (max(xs) - min(xs)):
            continue
        for x, top in chain_post_tops(points, spacing=spacing):
            col, row = x // grid, top // grid
            y = min(row + 1 + _open_below(col, row + 1), chain_ground(col, row + 1, c_hei))
            if y - row >= 2 and not at(climbable, col, row + 1):
                out.append(post(x, top, y * grid))
    for cy in range(cy0, cy1):
        cx = 0
        while cx < c_wid:
            value = at(collision, cx, cy)
            if not (value in (one_way, solid) and at(collision, cx, cy - 1) not in solidish):
                cx += 1
                continue
            start = cx
            while cx < c_wid and at(collision, cx, cy) == value and at(collision, cx, cy - 1) not in solidish:
                cx += 1
            end = cx
            if clip:
                start, end = max(start, cx0), min(end, cx1)
            inside = min(end, cx1) - max(start, cx0)
            if end - start < 2 or inside < 0.6 * (end - start):
                continue
            # The underside of the deck: its cells may be stacked.
            under = cy + 1
            while under < c_hei and all(at(collision, x, under) == value for x in (start, end - 1)):
                under += 1
            if value == solid:
                # Ground, a wall or a deck too thick for a structure: no posts.
                thick = under - cy
                open_under = sum(at(collision, x, under) == 0 for x in range(start, end))
                if thick > THIN_DECK or open_under < 0.6 * (end - start):
                    continue

            def ground(col):
                y = under
                while y < cy1 and at(collision, col, y) == 0:
                    y += 1
                return min(y, chain_ground(col, under, cy1))

            def laddered(col, y_to):
                return any(at(climbable, col, y) for y in range(under, y_to))

            bays = max(1, -(-(end - start - 1) * grid // spacing))
            cols = sorted({start + round((end - start - 1) * i / bays) for i in range(bays + 1)})
            posts = []
            for col in cols:
                step = 1 if col < (start + end) // 2 else -1
                for shifted in (col, col + step, col + 2 * step):
                    if start <= shifted < end and not laddered(shifted, ground(shifted)):
                        col = shifted
                        break
                else:
                    continue
                bottom = ground(col)
                if bottom - under >= 1:
                    posts.append((col, bottom))
            posts = sorted(set(posts))
            # A post starts at the top of its deck, behind it: a skin draws
            # its deck higher or lower in the cell, and the post meets it
            # either way.
            for col, bottom in posts:
                out.append(post(col * grid, cy * grid, bottom * grid))
            for (a, a_bottom), (b, b_bottom) in zip(posts, posts[1:]):
                low = min(a_bottom, b_bottom)
                if (low - under) * grid >= BRACE_HEIGHT and b - a > 1:
                    mid = under + (low - under) // 2
                    out.append(beam((a + 1) * grid, mid * grid, (b - a - 1) * grid))
            height = max((bottom - under for _, bottom in posts), default=0) * grid
            if rails and height >= BRACE_HEIGHT:
                span = []
                for col in range(start, end):
                    open_above = at(collision, col, cy - 1) == 0 and not at(climbable, col, cy - 1) and not at(climbable, col, cy)
                    if open_above:
                        span.append(col)
                    if span and (not open_above or col == end - 1):
                        if len(span) >= 2:
                            out.append(rail(span[0] * grid, cy * grid, len(span) * grid))
                        span = []
    return out
