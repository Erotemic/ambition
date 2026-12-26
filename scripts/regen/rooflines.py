#!/usr/bin/env python3
"""Measure where the roofs of drawn houses are, for the rain to land on.

`rooflines.ron` names the prop kinds that rain lands on. For each `Roof` this
reads the first frame of its published art and writes how far down the first
opaque pixel of each column is, as a part of the frame's height (-1: no art in
that column). A `Shelter` has nothing to measure.

    python3 scripts/regen/rooflines.py                    # measure all again
    python3 scripts/regen/rooflines.py --add KIND [KIND]  # and these too

The art of each kind must be published on this machine.
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "ambition_sprite2d_renderer"))
TABLE = REPO / "game/ambition_content/assets/data/rooflines.ron"
COLUMNS = 64
OPAQUE = 128
HEAD = """// Where rain lands on the drawn houses of the places under the sky.
// `scripts/regen/rooflines.py` measures each line from the published art: run
// it after a house is drawn again, and `--add KIND` for a new one.
"""


def roofline(frame) -> list[float]:
    """The top of the art of an RGBA image, column by column."""
    width, height = frame.size
    alpha = frame.getchannel("A")
    line = []
    for column in range(COLUMNS):
        left, right = column * width // COLUMNS, max((column + 1) * width // COLUMNS, column * width // COLUMNS + 1)
        strip = alpha.crop((left, 0, right, height)).point(lambda a: 255 if a >= OPAQUE else 0)
        box = strip.getbbox()
        line.append(round(box[1] / height, 4) if box else -1.0)
    return line


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--add", nargs="+", default=[], metavar="KIND")
    args = parser.parse_args()
    from ambition_sprite2d_renderer.publication import store_root
    from ambition_sprite2d_renderer.publication_store import Store
    from ambition_sprite2d_renderer.published_frames import load_sheet

    store = Store(store_root())
    files = store.selected()["files"]

    def published(name: str) -> Path:
        item = files.get(f"sprites/full/{name}")
        if item is None or item["tier"] != "full":
            raise ValueError(f"{name} is not published")
        return store.root / item["path"]

    rows = dict(re.findall(r'^    "([a-z0-9_]+)": (Roof|Shelter)', TABLE.read_text() if TABLE.exists() else "", re.M))
    rows.update({kind: "Roof" for kind in args.add})
    out, missing = [], []
    for kind in sorted(rows):
        if rows[kind] == "Shelter":
            out.append(f'    "{kind}": Shelter,')
            continue
        try:
            sheet = load_sheet(published(f"{kind}_spritesheet.ron"), resolve_page=published)
            row = next(iter(sheet.rows))
            line = roofline(sheet.frame_at(row, 0).convert("RGBA"))
        except (OSError, KeyError, ValueError) as why:
            missing.append(f"{kind}: {why}")
            continue
        out.append(f'    "{kind}": Roof([{", ".join(f"{down:g}" for down in line)}]),')
    if missing:
        print("no published art, so nothing was written:", *missing, sep="\n  ", file=sys.stderr)
        return 1
    TABLE.write_text(HEAD + "{\n" + "\n".join(out) + "\n}\n")
    print(f"{len(out)} kinds in {TABLE.relative_to(REPO)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
