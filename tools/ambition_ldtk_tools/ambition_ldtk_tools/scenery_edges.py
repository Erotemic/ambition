"""Where a scenery card's straight cut edge shows in play.

    scripts/regen/scenery.sh edges [--room ROOM] [--out DIR]

A picture of a hill is cut off somewhere: a landform goes on in the world, its
frame does not. `Cuts` measures the cuts from the published art, so a repainted
picture needs no new note: a side is cut where the art's outermost column is
straight for a long way, the top where a hanging mass is flat (`Heads`), the
foot where a landform is (`Feet`). A card's skirt, its foot row carried on
down, has straight sides under every picture, whatever its shape. A picture whose straight side is its real
shape (a wall, a ladder, a crate) says so in `ART_EDGES`, once for every room.

`exposed` looks at the room from the cameras a player can have and reports the
cuts that show: the cut's card is what the eye sees on one side of the line,
something deeper is on the other, and the two differ. Ground, props and nearer
cards hide a cut; so does its own art carrying on (a neighbour, a repeat, a
crown, a skirt), because then the two sides match.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

from . import scenery_view

#: Kinds whose straight edges are the thing's own shape: `{kind or prefix*: why}`.
ART_EDGES = Path(__file__).resolve().parents[3] / "tools" / "ambition_editor" / "scenes" / "art_edges.json"
#: A side is cut where its outermost column is straight for this much of the frame.
STRAIGHT = 0.10
#: The view a player has (`seam_share` uses the same), and the camera steps.
VIEW_HEIGHT = 360.0
STEP = (240.0, 150.0)
#: Picture pixels per room unit: enough to see a line.
PIXELS = 0.5
#: How different the two sides of a cut must be, of 255, to read as an edge.
CONTRAST = 26
#: The least visible length, in room units at the play plane: under a body.
MIN_LENGTH = 40.0
SOLID = 1
ROCK, BARE = -2, -1


def finished(path: Path = ART_EDGES):
    """`(kind) -> bool`: the kind's straight edges are its own shape."""
    names = json.loads(path.read_text())["finished"] if path.exists() else {}
    exact = {n for n in names if not n.endswith("*")}
    prefixes = tuple(n[:-1] for n in names if n.endswith("*"))
    return lambda kind: kind in exact or bool(prefixes) and kind.startswith(prefixes)


class Cuts:
    """The straight cuts of a picture: `[(side, at, start, end)]`, normalized
    to the frame, y down. `side` is `left`, `right`, `top` or `foot`; `at` is
    the line's place across that axis, `start..end` its extent along it."""

    def __init__(self, read, heads=None, feet=None, is_finished=None):
        self._read, self._heads, self._feet = read, heads, feet
        self._finished = is_finished or finished()
        self._cache: dict = {}
        self._rows: dict = {}

    def skirt(self, kind: str, frame: int, foot: float) -> list[tuple[str, float]]:
        """The sides of the skirt under the frame's row `foot`: `(side, at)`
        where the row's art starts and ends, `at` normalized to the frame."""
        if self._finished(kind):
            return []
        key = (kind, frame, round(foot, 5))
        if key not in self._rows:
            import numpy as np

            image = self._read(kind, frame)
            found: list[tuple[str, float]] = []
            if image is not None:
                row = np.asarray(image.getchannel("A"))[min(image.height - 1, int(foot * image.height))] >= 128
                steps = np.flatnonzero(np.diff(np.concatenate(([0], row.astype(int), [0]))))
                found = [("right" if n % 2 else "left", at / image.width) for n, at in enumerate(steps)]
            self._rows[key] = found
        return self._rows[key]

    def __call__(self, kind: str, frame: int = 0):
        key = (kind, frame)
        if key not in self._cache:
            self._cache[key] = [] if self._finished(kind) else self._measure(kind, frame)
        return self._cache[key]

    def _measure(self, kind, frame):
        image = self._read(kind, frame)
        if image is None:
            return []
        found = side_cuts(image)
        art = {"target": kind, "frame": frame}
        foot = self._feet(art) if self._feet else None
        head = self._heads(art) if self._heads else None
        if head and foot is None:
            found.append(("top", head[0], 0.0, 1.0))
        if foot is not None:
            found.append(("foot", foot, 0.0, 1.0))
        return found


