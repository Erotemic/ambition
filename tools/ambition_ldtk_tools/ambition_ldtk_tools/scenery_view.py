"""A room's saved scenery as the 2D view draws it, from a camera in the room.

    scripts/regen/scenery.sh view --room ROOM [--at X,Y] [--view-height 360] [--out PNG]

Each `SceneryCard` of the room's card file is drawn where the 2D view puts
it: from the eye of a view `--view-height` room units tall at the play plane
(`HeadOnEye`: a 22 degree field of view), each card scaled toward the view's
centre by `eye / (eye - depth)`, farthest first. A card's repeats, clip,
mirror, tint, opacity, haze and skirt are drawn; its light and the room's
backdrop are not. What no card covers is MAGENTA, so a gap or a cut edge
in the scenery is plain; the room's collision is drawn over it, outlined,
its props stand in it, and its features are boxes, so what the art does to
the play shows.

It needs no game build: it reads the card file and the published art. Use it
to judge a scenery change (`apply`) at the play camera before a capture, and
to look at what `audit` and `ledges` name.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

MAGENTA = (255, 0, 255, 255)
FOV_DEGREES = 22.0
#: Pixels per room unit of the picture.
PIXELS = 2.5


def eye_distance(view_height: float) -> float:
    return view_height / (2.0 * math.tan(math.radians(FOV_DEGREES) / 2))


def _card_patch(card: dict, read, rect, screen):
    """The visible part of `card` drawn at screen `rect` (x, y, w, h pixels)
    inside `screen` (w, h): `(image, (x, y))`, or None. Repeats, mirror,
    clip and skirt are drawn piece by piece from the frame, so a card far
    larger than the picture (a crown) costs only what shows; then tint,
    haze and opacity."""
    from PIL import Image

    f = card["fields"]
    frame = read(f["kind"], int(f.get("frame", 0)))
    if frame is None:
        return None
    x, y, w, h = rect
    skirt = float(f.get("skirt") or 0.0) / max(1e-6, card["size"][1]) if not f.get("clip") else 0.0
    # The visible window, in the card's normalized coordinates (v past 1 is skirt).
    u0, u1 = max(0.0, -x / w), min(1.0, (screen[0] - x) / w)
    v0, v1 = max(0.0, -y / h), min(1.0 + skirt, (screen[1] - y) / h)
    if u1 <= u0 or v1 <= v0:
        return None
    ox, oy = round(x + u0 * w), round(y + v0 * h)
    patch = Image.new("RGBA", (max(1, round((u1 - u0) * w)), max(1, round((v1 - v0) * h))))
    nx, ny = int(f.get("repeat_x", 1)), int(f.get("repeat_y", 1))
    cx0, cy0, cx1, cy1 = (float(v) for v in str(f["clip"]).split(",")) if f.get("clip") else (0.0, 0.0, 1.0, 1.0)
    fw, fh = frame.size
    flip = bool(f.get("flip_x"))

    def piece(a0, b0, a1, b1, source):
        """Draw card region [a0, a1] x [b0, b1] from frame `source` box."""
        a0, a1 = max(a0, u0), min(a1, u1)
        b0, b1 = max(b0, v0), min(b1, v1)
        if a1 <= a0 or b1 <= b0:
            return
        size = (max(1, round((a1 - a0) * w)), max(1, round((b1 - b0) * h)))
        sx0, sy0, sx1, sy1 = source(a0, b0, a1, b1)
        box = (min(max(sx0, 0.0), fw), min(max(sy0, 0.0), fh), min(max(sx1, 0.0), fw), min(max(sy1, 0.0), fh))
        if box[2] <= box[0] or box[3] <= box[1]:
            return
        image = frame.resize(size, Image.BILINEAR, box=box)
        if flip:
            image = image.transpose(Image.FLIP_LEFT_RIGHT)
        patch.alpha_composite(image, (round((a0 - u0) * w), round((b0 - v0) * h)))

    for i in range(nx):
        for j in range(ny):
            # A tile on the drawn (mirrored) card, and the frame box under it.
            ta0, tb0, ta1, tb1 = i / nx, j / ny, (i + 1) / nx, (j + 1) / ny

            def source(a0, b0, a1, b1, ta0=ta0, tb0=tb0):
                sa0, sa1 = (a0 - ta0) * nx, (a1 - ta0) * nx
                if flip:
                    sa0, sa1 = 1 - sa1, 1 - sa0
                return (sa0 * fw, (b0 - tb0) * ny * fh, sa1 * fw, (b1 - tb0) * ny * fh)

            piece(max(ta0, cx0), max(tb0, cy0), min(ta1, cx1), min(tb1, cy1), source)
    if skirt > 0:
        row = float(f.get("foot", 1.0)) * fh
        for i in range(nx):
            ta0, ta1 = i / nx, (i + 1) / nx

            def foot(a0, b0, a1, b1, ta0=ta0):
                sa0, sa1 = (a0 - ta0) * nx, (a1 - ta0) * nx
                if flip:
                    sa0, sa1 = 1 - sa1, 1 - sa0
                return (sa0 * fw, row - 0.01, sa1 * fw, row + 0.01)

            piece(ta0, float(f.get("foot", 1.0)), ta1, 1.0 + skirt, foot)
    tint = f.get("tint") or "#ffffff"
    tr, tg, tb = (int(tint[k:k + 2], 16) / 255 for k in (1, 3, 5))
    haze = float(f.get("haze") or 0.0)
    hc = f.get("haze_color") or "#000000"
    hr, hg, hb = (int(hc[k:k + 2], 16) for k in (1, 3, 5))
    opacity = float(f.get("opacity", 1.0))
    r, g, b, a = patch.split()
    r = r.point(lambda v: round(v * tr * (1 - haze) + hr * haze))
    g = g.point(lambda v: round(v * tg * (1 - haze) + hg * haze))
    b = b.point(lambda v: round(v * tb * (1 - haze) + hb * haze))
    a = a.point(lambda v: round(v * opacity))
    return Image.merge("RGBA", (r, g, b, a)), (ox, oy)


def frames(assets):
    """A reader of the published art, `(kind, frame) -> RGBA image` or None."""
    cache: dict = {}

    def read(kind: str, frame: int):
        if (kind, frame) not in cache:
            try:
                cache[(kind, frame)] = assets.read_target(kind, None, "props", "idle", frame).image.convert("RGBA")
            except Exception:
                cache[(kind, frame)] = None
        return cache[(kind, frame)]

    return read


def _props(level: dict) -> list[dict]:
    """The room's placed props as cards on the play plane, each at its
    sheet's aspect, fitted on the bottom of its box, as the game stands it."""
    out = []
    for layer in level.get("layerInstances") or []:
        for e in layer.get("entityInstances") or []:
            if e["__identifier"] == "Prop":
                f = {i["__identifier"]: i.get("__value") for i in e.get("fieldInstances") or []}
                out.append({"px": e["px"], "size": [e["width"], e["height"]], "_prop": True, "fields": {
                    "kind": f.get("kind"), "depth": float(f.get("scenery_depth") or 0.0)}})
    # The array holds the topmost first in no layer order: the big stand behind.
    return sorted(out, key=lambda c: -c["size"][0] * c["size"][1])


