"""Triage of published sprite art: mechanical checks for the problems that
asset reviews most often ask to fix, listed for a person (or, later, a vision
model) to confirm.

A check is evidence, not a review. Nothing here writes under any `reviews/`
directory. The checks read the first frame of each published sheet:

* ``composite``: one large texture holds several separate shapes. Reviews ask
  to split such art into props placed one by one.
* ``giant_texture``: a frame 900 px or more on a side. Reviews ask for such
  art to be tiled or composed from pieces.
* ``duplicate``: a sheet is a mirrored or upside-down version of another
  (reviews ask for one sprite that the engine flips), or the same pixels as
  another still sheet.
* ``variant``: a sheet has another sheet's outline with other colours or
  details. Not a defect alone, but a large family of variants may be better
  made in-game, and the states of one prop belong in one sheet.
* ``living``: a prop is named after a character. Reviews ask for living
  things to be characters.
* ``static_flame``: a single-frame prop named for a fire or a light. Reviews
  ask for the flame to be animated or made by the engine.
* ``baked_glow``: much of the shape is partly transparent. Reviews ask for
  glow and particles to be made by the engine.
* ``low_detail``: few colours and few edges for the shape's size. Reviews say
  "too simple", "low quality" or "needs detail".

Sheets are listed by their first check, in ``CHECKS`` order. A review counts
only for the bytes it saw; a sheet redrawn since its review is listed as
changed, with the old score as history. ``agreement`` compares each check with
the current reviews. There is no predicted score: a fit of the checks plus the
generator module's mean review did no better than that mean alone, and the
mean blamed a module's other sheets for one sheet's defect.
"""

from __future__ import annotations

import hashlib
import html
import json
import math
import os
import re
import statistics
from collections import deque
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

from . import sheets

SIGNATURE = 24
MASK_SIDE = 192
THUMB = 160
#: Alpha at which a pixel is part of the shape.
SOLID = 32
FLAME_WORDS = {"fire", "flame", "flames", "hearth", "candle", "candles", "torch", "torches", "brazier",
               "campfire", "chandelier", "sconce", "lantern", "lanterns", "furnace", "forge", "beacon", "bonfire"}
#: Name parts that a prop and a character can share without the prop being alive.
NOT_ALIVE = {"left", "right", "east", "west", "north", "south", "middle", "stage", "boss", "front", "back",
             "small", "large", "big", "old", "new", "idle", "open", "closed", "hung", "stood", "layer",
             "statue", "skull", "shell", "skeleton", "bones", "ribcage", "head", "car", "robot", "automaton",
             "drone", "cart", "lamp", "machine", "golem", "tower", "cloud", "ghost", "crate", "barrel"}
#: In the order the page lists them: a defect a review names first, then signs.
CHECKS = ("composite", "giant_texture", "duplicate", "living", "static_flame", "baked_glow", "low_detail", "variant")


# --- one sheet --------------------------------------------------------------------

def _layout(folder: Path, name: str) -> tuple[Path, dict] | None:
    for path in sorted(folder.rglob(f"{name}_spritesheet.yaml")):
        if "/full/" in path.as_posix() or path.parent.name in ("sprites", "full"):
            return path, sheets.read_layout(path)
    return None


def first_frame(folder: Path, name: str) -> tuple[np.ndarray, dict] | None:
    """The RGBA pixels of a sheet's first idle frame (or first row), with the
    sheet's frame and row counts."""
    found = _layout(folder, name)
    if found is None:
        return None
    path, layout = found
    rows = [row for row in layout["rows"] if row["rects"] and not row.get("mirror_of")]
    if not rows:
        return None
    row = next((r for r in rows if r["name"] == "idle"), rows[0])
    x, y, w, h, page = row["rects"][0][:5]
    pages = layout["pages"]
    page_path = path.parent / pages[min(int(page), len(pages) - 1)]
    with Image.open(page_path) as image:
        crop = np.asarray(image.convert("RGBA").crop((x, y, x + w, y + h)))
    info = {"frame": layout["frame"], "rows": len(layout["rows"]),
            "pages_sha256": sorted(_sha256(path.parent / name) for name in pages),
            "frames": sum(r["frames"] for r in layout["rows"]),
            "animated_frames": max((r["frames"] for r in rows), default=0)}
    return crop, info


