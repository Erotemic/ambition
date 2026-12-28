"""The shape of each scenery picture: where it has art, and where it is solid.

    scenery shapes            write the rows of the pictures whose art is here
    scenery shapes --check    list the pictures whose row is missing or stale

The card view draws only the part of a card with art (`cover`), and first its
solid interior (`core`), whose depth hides what stands behind it before the GPU
shades it. Both belong to the picture, not to a card, so they are one row for
each picture (a kind and a frame) in `data/scenery_shapes.json` of the content
library:

    {"schema": "ambition.scenery_shapes.v1",
     "pictures": {"<kind>": {"<frame>": {"cell": [cw, ch], "cover": [[x0, y0, x1, y1], ...], "core": [...]}}}}

A rectangle is in cells of a grid over the logical frame, y down; `cell` is the
size of a cell as a part of the frame. The last cell can reach past the frame.
A picture with no row draws whole. The renderer never shows a texel of a `core`
that is not opaque: a stale interior only hides less. A stale `cover` can cut
art, so `scenery apply` writes the rows of the pictures that it uses.
"""
from __future__ import annotations

import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
FILE = REPO / "game" / "ambition_content_library" / "authored" / "runtime" / "data" / "scenery_shapes.json"
SCHEMA = "ambition.scenery_shapes.v1"

#: Cells along the longer side of a frame.
CELLS = 96
#: Clear texels kept around the art, so a filtered sample at the edge of a
#: rectangle, also in a smaller quality tier, reads nothing that the card drops.
MARGIN = 8
#: The solid rectangles of a picture: how many, and the least part of the frame
#: that each hides. A smaller one hides too little to pay for its quad.
MOST_CORES = 12
LEAST_CORE = 0.005


