"""Every asset kind beside the sprite sheets: music, sound effects, fonts and worlds.

Each provider reads the selected library manifest (`library.json`) and game pack,
so any engine game is indexed the same way. A provider that cannot read its
sources gives its kind a notice; the other kinds still index. Every item has
one shape, which the page shows the same way:

    {id, kind, name, display, state, reasons, fix, regen, sources, files,
     media, uses, reviews, tags, related, details}

`fix` makes what is missing or stale. `regen` remakes this one item even when
it is current (`--force`), or the smallest set its producer can remake.

`state` is `present`, `missing` (declared or authored, but the game cannot
load it), `excluded` (a policy leaves it out), `unregistered` (a file no game
entry names) or `unknown`. Sprites, backgrounds and other
images stay in the richer art index (`assets`, `inventory`).
"""

from __future__ import annotations

import json
import os
import re
import shlex
import struct
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any, Callable

import yaml

from . import breakable_sounds, chronology, score_history
from .paths import asset_root, library, library_path
from .sheets import SidecarCache

_Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def _rel(repo: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(repo).as_posix()
    except ValueError:
        return str(path)


def _item(kind: str, name: str, **fields) -> dict:
    item = {"id": f"{kind}:{name}", "kind": kind, "name": name, "display": name, "state": "unknown",
            "reasons": [], "fix": None, "regen": None, "sources": [], "files": [], "media": None, "uses": [],
            "reviews": None, "tags": [], "related": [], "details": {}}
    item.update(fields)
    return item


def _file(repo: Path, out: Path, path: Path) -> dict:
    st = path.stat()
    return {"path": _rel(repo, path), "href": os.path.relpath(path, out), "bytes": st.st_size, "mtime": int(st.st_mtime)}


def fix_for(repo: Path, family: str, make: str | None) -> str:
    """The command that makes a family's content: its regen script, else the whole setup."""
    script = repo / "scripts" / "regen" / f"{family}.sh"
    return f"./scripts/regen/{family}.sh" if script.is_file() else (make or "scripts/setup/generated_content.sh")


# --- music -------------------------------------------------------------------

_TRACK = re.compile(r'id:\s*"([^"]+)",\s*display_name:\s*"((?:[^"\\]|\\.)*)"(?:,\s*asset_path:\s*Some\("([^"]+)"\))?')
#: The engine's music registry convention: a track without an explicit path plays this file.
_TRACK_PATH = "audio/music/generated/{id}/full.ogg"


def read_music_registry(path: Path) -> dict:
    return {tid: (display.replace('\\"', '"'), asset or _TRACK_PATH.format(id=tid))
            for tid, display, asset in _TRACK.findall(path.read_text())}


def music_reviews_module(tool: Path):
    """The music tool's review owner (`ambition_music_renderer.music_reviews`), which
    names render versions and writes review files. It needs only PyYAML."""
    import importlib
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    return importlib.import_module("ambition_music_renderer.music_reviews")


def _render_versions(tool: Path, notices: list) -> dict[str, list]:
    if not (tool / "ambition_music_renderer" / "music_reviews.py").is_file():
        return {}  # this game's music tool has no review owner: the page only shows reviews
    try:
        module = music_reviews_module(tool)
        rows = module.discover_render_versions(tool, include_agent_bundles=False)
    except Exception as error:  # noqa: BLE001 - reviews from the page are optional
        notices.append(f"Music reviews from the page are unavailable: {type(error).__name__}: {error}")
        return {}
    by_cue: dict[str, list] = defaultdict(list)
    for version in rows:
        by_cue[version.cue_id].append(version)
    return by_cue


def _sound_of(row: dict) -> tuple[str, str]:
    """(source kind, sound) of one score instrument: what actually makes its sound."""
    backend = row.get("instrument_backend") if isinstance(row.get("instrument_backend"), dict) else {}
    kind = backend.get("kind")
    if kind == "sfz":
        name = backend.get("library_ref") or Path(str(backend.get("sfz_glob") or "")).name.removesuffix(".sfz")
        return "sampled (SFZ)", name or "unspecified"
    if kind == "surge":
        return "synth (Surge XT)", str(backend.get("patch") or "")
    if kind == "soundfont":
        return "sampled (SoundFont)", str(backend.get("library_ref") or backend.get("soundfont") or "")
    if kind == "procedural_fm":
        carrier = (backend.get("carrier") or {}).get("waveform", "")
        return "synth (procedural FM)", f"{carrier} carrier".strip()
    return ("drum kit (General MIDI)" if row.get("is_drum") else "General MIDI"), str(row.get("program") or "")


def _score_summary(path: Path) -> dict:
    """What a music page shows of its score: description, notes, form and instruments."""
    data = yaml.load(path.read_text(), Loader=_Loader) or {}
    notes = data.get("notes")
    notes = [str(n) for n in notes] if isinstance(notes, list) else [p for p in str(notes or "").split("\n\n") if p.strip()]
    tempo, meter = data.get("tempo"), data.get("meter")
    sections = data.get("sections")
    names = ([s.get("name") or s.get("id") for s in sections if isinstance(s, dict)] if isinstance(sections, list)
             else list(sections) if isinstance(sections, dict) else [])
    # A score's form, in order: what each section is for, which the player shows
    # beside the chapter of that id in the audio file.
    form = data.get("form") if isinstance(data.get("form"), list) else sections if isinstance(sections, list) else []
    form = [{"id": str(row.get("id") or row.get("name")), "role": row.get("role") if isinstance(row.get("role"), str) else None,
             "energy": row.get("energy") if isinstance(row.get("energy"), (int, float)) else None}
            for row in form if isinstance(row, dict) and (row.get("id") or row.get("name"))]
    names = names or [row["id"] for row in form]
    instruments = []
    for row in data.get("instruments") or []:
        if isinstance(row, dict):
            source, sound = _sound_of(row)
            instruments.append({"name": row.get("name"), "group": row.get("group"), "source": source, "sound": sound,
                                "notes": row.get("notes") if isinstance(row.get("notes"), str) else None})
    return {"title": data.get("title"), "description": data.get("description"), "notes": notes,
            "key": data.get("key") if isinstance(data.get("key"), str) else None,
            "bpm": tempo.get("bpm") if isinstance(tempo, dict) else tempo if isinstance(tempo, (int, float)) else None,
            "meter": f"{meter.get('beats_per_bar')}/{meter.get('beat_unit')}" if isinstance(meter, dict) else meter if isinstance(meter, str) else None,
            "sections": [str(n) for n in names if n], "form": data.get("form") if isinstance(data.get("form"), str) else None,
            "form_sections": form,
            "one_shot": bool(data.get("one_shot")), "instruments": instruments,
            "created": _score_record(data.get("created")), "composed": _score_record(data.get("composed"))}


def _score_record(value) -> dict | None:
    """A score's `created:` or `composed:` line (the music renderer's `dev/score_record.py`)."""
    if not isinstance(value, dict) or not value.get("at"):
        return None
    return {key: str(value.get(key) or "") for key in ("at", "by", "basis", "commit")}


def _music_review(path: Path) -> dict:
    data = yaml.load(path.read_text(), Loader=_Loader) or {}
    current, subject = data.get("current") or {}, data.get("subject") or {}
    return {"score": current.get("score"), "label": current.get("label"), "notes": current.get("notes") or "", "issues": current.get("issues") or [],
            "reviewed_at": current.get("reviewed_at") or current.get("updated_at"),
            "score_sha256": subject.get("score_sha256_at_review"), "version": subject.get("version_id")}


def _behind_pin(repo: Path, path: str) -> str | None:
    """`scripts/lib/submodule_pin.py`, when this repo has it."""
    try:
        import importlib.util
        spec = importlib.util.spec_from_file_location("submodule_pin", repo / "scripts/lib/submodule_pin.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module.behind_pin(repo, path)
    except (OSError, ImportError, AttributeError):
        return None


def music(ctx: dict) -> list[dict]:
    repo, out, config = ctx["repo"], ctx["out"], ctx["config"]
    root = ctx["root"]
    tool = repo / "tools" / config["tool"]
    scores = tool / "scores" / "active"
    stale = _behind_pin(repo, tool.relative_to(repo).as_posix())
    if stale:
        ctx["notices"].append(f"The music tool's checkout is behind its pin, so newer scores are not listed: {stale}.")
    ctx["score_history"] = score_history.collect(repo, tool)
    policy = {}
    if config.get("policy"):
        try:
            policy = json.loads((ctx["library_dir"] / config["policy"]).read_text())
        except (OSError, ValueError):
            pass
    denied = ctx["denied"] = set(policy.get("DENY_IDS", []))
    registry = _locate(ctx, config["registry"]) if config.get("registry") else None
    tracks = {}
    ctx["registry_present"] = bool(registry and registry.is_file())
    if ctx["registry_present"]:
        tracks = read_music_registry(registry)
    else:
        ctx["notices"].append(f"The music registry {registry} is missing; tracks are listed from their scores only.")
    ctx["versions"] = _render_versions(tool, ctx["notices"])
    if ctx["versions"]:
        module = music_reviews_module(tool)
        ctx["extra"] = {"issue_tags": list(module.ISSUE_TAGS), "score_range": [module.MIN_SCORE, module.MAX_SCORE]}
    items = []
    seen_dirs = set()
    for tid, (display, logical) in sorted(tracks.items()):
        parts = logical.split("/")
        folder = parts[3] if len(parts) > 4 and parts[:3] == ["audio", "music", "generated"] else tid
        seen_dirs.add(folder)
        items.append(_track(ctx, tid, display, logical, folder, scores, tool, registered=True))
    if scores.is_dir():
        for score in sorted(scores.glob("*.music.yaml")):
            folder = score.name.removesuffix(".music.yaml")
            if folder in seen_dirs:
                continue
            items.append(_track(ctx, folder, folder.replace("_", " ").title(), _TRACK_PATH.format(id=folder), folder, scores, tool, registered=False))
    return items


def _track(ctx, tid, display, logical: str, folder, scores: Path, tool: Path, *, registered: bool) -> dict:
    repo, out = ctx["repo"], ctx["out"]
    item = _item("music", tid, display=display)
    audio = _locate(ctx, logical)
    _note_unselected(ctx, item, logical, audio)
    score = scores / f"{folder}.music.yaml"
    # When the score was added and last changed, and which model made each
    # change (`score_history`): from Git, through the history store's epochs.
    history = ctx["score_history"].get(folder) or {}
    item["added_at"] = history.get("added_at")
    item["added_exact"] = history.get("added_exact", False)
    item["added_by"] = history.get("added_by")
    item["changed_at"] = history.get("changed_at")
    item["changed_by"] = history.get("changed_by")
    item["score_history"] = history.get("history", [])
    if score.is_file():
        item["sources"].append(_rel(repo, score))
        try:
            item["score"] = ctx["sidecars"].read(_score_summary, score)
            if item["score"]["title"] and not registered:
                item["display"] = item["score"]["title"]  # no game name: the score names it
            sources = sorted({row["source"] for row in item["score"]["instruments"]})
            item["tags"] += sorted({"general-midi" if source.startswith(("General", "drum")) else source.split(" ")[0] for source in sources})
        except (OSError, ValueError, yaml.YAMLError) as error:
            item["reasons"].append(f"The score does not read: {error}")
    # The score's own records outrank Git: they hold where its history is not
    # at hand. Git still says when it last changed.
    created = (item.get("score") or {}).get("created")
    composed = (item.get("score") or {}).get("composed")
    if created:
        item.update(added_at=created["at"], added_exact=True, added_by=created["by"])
    composition = history.get("composition") or {}
    item["composed_at"] = composed["at"] if composed else composition.get("date")
    item["composed_by"] = composed["by"] if composed else composition.get("who")
    item["composed_recorded"] = bool(composed)
    if audio.is_file():
        item["files"].append(_file(repo, out, audio))
        item["media"] = {"type": "audio", "href": os.path.relpath(audio, out)}
        manifest = audio.parent / f"{folder}.adaptive_manifest.json"
        if manifest.is_file():
            item["files"].append(_file(repo, out, manifest))
        adaptive = audio.parent / "adaptive"
        if adaptive.is_dir():
            item["details"]["sections"] = sorted(p.name for p in adaptive.iterdir() if p.is_dir())
    preview = None
    if not audio.is_file():
        preview = next((version.preview_path for version in ctx["versions"].get(folder, []) if version.is_latest), None)
        if preview is None:
            previews = tool / "generated" / folder / "latest" / "preview"
            preview = next(iter(sorted(previews.glob("*.full_soundtrack_preview.ogg"))), None)
        if preview:
            item["media"] = {"type": "audio", "href": os.path.relpath(preview, out), "unpublished": True}
            item["files"].append(_file(repo, out, preview))
    if registered:
        item["state"] = "present" if audio.is_file() else "missing"
        if not audio.is_file():
            item["reasons"].append(f"The game has no {audio.name} for it." + (
                " The music tool rendered it, but the render is not published." if preview else " It is not rendered."))
            item["fix"] = ctx["fix"]
    elif ctx.get("denied") and tid in ctx["denied"]:
        item["state"] = "excluded"
        item["reasons"].append("The music policy excludes this score (DENY_IDS), so the registry leaves it out.")
    elif not ctx.get("registry_present"):
        item["state"] = "missing"
        item["reasons"].append("The game has no music registry, so it cannot name this track"
                               + (": its audio is selected, the registry is not." if audio.is_file() else "."))
        item["fix"] = ctx["fix"]
    else:
        # The registry is regenerated from the active scores at each music publish.
        item["state"] = "missing"
        item["reasons"].append("The score is newer than the last music publish: neither the music registry nor the game has it yet."
                               + (" The music tool has a render." if preview else ""))
        item["fix"] = ctx["fix"]
    if not score.is_file():
        item["reasons"].append("No score in the music tool: the source of this audio is unknown.")
    reviews = sorted((tool / "reviews" / "music" / folder).glob("*.review.yaml"))
    if reviews:
        rows = [ctx["sidecars"].read(_music_review, path) for path in reviews]
        rows.sort(key=lambda row: str(row.get("reviewed_at") or ""))
        latest = rows[-1]
        current_sha = ctx["hashes"].digest(score) if score.is_file() else None
        item["reviews"] = {"count": len(rows), "score": latest["score"], "label": latest["label"], "notes": latest["notes"],
                           "reviewed_at": latest["reviewed_at"], "history": rows,
                           "score_changed": bool(current_sha and latest["score_sha256"] and latest["score_sha256"] != current_sha),
                           "tool": "music", "command": f"./{_rel(repo, tool)}/review_music.sh"}
    item["details"]["folder"] = folder
    item["details"]["music_tool"] = _rel(repo, tool)
    renders = _music_renders(ctx, folder, audio)
    item["review_targets"] = [render for render in renders if render["roles"]]
    item["older_renders"] = [render for render in renders if not render["roles"]]
    if item["media"]:
        role = "newest render" if item["media"].get("unpublished") else "what the game plays"
        target = next((target for target in item["review_targets"] if role in target["roles"]), None)
        if target:
            item["media"].update(rendered_at=target["rendered_at"], render_hash=target["render_hash"])
    item["modified"] = chronology.latest_modification([
        chronology.modification(item["changed_at"], "Score change in Git"),
        *(chronology.modification(render["rendered_at"], "Music render") for render in item["review_targets"]),
    ])
    if item["modified"] is None:
        item["modified"] = chronology.file_modification(score, "Score file date")
    if registered and score.is_file() and folder not in ctx["denied"] and ctx["fix"] == "./scripts/regen/music.sh":
        item["fix"] = f"{ctx['fix']} --cue {shlex.quote(folder)}"
    if score.is_file() and folder not in ctx["denied"] and ctx["fix"] == "./scripts/regen/music.sh":
        item["regen"] = f"{ctx['fix']} --force --cue {shlex.quote(folder)}"
    return item


def _music_renders(ctx, cue: str, audio: Path) -> list[dict]:
    """List playable renders. Identify the newest render and matches for the game audio."""
    versions = ctx.get("versions", {}).get(cue, [])
    if not versions:
        return []
    published = ctx["hashes"].digest(audio) if audio.is_file() else None
    targets = {}
    for version in versions:
        roles = (["what the game plays"] if published and version.preview_sha256 == published else []) + (["newest render"] if version.is_latest else [])
        targets[version.version_id] = {"version_id": version.version_id, "render_hash": version.render_hash,
            "rendered_at": version.generated_at, "preview_sha256": version.preview_sha256,
            "roles": roles, "href": os.path.relpath(version.preview_path, ctx["out"])}
    return sorted(targets.values(), key=lambda t: "what the game plays" not in t["roles"])


# --- locating selected files --------------------------------------------------

def _locate(ctx, logical: str) -> Path:
    """The file the game reads for `logical`: its member of the selected file
    set (a published product or a loose library file), or else its workspace
    copy under the generated root, which the game does not read."""
    row = ctx["selected"].get(logical)
    return row.path if row else ctx["root"] / logical


def _note_unselected(ctx, item: dict, logical: str, path: Path) -> None:
    """A workspace copy the selection shadows is shown, and says so."""
    if logical not in ctx["selected"] and path.is_file():
        item["details"]["selected"] = False
        item["reasons"].append(f"A workspace copy ({logical}) that the game does not select: "
                               "the accepted publication owns this root.")


# --- sound effects ------------------------------------------------------------

_HEADER = struct.Struct("<8sIIQQQ")
_ENTRY = struct.Struct("<QQIBBHIIfffI16s")
_CODECS = {0: "wav", 1: "ogg", 2: "flac"}


def read_bank(path: Path) -> list[dict]:
    """The entries of an `AMBNDSFX` sound bank (`tools/ambition_sfx_pack/pack.py`)."""
    data = path.read_bytes()
    magic, version, count, entries_at, _payloads_at, names_at = _HEADER.unpack_from(data, 0)
    if magic != b"AMBNDSFX" or version != 1:
        raise ValueError(f"{path} is not a version 1 sound bank")
    rows, cursor = [], names_at
    for index in range(count):
        (_hash, offset, length, codec, channels, _pad, rate, ms, gain, peak, rms, flags, _r) = _ENTRY.unpack_from(data, entries_at + index * _ENTRY.size)
        (size,) = struct.unpack_from("<H", data, cursor)
        name = data[cursor + 2: cursor + 2 + size].decode()
        cursor += 2 + size
        rows.append({"id": name, "offset": offset, "length": length, "codec": _CODECS.get(codec, "wav"), "channels": channels,
                     "sample_rate": rate, "ms": ms, "gain_db": round(gain, 2), "peak_db": round(peak, 2), "rms_db": round(rms, 2),
                     "looping": bool(flags & 2)})
    return rows


def _sfx_source(path: Path) -> dict:
    data = yaml.load(path.read_text(), Loader=_Loader) or {}
    return {"duration_ms": data.get("duration_ms"), "layers": [layer.get("name") for layer in data.get("layers") or [] if isinstance(layer, dict)],
            "description": data.get("description") or data.get("summary")}


def sfx(ctx: dict) -> list[dict]:
    repo, out, config, root = ctx["repo"], ctx["out"], ctx["config"], ctx["root"]
    tool = repo / "tools" / config["tool"]
    bank = next((_locate(ctx, r) for r in config.get("roots", []) if r.endswith(".bank")), None)
    entries = {}
    if bank and bank.is_file():
        rows = read_bank(bank)
        entries = {row["id"]: row for row in rows}
        _extract(bank, rows, out / "audio" / "sfx")
    else:
        ctx["notices"].append(f"The sound bank {bank} is missing; sound effects are listed from their sources only.")
    sources = {p.name.removesuffix(".sfx.yaml"): p for p in (tool / "sounds" / "active").glob("*.sfx.yaml")}
    items = []
    for name in sorted(entries.keys() | sources.keys()):
        item = _item("sfx", name, tags=[name.split(".")[0]])
        entry, source = entries.get(name), sources.get(name)
        if source:
            item["sources"].append(_rel(repo, source))
            item["modified"] = chronology.file_modification(source, "Sound source file date")
            if ctx["fix"] == "./scripts/regen/sfx.sh":
                item["regen"] = f"{ctx['fix']} --force --cue {shlex.quote(name)}"
            try:
                item["details"].update(ctx["sidecars"].read(_sfx_source, source))
            except (OSError, yaml.YAMLError, ValueError) as error:
                item["reasons"].append(f"The source does not read: {error}")
        if entry:
            item["state"] = "present"
            clip = out / "audio" / "sfx" / f"{name}.{entry['codec']}"
            item["media"] = {"type": "audio", "href": os.path.relpath(clip, out)}
            item["review_paths"] = [_rel(repo, clip)]
            item["files"].append({"path": _rel(repo, bank) + "#" + name, "href": os.path.relpath(clip, out), "bytes": entry["length"]})
            item["details"].update({k: v for k, v in entry.items() if k not in ("id", "offset", "length")})
        else:
            item["state"] = "missing"
            item["reasons"].append("A source that the sound bank does not hold: render and pack it.")
            item["fix"] = ctx["fix"]
        if not source:
            item["reasons"].append("No source in the sound tool: the origin of this sound is unknown.")
        items.append(item)
    return items


def _extract(bank: Path, rows: list[dict], into: Path) -> None:
    """Write each clip as its own file for the page's player, once per bank version."""
    st = bank.stat()
    stamp = into / ".bank_stamp"
    key = f"{st.st_size}:{st.st_mtime_ns}"
    if stamp.is_file() and stamp.read_text() == key:
        return
    into.mkdir(parents=True, exist_ok=True)
    with bank.open("rb") as stream:
        for row in rows:
            stream.seek(row["offset"])
            (into / f"{row['id']}.{row['codec']}").write_bytes(stream.read(row["length"]))
    stamp.write_text(key)


# --- fonts --------------------------------------------------------------------

def fonts(ctx: dict) -> list[dict]:
    repo, out, config, root = ctx["repo"], ctx["out"], ctx["config"], ctx["root"]
    policy = json.loads((ctx["library_dir"] / config["policy"]).read_text()) if config.get("policy") else []
    faces = (".ttf", ".otf", ".woff", ".woff2")
    roots = config.get("roots", [])
    under = lambda logical: any(logical.startswith(r + "/") for r in roots)  # noqa: E731
    # name -> (logical, path, selected)
    files = {Path(logical).name: (logical, row.path, True) for logical, row in ctx["selected"].items()
             if under(logical) and Path(logical).suffix.lower() in faces}
    for r in roots:
        for p in (root / r).rglob("*") if (root / r).is_dir() else ():
            logical = p.relative_to(root).as_posix()
            if p.suffix.lower() in faces and logical not in ctx["selected"]:
                files.setdefault(p.name, (logical, p, False))
    items, named = [], set()
    for family in policy if isinstance(policy, list) else []:
        for _archive_name, name in family.get("extracts", []):
            named.add(name)
            logical, path, selected = files.get(name, (None, None, False))
            item = _item("font", name, display=name.rsplit(".", 1)[0], tags=[family.get("license_name") or "unknown license"],
                         details={"family": family.get("name"), "license": family.get("license_name"), "homepage": family.get("homepage"), "url": family.get("url")})
            item["sources"].append(_rel(repo, ctx["library_dir"] / config["policy"]))
            # The font producer fetches every face of the policy at once.
            item["regen"] = "python3 scripts/regen/generate_library_content.py fonts --force"
            if path:
                item["state"] = "present"
                item["aliases"] = [logical]
                if not selected:
                    _note_unselected(ctx, item, logical, path)
                item["files"].append(_file(repo, out, path))
                item["media"] = {"type": "font", "href": os.path.relpath(path, out)}
            else:
                item["state"] = "missing"
                item["reasons"].append("The font policy names this file; it is not downloaded.")
                item["fix"] = ctx["fix"]
            items.append(item)
    for name, (logical, path, selected) in sorted(files.items()):
        if name not in named:
            item = _item("font", name, display=name.rsplit(".", 1)[0], state="unregistered")
            item["reasons"].append("A font file that the font policy does not name.")
            if not selected:
                _note_unselected(ctx, item, logical, path)
            item["files"].append(_file(repo, out, path))
            item["media"] = {"type": "font", "href": os.path.relpath(path, out)}
            items.append(item)
    return items


# --- worlds -------------------------------------------------------------------

_ROOM_FIELDS = ("music_track", "fight_music_track", "parallax_theme", "biome", "visual_theme", "ambient_profile")


def world_files(pack: Path) -> list[Path]:
    manifest = pack / "data" / "worlds.ron"
    names = re.findall(r'"([^"]+\.ldtk)"', manifest.read_text()) if manifest.is_file() else []
    files = [pack / "worlds" / Path(name).name for name in names] or sorted((pack / "worlds").glob("*.ldtk"))
    return list(dict.fromkeys(files))


def worlds(ctx: dict) -> list[dict]:
    repo, out, pack = ctx["repo"], ctx["out"], ctx["pack"]
    items = []
    table = repo / "game/ambition_map_assets/ambition_content/room_scenery.json"
    try:
        scenery = {row["room"]: row for row in json.loads(table.read_text()).get("rooms", [])} if table.is_file() else {}
    except (OSError, ValueError, KeyError):
        scenery = {}
    for path in world_files(pack):
        item = _item("world", path.stem)
        if not path.is_file():
            item.update(state="missing", fix=None)
            item["reasons"].append(f"{_rel(repo, pack / 'data/worlds.ron')} names {path.name}, which does not exist.")
            items.append(item)
            continue
        item["state"] = "present"
        item["sources"].append(_rel(repo, path))
        item["files"].append(_file(repo, out, path))
        try:
            rooms = ctx["sidecars"].read(_read_ldtk_rooms, path)
        except (OSError, ValueError) as error:
            item["reasons"].append(f"The world file does not read: {error}")
            rooms = []
        item["details"]["rooms"] = rooms
        for room in rooms:  # the Scene Composer study that dresses the room, from the scenery transfer's table
            row = scenery.get(room["id"])
            if row and Path(row.get("world", "")).stem == path.stem:
                room["scenery_recipe"] = row.get("recipe")
        try:
            item["preview"] = _world_previews(ctx, path, rooms)
        except Exception as error:  # noqa: BLE001 - previews are optional; the rooms still list
            item["reasons"].append(f"No world preview: {type(error).__name__}: {error}")
        for room in rooms:
            for field in ("music_track", "fight_music_track"):
                if room.get(field):
                    ctx["uses"][f"music:{room[field]}"].append({"where": f"{path.stem} / {room['id']}", "field": field, "file": _rel(repo, path), "item": item["id"]})
            if room.get("parallax_theme"):
                item["tags"].append(room["parallax_theme"])
        item["tags"] = sorted(set(item["tags"]))
        item["related"] = sorted({f"music:{room[f]}" for room in rooms for f in ("music_track", "fight_music_track") if room.get(f)})
        items.append(item)
    return items


def _read_ldtk_rooms(path: Path) -> list[dict]:
    document = json.loads(path.read_text())
    # A world's cards are in its card file beside the real world file.
    real = path.resolve()
    cards_file = real.with_name(real.stem + ".scenery.json")
    cards = json.loads(cards_file.read_text()).get("rooms", {}) if cards_file.is_file() else {}
    rooms = []
    linear = document.get("worldLayout") in ("LinearHorizontal", "LinearVertical")
    cursor = 0
    for level in document.get("levels", []):
        fields = {f["__identifier"]: f.get("__value") for f in level.get("fieldInstances", []) if f.get("__identifier") in _ROOM_FIELDS}
        width, height = level.get("pxWid") or 0, level.get("pxHei") or 0
        x, y = level.get("worldX", 0), level.get("worldY", 0)
        if linear:  # a linear world stores no positions: the rooms follow each other
            x, y = (cursor, 0) if document["worldLayout"] == "LinearHorizontal" else (0, cursor)
            cursor += (width if document["worldLayout"] == "LinearHorizontal" else height) + 64
        rooms.append({"id": level.get("identifier"), "size": [width, height], "at": [x, y], "depth": level.get("worldDepth", 0),
                      "_breakable_placements": breakable_sounds.placements(level),
                      "scenery_cards": len(cards.get(level.get("identifier"), ())),
                      **{k: v for k, v in fields.items() if v not in (None, "")}})
    return rooms


def _world_previews(ctx: dict, path: Path, rooms: list[dict]) -> dict:
    """SVG previews of a world and of each room, drawn by the LDtk tool
    (`ambition_ldtk_tools.room_support.render`): collision, water and climbable
    cells, and entities. Redrawn only when the world file changes."""
    repo, out = ctx["repo"], ctx["out"]
    tool = repo / "tools" / "ambition_ldtk_tools"
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools.room_support.render import render_room_svg
    folder = out / "worlds" / path.stem
    stamp = folder / ".stamp"
    st = path.stat()
    key = f"{st.st_size}:{st.st_mtime_ns}:2"
    names = {room["id"]: f"{re.sub(r'[^A-Za-z0-9_.-]', '_', str(room['id']))}.svg" for room in rooms}
    if not (stamp.is_file() and stamp.read_text() == key):
        folder.mkdir(parents=True, exist_ok=True)
        document = json.loads(path.read_text())
        drawn = {room["id"]: render_room_svg(document, room["id"], max_width=10**9) for room in rooms}
        for room_id, svg in drawn.items():
            (folder / names[room_id]).write_text(svg)
        (folder / "_world.svg").write_text(_world_svg(rooms, drawn))
        stamp.write_text(key)
    left = min((r["at"][0] for r in rooms), default=0)
    top = min((r["at"][1] for r in rooms), default=0)
    right = max((r["at"][0] + r["size"][0] for r in rooms), default=1)
    bottom = max((r["at"][1] + r["size"][1] for r in rooms), default=1)
    margin = _MARGIN
    return {"world": os.path.relpath(folder / "_world.svg", out),
            "bounds": [left - margin, top - margin, right - left + 2 * margin, bottom - top + 2 * margin],
            "rooms": {room_id: os.path.relpath(folder / name, out) for room_id, name in names.items()}}


_MARGIN = 128


def _world_svg(rooms: list[dict], drawn: dict[str, str]) -> str:
    """Every room at its world position, each with its name. A room on another depth is dashed."""
    if not rooms:
        return '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>'
    left = min(r["at"][0] for r in rooms) - _MARGIN
    top = min(r["at"][1] for r in rooms) - _MARGIN
    width = max(r["at"][0] + r["size"][0] for r in rooms) - left + _MARGIN
    height = max(r["at"][1] + r["size"][1] for r in rooms) - top + _MARGIN
    font = max(24, int(max(width, height) / 90))
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} {top} {width} {height}" width="{min(width, 2400)}" height="{int(height * min(width, 2400) / width)}">',
             f'<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="#2b2f36"/>']
    for room in sorted(rooms, key=lambda r: r.get("depth", 0), reverse=True):
        x, y = room["at"]
        w, h = room["size"]
        inner = drawn[room["id"]].split(">", 1)[1].rsplit("</svg>", 1)[0]
        parts.append(f'<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{inner}</svg>')
        dash = ' stroke-dasharray="24 16"' if room.get("depth") else ""
        parts.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="none" stroke="#fbbf24" stroke-width="{max(4, font // 6)}"{dash}/>')
        if w * 4 < len(str(room["id"])) * font * 2:
            continue  # too small to label legibly: the page names it on hover
        label = str(room["id"]).replace("&", "&amp;").replace("<", "&lt;")
        parts.append(f'<text x="{x + font // 3}" y="{y + font}" font-family="sans-serif" font-size="{font}" fill="#fde68a" stroke="#111827" stroke-width="{max(2, font // 8)}" paint-order="stroke">{label}</text>')
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


