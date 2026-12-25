"""Pictures that let the LDtk editor show what a room looks like.

    editor_pictures rooms    [--world W] [--room R]   draw each room's look; LDtk shows it under the room
    editor_pictures entities [--world W]              an icon per entity kind, the art of each placed character, prop and chest

`rooms` draws a room's backdrop (its parallax theme flattened, or its scenery
backdrop's sky) and its scenery cards, through one camera at the room's centre
that sees the whole room, and sets the level's background image to it. The
picture is a preview: editing it changes nothing, and parallax is right only
for that one camera. Cards in front of the play plane are left out: they
would cover the room.

`entities` draws an atlas of entity pictures (see `entity_pictures`).

Everything drawn goes to `ambition_content/editor_art/` in the map repository
(not tracked: run this again after art or cards change). The worlds name it as
`../editor_art/...`, which resolves from the map repository's worlds and from
`game/ambition_content/assets/worlds/` (its `editor_art` links to the same
directory). Run through `scripts/regen/editor_pictures.sh`, which supplies the
sprite renderer's interpreter for published frames.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

from . import room_model
from .ldtk import io, scenery_file
from .ldtk.transaction import Observed
from .ldtk.paths import default_worlds_dir

REPO = Path(__file__).resolve().parents[3]
#: The map repository's editor art, beside its `worlds/`.
ART_DIR_NAME = "editor_art"
#: Room picture pixels per room unit: enough to read a room, small enough that
#: six hundred rooms stay a few hundred megabytes.
SCALE = 0.3
MAX_SIDE = 4096
LENS_DEGREES = 22.0
#: A card this far in front of the play plane is left out of a room picture.
FOREGROUND = 1.0


def art_dir(worlds: Path) -> Path:
    return worlds.resolve().parent / ART_DIR_NAME


def _editor_modules():
    editor = REPO / "tools" / "ambition_editor"
    if str(editor) not in sys.path:
        sys.path.insert(0, str(editor))
    from asset_index import scene_authoring, scene_preview

    return scene_authoring, scene_preview


class Backdrops:
    """The flat backdrop picture of a room: its parallax theme's `_flat`
    layer, or its scenery backdrop's base sky, as published."""

    def __init__(self):
        sys.path.insert(0, str(REPO / "scripts"))
        from lib.art_publication import files

        library = REPO / "game" / "ambition_content_library" / "library.json"
        self.files = files(library)
        self.loose = library.parent / "generated" / "runtime" / "full" / "backgrounds" / "parallax_layers" / "full"
        recipes = REPO / "game" / "ambition_content_library" / "authored" / "runtime" / "data" / "scenery_backdrops.json"
        self.recipes = json.loads(recipes.read_text())["backdrops"] if recipes.is_file() else {}
        self._cache: dict[Path, object] = {}

    def _layer(self, name: str) -> Path | None:
        published = self.files.get(f"backgrounds/parallax_layers/full/{name}.png")
        if published is not None and Path(published).is_file():
            return Path(published)
        loose = self.loose / f"{name}.png"
        return loose if loose.is_file() else None

    def path(self, fields: dict) -> Path | None:
        backdrop = fields.get("backdrop")
        if backdrop and backdrop in self.recipes:
            base = self.recipes[backdrop].get("base")
            if base:
                return self._layer(f"{base}_sky") or self._layer(f"{base}_flat")
        theme = fields.get("parallax_theme")
        return (self._layer(f"{theme}_flat") or self._layer(f"{theme}_sky")) if theme else None

    def image(self, path: Path):
        from PIL import Image

        if path not in self._cache:
            with Image.open(path) as image:
                self._cache[path] = image.convert("RGBA")
        return self._cache[path]


def _cover(image, size):
    """`image` scaled to cover `size`, centred."""
    from PIL import Image

    scale = max(size[0] / image.width, size[1] / image.height)
    scaled = image.resize((max(1, round(image.width * scale)), max(1, round(image.height * scale))), Image.LANCZOS)
    left, top = (scaled.width - size[0]) // 2, (scaled.height - size[1]) // 2
    return scaled.crop((left, top, left + size[0], top + size[1]))


