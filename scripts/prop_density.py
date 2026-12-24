#!/usr/bin/env python3
"""Compare published prop textures with LDtk placements at a specified camera size."""

import argparse
from collections import Counter
import csv
from fnmatch import fnmatch
from functools import lru_cache
import json
import math
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools/ambition_sprite2d_renderer"))
sys.path.insert(0, str(ROOT / "scripts/lib"))
from content_tables import prop_sheets_text
from ambition_sprite2d_renderer import content_library
from ambition_sprite2d_renderer.core.equivalence import parse_ron
from ambition_sprite2d_renderer.density_audit import TIERS, sheet_header
from ambition_sprite2d_renderer.publication_store import Store


#: The vertical field of view of the game's perspective camera, in degrees.
FOV = 22.0


def lens(depth, view_height):
    """The scale of a card ``depth`` units before (+) or behind (-) the walk."""
    eye = view_height / (2 * math.tan(math.radians(FOV) / 2))
    return eye / max(eye - depth, 1)


def placements(worlds, room, near=0, view_height=360):
    """Read the placement boxes and the size of one repeat as the camera shows it.

    ``near`` admits the cards at most this far before or behind the walk."""
    for path in sorted(worlds.glob("*.ldtk")):
        for level in json.loads(path.read_text())["levels"]:
            name = level["identifier"]
            if room and not fnmatch(name, room):
                continue
            for layer in level["layerInstances"] or []:
                for entity in layer["entityInstances"]:
                    if entity["__identifier"] == "Prop":
                        fields = {r["__identifier"]: r["__value"] for r in entity["fieldInstances"]}
                        yield name, fields, entity["width"], entity["height"], fields.get("draw") or "Decoration"
    for path in sorted(worlds.glob("*.scenery.json")):
        for name, cards in json.loads(path.read_text())["rooms"].items():
            if room and not fnmatch(name, room):
                continue
            for card in cards:
                fields = card["fields"]
                depth = float(fields.get("depth") or 0)
                if abs(depth) > near or fields.get("plane", "xy") != "xy":
                    continue
                width, height = card["size"]
                if fields.get("box"):
                    width, height = map(float, fields["box"].split(",")[2:])
                scale = lens(depth, view_height)
                yield name, fields, scale * width / fields.get("repeat_x", 1), scale * height / fields.get("repeat_y", 1), "Card"


def density(sheet, width, height, draw, tuning):
    """Use the idle body fit for decorations and the frame for box fills."""
    if not sheet or sheet.get("drawn_from_parts"):
        return None
    fw, fh = sheet["frame_width"], sheet["frame_height"]
    if draw != "Decoration" or tuning.get("repeat_width"):
        if draw != "Card":
            width = tuning.get("repeat_width") or width
        return min(fw / width, fh / height)
    body = sheet.get("body_metrics") or {}
    if parts := body.get("body_pixel_parts"):
        def span(axis, side):
            return max(p[axis] + p[side] for p in parts) - min(p[axis] for p in parts)
        return max(span("x", "w") / width, span("y", "h") / height)
    idle = body.get("animations", {}).get("idle", {})
    box = (idle.get("hurtbox") or {}).get("bbox") or body.get("body_pixel_bbox")
    if box:
        return max(box["w"] / width, box["h"] / height)
    return fh / (max(width, height, 8) * tuning.get("scale", 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--room", help="LDtk room identifier or pattern (hobford_*). The default selects all rooms.")
    parser.add_argument("--tier", choices=TIERS, default="half")
    parser.add_argument("--screen-height", type=float, default=720, help="View height in pixels")
    parser.add_argument("--view-height", type=float, default=360, help="Visible height in world units")
    parser.add_argument("--near", type=float, default=0,
                        help="Include the scenery cards at most this many units before or behind the walk")
    parser.add_argument("--csv", type=Path, help="Write all placements to this file")
    args = parser.parse_args()
    if args.screen_height <= 0 or args.view_height <= 0:
        parser.error("Both heights must be positive.")
    required = args.screen_height / args.view_height
    root = content_library.publication_root()
    worlds = ROOT / "game/ambition_map_assets/ambition_content/worlds"
    if not worlds.is_dir():
        parser.error("Initialize the game/ambition_map_assets submodule first.")
    files = Store(root).selected(verify_identity=False)["files"]
    catalog = parse_ron(prop_sheets_text(ROOT / "game/ambition_content/assets/data/prop_sheets.ron"))

    @lru_cache(None)
    def read(tier, target):
        entry = files.get(f"sprites/{tier}/{target}_spritesheet.ron")
        if entry:
            return sheet_header((root / entry["path"]).read_text())

    rows = []
    for room, fields, w, h, draw in placements(worlds, args.room, args.near, args.view_height):
        kind = fields["kind"]
        tuning = catalog.get(kind, {})
        target = tuning.get("sheet") or kind
        full = density(read("full", target), w, h, draw, tuning)
        actual = density(read(args.tier, target), w, h, draw, tuning)
        if not actual or not full:
            status = "unmeasured"
        elif actual >= required * .99:
            status = "ok"
        elif full >= required * .99:
            status = "tier"
        else:
            status = "source"
        rows.append(dict(room=room, kind=kind, sheet=target, placement=fields.get("id") or fields.get("name"),
                         draw=draw, backdrop=bool(tuning.get("backdrop")), width=w, height=h,
                         depth=fields.get("depth") or 0, tier=args.tier, required=round(required, 4), full_density=round(full, 4) if full else None,
                         tier_density=round(actual, 4) if actual else None,
                         magnification=round(required / actual, 3) if actual else None, status=status))
    if not rows:
        parser.error("No prop placements matched.")
    rows.sort(key=lambda r: (r["backdrop"], -(r["magnification"] or 0)))
    if all(row["status"] == "unmeasured" for row in rows):
        print("No measurable sheets. Check the published sprite targets and tier.", file=sys.stderr)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=rows[0])
            writer.writeheader()
            writer.writerows(rows)
    print(f"{args.tier} at {required:.3f} pixels per unit, {len(rows)} placements", dict(Counter(r["status"] for r in rows)))
    seen = set()
    for r in rows:
        if r["sheet"] not in seen and r["magnification"] and len(seen) < 20:
            seen.add(r["sheet"])
            print(f'{r["magnification"]:6.2f}x {r["status"]:7} {r["room"]} {r["kind"]}')


if __name__ == "__main__":
    main()
