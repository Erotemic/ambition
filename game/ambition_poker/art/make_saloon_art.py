"""Draw the saloon table's art: card faces and back, chips, the table, the
room behind it and the dealer button.

Every image is drawn here from shapes and two OFL fonts in ../assets/fonts,
so the art has no source but this file. Run it with the sprite renderer's
environment (Pillow and NumPy):

    tools/ambition_sprite2d_renderer/.venv/bin/python game/ambition_poker/art/make_saloon_art.py

It writes ../assets/saloon/*.png. The sizes it draws at are the sizes
`ambition_poker::skin` expects; change both together.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
FONTS = HERE.parent / "assets" / "fonts"
OUT = HERE.parent / "assets" / "saloon"

RYE = str(FONTS / "Rye-Regular.ttf")
ABRIL = str(FONTS / "AbrilFatface-Regular.ttf")

# Supersampling for shapes drawn with PIL's aliased primitives.
SS = 4

INK_RED = (163, 36, 28)
INK_BLACK = (30, 24, 20)
PAPER = (246, 238, 216)
PAPER_DARK = (236, 222, 190)
GOLD = (201, 154, 58)
GOLD_LIGHT = (240, 205, 120)
OXBLOOD = (112, 28, 24)

# Card cells: twice the table's card size (125 by 175 canvas units).
CARD_W, CARD_H = 250, 350
ATLAS_GAP = 4

SUITS = ["clubs", "diamonds", "hearts", "spades"]  # the atlas row order
RANKS = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"]


# --------------------------------------------------------------------------
# helpers


def rng(seed: int) -> np.random.Generator:
    return np.random.default_rng(seed)


def font(path: str, size: float) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(path, int(round(size)))


def downsample(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    # Premultiply so transparent edges do not pull in black.
    a = np.asarray(img).astype(np.float32) / 255.0
    rgb = a[..., :3] * a[..., 3:4]
    pre = np.concatenate([rgb, a[..., 3:4]], axis=-1)
    im = Image.fromarray((pre * 255).round().astype(np.uint8), "RGBA").resize(size, Image.LANCZOS)
    b = np.asarray(im).astype(np.float32) / 255.0
    alpha = b[..., 3:4]
    out_rgb = np.where(alpha > 1e-4, b[..., :3] / np.maximum(alpha, 1e-4), 0.0)
    out = np.concatenate([np.clip(out_rgb, 0, 1), alpha], axis=-1)
    return Image.fromarray((out * 255).round().astype(np.uint8), "RGBA")


def rgba(c, a: int = 255) -> tuple[int, int, int, int]:
    return (c[0], c[1], c[2], a)


def mix(a, b, t: float):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def noise(w: int, h: int, seed: int, scale: float = 1.0) -> np.ndarray:
    """Smooth value noise in -1..1, blurred white noise at `scale` pixels."""
    r = rng(seed)
    small = (max(2, int(w / scale)), max(2, int(h / scale)))
    base = Image.fromarray(((r.random((small[1], small[0])) * 255)).astype(np.uint8), "L")
    big = base.resize((w, h), Image.BICUBIC)
    return np.asarray(big).astype(np.float32) / 127.5 - 1.0


def apply_alpha_mask(img: Image.Image, mask: Image.Image) -> Image.Image:
    out = img.copy()
    out.putalpha(ImageChops.multiply(img.getchannel("A"), mask))
    return out


# --------------------------------------------------------------------------
# suit shapes: polygons in a unit box, x and y in -1..1, y down


def heart_poly(n: int = 160) -> list[tuple[float, float]]:
    pts = []
    for i in range(n):
        t = 2 * math.pi * i / n
        x = 16 * math.sin(t) ** 3
        y = 13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t)
        pts.append((x / 17.0, -y / 17.0 + 0.1))
    return pts


def diamond_poly(n: int = 160) -> list[tuple[float, float]]:
    pts = []
    p = 0.86  # below 1: the sides curve inward a little
    for i in range(n):
        t = 2 * math.pi * i / n
        c, s = math.cos(t), math.sin(t)
        x = math.copysign(abs(c) ** (2 / p), c) * 0.74
        y = math.copysign(abs(s) ** (2 / p), s) * 1.0
        pts.append((x, y))
    return pts


def draw_suit(d: ImageDraw.ImageDraw, suit: str, cx: float, cy: float, size: float, color, flip: bool = False):
    """A suit pip `size` pixels tall centred at (cx, cy)."""
    h = size / 2.0
    sgn = -1.0 if flip else 1.0

    def P(x, y):
        return (cx + x * h, cy + sgn * y * h)

    col = rgba(color)
    if suit == "hearts":
        d.polygon([P(x, y) for x, y in heart_poly()], fill=col)
    elif suit == "diamonds":
        d.polygon([P(x, y) for x, y in diamond_poly()], fill=col)
    elif suit == "spades":
        # An upside-down heart over a flared stem.
        d.polygon([P(x * 0.98, -y * 0.86 - 0.12) for x, y in heart_poly()], fill=col)
        stem(d, P, col)
    elif suit == "clubs":
        r = 0.36
        for (x, y) in [(0.0, -0.5), (-0.42, 0.06), (0.42, 0.06)]:
            a, b = P(x - r, y - r), P(x + r, y + r)
            d.ellipse([min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])], fill=col)
        d.polygon([P(-0.16, -0.1), P(0.16, -0.1), P(0.2, 0.2), P(-0.2, 0.2)], fill=col)
        stem(d, P, col)


def stem(d, P, col):
    pts = []
    n = 24
    # Concave flare from a narrow neck to a wide foot.
    for i in range(n + 1):
        t = i / n
        y = 0.1 + t * 0.9
        x = 0.08 + 0.34 * t ** 2.2
        pts.append(P(-x, y))
    for i in range(n, -1, -1):
        t = i / n
        y = 0.1 + t * 0.9
        x = 0.08 + 0.34 * t ** 2.2
        pts.append(P(x, y))
    d.polygon(pts, fill=col)


def suit_color(suit: str):
    return INK_RED if suit in ("hearts", "diamonds") else INK_BLACK


# --------------------------------------------------------------------------
# cards


def paper(w: int, h: int, seed: int, radius: float) -> Image.Image:
    """Aged card stock: a soft vertical gradient, grain, and darker edges."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    t = yy / h
    base = np.array(PAPER, np.float32)[None, None, :] * (1 - t[..., None]) + np.array(PAPER_DARK, np.float32)[
        None, None, :
    ] * t[..., None]
    grain = noise(w, h, seed + 1, scale=40.0) * 5.0
    ex = np.minimum(xx, w - 1 - xx) / (w * 0.5)
    ey = np.minimum(yy, h - 1 - yy) / (h * 0.5)
    edge = np.clip(np.minimum(ex, ey) * 6.0, 0, 1)
    shade = (1 - edge) * 16.0
    rgb = np.clip(base + grain[..., None] - shade[..., None], 0, 255).astype(np.uint8)
    img = Image.fromarray(rgb, "RGB").convert("RGBA")
    mask = Image.new("L", (w * SS, h * SS), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, w * SS - 1, h * SS - 1], radius=radius * SS, fill=255)
    mask = mask.resize((w, h), Image.LANCZOS)
    img.putalpha(mask)
    return img