def _card_image(frame_image, fields):
    """The card's frame as the game draws it: repeated, mirrored, clipped,
    tinted, hazed and faded."""
    from PIL import Image, ImageChops, ImageColor

    image = frame_image.convert("RGBA")
    nx, ny = max(1, int(fields.get("repeat_x") or 1)), max(1, int(fields.get("repeat_y") or 1))
    if (nx, ny) != (1, 1):
        tiled = Image.new("RGBA", (image.width * nx, image.height * ny))
        for iy in range(ny):
            for ix in range(nx):
                tiled.paste(image, (ix * image.width, iy * image.height))
        image = tiled
    if fields.get("flip_x"):
        image = image.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    if fields.get("clip"):
        x0, y0, x1, y1 = (float(v) for v in str(fields["clip"]).split(","))
        box = (round(x0 * image.width), round(y0 * image.height), round(x1 * image.width), round(y1 * image.height))
        clipped = Image.new("RGBA", image.size)
        clipped.paste(image.crop(box), box[:2])
        image = clipped
    alpha = image.getchannel("A")
    rgb = image.convert("RGB")
    tint = fields.get("tint")
    if tint and str(tint).lower() != "#ffffff":
        rgb = ImageChops.multiply(rgb, Image.new("RGB", image.size, ImageColor.getrgb(tint)))
    haze = float(fields.get("haze") or 0)
    if haze > 0 and fields.get("haze_color"):
        rgb = Image.blend(rgb, Image.new("RGB", image.size, ImageColor.getrgb(fields["haze_color"])), min(1.0, haze))
    opacity = float(fields["opacity"]) if fields.get("opacity") is not None else 1.0
    if opacity < 1:
        alpha = alpha.point(lambda a: round(a * opacity))
    image = rgb.convert("RGBA")
    image.putalpha(alpha)
    return image


def _corners(px, size, fields):
    """A card's world corners (x right, y up, z toward the camera), as the
    Scene Composer room view places them."""
    x, y = px
    w, h = size
    if fields.get("box"):
        x, y, w, h = (float(v) for v in str(fields["box"]).split(","))
    depth = float(fields.get("depth") or 0)
    plane = fields.get("plane") or "xy"

    def point(u, v):
        if plane == "xz":
            return [x + u * w, -y, depth - (1 - v) * h]
        if plane == "zy":
            return [x, -(y + v * h), depth + u * w]
        return [x + u * w, -(y + v * h), depth]

    return [point(0, 0), point(1, 0), point(1, 1), point(0, 1)], depth


def room_picture(level: dict, backdrops: Backdrops, frames, skipped: list):
    """The room's look, or None when it has neither backdrop nor cards."""
    import numpy as np
    from PIL import Image

    _, scene_preview = _editor_modules()
    W, H = level["pxWid"], level["pxHei"]
    scale = min(SCALE, MAX_SIDE / W, MAX_SIDE / H)
    size = (max(1, round(W * scale)), max(1, round(H * scale)))
    fields = {f["__identifier"]: f.get("__value") for f in level.get("fieldInstances") or []}
    cards = [e for li in level.get("layerInstances") or [] for e in li.get("entityInstances") or []
             if e.get("__identifier") == "SceneryCard"]
    backdrop = backdrops.path(fields)
    if backdrop is None and not cards:
        return None
    canvas = (_cover(backdrops.image(backdrop), size) if backdrop is not None
              else Image.new("RGBA", size, level.get("__bgColor") or "#2b2f36"))
    # One camera at the room's centre whose view at the play plane is the
    # whole room.
    camera = scene_preview.Camera(target=(W / 2, -H / 2), view_height=float(H), fov=LENS_DEGREES)
    placed = []
    for order, e in enumerate(cards):
        f = {fi["__identifier"]: fi.get("__value") for fi in e.get("fieldInstances") or []}
        corners, depth = _corners(e["px"], (e.get("width", 0), e.get("height", 0)), f)
        if depth > FOREGROUND:
            continue
        mean_z = sum(c[2] for c in corners) / 4
        placed.append((mean_z, int(f.get("paint") or 0), order, corners, f))
    for _, _, _, corners, f in sorted(placed, key=lambda item: item[:3]):
        try:
            frame = frames(f["kind"], int(f.get("frame") or 0))
        except (ValueError, KeyError, OSError) as error:
            skipped.append(f"{f.get('id')}: {error}")
            continue
        image = _card_image(frame, f)
        try:
            quad, _ = camera.project(corners, size)
        except ValueError:
            continue
        warped = scene_preview._warp(image, np.asarray(quad, dtype=float), size)
        if warped:
            (x, y), patch = warped
            canvas.alpha_composite(patch.convert("RGBA"), (x, y))
    return canvas.convert("RGB")