def render(cards: list[dict], level: dict | None, at: tuple[float, float], view_height: float, read, pixels: float = PIXELS, owners: list | None = None):
    """The picture of `cards` from a camera at room point `at`. `owners`
    receives an array of which card each pixel shows (its index in `cards`;
    -1 none, -2 the room's ground or a prop), and the picture then has no
    marks over it."""
    from PIL import Image, ImageDraw

    owner = None
    if owners is not None:
        import numpy as np

        owner = np.full((round(view_height * pixels), round(view_height * 16 / 9 * pixels)), -1)
        owners.append(owner)

    view_width = view_height * 16 / 9
    eye = eye_distance(view_height)
    width, height = round(view_width * pixels), round(view_height * pixels)
    left, top = at[0] - view_width / 2, at[1] - view_height / 2
    picture = Image.new("RGBA", (width, height), MAGENTA)
    if level is not None:
        cards = [*cards, *_props(level)]
    upright = [(i, c) for i, c in enumerate(cards) if c["fields"].get("plane", "xy") == "xy"]
    upright.sort(key=lambda item: (float(item[1]["fields"]["depth"]), int(item[1]["fields"].get("paint", 0)), item[0]))
    for index, card in upright:
        z = float(card["fields"]["depth"])
        if eye - z <= 1.0:
            continue
        scale = eye / (eye - z)
        (x, y), (w, h) = card["px"], card["size"]
        if card.get("_prop"):
            frame = read(card["fields"]["kind"], 0)
            if frame is None:
                continue
            # The art lands on the box, not the frame's empty margin.
            bx0, by0, bx1, by1 = frame.getchannel("A").point(lambda a: 255 if a > 16 else 0).getbbox() or (0, 0, *frame.size)
            fit = min(w / (bx1 - bx0), h / (by1 - by0))
            x, y = x + (w - (bx1 - bx0) * fit) / 2 - bx0 * fit, y + h - by1 * fit
            w, h = frame.width * fit, frame.height * fit
        sx, sy = at[0] + (x - at[0]) * scale, at[1] + (y - at[1]) * scale
        drawn = _card_patch(card, read, ((sx - left) * pixels, (sy - top) * pixels, w * scale * pixels, h * scale * pixels),
                            (width, height))
        if drawn is not None:
            image, (px, py) = drawn
            picture.alpha_composite(image, (max(0, px), max(0, py)), (max(0, -px), max(0, -py)))
            if owner is not None:
                shown = np.asarray(image.getchannel("A"))[max(0, -py):, max(0, -px):] >= 128
                seen = owner[max(0, py):max(0, py) + shown.shape[0], max(0, px):max(0, px) + shown.shape[1]]
                seen[shown[:seen.shape[0], :seen.shape[1]]] = -2 if card.get("_prop") else index
    if owner is not None and level is not None:
        layer = next(li for li in level["layerInstances"] if li["__identifier"] == "Collision")
        g, cw = layer["__gridSize"], layer["__cWid"]
        # The room's ground hides what is behind the play, not what is before it.
        front = np.array([float(c["fields"].get("depth") or 0.0) > 0 for c in cards] + [False] * 2)[owner]
        seen = owner.copy()
        for i, value in enumerate(layer["intGridCsv"]):
            if value == 1:
                x0, y0 = ((i % cw) * g - left) * pixels, ((i // cw) * g - top) * pixels
                owner[max(0, round(y0)):max(0, round(y0 + g * pixels)), max(0, round(x0)):max(0, round(x0 + g * pixels))] = -2
        owner[front] = seen[front]
    elif level is not None:
        draw = ImageDraw.Draw(picture, "RGBA")
        for layer in level.get("layerInstances") or []:
            if layer["__type"] == "IntGrid" and layer["__identifier"] == "Collision":
                g, cw, csv = layer["__gridSize"], layer["__cWid"], layer["intGridCsv"]
                for i, value in enumerate(csv):
                    if value:
                        cx, cy = (i % cw) * g, (i // cw) * g
                        box = [(cx - left) * pixels, (cy - top) * pixels, (cx + g - left) * pixels, (cy + g - top) * pixels]
                        colour = {1: (20, 20, 20, 110), 2: (40, 120, 255, 120), 5: (255, 40, 40, 160)}.get(value, (90, 90, 90, 110))
                        draw.rectangle(box, fill=colour)
            for e in layer.get("entityInstances") or []:
                if e["__identifier"] in ("CameraZone", "DebugLabel", "Prop", "SceneryCard"):
                    continue
                (ex, ey), ew, eh = e["px"], e["width"], e["height"]
                draw.rectangle([(ex - left) * pixels, (ey - top) * pixels, (ex + ew - left) * pixels, (ey + eh - top) * pixels],
                               outline=(255, 255, 0, 230), width=2)
    return picture


def doors(world: Path, rooms, out: Path, assets) -> int:
    """Show the wall alone and with props. The game supplies the door skin."""
    from PIL import Image, ImageDraw
    from .ldtk.io import load_project
    from .ldtk.scenery_file import read as read_cards

    levels = {level["identifier"]: level for level in load_project(world)["levels"]}
    missing = set(rooms or []) - levels.keys()
    if missing:
        raise SystemExit(f"No room {sorted(missing)} in {world.name}")
    saved = read_cards(world)
    read = frames(assets)
    count = 0
    out.mkdir(parents=True, exist_ok=True)
    for room in rooms or levels:
        level = levels[room]
        cards = saved.get(room, [])
        for layer in level.get("layerInstances") or []:
            for zone in layer.get("entityInstances") or []:
                if zone["__identifier"] != "LoadingZone":
                    continue
                fields = {f["__identifier"]: f.get("__value") for f in zone["fieldInstances"]}
                if fields.get("activation") != "Door":
                    continue
                x, y = zone["px"]
                w, h = zone["width"], zone["height"]
                centre = x + w / 2, y + h / 2
                height = max(2 * h, w * 1.5, 160)
                scale = 288 / height
                sheet = Image.new("RGB", (1024, 324), "#191725")
                draw = ImageDraw.Draw(sheet)
                for offset, title, layers in [(0, "Wall", cards), (512, "Wall and props", cards + _props(level))]:
                    image = render(layers, None, centre, height, read, pixels=scale)
                    sheet.paste(image, (offset, 36))
                    draw.text((offset + 8, 4), title, fill="white")
                # Mark the trigger. The door skin can have a different width.
                dx, dy = w * scale / 2, h * scale / 2
                draw.rectangle((768-dx, 180-dy, 768+dx, 180+dy), outline="yellow", width=2)
                mode = fields.get("presentation") or "Default"
                label = f"{room} / {fields.get('id')}   {mode}   {fields.get('door_skin') or ''}"
                draw.text((8, 19), label, fill="#ffdc88")
                path = out / f"{world.stem}-{room}-{zone['iid']}.png"
                sheet.save(path)
                print(f"{label} -> {path}")
                count += 1
    print(f"{count} door views")
    return 0


def main(room: str, world: Path, level: dict | None, at, view_height: float, out: Path, assets) -> Path:
    from ambition_ldtk_tools.ldtk.scenery_file import read as read_cards

    cards = read_cards(world).get(room) or []
    read = frames(assets)
    if at is None:
        at = (level["pxWid"] / 2, level["pxHei"] / 2) if level else (0.0, 0.0)
    bare = render(cards, None, at, view_height, read)
    holes = hole_share(bare, level, at, view_height)
    picture = render(cards, level, at, view_height, read)
    out.parent.mkdir(parents=True, exist_ok=True)
    picture.convert("RGB").save(out)
    print(f"{room}: {len(cards)} cards from ({at[0]:.0f}, {at[1]:.0f}), a view {view_height:.0f} tall;"
          f" {holes:.1%} of the room's open view has no card -> {out}")
    return out


def hole_share(picture, level, at, view_height) -> float:
    """The share of the view's open cells (inside the room, not collision)
    that no card covers: where the backdrop shows through the scenery."""
    if level is None:
        return 0.0
    view_width = view_height * 16 / 9
    left, top = at[0] - view_width / 2, at[1] - view_height / 2
    layer = next(li for li in level["layerInstances"] if li["__identifier"] == "Collision")
    g, cw, csv = layer["__gridSize"], layer["__cWid"], layer["intGridCsv"]
    pixels = picture.load()
    seen = bare = 0
    for i, value in enumerate(csv):
        if value:
            continue
        cx, cy = (i % cw) * g + g / 2, (i // cw) * g + g / 2
        x, y = round((cx - left) * PIXELS), round((cy - top) * PIXELS)
        if 0 <= x < picture.width and 0 <= y < picture.height:
            seen += 1
            bare += pixels[x, y][:3] == MAGENTA[:3]
    return bare / seen if seen else 0.0
