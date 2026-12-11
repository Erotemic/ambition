"""Export the published changes between character forms as GIFs."""

from __future__ import annotations

from dataclasses import dataclass
from hashlib import sha256
import io
import json
import math
from pathlib import Path
import re
import sys
from urllib.parse import unquote

from PIL import Image

from . import sheets, thumbs
from .paths import replace_generated_file

HOLD_MS = 1000
MAX_SIDE = 720
_ENTRY_ROWS = ("transform", "grow")
_RETURN_ROWS = ("revert", "detransform")


@dataclass(frozen=True)
class Clip:
    asset: str
    row: str


@dataclass(frozen=True)
class Sequence:
    form: str
    label: str
    filename: str
    clips: tuple[Clip, ...]


def _identity(identities, query):
    if query in identities:
        return identities[query]
    matches = [row for row in identities.values() if row["id"] == query]
    if len(matches) == 1:
        return matches[0]
    if matches:
        raise ValueError("Name a character as provider:id. Matches: " + ", ".join(row["key"] for row in matches))
    raise ValueError(f"Character {query!r} is absent from the asset index.")


def _row(catalog, actor, names):
    asset_id = (actor.get("preview") or {}).get("asset")
    asset = catalog["assets"].get(asset_id, {})
    rows = {row["name"] for row in (asset.get("layout") or {}).get("rows", []) if row["frames"] > 1}
    return next((Clip(asset_id, name) for name in names if name in rows), None)


def _filename(*names):
    return "-".join(re.sub(r"[^A-Za-z0-9_.-]+", "-", name).strip(".-") for name in names) + "-transform.gif"


def sequences(catalog, query):
    """Find clips on the sheets of the declared forms."""
    identities = catalog.get("inventory", {}).get("identities", {})
    actor = _identity(identities, query)
    provider = actor["provider"]
    parent = (actor.get("relations") or {}).get("form_of")
    base = identities.get(f"{provider}:{parent}") if parent else actor
    variants = [
        row for row in identities.values()
        if row["provider"] == provider and base and (row.get("relations") or {}).get("form_of") == base["id"]
    ]
    result = []
    if len(variants) == 1:
        variant = variants[0]
        enter = _row(catalog, variant, _ENTRY_ROWS)
        leave = _row(catalog, variant, _RETURN_ROWS) or _row(catalog, base, _ENTRY_ROWS)
        clips = tuple(clip for clip in (enter, leave) if clip)
        if clips and (len(clips) == 1 or enter != leave):
            first, second = base["display"], variant["display"]
            label = f"{first} ↔ {second}" if enter and leave else (
                f"{first} → {second}" if enter else f"{second} → {first}"
            )
            other = variant if base is actor else base
            return [Sequence(other["key"], label, _filename(base["id"], variant["id"]), clips)]
    # An arrival in a family with many forms can start in a third form.
    for form in (base, *variants) if base else (actor,):
        if enter := _row(catalog, form, _ENTRY_ROWS):
            leave = _row(catalog, form, _RETURN_ROWS)
            label = f"{form['display']} · Transform and return" if leave else f"Into {form['display']}"
            result.append(Sequence(form["key"], label, _filename(form["id"]), (enter, leave) if leave else (enter,)))
    return sorted(result, key=lambda sequence: sequence.label.casefold())


def select(catalog, character, form=None):
    choices = sequences(catalog, character)
    if form is not None:
        choices = [choice for choice in choices if form in (choice.form, choice.form.split(":", 1)[-1])]
    if len(choices) == 1:
        return choices[0]
    if choices:
        forms = ", ".join(choice.form for choice in choices)
        raise ValueError(f"Choose a form for {character}: {forms}.")
    raise ValueError(f"No published transformation clips match {character!r}" + (f" and {form!r}." if form else "."))


def _products(catalog, asset):
    rows = catalog["products"]
    return [rows[key] for key in catalog["assets"][asset]["products"] if rows[key]["tier"] == "full"]


def _file(catalog, out, product):
    href = product["href"]
    if href.startswith("~"):
        number, _, name = href[1:].partition("/")
        return out / catalog["href_folders"][int(number)] / name
    return out / unquote(href)


