#!/usr/bin/env python3
"""Make an offline exploded view of the parts of published characters.

Use it to examine clothing layers, covered shapes, pivots and joints.
The guide is docs/tools/generated-visual-tools.md.

    python scripts/dev/cast_parts.py npc_eve npc_bob --clip idle walk --out /tmp/parts.html
"""
import argparse
import base64
import io
import json
from pathlib import Path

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


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ids", nargs="*", help="character IDs or sprite targets")
    parser.add_argument("--smash", action="store_true", help="include the Smash roster")
    parser.add_argument("--clip", nargs="+", default=["idle"], help="clip names, or 'all' for every part clip")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    ids = args.ids + (smash_roster() if args.smash else [])
    if not ids:
        parser.error("give a character ID, a sprite target or --smash")
    rows = catalog()
    bundles = json.loads((ART / "published.json").read_text())["bundles"]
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
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(template.replace("/* CAST_DATA */", data), encoding="utf-8")


if __name__ == "__main__":
    main()