# --- uses in game text ----------------------------------------------------------

_TEXT = ("*.ron", "*.rs", "*.yarn", "*.json", "*.yaml")
_QUOTED = re.compile(r'"([^"\n]+)"')
#: A music id is a plain word (`billions_and_billions`) that other things share, such as a
#: move clip of that name; a line names a track only when it also says music, track, cue or song.
_MUSIC_WORDS = re.compile(r"music|track|cue|song|radio|playlist", re.I)


def text_uses(repo: Path, items: list[dict], uses: dict) -> None:
    """Where game and engine text names an item, by its quoted id (`"ability.fire.charge"`)
    or quoted asset path (`"fonts/bundled/X.ttf"`)."""
    names = {item["name"]: item for item in items if item["kind"] in ("music", "sfx")}
    names |= {alias: item for item in items for alias in item.pop("aliases", [])}
    if not names:
        return
    patterns = "\n".join(f'"{name}"' for name in names)
    done = subprocess.run(["git", "grep", "-n", "-F", "--no-color", "-f", "-", "--", "game", "crates", *_TEXT],
                          cwd=repo, input=patterns, capture_output=True, text=True)
    for line in done.stdout.splitlines():
        try:
            file, number, text = line.split(":", 2)
        except ValueError:
            continue
        if "/generated/" in file:
            continue
        for quoted in _QUOTED.findall(text):
            item = names.get(quoted)
            if not item or (item["kind"] == "music" and quoted == item["name"] and not _MUSIC_WORDS.search(text)):
                continue
            rows = uses[item["id"]]
            if len(rows) < 60 and not any(row.get("file") == file and row.get("line") == int(number) for row in rows):
                rows.append({"where": f"{file}:{number}", "file": file, "line": int(number), "text": text.strip()[:160]})


