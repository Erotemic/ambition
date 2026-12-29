#!/usr/bin/env python3
"""Draw characters on one floor, each at the size that it has in the game.

    PY=~/.cache/ambition-tool-venvs/ambition_sprite2d_renderer/bin/python
    $PY scripts/dev/cast_lineup.py --smash --out /tmp/smash.png
    $PY scripts/dev/cast_lineup.py player_robot_v3 npc_quison --feet --out /tmp/two.png

The size is the body's height from the character catalog. The picture is the
first idle frame, drawn from the published parts of the game, so publish a
character before you look at it here. The canonical image has fewer pixels than
the game. It stands in only for a character without parts. A tool that crops each picture to its own box cannot show who is taller.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "lib"))
import content_tables  # noqa: E402

ART = REPO / "game/ambition_content_library/generated/art_publication"
SMASH_RULES = REPO / "game/ambition_demo_smash/assets/data/smash_rules.ron"
#: `CharacterBodyKind::default_standing_height`: a row that states no height.
DEFAULT_UNITS = 48.0
BACK, FLOOR, TEXT = (74, 84, 112), (40, 46, 66), (240, 240, 246)


def smash_roster() -> list[str]:
    """The fighters of the select screen, without the stand-ins of the demo."""
    text = SMASH_RULES.read_text(encoding="utf-8")
    listed = re.search(r"^    roster: \[(.*?)^    \]", text, re.S | re.M)[1]
    ids = re.findall(r'^\s*"(\w+)",', listed, re.M)
    return [i for i in ids if not i.startswith("smash_duelist_")]


def catalog() -> dict[str, tuple[str, str, float, str | None]]:
    """Character id to its name, its sprite target, its height in units, and
    the character that gives it its scale (`posed_body: SameAs`), if one does."""
    found = {}
    for table in content_tables.tables(REPO, content_tables.CATALOG):
        scale = content_tables.units_per_metre(table)
        for row in re.finditer(r'^        "(\w+)": \((.*?)^        \),', content_tables.catalog_text(table), re.S | re.M):
            name = re.search(r'^\s*display_name: "([^"]+)"', row[2], re.M)
            sheet = re.search(r'^\s*manifest: "[^"]*?(\w+)_spritesheet\.ron"', row[2], re.M)
            if name and sheet:
                height = content_tables.height_in_units(row[2], scale) or DEFAULT_UNITS
                same = re.search(r'^\s*posed_body: Some\(SameAs\("(\w+)"\)\)', row[2], re.M)
                found.setdefault(row[1], (name[1], sheet[1], height, same[1] if same else None))
    return found


def drawn_pose(target: str) -> Image.Image:
    renderer = REPO / "tools/ambition_sprite2d_renderer"
    with tempfile.TemporaryDirectory() as out:
        command = [sys.executable, "-m", "ambition_sprite2d_renderer", "canonical", target, "--out", out]
        subprocess.run(command, cwd=renderer, check=True, stdout=subprocess.DEVNULL)
        return Image.open(Path(out) / f"{target}_canonical_transparent.png").convert("RGBA")


def body_box(folder: Path, target: str) -> tuple[int, int, int, int]:
    """x, y, width and height of the idle body, in pixels of the sheet."""
    record = (folder / f"runtime/full/sprites/full/{target}_spritesheet.ron").read_text(encoding="utf-8")
    box = re.search(r"body_pixel_bbox: Some\(\(x: (\d+), y: (\d+), w: (\d+), h: (\d+)\)\)", record)
    if box is None:
        raise ValueError(f"{target} publishes no body box")
    return tuple(map(int, box.groups()))


def published_path(name: str, bundles: dict) -> Path | None:
    """The file ``name`` of the full tier. A person on a shared body has it in the bundle of the wardrobe."""
    return next((path for bundle in _holders(name, bundles) if (path := ART / "bundles" / bundle / "runtime/full/sprites/full" / name).is_file()), None)


def _holders(name: str, bundles: dict) -> list[str]:
    own = bundles.get("target:" + name.removesuffix("_parts.ron"))
    return [b for b in (own, *(v for k, v in bundles.items() if k.startswith("wardrobe:"))) if b]


def published_book(target: str, bundles: dict):
    """Read the published parts and their motion. Include the base body of a wardrobe."""
    sys.path.insert(0, str(REPO / "tools/ambition_sprite2d_renderer"))

    from ambition_sprite2d_renderer.authoring.part_flipbook import PartFlipbook
    from ambition_sprite2d_renderer.authoring.part_wardrobe import joined

    path = published_path(f"{target}_parts.ron", bundles)
    if path is None:
        return None
    book = PartFlipbook.from_published(path, resolve_page=lambda page: path.parent / page)
    if getattr(book, "worn", None):
        base = published_path(f"{book.worn.base}_parts.ron", bundles)
        book = joined(book, PartFlipbook.from_published(base, resolve_page=lambda page: base.parent / page))
    return book


def parts_pose(target: str, bundles: dict, enlarge: float) -> tuple[Image.Image, float] | None:
    """Return the first idle frame at the specified scale and the height of the feet."""
    from dataclasses import replace

    book = published_book(target, bundles)
    if book is None or "idle" not in book.clips:
        return None
    k = enlarge / book.texel_scale
    canvas = Image.new("RGBA", tuple(round(side * k) for side in book.frame_size), (0, 0, 0, 0))
    draws = [replace(d, at=(d.at[0] * k, d.at[1] * k), scale=(d.scale[0] * k, d.scale[1] * k)) for d in book.clips["idle"][1][0]]
    book.placement = "continuous"
    book._paint_draws(canvas, draws, (book.feet[0] * k, book.feet[1] * k))
    return canvas, book.feet[1] * k


def picture(target: str, bundle: str, px_per_unit: float, height: float) -> tuple[Image.Image, int]:
    """The pose at scale, and the y of its feet."""
    folder = ART / "bundles" / bundle
    _, y, _, h = body_box(folder, target)
    bundles = json.loads((ART / "published.json").read_text(encoding="utf-8"))["bundles"]
    if drawn := parts_pose(target, bundles, px_per_unit * height / h):
        image, feet = drawn
        left, top, right, bottom = image.getbbox()
        return image.crop((left, top, right, bottom)), round(feet) - top
    pose = folder / f"review/full/{target}_canonical_transparent.png"
    if pose.is_file():
        image = Image.open(pose).convert("RGBA")
    else:
        # A generator of an older kind publishes no pose. Its own pose is in
        # another frame, so the drawing stands in for the body box.
        image = drawn_pose(target)
        _, y, _, bottom = image.getbbox()
        h = bottom - y
    k = px_per_unit * height / h
    image = image.resize((max(1, round(image.width * k)), max(1, round(image.height * k))), Image.LANCZOS)
    left, top, right, bottom = image.getbbox()
    return image.crop((left, top, right, bottom)), round((y + h) * k) - top


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ids", nargs="*", help="character ids, left to right")
    parser.add_argument("--smash", action="store_true", help="add the Smash roster")
    parser.add_argument("--order", choices=("given", "height"), default="given")
    parser.add_argument("--per-row", type=int, default=10)
    parser.add_argument("--scale", type=float, default=3.0, help="pixels for each world unit")
    parser.add_argument("--feet", action="store_true", help="write heights in feet and inches")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    ids = args.ids + (smash_roster() if args.smash else [])
    if not ids:
        parser.error("name a character, or use --smash")
    rows = catalog()
    bundles = json.loads((ART / "published.json").read_text(encoding="utf-8"))["bundles"]
    missing = [i for i in ids if i not in rows or f"target:{rows[i][1]}" not in bundles]
    if missing:
        parser.error("no catalog row or no published art: " + ", ".join(missing))

    def height_of(i: str) -> float:
        # As `posed_body_world_per_pixel` in the engine: a form at the scale of
        # another is taller only because its drawing is taller.
        _, target, height, same = rows[i]
        if same is None:
            return height
        own, other = (body_box(ART / "bundles" / bundles[f"target:{t}"], t)[3] for t in (target, rows[same][1]))
        return height_of(same) * own / other

    heights = {i: height_of(i) for i in ids}
    if args.order == "height":
        ids.sort(key=heights.get)
    # Ambition's scale names every height, so that all games read in one unit.
    metre = next(s for t in content_tables.tables(REPO, content_tables.CATALOG) if (s := content_tables.units_per_metre(t)))

    font = ImageFont.load_default(size=15)
    lines = []
    for start in range(0, len(ids), args.per_row):
        line = []
        for i in ids[start : start + args.per_row]:
            (name, target, *_), height = rows[i], heights[i]
            image, feet = picture(target, bundles[f"target:{target}"], args.scale, height)
            cm = height / metre * 100
            inches = round(cm / 2.54)
            size = f"{inches // 12}'{inches % 12}\"" if args.feet else f"{cm:.0f} cm"
            wide = max(font.getlength(name), font.getlength(size), image.width) + 22
            line.append((image, feet, name, size, round(wide)))
        lines.append(line)
    width = max(sum(one[4] for one in line) for line in lines)
    above = [max(feet for _, feet, *_ in line) + 16 for line in lines]
    below = [max([44] + [image.height - feet + 4 for image, feet, *_ in line]) for line in lines]
    sheet = Image.new("RGB", (width, sum(above) + sum(below)), BACK)
    draw = ImageDraw.Draw(sheet)
    y = 0
    for line, up, down in zip(lines, above, below):
        floor = y + up
        draw.rectangle((0, floor, width, floor + down), fill=FLOOR)
        x = (width - sum(one[4] for one in line)) // 2
        for image, feet, name, size, wide in line:
            sheet.paste(image, (x + (wide - image.width) // 2, floor - feet), image)
            for text, at in ((name, 5), (size, 23)):
                draw.text((x + wide / 2, floor + at), text, font=font, fill=TEXT, anchor="ma")
            x += wide
        y = floor + down
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out)
    print(f"{args.out}: {len(ids)} characters, {sheet.width}x{sheet.height}")


if __name__ == "__main__":
    main()
