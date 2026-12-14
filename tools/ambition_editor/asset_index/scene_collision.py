"""Walkable geometry traced from a composition's art.

A room built from a Scene Composer composition must collide where its art
says it does: a rock shelf is solid where its rock is drawn, a stair is a
step on each tread. This reads the cards of one plane of a composition and
traces, in the composition's own coordinates (x right, y up):

- `solids`: for each card whose target matches a `solid` pattern, its opaque
  silhouette as column strips (`[x0, x1, y_top, y_bottom]`), each `cell` wide,
  adjacent strips of the same span merged;
- `treads`: for each card whose target matches a `stair` pattern, the top of
  each tread drawn on it (`[x0, x1, y]`): a tread is a run of warm
  (wood or stone) pixels, its rails and posts are cool grey;
- `decks`: for each card whose target matches a `deck` pattern, its floor
  (`[x0, x1, y]`): the top of its thickest band of full-width rows.

The generator that builds the room reads the JSON and lays its collision;
nothing here knows a room. Run:

    python3 -m asset_index.scene_collision SCENE --plane Z --out FILE.json
        [--solid PATTERN ...] [--stair PATTERN ...] [--deck PATTERN ...]

from `tools/ambition_editor`.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
from pathlib import Path

import numpy as np

CELL = 16.0
#: Opaque enough to stand on.
ALPHA = 128
#: The thinnest tread or strip worth a surface (composition units).
MIN_TREAD = 18.0


def _cards(repo: Path, name: str, plane: float, patterns: list[str]):
    from asset_index import scene_authoring as sa
    doc = json.loads((repo / 'tools/ambition_editor/scenes' / f'{name}.json').read_text())
    scene = sa.parse_scene(doc)
    load = sa.shared_assets(repo)
    for card in scene.cards:
        target = card.target or ''
        if card.plane != 'xy' or not any(fnmatch.fnmatch(target, p) for p in patterns):
            continue
        frame = load(card)
        (w, h), _ = sa._card_box(card, frame)
        corners = [list(map(float, p)) for p in card.corners((w, h))]
        if abs(corners[0][2] - plane) > 1:
            continue
        xs, ys = [p[0] for p in corners], [p[1] for p in corners]
        image = np.asarray(frame.image.convert('RGBA'))
        if card.flip:
            image = image[:, ::-1]
        yield card, target, (min(xs), max(xs), max(ys), min(ys)), image


def silhouette(box, image, cell=CELL):
    """Column strips `[x0, x1, top, bottom]` of the opaque art over `box`
    (`x0, x1, top, bottom`, y up)."""
    x0, x1, top, bottom = box
    ih, iw = image.shape[:2]
    opaque = image[..., 3] >= ALPHA
    strips = []
    x = x0
    while x < x1 - 1e-6:
        xe = min(x + cell, x1)
        c0, c1 = int((x - x0) / (x1 - x0) * iw), max(int((xe - x0) / (x1 - x0) * iw), int((x - x0) / (x1 - x0) * iw) + 1)
        # A row is solid where most of the strip's columns are opaque.
        rows = np.nonzero(opaque[:, c0:c1].mean(axis=1) >= 0.5)[0]
        if len(rows):
            ys = top - (rows[0] / ih) * (top - bottom), top - ((rows[-1] + 1) / ih) * (top - bottom)
            if strips and abs(strips[-1][1] - x) < 1e-6 and abs(strips[-1][2] - ys[0]) < 4 and abs(strips[-1][3] - ys[1]) < 4:
                strips[-1][1] = xe
            else:
                strips.append([x, xe, ys[0], ys[1]])
        x = xe
    return [[round(v, 1) for v in s] for s in strips]


def treads(box, image):
    """`[x0, x1, y]` of the top of each tread drawn over `box`."""
    from scipy import ndimage
    x0, x1, top, bottom = box
    ih, iw = image.shape[:2]
    rgb = image[..., :3].astype(int)
    warm = (image[..., 3] >= ALPHA) & (rgb[..., 0] >= 110) & (rgb[..., 0] - rgb[..., 2] >= 30)
    labels, count = ndimage.label(warm)
    out = []
    for sl in ndimage.find_objects(labels):
        rows, cols = sl
        left = x0 + cols.start / iw * (x1 - x0)
        right = x0 + cols.stop / iw * (x1 - x0)
        if right - left < MIN_TREAD:
            continue
        out.append([left, right, top - rows.start / ih * (top - bottom)])
    # A rail drawn across a tread cuts it in two: pieces that overlap in x
    # within a few units of height are one tread, at the top of the highest.
    merged = []
    for t in sorted(out, key=lambda t: -t[2]):
        for m in merged:
            if t[0] < m[1] and m[0] < t[1] and abs(m[2] - t[2]) <= 10:
                m[0], m[1] = min(m[0], t[0]), max(m[1], t[1])
                break
        else:
            merged.append(list(t))
    return sorted([round(v, 1) for v in m] for m in merged)


def deck(box, image, wide=0.75, thickest=False):
    """`[x0, x1, y]` of the floor drawn over `box`: the top of the first band
    of rows that are opaque across most of the card (a rail's head, a
    platform's coping), or with `thickest` the top of the thickest such band
    (a hanging walk's planks, under the bar it hangs from)."""
    x0, x1, top, bottom = box
    ih, iw = image.shape[:2]
    opaque = image[..., 3] >= ALPHA
    full = opaque.mean(axis=1) >= wide
    bands, start = [], None
    for r, f in enumerate(list(full) + [False]):
        if f and start is None:
            start = r
        elif not f and start is not None:
            bands.append((r - start, -start))
            start = None
    if not bands:
        return None
    _, first = max(bands) if thickest else max(bands, key=lambda b: b[1])
    cols = np.nonzero(opaque[-first])[0]
    return [round(x0 + cols[0] / iw * (x1 - x0), 1), round(x0 + (cols[-1] + 1) / iw * (x1 - x0), 1),
            round(top + first / ih * (top - bottom), 1)]


def trace(repo: Path, name: str, plane: float, solid: list[str], stair: list[str], decks: list[str] = ()) -> dict:
    out = {'scene': name, 'plane_z': plane, 'cell': CELL, 'solids': {}, 'treads': {}, 'decks': {}}
    for pattern in decks:
        # `PATTERN:thickest` takes a card's thickest band, not its first.
        pattern, _, mode = pattern.partition(':')
        for card, target, box, image in _cards(repo, name, plane, [pattern]):
            floor = deck(box, image, thickest=mode == 'thickest')
            if floor:
                out['decks'][card.id] = {'target': target, 'box': [round(v, 1) for v in box], 'deck': floor}
    for card, target, box, image in _cards(repo, name, plane, solid):
        out['solids'][card.id] = {'target': target, 'box': [round(v, 1) for v in box], 'strips': silhouette(box, image)}
    for card, target, box, image in _cards(repo, name, plane, stair):
        out['treads'][card.id] = {'target': target, 'box': [round(v, 1) for v in box], 'treads': treads(box, image)}
    return out


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('scene')
    parser.add_argument('--plane', type=float, action='append', required=True,
                        help='a plane (z) to trace; repeat for more')
    parser.add_argument('--solid', action='append', default=[])
    parser.add_argument('--stair', action='append', default=[])
    parser.add_argument('--deck', action='append', default=[])
    parser.add_argument('--out', required=True)
    args = parser.parse_args(argv)
    repo = Path(__file__).resolve().parents[3]
    planes = [trace(repo, args.scene, z, args.solid, args.stair, args.deck) for z in args.plane]
    Path(args.out).write_text(json.dumps({'scene': args.scene, 'planes': planes}, indent=1) + '\n')
    print(args.out, sum(len(p['solids']) for p in planes), 'solid cards,', sum(len(p['treads']) for p in planes), 'stairs')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
