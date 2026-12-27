"""Carry Scene Composer compositions into rooms as `SceneryCard`s.

The cards are written to the world's card file (`<world>.scenery.json`, see
`ldtk/scenery_file.py`), never into the LDtk file: the room stays editable.

    scenery list                    the rooms the transfer table dresses
    scenery plan  [--room ROOM]     what each room would receive, why a card is left out, and its cost
    scenery check [--room ROOM]     the rooms whose cards are not what apply would write now
    scenery audit [--room ROOM]     the cards whose foot shows in the air from some view, or that cover a feature (slow)
    scenery edges [--room ROOM]     where a picture's straight cut edge shows in play (`scenery_edges`); `apply --room` also reports it
    scenery ledges [--room ROOM]    near ground that draws a ledge where the room has no walk, not in the row's `ledges_ok`
    scenery view --room ROOM [--at X,Y]   the room's saved cards from a play camera, gaps in magenta (`scenery_view`)
    scenery apply [--room ROOM]     replace the room's SceneryCards with the composition's

The transfer table is `tools/ambition_editor/scenes/room_scenery.json`. Each
row names a room, its world file, a composition (a Scene Composer recipe in
`tools/ambition_editor/scenes/`) and the room point of the composition's
origin; or `fit` places a generic composition by its reference actor (see
`fit_row`), which is all a room it was not made for needs. `copies`
(`[[dx, dy, mirrored], ...]`) repeats the composition
across a wider room; a mirrored copy is the composition reflected about its
origin. `recede_play_plane` moves a generic composition's play-plane art (its
mesas, paths and dressing) that many units behind the play plane, off the
interaction plane; `drop_play_plane` leaves it out instead. A world with `air`
in the table (`{depth, haze, color}`) sends the land of that layer `depth` back,
in at least `haze`, and leaves out its man-made pieces: they look like routes of
the room, and are not; and
`foreground_below` (the composition's walk line, scene y) leaves out each card
in front of the play plane that rises above it. `"ground_in_play": false`
leaves out a floating card whose ground copy would draw a ledge in the play
where the room has no walk (`false_ground`; `scenery ledges` lists such
ledges in every room). `carry_on` (`{card id: {"right": 1}}`) continues a
landform past its cut side with its mirror image (`scenery_edges.carry_on`), and
`edges_ok` (`{"card id side": why}`) keeps a cut that someone looked at.
Cards of a `SINGLETON_BANDS` band (`sky`: a planet, clouds) are not repeated
by `copies`. `light_from_composition` lowers the room's `darkness` to the light its
composition declares (`card_ambient`). `only_bands` takes only the named bands (a composition whose other bands
are not this room's, such as a city's door-bearing frontages). `replaces` names the decorative prop kinds of the room that the
composition supersedes: `apply` removes those props (never a breakable one),
and the room's generator leaves them out. Edit the recipe in Scene Composer, then run `scenery apply`. The
room's gameplay entities, collision and doors are not touched: `apply`
replaces only the room's `SceneryCard` entities.

A composition card becomes one `SceneryCard`. Its placement is resolved here,
once, from the composer's own vocabulary:

* the size is the target's logical frame size (the composer registry) times
  the card's scale and repeat, and the box is the whole untrimmed frame, so
  the anchor and transparent margins land where the composer put them;
* scene x is room x plus the origin x; scene y (up) is the origin y minus room
  y (down); scene z (toward the camera) is the card's depth, unchanged;
* tint is the card's tint times the scene's `card_ambient`; haze is the
  scene's fog at the card's depth.

A card is left out, and reported, when its band or id is excluded by the
row (the composition's stand-ins for the room's own geometry, fixtures,
doors and breakables), when its category is not `props`, or when its target
has no logical size, or when it stands in front of the play plane and its
opaque art reaches into the play span (ceiling underside to deepest walkable
surface) of a column of the room it covers: it would hide the play; or when
it covers half a feature's box (`front_over_play`): a bank over a pickup. Leaving out a support also leaves
out its children: a child is never carried without the card it stands on.

`plan` gives each room's cost: its cards, the draws the card view makes of
them (a run of still, coplanar copies is one draw), the cards with an opaque
interior, and how many times over the drawn parts of the cards (their
`cover`) cover a view at the room's centre. `check` exits 1 when a room's composition, row or published
art changed since its `apply`.

Run with an interpreter that has the sprite renderer's dependencies (the
composer registry imports its painters): `tools/ambition_sprite2d_renderer`'s
environment, or `scripts/regen/scenery.sh`.
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

from .ldtk.paths import default_worlds_dir

REPO = Path(__file__).resolve().parents[3]
SCENES = REPO / "tools" / "ambition_editor" / "scenes"
TABLE = SCENES / "room_scenery.json"
WORLDS = default_worlds_dir()
#: The backdrop recipes of the dressed rooms, merged with `room_themes.json`.
BACKDROPS = REPO / "game" / "ambition_content_library" / "authored" / "runtime" / "data" / "scenery_backdrops.json"
#: The tallest view a room's sky must cover (room units at the play plane),
#: and the lens: a zoomed-out camera of this height sees the sky's edge last.
COVER_VIEW = (1800.0, 1000.0)
LENS_DEGREES = 22.0
# The play plane's eye distance for a `COVER_VIEW`-high view.
LENS_EYE = COVER_VIEW[1] / (2 * math.tan(math.radians(LENS_DEGREES / 2)))
#: How far (room units) a foreground card's top may rise over the walk line:
#: a bank's grass tips, not a wall.
WALK_TOLERANCE = 24.0
#: A generic composition's cards this near the play plane are its play-plane
#: art (`recede_play_plane`).
PLAY_PLANE_BAND = 10.0
#: How much of a card's tint stays in a row with its own `air`.
AIR_TINT = 0.3
#: How far behind the play the least haze of a row's `air` starts.
AIR_NEAR = 100.0
#: How far a foreground vault may hang under a ceiling's underside.
CEILING_TOLERANCE = 32.0

#: Bands of a composition that stand in for what the room already has: its
#: collision, built fixtures, doors, breakables, pickups, mechanisms, water
#: and the reference actor. A row adds to this list with `exclude_bands`.
STAND_IN_BANDS = frozenset({
    "reference-geometry", "reference-water", "existing-fixtures", "existing-breakables",
    "existing-mechanisms", "existing-pickups", "play-plane", "play-ground", "play-terrain",
    "room-architecture", "room-fixtures", "room-doors", "preview-room-labels", "route-overlays",
})


# How far a card's art may be magnified in play: its scale times the
# perspective growth at its depth, from the play plane's eye. A study framed
# from far away (a city overview) has near cards that a room's camera sees
# blown up past their art; they read as blur. A row can set its own with
# `max_magnification`.
MAX_MAGNIFICATION = 4.0

# Bands whose cards are one of a kind in the picture (a planet, the sky's
# clouds): the composition's mirrored `copies` do not repeat them. A row can
# name its own with `singleton_bands`.
SINGLETON_BANDS = frozenset({"sky"})


def in_the_sky(band: str | None) -> bool:
    """A band of the sky (`sky`, `math-sky-far`, `sky-math`, `clouds`,
    `celestial`): its cards float by design and stand on nothing."""
    words = set((band or "").split("-"))
    return bool(words & {"sky", "clouds", "celestial"})


def _hex(rgb) -> str:
    return "#" + "".join(f"{max(0, min(255, round(c * 255))):02x}" for c in rgb)


def _rgb(text: str | None) -> tuple[float, float, float]:
    text = (text or "#ffffff").lstrip("#")
    return tuple(int(text[i:i + 2], 16) / 255 for i in (0, 2, 4))


class Sizes:
    """Logical frame sizes from the composer registry, one lookup per target."""

    def __init__(self, repo: Path = REPO):
        editor = repo / "tools" / "ambition_editor"
        if str(editor) not in sys.path:
            sys.path.insert(0, str(editor))
        from asset_index import scene_authoring

        self._registry = scene_authoring
        self._repo = repo
        self._cache: dict[str, tuple[float, float] | None] = {}

    def __call__(self, target: str):
        if target not in self._cache:
            try:
                size = self._registry.asset(self._repo, target).get("size")
                self._cache[target] = (float(size[0]), float(size[1])) if size else None
            except Exception:
                self._cache[target] = None
        return self._cache[target]

    def role(self, target: str) -> str:
        """What the art is, as its own module states it: `terrain`,
        `foreground` (a plant or a stone), `middle` (man-made), and so on."""
        _, module = self._registry.registry(self._repo)[0][target]
        return getattr(module, "ROLES", {}).get(target, "middle")


class Crowns:
    """The opaque span of a composition card, from its published frame: for
    each of `SAMPLES` columns across the frame, the first and last opaque
    rows (fractions of the height from the top), or None for a clear column."""

    SAMPLES = 48

    def __init__(self, repo: Path = REPO):
        editor = repo / "tools" / "ambition_editor"
        if str(editor) not in sys.path:
            sys.path.insert(0, str(editor))
        from asset_index.scene_preview import Assets

        self._assets = Assets(repo, SCENES, "published")
        self._cache: dict[tuple, list] = {}

    def __call__(self, card: dict):
        key = (card["target"], card.get("row", "idle"), int(card.get("frame", 0)))
        if key not in self._cache:
            try:
                frame = self._assets.read_target(card["target"], card.get("module"), card.get("category", "props"),
                                                 card.get("row", "idle"), int(card.get("frame", 0)))
                alpha = frame.image.getchannel("A")
                w, h = alpha.size
                data = alpha.load()
                spans = []
                for n in range(self.SAMPLES):
                    x = min(w - 1, int((n + 0.5) * w / self.SAMPLES))
                    rows = [y for y in range(h) if data[x, y] >= 128]
                    spans.append((rows[0] / h, (rows[-1] + 1) / h) if rows else None)
                self._cache[key] = spans
            except Exception:
                self._cache[key] = None
        return self._cache[key]


class Cores:
    """The fully opaque interior of a card's published frame: up to four
    disjoint rectangles of `CELLS`-grid cells whose every pixel is opaque, as
    normalized `(x0, y0, x1, y1)` of the logical frame, y down.

    The card view draws a deep card's interior first, so its depth hides what
    stands behind it (`SceneryCardSpec::core`). The renderer never shows a
    texel of it that is not opaque: a stale interior only hides less."""

    CELLS = 96
    # A rectangle with less of the frame than this hides too little to pay
    # for its pieces.
    MIN_AREA = 0.04

    def __init__(self, crowns: "Crowns"):
        self._assets = crowns._assets
        self._cache: dict[tuple, tuple | None] = {}

    def __call__(self, card: dict):
        key = (card["target"], card.get("row", "idle"), int(card.get("frame", 0)))
        if key not in self._cache:
            try:
                frame = self._assets.read_target(card["target"], card.get("module"), card.get("category", "props"),
                                                 card.get("row", "idle"), int(card.get("frame", 0)))
                self._cache[key] = opaque_core(frame.image, self.CELLS, self.MIN_AREA)
            except Exception:
                self._cache[key] = None
        return self._cache[key]


class Covers:
    """The part of a card's published frame that has any art: rectangles of a
    `CELLS`-grid whose union holds every texel that is not clear, grown by one
    cell so linear filtering at an edge reads nothing the card drops; as
    normalized `(x0, y0, x1, y1)` of the logical frame, y down. Empty when the
    art fills nearly all of its frame (`FULL`), where a box costs no more.

    The card view draws only these rectangles of the card (`SceneryCardSpec::
    cover`): the clear part of a large card is never rasterized."""

    CELLS = 32
    FULL = 0.85

    def __init__(self, crowns: "Crowns"):
        self._assets = crowns._assets
        self._cache: dict[tuple, list] = {}

    def __call__(self, card: dict):
        key = (card["target"], card.get("row", "idle"), int(card.get("frame", 0)))
        if key not in self._cache:
            try:
                frame = self._assets.read_target(card["target"], card.get("module"), card.get("category", "props"),
                                                 card.get("row", "idle"), int(card.get("frame", 0)))
                self._cache[key] = art_cover(frame.image, self.CELLS, self.FULL)
            except Exception:
                self._cache[key] = []
        return self._cache[key]


class Heads:
    """Where a card's art is cut flat at its top: `(top, bottom)`, the
    normalized rows (y down) of the frame's first band of solid rows, when
    the first solid row is opaque across most of the frame's width (a
    ceiling's mass, a curtain's hem) and lies near the frame's top; else
    None. Such a card's top edge is a straight cut: `crown_the_cut` hides
    it. The band is at most `BAND` of the frame, and at least two rows."""

    WIDE = 0.4
    SOLID = 0.85
    SEARCH = 0.06
    BAND = 0.03

    def __init__(self, crowns: "Crowns"):
        self._assets = crowns._assets
        self._cache: dict[tuple, tuple | None] = {}

    def __call__(self, card: dict):
        key = (card["target"], card.get("row", "idle"), int(card.get("frame", 0)))
        if key not in self._cache:
            try:
                import numpy as np

                frame = self._assets.read_target(card["target"], card.get("module"), card.get("category", "props"),
                                                 card.get("row", "idle"), int(card.get("frame", 0)))
                alpha = np.asarray(frame.image.getchannel("A"))
                h = alpha.shape[0]

                def wide(r):
                    solid, art = alpha[r] >= 250, alpha[r] > 0
                    return art.any() and solid.mean() >= self.WIDE and solid.sum() >= self.SOLID * art.sum()

                first = next((r for r in range(min(h, int(self.SEARCH * h) + 1)) if wide(r)), None)
                found = None
                if first is not None:
                    last = first
                    while last + 1 < min(h, first + max(2, int(self.BAND * h))) and wide(last + 1):
                        last += 1
                    if last > first:
                        found = (first / h, (last + 1) / h)
                self._cache[key] = found
            except Exception:
                self._cache[key] = None
        return self._cache[key]


class Feet:
    """Where a card's art stands on a flat cut foot: the centre of its frame's
    last solid row (normalized, y down) when that row is opaque across most
    of the frame's width (a landform, a bank, a wall), not a trunk or a post;
    else None. Such a card carries a `skirt` from that row: the renderer
    continues the row down, so the cut never shows as an edge in the air.
    The row is looked for above the art's soft edge and clear margin."""

    WIDE = 0.4
    SOLID = 0.85
    # How far above the frame's foot the solid row may be.
    SEARCH = 0.06

    def __init__(self, crowns: "Crowns"):
        self._assets = crowns._assets
        self._cache: dict[tuple, float | None] = {}

    def __call__(self, card: dict):
        key = (card["target"], card.get("row", "idle"), int(card.get("frame", 0)))
        if key not in self._cache:
            try:
                import numpy as np

                frame = self._assets.read_target(card["target"], card.get("module"), card.get("category", "props"),
                                                 card.get("row", "idle"), int(card.get("frame", 0)))
                alpha = np.asarray(frame.image.getchannel("A"))
                h = alpha.shape[0]
                found = None
                for r in range(h - 1, max(-1, h - 1 - int(self.SEARCH * h) - 1), -1):
                    solid, art = alpha[r] >= 250, alpha[r] > 0
                    if art.any():
                        # Wide, and solid where it has art: not a fringe of grass.
                        if solid.mean() >= self.WIDE and solid.sum() >= self.SOLID * art.sum():
                            found = (r + 0.5) / h
                            break
                self._cache[key] = found
            except Exception:
                self._cache[key] = None
        return self._cache[key]


