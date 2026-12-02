"""Each character's lineage and the authorship of its generator, from the
sprite renderer's design history
(`tools/ambition_sprite2d_renderer/design_history/`).

The design history owns the lineages (`lineages.yaml`), the join from a
catalog id or a target to a lineage, and the authorship measure (`git blame`
of the generator files, each line attributed by its commit). This module only
calls it and puts the result on asset rows and the lineage index. It copies
cached historical images and frames their thumbnails. It does not run an old
renderer (`python -m design_history build <lineage>` prepares that cache).

The history store (`python -m design_history fetch`) holds the commits from
before the active renderer repository. Without it, the renderer checkout is
the only source: eras from the older stretches show their commit and label
only, and lines that came through an import count as unknown.
"""

from __future__ import annotations

import json
import hashlib
import shutil
from pathlib import Path
from typing import Any

from . import sources, thumbs


def matching_lineages(lineages: dict, *, targets=(), products=()) -> list[str]:
    """Use product claims when one publisher serves distinct characters."""
    targets, products = set(targets), set(products)
    found = []
    for name, spec in lineages.items():
        if "current_products" in spec:
            matches = products.intersection(spec["current_products"])
        else:
            ids = set(spec.get("ids", []))
            ids.update(era["id"] for era in spec.get("eras", []) if era.get("id"))
            ids.update(target for group in spec.get("forms", {}).values() for target in group)
            matches = targets.intersection(ids)
        if matches:
            found.append(name)
    return found


def _design_history(repo: Path):
    history = sources.design_history_dir(repo)
    renderer = history.parent
    if not (history / "lineages.yaml").is_file():
        return None, renderer
    import design_history.authorship as authorship  # noqa: PLC0415
    import design_history.characters as characters  # noqa: PLC0415
    import design_history.stills as stills  # noqa: PLC0415
    import design_history.store as store  # noqa: PLC0415
    import design_history.variations as variations  # noqa: PLC0415
    import design_history.view as view  # noqa: PLC0415

    return (authorship, characters, stills, store, view, variations), renderer


