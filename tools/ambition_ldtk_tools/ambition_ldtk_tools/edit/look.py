"""What a look (a prop sheet, a platform visual) is, for placing it.

    asset describe LOOK [--json]
    asset describe --find TEXT          # looks whose name contains TEXT

Read-only. A look is a name an entity field draws: Prop `kind`, the `look` of
a hazard, wall or breakable, a MovingPlatform's `visual`. It answers from
the authoritative data and copies none of it:

- registered? `data/prop_sheets/` (prop and `look` fields) and
  `data/platform_looks.ron` (MovingPlatform `visual`), with the row's settings;
- published? the accepted art publication (`published.json`, git-ignored, so a
  repository search does not see it) and its full-tier sheet: frame size, body
  box, rows and frame counts, and named anchors (frame pixels, first frame);
- the box a district generator gives it (`district_scenery.body_box`: the
  sheet's body box, at the density of its `unit` anchor, or at 2 sheet pixels
  per world unit);
- where it is placed now: each world's entities that name it, with their boxes.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from functools import lru_cache
from pathlib import Path

from ambition_ldtk_tools.ldtk.paths import _repo_root, default_content_assets_dir, prop_sheets_text

REGISTRIES = {
    "prop_sheets": "Prop kind, and the look field of hazards, walls and breakables",
    "platform_looks": "MovingPlatform visual",
}


def publication_dir() -> Path:
    return _repo_root() / "game" / "ambition_content_library" / "generated" / "art_publication"


@lru_cache(maxsize=1)
def _published_files() -> dict:
    path = publication_dir() / "published.json"
    return json.loads(path.read_text())["files"] if path.exists() else {}


def published_sheet(look: str, tier: str = "full") -> Path | None:
    """The accepted publication's sheet RON of `look`, or None."""
    entry = _published_files().get(f"sprites/{tier}/{look}_spritesheet.ron")
    return publication_dir() / entry["path"] if entry else None


def sheet_facts(path: Path) -> dict:
    """Frame size, body box, rows and first-frame anchors of a sheet RON."""
    text = path.read_text()
    frame = re.search(r"frame_width: (\d+),\s*frame_height: (\d+)", text)
    bbox = re.search(r"body_pixel_bbox: Some\(\(x: (\d+), y: (\d+), w: (\d+), h: (\d+)\)\)", text)
    rows, anchors = [], {}
    for block in re.split(r"\n    \(\n        animation: ", text)[1:]:
        name = block.split('"')[1]
        count = re.search(r"frame_count: (\d+)", block)
        rows.append((name, int(count.group(1)) if count else None))
        first = re.search(r"anchors: \{(.*?)\}", block)
        if first:
            for key, x, y in re.findall(r'"([^"]+)": \(x: ([-\d.]+), y: ([-\d.]+)\)', first.group(1)):
                anchors.setdefault(key, (float(x), float(y)))
    return {
        "frame": [int(frame.group(1)), int(frame.group(2))] if frame else None,
        "body_bbox": [int(v) for v in bbox.groups()] if bbox else None,
        "rows": rows,
        "anchors": anchors,
    }


def pixels_per_unit(look: str) -> float | None:
    """The full-tier sheet pixels per room unit, or None if the sheet does not say.

    A district prop publishes it as its `unit` anchor."""
    sheet = published_sheet(look)
    unit = sheet_facts(sheet)["anchors"].get("unit") if sheet else None
    return unit[0] if unit else None


def body_box(look: str) -> tuple[int, int, int, int]:
    """The body box of `look`'s published sheet in frame pixels (x, y, w, h)."""
    sheet = published_sheet(look)
    if sheet is None:
        raise SystemExit(f"{look}: not in the accepted art publication; publish the sprite first (scripts/regen/sprites.sh --target ...)")
    bbox = sheet_facts(sheet)["body_bbox"]
    if not bbox:
        raise SystemExit(f"{look}: no body_pixel_bbox in its published RON; publish the sprite first")
    return tuple(bbox)


