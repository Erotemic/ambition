"""Prepare generated products from authored rooms and prepared character bindings."""
from __future__ import annotations

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import json
from pathlib import Path
import shlex
import shutil
import subprocess
import hashlib
import os

from . import sources
from .paths import SPRITES_FULL, library, library_path

SCHEMA = "ambition.asset_preflight.v1"


@dataclass(frozen=True)
class Context:
    repo: Path
    pack: Path
    manifest: Path
    binary: Path
    python: str

    @classmethod
    def resolve(cls, repo: Path, *, profile="ambition", manifest=None, binary=None, python=None):
        repo = repo.resolve()
        interpreter = sources.renderer_python(repo, python)
        # Keep a virtual environment's entry point. Its symlink target does
        # not select the same packages.
        interpreter = shutil.which(interpreter) or interpreter
        if os.path.dirname(interpreter):
            interpreter = str(Path(interpreter).absolute())
        pack = sources.pack_dir(repo, profile)
        return cls(
            repo, pack,
            (repo / manifest if manifest is not None else library_path(repo)).resolve(),
            sources.pack_binary(repo, pack, binary).absolute(), interpreter,
        )

    def describe(self) -> dict:
        route = dict(repo=str(self.repo), pack=str(self.pack), manifest=str(self.manifest),
                     content_binary=str(self.binary), renderer_python=self.python)
        context_id = hashlib.sha256(json.dumps(route, sort_keys=True).encode()).hexdigest()
        return dict(route, id=context_id)

    def environment(self) -> dict[str, str]:
        return dict(os.environ, AMBITION_CONTENT_LIBRARY=str(self.manifest), AMBITION_SPRITE_PYTHON=self.python)


def owner_context(context: Context, characters) -> tuple[Context, list[str]]:
    """The context of the pack that declares the requested characters, and their
    ids. Resolved when the operation runs, for these characters only: another
    pack's catalog, binary and content are read only if one of them needs it.
    Characters of two packs are refused (preflight one pack at a time)."""
    import dataclasses
    from .cast import roster

    if not characters:
        return context, []
    declared = roster(context.repo, "repository")
    owners: dict[Path, list[str]] = {}
    for name in characters:
        found = declared.resolve(name)
        hosted = [c for c in found if c.pack.hosted]
        found = hosted or found
        if len(found) > 1:
            raise ValueError(f"{name} is declared by several packs ({', '.join(c.key for c in found)}); name one as namespace:id")
        if not found:
            # Not declared anywhere: the selected pack's preflight reports it.
            owners.setdefault(context.pack.resolve(), []).append(name)
            continue
        owners.setdefault(found[0].pack.root.resolve(), []).append(found[0].id)
    if len(owners) > 1:
        raise ValueError("These characters belong to different packs; preflight one pack at a time: "
                         + "; ".join(f"{_rel_pack(context.repo, pack)}: {', '.join(ids)}" for pack, ids in owners.items()))
    pack, ids = next(iter(owners.items()))
    if pack == context.pack.resolve():
        return context, ids
    located = sources.check_binary(context.repo, pack)
    if located is None:
        raise ValueError(f"{_rel_pack(context.repo, pack)} declares {', '.join(ids)} but has no content check binary in the source tree")
    return dataclasses.replace(context, pack=pack, binary=located[0].absolute()), ids


def _rel_pack(repo: Path, pack: Path) -> str:
    return str(pack.relative_to(repo)) if pack.is_relative_to(repo) else str(pack)


def content(context: Context) -> dict:
    binary = context.binary
    if not binary.is_file():
        located = sources.check_binary(context.repo, context.pack)
        command = located[1] if located else sources.BUILD_BINARY
        raise ValueError(f"Content tool not found: {binary}. Build it once: {command}")
    done = subprocess.run([str(binary), str(context.pack), "--inspect-art", "--no-asset-check"],
                          cwd=context.repo, capture_output=True, text=True, env=context.environment())
    if done.returncode:
        raise ValueError(f"Content preparation failed:\n{done.stderr[-4000:]}")
    report = json.loads(done.stdout)
    if not report.get("scope"):
        raise ValueError(f"The content tool has no asset-scope export. Build it once: {sources.BUILD_BINARY}")
    return report


def walk(value, path=""):
    if isinstance(value, dict):
        for key, child in value.items():
            site = f"{path}.{key}" if path else key
            yield key, child, site
            yield from walk(child, site)
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from walk(child, f"{path}[{index}]")