# --- collection -----------------------------------------------------------------

PROVIDERS: dict[str, tuple[str, Callable]] = {
    # library producer family -> (item kind, provider)
    "music": ("music", music),
    "sfx": ("sfx", sfx),
    "fonts": ("font", fonts),
}


def family_status(repo: Path) -> dict:
    """The library's producer families, present, missing or stale (`scripts/content_status.py`)."""
    sys.path.insert(0, str(repo / "scripts"))
    import content_status
    report = content_status.status(library_path(repo).resolve(), None, True)
    return report


def selected_files(repo: Path) -> tuple[dict, str | None]:
    """The selected game library's selected file set (`lib.content_libraries`,
    the same set the runtime reads), and a notice when it cannot be read: the
    items are then located by their workspace copies alone."""
    # The reader is this checkout's, whichever repository is indexed.
    scripts = str(Path(__file__).resolve().parents[3] / "scripts")
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    from lib.content_libraries import read_libraries
    try:
        library = next(iter(read_libraries([library_path(repo)]).values()))
        notes = library.advisories()
        return library.selected_files(), (" ".join(notes) or None)
    except (OSError, ValueError, KeyError) as error:
        return {}, f"The selected files do not read ({error}); items are located by their workspace copies."


def collect(repo: Path, out: Path, hashes, *, pack: Path, families: dict | None = None, log=print) -> dict:
    """The non-sprite items of the selected game. Never raises for a kind: its notice says why it is absent."""
    try:
        lib = library(repo)
    except (OSError, ValueError) as error:
        return {"kinds": {}, "items": {}, "kinds_notice": f"The library manifest does not read: {error}"}
    lib_dir = library_path(repo).parent
    root = asset_root(repo)
    selected, selection_notice = selected_files(repo)
    sidecars = SidecarCache(out / "kind_cache.json")
    uses: dict[str, list] = defaultdict(list)
    make = (families or {}).get("make")
    kinds: dict[str, dict] = {}
    items: list[dict] = []
    jobs = [(family, *PROVIDERS[family]) for family in lib.get("producers", {}) if family in PROVIDERS]
    jobs.append(("worlds", "world", worlds))
    for family, kind, provider in jobs:
        notices: list[str] = [selection_notice] if selection_notice else []
        ctx = {"repo": repo, "out": out, "config": lib.get("producers", {}).get(family, {}), "library_dir": lib_dir, "root": root,
               "selected": selected,
               "pack": pack, "hashes": hashes, "sidecars": sidecars, "uses": uses, "notices": notices, "fix": fix_for(repo, family, make)}
        try:
            found = provider(ctx)
        except Exception as error:  # noqa: BLE001 - one kind's failure must not hide the others
            found = []
            notices.append(f"{type(error).__name__}: {error}")
            log(f"NOTICE: the {kind} items are unavailable: {error}")
        items += found
        kinds[kind] = {"family": family, "count": len(found), "states": dict(Counter(i["state"] for i in found)),
                       "notices": notices, "fix": ctx["fix"], **ctx.get("extra", {})}
    try:
        text_uses(repo, items, uses)
    except OSError as error:
        for row in kinds.values():
            row["notices"].append(f"Uses in game text are unknown: {error}")
    for item in items:
        if not item.get("modified"):
            source = "World file date" if item["kind"] == "world" else "Asset file date"
            item["modified"] = chronology.latest_modification(
                chronology.modification(file.get("mtime"), source) for file in item["files"])
        # The bytes behind an item, for reviews: a review names the version it rated.
        # A sound effect is its clip, not the whole bank (`sfx`). Music versions are renders.
        paths = item.pop("review_paths", None) or sorted({f["path"].split("#", 1)[0] for f in item["files"]})
        item["version_files"] = [] if item["kind"] == "music" else [
            [path, hashes.digest(repo / path) if (repo / path).is_file() else None] for path in paths]
    by_id = {item["id"]: item for item in items}
    for item_id, rows in uses.items():
        if item_id in by_id:
            by_id[item_id]["uses"] = rows
            rooms = [row["where"] for row in rows if row.get("field")]
            if rooms and by_id[item_id]["state"] != "present":
                by_id[item_id]["reasons"].insert(0, f"{len(rooms)} room(s) ask for it, and the game cannot play it there: {', '.join(rooms[:4])}.")
            by_id[item_id]["related"] = sorted(set(by_id[item_id]["related"]) | {row["item"] for row in rows if row.get("item")})
    sidecars.save()
    return {"kinds": kinds, "items": by_id}