def art_cover(image, cells: int, full: float):
    """Rectangles of a `cells` grid that hold every texel of `image` with any
    alpha, grown one cell, normalized; empty above `full` of the frame."""
    import numpy as np

    alpha = np.asarray(image.getchannel("A"))
    h, w = alpha.shape
    size = max(1, -(-max(w, h) // cells))
    rows, cols = -(-h // size), -(-w // size)
    padded = np.zeros((rows * size, cols * size), dtype=alpha.dtype)
    padded[:h, :w] = alpha
    used = padded.reshape(rows, size, cols, size).max(axis=(1, 3)) > 0
    grown = used.copy()
    grown[1:, :] |= used[:-1, :]
    grown[:-1, :] |= used[1:, :]
    grown[:, 1:] |= grown[:, :-1].copy()
    grown[:, :-1] |= grown[:, 1:].copy()
    if grown.mean() > full:
        return []
    # Row spans, and a span merged with the same span of the row above.
    rects, open_spans = [], {}
    for r in range(rows + 1):
        spans = set()
        if r < rows:
            c = 0
            while c < cols:
                if grown[r, c]:
                    start = c
                    while c < cols and grown[r, c]:
                        c += 1
                    spans.add((start, c))
                c += 1
        for span in list(open_spans):
            if span not in spans:
                rects.append((span[0], open_spans.pop(span), span[1], r))
        for span in spans:
            open_spans.setdefault(span, r)
    return [(x0 * size / w, y0 * size / h, min(w, x1 * size) / w, min(h, y1 * size) / h)
            for x0, y0, x1, y1 in sorted(rects, key=lambda q: (q[1], q[0]))]


def opaque_core(image, cells: int, min_area: float, most: int = 4):
    """Up to `most` disjoint all-opaque rectangles of `image` on a grid of at
    most `cells` cells a side, largest first, normalized; each at least
    `min_area` of the image. Empty when the art has no such interior."""
    import numpy as np

    alpha = np.asarray(image.getchannel("A"))
    h, w = alpha.shape
    size = max(1, -(-max(w, h) // cells))
    rows, cols = -(-h // size), -(-w // size)
    padded = np.zeros((rows * size, cols * size), dtype=alpha.dtype)
    padded[:h, :w] = alpha
    solid = padded.reshape(rows, size, cols, size).min(axis=(1, 3)) == 255
    # One cell in from any edge that is not opaque: the renderer sets an
    # interior back behind its card, where it projects a little nearer the
    # centre of view; the margin keeps it under opaque art.
    inner = solid.copy()
    inner[1:, :] &= solid[:-1, :]
    inner[:-1, :] &= solid[1:, :]
    inner[:, 1:] &= solid[:, :-1]
    inner[:, :-1] &= solid[:, 1:]
    solid = inner
    found = []
    while len(found) < most:
        area, box = _largest_rectangle(solid)
        if box is None or area * size * size < min_area * w * h:
            break
        x0, y0, x1, y1 = box
        solid[y0:y1, x0:x1] = False
        found.append((x0 * size / w, y0 * size / h, min(w, x1 * size) / w, min(h, y1 * size) / h))
    return found


def _largest_rectangle(solid):
    """`(cells, (x0, y0, x1, y1))` of the largest rectangle of true cells:
    a histogram per row, a stack per histogram."""
    import numpy as np

    rows, cols = solid.shape
    best, heights = (0, None), np.zeros(cols, dtype=int)
    for r in range(rows):
        heights = np.where(solid[r], heights + 1, 0)
        stack: list[int] = []
        for c in range(cols + 1):
            height = heights[c] if c < cols else 0
            while stack and heights[stack[-1]] >= height:
                top = int(heights[stack.pop()])
                left = stack[-1] + 1 if stack else 0
                if top * (c - left) > best[0]:
                    best = (top * (c - left), (left, r - top + 1, c, r + 1))
            stack.append(c)
    return best


def collision_cells(level: dict) -> tuple[int, int, int, list[int]]:
    """`(cell, columns, rows, csv)`: the collision grid of `level`, with the
    floors a room builds from collision entities (`Solid`,
    `OneWayPlatform`, a filled `SurfaceChain`) written into it: 1 solid, 2
    one-way, 0 open."""
    layer = next(li for li in level["layerInstances"] if li["__identifier"] == "Collision")
    g, cw, ch = layer["__gridSize"], layer["__cWid"], layer["__cHei"]
    csv = list(layer["intGridCsv"])
    # A room can build its floors from collision entities as well as cells.
    for li in level["layerInstances"]:
        for e in li.get("entityInstances") or []:
            fields = {fi["__identifier"]: fi.get("__value") for fi in e.get("fieldInstances") or []}
            if e.get("__identifier") == "SurfaceChain" and fields.get("fill") and fields.get("points"):
                # A filled chain is ground under its line.
                points = [tuple(float(v) for v in pair.split(",")) for pair in str(fields["points"]).split(";") if pair.strip()]
                for (ax, ay), (bx, by) in zip(points, points[1:]):
                    for cx in range(max(0, int(min(ax, bx) // g)), min(cw, int(max(ax, bx) // g) + 1)):
                        x = (cx + 0.5) * g
                        if bx != ax and not min(ax, bx) <= x <= max(ax, bx):
                            continue
                        y = ay if bx == ax else ay + (by - ay) * (x - ax) / (bx - ax)
                        for cy in range(max(0, int(y // g)), ch):
                            if csv[cy * cw + cx] == 0:
                                csv[cy * cw + cx] = 1
                continue
            kind = {"Solid": 1, "OneWayPlatform": 2}.get(e.get("__identifier"))
            if kind is None:
                continue
            (x, y), w, h = e["px"], e["width"], e["height"]
            rows = range(max(0, y // g), min(ch, -(-(y + h) // g))) if kind == 1 else range(max(0, y // g), min(ch, y // g + 1))
            for cy in rows:
                for cx in range(max(0, x // g), min(cw, -(-(x + w) // g))):
                    if csv[cy * cw + cx] == 0:
                        csv[cy * cw + cx] = kind
    return g, cw, ch, csv


def walk_tops(level: dict) -> tuple[int, list[list[float]]]:
    """`(cell, tops)`: for each collision column of `level`, the room y of
    every walkable surface in it (a solid or one-way cell under an open one)."""
    g, cw, ch, csv = collision_cells(level)
    return g, [[cy * g for cy in range(1, ch) if csv[cy * cw + cx] in (1, 2) and csv[(cy - 1) * cw + cx] == 0]
               for cx in range(cw)]


def open_columns(level: dict) -> tuple[int, list[tuple[float, float] | None]]:
    """`(cell, spans)`: for each collision column of `level`, the room y
    (down) span where its play can be: from the underside of its ceiling
    (the first open cell) to its deepest walkable surface, or to the room's
    bottom for a column open to it (a shaft, a pit)."""
    g, cw, ch, csv = collision_cells(level)
    spans = []
    for cx in range(cw):
        column = [csv[cy * cw + cx] for cy in range(ch)]
        first_open = next((cy for cy, cell in enumerate(column) if cell == 0), None)
        if first_open is None:
            spans.append(None)  # solid from top to bottom: no play here
            continue
        surfaces = [cy * g for cy in range(1, ch) if column[cy] in (1, 2) and column[cy - 1] == 0]
        deepest = float(level["pxHei"]) if column[-1] == 0 or not surfaces else float(max(surfaces))
        spans.append((float(first_open * g), deepest))
    return g, spans


def foreground_hides_play(entity: dict, card: dict, spans_of_card, room) -> str | None:
    """Why the foreground `entity` would hide the room's play, or None.

    In each column it covers, the card's opaque span must stay outside the
    column's play span (`open_columns`): a bank below the deepest walk, a
    vault above the ceiling's underside. A perspective camera only pushes a
    foreground card away from the centre of view, so a card clear of the
    play in room space stays clear in every head-on view."""
    if spans_of_card is None:
        return None
    g, columns = room
    (left, top), (w, h) = entity["px"], entity["size"]
    nx, ny = card.get("repeat", [1, 1])
    x0, y0, x1, y1 = card.get("clip_rect") or [0, 0, 1, 1]
    flip = entity["fields"].get("flip_x", False)
    for n in range(Crowns.SAMPLES * nx):
        u = (n + 0.5) / (Crowns.SAMPLES * nx)
        span = spans_of_card[n % Crowns.SAMPLES]
        if span is None or not x0 <= u <= x1:
            continue
        # The card's opaque rows in room y, across its vertical repeats.
        rows = [((r + span[0]) / ny, (r + span[1]) / ny) for r in range(ny)]
        rows = [(max(a, y0), min(b, y1)) for a, b in rows if min(b, y1) > max(a, y0)]
        if not rows:
            continue
        opaque = (top + rows[0][0] * h, top + rows[-1][1] * h)
        x = left + (1 - u if flip else u) * w
        cx = int(x // g)
        if not 0 <= cx < len(columns):
            continue
        if columns[cx] is None:
            continue
        ceiling, floor = columns[cx]
        if opaque[0] < floor - WALK_TOLERANCE and opaque[1] > ceiling + CEILING_TOLERANCE:
            return f"in front of the play plane over the play at x {x:.0f} (art {opaque[0]:.0f}..{opaque[1]:.0f}, play {ceiling:.0f}..{floor:.0f})"
    return None


# A card deeper than this carries its opaque interior (`Cores`); the card
# view draws one only behind its out-of-order bands (`CORE_BEHIND`, -50).
CORE_DEPTH = -60.0

# How far behind the play plane a slope's lift reaches (`fit.follow_floor`).
FOLLOW_DEPTH = 500.0


def main_floor(columns) -> float | None:
    """The room y of the floor most of the room walks on: the commonest
    deepest walkable surface of its columns (a column open to the bottom,
    a pit, does not count)."""
    from collections import Counter

    floors = Counter(span[1] for span in columns if span is not None)
    if not floors:
        return None
    bottom = max(floors)
    usable = [(n, y) for y, n in floors.items() if y != bottom] or [(n, y) for y, n in floors.items()]
    return max(usable)[1]


def ground_tops(level: dict, floor: float) -> list[float]:
    """The top of the solid ground in each column of the room, looking down
    from a walk at `floor`: `floor` itself where solid ground carries it, the
    ground below where only a ledge or a deck does."""
    cell, cw, ch, cells = collision_cells(level)
    out = []
    for x in range(cw):
        y = min(ch - 1, int(floor // cell))
        while y < ch and cells[y * cw + x] != 1:
            y += 1
        while 0 < y < ch and cells[(y - 1) * cw + x] == 1:
            y -= 1
        out.append(float(y * cell))
    return out


def _scout(doc: dict):
    """The composition's reference actor on the play plane: `(x, feet y)`."""
    for card in doc.get("cards", []):
        if (card.get("target") == "player_robot_v3" or card.get("id", "").startswith("scout")) and abs(card["pos"][2]) < 1:
            return float(card["pos"][0]), float(card["pos"][1])
    return None


def fit_row(row: dict, doc: dict, level: dict, room) -> dict:
    """Expand a row's `fit` into its placement.

    `fit` places a generic composition (one not made for the room) by its
    reference actor: the actor's feet (its walk line) stand on the room's
    main floor at the room's centre, or at `fit.x` / `fit.walk` / `fit.floor`
    when given. Mirrored copies cover the room's width; with
    `fit.follow_floor` each card stands on the lowest floor under its own
    width (a slope), so its foot is never above the ground in front of it;
    the slope lifts the near ground, so a card's lift fades to none at
    `follow_depth` behind the play plane and the distance stays put. With
    `fit.floor` too, the floor followed is the surface of the ground at that
    height (`ground_tops`), not a mine or a passage under it.
    The play-plane art recedes behind the play (`recede_play_plane`, 40) and
    no foreground rises above the walk line (`foreground_below`), unless the
    row says otherwise."""
    fit = row.get("fit")
    if not fit:
        return row
    fit = {} if fit is True else dict(fit)
    scout = _scout(doc) or (0.0, 0.0)
    x = float(fit.get("x", scout[0]))
    walk = float(fit.get("walk", scout[1]))
    cell, columns = room
    floor = fit.get("floor")
    floor = float(floor) if isinstance(floor, (int, float)) else main_floor(columns)
    if floor is None:
        floor = float(level["pxHei"])
    w = float(level["pxWid"])
    xs = [float(c["pos"][0]) for c in doc.get("cards", []) if c.get("band") not in STAND_IN_BANDS]
    width = max(1.0, (max(xs) - min(xs)) if xs else w)
    out = dict(row)
    out["origin"] = [round(w / 2 - x), round(floor + walk)]
    copies = [[0, 0]]
    if fit.get("repeat", True):
        reach = w / 2 + COVER_VIEW[0] - width / 2
        n = max(0, math.ceil(reach / width))
        for k in range(1, n + 1):
            for side in (-1, 1):
                copies.append([side * k * width, 0, k % 2])
    if fit.get("follow_floor"):
        # Each card follows the floor under it in `resolve`.
        out["follow_floor_y"] = floor
        if fit.get("floor") is not None:
            out["follow_tops"] = ground_tops(level, floor)
        out.setdefault("follow_depth", FOLLOW_DEPTH)
    out.setdefault("copies", [[round(c[0]), *c[1:]] for c in copies])
    if "drop_play_plane" not in out:
        out.setdefault("recede_play_plane", 40)
    out.setdefault("foreground_below", walk)
    return out


def load_table(path: Path = TABLE) -> list[dict]:
    table = json.loads(path.read_text())
    rows = table["rooms"]
    for row in rows:
        if row.get("world") in table.get("air", {}):
            row.setdefault("air", table["air"][row["world"]])
    seen = set()
    for row in rows:
        if row["room"] in seen:
            raise SystemExit(f"{path}: room {row['room']!r} has two rows")
        seen.add(row["room"])
    return rows


def _magnified(row: dict, doc: dict) -> dict[str, str]:
    """Card id -> reason, for each card whose art play would magnify past
    `MAX_MAGNIFICATION` (or the row's `max_magnification`)."""
    eye = COVER_VIEW[1] / (2 * math.tan(math.radians(LENS_DEGREES / 2)))
    limit = float(row.get("max_magnification", MAX_MAGNIFICATION))
    out = {}
    for card in doc.get("cards", []):
        z = float(card["pos"][2])
        magnified = float(card.get("scale", 1.0)) * eye / max(1.0, eye - z)
        if magnified > limit:
            out[card.get("id", "?")] = f"magnified {magnified:.1f}x past its art in play"
    return out


def _excluded(row: dict, doc: dict, also: dict[str, str] | None = None) -> dict[str, str]:
    """Card id -> reason, for each card the row leaves out (and each of
    `also`), with every card supported (directly or not) by one that is left
    out."""
    bands = (STAND_IN_BANDS | set(row.get("exclude_bands", ()))) - set(row.get("include_bands", ()))
    bands |= set((row.get("air") or {}).get("leave", ())) - set(row.get("include_bands", ()))
    ids = set(row.get("exclude_ids", ()))
    included = set(row.get("include_ids", ()))
    only = set(row["only_bands"]) if row.get("only_bands") else None
    reasons = {}
    for card in doc.get("cards", []):
        cid = card.get("id", "?")
        if cid in included:
            continue
        if cid in ids:
            reasons[cid] = "excluded by id"
        elif card.get("band") in bands:
            reasons[cid] = f"band {card.get('band')!r} stands in for the room"
        elif only is not None and card.get("band") not in only:
            reasons[cid] = f"band {card.get('band')!r} is not one the row takes"
        elif card.get("category", "props") != "props":
            reasons[cid] = f"category {card.get('category')!r}"
        elif also and cid in also:
            reasons[cid] = also[cid]
    children: dict[str, list[str]] = {}
    for link in doc.get("supports", []):
        children.setdefault(link["support"], []).append(link["child"])
    stack = list(reasons)
    while stack:
        parent = stack.pop()
        for child in children.get(parent, ()):
            if child not in reasons:
                reasons[child] = f"its support {parent!r} is left out"
                stack.append(child)
    return reasons


def resolve(row: dict, sizes, scenes: Path = SCENES, *, floors=None, crowns=None, cores=None, covers=None, feet=None, lit=False, room_size=None) -> tuple[list[dict], list[tuple[str, str]]]:
    """`(entities, left_out)` for one transfer row.

    Each entity is `{type, px, size, fields}`, as `entity add` takes it.
    With the room's `floors` (`open_columns`) and `crowns`, a foreground card
    whose art would cover the room's play is left out. In a room that lights
    itself (`lit`: its `darkness`), the composition's `card_ambient`, which
    stands in for that light, is not applied a second time."""
    doc = json.loads((scenes / f"{row['recipe']}.json").read_text())
    if "only_ids" in row:
        selected = set(row["only_ids"])
        doc["cards"] = [card for card in doc.get("cards", []) if card.get("id") in selected]
    for card in doc.get("cards", []):
        card["_size"] = sizes(card["target"]) if card.get("target") else None
    ox, oy = row["origin"]
    ambient = [1.0, 1.0, 1.0] if lit else (doc.get("card_ambient") or [1.0, 1.0, 1.0])
    fog_color = doc.get("fog_color")
    fog_distance = float(doc.get("fog_distance") or 0)
    fog_max = float(doc.get("fog_max") or 0)
    haze_scale = float(row.get("haze_scale", 1.0))
    air = row.get("air")
    if air:
        fog_color = air["color"]
    excluded = _excluded(row, doc, _magnified(row, doc))
    prefix = row.get("id_prefix", "")
    entities, left_out = [], []
    # `fit.follow_floor`: each placed card's lift, and its entity by (id, copy).
    shifts: dict[tuple[str, int], float] = {}
    by_copy: dict[tuple[str, int], dict] = {}
    copies = row.get("copies") or [[0, 0]]
    for card in doc.get("cards", []):
        cid = card.get("id", "?")
        if cid in excluded:
            left_out.append((cid, excluded[cid]))
            continue
        logical = sizes(card["target"])
        if not logical:
            left_out.append((cid, f"{card['target']}: no logical size in the composer registry"))
            continue
        scale = float(card.get("scale", 1.0))
        nx, ny = card.get("repeat", [1, 1])
        w, h = logical[0] * scale * nx, logical[1] * scale * ny
        ax, ay = card.get("anchor", [0.5, 1.0])
        if card.get("flip"):
            ax = 1 - ax
        x, y, z = (float(v) for v in card["pos"])
        # A composition larger than the room (a city) is placed relative to
        # the room's own play plane.
        z -= float(row.get("plane_z", 0.0))
        if abs(z) < 1 and card.get("band") in set(row.get("play_plane_exclude_bands", ())):
            left_out.append((cid, f"band {card.get('band')!r} on the play plane is the room's own (it draws it)"))
            continue
        recede, near_haze = row.get("recede_play_plane"), 0.0
        if recede and abs(z) < PLAY_PLANE_BAND and cid not in set(row.get("include_ids", ())):
            role = sizes.role(card["target"]) if air else None
            if role == "middle":
                # A cabin, a ladder, a hanging walk or a rail span of a study
                # is a route there. Here it goes nowhere, and a player tries it.
                left_out.append((cid, "a route or a building of the study's play layer, and nothing here"))
                continue
            if role == "terrain":
                # Its land stands well behind the play, pale with air.
                recede, near_haze = float(air["depth"]), float(air["haze"])
            elif air and y > float(row.get("foreground_below", 0)) + 60:
                left_out.append((cid, "it grows on a ledge of the study's play layer, which is not near here"))
                continue
            # A generic composition's play-plane art stands for terrain and
            # dressing of a room it was not made for: it keeps its place in
            # the picture just behind the room's play, off the interaction plane.
            z -= float(recede)
            # Set back, its foot would rise above the room's ground line seen
            # from a camera above it: sunk by that rise, the turf hides it.
            y -= float(recede) * (COVER_VIEW[1] / 2) / (LENS_EYE + float(recede))
        elif row.get("drop_play_plane") and abs(z) < 1 and cid not in set(row.get("include_ids", ())):
            # A generic composition's play-plane cards stand for a room it
            # was not made for: object-like art stays off the interaction plane.
            left_out.append((cid, "on the play plane of a generic composition"))
            continue
        plane = card.get("plane", "xy")
        walk = row.get("foreground_below")
        if walk is not None and z > 1 and cid not in set(row.get("include_ids", ())):
            # A card in front of the play plane must not hide the room's play:
            # in a room the composition was not made for, it stays below the
            # walk line.
            top = y + (ay if plane == "xy" else 0) * h
            if plane != "xy" or top > walk + WALK_TOLERANCE:
                left_out.append((cid, f"in front of the play plane and above the walk line ({top:.0f} > {walk})"))
                continue
        # The card's box: see `SceneryCardSpec` (min/size, y down).
        if plane == "xy":
            left, top, depth = x - ax * w, y + ay * h, z
            box = (left, oy - top, w, h)
        elif plane == "xz":
            # Texture up is -Z: the texture bottom is the near edge.
            left, depth = x - ax * w, z - (ay - 1) * h
            box = (left, oy - y, w, h)
        else:  # zy: texture right is +Z
            top, depth = y + ay * h, z - ax * w
            box = (x, oy - top, w, h)
        tint = tuple(a * b for a, b in zip(_rgb(card.get("tint")), ambient))
        if air:
            # The air makes it pale. A grey tint makes it dull.
            tint = tuple(1 - (1 - v) * AIR_TINT for v in tint)
        fields = {
            "id": f"{prefix}{cid}",
            "kind": card["target"],
            "plane": plane,
            "depth": round(depth, 3),
            "paint": int(card.get("paint", 0)),
        }
        if card.get("flip"):
            fields["flip_x"] = True
        if any(abs(c - 1) > 1e-3 for c in tint):
            fields["tint"] = _hex(tint)
        if float(card.get("opacity", 1)) < 1:
            fields["opacity"] = round(float(card["opacity"]), 4)
        if near_haze:
            fields["haze_color"] = fog_color
            fields["haze"] = near_haze
        elif fog_color and (air or fog_distance > 0):
            # The composer's fog at a plane: a card's mean depth.
            mean = z if plane == "xy" else depth + (-h / 2 if plane == "xz" else w / 2)
            haze = min(fog_max, max(0.0, -mean / fog_distance)) * haze_scale if fog_distance > 0 else 0.0
            if air and mean < -AIR_NEAR and sizes.role(card["target"]) != "foreground":
                haze = max(haze, float(air["least"]))
            if haze > 1e-3:
                fields["haze_color"] = fog_color
                fields["haze"] = round(haze, 4)
        if [nx, ny] != [1, 1]:
            fields["repeat_x"], fields["repeat_y"] = int(nx), int(ny)
        if card.get("clip_rect"):
            fields["clip"] = ",".join(f"{v:.6g}" for v in card["clip_rect"])
        if cores is not None and depth < CORE_DEPTH and "opacity" not in fields and plane == "xy":
            core = cores(card)
            if core:
                fields["core"] = ";".join(",".join(f"{v:.4g}" for v in rect) for rect in core)
        foot = feet(card) if feet is not None and plane == "xy" and z < 0 and not card.get("loop_frames") else None
        if foot is not None:
            # Down past the room's foot from any view of it: a deeper card
            # is seen over more of the room.
            grow = (LENS_EYE - z) / LENS_EYE
            fields["skirt"] = round((room_size[1] if room_size else 2000.0) * grow + COVER_VIEW[1] * grow)
            fields["foot"] = round(foot, 5)
        if covers is not None and not card.get("loop_frames"):
            cover = covers(card)
            if cover:
                fields["cover"] = ";".join(",".join(f"{v:.4g}" for v in rect) for rect in cover)
        if card.get("frame"):
            fields["frame"] = int(card["frame"])
        if card.get("loop_frames"):
            fields["animated"] = True
        placed = []
        follow = row.get("follow_depth")
        singletons = set(row.get("singleton_bands", SINGLETON_BANDS))
        for n, copy in enumerate(copies[:1] if card.get("band") in singletons else copies):
            dx, dy = copy[0], copy[1]
            mirrored = len(copy) > 2 and bool(copy[2])
            copy_fields = dict(fields)
            if n:
                copy_fields["id"] = f"{fields['id']}@{n}"
            # `exclude_ids` names a card, or one copy of it (`id@0` the first).
            if f"{fields['id']}@{n}" in row.get("exclude_ids", ()):
                left_out.append((f"{fields['id']}@{n}", "excluded by id"))
                continue
            left = box[0]
            if mirrored:
                # The copy mirrored about the composition's origin: x -> -x,
                # and each card drawn the other way round.
                left = -(box[0] + box[2]) if plane != "zy" else -box[0]
                copy_fields["flip_x"] = not copy_fields.get("flip_x", False)
                if copy_fields.get("clip"):
                    x0, y0, x1, y1 = (float(v) for v in copy_fields["clip"].split(","))
                    copy_fields["clip"] = ",".join(f"{v:.6g}" for v in (1 - x1, y0, 1 - x0, y1))
            if not copy_fields.get("flip_x"):
                copy_fields.pop("flip_x", None)
            px = [left + ox + dx, box[1] - dy]
            if follow and floors is not None and row.get("follow_floor_y") is not None and z < 0:
                # On a slope: the lowest floor under the card's width, so no
                # part of its foot floats above the ground in front of it.
                cell, columns = floors
                first = max(0, int(px[0] // cell))
                last = min(len(columns), int((px[0] + box[2]) // cell) + 1)
                tops = row.get("follow_tops")
                under = (tops[first:last] if tops else
                         [span[1] for span in columns[first:last] if span is not None])
                if under:
                    lift = float(row["follow_floor_y"]) - max(under)
                    shift = lift * max(0.0, 1.0 + z / float(follow))
                    px[1] -= shift
                    shifts[(cid, n)] = shift
            entity = {
                "type": "SceneryCard",
                "px": [round(px[0], 2), round(px[1], 2)],
                "size": [round(box[2], 2), round(box[3], 2)],
                "fields": copy_fields,
                # Not written: what the transfer's own checks read.
                "_band": card.get("band"),
                # Anchored at its top: the composer hung it (a crown, roots).
                "_hung": float(card.get("anchor", [0.5, 1.0])[1]) <= 0.02,
            }
            by_copy[(cid, n)] = entity
            placed.append(entity)
        if room_size is not None:
            # A card no view from inside the room can see is not carried: a
            # view sees `COVER_VIEW` at the play plane, and more of a plane
            # the deeper it stands.
            eye = COVER_VIEW[1] / (2 * math.tan(math.radians(LENS_DEGREES / 2)))
            grow = max(1.0, (eye - z) / eye)
            mx, my = COVER_VIEW[0] / 2 * grow, COVER_VIEW[1] / 2 * grow
            seen = [e for e in placed if e["px"][0] < room_size[0] + mx and e["px"][0] + e["size"][0] > -mx
                    and e["px"][1] < room_size[1] + my and e["px"][1] + e["size"][1] > -my]
            if not seen:
                left_out.append((cid, "out of sight of every view of the room"))
                continue
            placed = seen
        if floors is not None and crowns is not None and z > 1 and cid not in set(row.get("include_ids", ())):
            hidden = next((why for e in placed if (why := foreground_hides_play(e, card, crowns(card), floors))), None)
            if hidden:
                left_out.append((cid, hidden))
                continue
        entities.extend(placed)
    if shifts:
        # A card the composition stands on another moves with it: lifted by
        # the floor under its own width, a tree would leave the hill it
        # stands on.
        support_of = {link["child"]: link["support"] for link in doc.get("supports", [])}
        if crowns is not None and feet is not None:
            for child, ground in inferred_supports(doc, crowns, feet).items():
                support_of.setdefault(child, ground)

        def shift_of(cid: str, n: int, seen=()) -> float:
            parent = support_of.get(cid)
            if parent is not None and parent not in seen and (parent, n) in by_copy:
                return shift_of(parent, n, seen + (cid,))
            return shifts.get((cid, n), 0.0)

        for (cid, n), entity in by_copy.items():
            delta = shifts.get((cid, n), 0.0) - shift_of(cid, n)
            if delta:
                entity["px"][1] = round(entity["px"][1] + delta, 2)
    for source in row.get("extra_recipes", ()):
        extra, dropped = resolve({"air": air, **source}, sizes, scenes, floors=floors, crowns=crowns, cores=cores,
                                 covers=covers, feet=feet, lit=lit, room_size=room_size)
        entities.extend(extra)
        left_out.extend(dropped)
    return entities, left_out


def room_cost(entities: list[dict], room_size: tuple[float, float]) -> dict:
    """What the card view pays for a room's cards: `cards`, `draws` (as the
    card view batches them: still, coplanar cards adjacent in paint order
    that differ only in place), `cores` and `overdraw` (the boxes' cover of a
    `COVER_VIEW` view at the room's centre, from the play plane's eye)."""
    def look(fields):
        plane = fields.get("plane", "xy")
        return (fields["kind"], fields.get("frame", 0), plane, fields["depth"], fields.get("paint", 0),
                fields.get("tint"), fields.get("opacity"), fields.get("haze"), fields.get("haze_color"))

    ranked = sorted(range(len(entities)), key=lambda i: (entities[i]["fields"].get("paint", 0), i))
    draws, previous = 0, None
    for i in ranked:
        fields = entities[i]["fields"]
        key = None if fields.get("animated") else look(fields)
        plane = fields.get("plane", "xy")
        # A floor or a wall is one plane only at one height or one x.
        if key is not None and plane != "xy":
            key = key + (entities[i]["px"][1] if plane == "xz" else entities[i]["px"][0],)
        if key is None or key != previous:
            draws += 1
        previous = key
    eye = COVER_VIEW[1] / (2 * math.tan(math.radians(LENS_DEGREES / 2)))
    cx, cy = room_size[0] / 2, room_size[1] / 2
    cover = 0.0
    for entity in entities:
        fields = entity["fields"]
        if fields.get("plane", "xy") != "xy" or fields["depth"] >= eye:
            continue
        scale = eye / (eye - fields["depth"])
        (x, y), (w, h) = entity["px"], entity["size"]
        x0, x1 = cx + (x - cx) * scale, cx + (x + w - cx) * scale
        y0, y1 = cy + (y - cy) * scale, cy + (y + h - cy) * scale
        ix = max(0.0, min(x1, cx + COVER_VIEW[0] / 2) - max(x0, cx - COVER_VIEW[0] / 2))
        iy = max(0.0, min(y1, cy + COVER_VIEW[1] / 2) - max(y0, cy - COVER_VIEW[1] / 2))
        # A card draws only its `cover` of its frame (repeats share it).
        drawn = sum((r[2] - r[0]) * (r[3] - r[1]) for r in _rects(fields.get("cover"))) or 1.0
        cover += ix * iy / (COVER_VIEW[0] * COVER_VIEW[1]) * drawn
    return {"cards": len(entities), "draws": draws,
            "cores": sum(1 for e in entities if e["fields"].get("core")), "overdraw": round(cover, 1)}


def _rects(text: str | None) -> list[tuple[float, ...]]:
    return [tuple(float(v) for v in rect.split(",")) for rect in (text or "").split(";") if rect.strip()]


def _scenery_cards(level: dict) -> str:
    from ambition_ldtk_tools.edit.entity_edit import entity_layers

    from ambition_ldtk_tools.ldtk.scenery_file import compact

    # What a card is, as the world's card file holds it: not how an entity
    # spells it (`realEditorValues`, unset fields).
    cards = [compact(e) for layer in entity_layers(level) for e in layer.get("entityInstances") or []
             if e.get("__identifier") == "SceneryCard"]
    return json.dumps(sorted(cards, key=lambda e: e["iid"] or ""), sort_keys=True)


def card_changes(before: str, after: str) -> list[str]:
    """What an apply would do to a room's cards (two `_scenery_cards`), one
    line per kind of change, naming the cards."""
    old, new = ({c["fields"]["id"]: c for c in json.loads(cards)} for cards in (before, after))
    moved: dict[str, list[str]] = {}
    for cid in sorted(old.keys() & new.keys()):
        if old[cid] == new[cid]:
            continue
        a, b = old[cid]["fields"], new[cid]["fields"]
        parts = [k for k in ("px", "size") if old[cid][k] != new[cid][k]]
        parts += sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k))
        moved.setdefault(", ".join(parts) or "iid", []).append(cid)
    lines = [f"{word}: {', '.join(sorted(ids))}" for word, ids in
             (("adds", new.keys() - old.keys()), ("drops", old.keys() - new.keys())) if ids]
    return lines + [f"changes {parts}: {', '.join(ids)}" for parts, ids in moved.items()]


def inferred_supports(doc: dict, crowns, feet) -> dict[str, str]:
    """Card id -> the landform it stands on, for each card the composition
    gives no support: the landform (a card with a cut foot, `Feet`) nearest
    in depth, not in front of the card, whose opaque ground (`Crowns`) holds
    the card's foot. A slope moves a card with its ground (`fit.follow_floor`)."""
    def box(card):
        scale = float(card.get("scale", 1.0))
        nx, ny = card.get("repeat", [1, 1])
        size = card.get("_size")
        w, h = size[0] * scale * nx, size[1] * scale * ny
        ax, ay = card.get("anchor", [0.5, 1.0])
        if card.get("flip"):
            ax = 1 - ax
        x, y, _ = (float(v) for v in card["pos"])
        left, top = x - ax * w, y + ay * h  # scene y is up
        return left, top, w, h

    linked = {link["child"] for link in doc.get("supports", [])}
    cards = [c for c in doc.get("cards", []) if c.get("_size") and c.get("plane", "xy") == "xy"]
    grounds = [c for c in cards if feet(c) is not None]
    out = {}
    for card in cards:
        cid = card.get("id", "?")
        if cid in linked or card in grounds:
            continue
        left, top, w, h = box(card)
        fx, fy, z = left + w / 2, top - h, float(card["pos"][2])
        best = None
        for ground in grounds:
            gz = float(ground["pos"][2])
            if gz > z + 1 or ground is card:
                continue
            gl, gt, gw, gh = box(ground)
            u = (fx - gl) / gw if gw else -1
            if not 0 <= u < 1:
                continue
            spans = crowns(ground)
            if not spans:
                continue
            column = int((1 - u if ground.get("flip") else u) * len(spans))
            span = spans[min(len(spans) - 1, column)]
            # The foot within the ground's opaque span, a little slack above.
            if span and gt - span[1] * gh <= fy <= gt - span[0] * gh + 0.02 * gh:
                if best is None or z - gz < best[0]:
                    best = (z - gz, ground.get("id", "?"))
        if best:
            out[cid] = best[1]
    return out


def floating_feet(entities: list[dict], room, room_size, crowns, feet, step=(400.0, 300.0)) -> list[tuple[str, float]]:
    """`(card id, share of views)` for each card whose foot shows in the air:
    from some camera in the room, a point of its foot is neither on ground of
    its own depth nor hidden by the room's terrain or a nearer card.

    A card's foot is the lowest opaque point of its art (`Crowns`) in the
    columns it stands on. A landform (`Feet`) is ground and is not tested;
    its skirt counts as ground under it. Camera centres sample the room every
    `step` units; each sees the scene in perspective from the play plane's
    eye (`LENS_EYE`)."""
    cell, columns = room
    width, height = room_size

    def art(e):
        f = e["fields"]
        return {"target": f["kind"], "frame": f.get("frame", 0)}

    def spans_of(e):
        return crowns(art(e)) or []

    def span_at(e, x, scale, cx, cy):
        """The opaque span (room y, top and bottom) of `e` seen at play-plane
        x from a camera at (cx, cy), or None."""
        (px, py), (w, h) = e["px"], e["size"]
        left, top = cx + (px - cx) * scale, cy + (py - cy) * scale
        sw, sh = w * scale, h * scale
        if sw <= 0 or not left <= x < left + sw:
            return None
        u = (x - left) / sw
        nx, ny = e["fields"].get("repeat_x", 1), e["fields"].get("repeat_y", 1)
        u = (u * nx) % 1.0
        if e["fields"].get("flip_x"):
            u = 1 - u
        spans = spans_of(e)
        if not spans:
            return None
        span = spans[min(len(spans) - 1, int(u * len(spans)))]
        if span is None:
            return None
        tile = sh / max(1, ny)
        bottom = top + (ny - 1) * tile + span[1] * tile
        if e["fields"].get("skirt"):
            bottom += float(e["fields"]["skirt"]) * scale
        return top + span[0] * tile, bottom

    xs = [min(max(width / 2, COVER_VIEW[0] / 2), width / 2)] if width <= COVER_VIEW[0] else \
        [COVER_VIEW[0] / 2 + k * step[0] for k in range(int((width - COVER_VIEW[0]) // step[0]) + 1)] + [width - COVER_VIEW[0] / 2]
    ys = [height / 2] if height <= COVER_VIEW[1] else \
        [COVER_VIEW[1] / 2 + k * step[1] for k in range(int((height - COVER_VIEW[1]) // step[1]) + 1)] + [height - COVER_VIEW[1] / 2]
    cameras = [(x, y) for x in xs for y in ys]
    flat = [e for e in entities if e["fields"].get("plane", "xy") == "xy"]
    out = []
    for e in flat:
        f = e["fields"]
        z = float(f["depth"])
        # The sky's cards (a planet, the clouds) hang in the air by design.
        if z >= 0 or in_the_sky(e.get("_band")) or e.get("_hung") or feet(art(e)) is not None:
            continue
        spans = spans_of(e)
        if not spans or not any(spans):
            continue
        lowest = max(sp[1] for sp in spans if sp)
        # Art that hangs (a web, a stalactite, a wire): it reaches the top of
        # its frame and does not stand on the foot of it.
        if min(sp[0] for sp in spans if sp) <= 0.02 and lowest < 0.9:
            continue
        # The foot: columns whose art reaches within 3% of the art's lowest.
        (px, py), (w, h) = e["px"], e["size"]
        ny = f.get("repeat_y", 1)
        points = []
        for n, sp in enumerate(spans):
            if sp and sp[1] >= lowest - 0.03:
                u = (n + 0.5) / len(spans)
                if f.get("flip_x"):
                    u = 1 - u
                points.append((px + u * w, py + (ny - 1) * h / ny + sp[1] * h / ny))
        points = points[:: max(1, len(points) // 4)]
        fronts = [q for q in flat if q is not e and float(q["fields"]["depth"]) >= z - 30]
        bad = 0
        for cx, cy in cameras:
            scale = LENS_EYE / (LENS_EYE - z)
            for fx, fy in points:
                x, y = cx + (fx - cx) * scale, cy + (fy - cy) * scale
                # Off the view: nobody sees it.
                if abs(x - cx) > COVER_VIEW[0] / 2 or abs(y - cy) > COVER_VIEW[1] / 2:
                    continue
                column = int(x // cell) if 0 <= x < width else None
                span = columns[column] if column is not None and column < len(columns) else None
                if column is not None and (span is None or y >= span[1] - 2):
                    continue  # the room's ground hides it
                covered = False
                for q in fronts:
                    qz = float(q["fields"]["depth"])
                    qs = LENS_EYE / (LENS_EYE - qz)
                    hit = span_at(q, x, qs, cx, cy)
                    if hit and hit[0] - 2 <= y <= hit[1] + 2:
                        covered = True
                        break
                if not covered:
                    bad += 1
                    break
        if bad:
            out.append((f["id"], bad / len(cameras)))
    return out


#: How far behind the play plane ground art still reads as the play's own
#: ground: a ledge drawn there looks like one the player can stand on.
NEAR_GROUND_DEPTH = 100.0
#: The least width (room units) of a false ledge: about two bodies.
FALSE_GROUND_WIDTH = 64.0
#: The least room between a ledge's crest and the ceiling for a body to
#: stand on it: a crest nearer the ceiling is a back wall's top.
LEDGE_HEADROOM = 64.0


def false_ground(entities: list[dict], room, walks, crowns) -> list[tuple[str, str]]:
    """`(card id, why)` for each ground card (a landform: it carries a
    `skirt`) within `NEAR_GROUND_DEPTH` behind the play plane that draws a
    LEDGE in the play where the room's collision has no walk: over a run of
    columns at least `FALSE_GROUND_WIDTH` wide its crest stands more than
    `WALK_TOLERANCE` over the column's deepest walk, at least
    `LEDGE_HEADROOM` under its ceiling, with no walk of the room within
    `WALK_TOLERANCE` of it, and the run is wider than it rises (a pillar or
    a back wall reads as background, a mound as ground). The player reads
    it as ground to stand on or a step that stops them, and it is neither.
    `room` is `open_columns`, `walks` is `walk_tops`, both of the room."""
    cell, columns = room
    _, tops = walks
    out = []
    for e in entities:
        f = e["fields"]
        z = float(f["depth"])
        if not f.get("skirt") or f.get("plane", "xy") != "xy" or not -NEAR_GROUND_DEPTH < z < 0:
            continue
        spans = crowns({"target": f["kind"], "frame": f.get("frame", 0)}) or []
        if not spans:
            continue
        (px, py), (w, h) = e["px"], e["size"]
        nx, ny = f.get("repeat_x", 1), f.get("repeat_y", 1)
        step = w / (len(spans) * nx)
        samples = []
        for n in range(len(spans) * nx):
            span = spans[n % len(spans)]
            u = (n + 0.5) / (len(spans) * nx)
            x = px + (1 - u if f.get("flip_x") else u) * w
            cx = int(x // cell)
            hit = None
            if span is not None and 0 <= cx < len(columns) and columns[cx] is not None:
                crest = py + span[0] * h / ny
                ceiling, floor = columns[cx]
                if (ceiling + LEDGE_HEADROOM <= crest < floor - WALK_TOLERANCE
                        and not any(abs(crest - top) <= WALK_TOLERANCE for top in tops[cx])):
                    hit = (x, crest, floor)
            samples.append(hit)
        if f.get("flip_x"):
            samples.reverse()
        # Runs of adjacent false columns.
        run: list = []
        for hit in samples + [None]:
            if hit is not None:
                run.append(hit)
                continue
            if run:
                width = len(run) * step
                rise = max(floor - crest for _, crest, floor in run)
                if width >= FALSE_GROUND_WIDTH and rise <= width:
                    x0, x1 = run[0][0], run[-1][0]
                    _, crest, floor = min(run, key=lambda r: r[1])
                    out.append((f["id"], f"a ledge {-z:.0f} behind the play plane at x {x0:.0f}..{x1:.0f}"
                                         f" (crest {crest:.0f}, the walk under it {floor:.0f}) where the room has no walk"))
                    break
                run = []
    return out


#: The least share of a feature's box a foreground card may cover before it
#: hides the feature (`front_over_play`).
FEATURE_COVER = 0.5


def front_over_play(entities: list[dict], level: dict, crowns, share: float = FEATURE_COVER) -> list[tuple[str, str]]:
    """`(card id, why)` for each card in front of the play plane whose
    opaque art covers at least `share` of a feature's box (`play_cover.
    is_feature`, hazard cells): a bank's grass over a floor hazard or a pickup.
    The renderer draws every feature over the scenery behind the play plane;
    a card in front draws over them all. Room space is the head-on view; a
    perspective camera only pushes a front card away from the centre."""
    from .play_cover import hazard_runs, is_feature

    boxes = []
    for li in level.get("layerInstances") or []:
        for e in li.get("entityInstances") or []:
            if is_feature(e):
                name = next((fi.get("__value") for fi in e.get("fieldInstances") or [] if fi["__identifier"] == "name"), None)
                boxes.append((*e["px"], e["width"], e["height"], f"{e['__identifier']} {name or e['iid']!r}"))
    boxes += [(*box, "hazard cells") for box in hazard_runs(level)]
    out = []
    for e in entities:
        f = e["fields"]
        if float(f["depth"]) <= 0 or f.get("plane", "xy") != "xy":
            continue
        spans = crowns({"target": f["kind"], "frame": f.get("frame", 0)}) or []
        if not spans:
            continue
        (px, py), (w, h) = e["px"], e["size"]
        nx, ny = f.get("repeat_x", 1), f.get("repeat_y", 1)

        def opaque_at(x):
            if not px <= x < px + w:
                return None
            u = ((x - px) / w * nx) % 1.0
            if f.get("flip_x"):
                u = 1 - u
            span = spans[min(len(spans) - 1, int(u * len(spans)))]
            if span is None:
                return None
            tile = h / ny
            return py + span[0] * tile, py + (ny - 1) * tile + span[1] * tile

        for bx, by, bw, bh, what in boxes:
            covered = 0.0
            samples = 8
            for k in range(samples):
                o = opaque_at(bx + (k + 0.5) * bw / samples)
                if o:
                    covered += max(0.0, min(by + bh, o[1]) - max(by, o[0])) / bh / samples
            if covered >= share:
                out.append((f["id"], f"in front of the play plane over {what} at {bx:.0f},{by:.0f} ({covered:.0%} of it)"))
    return out


#: The least width of a crowned card, as a share of its room's: a ceiling's
#: mass. Narrower art cut flat at its top (noodles that fall, a
#: stalactite) hangs from that mass, and a crown of it is a wall of streaks.
CROWN_MIN_SHARE = 0.5


def crown_the_cut(entities: list[dict], room_size, heads, feet) -> list[str]:
    """Hide each straight cut at the top of a card behind the play plane: a
    `~crown` copy of the card that shows only its first solid band
    (`Heads`), stretched up past the top of every view of the room, as a
    skirt continues a landform's foot down. The copy is the card's art at
    the card's depth (a hair behind), clipped to the band (`clip`, `cover`),
    so the mass reads as going on up, never as an edge in the air. A crown
    covers the room's width from every camera (a narrower card's crown
    repeats its band to each side). Only a mass is crowned, at least
    `CROWN_MIN_SHARE` of the room wide, and only art that hangs: a card cut at its foot too (`Feet`: a mesa's
    flat top, a body of water under its cap) ends where it is drawn. Adds
    the copies to `entities`; returns their ids."""
    added = []
    for e in list(entities):
        f = e["fields"]
        z = float(f["depth"])
        if (f.get("plane", "xy") != "xy" or z >= 0 or f.get("animated") or f.get("clip")
                or f.get("repeat_y", 1) != 1 or in_the_sky(e.get("_band")) or "~" in f["id"]):
            continue
        if e["size"][0] < CROWN_MIN_SHARE * room_size[0]:
            continue
        art = {"target": f["kind"], "frame": f.get("frame", 0)}
        band = heads(art)
        if band is None or feet(art) is not None:
            continue
        a, b = band
        (px, py), (w, h) = e["px"], e["size"]
        top = py + a * h
        grow = (LENS_EYE - z) / LENS_EYE
        reach = COVER_VIEW[1] * grow
        # A cut no view of the room sees: above the room by more than a view.
        if top <= -reach:
            continue
        # The crown must cover the room's width from every camera across it,
        # or it trades a cut top for two cut sides: a narrower card's crown
        # repeats its band to each side, as many times on the left as on the
        # right, so a mirrored card's own repeat stays under it.
        scale = LENS_EYE / (LENS_EYE - z)
        width = room_size[0]
        cameras = (min(width, COVER_VIEW[0] / 2), width / 2, max(0.0, width - COVER_VIEW[0] / 2))
        need_left = min(cx * (1 - 1 / scale) for cx in cameras)
        need_right = max(cx + (width - cx) / scale for cx in cameras)
        more = max(0, math.ceil((px - need_left) / w), math.ceil((need_right - (px + w)) / w))
        crown = top + reach
        tall = crown / (b - a)
        fields = {k: v for k, v in f.items() if k not in ("core", "cover", "skirt", "foot")}
        fields.update(id=f"{f['id']}~crown", depth=round(z - 0.01, 3),
                      clip=f"0,{a:.6g},1,{b:.6g}", cover=f"0,{a:.4g},1,{b:.4g}")
        # The band's foot overlaps the card's own band, so no seam shows.
        if more:
            fields["repeat_x"] = int(f.get("repeat_x", 1)) * (2 * more + 1)
        copy = {"type": "SceneryCard", "px": [px - more * w, round(top + (b - a) * h - b * tall, 2)],
                "size": [w * (2 * more + 1), round(tall, 2)], "fields": fields, "_hung": True}
        entities.append(copy)
        added.append(fields["id"])
    return added


def ground_the_floating(entities: list[dict], room, room_size, crowns, feet, walks=None) -> list[tuple[str, str]]:
    """Give each card whose foot shows in the air (`floating_feet`) ground
    to stand on: a copy of the composition's nearest landform behind it (a
    card with a cut foot and a skirt), set just behind the card with the
    landform's crest at the card's foot. Adds the copies to `entities`;
    returns `(card id, why)` for each card left floating, which it removes.
    With `walks` (`walk_tops`), a copy that would be `false_ground` is not
    made, and its card is left out: a lantern is not worth a fake ledge."""
    def art(e):
        return {"target": e["fields"]["kind"], "frame": e["fields"].get("frame", 0)}

    floating = dict(floating_feet(entities, room, room_size, crowns, feet))
    if not floating:
        return []
    grounds = [e for e in entities if e["fields"].get("plane", "xy") == "xy" and e["fields"].get("skirt")]
    added, unplaced, false = [], [], []
    for e in [e for e in entities if e["fields"]["id"] in floating]:
        z = float(e["fields"]["depth"])
        behind = [g for g in grounds if float(g["fields"]["depth"]) <= z]
        ground = max(behind, key=lambda g: float(g["fields"]["depth"]), default=None)
        spans = crowns(art(e)) or []
        lowest = max((sp[1] for sp in spans if sp), default=None)
        crest = (crowns(art(ground)) or [None])[len(crowns(art(ground)) or [0]) // 2] if ground else None
        if ground is None or lowest is None or crest is None:
            unplaced.append(e)
            continue
        (px, py), (w, h) = e["px"], e["size"]
        foot_x, foot_y = px + w / 2, py + h * lowest
        (gw, gh) = ground["size"]
        fields = dict(ground["fields"], id=f"{e['fields']['id']}~ground", depth=round(z - 1.0, 3))
        copy = {
            "type": "SceneryCard",
            # The crest a little above the foot: the foot stands in the turf.
            "px": [round(foot_x - gw / 2, 2), round(foot_y - crest[0] * gh - 0.04 * gh, 2)],
            "size": [gw, gh],
            "fields": fields,
        }
        if walks is not None and false_ground([copy], room, walks, crowns):
            false.append(e)
            continue
        added.append(copy)
    entities.extend(added)
    left = []
    for e in unplaced:
        entities.remove(e)
        left.append((e["fields"]["id"], "its foot shows in the air and no landform stands behind it"))
    for e in false:
        entities.remove(e)
        left.append((e["fields"]["id"], "its foot shows in the air and the ground it needs would stand in the play"))
    # Ground does not reach every foot (dressing over a pit, a post past
    # the ground's crest): what still floats is left out, and then what
    # floats for want of it, until nothing does.
    while True:
        still = dict(floating_feet(entities, room, room_size, crowns, feet))
        if not still:
            break
        for e in [e for e in entities if e["fields"]["id"] in still]:
            entities.remove(e)
            ground = next((g for g in entities if g["fields"]["id"] == f"{e['fields']['id']}~ground"), None)
            if ground is not None:
                entities.remove(ground)
            left.append((e["fields"]["id"], f"its foot shows in the air from {still[e['fields']['id']]:.0%} of views"))
    return left


def _side_offset(level: dict, other: dict) -> tuple[float, float, int] | None:
    """Where room `other`'s origin is in `level`'s units, and the side (-1
    left, 1 right) on which the two rooms' edges meet in the world; None
    when they share no edge. For a room right over or under, the side is the
    one its middle is on."""
    dx, dy = other["worldX"] - level["worldX"], other["worldY"] - level["worldY"]
    if dy in (level["pxHei"], -other["pxHei"]) and -other["pxWid"] < dx < level["pxWid"]:
        return dx, dy, 1 if dx + other["pxWid"] / 2 > level["pxWid"] / 2 else -1
    if dy >= level["pxHei"] or dy + other["pxHei"] <= 0:
        return None
    if dx + other["pxWid"] == 0:
        return dx, dy, -1
    if dx == level["pxWid"]:
        return dx, dy, 1
    return None


def join_neighbour(entities: list[dict], carried: list[dict], offset, until: float, room: str, room_size,
                   keep_behind: float | None = None, above: float | None = None,
                   below: float | None = None, keep_ids=(), backdrop_only: bool = False,
                   only_behind: float | None = None) -> list[tuple[str, str]]:
    """Carry a neighbour's cards into the room, each at its place in the
    world, up to the room's x `until`; the room's own cards whose middle is
    on the neighbour's side of `until` are left out. `offset` is
    `_side_offset`. The two rooms then draw one landscape at their shared
    edge (`seams` measures it). `keep_behind` keeps the room's own cards
    deeper than it, and the neighbour's deeper ones out: at an edge that
    only one road of a two-level room crosses, the other road keeps its
    view over the neighbour. `only_behind` is the other half, a join of only
    the cards deeper than it: with a second join of the same neighbour and
    `keep_behind`, the far hills go on past where the near ground changes.
    `above` / `below` (a room y) join only the
    cards whose middle is over / under it: a two-level room has a neighbour
    for each road. `keep_ids` are the room's own cards that stay wherever
    they stand. `backdrop_only` carries no card in front of the play and no
    skirt: for a neighbour's landscape behind one floor of a tall room, whose
    foot is that floor and not the room's."""
    dx, dy, side = offset
    def near(e, ox=0.0, oy=0.0):
        middle = e["px"][1] + oy + e["size"][1] / 2
        if above is not None and middle > above or below is not None and middle < below:
            return False
        depth = float(e["fields"]["depth"])
        behind = keep_behind is not None and depth < keep_behind or only_behind is not None and depth >= only_behind
        return not behind and (e["px"][0] + ox + e["size"][0] / 2 - until) * side > 0
    left_out = [(e["fields"]["id"], f"the scenery of {room} continues here") for e in entities
                if near(e) and e["fields"]["id"] not in keep_ids]
    entities[:] = [e for e in entities if not near(e) or e["fields"]["id"] in keep_ids]
    for e in carried:
        if not near(e, dx, dy):
            continue
        z = float(e["fields"]["depth"])
        if backdrop_only and z > 0:
            continue
        grow = max(1.0, (LENS_EYE - z) / LENS_EYE)
        mx, my = COVER_VIEW[0] / 2 * grow, COVER_VIEW[1] / 2 * grow
        (x, y), (w, h) = (e["px"][0] + dx, e["px"][1] + dy), e["size"]
        if not (x < room_size[0] + mx and x + w > -mx and y < room_size[1] + my and y + h > -my):
            continue
        fields = dict(e["fields"], id=f"{room}/{e['fields']['id']}")
        if backdrop_only:
            fields["skirt"] = 0.0
        elif fields.get("skirt"):
            # Down past this room's foot too.
            fields["skirt"] = round(fields["skirt"] + room_size[1] * grow)
        entities.append(dict(e, px=[round(x, 2), round(y, 2)], fields=fields))
    return left_out


#: Two rooms' pictures from one camera on their shared edge differ by more
#: than this share when the landscape does not go on across the edge.
SEAM_SHARE = 0.25


def shared_edges(project: dict) -> list[dict]:
    """Each side edge two rooms of a world share by a pair of `EdgeExit`s:
    `{left, right, x, floor}`, with the edge and the path's floor in world
    units. A path through a room boundary goes on into the next room
    (`docs/concepts/level-connections.md`), so its landscape should too."""
    levels = {level["identifier"]: level for level in project["levels"]}
    exits = {}
    for room, level in levels.items():
        for layer in level.get("layerInstances") or []:
            for e in layer.get("entityInstances") or []:
                f = {i["__identifier"]: i.get("__value") for i in e.get("fieldInstances") or []}
                if e["__identifier"] == "LoadingZone" and f.get("activation") == "EdgeExit" and e["height"] > e["width"]:
                    exits[(room, f.get("id"))] = (e, f)
    out = []
    for (room, _), (e, f) in exits.items():
        level, target = levels[room], f.get("target_room")
        if target not in levels or (target, f.get("target_zone")) not in exits:
            continue
        offset = _side_offset(level, levels[target])
        if offset is None or offset[2] != 1 or e["px"][0] < level["pxWid"] / 2:
            continue
        out.append({"left": room, "right": target, "x": level["worldX"] + level["pxWid"],
                    "floor": level["worldY"] + e["px"][1] + e["height"]})
    return out


def seam_share(cards: list[list[dict]], levels: list[dict], edge: dict, read, view_height: float = 360.0):
    """`(share, pictures)`: how much of the view over the path differs
    between two rooms' cards, both seen from one world camera on their
    shared edge."""
    from PIL import ImageChops

    from . import scenery_view

    pictures = []
    for own, level in zip(cards, levels):
        at = (edge["x"] - level["worldX"], edge["floor"] - level["worldY"] - view_height * 0.3)
        picture = scenery_view.render(own, None, at, view_height, read, pixels=1.0).convert("RGB")
        pictures.append(picture.crop((0, 0, picture.width, round(view_height * 0.8))))
    bands = ImageChops.difference(*pictures).split()
    worst = ImageChops.lighter(ImageChops.lighter(bands[0], bands[1]), bands[2])
    counts = worst.histogram()
    return sum(counts[25:]) / sum(counts), pictures


def readers() -> dict:
    """The readers of the published art that `compose` takes, new."""
    from . import scenery_edges, scenery_view

    crowns = Crowns()
    heads, feet = Heads(crowns), Feet(crowns)
    return {"sizes": Sizes(), "crowns": crowns, "cores": Cores(crowns), "covers": Covers(crowns), "feet": feet,
            "heads": heads, "cuts": scenery_edges.Cuts(scenery_view.frames(crowns._assets), heads, feet)}


def cut_level(level: dict, rect) -> dict:
    """The part `rect` (x, y, w, h, on the grid) of `level` as a room of its
    own at its place in the world: what is in it, from its own top left."""
    x, y, w, h = rect
    out = dict(level, worldX=level["worldX"] + x, worldY=level["worldY"] + y, pxWid=w, pxHei=h, layerInstances=[])
    for layer in level["layerInstances"]:
        g = layer["__gridSize"]
        part = dict(layer, __cWid=w // g, __cHei=h // g)
        if layer.get("intGridCsv"):
            csv, wide = layer["intGridCsv"], layer["__cWid"]
            part["intGridCsv"] = [v for cy in range(y // g, (y + h) // g) for v in csv[cy * wide + x // g:cy * wide + (x + w) // g]]
        part["entityInstances"] = [
            dict(e, px=[e["px"][0] - x, e["px"][1] - y]) for e in layer.get("entityInstances") or []
            if x < e["px"][0] + e["width"] and e["px"][0] < x + w and y < e["px"][1] + e["height"] and e["px"][1] < y + h]
        out["layerInstances"].append(part)
    return out


def compose_areas(row: dict, project: dict, art: dict, joins: bool, scenes: Path) -> tuple[dict, list[dict], list[tuple[str, str]]]:
    """`compose` for a room with several landscapes: the row's own in its
    `area`, and one for each of its `areas`, a row for a part of the room. Each
    is composed as a room of that size would be, joins and all, and keeps only
    the cards whose middle is in its `between` (room x): one landscape gives
    way to the next there. A later area's card ids begin with its `name`."""
    level = _level(project, row["room"])
    size = (level["pxWid"], level["pxHei"])
    first = {key: value for key, value in row.items() if key != "areas"}
    fitted, cards, left_out = None, [], []
    for area in (first, *row["areas"]):
        x, y, w, h = area["area"]
        prefix = "" if area is first else f"{area['name']}-"
        part = {key: value for key, value in area.items() if key not in ("area", "between", "name")}
        done, entities, out = _compose(dict(part, room=row["room"], world=row["world"]), project, art,
                                       cut_level(level, area["area"]), joins=joins, scenes=scenes)
        fitted = fitted or dict(done, areas=row["areas"])
        left_out += [(prefix + cid, why) for cid, why in out]
        lo, hi = area.get("between") or (-math.inf, math.inf)
        for e in entities:
            if not lo <= e["px"][0] + x + e["size"][0] / 2 < hi:
                left_out.append((prefix + e["fields"]["id"], "another of the room's landscapes is here"))
                continue
            fields = dict(e["fields"], id=prefix + e["fields"]["id"])
            if fields.get("skirt"):
                # Down past the room's foot, not the area's.
                grow = max(1.0, (LENS_EYE - float(fields["depth"])) / LENS_EYE)
                fields["skirt"] = round(fields["skirt"] + (size[1] - y - h) * grow)
            cards.append(dict(e, px=[round(e["px"][0] + x, 2), round(e["px"][1] + y, 2)], fields=fields))
    for cid, why in dict(front_over_play(cards, level, art["crowns"])).items():
        cards[:] = [e for e in cards if e["fields"]["id"] != cid]
        left_out.append((cid, why))
    return fitted, cards, left_out


def compose(row: dict, project: dict, art: dict, *, joins: bool = True, scenes: Path = SCENES) -> tuple[dict, list[dict], list[tuple[str, str]]]:
    """`(fitted row, entities, left_out)`: every card the row puts in its
    room of `project`. `art` holds the `readers` of the published art;
    `scenes` holds the compositions."""
    if row.get("areas"):
        return compose_areas(row, project, art, joins, scenes)
    return _compose(row, project, art, _level(project, row["room"]), joins=joins, scenes=scenes)


def _area(level: dict):
    return next((f.get("__value") for f in level.get("fieldInstances") or [] if f.get("__identifier") == "activeArea"), None)


def country_ends(level: dict, project: dict) -> tuple[float, float]:
    """The room x past which the country is another level's: the side of a
    dressed level that is the same room as `level` (one `activeArea`) and goes
    on from its edge. The view goes on across that edge, so a card past it
    would stand before the other level's own."""
    lo, hi = -math.inf, math.inf
    area = _area(level)
    if not area:
        return lo, hi
    dressed = {row["room"] for row in load_table()}
    for other in project["levels"]:
        if other["identifier"] not in dressed or _area(other) != area or other is level:
            continue
        if other["worldY"] >= level["worldY"] + level["pxHei"] or level["worldY"] >= other["worldY"] + other["pxHei"]:
            continue
        if other["worldX"] + other["pxWid"] == level["worldX"]:
            lo = 0.0
        if other["worldX"] == level["worldX"] + level["pxWid"]:
            hi = float(level["pxWid"])
    return lo, hi


def _compose(row: dict, project: dict, art: dict, level: dict, *, joins: bool, scenes: Path) -> tuple[dict, list[dict], list[tuple[str, str]]]:
    """`compose` in `level`: the room, or a part of it (`cut_level`)."""
    size = (level["pxWid"], level["pxHei"])
    floors = open_columns(level)
    crowns, feet = art["crowns"], art["feet"]
    row = fit_row(row, json.loads((scenes / f"{row['recipe']}.json").read_text()), level, floors)
    lit = any(f.get("__identifier") == "darkness" and f.get("__value") for f in level.get("fieldInstances") or [])
    entities, left_out = resolve(row, art["sizes"], scenes, floors=floors, crowns=crowns, cores=art["cores"], covers=art["covers"],
                                 feet=feet, lit=lit, room_size=size)
    for join in row.get("joins", ()) if joins else ():
        other = next((r for r in load_table() if r["room"] == join["room"]), None)
        offset = _side_offset(level, _level(project, join["room"])) if other and other["world"] == row["world"] else None
        if offset is None:
            raise SystemExit(f"{row['room']}: joins {join['room']!r}, which is not a dressed room at its side in {row['world']}")
        _, carried, _ = compose(other, project, art, joins=False, scenes=scenes)
        carried = [e for e in carried if e["fields"]["id"] not in join.get("exclude_ids", ())]
        left_out += join_neighbour(entities, carried, offset, float(join["until"]), join["room"], size,
                                   join.get("keep_behind"), join.get("above"), join.get("below"), join.get("keep_ids", ()), join.get("backdrop_only", False),
                                   join.get("only_behind"))
    if row.get("ground_floating", True):
        # `ground_in_play: false`: a card is left out rather than given
        # ground that draws a ledge in the play (`false_ground`).
        guard = None if row.get("ground_in_play", True) else walk_tops(level)
        left_out += ground_the_floating(entities, floors, size, crowns, feet, guard)
    if row.get("carry_on"):
        from . import scenery_edges

        missing = scenery_edges.carry_on(entities, row["carry_on"], art["cuts"])
        if missing:
            raise SystemExit(f"{row['room']}: carry_on names no cut: {', '.join(missing)}")
    if row.get("crown", True):
        crown_the_cut(entities, size, art["heads"], feet)
    lo, hi = country_ends(level, project)
    left_out += [(e["fields"]["id"], "the next level of the room has its own country there") for e in entities
                 if e["px"][0] + e["size"][0] <= lo or e["px"][0] >= hi]
    entities[:] = [e for e in entities if e["px"][0] + e["size"][0] > lo and e["px"][0] < hi]
    # A card in front that covers a feature is left out, as one that hides
    # the play is (`front_over_play`).
    for cid, why in dict(front_over_play(entities, level, crowns)).items():
        entities[:] = [e for e in entities if e["fields"]["id"] != cid]
        left_out.append((cid, why))
    return row, entities, left_out


def backdrop_name(row: dict) -> str:
    return f"scenery_{row['room']}"


def backdrop_recipe(row: dict, entities: list[dict], room_size: tuple[float, float]) -> dict | None:
    """The room's backdrop recipe: the row's `backdrop.base` sky behind every
    card, and none of the base's painted layers, which the composition
    replaces (a row can keep one with `backdrop.layers`).

    The sky is a finite room-space card. It stands behind the deepest card and
    is large enough that a view of `COVER_VIEW` from anywhere in the room
    does not see its edge."""
    import math

    backdrop = row.get("backdrop")
    if not backdrop:
        return None
    deepest = max([0.0] + [-float(e["fields"]["depth"]) for e in entities])
    depth = float(backdrop.get("sky_depth") or max(1600.0, math.ceil((deepest + 1000.0) / 100.0) * 100.0))
    eye = COVER_VIEW[1] / (2 * math.tan(math.radians(LENS_DEGREES / 2)))
    grow = (eye + depth) / eye
    extent = [round(room_size[0] + COVER_VIEW[0] * grow), round(room_size[1] + COVER_VIEW[1] * grow)]
    layers = {"far_backplate": "none", "near_background": "none", "foreground_atmosphere": "none", "foreground": "none"}
    layers.update(backdrop.get("layers") or {})
    if backdrop.get("sky_at_infinity"):
        # The sky (and what is painted in it, a planet) at infinity: drawn
        # from the view, without a place in the room, so it keeps its place
        # and size on screen as a moon does.
        return {"base": backdrop["base"], "layers": layers, "at_infinity": ["sky"]}
    return {
        "base": backdrop["base"],
        "layers": layers,
        "spatial": {"sky": {"center": [0.0, float(backdrop.get("sky_center_y", 0.0))], "extent": extent, "depth": depth}},
    }


def write_backdrops(recipes: dict[str, dict]) -> None:
    """Write every dressed room's recipe, in table order."""
    # JSON carries no comment: the file is the table's product (see the
    # module docs), and `RoomThemes` refuses an unknown key.
    lines = ['{', '  "backdrops": {']
    items = list(recipes.items())
    for n, (name, recipe) in enumerate(items):
        lines.append(f'    "{name}": ' + json.dumps(recipe) + ("," if n + 1 < len(items) else ""))
    lines += ['  }', '}']
    BACKDROPS.write_text("\n".join(lines) + "\n")


def _superseded(entity: dict, kinds: set[str]) -> bool:
    """A decorative `Prop` whose art the composition replaces. A breakable
    prop is gameplay and is never superseded."""
    if entity.get("__identifier") != "Prop" or not kinds:
        return False
    fields = {fi["__identifier"]: fi.get("__value") for fi in entity.get("fieldInstances") or []}
    return fields.get("kind") in kinds and not fields.get("breakable")


def superseded_kinds(room: str) -> set[str]:
    """The decorative prop kinds the room's composition replaces: a room
    generator leaves them out (`district_kit.room`)."""
    for row in load_table():
        if row["room"] == room:
            return set(row.get("replaces", ()))
    return set()


def _set_level_field(project: dict, level: dict, name: str, value) -> None:
    for field in level.setdefault("fieldInstances", []):
        if field.get("__identifier") == name:
            field["__value"] = value
            return
    from ambition_ldtk_tools.area_authoring import make_field_instance

    field_def = next((f for f in project["defs"]["levelFields"] if f["identifier"] == name), None)
    if field_def is None:
        raise SystemExit(f"{name!r} is not a level field of this world")
    level["fieldInstances"].append(make_field_instance(field_def, value))


def _level(project: dict, room: str) -> dict:
    for level in project["levels"]:
        if level["identifier"] == room:
            return level
    raise SystemExit(f"no level {room!r}")


def apply(row: dict, entities: list[dict], project: dict) -> str:
    """Replace the room's SceneryCards in `project` (its loaded world), and
    name its backdrop recipe. The caller writes the world."""
    from ambition_ldtk_tools.edit.entity_edit import add_entity, entity_layers

    level = _level(project, row["room"])
    removed = 0
    superseded = 0
    replaces = set(row.get("replaces", ()))
    for layer in entity_layers(level):
        before = len(layer.get("entityInstances") or [])
        layer["entityInstances"] = [e for e in layer.get("entityInstances") or [] if not _superseded(e, replaces)]
        superseded += before - len(layer["entityInstances"])
        kept = [e for e in layer.get("entityInstances") or [] if e.get("__identifier") != "SceneryCard"]
        removed += len(layer.get("entityInstances") or []) - len(kept)
        layer["entityInstances"] = kept
    next_uid = project.get("nextUid")
    for item in entities:
        # `add_entity` takes integer pixels; a card keeps its exact box
        # through the LDtk integer box (a fraction of a unit at most).
        spec = {key: value for key, value in item.items() if not key.startswith("_")}
        spec.update(px=[round(v) for v in item["px"]], size=[max(1, round(v)) for v in item["size"]])
        exact = [round(v, 3) for v in (*item["px"], *item["size"])]
        if exact != [float(v) for v in (*spec["px"], *spec["size"])]:
            spec["fields"] = dict(spec["fields"], box=",".join(f"{v:g}" for v in exact))
        add_entity(project, level, spec)
        placed = next(e for li in entity_layers(level) for e in li["entityInstances"][-1:]
                      if e.get("__identifier") == "SceneryCard" and any(
                          fi["__identifier"] == "id" and fi["__value"] == item["fields"]["id"] for fi in e["fieldInstances"]))
        # A stable iid: the room and the card's id. A new apply of the same
        # composition writes the same file.
        placed["iid"] = f"SceneryCard-{row['room']}-{item['fields']['id']}"
    project["nextUid"] = next_uid
    if row.get("backdrop"):
        _set_level_field(project, level, "backdrop", backdrop_name(row))
    elif any(f.get("__identifier") == "backdrop" and f.get("__value") == backdrop_name(row) for f in level.get("fieldInstances") or []):
        # A row that names a backdrop no more: one level of an area states the
        # look of the room, and the others must not.
        _set_level_field(project, level, "backdrop", None)
    light = ""
    if row.get("light_from_composition"):
        # The composition authors the room's light as a multiply
        # (`card_ambient`); the room draws it as its darkness. Only lowered:
        # a room darker than its composition was made dark for its play.
        doc = json.loads((SCENES / f"{row['recipe']}.json").read_text())
        r, g, b = doc.get("card_ambient") or [1.0, 1.0, 1.0]
        wanted = max(0, round((1 - (0.2126 * r + 0.7152 * g + 0.0722 * b)) * 100))
        current = next((f.get("__value") for f in level.get("fieldInstances") or [] if f.get("__identifier") == "darkness"), None)
        if isinstance(current, int) and current > wanted:
            _set_level_field(project, level, "darkness", wanted)
            light = f", darkness {current} -> {wanted}"
    note = f", {superseded} superseded props removed" if superseded else ""
    return f"{row['room']}: {removed} SceneryCards replaced by {len(entities)}{note}{light}"


def seams(rows: list[dict], only: list[str] | None, out: str | None) -> int:
    """Report each shared side edge whose landscape does not go on across it."""
    from PIL import Image

    from . import scenery_view
    from .ldtk.io import load_project
    from .ldtk.scenery_file import read as read_cards

    dressed = {row["room"]: row for row in load_table()}
    assets, broken, looked = scenery_view.frames(Crowns()._assets), [], 0
    for world in sorted({row["world"] for row in rows}):
        project, cards = load_project(WORLDS / world), read_cards(WORLDS / world)
        levels = {level["identifier"]: level for level in project["levels"]}
        for edge in shared_edges(project):
            pair = (edge["left"], edge["right"])
            if only and not set(only) & set(pair) or not any(room in dressed for room in pair):
                continue
            looked += 1
            why = [f"{room} has no scenery row" for room in pair if room not in dressed]
            bases = [(dressed[room].get("backdrop") or {}).get("base") for room in pair if room in dressed]
            if len(set(bases)) > 1:
                why.append(f"skies {' and '.join(map(str, bases))}")
            share, pictures = seam_share([cards.get(room) or [] for room in pair], [levels[room] for room in pair], edge, assets)
            if share <= SEAM_SHARE or edge["right"] in (dressed.get(edge["left"], {}).get("seams_ok") or {}):
                continue
            broken.append(pair)
            print(f"{share:5.0%}  {pair[0]} | {pair[1]}" + (f"  ({'; '.join(why)})" if why else ""))
            if out:
                folder = REPO / out
                folder.mkdir(parents=True, exist_ok=True)
                sheet = Image.new("RGB", (pictures[0].width, pictures[0].height * 2 + 4))
                sheet.paste(pictures[0], (0, 0))
                sheet.paste(pictures[1], (0, pictures[0].height + 4))
                sheet.save(folder / f"{pair[0]}__{pair[1]}.png")
    print(f"{looked - len(broken)} of {looked} shared edges carry one landscape across")
    return 1 if broken else 0


_EDGE_READERS: dict = {}


def _room_edges(job: tuple[dict, str | None]) -> tuple[str, list[dict]]:
    """One room's exposed cuts, from its saved cards; a worker of `edges`."""
    from . import scenery_edges, scenery_view
    from .ldtk.io import load_project
    from .ldtk.scenery_file import read as read_cards

    row, out = job
    if "cuts" not in _EDGE_READERS:
        crowns = Crowns()
        read = scenery_view.frames(crowns._assets)
        _EDGE_READERS.update(read=read, cuts=scenery_edges.Cuts(read, Heads(crowns), Feet(crowns)))
    if row["world"] not in _EDGE_READERS:
        world = WORLDS / row["world"]
        _EDGE_READERS[row["world"]] = (load_project(world), read_cards(world))
    project, saved = _EDGE_READERS[row["world"]]
    level, cards = _level(project, row["room"]), saved.get(row["room"]) or []
    kept = row.get("edges_ok") or {}
    found = [e for e in scenery_edges.exposed(cards, level, _EDGE_READERS["read"], _EDGE_READERS["cuts"])
             if f"{e['id']} {e['side']}" not in kept]
    for n, entry in enumerate(found if out else ()):
        picture = scenery_edges.picture(cards, level, _EDGE_READERS["read"], entry)
        folder = REPO / out
        folder.mkdir(parents=True, exist_ok=True)
        picture.save(folder / f"{row['room']}-{n}.png")
    return row["room"], found


def edges(rows: list[dict], out: str | None) -> int:
    """Report each straight cut that shows in play, room by room."""
    from concurrent.futures import ProcessPoolExecutor

    # The rooms with the most cards first, so no worker ends on a long one.
    from .ldtk.scenery_file import read as read_cards

    saved = {world: read_cards(WORLDS / world) for world in {row["world"] for row in rows}}
    jobs = sorted(((row, out) for row in rows), key=lambda job: -len(saved[job[0]["world"]].get(job[0]["room"]) or []))
    if len(jobs) > 1:
        with ProcessPoolExecutor(min(6, len(jobs))) as pool:
            results = list(pool.map(_room_edges, jobs))
    else:
        results = [_room_edges(job) for job in jobs]
    for room, found in results:
        if found:
            print(f"{room}: {len(found)} cut edge(s) show" + "".join(
                f"\n    - {e['id']} ({e['kind']}): its {e['side']} cut, {e['length']:.0f} units long,"
                f" from {e['share']:.0%} of views; worst at {e['at'][0]:.0f},{e['at'][1]:.0f}" for e in found))
    clean = sum(1 for _, found in results if not found)
    print(f"{clean} of {len(results)} rooms show no cut edge")
    return 1 if clean < len(results) else 0


def _rows(args) -> list[dict]:
    rows = load_table()
    if args.room:
        rows = [row for row in rows if row["room"] in args.room]
        missing = set(args.room) - {row["room"] for row in rows}
        if missing:
            raise SystemExit(f"no transfer row for {sorted(missing)}")
    return rows


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="scenery", description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("list", "plan", "check", "audit", "ledges", "edges", "seams", "apply", "view"):
        sp = sub.add_parser(name)
        sp.add_argument("--room", action="append", help="limit to this room (repeat for more)")
        if name == "view":
            sp.add_argument("--at", action="append", help="camera centre X,Y in room units (repeat; default the room's centre)")
            sp.add_argument("--view-height", type=float, default=360.0, help="the view's height at the play plane")
            sp.add_argument("--out", default=".agent/scenery_view", help="directory for the pictures")
        if name == "seams":
            sp.add_argument("--out", help="directory for each failing edge's two views, left room over right")
        if name == "edges":
            sp.add_argument("--out", help="directory for a picture of each cut that shows")
        if name == "apply":
            sp.add_argument("--dry-run", action="store_true")
        if name == "plan":
            sp.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    rows = _rows(args)
    if args.action == "list":
        for row in rows:
            print(f"{row['room']:32s} {row['world']:16s} {row['recipe']}")
        return 0
    if args.action == "view":
        from ambition_ldtk_tools import scenery_view
        from ambition_ldtk_tools.ldtk.io import load_project

        crowns = Crowns()
        for row in rows:
            level = _level(load_project(WORLDS / row["world"]), row["room"])
            for n, at in enumerate(args.at or [None]):
                point = tuple(float(v) for v in at.split(",")) if at else None
                scenery_view.main(row["room"], WORLDS / row["world"], level, point, args.view_height,
                                  REPO / args.out / f"{row['room']}-{n}.png", crowns._assets)
        return 0
    if args.action == "seams":
        return seams(rows, args.room, args.out)
    if args.action == "edges":
        return edges(rows, args.out)
    from ambition_ldtk_tools.ldtk import scenery_file
    from ambition_ldtk_tools.ldtk.transaction import Observed

    worlds = {WORLDS / row["world"] for row in rows}
    observed = Observed([*worlds, *(scenery_file.path_for(world) for world in worlds), BACKDROPS]) if args.action == "apply" else None
    art = readers()
    crowns, feet = art["crowns"], art["feet"]
    from ambition_ldtk_tools.ldtk.io import load_project
    projects: dict[str, dict] = {}
    touched: set[str] = set()
    stale: dict[str, list[str]] = {}
    audit: dict[str, list] = {}
    report = []
    if args.action == "apply" and args.room:
        # The backdrop file is whole: keep the recipes of the other rows.
        recipes = json.loads(BACKDROPS.read_text())["backdrops"] if BACKDROPS.exists() else {}
    else:
        recipes = {}
    for row in rows:
        if row["world"] not in projects:
            projects[row["world"]] = load_project(WORLDS / row["world"])
        level = _level(projects[row["world"]], row["room"])
        floors, walks = open_columns(level), walk_tops(level)
        row, entities, left_out = compose(row, projects[row["world"]], art)
        report.append({"room": row["room"], "recipe": row["recipe"], "cards": len(entities),
                       "origin": row["origin"], "copies": row.get("copies"),
                       "cost": room_cost(entities, (level["pxWid"], level["pxHei"])),
                       "left_out": [{"id": cid, "reason": why} for cid, why in left_out]})
        if args.action == "audit":
            # A card someone looked at in the game and kept is in the row's
            # `floats_ok`, with why.
            kept = row.get("floats_ok") or {}
            floating = [f for f in floating_feet(entities, floors, (level["pxWid"], level["pxHei"]), crowns, feet) if f[0] not in kept]
            hiding = front_over_play(entities, level, crowns)
            audit[row["room"]] = floating + hiding
            marks = [f"{len(floating)} cards float"] * bool(floating) + [f"{len(hiding)} cards hide play"] * bool(hiding)
            print(f"{row['room']}: {', '.join(marks) or 'ok'}"
                  + "".join(f"\n    - {cid}: its foot shows in the air from {share:.0%} of views" for cid, share in floating)
                  + "".join(f"\n    - {cid}: {why}" for cid, why in hiding))
        if args.action == "ledges":
            # A ledge someone looked at in the game and kept is named in the
            # row's `ledges_ok`, with why.
            kept = row.get("ledges_ok") or {}
            fakes = [(cid, why) for cid, why in false_ground(entities, floors, walks, crowns) if cid not in kept]
            audit[row["room"]] = fakes
            if fakes:
                print(f"{row['room']}:" + "".join(f"\n    - {cid}: {why}" for cid, why in fakes))
        if args.action == "check":
            # The cards apply would write now, against the room's: the same
            # function on a copy, so a difference is a real one.
            import copy

            before = _scenery_cards(level)
            scratch = copy.deepcopy(projects[row["world"]])
            apply(row, entities, scratch)
            after = _scenery_cards(_level(scratch, row["room"]))
            if after != before:
                stale[row["room"]] = card_changes(before, after)
        if args.action == "apply":
            print(apply(row, entities, projects[row["world"]]))
            touched.add(row["world"])
            recipe = backdrop_recipe(row, entities, (level["pxWid"], level["pxHei"]))
            recipes.pop(backdrop_name(row), None)
            if recipe:
                recipes[backdrop_name(row)] = recipe
        unsized = [cid for cid, why in left_out if "no logical size" in why]
        if unsized:
            print(f"  ⚠ {row['room']}: {len(unsized)} cards have no logical size: {unsized[:6]}")
    if args.action == "apply" and not args.dry_run:
        # Each world is read once and written once, however many rooms.
        from ambition_ldtk_tools.ldtk.io import write_project
        order = [backdrop_name(row) for row in load_table()]
        with observed.writing():
            for world in sorted(touched):
                write_project(WORLDS / world, projects[world])
            write_backdrops({name: recipes[name] for name in order if name in recipes})
        if args.room:
            # What the new cards show at their cuts, while they are in hand.
            edges(rows, None)
    if args.action == "audit":
        bad = [room for room, floating in audit.items() if floating]
        print(f"{len(audit) - len(bad)} of {len(audit)} rooms have no floating card and no card over the play")
        return 1 if bad else 0
    if args.action == "ledges":
        found = sum(len(v) for v in audit.values())
        print(f"{found} ledge(s) to look at in {sum(1 for v in audit.values() if v)} of {len(audit)} rooms")
        return 0
    if args.action == "check":
        for room, changes in stale.items():
            print(f"{room}: its SceneryCards are not what apply writes now (run: scenery apply --room {room})")
            print("".join(f"    - {line}\n" for line in changes), end="")
        print(f"{len(rows) - len(stale)} of {len(rows)} rooms up to date")
        return 1 if stale else 0
    if args.action == "plan":
        if args.json:
            print(json.dumps(report, indent=1))
        else:
            for entry in report:
                cost = entry["cost"]
                print(f"{entry['room']}: {entry['cards']} cards from {entry['recipe']}, {len(entry['left_out'])} left out"
                      f" (origin {entry['origin']}, {len(entry['copies'] or [0])} copies);"
                      f" {cost['draws']} draws, {cost['cores']} with an opaque interior, overdraw {cost['overdraw']}x")
                for item in entry["left_out"]:
                    print(f"    - {item['id']}: {item['reason']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