def _sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def _islands(mask: np.ndarray) -> list[int]:
    """Sizes of the 8-connected shapes of a mask, largest first."""
    seen = np.zeros_like(mask, dtype=bool)
    h, w = mask.shape
    sizes = []
    for sy, sx in zip(*np.nonzero(mask)):
        if seen[sy, sx]:
            continue
        seen[sy, sx] = True
        queue, size = deque([(sy, sx)]), 0
        while queue:
            cy, cx = queue.popleft()
            size += 1
            for ny in (cy - 1, cy, cy + 1):
                for nx in (cx - 1, cx, cx + 1):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                        seen[ny, nx] = True
                        queue.append((ny, nx))
        sizes.append(size)
    return sorted(sizes, reverse=True)


def _signature(rgba: np.ndarray) -> np.ndarray:
    """A small picture of the sheet for duplicate search: its alpha (the
    outline), then its colour over mid grey."""
    image = Image.fromarray(rgba).resize((SIGNATURE, SIGNATURE), Image.BILINEAR)
    a = np.asarray(image).astype(np.float32) / 255.0
    over = a[..., :3] * a[..., 3:4] + 0.5 * (1.0 - a[..., 3:4])
    return np.concatenate([a[..., 3].ravel(), over.transpose(2, 0, 1).ravel()])


