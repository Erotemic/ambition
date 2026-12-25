"""Show the sound profiles of authored breakable placements."""

from __future__ import annotations

from collections import defaultdict
from pathlib import Path

from .ron_spans import Document

_SOUND_FIELDS = ("light", "heavy", "destroyed", "cut", "landing")
_SEVER_STYLES = {"Sever", "SeverParts"}


def placements(level: dict) -> list[dict]:
    """Read the breakable entities that the LDtk loader accepts."""
    rows = []
    for layer in level.get("layerInstances") or ():
        for entity in layer.get("entityInstances", ()):
            kind = entity["__identifier"]
            if kind not in {"Prop", "BreakablePlatform", "BreakablePogoOrb"}:
                continue
            fields = {field["__identifier"]: field.get("__value") for field in entity.get("fieldInstances", ())}
            if kind == "Prop" and fields.get("breakable") is not True:
                continue
            trigger = fields.get("trigger") if kind == "BreakablePlatform" else None
            hp = fields.get("max_hp")
            rows.append({
                "id": str(fields.get("id") or "").strip() or entity.get("iid", kind),
                "look": fields.get("kind" if kind == "Prop" else "look"),
                "material": fields.get("material"),
                "style": fields.get("fracture_style"),
                "stand": trigger in {"OnStand", "Either"},
                "hits": kind != "BreakablePogoOrb" and trigger != "OnStand",
                "survives": hp > 1 if isinstance(hp, (int, float)) else kind != "Prop",
            })
    return rows


def _string(doc: Document, span: tuple[int, int]) -> str:
    start, end = span
    return doc.string(start + 2 if doc[start] == "Some" and end > start else start)


def _takes(cue_id: str, items: dict):
    """The takes of a take set, as `ambition_sfx::SfxTakes` counts them."""
    for n in range(1, 33):
        take = f"{cue_id}.{n:02d}"
        if take not in items:
            return
        yield take


def _source(repo: Path, path: Path) -> str:
    path = path.resolve()
    return path.relative_to(repo).as_posix() if path.is_relative_to(repo) else str(path)


def _profile_data(repo: Path, path: Path):
    doc = Document(path.read_text())
    fields = doc.entries(doc.root())
    profiles = {}
    source = _source(repo, path)

    def cue(at: int) -> dict:
        return {"id": f"sfx:{doc.string(at)}", "path": source,
                "line": doc.text.count("\n", 0, doc.tokens[at].start()) + 1}

    for name, (start, _) in doc.entries(fields["profiles"][0]).items():
        row = doc.entries(start)
        profile = {field: cue(start + 2 if doc[start] == "Some" else start)
                   for field, (start, _) in row.items()
                   if field in _SOUND_FIELDS and doc[start] != "None"}
        profiles[name] = profile
    defaults = {name: _string(doc, span) for name, span in doc.entries(fields["look_defaults"][0]).items()} if "look_defaults" in fields else {}
    styles = {name: doc[start] for name, (start, _) in doc.entries(fields["look_styles"][0]).items()} if "look_styles" in fields else {}
    return profiles, defaults, styles


def attach(repo: Path, pack: Path, assets: dict, items: dict, index, procedural: dict[str, str]) -> None:
    """Link an authored response to its asset, room, and sound items."""
    from .edit_content import pack_sources

    profiles, defaults, styles, sheets = {}, {}, {}, {}
    if (pack / "pack.ron").is_file():
        _, _, sources = pack_sources(pack)
        for schema, path, library in sources:
            if library:
                continue
            if schema == "fracture_materials":
                profiles, defaults, styles = _profile_data(repo, pack / path)
            elif schema == "prop_sheets":
                doc = Document((pack / path).read_text())
                opening = next((at for at in doc.children(0, len(doc.tokens)) if doc[at] == "{"), None)
                if opening is None:
                    raise ValueError("Expected a map of prop sheets.")
                for name, (start, _) in doc.entries(opening).items():
                    sheet = doc.entries(start).get("sheet")
                    if sheet and doc[sheet[0]] != "None":
                        sheets[name] = _string(doc, sheet)

    def response(look, material=None, style=None, *, hits=True, survives=True, stand=False):
        material = material or defaults.get(look)
        style = style or styles.get(look, "Automatic")
        row = profiles.get(material, {})
        cues = []

        def add(event, clip):
            if not clip:
                return
            cue_id = clip["id"]
            takes = [] if cue_id in items else list(_takes(cue_id, items))
            if takes:
                # A take set: playback picks one of `<cue>.01`, `.02`, ...
                cues.extend({"event": f"{event} (take {n})", **clip, "id": take}
                            for n, take in enumerate(takes, 1))
                return
            entry = {"event": event, **clip}
            if cue_id not in items and (registry := procedural.get(cue_id.removeprefix("sfx:"))):
                entry["procedural"] = _source(repo, Path(registry))
            cues.append(entry)

        if hits and survives:
            add("Light hit", row.get("light"))
            add("Heavy hit", row.get("heavy") or row.get("light"))
        if hits and style in _SEVER_STYLES:
            add("Cut", row.get("cut"))
        # These cues are selected by the native breakable system.
        add("Break", row.get("destroyed") or {"id": "sfx:hit.impact.heavy",
                                             "path": "crates/ambition_vfx/src/fracture_material.rs"})
        if style != "ParticlesOnly" and (style != "SeverParts" or hits):
            add("Fragment landing", row.get("landing"))
        if stand:
            add("Stand-collapse warning", {"id": "sfx:world.stone.strain",
                                           "path": "crates/ambition_breakables/src/simulation.rs"})
        return {"material": material, "style": style, "cues": cues,
                "conditional_hit": hits and survives}

    groups = defaultdict(dict)
    placed_looks = set()
    for world in items.values():
        if world["kind"] != "world":
            continue
        for room in world["details"].get("rooms", ()):
            room_groups = {}
            for placement in room.pop("_breakable_placements", ()):
                look, material, style = (str(placement[key] or "").strip() or None for key in ("look", "material", "style"))
                asset = index.sheet(sheets.get(look, look)) if look else None
                options = {key: placement[key] for key in ("hits", "survives", "stand")}
                sounds = response(look, material, style, **options)
                key = (look, sounds["material"], sounds["style"], *options.values())
                placed_looks.add(look)
                group = room_groups.setdefault(key, {"look": look, "asset": asset, **sounds, "placements": []})
                group["placements"].append(placement["id"])
                if asset:
                    group = groups[asset].setdefault(key, {"look": look, **sounds, "rooms": []})
                    where = {"world": world["id"], "room": room["id"]}
                    if where not in group["rooms"]:
                        group["rooms"].append(where)
            if room_groups:
                room["breakable_sounds"] = list(room_groups.values())

    for look in sorted(defaults.keys() | styles.keys()):
        asset = index.sheet(sheets.get(look, look))
        if look not in placed_looks and asset:
            groups[asset][(look,)] = {"look": look, **response(look), "rooms": []}

    for asset, rows in groups.items():
        assets[asset]["breakable_sounds"] = list(rows.values())
        for cue_id in {cue["id"] for row in rows.values() for cue in row["cues"]}:
            if cue_id in items:
                items[cue_id].setdefault("breakable_assets", []).append(
                    {"id": asset, "display": assets[asset]["display"]})