@lru_cache(maxsize=None)
def _registry_rows(name: str) -> dict[str, str]:
    path = default_content_assets_dir() / "data" / f"{name}.ron"
    if name == "prop_sheets":
        text = prop_sheets_text()
    elif path.exists():
        text = path.read_text()
    else:
        return {}
    return {m.group(1): m.group(2).strip() for m in re.finditer(r'^\s*"([^"]+)":\s*(\(.*?\)),?\s*$', text, re.M)}


def describe_look(look: str) -> dict:
    registered = {name: rows[look] for name in REGISTRIES if look in (rows := _registry_rows(name))}
    sheet = published_sheet(look)
    facts = sheet_facts(sheet) if sheet else {}
    return {"look": look, "registered": registered, "published": sheet is not None, **facts}


def placements(look: str) -> list[dict]:
    """Each entity in any world whose field names `look`."""
    from ambition_ldtk_tools.ldtk.locate import display, world_files

    needle = f'"{look}"'
    out = []
    for world in world_files():
        text = world.read_text()
        if needle not in text:
            continue
        for level in json.loads(text).get("levels", []):
            for layer in level.get("layerInstances") or []:
                for e in layer.get("entityInstances") or []:
                    for f in e.get("fieldInstances") or []:
                        if f.get("__value") == look:
                            out.append({
                                "world": display(world), "level": level["identifier"], "iid": e["iid"],
                                "identifier": e["__identifier"], "field": f["__identifier"],
                                "px": e.get("px"), "size": [e.get("width"), e.get("height")],
                            })
    return out


def find(text: str) -> list[str]:
    names = set()
    for name in REGISTRIES:
        names |= {k for k in _registry_rows(name) if text in k}
    names |= {m.group(1) for k in _published_files() if (m := re.match(r"sprites/full/(.+)_spritesheet\.ron$", k)) and text in m.group(1)}
    return sorted(names)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        prog="ambition_ldtk_tools asset describe", description=__doc__.split("\n\n")[0],
        epilog=__doc__.split("\n\n", 1)[1], formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    ap.add_argument("look", nargs="?")
    ap.add_argument("--find", metavar="TEXT", help="list looks whose name contains TEXT")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(sys.argv[1:] if argv is None else argv)
    if args.find:
        for name in find(args.find):
            info = describe_look(name)
            reg = ",".join(info["registered"]) or "unregistered"
            print(f"{name}  [{reg}; {'published' if info['published'] else 'not published'}]")
        return 0
    if not args.look:
        ap.error("name a look, or --find TEXT")
    info = describe_look(args.look)
    info["placed"] = placements(args.look)
    if args.json:
        print(json.dumps(info, indent=1))
        return 0
    print(args.look)
    if info["registered"]:
        for name, row in info["registered"].items():
            print(f"  registered  {name}.ron {row}  -> {REGISTRIES[name]}")
    else:
        near = find(args.look.split("_")[0])[:8]
        print("  registered  no (not in data/prop_sheets/ or platform_looks.ron; an entity naming it draws nothing)"
              + (f"; similar: {', '.join(near)}" if near else ""))
    if not info["published"]:
        print("  published   no (publish the sprite: scripts/regen/sprites.sh --target ...)")
    else:
        w, h = info["frame"] or ("?", "?")
        print(f"  published   yes; frame {w}x{h}")
        if info["body_bbox"]:
            x, y, bw, bh = info["body_bbox"]
            print(f"  body box    x={x} y={y} {bw}x{bh} (frame px); a district generator places it {bw / 2:g}x{bh / 2:g}")
        print("  rows        " + ", ".join(f"{name} x{count}" for name, count in info["rows"]))
        if info["anchors"]:
            print("  anchors     " + ", ".join(f"{k}=({x:g},{y:g})" for k, (x, y) in info["anchors"].items()) + " (frame px, first frame)")
    for p in info["placed"][:12]:
        print(f"  placed      {p['level']} {p['identifier']}.{p['field']} {p['iid']} px={p['px']} {p['size'][0]}x{p['size'][1]}")
    if len(info["placed"]) > 12:
        print(f"  placed      ... {len(info['placed']) - 12} more")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