def prepare(prepared: dict, products: dict, *, worlds=(), rooms=(), characters=(), effects=(), purpose="play", owner="") -> dict:
    scope = prepared.get("scope") or {}
    known_rooms = scope.get("rooms") or {}
    known_characters = {row["id"]: row for row in prepared.get("characters", [])}
    definitions = products.get("units", {})
    diagnostics = []
    selected_rooms = set(rooms)
    for world in worlds:
        selected = [rid for rid, row in known_rooms.items()
                    if world in {row["world"], Path(row["source"]).stem, Path(row["source"]).name}]
        if not selected:
            diagnostics.append({"code": "unknown-world", "subject": world, "details": scope.get("room_failures", [])})
        selected_rooms.update(selected)
    requested_characters = defaultdict(set)
    for cid in characters:
        requested_characters[cid].add("request.character")
    wanted = defaultdict(list)
    references = []
    missing_paths = defaultdict(set)
    missing_effects = defaultdict(set)
    unverified_effects = defaultdict(set)
    paths = defaultdict(set)
    semantics = defaultdict(set)
    for uid, unit in definitions.items():
        for path in unit.get("required", []):
            paths[unit["root"] + "/" + path].add(uid)
        for name in unit.get("semantic_effects", []):
            semantics[name].add(uid)

    def require(uid, use, source, logical=None):
        if uid not in definitions:
            diagnostics.append({"code": "unknown-producer", "subject": uid, "source": source, "use": use})
            return
        row = {"source": source, "use": use, "logical_path": logical}
        if row in wanted[uid]:
            return
        wanted[uid].append(row)
        references.append(dict(row, unit=uid))
        for dependency in definitions[uid].get("dependencies", []):
            require("target:" + dependency, use, uid)
        for dependency in definitions[uid].get("gameplay_targets", []):
            require("target:" + dependency, "gameplay", uid)

    def path_ref(path, use, source):
        candidates = paths.get(path, set())
        if len(candidates) == 1:
            uid = next(iter(candidates))
            require(uid, use, source, path)
            if 'publication' in products and definitions[uid].get('status', {}).get('state') != 'missing' and path not in products['publication'].get('files', {}):
                missing_paths[uid].add(path)
        else:
            diagnostics.append({"code": "ambiguous-producer" if candidates else "unresolved-product", "subject": path,
                                "source": source, "use": use, "candidates": sorted(candidates)})

    def prop_ref(name, source, platform=False):
        target = ((scope.get("platforms") or {}).get(name) if platform else None) or (scope.get("props") or {}).get(name)
        item = (scope.get("world_items") or {}).get(name)
        if target:
            path_ref(f"{SPRITES_FULL}/{target}_spritesheet.ron", "presentation", source)
        elif item:
            path_ref(item, "presentation", source)
        else:
            diagnostics.append({"code": "unknown-prop", "subject": name, "source": source, "use": "presentation"})

    def effect_ref(name, source):
        candidates = semantics.get(name, set())
        if len(candidates) == 1:
            uid = next(iter(candidates))
            require(uid, "gameplay", source)
            if definitions[uid].get('status', {}).get('state') != 'missing':
                accepted = definitions[uid].get('accepted_effects')
                if accepted is None:
                    unverified_effects[uid].add(name)
                elif name not in accepted:
                    missing_effects[uid].add(name)
        else:
            diagnostics.append({"code": "ambiguous-effect" if candidates else "unknown-effect", "subject": name,
                                "source": source, "candidates": sorted(candidates)})

    optional_media = []
    for rid in sorted(selected_rooms):
        if rid not in known_rooms:
            diagnostics.append({"code": "unknown-room", "subject": rid, "details": scope.get("room_failures", [])})
            continue
        spec = known_rooms[rid]["spec"]
        for prop in spec.get("props", []):
            prop_ref(prop["kind"], f"room:{rid}/prop:{prop['id']}")
        for key, value, site in walk(spec):
            if not isinstance(value, str) or not value:
                continue
            source = f"room:{rid}/{site}"
            if key == "character_id":
                requested_characters[value].add(source)
            elif key in {"sprite", "look", "visual"}:
                prop_ref(value, source, platform=key == "visual")
            elif key == "held_item":
                path = (scope.get("held_items") or {}).get(value)
                if path:
                    path_ref(path, "presentation", source)
                else:
                    diagnostics.append({"code": "unknown-held-item-art", "subject": value, "source": source, "use": "presentation"})
        for trigger in spec.get("encounter_triggers", []):
            for cid in (scope.get("encounters") or {}).get(trigger["id"], []):
                requested_characters[cid].add(f"room:{rid}/encounter:{trigger['id']}")
        for spawn in spec.get("boss_spawns", []):
            brain = spawn["payload"]["brain"]
            bid = (brain.get("Custom") or brain.get("PhaseScript", {}).get("script_id")) if isinstance(brain, dict) else None
            if bid:
                filename = (scope.get("bosses") or {}).get(bid)
                if filename:
                    path_ref(f"{SPRITES_FULL}/{filename}", "presentation", f"room:{rid}/boss:{bid}")
                else:
                    diagnostics.append({"code": "unknown-boss-art", "subject": bid, "source": rid, "use": "gameplay"})
        metadata = spec.get("metadata") or {}
        theme = known_rooms[rid].get("theme")
        # The background is the room's `backdrop` when it names one; the skin is always its own theme's.
        backdrop = known_rooms[rid].get("backdrop") or theme
        # The runtime exports resolved source paths, not recipe names.
        if "background_sources" in known_rooms[rid]:
            for path in known_rooms[rid]["background_sources"]:
                path_ref(path, "presentation", f"room:{rid}/metadata")
        elif backdrop:
            require("theme:" + backdrop, "presentation", f"room:{rid}/metadata")
        if theme:
            require("skin:" + theme, "presentation", f"room:{rid}/metadata")
        for field in ("music_track", "fight_music_track"):
            cue = metadata.get(field)
            if cue:
                optional_media.append({"use": "optional-media", "source": f"room:{rid}/{field}", "cue": cue,
                                       "logical_path": (scope.get("music") or {}).get(cue),
                                       "repair": "./scripts/regen/music.sh --cue " + shlex.quote(cue)})
    for cid, sites in sorted(requested_characters.items()):
        row = known_characters.get(cid)
        if not row:
            diagnostics.append({"code": "unknown-character", "subject": cid, "sources": sorted(sites)})
            continue
        for source in sorted(sites):
            path_ref(row["catalog"]["manifest"], "presentation", source)
        for move in row.get("moves", []):
            for name in move.get("vfx", []):
                effect_ref(name, move["key"] + '/vfx')
            for effect in move.get("effects", []):
                # The move owner exports these references after borrow and override resolution.
                for key, value, site in walk(effect.get("params", {})):
                    if key in {"effect", "vfx", "sustain_effect"} and isinstance(value, str):
                        effect_ref(value, move["key"] + "/" + site)
        for key, value, site in walk(row["catalog"].get("cues") or {}):
            if isinstance(value, str):
                optional_media.append({"use": "optional-media", "source": f"character:{cid}/cues.{site}", "cue": value})
    for name in effects:
        effect_ref(name, "request.effect")
    result_units = {}
    for uid, reasons in sorted(wanted.items()):
        unit = definitions[uid]
        uses = sorted({reason["use"] for reason in reasons})
        required = "gameplay" in uses or purpose != "headless"
        state = unit.get("status", {}).get("state", "unknown")
        if state != 'missing' and (missing_paths[uid] or missing_effects[uid]):
            state = 'partial'
        if state != "missing" and any(row.get("state") in {"missing", "partial"}
                                     for row in unit.get("status", {}).get("tiers", {}).values()):
            state = "partial"
        repair = unit.get("repair")
        result_units[uid] = {"id": uid, "library": owner, "uses": uses, "required": required,
                             "availability": state, "repair": repair,
                             "logical_paths": sorted(unit["root"] + "/" + path for path in unit.get("required", [])),
                             "reasons": reasons, "tiers": unit.get("tiers", []),
                             "dynamic_members": unit.get("dynamic_members", False)}
        result_units[uid].update(missing_paths=sorted(missing_paths[uid]), missing_effects=sorted(missing_effects[uid]),
                                 unverified_effects=sorted(unverified_effects[uid]))
    needed = [row for row in result_units.values() if row["required"]]
    missing = [row["id"] for row in needed if row["availability"] == "missing"]
    partial = [row["id"] for row in needed if row["availability"] == "partial"]
    for diagnostic in diagnostics:
        diagnostic['severity'] = 'warning' if purpose == 'headless' and diagnostic.get('use') == 'presentation' else 'error'
    errors = any(row['severity'] == 'error' for row in diagnostics)
    return {"schema": SCHEMA, "purpose": purpose, "content_fingerprint": prepared.get("fingerprint"),
            "scope_fingerprint": hashlib.sha256(json.dumps({rid: {key: known_rooms.get(rid, {}).get(key) for key in ('world', 'spec')}
                                                            for rid in sorted(selected_rooms)}, sort_keys=True).encode()).hexdigest(),
            "publication": products.get("publication", {}).get("generation"), "library": owner,
            "rooms": sorted(selected_rooms), "characters": sorted(requested_characters), "units": result_units,
            "references": references, "optional_media": optional_media, "diagnostics": diagnostics,
            "missing": missing, "partial": partial,
            "stale": [row["id"] for row in needed if row["availability"] == "stale"],
            "ready": not errors and not missing and not partial and all(row["availability"] != "not-checked" and not row['unverified_effects'] for row in needed),
            "complete": not errors,
            "generation_limit": "Each sprite target builds all its supported quality tiers. Gameplay-only targets publish no image payloads. Optional media is not generated."}