def card_outline(w: int, h: int, radius: float, inset: float, color, width: float) -> Image.Image:
    layer = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    d.rounded_rectangle(
        [inset * SS, inset * SS, (w - inset) * SS - 1, (h - inset) * SS - 1],
        radius=max(1, (radius - inset)) * SS,
        outline=color,
        width=int(width * SS),
    )
    return downsample(layer, (w, h))


PIP_LAYOUTS = {
    2: [(0, -1), (0, 1)],
    3: [(0, -1), (0, 0), (0, 1)],
    4: [(-1, -1), (1, -1), (-1, 1), (1, 1)],
    5: [(-1, -1), (1, -1), (0, 0), (-1, 1), (1, 1)],
    6: [(-1, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (1, 1)],
    7: [(-1, -1), (1, -1), (0, -0.5), (-1, 0), (1, 0), (-1, 1), (1, 1)],
    8: [(-1, -1), (1, -1), (0, -0.5), (-1, 0), (1, 0), (0, 0.5), (-1, 1), (1, 1)],
    9: [(-1, -1), (1, -1), (-1, -1 / 3), (1, -1 / 3), (0, 0), (-1, 1 / 3), (1, 1 / 3), (-1, 1), (1, 1)],
    10: [
        (-1, -1),
        (1, -1),
        (0, -2 / 3),
        (-1, -1 / 3),
        (1, -1 / 3),
        (-1, 1 / 3),
        (1, 1 / 3),
        (0, 2 / 3),
        (-1, 1),
        (1, 1),
    ],
}


def draw_index(layer: Image.Image, rank: str, suit: str):
    """The corner index, top-left, drawn on a full-card supersampled layer."""
    d = ImageDraw.Draw(layer)
    col = rgba(suit_color(suit))
    size = 56 * SS
    f = font(ABRIL, size)
    cx = 29 * SS
    top = 14 * SS
    if rank == "10":
        # Two digits set tight so the index column stays narrow.
        f10 = font(ABRIL, 48 * SS)
        w1 = d.textlength("1", font=f10)
        w0 = d.textlength("0", font=f10)
        gap = -6 * SS
        x = cx - (w1 + w0 + gap) / 2
        d.text((x, top + 6 * SS), "1", font=f10, fill=col)
        d.text((x + w1 + gap, top + 6 * SS), "0", font=f10, fill=col)
    else:
        w = d.textlength(rank, font=f)
        d.text((cx - w / 2, top), rank, font=f, fill=col)
    draw_suit(d, suit, cx, 94 * SS, 32 * SS, suit_color(suit))


def draw_pips(layer: Image.Image, n: int, suit: str):
    d = ImageDraw.Draw(layer)
    cx, cy = CARD_W / 2 * SS, CARD_H / 2 * SS
    sx, sy = 42 * SS, 102 * SS
    size = 46 * SS
    for (x, y) in PIP_LAYOUTS[n]:
        draw_suit(d, suit, cx + x * sx, cy + y * sy, size, suit_color(suit), flip=y > 0.01)


def draw_ace(layer: Image.Image, suit: str):
    d = ImageDraw.Draw(layer)
    cx, cy = CARD_W / 2 * SS, CARD_H / 2 * SS
    col = suit_color(suit)
    big = 132 if suit == "spades" else 116
    # A rope ring of small dots around the big pip.
    ring = 84 * SS
    for i in range(36):
        a = 2 * math.pi * i / 36
        x, y = cx + math.cos(a) * ring, cy + math.sin(a) * ring * 1.08
        r = 3.2 * SS if i % 3 else 5.0 * SS
        d.ellipse([x - r, y - r, x + r, y + r], fill=rgba(GOLD if i % 3 == 0 else mix(col, PAPER, 0.35)))
    if suit == "spades":
        # The ace of spades gets a gold pip under the black one.
        draw_suit(d, suit, cx, cy, (big + 14) * SS, GOLD)
    draw_suit(d, suit, cx, cy, big * SS, col)


COURT = {"J": "star", "Q": "rose", "K": "crown"}


def star_points(cx, cy, r_out, r_in, n=5, rot=-math.pi / 2):
    pts = []
    for i in range(n * 2):
        r = r_out if i % 2 == 0 else r_in
        a = rot + math.pi * i / n
        pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r))
    return pts