class Frames:
    """Published idle frames of scenery targets, one load per target."""

    def __init__(self):
        scene_authoring, scene_preview = _editor_modules()
        self._assets = scene_preview.Assets(REPO, scene_authoring.scenes_dir(REPO), "published")

    def __call__(self, target: str, frame: int):
        return self._assets.read_target(target, None, "props", "idle", frame).image

    def frame(self, target: str, category: str):
        """The first frame of the target's resting row, as published."""
        error = None
        for row in ("idle", "rest", "stand", "default", "neutral", "closed"):
            try:
                return self._assets.read_target(target, None, category, row, 0).image
            except ValueError as missing:
                error = missing
                if "no selected publication" in str(missing):
                    break
        raise error or ValueError(f"{target}: no resting row")


def set_background(level: dict, rel_path: str | None) -> bool:
    """Point the level's LDtk background at `rel_path`, covering the room."""
    wanted = {"bgRelPath": rel_path, "bgPos": "Cover" if rel_path else None, "bgPivotX": 0.5, "bgPivotY": 0.5}
    if all(level.get(key) == value for key, value in wanted.items()):
        return False
    level.update(wanted)
    level["__bgPos"] = None
    return True


def rooms(worlds: Path, only_worlds: list[str], only_rooms: list[str]) -> int:
    backdrops = Backdrops()
    frames = Frames()
    out_root = art_dir(worlds) / "rooms"
    drawn = 0
    for path in sorted(worlds.glob("*.ldtk")):
        if only_worlds and path.stem not in only_worlds:
            continue
        observed = Observed([path, scenery_file.path_for(path)])
        project = room_model.editable(path)  # this pass writes each room's picture path
        changed = False
        for level in project.get("levels") or []:
            if only_rooms and level["identifier"] not in only_rooms:
                continue
            skipped: list[str] = []
            picture = room_picture(level, backdrops, frames, skipped)
            rel = None
            if picture is not None:
                target = out_root / path.stem / f"{level['identifier']}.png"
                target.parent.mkdir(parents=True, exist_ok=True)
                picture.save(target, optimize=True)
                rel = f"../{ART_DIR_NAME}/rooms/{path.stem}/{level['identifier']}.png"
                drawn += 1
            changed |= set_background(level, rel)
            if skipped:
                print(f"  {path.stem}/{level['identifier']}: {len(skipped)} cards without art, e.g. {skipped[0]}")
        if changed:
            with observed.writing():
                io.write_project(path, project)
            print(f"{path.name}: room pictures set")
    print(f"{drawn} room pictures in {out_root}")
    return 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(prog="editor_pictures", description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("rooms", "entities"):
        sp = sub.add_parser(name)
        sp.add_argument("--world", action="append", default=[], help="limit to this world (its stem; repeat)")
        if name == "rooms":
            sp.add_argument("--room", action="append", default=[], help="limit to this room (repeat)")
    args = parser.parse_args(argv)
    worlds = default_worlds_dir()
    if args.action == "rooms":
        return rooms(worlds, args.world, args.room)
    from .entity_pictures import entities

    return entities(worlds, args.world)


if __name__ == "__main__":
    raise SystemExit(main())