def collect(context: Context, **selection) -> dict:
    environment = context.environment()
    with ThreadPoolExecutor(max_workers=2) as workers:
        needs_content = any(selection.get(key) for key in ('worlds', 'rooms', 'characters'))
        prepared = workers.submit(content, context) if needs_content else None
        products = workers.submit(sources.products, context.repo, context.python, catalog=True, env=environment)
        report = products.result()
        if not report.get("units"):
            raise ValueError("Product discovery failed: " + "; ".join(report.get("warnings", [])))
        prepared = prepared.result() if prepared else {}
        owner = library(context.repo, manifest=context.manifest)["id"]
        plan = prepare(prepared, report, owner=owner, **selection)
        inspect = [uid for uid, unit in plan["units"].items()
                   if unit["required"] and unit["availability"] == "not-checked"]
        if not inspect:
            return dict(plan, context=context.describe())
        availability = sources.products(context.repo, context.python, requested=inspect, env=environment)
        absent = set(inspect) - availability.get("units", {}).keys()
        if absent:
            raise ValueError(f"Product availability failed for {sorted(absent)}: {availability.get('warnings', [])}")
        report["units"].update(availability["units"])
        report["publication"] = availability["publication"]
        return dict(prepare(prepared, report, owner=owner, **selection), context=context.describe())


