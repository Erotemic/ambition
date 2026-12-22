"""Triage of published sprite art: mechanical checks for the problems that
asset reviews most often ask to fix, ranked for a person (or, later, a vision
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

The predicted score starts from the mean review score of the generator module
(less the target's own review) and is adjusted by a ridge fit of the checks to
the reviews. ``evaluate`` measures that prediction on reviews it did not see.
"""

from __future__ import annotations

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
CHECKS = ("composite", "giant_texture", "duplicate", "variant", "living", "static_flame", "baked_glow", "low_detail")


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
            "frames": sum(r["frames"] for r in layout["rows"]),
            "animated_frames": max((r["frames"] for r in rows), default=0)}
    return crop, info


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


# --- prediction -------------------------------------------------------------------

#: A check with fewer reviewed examples than this is shown but not weighted:
#: two reviews cannot say how much it matters.
MIN_EXAMPLES = 5


def _features(row: dict, prior: float, checks) -> list[float]:
    return [1.0, prior] + [1.0 if c in row["flags"] else 0.0 for c in checks]


def _ridge(x: np.ndarray, y: np.ndarray, lam: float = 2.0) -> np.ndarray:
    penalty = lam * np.eye(x.shape[1])
    penalty[0, 0] = 0.0
    return np.linalg.solve(x.T @ x + penalty, x.T @ y)


def module_prior(row: dict, by_module: dict, overall: float, *, exclude_self: bool) -> float:
    scores = [s for t, s in by_module.get(row["module"], []) if not (exclude_self and t == row["target"])]
    # Shrink a module with few reviews toward the overall mean.
    k = 2.0
    return (sum(scores) + k * overall) / (len(scores) + k)


def predict(rows: list[dict]) -> dict:
    """Fill ``predicted`` on every row; return the fit and its held-out quality."""
    reviewed = [r for r in rows if r.get("review") is not None and r.get("area")]
    if len(reviewed) < 10:
        for r in rows:
            r["predicted"] = None
        return {"reviews": len(reviewed), "note": "too few reviews to fit"}
    overall = statistics.mean(r["review"] for r in reviewed)
    by_module: dict[str, list] = {}
    for r in reviewed:
        by_module.setdefault(r["module"], []).append((r["target"], r["review"]))
    used = [c for c in CHECKS if sum(c in r["flags"] for r in reviewed) >= MIN_EXAMPLES]
    x = np.asarray([_features(r, module_prior(r, by_module, overall, exclude_self=True), used) for r in reviewed])
    y = np.asarray([r["review"] for r in reviewed])
    # Held out: refit without each review (its module mean already excludes it).
    held = np.asarray([x[i] @ _ridge(np.delete(x, i, 0), np.delete(y, i)) for i in range(len(y))])
    weights = _ridge(x, y)
    for r in rows:
        if not r.get("area"):
            r["predicted"] = None
            continue
        prior = module_prior(r, by_module, overall, exclude_self=False)
        r["predicted"] = round(float(np.clip(np.asarray(_features(r, prior, used)) @ weights, 1.0, 10.0)), 2)
    base = np.asarray([module_prior(r, by_module, overall, exclude_self=True) for r in reviewed])
    return {
        "reviews": len(y),
        "weights": dict(zip(["intercept", "module_mean"] + used, np.round(weights, 3).tolist())),
        "unweighted_checks": [c for c in CHECKS if c not in used],
        "held_out_mae": round(float(np.abs(held - y).mean()), 3),
        "module_mean_only_mae": round(float(np.abs(base - y).mean()), 3),
        "overall_mean_mae": round(float(np.abs(overall - y).mean()), 3),
        "held_out_rank_correlation": round(_spearman(held, y), 3),
        "checks": {c: _check_summary(reviewed, c) for c in CHECKS},
    }


def _spearman(a: np.ndarray, b: np.ndarray) -> float:
    ra, rb = np.argsort(np.argsort(a)), np.argsort(np.argsort(b))
    return float(np.corrcoef(ra, rb)[0, 1])


def _check_summary(reviewed: list[dict], check: str) -> dict:
    hit = [r["review"] for r in reviewed if check in r["flags"]]
    miss = [r["review"] for r in reviewed if check not in r["flags"]]
    return {"flagged": len(hit), "mean_flagged": round(statistics.mean(hit), 2) if hit else None,
            "mean_unflagged": round(statistics.mean(miss), 2) if miss else None}


# --- inputs and outputs -----------------------------------------------------------

def review_scores(repo: Path) -> dict[str, dict]:
    from .reviews import Store
    found = {}
    for _path, data in Store(repo).load(problems=[]):
        generator = (data.get("subject") or {}).get("generator") or ""
        current = data.get("current") or {}
        if generator.startswith("target:") and current.get("score") is not None:
            found[generator[len("target:"):]] = {"score": float(current["score"]), "notes": current.get("notes") or ""}
    return found