def emblem(d: ImageDraw.ImageDraw, kind: str, cx: float, cy: float, s: float, ink):
    """A court card's emblem centred at (cx, cy), about `s` pixels across."""
    outline = rgba(INK_BLACK)
    if kind == "crown":
        w, h = s * 0.95, s * 0.62
        base_y = cy + h * 0.5
        pts = [
            (cx - w / 2, base_y),
            (cx - w / 2, cy - h * 0.1),
            (cx - w / 4, cy + h * 0.12),
            (cx, cy - h * 0.5),
            (cx + w / 4, cy + h * 0.12),
            (cx + w / 2, cy - h * 0.1),
            (cx + w / 2, base_y),
        ]
        d.polygon(pts, fill=rgba(GOLD), outline=outline, width=int(1.6 * SS))
        d.rectangle([cx - w / 2, base_y - h * 0.2, cx + w / 2, base_y], fill=rgba(GOLD_LIGHT), outline=outline, width=int(1.4 * SS))
        for x in (cx - w / 2, cx, cx + w / 2):
            y = cy - h * 0.1 if x != cx else cy - h * 0.5
            r = s * 0.06
            d.ellipse([x - r, y - r, x + r, y + r], fill=rgba(ink), outline=outline, width=int(1.2 * SS))
        for x in (cx - w / 4, cx + w / 4):
            r = s * 0.045
            yy = base_y - h * 0.1
            d.ellipse([x - r, yy - r, x + r, yy + r], fill=rgba(ink))
    elif kind == "star":
        # A sheriff's star: six points with balls on the tips.
        pts = star_points(cx, cy, s * 0.5, s * 0.26, n=6)
        d.polygon(pts, fill=rgba(GOLD), outline=outline, width=int(1.6 * SS))
        for i in range(0, 12, 2):
            x, y = pts[i]
            r = s * 0.07
            d.ellipse([x - r, y - r, x + r, y + r], fill=rgba(GOLD_LIGHT), outline=outline, width=int(1.2 * SS))
        r = s * 0.16
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=rgba(ink), outline=outline, width=int(1.2 * SS))
    elif kind == "rose":
        # A desert rose: layered petals on a short stem with two leaves.
        leaf = rgba((70, 110, 60))
        d.line([(cx, cy + s * 0.1), (cx, cy + s * 0.55)], fill=leaf, width=int(4 * SS))
        for sx in (-1, 1):
            d.ellipse(
                [cx + sx * s * 0.06 - (s * 0.2 if sx < 0 else 0), cy + s * 0.28, cx + sx * s * 0.06 + (s * 0.2 if sx > 0 else 0), cy + s * 0.4],
                fill=leaf,
            )
        for k, rr in enumerate([0.42, 0.3, 0.18]):
            c = mix(ink, (240, 160, 150), 0.12 * k)
            for i in range(6):
                a = 2 * math.pi * i / 6 + k * 0.5
                px, py = cx + math.cos(a) * s * rr * 0.55, cy - s * 0.05 + math.sin(a) * s * rr * 0.5
                r = s * rr * 0.42
                d.ellipse([px - r, py - r, px + r, py + r], fill=rgba(c), outline=outline, width=int(1.0 * SS))
        r = s * 0.07
        d.ellipse([cx - r, cy - s * 0.05 - r, cx + r, cy - s * 0.05 + r], fill=rgba(GOLD_LIGHT))


