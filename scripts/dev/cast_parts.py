#!/usr/bin/env python3
"""Make an offline exploded view of the parts of published characters.

Use it to examine clothing layers, covered shapes, pivots and joints.
A `.png` output is one picture for a reviewer that cannot click: each pose
with its silhouette, its layers in different colours and its size in play.
The guide is docs/tools/generated-visual-tools.md.

    python scripts/dev/cast_parts.py npc_eve npc_bob --clip idle walk --out /tmp/parts.html
    python scripts/dev/cast_parts.py npc_eve --clip idle jab:2 --out /tmp/parts.png
"""
from __future__ import annotations

import argparse
import base64
import colorsys
import io
import json
from dataclasses import replace
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont, ImageOps

from cast_lineup import ART, catalog, published_book, smash_roster


def character(name, target, bundles, clips):
    book = published_book(target, bundles)
    if book is None:
        raise ValueError(f"{target} has no published parts")
    from ambition_sprite2d_renderer.authoring.part_flipbook import _tinted

    images = []
    indices = {}

    def layer(draw):
        # Keep the complete source part, including the area behind the other layers.
        key = draw.part, tuple(draw.tint)
        if key not in indices:
            image = _tinted(book.part_image(draw.part), draw.tint)
            data = io.BytesIO()
            image.save(data, format="PNG")
            indices[key] = len(images)
            images.append(dict(pivot=book.parts[draw.part].pivot, id=draw.part,
                               png=base64.b64encode(data.getvalue()).decode("ascii")))
        return dict(track=draw.track or book.parts[draw.part].name, image=indices[key],
                    at=draw.at, angle=draw.rotation, scale=draw.scale, opacity=draw.opacity)

    rows = {}
    for row in clips or book.clips:
        if row in book.clips:
            duration, frames = book.clips[row]
            rows[row] = dict(ms=duration * 1000, opacity=book.frame_opacity.get(row),
                             frames=[[layer(d) for d in frame] for frame in frames])
        else:
            print(f"{target} has no part clip for {row}")
    if not rows:
        raise ValueError(f"No requested part clips for {target}")
    print(f"{target}  Images {len(images)}  Clips {len(rows)}", flush=True)
    return dict(name=name, target=target, rows=rows, images=images)


BACK, INK, TEXT = (112, 122, 150), (16, 16, 24), (245, 245, 250)


def _fit(image, box, tall):
    """The figure in `box`, `tall` pixels high."""
    image = image.crop(box)
    return image.resize((max(1, round(image.width * tall / image.height)), tall), Image.LANCZOS)


def _shape(image):
    """A solid shape of the figure. The eye reads this first."""
    return Image.composite(Image.new("RGBA", image.size, INK), Image.new("RGBA", image.size), image.getchannel("A").point(lambda a: 255 * (a > 100)))