def side_cuts(image) -> list[tuple[str, float, float, float]]:
    """The left and right cuts of `image`: the longest straight run of its
    outermost opaque column, where it is long enough."""
    import numpy as np

    alpha = np.asarray(image.getchannel("A")) >= 200
    h, w = alpha.shape
    if not alpha.any():
        return []
    out = []
    for side, art in (("left", alpha), ("right", alpha[:, ::-1])):
        first = np.where(art.any(axis=1), art.argmax(axis=1), 9 * w)
        edge = int(first.min())
        on = first <= edge + max(1, round(0.003 * w))
        best = (0, 0)
        start = None
        for y, hit in enumerate([*on, False]):
            if hit and start is None:
                start = y
            elif not hit and start is not None:
                best = max(best, (y - start, start))
                start = None
        length, start = best
        if length >= STRAIGHT * h:
            at = edge / w
            out.append((side, at if side == "left" else 1 - at, start / h, (start + length) / h))
    return out


def _lines(card: dict, cuts) -> list[tuple[str, float, float, float]]:
    """The card's cuts as it is drawn, mirror, repeats and skirt with it:
    `(name, at, start, end)` normalized to the card. The name's last word is
    the side; a skirt's own sides are `skirt left` and `skirt right`."""
    f = card["fields"]
    kind, frame, flip = f["kind"], int(f.get("frame", 0)), bool(f.get("flip_x"))
    nx, ny = int(f.get("repeat_x", 1)), int(f.get("repeat_y", 1))
    skirt = float(f.get("skirt") or 0.0) / max(1e-6, card["size"][1])
    turned = {"left": "right", "right": "left"}
    out = []
    for side, at, a, b in cuts(kind, frame):
        if side in turned:
            if flip:
                side, at = turned[side], 1 - at
            # The outermost copy's: an inner one meets its neighbour.
            out.append((side, (at if side == "left" else nx - 1 + at) / nx, a / ny, (ny - 1 + b) / ny))
        elif side == "top":
            out.append((side, at / ny, 0.0, 1.0))
        else:
            out.append((side, (ny - 1 + at) / ny + skirt, 0.0, 1.0))
    if skirt > 0:
        foot = float(f.get("foot", 1.0))
        for side, at in cuts.skirt(kind, frame, foot):
            if flip:
                side, at = turned[side], 1 - at
            for n in range(nx):
                # Where a copy's row runs to its frame's end it meets the next.
                if not (side == "left" and at < 0.002 and n or side == "right" and at > 0.998 and n < nx - 1):
                    out.append((f"skirt {side}", (n + at) / nx, foot, 1.0 + skirt))
    return out


def cameras(level: dict, view_height: float = VIEW_HEIGHT):
    """The view centres a clamped camera takes across the room."""
    width, height = view_height * 16 / 9, view_height

    def line(size, view, step):
        if size <= view:
            return [size / 2]
        n = max(1, math.ceil((size - view) / step))
        return [view / 2 + (size - view) * k / n for k in range(n + 1)]

    return [(x, y) for x in line(level["pxWid"], width, STEP[0]) for y in line(level["pxHei"], height, STEP[1])]