def draw_court(layer: Image.Image, rank: str, suit: str):
    """A court card: a framed panel, its emblem and letter above, the same
    turned about below, like a double-headed court."""
    W, H = CARD_W * SS, CARD_H * SS
    half = Image.new("RGBA", (W, H // 2), (0, 0, 0, 0))
    d = ImageDraw.Draw(half)
    col = suit_color(suit)
    tint = (238, 212, 196) if col == INK_RED else (210, 214, 196)
    x0, x1 = 62 * SS, (CARD_W - 62) * SS
    y0 = 40 * SS
    d.rectangle([x0, y0, x1, H // 2], fill=rgba(tint))
    # Thin diagonal hatching inside the panel, like an engraving.
    for i in range(-40, 60):
        x = x0 + i * 9 * SS
        d.line([(x, y0), (x + (H // 2 - y0), H // 2)], fill=rgba(mix(tint, col, 0.12)), width=int(1 * SS))
    d.rectangle([0, 0, x0 - 1, H // 2], fill=(0, 0, 0, 0))
    d.rectangle([x1 + 1, 0, W, H // 2], fill=(0, 0, 0, 0))
    d.rectangle([0, 0, W, y0 - 1], fill=(0, 0, 0, 0))
    cx = W / 2
    emblem(d, COURT[rank], cx, 98 * SS, 88 * SS, col)
    for sx in (-1, 1):
        draw_suit(d, suit, cx + sx * 46 * SS, 60 * SS, 20 * SS, col)
    f = font(RYE, 30 * SS)
    name = {"K": "KING", "Q": "QUEEN", "J": "JACK"}[rank]
    w = d.textlength(name, font=f)
    d.text((cx - w / 2, 136 * SS), name, font=f, fill=rgba(col))
    bottom = half.rotate(180)
    layer.alpha_composite(half, (0, 0))
    layer.alpha_composite(bottom, (0, H // 2))
    d2 = ImageDraw.Draw(layer)
    y1 = H - y0
    d2.line([(x0, H / 2), (x1, H / 2)], fill=rgba(col), width=int(2 * SS))
    d2.rectangle([x0, y0, x1, y1], outline=rgba(col), width=int(3 * SS))
    d2.rectangle([x0 + 6 * SS, y0 + 6 * SS, x1 - 6 * SS, y1 - 6 * SS], outline=rgba(GOLD), width=int(1.5 * SS))


def card_face(rank: str, suit: str, seed: int) -> Image.Image:
    base = paper(CARD_W, CARD_H, seed, radius=20)
    layer = Image.new("RGBA", (CARD_W * SS, CARD_H * SS), (0, 0, 0, 0))
    if rank in COURT:
        draw_court(layer, rank, suit)
    elif rank == "A":
        draw_ace(layer, suit)
    else:
        draw_pips(layer, int(rank), suit)
    # The index in two corners: the second is the first turned about.
    idx = Image.new("RGBA", (CARD_W * SS, CARD_H * SS), (0, 0, 0, 0))
    draw_index(idx, rank, suit)
    layer.alpha_composite(idx)
    layer.alpha_composite(idx.rotate(180))
    ink = downsample(layer, (CARD_W, CARD_H))
    # Print on paper: ink slightly uneven.
    a = np.asarray(ink).astype(np.float32)
    a[..., 3] *= np.clip(0.985 + 0.015 * noise(CARD_W, CARD_H, seed + 7, 12.0), 0, 1)
    ink = Image.fromarray(a.astype(np.uint8), "RGBA")
    base.alpha_composite(apply_alpha_mask(ink, base.getchannel("A")))
    base.alpha_composite(card_outline(CARD_W, CARD_H, 20, 0.5, (70, 48, 30, 255), 2.2))
    return base


def card_back(seed: int) -> Image.Image:
    w, h = CARD_W, CARD_H
    base = paper(w, h, seed, radius=20)
    layer = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    m = 13 * SS
    d.rounded_rectangle([m, m, w * SS - m, h * SS - m], radius=10 * SS, fill=rgba(OXBLOOD))
    # A lattice of fine gold lines.
    x0, y0, x1, y1 = m, m, w * SS - m, h * SS - m
    step = 18 * SS
    for i in range(-30, 40):
        x = x0 + i * step
        d.line([(x, y0), (x + (y1 - y0), y1)], fill=rgba(mix(OXBLOOD, GOLD, 0.35)), width=int(1.2 * SS))
        d.line([(x, y1), (x + (y1 - y0), y0)], fill=rgba(mix(OXBLOOD, GOLD, 0.35)), width=int(1.2 * SS))
    lattice_mask = Image.new("L", layer.size, 0)
    ImageDraw.Draw(lattice_mask).rounded_rectangle([m, m, w * SS - m, h * SS - m], radius=10 * SS, fill=255)
    layer = apply_alpha_mask(layer, lattice_mask)
    d = ImageDraw.Draw(layer)
    d.rounded_rectangle([m, m, w * SS - m, h * SS - m], radius=10 * SS, outline=rgba(GOLD), width=int(3 * SS))
    mm = m + 9 * SS
    d.rounded_rectangle([mm, mm, w * SS - mm, h * SS - mm], radius=6 * SS, outline=rgba(GOLD_LIGHT), width=int(1.2 * SS))
    # The medallion: a dark oval, a gold rim, a sheriff's star.
    cx, cy = w * SS / 2, h * SS / 2
    rx, ry = 70 * SS, 92 * SS
    d.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=rgba((70, 16, 14)), outline=rgba(GOLD), width=int(4 * SS))
    d.ellipse(
        [cx - rx + 10 * SS, cy - ry + 10 * SS, cx + rx - 10 * SS, cy + ry - 10 * SS],
        outline=rgba(GOLD_LIGHT),
        width=int(1.2 * SS),
    )
    emblem(d, "star", cx, cy, 92 * SS, OXBLOOD)
    # Corner flourishes: small diamonds.
    for (x, y) in [(mm + 18 * SS, mm + 18 * SS), (w * SS - mm - 18 * SS, mm + 18 * SS), (mm + 18 * SS, h * SS - mm - 18 * SS), (w * SS - mm - 18 * SS, h * SS - mm - 18 * SS)]:
        draw_suit(d, "diamonds", x, y, 20 * SS, GOLD)
    ink = downsample(layer, (w, h))
    base.alpha_composite(apply_alpha_mask(ink, base.getchannel("A")))
    base.alpha_composite(card_outline(w, h, 20, 0.5, (70, 48, 30, 255), 2.2))
    return base


def card_atlas() -> Image.Image:
    cols, rows = len(RANKS), len(SUITS)
    atlas = Image.new("RGBA", (cols * (CARD_W + ATLAS_GAP), rows * (CARD_H + ATLAS_GAP)), (0, 0, 0, 0))
    for r, suit in enumerate(SUITS):
        for c, rank in enumerate(RANKS):
            img = card_face(rank, suit, seed=100 + r * 13 + c)
            atlas.alpha_composite(img, (c * (CARD_W + ATLAS_GAP), r * (CARD_H + ATLAS_GAP)))
    return atlas


# --------------------------------------------------------------------------
# chips: seen at the table's angle, top face plus edge

CHIP_W, CHIP_H = 96, 76  # twice the 48 x 38 the skin draws them at
CHIP_FACE_H = 58  # the top ellipse's height
CHIP_EDGE = CHIP_H - CHIP_FACE_H

CHIPS = [
    # value, body, spots, inlay
    (1000, (214, 164, 52), (120, 40, 30), (246, 228, 170)),
    (500, (104, 58, 140), (240, 226, 200), (226, 210, 236)),
    (100, (36, 34, 34), (232, 222, 200), (220, 214, 200)),
    (25, (40, 118, 66), (240, 232, 210), (214, 232, 210)),
    (5, (176, 38, 30), (246, 236, 214), (244, 214, 200)),
    (1, (232, 226, 208), (40, 80, 150), (246, 242, 230)),
]


def chip(value: int, body, spots, inlay) -> Image.Image:
    W, H = CHIP_W * SS, CHIP_H * SS
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    fh = CHIP_FACE_H * SS
    e = CHIP_EDGE * SS
    dark = mix(body, (0, 0, 0), 0.38)
    # The edge: the lower half of the bottom ellipse plus the band between.
    d.ellipse([0, e, W - 1, e + fh - 1], fill=rgba(dark))
    d.rectangle([0, fh / 2, W - 1, e + fh / 2], fill=rgba(dark))
    # Edge spots: light stripes around the visible edge.
    for i in range(6):
        a = math.pi * (0.1 + 0.8 * (i + 0.5) / 6)
        x = W / 2 - math.cos(a) * W / 2 * 0.98
        sw = 7 * SS * math.sin(a)
        d.rectangle([x - sw, fh / 2 + math.sin(a) * fh / 2 - 2 * SS, x + sw, fh / 2 + math.sin(a) * fh / 2 + e], fill=rgba(mix(spots, dark, 0.25)))
    # The top face.
    d.ellipse([0, 0, W - 1, fh - 1], fill=rgba(body))
    cx, cy = W / 2, fh / 2
    for i in range(6):
        a0 = 360 * i / 6 - 12
        d.pieslice([0, 0, W - 1, fh - 1], a0, a0 + 24, fill=rgba(spots))
    rx, ry = W / 2 * 0.74, fh / 2 * 0.74
    d.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=rgba(body))
    rx2, ry2 = W / 2 * 0.6, fh / 2 * 0.6
    d.ellipse([cx - rx2, cy - ry2, cx + rx2, cy + ry2], fill=rgba(inlay), outline=rgba(mix(body, (0, 0, 0), 0.15)), width=int(1.5 * SS))
    label = str(value) if value < 1000 else "1K"
    f = font(ABRIL, (22 if len(label) <= 2 else 18) * SS)
    bbox = d.textbbox((0, 0), label, font=f)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    # Squash the number into the face's perspective.
    tl = Image.new("RGBA", (int(tw + 8 * SS), int(th + 8 * SS)), (0, 0, 0, 0))
    ImageDraw.Draw(tl).text((4 * SS - bbox[0], 4 * SS - bbox[1]), label, font=f, fill=rgba(mix(body, (0, 0, 0), 0.25)))
    tl = tl.resize((tl.width, int(tl.height * CHIP_FACE_H / CHIP_W * 1.25)), Image.LANCZOS)
    img.alpha_composite(tl, (int(cx - tl.width / 2), int(cy - tl.height / 2)))
    # A soft highlight on the upper face.
    hl = Image.new("L", (W, H), 0)
    ImageDraw.Draw(hl).ellipse([W * 0.12, fh * 0.06, W * 0.7, fh * 0.42], fill=70)
    hl = hl.filter(ImageFilter.GaussianBlur(6 * SS))
    face_mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(face_mask).ellipse([0, 0, W - 1, fh - 1], fill=255)
    hl = ImageChops.multiply(hl, face_mask)
    white = Image.new("RGBA", (W, H), (255, 250, 235, 0))
    white.putalpha(hl)
    img.alpha_composite(white)
    # A dark line where the face meets the edge.
    d = ImageDraw.Draw(img)
    d.arc([0, 0, W - 1, fh - 1], 0, 180, fill=rgba(mix(body, (0, 0, 0), 0.55)), width=int(1.5 * SS))
    return downsample(img, (CHIP_W, CHIP_H))


# --------------------------------------------------------------------------
# the table: felt and rail, and the near rail again on its own

TABLE_W, TABLE_H = 2000, 760
# The felt's ellipse in the image (its centre is the image centre).
FELT_RX, FELT_RY = 900, 290
RAIL = 54  # the rail's width across the top
APRON = 44  # the near apron's height below the rail


def table_images(seed: int) -> tuple[Image.Image, Image.Image]:
    W, H = TABLE_W, TABLE_H
    cx, cy = W / 2, H / 2
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)

    def ell(rx, ry, dy=0.0):
        return ((xx - cx) / rx) ** 2 + ((yy - cy - dy) / ry) ** 2

    def soft(v, edge=1.0):
        # Coverage of the inside of an ellipse field, anti-aliased by its
        # gradient in pixels.
        return np.clip((1.0 - v) * edge, 0, 1)

    rx_out, ry_out = FELT_RX + RAIL, FELT_RY + RAIL * 0.62
    felt_in = soft(ell(FELT_RX, FELT_RY), FELT_RY * 0.5)
    rail_in = soft(ell(rx_out, ry_out), ry_out * 0.5)
    apron_in = soft(ell(rx_out, ry_out, APRON), ry_out * 0.5)
    apron = np.clip(apron_in - rail_in, 0, 1) * (yy > cy)

    # Felt: green baize with grain, lit from a lamp above the middle.
    felt_base = np.array([38, 102, 70], np.float32)
    r = np.sqrt(((xx - cx) / (FELT_RX * 1.05)) ** 2 + ((yy - cy + 20) / (FELT_RY * 1.15)) ** 2)
    light = np.clip(1.18 - 0.55 * r ** 1.6, 0.45, 1.2)
    grain = noise(W, H, seed, 1.6) * 0.035 + noise(W, H, seed + 1, 18.0) * 0.04
    felt = felt_base[None, None, :] * (light + grain)[..., None]
    # A betting line, faint cream.
    line_v = ell(FELT_RX * 0.78, FELT_RY * 0.74)
    line = np.clip(1.0 - np.abs(line_v - 1.0) * FELT_RY * 0.74 / 2.2, 0, 1) * 0.32
    felt = felt * (1 - line[..., None]) + np.array([228, 214, 170], np.float32) * line[..., None]
    # The felt darkens toward the rail, as if in its shadow.
    edge_shadow = np.clip((ell(FELT_RX, FELT_RY) - 0.82) / 0.18, 0, 1) ** 2
    felt = felt * (1 - 0.35 * edge_shadow[..., None])

    # Rail: dark padded leather, a highlight along its top, a wood trim.
    leather = np.array([66, 34, 22], np.float32)
    # Distance across the rail, 0 at the felt, 1 at the outside.
    rel = np.clip((np.sqrt(ell(FELT_RX, FELT_RY)) - 1.0) / (np.sqrt((rx_out / FELT_RX) ** 2) - 1.0), 0, 1)
    pad = np.sin(np.clip(rel, 0, 1) * math.pi) ** 0.6
    top = (yy < cy).astype(np.float32)
    rail_light = 0.55 + 0.55 * pad * (0.75 + 0.25 * top) + noise(W, H, seed + 2, 2.0) * 0.04
    rail_rgb = leather[None, None, :] * rail_light[..., None]
    # Stitching line in the middle of the pad.
    stitch = np.clip(1 - np.abs(rel - 0.5) * 30, 0, 1) * (np.sin(np.arctan2((yy - cy) / FELT_RY, (xx - cx) / FELT_RX) * 260) > 0.3)
    rail_rgb = rail_rgb * (1 - 0.35 * stitch[..., None]) + np.array([150, 110, 70], np.float32) * (0.35 * stitch[..., None])
    # Brass studs.
    ang = np.arctan2((yy - cy) / ry_out, (xx - cx) / rx_out)
    # Wood: the trim at the outer edge of the rail and the apron.
    wood_base = np.array([112, 66, 34], np.float32)
    streak = noise(W, H, seed + 3, 3.0) * 0.08 + np.sin(xx / 7.0 + noise(W, H, seed + 4, 30.0) * 6) * 0.05
    wood = wood_base[None, None, :] * (0.9 + streak)[..., None]
    trim = np.clip((rel - 0.86) / 0.04, 0, 1)
    rail_rgb = rail_rgb * (1 - trim[..., None]) + wood * trim[..., None] * 1.1
    # The apron is in shadow, lit a little at its top edge.
    apron_y = np.clip((yy - (cy + np.sqrt(np.clip(1 - ((xx - cx) / rx_out) ** 2, 0, 1)) * ry_out)) / APRON, 0, 1)
    apron_rgb = wood * (0.78 - 0.4 * apron_y)[..., None]

    rgb = np.zeros((H, W, 3), np.float32)
    alpha = np.zeros((H, W), np.float32)

    def over(c, a):
        nonlocal rgb, alpha
        rgb = rgb * (1 - a[..., None]) + c * a[..., None]
        alpha = alpha * (1 - a) + a

    over(apron_rgb, apron)
    over(rail_rgb, rail_in)
    over(felt, felt_in)
    img = Image.fromarray(np.concatenate([np.clip(rgb, 0, 255), alpha[..., None] * 255], axis=-1).round().astype(np.uint8), "RGBA")

    # Brass studs drawn as small domes.
    d = ImageDraw.Draw(img)
    n = 64
    for i in range(n):
        a = 2 * math.pi * (i + 0.5) / n
        x = cx + math.cos(a) * (rx_out - 6)
        y = cy + math.sin(a) * (ry_out - 4)
        rr = 3.2
        d.ellipse([x - rr, y - rr, x + rr, y + rr], fill=(196, 150, 70, 255))
        d.ellipse([x - rr * 0.4 - 0.8, y - rr * 0.4 - 0.8, x - 0.3, y - 0.3], fill=(250, 226, 160, 255))

    # The near rail alone: everything below the felt's widest line that is not felt.
    near = np.asarray(img).astype(np.float32)
    keep = ((rail_in - felt_in > 0) | (apron > 0)) & (yy > cy)
    near_alpha = near[..., 3] * keep * np.clip(1 - felt_in, 0, 1)
    front = np.concatenate([near[..., :3], near_alpha[..., None]], axis=-1)
    front_img = Image.fromarray(np.clip(front, 0, 255).astype(np.uint8), "RGBA")
    return img, front_img


# --------------------------------------------------------------------------
# the room behind the table

ROOM_W, ROOM_H = 1600, 934  # drawn at two thirds of its 2400 x 1400 on the table


def backdrop(seed: int) -> Image.Image:
    W, H = ROOM_W, ROOM_H
    random.seed(seed)
    img = Image.new("RGBA", (W, H), (0, 0, 0, 255))
    d = ImageDraw.Draw(img)
    # Wallpaper: wide warm stripes, the room's own pattern.
    stripe = 44
    for i in range(W // stripe + 2):
        c = (122, 62, 44) if i % 2 == 0 else (108, 54, 38)
        d.rectangle([i * stripe, 0, (i + 1) * stripe, H], fill=c + (255,))
        # A thin pinstripe inside the light stripes.
        if i % 2 == 0:
            x = i * stripe + stripe // 2
            d.line([(x, 0), (x, H)], fill=(140, 80, 52, 255), width=2)
    # A frieze along the top and a picture rail.
    d.rectangle([0, 0, W, 70], fill=(70, 38, 26, 255))
    d.rectangle([0, 70, W, 82], fill=(150, 98, 52, 255))
    d.rectangle([0, 82, W, 88], fill=(60, 32, 20, 255))
    # Wainscoting: the lower wall in dark wood panels under a chair rail.
    wain_top = 560
    d.rectangle([0, wain_top, W, H], fill=(70, 38, 22, 255))
    d.rectangle([0, wain_top - 14, W, wain_top], fill=(132, 84, 44, 255))
    d.rectangle([0, wain_top, W, wain_top + 5], fill=(46, 24, 14, 255))
    pw = 150
    for i in range(W // pw + 1):
        x0 = i * pw + 18
        d.rectangle([x0, wain_top + 30, x0 + pw - 36, H - 40], outline=(98, 58, 32, 255), width=4)
        d.rectangle([x0 + 6, wain_top + 36, x0 + pw - 42, H - 46], outline=(52, 28, 16, 255), width=2)

    # Left: a window onto the night, red velvet curtains either side.
    wx0, wy0, wx1, wy1 = 120, 150, 380, 520
    d.rectangle([wx0 - 14, wy0 - 14, wx1 + 14, wy1 + 14], fill=(84, 50, 30, 255))
    for k in range(int(wy1 - wy0)):
        t = k / (wy1 - wy0)
        c = mix((22, 26, 58), (92, 56, 78), t ** 1.6)
        d.line([(wx0, wy0 + k), (wx1, wy0 + k)], fill=c + (255,))
    # A mesa on the horizon and stars.
    d.polygon([(wx0, wy1), (wx0, 430), (200, 420), (232, 400), (300, 398), (318, 420), (wx1, 432), (wx1, wy1)], fill=(36, 22, 30, 255))
    for _ in range(40):
        x, y = random.uniform(wx0 + 4, wx1 - 4), random.uniform(wy0 + 4, 390)
        r = random.choice([0.8, 1.0, 1.4])
        d.ellipse([x - r, y - r, x + r, y + r], fill=(250, 240, 210, 255))
    d.ellipse([310, 190, 350, 230], fill=(246, 236, 200, 255))
    d.ellipse([318, 186, 356, 226], fill=mix((22, 26, 58), (92, 56, 78), 0.1) + (255,))
    d.line([((wx0 + wx1) / 2, wy0), ((wx0 + wx1) / 2, wy1)], fill=(84, 50, 30, 255), width=8)
    d.line([(wx0, (wy0 + wy1) / 2), (wx1, (wy0 + wy1) / 2)], fill=(84, 50, 30, 255), width=8)
    for side in (-1, 1):
        x = wx0 - 30 if side < 0 else wx1 + 30
        pts = [(x - 46 * -side, wy0 - 40), (x + 46 * -side, wy0 - 40)]
        pts += [(x + (40 - 18 * math.sin(k / 5.0)) * -side, wy0 - 40 + k * 12) for k in range(0, 52)]
        pts += [(x - 60 * -side, wy0 + 580)]
        d.polygon(pts, fill=(140, 30, 32, 255))
        for k in range(4):
            fx = x + (-34 + 18 * k) * -side
            d.line([(fx, wy0 - 30), (fx + 4, wy0 + 560)], fill=(112, 22, 26, 255), width=3)
    d.rectangle([wx0 - 110, wy0 - 58, wx1 + 110, wy0 - 34], fill=(120, 26, 28, 255))
    d.rectangle([wx0 - 116, wy0 - 64, wx1 + 116, wy0 - 56], fill=(176, 130, 60, 255))

    # Right: the back bar with a gilt mirror and shelves of bottles.
    bx0, bx1 = 1120, 1560
    d.rectangle([bx0 + 30, 140, bx1 - 30, 340], fill=(184, 142, 64, 255))
    d.rectangle([bx0 + 44, 154, bx1 - 44, 326], fill=(126, 118, 108, 255))
    for k in range(9):
        x = bx0 + 60 + k * 46
        d.line([(x, 326), (x + 90, 154)], fill=(150, 144, 134, 255), width=3)
    d.rectangle([bx0, 350, bx1, 560], fill=(62, 34, 20, 255))
    for row, y in enumerate([418, 486, 552]):
        d.rectangle([bx0 + 8, y, bx1 - 8, y + 6], fill=(150, 104, 56, 255))
        x = bx0 + 22
        while x < bx1 - 30:
            kind = random.random()
            bw = random.choice([12, 14, 16])
            bh = random.choice([40, 46, 52, 34])
            col = random.choice([(70, 110, 60), (120, 40, 36), (150, 90, 40), (170, 168, 160), (64, 130, 130), (110, 70, 30)])
            d.rectangle([x, y - bh + 14, x + bw, y], fill=col + (255,))
            d.rectangle([x + bw / 2 - 2.5, y - bh, x + bw / 2 + 2.5, y - bh + 16], fill=col + (255,))
            d.rectangle([x + 2, y - bh + 18, x + 5, y - 6], fill=mix(col, (255, 240, 220), 0.45) + (255,))
            if kind > 0.75:
                d.rectangle([x + 2, y - bh + 24, x + bw - 2, y - bh + 36], fill=(232, 220, 190, 255))
            x += bw + random.choice([6, 8, 10])

    # Centre: two framed pictures high on the wall, half lost in the dark.
    for (x0, x1) in [(560, 760), (840, 1040)]:
        d.rectangle([x0, 150, x1, 300], fill=(150, 108, 52, 255))
        d.rectangle([x0 + 12, 162, x1 - 12, 288], fill=(58, 46, 36, 255))
    # In one, a horse on a ridge; in the other, a steam train.
    d.polygon([(572, 288), (572, 250), (640, 230), (700, 244), (748, 236), (748, 288)], fill=(80, 64, 46, 255))
    d.polygon([(644, 232), (652, 214), (668, 212), (676, 222), (690, 222), (692, 232)], fill=(40, 30, 24, 255))
    d.rectangle([856, 250, 1028, 256], fill=(80, 64, 46, 255))
    d.rectangle([880, 222, 960, 250], fill=(36, 30, 28, 255))
    d.rectangle([960, 230, 1010, 250], fill=(36, 30, 28, 255))
    d.rectangle([892, 204, 904, 222], fill=(36, 30, 28, 255))
    for k in range(4):
        r = 8 + k * 5
        d.ellipse([890 - k * 18 - r, 196 - k * 12 - r, 890 - k * 18 + r, 196 - k * 12 + r], fill=(96, 90, 82, 255))

    # Wall sconces either side of the middle.
    for x in (470, 1130):
        d.rectangle([x - 6, 320, x + 6, 360], fill=(176, 130, 60, 255))
        d.polygon([(x - 18, 300), (x + 18, 300), (x + 10, 326), (x - 10, 326)], fill=(236, 200, 130, 255))

    # Depth of field: the room is behind the players, softly out of focus.
    img = img.filter(ImageFilter.GaussianBlur(2.2))
    a = np.asarray(img).astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    # The light: a warm pool from the lamp over the table (top centre) and
    # the two sconces; the room falls off into dark at its edges.
    lamp = np.exp(-(((xx - W / 2) / (W * 0.36)) ** 2 + ((yy - H * 0.42) / (H * 0.55)) ** 2))
    sconces = sum(np.exp(-(((xx - x) / 90.0) ** 2 + ((yy - 310) / 110.0) ** 2)) for x in (470, 1130))
    light = 0.38 + 0.72 * lamp + 0.35 * sconces
    warm = np.stack([light * 1.06, light * 0.98, light * 0.86], axis=-1)
    vign = np.clip(1.0 - 0.75 * (((xx - W / 2) / (W * 0.62)) ** 2 + ((yy - H * 0.45) / (H * 0.75)) ** 2), 0.18, 1.0)
    out = a[..., :3] * warm * vign[..., None]
    # Haze: a faint warm smoke in the light.
    haze = (noise(W, H, seed + 9, 70.0) * 0.5 + 0.5) * lamp * 18.0
    out += haze[..., None] * np.array([1.0, 0.8, 0.55])
    a[..., :3] = np.clip(out, 0, 255)
    return Image.fromarray(a.astype(np.uint8), "RGBA")


# --------------------------------------------------------------------------
# the dealer button


def dealer_button() -> Image.Image:
    W, H = 112, 88
    S = SS
    img = Image.new("RGBA", (W * S, H * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    fh = 68 * S
    e = (H * S) - fh
    d.ellipse([0, e, W * S - 1, e + fh - 1], fill=(150, 140, 120, 255))
    d.rectangle([0, fh / 2, W * S - 1, e + fh / 2], fill=(150, 140, 120, 255))
    d.ellipse([0, 0, W * S - 1, fh - 1], fill=(246, 240, 224, 255), outline=(90, 70, 50, 255), width=int(1.5 * S))
    rx, ry = W * S / 2 * 0.78, fh / 2 * 0.78
    cx, cy = W * S / 2, fh / 2
    d.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], outline=(176, 40, 32, 255), width=int(2.5 * S))
    f = font(RYE, 22 * S)
    label = "DEALER"
    bbox = d.textbbox((0, 0), label, font=f)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    tl = Image.new("RGBA", (tw + 8 * S, th + 8 * S), (0, 0, 0, 0))
    ImageDraw.Draw(tl).text((4 * S - bbox[0], 4 * S - bbox[1]), label, font=f, fill=(40, 28, 20, 255))
    tl = tl.resize((int(tl.width * 0.9), int(tl.height * 0.8)), Image.LANCZOS)
    img.alpha_composite(tl, (int(cx - tl.width / 2), int(cy - tl.height / 2)))
    return downsample(img, (W, H))


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    card_atlas().save(OUT / "cards.png", optimize=True)
    card_back(7).save(OUT / "card_back.png", optimize=True)
    for value, body, spots, inlay in CHIPS:
        chip(value, body, spots, inlay).save(OUT / f"chip_{value}.png", optimize=True)
    table, front = table_images(11)
    table.save(OUT / "table.png", optimize=True)
    front.save(OUT / "rail_front.png", optimize=True)
    backdrop(5).convert("RGB").save(OUT / "room.png", optimize=True)
    dealer_button().save(OUT / "dealer_button.png", optimize=True)
    for p in sorted(OUT.glob("*.png")):
        print(f"{p.name}: {Image.open(p).size} {p.stat().st_size // 1024} KiB")


if __name__ == "__main__":
    main()