def run(repo: Path, out: Path, *, categories=("props",), names=(), jobs: int = 8, python: str | None = None) -> dict:
    import sys
    from .generators import renderer_targets
    from .paths import library_path
    sys.path.insert(0, str(repo / "scripts"))
    from lib.art_publication import store

    targets, warnings = renderer_targets(repo, python)
    publication = store(library_path(repo))
    selected = publication.selected()["bundles"] if publication else {}
    wanted = [n for n, t in sorted(targets.items()) if t.get("category") in categories and (not names or n in names)]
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
        review = reviews.get(r["target"])
        r["review"] = review["score"] if review else None
        r["review_notes"] = review["notes"] if review else ""
        r["flags"] = flag(r, dupes=dupes, words=words, low=low, frames=frames) if r.get("area") else {}
        r["duplicates"] = dupes.get(r["target"], [])[:5]
        r.pop("signature", None)
    fit = predict(rows)
    rows.sort(key=lambda r: (r["predicted"] is None, r["predicted"] if r["predicted"] is not None else 0.0, r["target"]))
    report = {"schema": "ambition.sprite_triage.v1", "categories": list(categories), "fit": fit,
              "thresholds": {"low_detail": low}, "unpublished": missing, "warnings": warnings, "rows": rows}
    (out / "triage.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
    (out / "index.html").write_text(page(report))
    return report


def page(report: dict) -> str:
    fit = report["fit"]
    cards = []
    for r in report["rows"]:
        flags = "".join(f'<li class="f-{c}"><b>{c}</b> {html.escape(why)}</li>' for c, why in r["flags"].items())
        review = (f'<div class="rev">Reviewed {r["review"]:g}: {html.escape(r["review_notes"][:160])}</div>'
                  if r["review"] is not None else "")
        pred = "—" if r.get("predicted") is None else f'{r["predicted"]:.1f}'
        error = f'<div class="err">{html.escape(r["error"])}</div>' if r.get("error") else ""
        thumb = f'<img loading="lazy" src="thumbs/{html.escape(r["target"])}.png" alt="">' if r.get("area") else ""
        cards.append(
            f'<div class="card" data-flags="{" ".join(r["flags"])}" data-reviewed="{int(r["review"] is not None)}">'
            f'<div class="img">{thumb}</div><div class="meta"><div class="name">{html.escape(r["target"])}</div>'
            f'<div class="mod">{html.escape(r["module"])} · predicted {pred}</div>{review}<ul>{flags}</ul>{error}</div></div>')
    buttons = "".join(f'<label><input type="checkbox" value="{c}"> {c}</label>' for c in CHECKS)
    summary = html.escape(json.dumps({k: v for k, v in fit.items() if k != "checks"}))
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
<p>Mechanical checks ranked by predicted review score, lowest first. These are pointers for a person to confirm, not reviews.</p>
<p><code>{summary}</code></p>
<table><tr><th>check</th><th>reviewed and flagged</th><th>their mean score</th><th>mean of the rest</th></tr>{checks}</table>
<p>Show only: {buttons} <label><input type="checkbox" id="unreviewed"> not yet reviewed</label></p>
<div class="grid">{''.join(cards)}</div>
<script>
const boxes=[...document.querySelectorAll('input[value]')],un=document.getElementById('unreviewed');
function apply(){{const want=boxes.filter(b=>b.checked).map(b=>b.value);
for(const c of document.querySelectorAll('.card')){{const f=c.dataset.flags.split(' ');
c.classList.toggle('hide',(want.length&&!want.some(w=>f.includes(w)))||(un.checked&&c.dataset.reviewed==='1'));}}}}
[...boxes,un].forEach(b=>b.addEventListener('change',apply));
</script>"""


def cli(repo: Path, args) -> int:
    out = args.out or repo / ".agent" / "sprite_triage"
    report = run(repo, out, categories=tuple(args.category or ["props"]), names=tuple(args.target or ()),
                 jobs=args.jobs, python=args.renderer_python)
    rows = report["rows"]
    if args.json:
        print(json.dumps(report["fit"], indent=2))
        return 0
    fit = report["fit"]
    print(f"{len(rows)} sheets; {sum(1 for r in rows if r['flags'])} flagged; {len(report['unpublished'])} unpublished")
    if "held_out_mae" in fit:
        print(f"reviews {fit['reviews']}: held-out error {fit['held_out_mae']} (module mean only {fit['module_mean_only_mae']}, "
              f"overall mean {fit['overall_mean_mae']}); held-out rank correlation {fit['held_out_rank_correlation']}")
        for c, s in fit["checks"].items():
            print(f"  {c:<13} flagged {s['flagged']:>3} reviewed; mean {s['mean_flagged']} vs {s['mean_unflagged']}")
    counts = {c: sum(1 for r in rows if c in r["flags"]) for c in CHECKS}
    print("flags over all sheets: " + ", ".join(f"{c} {n}" for c, n in counts.items()))
    print(f"wrote {out / 'index.html'}")
    return 0