def shape_of(alpha) -> dict:
    """The row of a frame with the alpha channel `alpha` (rows, columns)."""
    import numpy as np

    h, w = alpha.shape
    size = max(1, -(-max(w, h) // CELLS))
    rows, cols = -(-h // size), -(-w // size)

    def cells(plane, reduce):
        padded = np.zeros((rows * size, cols * size), dtype=plane.dtype)
        padded[:h, :w] = plane
        return reduce(padded.reshape(rows, size, cols, size), axis=(1, 3))

    cover = [[int(v) for v in rect] for rect in _spans(cells(_grown(alpha > 0, MARGIN), np.max))]
    solid = cells(alpha == 255, np.min)
    # One cell in from any edge that is not opaque: an interior that stands
    # behind its card projects a little nearer the centre of the view.
    inner = solid.copy()
    inner[1:, :] &= solid[:-1, :]
    inner[:-1, :] &= solid[1:, :]
    inner[:, 1:] &= solid[:, :-1]
    inner[:, :-1] &= solid[:, 1:]
    core = []
    while len(core) < MOST_CORES:
        area, box = largest_rectangle(inner)
        if box is None or area * size * size < LEAST_CORE * w * h:
            break
        x0, y0, x1, y1 = box
        inner[y0:y1, x0:x1] = False
        core.append([int(v) for v in box])
    return {"cell": [round(size / w, 7), round(size / h, 7)],
            "cover": cover, "core": core}


def _grown(mask, by: int):
    """`mask`, and each texel within `by` rows and columns of it."""
    import numpy as np

    wide = 2 * by + 1
    sums = np.pad(np.pad(mask, by), ((1, 0), (1, 0))).astype(np.int32).cumsum(0).cumsum(1)
    return (sums[wide:, wide:] - sums[:-wide, wide:] - sums[wide:, :-wide] + sums[:-wide, :-wide]) > 0


def _spans(used) -> list[tuple[int, int, int, int]]:
    """The true cells as disjoint rectangles: the runs of each row, and a run
    merged with the same run of the row above."""
    rects, open_runs = [], {}
    for r in range(used.shape[0] + 1):
        runs, start = set(), None
        if r < used.shape[0]:
            for c, on in enumerate([*used[r].tolist(), False]):
                if on and start is None:
                    start = c
                elif not on and start is not None:
                    runs.add((start, c))
                    start = None
        for run in [run for run in open_runs if run not in runs]:
            rects.append((run[0], open_runs.pop(run), run[1], r))
        for run in runs:
            open_runs.setdefault(run, r)
    return sorted(rects, key=lambda rect: (rect[1], rect[0]))


def largest_rectangle(solid):
    """`(cells, (x0, y0, x1, y1))` of the largest rectangle of true cells:
    a histogram per row, a stack per histogram."""
    import numpy as np

    rows, cols = solid.shape
    best, heights = (0, None), np.zeros(cols, dtype=int)
    for r in range(rows):
        heights = np.where(solid[r], heights + 1, 0)
        row = heights.tolist()
        stack: list[int] = []
        for c in range(cols + 1):
            height = row[c] if c < cols else 0
            while stack and row[stack[-1]] >= height:
                top = row[stack.pop()]
                left = stack[-1] + 1 if stack else 0
                if top * (c - left) > best[0]:
                    best = (top * (c - left), (left, r - top + 1, c, r + 1))
            stack.append(c)
    return best


class Shapes:
    """The table, and the rows made from the published art that `assets` reads."""

    def __init__(self, assets=None, path: Path = FILE):
        self.path = path
        self._assets = assets
        doc = json.loads(path.read_text()) if path.is_file() else {"schema": SCHEMA, "pictures": {}}
        if doc["schema"] != SCHEMA:
            raise SystemExit(f"{path}: schema {doc['schema']!r}, expected {SCHEMA!r}")
        self.pictures: dict[str, dict[str, dict]] = doc["pictures"]
        self._measured: dict[tuple[str, int], dict | None] = {}

    def measured(self, kind: str, frame: int) -> dict | None:
        """The row of the art as it is now. None if the art is not here."""
        import numpy as np

        key = (kind, frame)
        if key not in self._measured:
            try:
                image = self._assets.read_target(kind, None, "props", "idle", frame).image
                self._measured[key] = shape_of(np.asarray(image.getchannel("A")))
            except (ValueError, KeyError, OSError):
                self._measured[key] = None
        return self._measured[key]

    def update(self, pictures) -> tuple[list, list]:
        """Measure `pictures` again. The ones that changed, and the ones with no art here."""
        changed, unread = [], []
        for kind, frame in sorted(set(pictures)):
            row = self.measured(kind, frame)
            if row is None:
                unread.append((kind, frame))
            elif self.pictures.get(kind, {}).get(str(frame)) != row:
                self.pictures.setdefault(kind, {})[str(frame)] = row
                changed.append((kind, frame))
        return changed, unread

    def keep_only(self, pictures) -> None:
        held = {(kind, str(frame)) for kind, frame in pictures}
        self.pictures = {kind: rows for kind, frames in self.pictures.items()
                         if (rows := {frame: row for frame, row in frames.items() if (kind, frame) in held})}

    def write(self) -> None:
        lines = [f'{{"schema": "{SCHEMA}",', ' "note": "Generated by `scenery shapes` and `scenery apply`. Do not edit.",', ' "pictures": {']
        rows = sorted(self.pictures.items())
        for n, (kind, frames) in enumerate(rows):
            row = json.dumps(dict(sorted(frames.items(), key=lambda item: int(item[0]))), separators=(",", ":"))
            lines.append(f"  {json.dumps(kind)}: {row}" + ("," if n + 1 < len(rows) else ""))
        lines.append(" }}")
        self.path.write_text("\n".join(lines) + "\n")

    def _rects(self, kind: str, frame: int, name: str) -> list[tuple[float, ...]]:
        row = self.pictures.get(kind, {}).get(str(frame))
        if row is None:
            return [(0.0, 0.0, 1.0, 1.0)] if name == "cover" else []
        w, h = row["cell"]
        return [(x0 * w, y0 * h, min(1.0, x1 * w), min(1.0, y1 * h)) for x0, y0, x1, y1 in row[name]]

    def cover_of(self, kind: str, frame: int) -> float:
        """The part of the frame that the renderer draws."""
        return sum((x1 - x0) * (y1 - y0) for x0, y0, x1, y1 in self._rects(kind, frame, "cover"))

    def core_of(self, kind: str, frame: int) -> list[tuple[float, ...]]:
        """The solid rectangles, normalized `(x0, y0, x1, y1)`."""
        return self._rects(kind, frame, "core")

    def has_core(self, kind: str, frame: int) -> bool:
        return bool(self.core_of(kind, frame))


def picture(card: dict) -> tuple[str, int]:
    """The picture of a card in the form of the card file."""
    return card["fields"]["kind"], int(card["fields"].get("frame") or 0)


def main(worlds: Path, assets, check: bool) -> int:
    from .ldtk import scenery_file

    used = set()
    for world in sorted(worlds.glob("*.ldtk")):
        for cards in scenery_file.read(world).values():
            used |= set(map(picture, cards))
    shapes = Shapes(assets)
    changed, unread = shapes.update(used)
    for kind, frame in unread:
        print(f"no published art here: {kind} frame {frame}")
    print(f"{len(used)} pictures, {len(changed)} {'stale' if check else 'written'}, {len(unread)} unread")
    if check:
        for kind, frame in changed:
            print(f"stale: {kind} frame {frame}")
        return 1 if changed else 0
    shapes.keep_only(used)
    shapes.write()
    return 0