def _parts(table, row, atlas):
    from ambition_sprite2d_renderer.authoring.part_flipbook import PartFlipbook

    book = PartFlipbook.from_published(table, resolve_page=lambda name: atlas.get(Path(name).name, table.parent / name))
    if row not in book.clips or book.realize != "parts":
        return None
    seconds, frames = book.clips[row]
    return book.frame_size, book.feet, len(frames), seconds * 1000, lambda i: book.recompose(row, i)


def _source(catalog, out, clip):
    products = _products(catalog, clip.asset)
    table = next((row for row in products if row["role"] == "parts_table"), None)
    if table:
        # The inspector can run in a Python environment with only its own dependencies.
        renderer = Path(__file__).resolve().parents[2] / "ambition_sprite2d_renderer"
        if str(renderer) not in sys.path:
            sys.path.insert(0, str(renderer))
        layout = catalog["assets"][clip.asset]["layout"]
        atlas = {Path(href).name: out / href for href in layout.get("part_play", {}).get("atlas", [])}
        source = _parts(_file(catalog, out, table), clip.row, atlas)
        if source:
            return source
    meta = next((row for row in products if row["role"] == "sheet_layout"), None)
    if not meta:
        raise ValueError(f"{clip.asset} has no published sheet layout.")
    layout_path = _file(catalog, out, meta)
    layout = sheets.read_layout(layout_path)
    row = next((row for row in layout["rows"] if row["name"] == clip.row and row["rects"]), None)
    if not row:
        raise ValueError(f"{clip.asset} has no drawable {clip.row!r} frames.")
    width, height = layout["frame"]
    feet = layout["feet"] or {"x": width / 2, "y": height}
    active_page = None
    image = None

    def frame(index):
        nonlocal active_page, image
        rect = row["rects"][index]
        page = rect[4]
        if page != active_page:
            with Image.open(layout_path.parent / layout["pages"][page]) as sheet:
                image = sheet.convert("RGBA")
            active_page = page
        return thumbs.sheet_frame(image, rect, (width, height))

    return (width, height), (feet["x"], feet["y"]), len(row["rects"]), row["ms"] or 100, frame


def encode(catalog, out, sequence, *, hold_ms=HOLD_MS):
    """Align both clips to one foot origin and keep their frame timing."""
    if hold_ms < 0:
        raise ValueError("The endpoint hold must be zero or more milliseconds.")
    clips = [_source(catalog, out, clip) for clip in sequence.clips]
    left = max(foot[0] for _, foot, *_ in clips)
    top = max(foot[1] for _, foot, *_ in clips)
    width = math.ceil(left + max(size[0] - foot[0] for size, foot, *_ in clips))
    height = math.ceil(top + max(size[1] - foot[1] for size, foot, *_ in clips))
    scale = min(1, MAX_SIDE / max(width, height))
    output_size = (max(1, round(width * scale)), max(1, round(height * scale)))
    frames, delays = [], []
    for _, (x, y), count, ms, draw in clips:
        start = len(frames)
        for i in range(count):
            frame = Image.new("RGBA", (width, height), "#26394b")
            frame.alpha_composite(draw(i), (round(left - x), round(top - y)))
            frames.append(frame.convert("RGB").resize(output_size, Image.Resampling.LANCZOS))
            delays.append(max(10, round((i + 1) * ms / 10) * 10 - round(i * ms / 10) * 10))
        delays[start] += round(hold_ms / 10) * 10
    if len(clips) == 1:
        delays[-1] += round(hold_ms / 10) * 10
    buffer = io.BytesIO()
    frames[0].save(buffer, "GIF", save_all=True, append_images=frames[1:], duration=delays, loop=0)
    return buffer.getvalue()


def cached(catalog, out, sequence):
    inputs = [[clip.asset, clip.row,
               [(str(_file(catalog, out, row).resolve()), row["sha256"]) for row in _products(catalog, clip.asset)],
               catalog["assets"][clip.asset]["layout"].get("part_play", {}).get("atlas")]
              for clip in sequence.clips]
    key = sha256(json.dumps([1, HOLD_MS, MAX_SIDE, inputs]).encode()).hexdigest()[:24]
    path = out / "transform-gifs" / key / sequence.filename
    if not path.is_file():
        data = encode(catalog, out, sequence)
        path.parent.mkdir(parents=True, exist_ok=True)
        replace_generated_file(path, data)
    return path