def exposed(cards: list[dict], level: dict, read, cuts, view_height: float = VIEW_HEIGHT, at=None) -> list[dict]:
    """The cuts that show, longest first: `{id, kind, side, length, views,
    share, at}` with the length in room units at the play plane, the share of
    the room's views, and the camera that sees the most of it."""
    import numpy as np

    centres = at or cameras(level, view_height)
    eye = scenery_view.eye_distance(view_height)
    found: dict = {}
    marked = []
    for i, card in enumerate(cards):
        f = card["fields"]
        if f.get("plane", "xy") != "xy" or f.get("clip") or float(f.get("opacity", 1.0)) < 0.5:
            continue
        lines = _lines(card, cuts)
        if lines:
            marked.append((i, card, lines))
    if not marked:
        return []
    rock = _rock(level)
    for cx, cy in centres:
        # A view with no cut in it needs no picture.
        if not any(_in_view(card, line, (cx, cy), eye, view_height, rock) for _, card, lines in marked for line in lines):
            continue
        owner_of: list = []
        picture = scenery_view.render(cards, level, (cx, cy), view_height, read, pixels=PIXELS, owners=owner_of)
        colour = np.asarray(picture.convert("RGB")).astype(int)
        owners = owner_of[0]
        high, wide = owners.shape
        left, top = cx - view_height * 8 / 9, cy - view_height / 2
        depth = np.array([float(c["fields"]["depth"]) for c in cards] + [0.0] * 3)
        for i, card, lines in marked:
            f = card["fields"]
            z = float(f["depth"])
            if eye - z <= 1.0:
                continue
            scale = eye / (eye - z)
            (px, py), (w, h) = card["px"], card["size"]
            x, y = ((cx + (px - cx) * scale) - left) * PIXELS, ((cy + (py - cy) * scale) - top) * PIXELS
            sw, sh = w * scale * PIXELS, h * scale * PIXELS
            if x > wide or y > high or x + sw < 0 or y + sh < -float(f.get("skirt") or 0) * scale * PIXELS:
                continue
            for name, line, a, b in lines:
                side = name.split()[-1]
                if side in ("left", "right"):
                    across = x + line * sw
                    rows = np.arange(max(0, math.ceil(y + a * sh)), min(high, math.floor(y + b * sh)))
                    step = 2 if side == "left" else -2
                    inside, outside = round(across + step), round(across - step)
                    if not (0 <= inside < wide and 0 <= outside < wide) or not len(rows):
                        continue
                    ins, outs = (rows, np.full(len(rows), inside)), (rows, np.full(len(rows), outside))
                else:
                    down = y + line * sh
                    columns = np.arange(max(0, math.ceil(x)), min(wide, math.floor(x + sw)))
                    step = 2 if side == "top" else -2
                    inside, outside = round(down + step), round(down - step)
                    if not (0 <= inside < high and 0 <= outside < high) or not len(columns):
                        continue
                    ins, outs = (np.full(len(columns), inside), columns), (np.full(len(columns), outside), columns)
                beyond = owners[outs]
                deeper = (beyond == BARE) | ((beyond >= 0) & (depth[np.clip(beyond, 0, None)] < z)) | (z > 0) & (beyond == ROCK)
                differs = (beyond == ROCK) | (np.abs(colour[ins] - colour[outs]).max(axis=1) >= CONTRAST)
                shows = (owners[ins] == i) & deeper & differs
                run = best = 0
                for hit in shows:
                    run = run + 1 if hit else 0
                    best = max(best, run)
                length = best / PIXELS
                if length < MIN_LENGTH:
                    continue
                entry = found.setdefault((i, name), {"id": f["id"], "kind": f["kind"], "side": name, "length": 0.0, "views": 0})
                entry["views"] += 1
                if length > entry["length"]:
                    entry.update(length=length, at=(cx, cy))
    out = [{**e, "share": e["views"] / len(centres)} for e in found.values()]
    return sorted(out, key=lambda e: -e["length"] * e["share"])


def _rock(level):
    """`(cell size, solid cells as rows of booleans)` of the room."""
    import numpy as np

    layer = next(li for li in level["layerInstances"] if li["__identifier"] == "Collision")
    return layer["__gridSize"], np.array(layer["intGridCsv"]).reshape(-1, layer["__cWid"]) == SOLID


def _in_view(card, line, at, eye, view_height, rock) -> bool:
    """Whether `MIN_LENGTH` of the cut falls in the view clear of the room's
    ground, whatever else hides it."""
    f = card["fields"]
    z = float(f["depth"])
    if eye - z <= 1.0:
        return False
    if z > 0:
        rock = rock[0], rock[1] & False  # drawn before the ground
    name, place, a, b = line
    scale = eye / (eye - z)
    (px, py), (w, h) = card["px"], card["size"]
    x, y = (px - at[0]) * scale, (py - at[1]) * scale
    w, h = w * scale, h * scale
    half_w, half_h = view_height * 8 / 9, view_height / 2
    if name.split()[-1] in ("left", "right"):
        across = x + place * w
        return abs(across) < half_w and _clear(rock, at, across, None, max(y + a * h, -half_h), min(y + b * h, half_h))
    down = y + place * h
    return abs(down) < half_h and _clear(rock, at, None, down, max(x, -half_w), min(x + w, half_w))


