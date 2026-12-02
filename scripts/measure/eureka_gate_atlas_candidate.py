#!/usr/bin/env python3
"""Build a local comparison library from the published Full Eureka ring sheet."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import shutil
import sys
import tempfile

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/ambition_sprite2d_renderer"))
from ambition_sprite2d_renderer import quality
from ambition_sprite2d_renderer.authoring.packer import FrameInput, pack_frames
from ambition_sprite2d_renderer.authoring.part_flipbook import PartDraw, PartFlipbook, PartRaster
from ambition_sprite2d_renderer.publication_store import Store, write_json


TARGET = "triangle_gate_ring"
SAMPLE_INSET = 2
# These cuts use the Full ring's 64-pixel grid.
CUTS = (
    (320, 576, 384, 640), (512, 128, 640, 384), (384, 384, 640, 640),
    (64, 640, 384, 1216), (384, 640, 640, 896), (384, 896, 640, 1024),
    (384, 1024, 640, 1216), (640, 128, 768, 384), (640, 384, 896, 640),
    (896, 576, 960, 640), (704, 640, 768, 768), (768, 640, 896, 896),
    (640, 896, 896, 1024), (640, 1024, 896, 1216), (896, 640, 1216, 1216),
)


def slice_frames(sheet: quality.SheetSource) -> PartFlipbook:
    record, = sheet.records.items
    size = quality._frame_size(record)
    if record.get("target").value != TARGET or size != (1280, 1280):
        raise ValueError(f"Expected the 1280 by 1280 Full sheet for {TARGET}")
    feet = record.get("body_metrics").inner.get("feet_pixel").inner
    feet_x, feet_y = (float(feet.get(axis).raw) for axis in "xy")
    flipbook = PartFlipbook(TARGET, size, (feet_x, feet_y), [], {})
    indices = {}

    for _, frame_index, row, rect in quality._iter_frame_rects(record):
        animation = row.get("animation").value
        duration = float(row.get("duration_secs").raw)
        frames = flipbook.clips.setdefault(animation, (duration, []))[1]
        ox, oy = quality._off_for_rect(rect)
        x, y, w, h = (quality._rect_value(rect, axis) for axis in "xywh")
        page = sheet.pages[quality._page_for_rect(rect)]
        inset = SAMPLE_INSET
        width, height = w - 2 * inset, h - 2 * inset
        drawn_alpha = Image.new("L", (width, height))
        scale_x, scale_y = w / width, h / height
        draws = []
        for x0, y0, x1, y1 in CUTS:
            left, top = max(x0, ox + inset), max(y0, oy + inset)
            right, bottom = min(x1, ox + w - inset), min(y1, oy + h - inset)
            if left >= right or top >= bottom:
                continue
            # Keep one texel of adjacent source for bilinear filtering.
            rgba = page.crop((left - ox + x - 1, top - oy + y - 1,
                              right - ox + x + 1, bottom - oy + y + 1))
            alpha = rgba.getchannel("A")
            if alpha.getbbox() is None:
                continue
            key = (rgba.size, rgba.tobytes())
            if key not in indices:
                index = len(flipbook.parts)
                indices[key] = index
                flipbook.parts.append(PartRaster(f"patch{index}", rgba, (0.0, 0.0)))
            dx, dy = left - ox - inset, top - oy - inset
            at = (ox + dx * scale_x - feet_x, oy + dy * scale_y - feet_y)
            draws.append(PartDraw(indices[key], at, scale=(scale_x, scale_y)))
            drawn_alpha.paste(alpha.crop((1, 1, alpha.width - 1, alpha.height - 1)), (dx, dy))
        expected = page.crop((x + inset, y + inset, x + w - inset, y + h - inset)).getchannel("A")
        if ImageChops.difference(expected, drawn_alpha).getbbox() is not None:
            raise ValueError(f"The cuts omit pixels in {animation} frame {frame_index}")
        frames.append(draws)
    return flipbook


def write_candidate(flipbook: PartFlipbook, sprites: Path) -> None:
    rasters = [FrameInput(i, part.image, part.image.size) for i, part in enumerate(flipbook.parts)]
    packed = pack_frames(rasters, trim=False)
    flipbook.pages = packed.pages
    for item in rasters:
        rect = packed.placements[item.key]
        # Keep the source RGB under alpha zero. Exclude the margin from the quad.
        packed.pages[rect.page].paste(item.image, (rect.x, rect.y))
        flipbook.rects.append((rect.page, rect.x + 1, rect.y + 1, rect.w - 2, rect.h - 2))

    for page, name in zip(flipbook.pages, flipbook.page_names(), strict=True):
        page.save(sprites / name)
    root = quality.RonParser(flipbook.to_ron()).parse()
    for row, clip in root.get("clips").entries:
        for frame, draws in zip(clip.get("frames").items, flipbook.clips[row][1], strict=True):
            for part, draw in zip(frame.items, draws, strict=True):
                # Keep the full precision of the scale for the inset.
                values = {"at": draw.at, "scale": draw.scale}
                part.fields = [
                    (key, quality.Tuple_([quality.Num(repr(x)) for x in values[key]]) if key in values else value)
                    for key, value in part.fields
                ]
    (sprites / f"{TARGET}_parts.ron").write_text(quality.dump(root) + "\n")


def write_sprites(sheet_path: Path, sprites: Path, live: bool) -> PartFlipbook:
    sheet = quality.SheetSource.load(sheet_path)
    try:
        flipbook = slice_frames(sheet)
        sprites.mkdir(parents=True)
        write_candidate(flipbook, sprites)
        record, = sheet.records.items
        quality._remove_field(record, "tuning")
        tuning = quality.Struct([
            ("collision_scale", quality.Num("1.0")),
            ("frame_sample_inset", quality.Num(str(SAMPLE_INSET))),
        ])
        record.fields.append(("tuning", quality.Some_(tuning)))
        if live:
            record.fields.append(("drawn_from_parts", quality.Atom("true")))
        (sprites / f"{TARGET}_spritesheet.ron").write_text(quality.dump(sheet.records) + "\n")
        if not live:
            for name in sheet.page_names:
                shutil.copyfile(sheet_path.parent / name, sprites / name)
        return flipbook
    finally:
        sheet.close()


def write_live_library(source: Path, sheet: Path, out: Path) -> PartFlipbook:
    source = source.resolve()
    metadata = json.loads((source / "library.json").read_text())
    original = Store(source / metadata["publication"])
    selected = original.selected()
    unit = "target:triangle_gate"
    full_sheet = f"sprites/{TARGET}_spritesheet.ron"
    if (original.root / selected["files"][full_sheet]["path"]).resolve() != sheet.resolve():
        raise ValueError("The Full ring sheet must come from the selected library")

    out.mkdir(parents=True)
    write_json(out / "library.json", metadata)
    for relative in ("authored", "generated/runtime", "generated/asset_provenance"):
        if (source / relative).is_dir():
            link = out / relative
            link.parent.mkdir(parents=True, exist_ok=True)
            link.symlink_to(source / relative, target_is_directory=True)
    store = Store(out / metadata["publication"])
    bundles = store.root / "bundles"
    bundles.mkdir(parents=True)
    for key in set(selected["bundles"].values()):
        (bundles / key).symlink_to(original.root / "bundles" / key, target_is_directory=True)
    write_json(store.root / "published.json", selected)

    source_key = selected["bundles"][unit]
    members = {
        name: (original.root / item["path"], item["role"], item["tier"])
        for name, item in selected["files"].items()
        if item["unit"] == unit and not name.startswith(f"sprites/{TARGET}_spritesheet")
    }
    with tempfile.TemporaryDirectory() as work:
        sprites = Path(work) / "sprites"
        flipbook = write_sprites(sheet, sprites, live=True)
        members.update({f"sprites/{path.name}": (path, "runtime", "full") for path in sprites.iterdir()})
        candidate = store.accept(unit, members, {"eureka_comparison_source": source_key})
        store.publish({unit: candidate}, selected)
    return flipbook


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sheet", type=Path, help="published Full triangle_gate_ring_spritesheet.ron")
    parser.add_argument("out", type=Path, help="new local comparison library directory")
    parser.add_argument("--live", type=Path, help="use this game library as the source for a room test")
    args = parser.parse_args()
    if args.live:
        flipbook = write_live_library(args.live, args.sheet, args.out)
    else:
        args.out.mkdir(parents=True)
        flipbook = write_sprites(args.sheet, args.out / "generated/sprites", live=False)
        write_json(args.out / "library.json", {
            "schema": "ambition.content_library.v1",
            "id": "eureka_parity",
            "version": "0.1.0",
            "asset_roots": {"generated": "generated"},
        })
    print(f"{flipbook.frame_count()} frames, {len(flipbook.parts)} parts, {4 * flipbook.packed_texels()} atlas bytes")


if __name__ == "__main__":
    main()
