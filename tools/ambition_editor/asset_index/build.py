"""Build the art index and the offline inspector page.

    python -m asset_index build [--out DIR] [--jobs N] [--no-previews] [--open]

Writes the inspector, catalog and previews to `DIR`
(default `.agent/asset_inspector/`, git-ignored). The page uses relative links
and loads the catalog as scripts. It can open directly from disk.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import subprocess
import sys
import time
import webbrowser
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

from . import SCHEMA, assets as assets_mod, breakable_sounds, catalog_page, characters, categories, character_sounds, chronology, diagnostics, generators, kinds, lineage, published_art, reference_art, related, thumbs, usage, inventory, reviews, sheets, sources
from .paths import forget_roots, library_path, relative_url, replace_generated_file, repo_root, roots
from .scan import HashCache, scan
from .page import copy as copy_page


def _git(repo: Path, *args: str) -> str:
    done = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    return done.stdout.strip()


def build(
    repo: Path,
    out: Path,
    *,
    jobs: int = 4,
    previews: bool = True,
    prune: bool = False,
    python: str | None = None,
    targets: dict[str, Any] | None = None,
    lineages: bool = False,
    profile: str = "ambition",
    binary: Path | None = None,
    manifest: Path | None = None,
    deep: bool = False,
    runtime_path: Path | None = None,
    cargo: bool = False,
    log=print,
) -> dict[str, Any]:
    """Index the art of `repo` into `out`. `targets` stands in for the
    renderer registry (`list --json`), for a test."""
    started = time.perf_counter()
    out.mkdir(parents=True, exist_ok=True)

    def step(message: str) -> None:
        log(f"[{time.perf_counter() - started:6.1f}s] {message}")

    forget_roots()
    hashes = HashCache(out / "hash_cache.json", deep=deep)
    step("scanning the art roots")
    art_roots = roots(repo)
    from concurrent.futures import ThreadPoolExecutor
    pool = ThreadPoolExecutor(max_workers=3)
    product_report = pool.submit(sources.products, repo, python, deep=deep) if targets is None else None
    prepared = pool.submit(sources.content, repo, profile, out, binary, cargo=cargo, log=log) if targets is None else None
    family_report = pool.submit(kinds.family_status, repo)
    pool.shutdown(wait=False)
    products = scan(art_roots, hashes)
    # Keep the digests now: a later failure must not make the next build rehash every file.
    hashes.save()
    step(f"{len(products)} files; reading the generators")
    warnings: list[str] = []
    inspection = None
    if product_report is not None and prepared is not None:
        report = product_report.result()
        if not prepared.done():
            step("waiting for the content check")
        inspection = inventory.collect(repo, out, profile=profile, runtime_path=runtime_path, product_report=report,
                                       prepared=prepared.result(), dates=True)
        if inspection["profile"]["state"] != "available":
            # The art, generators and lineages still index; the page names the problem and its fix.
            problem = inspection["profile"].get("warnings") or ["The content inspection tool is unavailable."]
            log("NOTICE: the character catalog is unavailable; indexing the art without it.\n  " + "\n  ".join(problem))
        targets = {uid[7:]: dict(unit["generator"], root=unit["root"], outputs=unit["required"] + unit["optional"])
                   for uid, unit in inspection["units"].items() if uid.startswith("target:")}
        warnings = inspection["warnings"]
    ev = generators.load_evidence(repo, targets, inspection["units"] if inspection else None)
    ev.warnings += warnings
    actor_targets: dict[str, str] = {}
    step("grouping assets and reading sidecars")
    # Sheet keys named by actor sidecars (`renderer_target`) inform resolution.
    generators.resolve(products, ev, actor_targets)
    assets = assets_mod.group(products, ev.generators)
    sidecars = sheets.SidecarCache(None if deep else out / "sidecar_cache.json")
    assets_mod.read_sidecars(assets, products, sidecars)
    sidecars.save()
    if inspection is not None:
        sheets.use_runtime_layouts(assets, products, inspection)
        sheets.use_catalog_poses(assets, inspection)
    for asset in assets.values():
        actor = asset.data.get("actor") or {}
        if actor.get("renderer_target"):
            actor_targets[asset.name] = actor["renderer_target"]
    if actor_targets:
        unresolved = {k: v for k, v in products.items() if v.provenance.get("confidence") == "unknown"}
        generators.resolve(unresolved, ev, actor_targets)
        for asset in assets.values():
            assets_mod.rate(asset, products)

    step("reading where the game uses each asset")
    index = usage.Index(assets, products)
    content, tables = usage.content_uses(repo, index)
    placements, unresolved_ldtk = usage.ldtk_uses(repo, index, tables)
    literals = usage.rust_literals(repo, index)
    used = {u["asset"] for u in content} | {p["asset"] for p in placements} | {u["asset"] for u in literals}

    preview_errors: list[str] = []
    step("previews" + ("" if previews else " (named only; --no-previews)"))
    preview_errors = thumbs.plan_and_draw(out, products, assets, jobs, draw=previews)
    if prune:
        step(f"pruned {thumbs.prune(out, products, assets)} previews the index no longer names")

    step("diagnostics")
    found = diagnostics.findings(repo, products, assets, ev, hashes, used)
    found += [{"code": "preview-failed", "severity": "info", "subject": e.split(":", 1)[0], "message": e} for e in preview_errors]
    for asset in assets.values():
        for error in asset.data.get("errors", []):
            found.append({"code": "sidecar-error", "severity": "warn", "subject": asset.id, "message": error, "asset": asset.id})
    found += [{"code": "ldtk-unresolved", "severity": "info", "subject": f"{u['field']}={u['value']}", "message": f"{u['count']} placement(s) in {u['world']} name no asset the index can resolve.", **u} for u in unresolved_ldtk]

    catalog = _catalog(repo, out, products, assets, ev, content + literals, placements, found)
    reference_art.annotate(repo, catalog["assets"], products, step)
    if inspection is not None:
        catalog["inventory"] = inspection
        _apply_prepared_identities(catalog["assets"], inspection)
    step("visual lineages" + (" and authorship" if lineages else " (cached history)"))
    catalog["lineages"], history_warnings = lineage.attach(repo, out, assets, catalog["assets"], targets,
                                                        authorship=lineages, previews=previews, log=log)
    for warning in history_warnings:
        catalog["findings"].append({"code": "lineage-warning", "severity": "info", "subject": "design history", "message": warning})
    step("related assets")
    related.relate(catalog["assets"], catalog["generators"], repo)
    step("music, sound, fonts and worlds")
    try:
        families = family_report.result()
    except Exception as error:  # noqa: BLE001 - the overview names it; the items still index
        families = {"libraries": [], "notice": f"{type(error).__name__}: {error}"}
    catalog["families"] = families
    pack = sources.pack_dir(repo, profile)
    catalog.update(kinds.collect(repo, out, hashes, pack=pack, families=families, log=log))
    procedural = character_sounds.procedural_sounds(pack, library_path(repo).parent)
    try:
        breakable_sounds.attach(repo, pack, catalog["assets"], catalog["items"], index, procedural)
    except (OSError, ValueError, KeyError) as error:
        worlds = catalog["kinds"].get("world")
        if worlds:
            worlds["notices"].append(f"Breakable sounds are unavailable: {error}")
        log(f"NOTICE: breakable sounds are unavailable: {error}")
    if inspection is not None:
        step("the sounds of each character")
        try:
            character_sounds.attach(repo, pack, inspection["identities"], catalog["items"], procedural)
        except (OSError, ValueError) as error:
            log(f"NOTICE: the sounds of the characters are unknown: {error}")
    catalog["categories"] = categories.categorize(catalog)
    chronology.attach_asset_dates(catalog)
    catalog["reviews"] = reviews.snapshot(repo, catalog)
    hashes.save()
    catalog["build_seconds"] = round(time.perf_counter() - started, 1)
    from .preflight import Context
    catalog["preflight_context"] = Context.resolve(
        repo, profile=profile, binary=binary, python=python, manifest=manifest,
    ).describe()
    saved_catalog = _for_page(catalog)
    text = json.dumps(saved_catalog, separators=(",", ":"), sort_keys=True)
    text = text.replace("<", "\\u003c").replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")
    replace_generated_file(out / "catalog.js", f"window.ART_CATALOG = {text};\n".encode())
    catalog_page.write(out, saved_catalog, prune=prune)
    selection = (inspection or {}).get("publication", {})
    if "bundles" in selection:
        published_art.write_indexed(out, selection)
    copy_page(out, saved_catalog["preflight_context"])
    from .workbench import write_tools
    write_tools(repo, out)
    step(f"wrote {out / 'index.html'} ({len(assets)} assets, {len(products)} files, {len(found)} findings)")
    return catalog


def _for_page(catalog: dict[str, Any]) -> dict[str, Any]:
    """Remove publication file lists and reduced-tier action maps.

    The browser uses the full-tier action maps. CLI status queries use the
    full report.
    """
    inventory = catalog.get("inventory") or {"units": {}}
    units = {}
    for uid, unit in inventory.get("units", {}).items():
        unit = dict(unit)
        if isinstance(unit.get("publication"), dict):
            unit["publication"] = {k: v for k, v in unit["publication"].items() if k != "files"} | {"file_count": len(unit["publication"].get("files", {}))}
        unit["published"] = [sheet if sheet.get("tier") == "full" else {k: v for k, v in sheet.items() if k not in ("actions", "bindings")}
                             for sheet in unit.get("published", [])]
        units[uid] = unit
    publication = inventory.get("publication") or {}
    slim = dict(inventory, units=units, publication={"generation": publication.get("generation"), "file_count": len(publication.get("files", {}))},
                # The page lists only the products no producer claims.
                local_products=[row for row in inventory.get("local_products", []) if row.get("registration") in ("unregistered", "unknown")])
    # Store each relative folder once in the saved catalog.
    folders: dict[str, int] = {}
    products = {}
    for path, row in catalog.get("products", {}).items():
        href = row.get("href") or ""
        folder, _, name = href.rpartition("/")
        if folder:
            row = dict(row, href=f"~{folders.setdefault(folder, len(folders))}/{name}")
        products[path] = row
    return dict(catalog, inventory=slim, products=products, href_folders=list(folders))


def _describe(value: Any) -> str | None:
    """An actor's description as text: a structured authoring description
    (`parody_of`, `concept`, ...) gives its concept and whom it parodies."""
    if isinstance(value, dict):
        text = value.get("concept") or value.get("summary") or ""
        return f"{text} (A parody of {value['parody_of']}.)" if value.get("parody_of") else text or None
    return value


def _apply_prepared_identities(assets: dict, inspection: dict) -> None:
    """Join the cast to the assets by the exact sheet each character wears."""
    by_manifest: dict[str, list[dict]] = defaultdict(list)
    for identity in inspection["identities"].values():
        if manifest := identity["catalog"].get("manifest"):
            by_manifest[manifest].append(identity)

    for asset in assets.values():
        identities = [identity for product in asset["products"] for identity in by_manifest.get(product, ())]
        unit = inspection["units"].get(asset.get("generator"))
        if unit:
            asset["inspection_unit"] = unit["id"]
            unit.setdefault("assets", []).append(asset["id"])
        asset["identities"] = [identity["key"] for identity in identities]
        if not identities:
            continue
        asset["art_label"] = asset["display"]
        asset["character_ids"] = list(dict.fromkeys(identity["id"] for identity in identities))
        asset["character_id"] = asset["character_ids"][0] if len(asset["character_ids"]) == 1 else None
        asset["display"] = " / ".join(dict.fromkeys(identity["display"] for identity in identities))
        asset["tags"] = sorted(set(asset["tags"]).union(
            tag for identity in identities for tag in identity["catalog"].get("tags", [])
        ))
        for identity in identities:
            row = identity["catalog"].get("rest_row")
            cover = (asset.get("layout") or {}).get("covers", {}).get(row, asset.get("cover"))
            identity["preview"] = {"asset": asset["id"], "row": row, "cover": cover}


def _catalog(repo: Path, out: Path, products, assets, ev, uses, placements, found) -> dict[str, Any]:
    to_repo = os.path.relpath(repo, out)
    uses_by: dict[str, list] = defaultdict(list)
    for u in uses:
        uses_by[u["asset"]].append({k: v for k, v in u.items() if k != "asset"})
    places_by: dict[str, list] = defaultdict(list)
    for p in placements:
        places_by[p["asset"]].append({k: v for k, v in p.items() if k != "asset"})
    finds_by: Counter = Counter(f.get("asset") for f in found if f.get("asset"))

    gen_assets: dict[str, set] = defaultdict(set)
    for asset in assets.values():
        if asset.generator:
            gen_assets[asset.generator].add(asset.id)
    gens = {}
    for gid, g in ev.generators.items():
        record = ev.records.get(gid)
        row = dict(g)
        if record:
            row["basis"] = record.get("basis")
            row["inputs"] = [i["path"] for i in record.get("inputs", [])]
            row["renderer"] = record.get("renderer")
            row["written_at"] = record.get("written_at")
            row["cache_key"] = record.get("cache_key")
        row["assets"] = sorted(gen_assets.get(gid, ()))
        gens[gid] = row

    asset_rows = {}
    for asset in assets.values():
        data = asset.data
        actor = data.get("actor") or {}
        layout = data.get("layout")
        if layout:
            layout = {k: v for k, v in layout.items() if k not in ("rows",)} | {
                "rows": [{k: v for k, v in r.items() if k != "rects"} for r in layout["rows"]]
            }
        portraits = data.get("portraits")
        if portraits:
            portraits = {"default": portraits["default"], "clips": {n: {"thumb": c.get("thumb"), "frames": len(c["rects"]), "ms": c["ms"]} for n, c in portraits["clips"].items()}}
        frames = sum(r["frames"] for r in (layout or {}).get("rows", []))
        asset_rows[asset.id] = {
            "id": asset.id,
            "family": asset.family,
            "name": asset.name,
            "display": actor.get("art_label") or asset.name,
            "generator": asset.generator,
            "regen": generators.regen_command(asset.generator, ev.generators.get(asset.generator)),
            "confidence": asset.confidence,
            "weakest": data.get("weakest"),
            "cover": asset.cover,
            "products": sorted(asset.products),
            "character_id": actor.get("character_id"),
            "tags": actor.get("tags", []),
            "description": _describe(actor.get("description")) or _describe((layout or {}).get("description")),
            "lineage": actor.get("lineage"),
            "layout": layout,
            "portraits": portraits,
            "parts": data.get("parts"),
            "body_rig": data.get("body_rig"),
            "uses": uses_by.get(asset.id, []),
            "placements": places_by.get(asset.id, []),
            "findings": finds_by.get(asset.id, 0),
            "animations": len((layout or {}).get("rows", [])),
            "frames": frames,
            "bytes": sum(products[p].bytes for p in asset.products),
            "errors": data.get("errors", []),
            "references": [{"kind": r["kind"], "label": r["label"], "bytes": r["bytes"], "href": os.path.relpath(r["file"], out)}
                           for r in (ev.records.get(asset.generator) or {}).get("references", [])],
        }

    product_rows = {}
    for path, p in products.items():
        prov = p.provenance
        if prov.get("confidence") == "derived":
            # A tier copy: the page names the source; its evidence is the same sentence each time.
            prov = {"confidence": "derived", "derived_from": prov.get("derived_from"), "generator": prov.get("generator")}
        product_rows[path] = {
            "asset": p.asset,
            "role": p.role,
            "tier": p.root.tier,
            "bytes": p.bytes,
            "size": list(p.size) if p.size else None,
            "sha256": p.sha256,
            "thumb": p.thumb,
            "href": relative_url(p.file, out) if p.root.origin == "reference" else os.path.relpath(p.file, out),
            "mtime": int(p.mtime),
            "provenance": prov,
        }

    coverage: dict[str, Counter] = defaultdict(Counter)
    for p in products.values():
        coverage[p.root.of or p.root.name][p.provenance.get("confidence", "unknown")] += 1
    return {
        "schema": SCHEMA,
        "built_at": dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat(),
        "repo_commit": _git(repo, "rev-parse", "HEAD"),
        "renderer_commit": _git(repo / "tools" / "ambition_sprite2d_renderer", "rev-parse", "HEAD"),
        "repo_href": to_repo,
        # For editor links (`vscode://file/...`); the page never reads the disk itself.
        "repo_abs": str(repo),
        "coverage": {k: dict(v) for k, v in sorted(coverage.items())},
        "generators": gens,
        "assets": asset_rows,
        "products": product_rows,
        "findings": found,
    }


def main(argv: list[str] | None = None) -> int:
    from . import transform_gifs

    parser = argparse.ArgumentParser(prog="asset_index", description=__doc__.split("\n", 1)[0])
    sub = parser.add_subparsers(dest="command", required=True)
    storage = sub.add_parser("storage", help="report catalog chunk storage without rebuilding")
    storage.add_argument("--out", type=Path)
    storage.add_argument("--apply", action="store_true", help="remove chunks outside the last two indexes")
    pre = sub.add_parser("preflight", help="list or prepare the generated products a world, room, or character needs")
    for selector in ("world", "room", "character", "effect"):
        pre.add_argument("--" + selector, action="append", default=[])
    pre.add_argument("--purpose", choices=("play", "capture", "headless"), default="play")
    pre.add_argument("--missing-only", action="store_true", help="show only completely missing required products")
    pre.add_argument("--generate-missing", action="store_true", help="generate completely missing products; keep stale and partial products")
    pre.add_argument("--check", action="store_true", help="exit nonzero when required products are unavailable")
    pre.add_argument("--json", action="store_true")
    pre.add_argument("--profile", default="ambition")
    pre.add_argument("--library", type=Path)
    pre.add_argument("--content-binary", type=Path)
    pre.add_argument("--renderer-python")
    b = sub.add_parser("build", help="index the art and write the inspector page")
    s = sub.add_parser("serve", help="build the inspector and serve it; the page can save reviews")
    s.add_argument("--port", type=int, default=8767)
    s.add_argument("--host", default="all",
                   help="IPv4 bind address, localhost, or all (0.0.0.0, the default: the whole network can read and edit)")
    s.add_argument("--kill", action="store_true", help="stop an asset inspector already serving this port, then serve")
    s.add_argument("--while-pid", type=int, metavar="PID", help="stop when this process ends (the game that started the server)")
    s.add_argument("--no-refresh", action="store_true", help="serve the saved index without background rebuilds (build once if absent)")
    for page in (b, s):
        page.add_argument("--out", type=Path, default=None, help="default: <repo>/.agent/asset_inspector")
        page.add_argument("--jobs", type=int, default=4, help=f"preview processes (at most {thumbs.MAX_JOBS})")
        page.add_argument("--no-previews", action="store_true", help="name previews but draw none (a fast rebuild of the index)")
        page.add_argument("--prune", action="store_true", help="delete previews the index no longer names")
        page.add_argument("--renderer-python", default=None, help="the interpreter for `ambition_sprite2d_renderer list --json`")
        page.add_argument("--authorship", action="store_true", help="read Git authorship and history previews")
        page.add_argument("--open", action="store_true", help="open the page in a browser when built")
        page.add_argument("--no-cargo", action="store_true", help="do not rebuild a content check binary older than the engine's Rust sources")
    gif = sub.add_parser("transform-gif", help="export a character's published transforms as a looping GIF")
    gif.add_argument("character", help="character ID or provider:id")
    gif.add_argument("--form", help="choose the related form by ID")
    gif.add_argument("--list", action="store_true", help="list the available GIFs")
    gif.add_argument("--hold-ms", type=int, default=transform_gifs.HOLD_MS,
                     help="extra time at each endpoint in milliseconds (default: %(default)s)")
    gif.add_argument("-o", "--output", type=Path, help="output GIF path")
    gif.add_argument("--out", type=Path, help="asset inspector index directory")
    scene = sub.add_parser("scene", help="discover, compose, snap, render and save flat scenery; run scene help")
    scene.add_argument("action", choices=("help", "list", "assets", "asset", "open", "new", "edit", "render", "save", "compose", "request"))
    scene.add_argument("value", nargs="?", help="query, target, scene name, or JSON request path (- for stdin)")
    scene.add_argument("--input", type=Path, help="JSON object of action arguments; edit also accepts an operations array")
    scene.add_argument("--out", type=Path, help="render destination")
    characters.add_parser(sub)
    n = sub.add_parser("reviews", help="read asset reviews and the work they ask for, or save a review")
    n.add_argument("action", choices=("backlog", "list", "add"),
                   help="backlog: reviews below the polish threshold; list: every review; add: rate the current version")
    n.add_argument("id", nargs="?", help="full asset id, such as ambition:npc_general, sfx:ui.confirm or music:ai_dente")
    n.add_argument("--kind", choices=("character", "image", "music", "sfx", "font", "world"), help="list only this kind")
    n.add_argument("--score", type=float, help=f"from {reviews.MIN_SCORE:g} to {reviews.MAX_SCORE:g} (add)")
    n.add_argument("--notes", default="")
    n.add_argument("--issue", action="append", help="an issue tag of the kind; repeat for more (add)")
    n.add_argument("--part", default="", help="an animation, or a room of a world (add)")
    n.add_argument("--json", action="store_true")
    n.add_argument("--out", type=Path)
    tri = sub.add_parser("triage", help="rank published sprite sheets by mechanical checks for likely redos")
    tri.add_argument("--category", action="append", help="inspector category to measure (default interactables and scenery); repeat for more")
    tri.add_argument("--target", action="append", help="measure only this target; repeat for more")
    tri.add_argument("--jobs", type=int, default=8)
    tri.add_argument("--out", type=Path, help="default: <repo>/.agent/sprite_triage")
    tri.add_argument("--renderer-python")
    tri.add_argument("--json", action="store_true", help="print the fit and its held-out quality as JSON")
    for command in ("status", "list", "inspect", "coverage"):
        query = sub.add_parser(command, help="query the shared art inspection model")
        if command == "inspect":
            query.add_argument("query")
        else:
            query.add_argument("--query", default="")
        query.add_argument("--kind", default="")
        query.add_argument("--lineage", nargs="?", const="", default="")
        query.add_argument("--needs-generation", action="store_true")
        query.add_argument("--strict", action="store_true", help="count possibly stale units (only shared code changed) as needing generation")
        query.add_argument("--current-game", action="store_true")
        query.add_argument("--animation", default="")
        query.add_argument("--missing", default="")
        query.add_argument("--json", action="store_true")
        query.add_argument("--out", type=Path)
        query.add_argument("--renderer-python")
    for command_parser in (b, s, *[sub.choices[name] for name in ("status", "list", "inspect", "coverage")]):
        command_parser.add_argument("--library", type=Path, help="selected content library manifest")
        command_parser.add_argument("--profile", default="ambition", help="ambition, or a content pack directory")
        command_parser.add_argument("--content-binary", type=Path, help="prebuilt check binary for this provider")
        command_parser.add_argument("--deep", action="store_true", help="rehash accepted inputs and outputs")
        command_parser.add_argument("--runtime-snapshot", type=Path)
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv or argv[0].startswith("-") and argv[0] not in ("-h", "--help"):
        # No command: show what exists now, refresh the index behind it.
        argv = ["serve", "--open", *argv]
    args = parser.parse_args(argv)
    repo = repo_root()
    if args.command == "storage":
        out = args.out or repo / ".agent" / "asset_inspector"
        print(json.dumps(catalog_page.storage(out, apply=args.apply), indent=2))
        return 0
    if args.command == "triage":
        from . import triage
        return triage.cli(repo, args)
    if args.command == "scene":
        from . import scene_authoring
        return scene_authoring.cli(repo, args)
    if args.command == "preflight":
        from . import preflight
        if not any((args.world, args.room, args.character, args.effect)):
            parser.error("preflight needs --world, --room, --character, or --effect")
        selection = dict(worlds=args.world, rooms=args.room, characters=args.character, effects=args.effect, purpose=args.purpose)
        try:
            context = preflight.Context.resolve(repo, profile=args.profile, manifest=args.library,
                                                binary=args.content_binary, python=args.renderer_python)
            result = preflight.prepare_scope(context, repair=args.generate_missing, **selection)
            if args.missing_only:
                result["units"] = {uid: row for uid, row in result["units"].items() if uid in result["missing"]}
            if args.json:
                print(json.dumps(result, indent=2, sort_keys=True))
            else:
                used = result.get("context") or context.describe()
                print(f"Pack {used['pack']} uses library {used['manifest']}." + (
                    " (The pack that declares the requested characters.)" if used["pack"] != str(context.pack) else ""))
                for repair in result.get("repairs", []):
                    for uid, row in (repair["receipt"] or {}).get("units", {}).items():
                        selected = row.get("selected_after")
                        bundle = row.get("accepted_bundle")
                        detail = f" | accepted {bundle}" if bundle else ""
                        if selected:
                            detail += f" | selected {selected}"
                        elif bundle:
                            detail += " | unselected by this run"
                        if row.get("owner"):
                            detail += f" | owner {row['owner']}"
                        print(f"{uid}: {row['outcome']}{detail}")
                    if repair["error"] is not None:
                        print(f"{repair['producer']}: {repair['error']}")
                if result.get("refresh_error"):
                    print(f"Availability check failed: {result['refresh_error']}")
                for uid, row in result["units"].items():
                    print(f"{uid}: {row['availability']} | {', '.join(row['uses'])} | {row['repair']}")
                for diagnostic in result["diagnostics"]:
                    print(diagnostic['severity'].upper() + ": " + json.dumps(diagnostic, sort_keys=True))
                print(f"{len(result['missing'])} completely missing; {len(result['partial'])} partial; {len(result['stale'])} stale. Ready: {result['ready']}.")
            return int(not result["complete"] or not result.get("repair_ok", True) or (args.check and not result["ready"]))
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            print(f"asset preflight: {error}", file=sys.stderr)
            return 1
    if getattr(args, "library", None):
        import os
        os.environ["AMBITION_CONTENT_LIBRARY"] = str((repo / args.library).resolve())
    out = (args.out or repo / ".agent" / "asset_inspector").resolve()
    legacy = repo / ".agent" / "art_inspector"
    if args.out is None and not out.exists() and legacy.is_dir():
        # The art inspector's output: keep its previews and caches under the new name.
        legacy.rename(out)
    if args.command == "serve" and not out.is_relative_to(repo):
        parser.error("serve --out must be inside the repository")
    if args.command == "reviews":
        return reviews.cli(repo, out, args)
    if args.command == "characters":
        return characters.cli(repo, out, args)
    if args.command == "transform-gif":
        try:
            if not (out / "catalog.js").is_file():
                build(repo, out, previews=False, log=lambda line: print(line, file=sys.stderr))
            catalog = reviews.read_catalog(out)
            if args.list:
                for choice in transform_gifs.sequences(catalog, args.character):
                    print(f"{choice.form or args.character}\t{choice.label}")
                return 0
            choice = transform_gifs.select(catalog, args.character, args.form)
            destination = args.output or Path(choice.filename)
            data = transform_gifs.encode(catalog, out, choice, hold_ms=args.hold_ms)
            replace_generated_file(destination, data)
            print(destination)
            return 0
        except (ValueError, OSError, ImportError, KeyError) as error:
            print(f"transform-gif: {error}", file=sys.stderr)
            return 1
    if args.command not in ("build", "serve"):
        report = inventory.collect(repo, out, profile=args.profile, python=args.renderer_python, binary=args.content_binary,
                                   deep=args.deep, runtime_path=args.runtime_snapshot, discovery=False)
        rows = inventory.select(report, query=args.query, kind=args.kind, needs=args.needs_generation,
                                game_only=args.current_game, lineage=args.lineage, missing=args.missing, strict=args.strict)
        selected = {cid: report["identities"][cid] for unit in rows for cid in unit["identities"]}
        if args.animation:
            selected = {cid: dict(row, coverage=[c for c in row["coverage"] if c["action"] == args.animation]) for cid, row in selected.items()}
        scope = inventory.select(report, query=args.query, kind=args.kind, game_only=args.current_game, lineage=args.lineage)
        gaps = [unit["id"] for unit in scope if unit["status"]["state"] == "unknown" or any(tier["state"] == "unknown" for tier in unit["status"].get("tiers", {}).values())]
        result = dict(report, units={row["id"]: row for row in rows}, identities=selected, summary=inventory.summary(rows),
                      scope_summary=inventory.summary(scope), generation_evidence_gaps=gaps)
        if args.json:
            print(json.dumps(result, indent=2, sort_keys=True))
        else:
            print("Profile: " + json.dumps({k: report["profile"].get(k) for k in ("provider", "pack", "fingerprint", "state")}, sort_keys=True))
            for warning in report["warnings"]:
                print("WARNING: " + warning)
            for row in rows:
                print(f"{row['id']}: {row['status']['state']} | {row['game_use']} | {row['repair']}")
            print(json.dumps(result["summary"], sort_keys=True))
            print(f"{len(gaps)} bundle(s) in this scope have unknown generation evidence.")
        return 0
    def run(log=print):
        return build(repo, out, jobs=args.jobs, previews=not args.no_previews, prune=args.prune, python=args.renderer_python,
                     lineages=args.authorship, profile=args.profile, binary=args.content_binary, manifest=args.library, deep=args.deep,
                     runtime_path=args.runtime_snapshot, cargo=not args.no_cargo, log=log)
    if args.command == "serve":
        from .server import serve
        # The same options, as a build in its own process (`serve` runs it at low priority).
        options = list(argv[1:])
        for flag in ("--port", "--host"):
            if flag in options:
                del options[options.index(flag):options.index(flag) + 2]
        options = [o for o in options if o not in ("--open", "--kill")
                   and o != "--no-refresh" and not o.startswith(("--port=", "--host="))]
        command = [sys.executable, str(repo / "scripts" / "asset_inspector.py"), "build", *options]
        return serve(repo, out, while_pid=args.while_pid, host=args.host, port=args.port, open_browser=args.open, build=run,
                     refresh_command=None if args.no_refresh else command, kill=args.kill, profile=args.profile, binary=args.content_binary,
                     manifest=args.library, python=args.renderer_python)
    run()
    if args.open:
        webbrowser.open((out / "index.html").as_uri())
    return 0


if __name__ == "__main__":
    sys.exit(main())