def _clear(rock, at, across, down, start, end) -> bool:
    """Whether the line from `start` to `end` (view offsets) has `MIN_LENGTH`
    in one run outside the room's ground."""
    grid, solid = rock
    step, run = 4.0, 0.0
    place = start
    while place <= end:
        x, y = at[0] + (place if across is None else across), at[1] + (place if down is None else down)
        column, row = int(x // grid), int(y // grid)
        inside = 0 <= row < solid.shape[0] and 0 <= column < solid.shape[1] and solid[row, column]
        run = 0.0 if inside else run + step
        if run >= MIN_LENGTH - 2 * step:
            return True
        place += step
    return False


def picture(cards, level, read, entry, view_height: float = VIEW_HEIGHT):
    """The view that shows the most of `entry`'s cut, its card's box in red and
    the room's ground dark."""
    import numpy as np
    from PIL import Image, ImageDraw

    owners: list = []
    at = entry["at"]
    image = np.asarray(scenery_view.render(cards, level, at, view_height, read, pixels=1.5, owners=owners).convert("RGB")).copy()
    image[owners[0] == ROCK] = (30, 30, 34)
    image = Image.fromarray(image)
    card = next(c for c in cards if c["fields"]["id"] == entry["id"])
    eye = scenery_view.eye_distance(view_height)
    scale = eye / (eye - float(card["fields"]["depth"]))
    left, top = at[0] - view_height * 8 / 9, at[1] - view_height / 2
    x, y = (at[0] + (card["px"][0] - at[0]) * scale - left) * 1.5, (at[1] + (card["px"][1] - at[1]) * scale - top) * 1.5
    draw = ImageDraw.Draw(image)
    draw.rectangle([x, y, x + card["size"][0] * scale * 1.5, y + card["size"][1] * scale * 1.5], outline=(255, 0, 0))
    draw.text((4, 4), f"{entry['id']} {entry['side']} {entry['length']:.0f}", fill=(255, 0, 0))
    return image


def carry_on(entities: list[dict], wanted: dict[str, dict[str, int]], cuts) -> list[str]:
    """Continue a cut landform past its cut with its own mirror image: the
    row's `carry_on`, `{card id: {"left" | "right": how many, "lap": units}}`.
    `lap` (default 2) is how far each copy goes over the last: more where the
    side is straight for only a part of its height, or a slit shows. A mirror
    meets the card at the cut, so the mass goes on with no seam and comes
    down again on the far side; more copies go on, turn about, until ground
    or the room's end hides the last. Adds the copies to `entities`; returns
    the wanted ids that no card, or no cut, answers to."""
    by_id = {e["fields"]["id"]: e for e in entities}
    missing = []
    for cid, sides in wanted.items():
        for side, count in ((k, n) for k, n in sides.items() if k != "lap"):
            card = by_id.get(cid)
            for n in range(1, count + 1):
                line = _cut_line(card, side, cuts) if card else None
                if line is None:
                    missing.append(f"{cid} {side}")
                    break
                (x, y), (w, h) = card["px"], card["size"]
                f = card["fields"]
                # A little over the line, so no gap shows between the two.
                lap = float(sides.get("lap", 2.0)) * (1 if side == "right" else -1)
                fields = dict(f, id=f"{cid}~{side}{n}", depth=round(float(f["depth"]) - 0.01, 3), flip_x=not f.get("flip_x"))
                card = dict(card, px=[round(2 * line - x - w - lap, 2), y], fields=fields)
                entities.append(card)
    return missing


def _cut_line(card, side, cuts):
    """The room x of the card's cut on its drawn `side`, or None."""
    f = card["fields"]
    drawn = {"left": "right", "right": "left"}[side] if f.get("flip_x") else side
    line = next((at for name, at, _, _ in cuts(f["kind"], int(f.get("frame", 0))) if name == drawn), None)
    if line is None:
        return None
    line = 1 - line if f.get("flip_x") else line
    n = int(f.get("repeat_x", 1))
    return card["px"][0] + card["size"][0] * ((line if side == "left" else n - 1 + line) / n)
