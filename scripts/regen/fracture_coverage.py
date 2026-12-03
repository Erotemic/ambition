#!/usr/bin/env python3
"""Print the conservative coverage rows for a published sprite frame."""

import argparse

from PIL import Image

SIZE = 16


def coverage(image, rect):
    """Measure the alpha channel of the sampled frame."""
    x, y, width, height = rect
    alpha = image.getchannel("A")
    rows = []
    for row in range(SIZE):
        # Include one texel on each side for the texture filter.
        top = max(0, row * height // SIZE - 1)
        bottom = min(height, ((row + 1) * height + SIZE - 1) // SIZE + 1)
        mask = 0
        for col in range(SIZE):
            left = max(0, col * width // SIZE - 1)
            right = min(width, ((col + 1) * width + SIZE - 1) // SIZE + 1)
            if alpha.crop((x + left, y + top, x + right, y + bottom)).getbbox():
                mask |= 1 << col
        rows.append(mask)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("page")
    parser.add_argument("--rect", type=int, nargs=4, required=True, metavar=("X", "Y", "W", "H"))
    parser.add_argument("--idle-frame", type=int, default=0)
    args = parser.parse_args()
    x, y, width, height = args.rect
    with Image.open(args.page) as page:
        if min(x, y) < 0 or min(width, height) < 1 or x + width > page.width or y + height > page.height:
            parser.error("The rectangle must fit on the page.")
        rows = coverage(page.convert("RGBA"), args.rect)
    if not 0 <= args.idle_frame <= 65535 or not any(rows):
        parser.error("Select a visible idle frame with an index from 0 to 65535.")
    mask = ", ".join(f"0x{row:04x}" for row in rows)
    print(f"coverage: Some((version: 1, frame: {args.idle_frame}, rows: ({mask}))),")


if __name__ == "__main__":
    main()