def overlay(reference, drawn):
    """Both shapes on one floor: red is only in the reference, blue only in the drawing."""
    wide = max(reference.width, drawn.width)
    masks = []
    for image in (reference, drawn):
        mask = Image.new("L", (wide, reference.height))
        mask.paste(image.getchannel("A").point(lambda a: 255 * (a > 100)), ((wide - image.width) // 2, 0))
        masks.append(mask)
    old, new = masks
    result = Image.new("RGBA", old.size)
    for colour, mask in (((235, 60, 50, 255), old), ((40, 120, 255, 255), new), ((*INK, 255), ImageChops.darker(old, new))):
        result.paste(colour, mask=mask)
    return result


def _cut_out(spec):
    """The figure of a reference sheet, `FILE` or `FILE@x,y,w,h`, without its plain background."""
    path, _, box = spec.partition("@")
    image = Image.open(path).convert("RGB")
    if box:
        x, y, w, h = map(int, box.split(","))
        image = image.crop((x, y, x + w, y + h))
    # The background is the most frequent colour of the edge: a label can touch a corner.
    edge = Image.new("RGB", (image.width, 2))
    edge.paste(image.crop((0, 0, image.width, 1)), (0, 0))
    edge.paste(image.crop((0, image.height - 1, image.width, image.height)), (0, 1))
    plain = max(edge.getcolors(edge.width * 2))[1]
    # Fill from the edge, so that a white part inside the figure stays.
    far = ImageChops.difference(image, Image.new("RGB", image.size, plain)).convert("L").point(lambda v: 255 * (v > 24))
    field = ImageOps.expand(far, 1)
    ImageDraw.floodfill(field, (0, 0), 128)
    alpha = field.crop((1, 1, field.width - 1, field.height - 1)).point(lambda v: 0 if v == 128 else 255)
    # The space between an arm and the body has exactly the colour of the background.
    alpha = ImageChops.darker(alpha, far.point(lambda v: 255 * (v > 0)).filter(ImageFilter.MaxFilter(3)))
    image.putalpha(alpha)
    return image


def widths(reference, drawn, rows=20):
    """The solid runs of both figures at the same heights, in thousandths of the height."""
    def runs(image, part):
        alpha = image.getchannel("A")
        line = alpha.crop((0, int(part * (image.height - 1)), image.width, int(part * (image.height - 1)) + 1)).tobytes()
        found, start = [], None
        for x, a in enumerate(line + b"\0"):
            if a > 100 and start is None:
                start = x
            elif a <= 100 and start is not None:
                if x - start > image.height / 100:
                    found.append(round(1000 * (x - start) / image.height))
                start = None
        return " ".join(map(str, found))

    print("  down  reference         drawn")
    for i in range(rows):
        part = (i + 0.5) / rows
        print(f"  {100 * part:3.0f}%  {runs(reference, part):16}  {runs(drawn, part)}")


def pose_row(book, clip, frame, hide, reference, tall, play):
    """The pictures of one pose, each with its title."""
    draws = [d for d in book.clips[clip][1][frame] if (d.track or book.parts[d.part].name).removesuffix("_ink") not in hide]
    k = 3 * tall / book.frame_size[1] / book.texel_scale
    size = tuple(round(side * k * book.texel_scale) for side in book.frame_size)
    k = size[1] / book.frame_size[1]
    book.placement = "continuous"

    def paint(some):
        canvas = Image.new("RGBA", size)
        book._paint_draws(canvas, [replace(d, at=(d.at[0] * k, d.at[1] * k), scale=(d.scale[0] * k, d.scale[1] * k)) for d in some],
                          (book.feet[0] * k, book.feet[1] * k))
        return canvas

    whole = paint(draws)
    box = whole.getbbox()
    layers = Image.new("RGBA", size)
    names = sorted({(d.track or book.parts[d.part].name).removesuffix("_ink") for d in draws})
    for d in draws:
        name = d.track or book.parts[d.part].name
        # Far steps of hue, so that neighbours differ. The ink of a part is darker.
        hue = names.index(name.removesuffix("_ink")) * 0.381966 % 1
        colour = tuple(round(255 * c) for c in colorsys.hsv_to_rgb(hue, 0.65, 0.55 if name.endswith("_ink") else 1))
        layers.paste(colour + (255,), mask=paint([d]).getchannel("A"))
    cells = []
    if reference:
        figure = _cut_out(reference)
        figure = _fit(figure, figure.getbbox(), tall)
        cells.append(("reference", figure))
    drawn = _fit(whole, box, tall)
    if reference:
        print(f"{clip}:{frame}")
        widths(figure, drawn)
        cells.append(("red: missing, blue: extra", overlay(figure, drawn)))
    return cells + [(f"{clip}:{frame}", drawn), ("silhouette", _shape(drawn)), ("layers", _fit(layers, box, tall)), ("in play", _fit(whole, box, play))]


def review(actors, poses, hide, references, tall, play, out):
    font = ImageFont.load_default(size=14)
    rows = []
    for target, book in actors:
        for i, pose in enumerate(poses):
            clip, _, frame = pose.partition(":")
            if clip not in book.clips:
                raise ValueError(f"{target} has no part clip for {clip}")
            cells = pose_row(book, clip, int(frame or 0) % len(book.clips[clip][1]), hide, references[i] if i < len(references) else None, tall, play)
            rows.append([(f"{target}  {title}" if title.startswith(clip) else title, image) for title, image in cells])
    wide = [[max(image.width, round(font.getlength(title))) + 24 for title, image in row] for row in rows]
    sheet = Image.new("RGB", (max(map(sum, wide)), len(rows) * (tall + 34)), BACK)
    draw = ImageDraw.Draw(sheet)
    for y, (row, widths) in enumerate(zip(rows, wide)):
        x, top = 0, y * (tall + 34)
        for (title, image), width in zip(row, widths):
            draw.text((x + width / 2, top + 4), title, font=font, fill=TEXT, anchor="ma")
            sheet.paste(image, (x + (width - image.width) // 2, top + 26 + tall - image.height), image)
            x += width
    sheet.save(out)
    print(f"{out}: {len(rows)} poses, {sheet.width}x{sheet.height}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ids", nargs="*", help="character IDs or sprite targets")
    parser.add_argument("--smash", action="store_true", help="include the Smash roster")
    parser.add_argument("--clip", nargs="+", default=["idle"], help="clip names, or 'all' for every part clip")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--hide", nargs="+", default=[], metavar="LAYER", help="PNG: layers to leave out, for example the garment")
    parser.add_argument("--ref", nargs="+", default=[], metavar="FILE[@x,y,w,h]", help="PNG: the reference figure for each pose, in order")
    parser.add_argument("--tall", type=int, default=420, help="PNG: pixels from the feet to the top")
    parser.add_argument("--play", type=int, default=110, help="PNG: height of the small figure")
    args = parser.parse_args()
    ids = args.ids + (smash_roster() if args.smash else [])
    if not ids:
        parser.error("give a character ID, a sprite target or --smash")
    rows = catalog()
    bundles = json.loads((ART / "published.json").read_text())["bundles"]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    if args.out.suffix == ".png":
        targets = dict.fromkeys(rows[key][1] if key in rows else key for key in ids)
        books = [(target, published_book(target, bundles)) for target in targets]
        if missing := [target for target, book in books if book is None]:
            parser.error("no published parts: " + ", ".join(missing))
        try:
            review(books, args.clip, set(args.hide), args.ref, args.tall, args.play, args.out)
        except ValueError as error:
            parser.error(str(error))
        return
    actors = {}
    for key in ids:
        name, target = rows[key][:2] if key in rows else (key, key)
        if target not in actors:
            try:
                actors[target] = character(name, target, bundles, None if args.clip == ["all"] else args.clip)
            except ValueError as error:
                parser.error(str(error))
    template = Path(__file__).with_suffix(".html").read_text()
    data = json.dumps(list(actors.values()), separators=(",", ":")).replace("<", r"\u003c")
    args.out.write_text(template.replace("/* CAST_DATA */", data), encoding="utf-8")


if __name__ == "__main__":
    main()