def run_producer(context: Context, producer: str, units: list[str]) -> dict:
    script = "sprites" if producer == "sprites" else "backgrounds"
    command = [str(context.repo / f"scripts/regen/{script}.sh"), "--missing-only", "--json"]
    for uid in units:
        prefix, name = uid.split(":", 1)
        command.extend(("--" + prefix, name))
    result = dict(producer=producer, requested=units, receipt=None, returncode=None, error=None)
    try:
        done = subprocess.run(command, cwd=context.repo, stdout=subprocess.PIPE, text=True,
                              env=context.environment())
        result["returncode"] = done.returncode
        receipt = json.loads(done.stdout)
        if (not isinstance(receipt, dict) or receipt.get("schema") != 1
                or receipt.get("producer") != producer or receipt.get("mode") != "only-missing"
                or set(receipt.get("requested", ())) != set(units)
                or not isinstance(receipt.get("units"), dict) or not set(units) <= receipt["units"].keys()):
            raise ValueError("Unexpected receipt")
        result["receipt"] = receipt
        result["error"] = receipt.get("error") or (f"Producer exit {done.returncode}" if done.returncode else None)
    except (OSError, ValueError, TypeError) as error:
        result["error"] = f"Outcome unconfirmed: {error}"
    return result


def generate_missing(context: Context, report: dict) -> list[dict]:
    if not report["complete"]:
        raise ValueError("Resolve all preflight diagnostics before generation.")
    if report.get("context") != context.describe():
        raise ValueError("The generation plan belongs to another asset context.")
    routes = (("sprites", ("target:",)), ("scenery", ("theme:", "skin:", "sky:")))
    return [run_producer(context, producer, units) for producer, prefixes in routes
            if (units := [uid for uid in report["missing"] if uid.startswith(prefixes)])]


def prepare_scope(context: Context, *, repair=False, **selection) -> dict:
    """Prepare in the pack that declares the requested characters (`owner_context`)."""
    if selection.get("characters"):
        routed, ids = owner_context(context, selection["characters"])
        if routed != context and (selection.get("worlds") or selection.get("rooms")):
            raise ValueError(f"The characters belong to {_rel_pack(context.repo, routed.pack)}; preflight its worlds and rooms separately")
        context, selection = routed, dict(selection, characters=ids)
    report = collect(context, **selection)
    if not repair:
        return report
    repairs = generate_missing(context, report)
    if repairs:
        try:
            report = collect(context, **selection)
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            report.update(ready=None, complete=False, refresh_error=str(error))
    return dict(report, repairs=repairs, repair_ok=all(row["error"] is None for row in repairs))