def attach(repo: Path, out: Path, assets: dict[str, Any], rows: dict[str, dict], targets: dict[str, Any],
           *, authorship: bool = False, previews: bool = True, log=print) -> tuple[dict, list[str]]:
    """Set `lineages` (the lineages of each sheet asset, with eras) and
    `authorship` (who wrote its generator now) on the catalog `rows`.
    Return visual lineage records and warnings."""
    modules, renderer = _design_history(repo)
    if modules is None:
        return {}, ["design history unavailable: tools/ambition_sprite2d_renderer/design_history is absent"]
    authorship_mod, characters, stills, store_mod, view, variations_mod = modules
    import yaml  # noqa: PLC0415

    warnings: list[str] = []
    lineages = yaml.safe_load((renderer / "design_history" / "lineages.yaml").read_text(encoding="utf-8"))["lineages"]
    join = characters.join(lineages, repo)
    current = set(targets)
    clip_names: dict[str, set[str]] = {}
    for record in rows.values():
        layout = record.get("layout")
        generator = record.get("generator") or ""
        if layout and generator.startswith("target:"):
            target = generator.removeprefix("target:")
            clip_names.setdefault(target, set()).update(clip["name"] for clip in layout.get("rows", ()))
    shipped: dict[str, list[dict]] = {}
    for row in join.rows.values():
        if row.generation is None:
            continue
        name, revision = row.generation
        spec = lineages.get(name, {})
        era = next((era for era, _ in characters.visual_eras(spec)
                    if era.get("commit") == revision and era.get("review")), None)
        if era is None:
            warnings.append(f"Skin {row.id} requires a reviewed era at {name}/{revision}.")
            continue
        target = characters.era_target(spec, era, current)
        base = join.rows.get(row.form_of)
        if target not in row.sheets or base is None or base.id != spec.get("character_id"):
            warnings.append(f"Skin {row.id} must use the sheet and character of {name}/{revision}.")
            continue
        skin: dict[str, Any] = {
            "id": row.id, "display": row.display_name, "target": target, "commit": revision,
        }
        base_clips = set().union(*(clip_names.get(sheet, ()) for sheet in base.sheets))
        skin_clips = clip_names.get(target)
        if base_clips and skin_clips:
            skin["fallback_rows"] = sorted(clip for clip in base_clips - skin_clips if not clip.endswith("~mirrored"))
        shipped.setdefault(name, []).append(skin)

    store = store_mod.default_store()
    has_archive = store.exists() and any(
        store_mod.have_ref(store, segment.ref) for segment in store_mod.SEGMENTS if segment.name != "R1"
    )
    has_store = has_archive or (store.exists() and store_mod.have_ref(store, "refs/active"))
    if has_store and authorship:
        # The eras of the last few weeks are commits of the active checkouts:
        # bring the store's active refs up to them (a local fetch).
        try:
            store_mod.fetch(store, active_ambition=repo if (repo / ".git").exists() else None,
                            active_renderer=renderer if (renderer / ".git").exists() else None)
        except Exception as ex:  # noqa: BLE001 - an older store still shows the older eras
            warnings.append(f"design history: could not refresh the history store: {ex}")
    local = renderer if (renderer / ".git").exists() else None
    if not has_archive:
        warnings.append("design history: no history store; eras before the active renderer show no authorship "
                        "(run `python -m design_history fetch` in tools/ambition_sprite2d_renderer)")
    git_dir = store if has_store else local
    needs_ledger = authorship or any("art_origin" in spec for spec in lineages.values())
    ledger = store_mod.load_ledger(store) if has_store and needs_ledger else {}
    cache = stills.default_cache()
    blamer = authorship_mod.Blamer(git_dir, cache, ledger, local=local) if git_dir and authorship else None
    head = store_mod.git(local, "rev-parse", "HEAD", check=False).strip() if local else ""

    records = {}
    record_dir = repo / "crates" / "ambition_platformer2d_actor" / "asset_provenance" / "sprites"
    for path in sorted(record_dir.glob("*.json")) if authorship and record_dir.is_dir() else []:
        try:
            records[path.stem] = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue

    views: dict[str, dict] = {}
    still_dir = out / "lineage"
    maintained_path = renderer / 'ambition_sprite2d_renderer/data/lineage_variants.yaml'
    maintained = yaml.safe_load(maintained_path.read_text()).get('variants', {}) if maintained_path.is_file() else {}
    prepared_path = renderer / 'generated/review/lineage_variants/manifest.json'
    try:
        prepared = {row['id']: row for row in json.loads(prepared_path.read_text()).get('variants', [])}
    except (OSError, ValueError):
        prepared = {}
    surveyed = variations_mod.load()

    copied: dict[Path, tuple[str, str | None]] = {}

    def copy_still(src: Path) -> tuple[str, str | None]:
        if src in copied:
            return copied[src]
        still_dir.mkdir(parents=True, exist_ok=True)
        digest = hashlib.sha256(src.read_bytes()).hexdigest()[:24]
        dest = still_dir / f"{src.stem}-{digest}.png"
        if not dest.exists():
            shutil.copyfile(src, dest)
        preview = still_dir / f"{digest}-subject-v1.webp"
        if previews and not preview.exists():
            from PIL import Image
            from design_history.progression import character_bbox
            with Image.open(src) as source:
                image = source.convert("RGBA")
            box = character_bbox(image)
            if box:
                image = image.crop(box)
            camera = thumbs.subject_camera(image, None, None)
            thumbs._save(thumbs.subject_frame(image, camera, thumbs.THUMB), preview)
        result = (f"lineage/{dest.name}", f"lineage/{preview.name}" if preview.exists() else None)
        copied[src] = result
        return result

    def lineage(name: str) -> dict:
        if name not in views:
            record = view.lineage_view(name, lineages[name], store=git_dir, local=local, cache=cache, blamer=blamer,
                                       current=current, ledger=ledger, include_attribution=authorship, catalog=join.rows)
            record["shipped_skins"] = shipped.get(name, [])
            for era in record["eras"]:
                for item in (era, *era.get("revisions", [])):
                    if src := item.get("still"):
                        item["still"], item["preview"] = copy_still(Path(src))
            # Every variation the survey drew (`variations.yaml`), by track.
            tracks = []
            for track, row in ((surveyed.get(name) or {}).get("tracks") or {}).items():
                looks = []
                for v in row.get("variations") or []:
                    pick = lineages[name].get("pick")
                    png, state = stills.cached_reference(cache, v["commit"], row["ids"], pick)
                    original, preview = copy_still(png) if png else (None, None)
                    looks.append(dict(v, still=original, preview=preview, pick=pick, render=state,
                        attribution_note="Recorded survey label. Model and version were not verified in this build; unsigned and date-based labels are inferred."))
                tracks.append({"track": track, "candidates": row.get("candidates"), "failed": row.get("failed"), "variations": looks})
            record["tracks"] = tracks
            record['maintained'] = []
            for key, spec in maintained.items():
                if spec['lineage'] != name:
                    continue
                ready = prepared.get(key, {})
                if ready.get('source') != spec['source']:
                    ready = {}
                image = Path(ready['image']) if ready.get('state') == 'ready' and ready.get('image') else None
                original, preview = copy_still(image) if image and image.is_file() else (None, None)
                record['maintained'].append(dict(spec, id=key, still=original, preview=preview,
                    state='ready' if original else ready.get('state', 'missing'), failure=ready.get('failure')))

            views[name] = record
        return views[name]

    linked = 0
    for aid, asset in assets.items():
        row = rows.get(aid)
        gid = asset.generator or ""
        if row is None:
            continue
        target = gid.split(":", 1)[1] if gid.startswith("target:") else ""
        found = [(n, f"target {target}") for n in matching_lineages(lineages, targets=[target], products=row["products"])]
        character_ids = row.get("character_ids") or [row.get("character_id")]
        for character_id in filter(None, character_ids):
            found += [h for h in join.find(character_id)
                      if "current_products" not in lineages[h[0]] and h[0] not in {n for n, _ in found}]
        if found:
            row["lineages"] = [dict(lineage(n), found_via=via) for n, via in found]
            linked += 1
        if blamer is not None and head and targets.get(target, {}).get("category") == "characters":
            files = authorship_mod.specific_inputs(records, target)
            how = "record"
            if not files:
                spec = {"ids": [target]}
                _, files, how = authorship_mod.era_generator(local, head, "", spec, {}, current)
            who = blamer.authorship(head, files, "named" if how == "record" else how).as_dict()
            who["files_from"] = "provenance record inputs" if how == "record" else f"file names ({how})"
            row["authorship"] = who
    for name in lineages:
        lineage(name)
    log(f"lineages: {linked} assets link to a lineage ({len(views)} lineages, {len(copied)} historical images)")
    return views, warnings
