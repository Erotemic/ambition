#!/usr/bin/env python3
"""Compare selected Full sprite flipbooks with independently painted frames.

For a part-only sheet, paint a reference with
`scripts/regen/sprites.sh --reference --target NAME`. The audit reads these
references from .agent/sprite_reference by default. It checks every part-drawn
frame and reads the selected baked fallback frames. Missing references and
empty comparisons fail the audit.

Run this command with the sprite renderer's interpreter.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path, PurePosixPath
import sys

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "ambition_sprite2d_renderer"))

from PIL import Image  # noqa: E402

from ambition_sprite2d_renderer.authoring.part_flipbook import (  # noqa: E402
    CONTINUOUS_REPLAY_TOLERANCE,
    PLACEMENT_CONTINUOUS,
    PLACEMENT_SNAPPED,
    PartFlipbook,
    replay_measure,
)
from ambition_sprite2d_renderer.publication import store_root  # noqa: E402
from ambition_sprite2d_renderer.publication_store import Store  # noqa: E402
from ambition_sprite2d_renderer.published_frames import load_sheet  # noqa: E402

PART_SUFFIX = "_parts.ron"
SHEET_SUFFIX = "_spritesheet.ron"
PARITY_BOUND = .01
BLOB_BOUND = 6
SNAPPED_TOLERANCE = {"threshold": 8, "radius": 0}


def reference_sheet(root: Path, target: str, producer: str) -> Path:
    leaf = PurePosixPath(target).name + SHEET_SUFFIX
    direct = root / target / leaf
    if direct.is_file():
        return direct
    matches = list((root / producer).rglob(leaf))
    if len(matches) == 1:
        return matches[0]
    if matches:
        raise ValueError(f"multiple painted references under {root / producer}: {leaf}")
    raise ValueError(f"no painted reference {direct}. Run scripts/regen/sprites.sh --reference --target {producer}")


def audit(store: Store, files: dict, target: str, references: Path) -> tuple[int, int, list[str]]:
    stem = PurePosixPath("sprites", target)

    def selected(logical: str) -> Path:
        item = files.get(logical)
        if item is None or item["tier"] != "full":
            raise ValueError(f"{logical} is absent from the selected Full publication")
        return store.root / item["path"]

    def page(name: str) -> Path:
        return selected((stem.parent / name).as_posix())

    part_key = str(stem) + PART_SUFFIX
    table = selected(part_key)
    # Old tables without a placement use the fitted pipeline in this audit.
    placement = None if "placement:" in table.read_text() else PLACEMENT_CONTINUOUS
    book = PartFlipbook.from_published(table, placement, resolve_page=page)
    sheet = load_sheet(selected(str(stem) + SHEET_SUFFIX), resolve_page=page)
    sheet.validate_parts(book)
    if not book.clips:
        raise ValueError("the part table has no drawn frames")

    reference = sheet
    if sheet.sheet.get("drawn_from_parts"):
        producer = files[part_key]["unit"].removeprefix("target:")
        reference = load_sheet(reference_sheet(references, target, producer))
        if reference.size != sheet.size or reference.rows.keys() != sheet.rows.keys():
            raise ValueError("the painted reference and selected sheet have different frames or rows")
        for name in sheet.rows:
            if reference.rows[name]["frame_count"] != sheet.rows[name]["frame_count"]:
                raise ValueError(f"{name}: the painted reference and selected sheet have different frame counts")

    baked_count = 0
    for name in book.baked_clips:
        for index in range(sheet.rows[name]["frame_count"]):
            sheet.baked_frame_at(name, index)
            baked_count += 1

    tolerance = SNAPPED_TOLERANCE if book.placement == PLACEMENT_SNAPPED else CONTINUOUS_REPLAY_TOLERANCE
    failures = []
    worst = (0, 0., "")
    drawn = 0
    for name, (_, frames) in book.clips.items():
        for index in range(len(frames)):
            painted = reference.baked_frame_at(name, index)
            parts = book.recompose(name, index)
            if parts.size != painted.size:
                parts = parts.resize(painted.size, Image.Resampling.LANCZOS)
            wrong, blob = replay_measure(painted, parts, **tolerance)
            drawn += 1
            worst = max(worst, (blob, wrong, f"{name}[{index}]"))
            if wrong > PARITY_BOUND or blob > BLOB_BOUND:
                failures.append(f"{target} {name}[{index}]: {wrong:.2%} of pixels, blob {blob}")
    print(
        f"{target}: {drawn} part frames, {baked_count} baked frames, "
        f"worst {worst[1]:.2%}, blob {worst[0]} ({worst[2]})",
        flush=True,
    )
    return drawn, baked_count, failures


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--target", action="append", help="repeatable; default all selected sheets with part tables")
    parser.add_argument("--library", type=Path, help="select a content library manifest")
    parser.add_argument("--reference-root", type=Path, default=REPO / ".agent" / "sprite_reference",
                        help="directory containing the on-demand painted references")
    args = parser.parse_args()
    if args.library:
        os.environ["AMBITION_CONTENT_LIBRARY"] = str(args.library.resolve())
    store = Store(store_root())
    selection = store.selected()
    files = selection["files"]
    part_tables = {
        key.removeprefix("sprites/").removesuffix(PART_SUFFIX)
        for key, item in files.items()
        if item["tier"] == "full" and key.startswith("sprites/") and key.endswith(PART_SUFFIX)
    }
    standalone = {target for target in part_tables if f"sprites/full/{target}{SHEET_SUFFIX}" not in files}
    targets = list(dict.fromkeys(args.target)) if args.target else sorted(part_tables - standalone)
    if not targets:
        print("No selected Full sprite sheets with part tables.", file=sys.stderr)
        return 2
    print(f"Full publication {selection['generation']}", flush=True)
    if args.target is None and standalone:
        print(f"Part tables without a sheet: {', '.join(sorted(standalone))}", flush=True)

    drawn = baked = 0
    failures = []
    for target in targets:
        try:
            target_drawn, target_baked, defects = audit(store, files, target, args.reference_root)
        except (OSError, ValueError, KeyError, IndexError, TypeError) as error:
            failures.append(f"{target}: {error}")
            continue
        drawn += target_drawn
        baked += target_baked
        failures.extend(defects)

    print(f"Compared {drawn} part frames, read {baked} baked frames, {len(failures)} failures.")
    for line in failures[:40]:
        print(f"  {line}", file=sys.stderr)
    if failures:
        return 1
    return 0 if drawn else 2


if __name__ == "__main__":
    raise SystemExit(main())