def measure(rgba: np.ndarray) -> dict:
    """The image measurements of one frame."""
    alpha = rgba[..., 3]
    solid = alpha >= SOLID
    area = int(solid.sum())
    h, w = alpha.shape
    if area == 0:
        return {"w": w, "h": h, "area": 0}
    scale = max(1, math.ceil(max(h, w) / MASK_SIDE))
    if scale > 1:
        hh, ww = h // scale * scale, w // scale * scale
        small = solid[:hh, :ww].reshape(hh // scale, scale, ww // scale, scale).any(axis=(1, 3))
    else:
        small = solid
    sizes = _islands(small)
    total = sum(sizes)
    # A shape smaller than 2% of the whole (a spark, a leaf) does not count.
    significant = [s for s in sizes if s >= 0.02 * total]
    visible = alpha >= 16
    partial = visible & (alpha < 200)
    rgb = rgba[..., :3].astype(np.int32)
    lum = (rgb[..., 0] * 299 + rgb[..., 1] * 587 + rgb[..., 2] * 114) // 1000
    gx = np.abs(np.diff(lum, axis=1))
    gy = np.abs(np.diff(lum, axis=0))
    edges = np.zeros_like(solid)
    edges[:, 1:] |= (gx > 24) & solid[:, 1:] & solid[:, :-1]
    edges[1:, :] |= (gy > 24) & solid[1:, :] & solid[:-1, :]
    q = (rgb[solid] >> 3)
    colours = len(np.unique(q[:, 0] * 1024 + q[:, 1] * 32 + q[:, 2]))
    return {
        "w": w, "h": h, "area": area,
        "islands": len(significant),
        "largest_share": round(sizes[0] / total, 3),
        "partial_share": round(float(partial.sum()) / max(1, int(visible.sum())), 3),
        "edge_density": round(float(edges.sum()) / area, 4),
        "colours": colours,
        "colours_per_sqrt_area": round(colours / math.sqrt(area), 3),
    }


def _work(job: tuple[str, str, str]) -> dict:
    name, folder, thumbs = job
    try:
        found = first_frame(Path(folder), name)
    except (OSError, ValueError, KeyError, IndexError) as error:
        return {"target": name, "error": f"{type(error).__name__}: {error}"}
    if found is None:
        return {"target": name, "error": "no published sheet layout"}
    rgba, info = found
    row = {"target": name, **info, **measure(rgba)}
    if row["area"]:
        row["signature"] = _signature(rgba).round(3).tolist()
        thumb = Image.fromarray(rgba)
        thumb.thumbnail((THUMB, THUMB))
        thumb.save(Path(thumbs) / f"{name}.png")
    return row


# --- across sheets ----------------------------------------------------------------

def duplicates(rows: list[dict], shape: float = 0.045, colour: float = 0.03) -> dict[str, list[dict]]:
    """Sheets whose first frames have the same outline, as they are or
    flipped. Two outlines match when their sizes agree within 12% and the mean
    difference of their alpha signatures is below ``shape``. A match whose
    colours differ by more than ``colour`` is recoloured. A flip of a sheet
    that is symmetric under that flip is reported as ``same``."""
    rows = [r for r in rows if r.get("signature")]
    if not rows:
        return {}
    sig = np.asarray([r["signature"] for r in rows], dtype=np.float32)
    n, cells = len(rows), SIGNATURE * SIGNATURE
    grid = sig.reshape(n, 4, SIGNATURE, SIGNATURE)
    sizes = np.asarray([[r["w"], r["h"]] for r in rows], dtype=np.float32)
    found: dict[str, list[dict]] = {}
    for how, axis in (("same", None), ("mirrored", 3), ("upside down", 2)):
        other = (grid if axis is None else np.flip(grid, axis=axis)).reshape(n, 4 * cells)
        # How far each sheet is from its own flip: zero for a symmetric one.
        own = np.abs(sig - other).mean(axis=1)
        for start in range(0, n, 256):
            block = sig[start:start + 256]
            shape_dist = np.abs(block[:, None, :cells] - other[None, :, :cells]).mean(axis=2)
            ratio = np.abs(sizes[start:start + 256, None, :] / sizes[None, :, :] - 1.0).max(axis=2)
            for i, j in zip(*np.nonzero((shape_dist < shape) & (ratio < 0.12))):
                a, b = rows[start + i]["target"], rows[j]["target"]
                if a == b:
                    continue
                kind = "same" if axis is None or own[j] < COPY_SHAPE else how
                tint = float(np.abs(block[i, cells:] - other[j, cells:]).mean())
                found.setdefault(a, []).append({"of": b, "how": kind if tint < colour else "recoloured " + kind,
                                                "difference": round(float(shape_dist[i, j]), 4), "colour": round(tint, 4),
                                                "size": round(float(ratio[i, j]), 3)})
    for matches in found.values():
        # One entry per other sheet: its closest relation.
        best = {}
        for m in sorted(matches, key=lambda m: (m["how"].startswith("recoloured"), m["difference"] + m["colour"])):
            best.setdefault(m["of"], m)
        matches[:] = sorted(best.values(), key=lambda m: (m["how"].startswith("recoloured"), m["difference"] + m["colour"]))
    return found


def _tokens(name: str) -> set[str]:
    return {t for t in re.split(r"[_\d]+", name.lower()) if len(t) >= 4}


#: Words after a character's name that name a pose of the same creature.
POSE_WORDS = {"grazing", "idle", "sleeping", "standing", "sitting", "walking", "resting", "lying", "flying", "perched"}


def living(name: str, characters: set[str]) -> str | None:
    """The character a prop draws: the prop's name ends with a character's
    name, maybe with a pose (``hill_fell_sheep_grazing``)."""
    parts = name.split("_")
    if parts[-1] in POSE_WORDS:
        parts = parts[:-1]
    stem = "_".join(parts)
    hits = sorted((c for c in characters if c != name and (stem == c or stem.endswith("_" + c))), key=len, reverse=True)
    return hits[0] if hits else None


def character_names(characters: list[str], props: set[str]) -> set[str]:
    """Character names specific enough to mark a prop as alive: at least six
    letters, not a word of the excluded list, and not also a prop's name."""
    return {c for c in characters if len(c) >= 6 and c not in props
            and not (_tokens(c) and _tokens(c) <= NOT_ALIVE)}


#: Signature differences below which two sheets are the same pixels.
COPY_SHAPE = 0.012
COPY_COLOUR = 0.012


def _is_copy(match: dict, row: dict, frames: dict) -> bool:
    """A sheet that should be another sheet. A flipped outline match of the
    same colours is a flipped version (reviews ask the engine to flip one
    sprite). An unflipped match must be a near pixel-exact copy of the same
    size between still sheets: animated states of one machine (on, off) share
    a first frame."""
    if match["how"].startswith("recoloured"):
        return False
    if match["how"] != "same":
        return True
    if match["difference"] >= COPY_SHAPE or match["colour"] >= COPY_COLOUR or match["size"] > 0.02:
        return False
    return row["animated_frames"] <= 1 and frames.get(match["of"], 2) <= 1


def flag(row: dict, *, dupes: dict, words: set[str], low: dict, frames: dict) -> dict:
    """The checks a sheet fails, each with its reason."""
    name, flags = row["target"], {}
    if not row.get("area"):
        return flags
    side = max(row["w"], row["h"])
    if row["islands"] >= 3 and side >= 200:
        flags["composite"] = f"{row['islands']} separate shapes in a {row['w']}×{row['h']} px frame"
    if side >= 900:
        flags["giant_texture"] = f"one {row['w']}×{row['h']} px texture"
    copies = [m for m in dupes.get(name, []) if _is_copy(m, row, frames)]
    if copies:
        how = copies[0]["how"]
        flags["duplicate"] = (f"copy of {copies[0]['of']}" if how == "same" else f"{how} version of {copies[0]['of']}")
    elif dupes.get(name):
        others = [m["of"] for m in dupes[name]]
        flags["variant"] = f"same outline as {len(others)} other sheet{'s' if len(others) > 1 else ''} ({others[0]})"
    kind = living(name, words)
    if kind:
        flags["living"] = f"named after the character {kind}"
    if row["animated_frames"] <= 1 and _tokens(name) & FLAME_WORDS:
        flags["static_flame"] = "one frame, named for a flame or light"
    if row["partial_share"] >= 0.30 and row["area"] >= 400:
        flags["baked_glow"] = f"{row['partial_share']:.0%} of the shape is partly transparent"
    if row["edge_density"] <= low["edge_density"] and row["colours_per_sqrt_area"] <= low["colours_per_sqrt_area"]:
        flags["low_detail"] = f"edges {row['edge_density']:.3f}, colours {row['colours']} (both in the lowest fifth)"
    return flags


# --- agreement with reviews ------------------------------------------------------

def agreement(rows: list[dict]) -> dict:
    """How each check sorts the sheets with a current review."""
    reviewed = [r for r in rows if r.get("review") is not None and r.get("area")]
    return {"reviews": len(reviewed), "changed_since_review": sum(1 for r in rows if r.get("older_review")),
            "checks": {c: _check_summary(reviewed, c) for c in CHECKS}}


def order(row: dict) -> tuple:
    first = min((CHECKS.index(c) for c in row.get("flags") or ()), default=len(CHECKS))
    return (row.get("area") is None, first, row["target"])


def _check_summary(reviewed: list[dict], check: str) -> dict:
    hit = [r["review"] for r in reviewed if check in r["flags"]]
    miss = [r["review"] for r in reviewed if check not in r["flags"]]
    return {"flagged": len(hit), "mean_flagged": round(statistics.mean(hit), 2) if hit else None,
            "mean_unflagged": round(statistics.mean(miss), 2) if miss else None}


# --- inputs and outputs -----------------------------------------------------------

def review_scores(repo: Path) -> dict[str, dict]:
    """Each target's review, with the hashes of the sheet pages it saw."""
    from .reviews import Store
    found = {}
    for _path, data in Store(repo).load(problems=[]):
        subject = data.get("subject") or {}
        generator = subject.get("generator") or ""
        current = data.get("current") or {}
        if generator.startswith("target:") and current.get("score") is not None:
            seen = {p.get("sha256") for p in subject.get("products") or () if p.get("path", "").endswith(".png")}
            found[generator[len("target:"):]] = {"score": float(current["score"]), "notes": current.get("notes") or "",
                                                 "date": str(current.get("updated_at") or "")[:10], "seen": seen}
    return found


def attach_review(row: dict, review: dict | None) -> None:
    """A review counts only for the pages it saw. Art redrawn after a review
    (often because of it) keeps that review as history, not as its score."""
    row["review"] = row["older_review"] = None
    row["review_notes"] = ""
    if review is None:
        return
    row["review_notes"] = review["notes"]
    if set(row.get("pages_sha256") or ()) <= review["seen"]:
        row["review"] = review["score"]
    else:
        row["older_review"] = {"score": review["score"], "date": review["date"]}


PROP_CATEGORIES = ("interactables", "scenery")


def run(repo: Path, out: Path, *, categories=PROP_CATEGORIES, names=(), jobs: int = 8, python: str | None = None) -> dict:
    import sys
    from .generators import renderer_targets
    from .paths import library_path
    sys.path.insert(0, str(repo / "scripts"))
    from lib.art_publication import store

    targets, warnings = renderer_targets(repo, python)
    publication = store(library_path(repo))
    selected = publication.selected()["bundles"] if publication else {}
    from .reviews import read_catalog
    inspector = repo / ".agent" / "asset_inspector"
    groups = {}
    if (inspector / "catalog.js").is_file():
        for asset in read_catalog(inspector)["assets"].values():
            if asset.get("generator") and not asset.get("tier_copy") and asset.get("category") != "props":
                groups[asset["generator"].removeprefix("target:")] = asset.get("category")
    wanted = []
    for name, target in sorted(targets.items()):
        category = groups.get(name, target.get("category"))
        if category == "props" and set(PROP_CATEGORIES).issubset(categories) or category in categories:
            if not names or name in names:
                wanted.append(name)
    thumbs = out / "thumbs"
    thumbs.mkdir(parents=True, exist_ok=True)
    jobs_list, missing = [], []
    for name in wanted:
        key = selected.get("target:" + name)
        if key is None:
            missing.append(name)
            continue
        jobs_list.append((name, str(publication.root / "bundles" / key), str(thumbs)))
    with ProcessPoolExecutor(max_workers=max(1, jobs)) as pool:
        rows = list(pool.map(_work, jobs_list, chunksize=8))
    reviews = review_scores(repo)
    measured = [r for r in rows if r.get("area")]
    low = {k: float(np.percentile([r[k] for r in measured], 20)) for k in ("edge_density", "colours_per_sqrt_area")} if measured else {}
    dupes = duplicates(measured)
    frames = {r["target"]: r["animated_frames"] for r in measured}
    words = character_names([n for n, t in targets.items() if t.get("category") == "characters"],
                            {n for n, t in targets.items() if t.get("category") != "characters"})
    for r in rows:
        t = targets[r["target"]]
        r["module"] = (t.get("module") or "config").rsplit(".", 1)[-1]
        r["module_source"] = t.get("module_source")
        attach_review(r, reviews.get(r["target"]))
        r["flags"] = flag(r, dupes=dupes, words=words, low=low, frames=frames) if r.get("area") else {}
        r["duplicates"] = dupes.get(r["target"], [])[:5]
        r.pop("signature", None)
    fit = agreement(rows)
    rows.sort(key=order)
    report = {"schema": "ambition.sprite_triage.v2", "categories": list(categories), "agreement": fit,
              "thresholds": {"low_detail": low}, "unpublished": missing, "warnings": warnings, "rows": rows}
    (out / "triage.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
    (out / "index.html").write_text(page(report))
    return report


def page(report: dict) -> str:
    fit = report["agreement"]
    cards = []
    for r in report["rows"]:
        flags = "".join(f'<li class="f-{c}"><b>{c}</b> {html.escape(why)}</li>' for c, why in r["flags"].items())
        older = r.get("older_review")
        review = (f'<div class="rev">Reviewed {r["review"]:g}: {html.escape(r["review_notes"][:160])}</div>'
                  if r["review"] is not None else
                  f'<div class="rev">Changed since reviewed {older["score"]:g} on {older["date"]}: '
                  f'{html.escape(r["review_notes"][:120])}</div>' if older else "")
        error = f'<div class="err">{html.escape(r["error"])}</div>' if r.get("error") else ""
        thumb = f'<img loading="lazy" src="thumbs/{html.escape(r["target"])}.png" alt="">' if r.get("area") else ""
        cards.append(
            f'<div class="card" data-flags="{" ".join(r["flags"])}" data-reviewed="{int(r["review"] is not None)}"'
            f' data-changed="{int(bool(older))}">'
            f'<div class="img">{thumb}</div><div class="meta"><div class="name">{html.escape(r["target"])}</div>'
            f'<div class="mod">{html.escape(r["module"])}</div>{review}<ul>{flags}</ul>{error}</div></div>')
    buttons = "".join(f'<label><input type="checkbox" value="{c}"> {c}</label>' for c in CHECKS)
    checks = "".join(f"<tr><td>{c}</td><td>{s['flagged']}</td><td>{s['mean_flagged']}</td><td>{s['mean_unflagged']}</td></tr>"
                     for c, s in fit.get("checks", {}).items())
    return f"""<!doctype html><meta charset="utf-8"><title>Sprite triage</title>
<style>
:root{{--bg:#f6f5f2;--fg:#222;--card:#fff;--muted:#666;--line:#ddd}}
@media (prefers-color-scheme:dark){{:root{{--bg:#1b1b1d;--fg:#e8e8e8;--card:#26262a;--muted:#aaa;--line:#3a3a40}}}}
body{{background:var(--bg);color:var(--fg);font:14px system-ui,sans-serif;margin:16px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:10px}}
.card{{display:flex;gap:10px;background:var(--card);border:1px solid var(--line);border-radius:6px;padding:8px}}
.img{{width:{THUMB}px;height:{THUMB}px;display:flex;align-items:center;justify-content:center;
background:repeating-conic-gradient(#8882 0 25%,#0000 0 50%) 0 0/16px 16px}}
.img img{{max-width:100%;max-height:100%;image-rendering:pixelated}}
.name{{font-weight:600;word-break:break-all}} .mod,.rev{{color:var(--muted);font-size:12px}} .rev{{font-style:italic}}
ul{{margin:4px 0;padding-left:16px;font-size:12px}} .err{{color:#c33;font-size:12px}}
table{{border-collapse:collapse;margin:8px 0}} td,th{{border:1px solid var(--line);padding:2px 8px}}
.hide{{display:none}}
</style>
<h1>Sprite triage</h1>
<p>Sheets listed by their first check; unflagged sheets last. These are pointers for a person to confirm, not reviews.
{fit["reviews"]} reviews describe the published art; {fit["changed_since_review"]} sheets changed after their review.</p>
<table><tr><th>check</th><th>reviewed and flagged</th><th>their mean score</th><th>mean of the rest</th></tr>{checks}</table>
<p>Show only: {buttons} <label><input type="checkbox" id="unreviewed"> not yet reviewed</label>
<label><input type="checkbox" id="changed"> changed since reviewed</label></p>
<div class="grid">{''.join(cards)}</div>
<script>
const boxes=[...document.querySelectorAll('input[value]')],un=document.getElementById('unreviewed'),
ch=document.getElementById('changed');
function apply(){{const want=boxes.filter(b=>b.checked).map(b=>b.value);
for(const c of document.querySelectorAll('.card')){{const f=c.dataset.flags.split(' ');
c.classList.toggle('hide',(want.length&&!want.some(w=>f.includes(w)))||(un.checked&&c.dataset.reviewed==='1')
||(ch.checked&&c.dataset.changed!=='1'));}}}}
[...boxes,un,ch].forEach(b=>b.addEventListener('change',apply));
</script>"""


def cli(repo: Path, args) -> int:
    out = args.out or repo / ".agent" / "sprite_triage"
    report = run(repo, out, categories=tuple(args.category or PROP_CATEGORIES), names=tuple(args.target or ()),
                 jobs=args.jobs, python=args.renderer_python)
    rows = report["rows"]
    if args.json:
        print(json.dumps(report["agreement"], indent=2))
        return 0
    fit = report["agreement"]
    print(f"{len(rows)} sheets; {sum(1 for r in rows if r['flags'])} flagged; {len(report['unpublished'])} unpublished")
    print(f"{fit['reviews']} reviews describe the published art; {fit['changed_since_review']} sheets changed after their review")
    for c, s in fit["checks"].items():
        print(f"  {c:<13} flagged {s['flagged']:>3} reviewed; mean {s['mean_flagged']} vs {s['mean_unflagged']}")
    counts = {c: sum(1 for r in rows if c in r["flags"]) for c in CHECKS}
    print("flags over all sheets: " + ", ".join(f"{c} {n}" for c, n in counts.items()))
    print(f"wrote {out / 'index.html'}")
    return 0
