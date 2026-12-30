"""The characters each content pack declares, read from their owners.

Discovery, not validation: nothing here refuses content, registers a
character or prepares a body. The facts are the packs' own `pack.ron`
manifests and declared `character_catalog` sources, the worlds and typed
sources that name a character, and the Hall's own seating policy. The
Hall generator and the asset inspector both read the roster and the Hall
decisions from here (`docs/recipes/character-discovery.md`).

Scopes:

- `hosted` — the games the ordinary hub installs (`HUB_GAMES`), or a subset
  with the host's own rule that versus needs Mary-O and Sanic;
- `pack` — one pack, by directory, hub game, pack id or namespace;
- `repository` — every `game/*/assets/pack.ron`, hosted or standalone.

A character id is a cross-provider identity: two hosted packs that declare
one id are refused by the runtime's catalog assembly, so a bare id resolves
in the hosted scope. The inspector key stays `namespace:id`.
"""

from __future__ import annotations

import hashlib
import json
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable

from .ron_spans import Document

#: The games the hub installs, in install order, and each one's pack. The host
#: owns installation (`game/ambition_app/src/app/shell_host.rs`, names from
#: `hub_games.rs`); this is the tools' one copy of that list.
HUB_GAMES: tuple[tuple[str, str], ...] = (
    ("ambition", "game/ambition_content/assets"),
    ("sanic", "game/ambition_demo_sanic/assets"),
    ("mary_o", "game/ambition_demo_mary_o/assets"),
    ("smash", "game/ambition_demo_smash/assets"),
    ("versus", "game/ambition_app/assets"),
)
#: A hub game installed only with these others (`shell_host.rs`: versus).
HUB_REQUIRES = {"versus": ("mary_o", "sanic")}
SCOPES = ("hosted", "pack", "repository")

#: Typed references to a character in a pack's own sources: schema -> field -> kind.
#: Anything else that names a character (Rust, Yarn, programmatic rooms) is not
#: read, and a report says so rather than claiming absence.
TYPED_REFERENCES = {
    "encounter_waves": {"character": "encounter-wave"},
    "boss_profiles": {"character": "boss-profile"},
    "boss_sheets": {"parts": "boss-parts"},
    "smash_fighter": {"character": "smash-fighter"},
    "smash_rules": {"roster": "smash-roster"},
    "versus_seats": {"fighters": "versus-fighter"},
}
#: LDtk entity fields that place a character.
PLACEMENT_FIELDS = {"NpcSpawn": "character_id", "EnemySpawn": "character_id"}

#: The catalog tiers that the Hall admits.
HALL_TIERS = ("MainHall", "Basement", "Giant")


@dataclass
class Pack:
    root: Path
    id: str = ""
    namespace: str = ""
    provider: str | None = None
    hosted: bool = False
    sources: list[tuple[str, str, str | None]] = field(default_factory=list)
    state: str = "available"
    error: str | None = None

    def sources_of(self, schema: str) -> list[Path]:
        """Declared sources of `schema` that live in the pack (library sources are not read)."""
        return [self.root / path for kind, path, library in self.sources if kind == schema and library is None]

    def describe(self, repo: Path) -> dict:
        return {"pack": self.id, "namespace": self.namespace, "provider": self.provider, "hosted": self.hosted,
                "root": _rel(repo, self.root), "state": self.state, "error": self.error}


@dataclass
class Character:
    id: str
    pack: Pack
    source: Path
    line: int
    row: dict

    @property
    def key(self) -> str:
        return f"{self.pack.namespace}:{self.id}"

    def get(self, name: str, default=None):
        return self.row.get(name, default)

    @property
    def display(self) -> str:
        return self.row.get("display_name") or self.id

    @property
    def parent(self) -> tuple[str, str] | None:
        """`("form_of" | "part_of", parent id)` when the row declares one."""
        for relation in ("form_of", "part_of"):
            if self.row.get(relation):
                return relation, self.row[relation]
        return None


@dataclass
class Roster:
    scope: str
    games: list[str]
    packs: list[Pack]
    excluded: list[dict]
    characters: dict[str, Character]
    by_id: dict[str, list[str]]

    @property
    def complete(self) -> bool:
        return all(pack.state == "available" for pack in self.packs)

    def coverage(self, repo: Path) -> dict:
        return {"scope": self.scope, "games": self.games, "complete": self.complete,
                "packs": [pack.describe(repo) for pack in self.packs], "excluded": self.excluded}

    def resolve(self, name: str) -> list[Character]:
        """Exact key (`namespace:id`) or id, case-insensitive."""
        wanted = name.strip().lower()
        if wanted in (key.lower() for key in self.characters):
            return [c for key, c in self.characters.items() if key.lower() == wanted]
        return [self.characters[key] for cid, keys in self.by_id.items() if cid.lower() == wanted for key in keys]


class SourceCache:
    """Projections of source files, reused while a file's size and mtime hold.
    A disposable cache: deleting it costs one cold read."""

    def __init__(self, path: Path | None):
        self.path = path
        self.saved: dict = {}
        self.used: dict = {}
        if path is not None:
            try:
                self.saved = json.loads(path.read_text())
            except (OSError, ValueError):
                self.saved = {}

    def get(self, kind: str, source: Path, compute):
        key = f"{kind}:{source}"
        stamp = _stamp(source)
        entry = self.saved.get(key)
        if not entry or entry["stamp"] != stamp:
            entry = {"stamp": stamp, "value": compute(source)}
        self.used[key] = entry
        return entry["value"]

    def save(self) -> None:
        if self.path is None or all(self.saved.get(key) == entry for key, entry in self.used.items()):
            return
        self.saved = dict(self.saved, **self.used)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.path.write_text(json.dumps(self.saved))


def _rel(repo: Path, path: Path) -> str:
    """`path` relative to `repo` as declared (a worlds symlink keeps its pack path)."""
    import os
    for candidate, base in ((os.path.abspath(path), os.path.abspath(repo)), (path.resolve(), repo.resolve())):
        try:
            return Path(candidate).relative_to(base).as_posix()
        except ValueError:
            continue
    return str(path)


def read_pack(root: Path, provider: str | None = None, hosted: bool = False) -> Pack:
    """A pack's identity and declared sources, from its `pack.ron`."""
    pack = Pack(root=root, provider=provider, hosted=hosted)
    try:
        manifest = Document((root / "pack.ron").read_text()).document_value()
        pack.id = manifest["id"]
        pack.namespace = manifest.get("namespace") or manifest["id"]
        pack.sources = [(row["schema"], row["path"], row.get("library")) for row in manifest.get("sources", [])]
    except (OSError, ValueError, KeyError, TypeError) as error:
        pack.state, pack.error = "unavailable", f"{root / 'pack.ron'}: {error}"
        pack.id = pack.id or root.parent.name
        pack.namespace = pack.namespace or pack.id
    return pack


def hub_selection(games: Iterable[str] | None) -> tuple[list[str], list[dict]]:
    """The hub games a selection installs, and those it leaves out, with the reason."""
    names = [name for name, _ in HUB_GAMES]
    chosen = list(names) if games is None else [g for g in games]
    unknown = [g for g in chosen if g not in names]
    if unknown:
        raise ValueError(f"unknown hub game(s) {unknown}; the hub installs {names}")
    excluded = [{"game": g, "reason": "not selected"} for g in names if g not in chosen]
    installed = []
    for game in names:
        if game not in chosen:
            continue
        missing = [need for need in HUB_REQUIRES.get(game, ()) if need not in chosen]
        if missing:
            excluded.append({"game": game, "reason": f"needs {', '.join(missing)} (the host installs it only with them)"})
        else:
            installed.append(game)
    return installed, excluded


def select_packs(repo: Path, scope: str = "hosted", games: Iterable[str] | None = None,
                 pack: str | Path | None = None) -> tuple[list[Pack], list[str], list[dict]]:
    """The packs a scope reads, the hub games it installs, and what it leaves out."""
    hub = dict(HUB_GAMES)
    provider_of = {(repo / path).resolve(): game for game, path in HUB_GAMES}
    if scope == "hosted":
        installed, excluded = hub_selection(games)
        return [read_pack(repo / hub[g], g, True) for g in installed], installed, excluded
    if scope == "repository":
        roots = sorted({p.parent.resolve() for p in repo.glob("game/*/assets/pack.ron")})
        packs = [read_pack(root, provider_of.get(root), root in provider_of) for root in roots]
        return packs, [g for g, _ in HUB_GAMES], []
    if scope == "pack":
        if pack is None:
            raise ValueError("the pack scope needs a pack: a directory, hub game, pack id or namespace")
        text = str(pack)
        if text in hub:
            root = (repo / hub[text]).resolve()
        elif Path(text).is_dir():
            root = Path(text).resolve()
        else:
            matches = [p for p in select_packs(repo, "repository")[0] if text in (p.id, p.namespace)]
            if len(matches) != 1:
                raise ValueError(f"no pack is named {text!r}")
            root = matches[0].root
        return [read_pack(root, provider_of.get(root), root in provider_of)], [], []
    raise ValueError(f"unknown scope {scope!r}; choose {SCOPES}")


def catalog_rows(path: Path) -> list[tuple[str, int, dict]]:
    """`(id, line, row)` for each row of a catalog file's `characters` map (only
    that map). A file that states only shared presets has none."""
    doc = Document(path.read_text())
    span = doc.entries(doc.root()).get("characters")
    if span is None:
        return []
    start = span[0]
    if doc[start] != "{":
        raise ValueError(f"{path}: `characters` is not a map")
    return [(cid, doc.line(span[0] - 2), doc.value(span[0])) for cid, span in doc.entries(start).items()]


def roster(repo: Path, scope: str = "hosted", games: Iterable[str] | None = None,
           pack: str | Path | None = None, cache: SourceCache | None = None) -> Roster:
    """Every declared character row in the scope. An unreadable pack or catalog
    is reported on its pack and leaves the other packs' rows."""
    packs, installed, excluded = select_packs(repo, scope, games, pack)
    characters: dict[str, Character] = {}
    by_id: dict[str, list[str]] = defaultdict(list)
    for item in packs:
        if item.state != "available":
            continue
        for path in item.sources_of("character_catalog"):
            try:
                rows = cache.get("catalog", path, catalog_rows) if cache else catalog_rows(path)
            except (OSError, ValueError, KeyError) as error:
                item.state, item.error = "partial", f"{_rel(repo, path)}: {error}"
                continue
            for cid, line, row in rows:
                character = Character(cid, item, path, line, row if isinstance(row, dict) else {})
                if character.key in characters:
                    item.state, item.error = "partial", f"{cid} is declared twice in {item.id}"
                    continue
                characters[character.key] = character
                by_id[cid].append(character.key)
    if cache:
        cache.save()
    return Roster(scope, installed, packs, excluded, characters, dict(by_id))


# --- known uses ---------------------------------------------------------------


def _stamp(path: Path) -> list:
    try:
        stat = path.stat()
        return [str(path), stat.st_size, stat.st_mtime_ns]
    except OSError:
        return [str(path), None]


def _walk(value: Any, keys: dict[str, str]):
    """Yield `(kind, character id)` for each typed reference field in `value`."""
    if isinstance(value, dict):
        for name, item in value.items():
            if name in keys:
                for cid in item if isinstance(item, list) else [item]:
                    if isinstance(cid, str):
                        yield keys[name], cid
            else:
                yield from _walk(item, keys)
    elif isinstance(value, list):
        for item in value:
            yield from _walk(item, keys)


def world_files(item: Pack) -> list[Path]:
    """The LDtk worlds a pack's `world_manifest` sources name."""
    files = []
    for manifest in item.sources_of("world_manifest"):
        try:
            data = Document(manifest.read_text()).document_value()
        except (OSError, ValueError):
            continue
        files += [item.root / "worlds" / Path(row["file"]).name for row in data.get("worlds", []) if isinstance(row, dict) and row.get("file")]
    return list(dict.fromkeys(files))


def _world_uses(path: Path) -> list[dict]:
    project = json.loads(path.read_text())
    uses = []
    for level in project.get("levels", []):
        fields = {f.get("__identifier"): f.get("__value") for f in level.get("fieldInstances", [])}
        hall = bool(fields.get("gallery"))
        for layer in level.get("layerInstances") or []:
            for entity in layer.get("entityInstances", []):
                wanted = PLACEMENT_FIELDS.get(entity.get("__identifier"))
                if not wanted:
                    continue
                for f in entity.get("fieldInstances", []):
                    if f.get("__identifier") == wanted and isinstance(f.get("__value"), str) and f["__value"]:
                        uses.append({"id": f["__value"], "kind": "hall-exhibit" if hall else "placement",
                                     "entity": entity["__identifier"], "room": level.get("identifier"), "iid": entity.get("iid")})
    return uses


def known_uses(repo: Path, packs: list[Pack], cache: SourceCache | None = None) -> tuple[dict[str, list[dict]], list[dict]]:
    """Character id -> known references, and the sources read (with state).

    Reads world placements and the typed references in `TYPED_REFERENCES`."""
    cache = cache or SourceCache(None)
    uses: dict[str, list[dict]] = defaultdict(list)
    read: list[dict] = []
    for item in packs:
        if item.state == "unavailable":
            continue
        worlds = world_files(item)
        for path in worlds:
            try:
                found = cache.get("world", path, _world_uses)
            except (OSError, ValueError) as error:
                read.append({"source": _rel(repo, path), "kind": "world", "pack": item.id, "state": "unavailable", "error": str(error)})
                continue
            read.append({"source": _rel(repo, path), "kind": "world", "pack": item.id, "state": "read"})
            for use in found:
                uses[use["id"]].append(dict(use, pack=item.id, source=_rel(repo, path)))
        if not worlds:
            read.append({"source": item.id, "kind": "programmatic rooms", "pack": item.id, "state": "not read",
                         "note": "this pack declares no LDtk worlds; its rooms are built in code"})
        for schema, keys in TYPED_REFERENCES.items():
            for path in item.sources_of(schema):
                try:
                    found = cache.get("refs:" + schema, path, lambda p, keys=keys: [list(ref) for ref in _walk(Document(p.read_text()).document_value(), keys)])
                except (OSError, ValueError) as error:
                    read.append({"source": _rel(repo, path), "kind": schema, "pack": item.id, "state": "unavailable", "error": str(error)})
                    continue
                read.append({"source": _rel(repo, path), "kind": schema, "pack": item.id, "state": "read"})
                for kind, cid in found:
                    uses[cid].append({"id": cid, "kind": kind, "pack": item.id, "source": _rel(repo, path)})
    cache.save()
    return dict(uses), read


# --- the Hall -----------------------------------------------------------------


@dataclass
class HallPlan:
    """The Hall's exhibits by floor, in seating order, and why each row of the
    roster has (or has not) a stand of its own."""
    main: list[str]
    basement: list[str]
    giants: list[str]
    dialogue: dict[str, str]
    unnamed: list[str]
    decisions: dict[str, dict]


def parse_wings(order_text: str) -> list[tuple[str, list[str]]]:
    """The wings of an order file: ``[name]`` lines, each followed by its ids,
    one a line; ``#`` starts a comment. An id named twice is an error."""
    wings: list[tuple[str, list[str]]] = []
    seen: set[str] = set()
    for raw in order_text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            wings.append((line[1:-1].strip(), []))
            continue
        if not wings:
            raise ValueError(f"{line!r} is named before any [wing]")
        if line in seen:
            raise ValueError(f"{line!r} is named twice in the Hall order")
        seen.add(line)
        wings[-1][1].append(line)
    return wings


def order_by_wings(ids: list[str], wings: list[tuple[str, list[str]]]) -> tuple[list[str], list[str]]:
    """``ids`` in wing order, then the ids no wing names in their own order."""
    rank = {cid: index for index, cid in enumerate(cid for _name, members in wings for cid in members)}
    named = sorted((cid for cid in ids if cid in rank), key=rank.__getitem__)
    unnamed = [cid for cid in ids if cid not in rank]
    return named + unnamed, unnamed


def asset_kind(row) -> str:
    """A cast row can supply the art of a thing or a vehicle."""
    kinds = ((row.get("cast") or {}).get("roles") or {}).get("kind", [])
    if "thing" in kinds:
        return "interactables"
    if "vehicle" in kinds:
        return "vehicles"
    return "characters"


def hall_plan(cast: Roster, order_text: str = "") -> HallPlan:
    """The Hall's seating policy, over a hosted roster.

    The first hub game's rows (Ambition) are seated by tier, forms and parts
    excepted: the Hall shows a form or a part on its character. Every later
    game's rows are seated too, except a STAND-IN — a row wearing a sheet a
    row before it already wears (Smash's duelists wear the player robots')
    — and a provider row may not be Giant. The order file orders; it never
    admits. A row with an unknown tier is refused, not dropped."""
    decisions: dict[str, dict] = {}
    floors: dict[str, list[str]] = {tier: [] for tier in HALL_TIERS}
    dialogue: dict[str, str] = {}
    worn: dict[str, str] = {}
    first = cast.packs[0].provider if cast.packs else None
    seated: set[str] = set()
    by_pack: dict[str, list[Character]] = defaultdict(list)
    for character in cast.characters.values():
        by_pack[character.pack.id].append(character)
    for item in cast.packs:
        rows = by_pack.get(item.id, [])
        if item.provider == first:
            for c in rows:
                if c.get("manifest"):
                    worn.setdefault(c.get("manifest"), c.key)
        for tier_pass in (("MainHall",), ("Basement",), ("Giant",)) if item.provider != first else ((None,),):
            for c in rows:
                tier = c.get("tier") or "MainHall"
                if tier not in HALL_TIERS:
                    raise ValueError(f"{c.id!r} has tier {tier!r}; the Hall seats {HALL_TIERS}")
                if tier_pass != (None,) and tier not in tier_pass:
                    continue
                if asset_kind(c) == "interactables":
                    decisions[c.key] = {"decision": "prop", "reason": "an interactable prop has no stand"}
                    continue
                if c.parent:
                    relation, parent = c.parent
                    decisions[c.key] = {"decision": "represented-by-parent", "reason": f"{relation} {parent}", "parent": parent}
                    continue
                if item.provider != first:
                    if tier == "Giant":
                        raise ValueError(f"provider row {c.id!r} is Giant tier; providers seat MainHall or Basement")
                    manifest = c.get("manifest")
                    if manifest is not None and manifest in worn:
                        decisions[c.key] = {"decision": "stand-in", "reason": f"wears {manifest}, already shown by {worn[manifest]}",
                                            "represented_by": worn[manifest]}
                        continue
                    if manifest is not None:
                        worn[manifest] = c.key
                if c.id in seated:
                    decisions[c.key] = {"decision": "duplicate-id", "reason": "another hosted pack declares this id"}
                    continue
                if c.get("hall_dialogue_id"):
                    dialogue[c.id] = c.get("hall_dialogue_id")
                floors[tier].append(c.id)
                seated.add(c.id)
                decisions[c.key] = {"decision": "exhibit", "tier": tier}
    wings = parse_wings(order_text) if order_text else []
    unnamed: list[str] = []
    for tier in HALL_TIERS:
        floors[tier], missing = order_by_wings(floors[tier], wings)
        unnamed += missing
    return HallPlan(floors["MainHall"], floors["Basement"], floors["Giant"], dialogue, unnamed, decisions)


def hall_wing_sources(cast: Roster, chargen_root: Path, boss_profiles: Path, boss_sheets: Path) -> tuple[set[str], set[str]]:
    """Find characters with chargen art and characters with boss roles: chargen art
    (a recipe's `game.character_id`, or a manifest a recipe draws) and boss roles
    (a boss profile or boss parts, a `boss` tag or encounter role, and the
    parents of those)."""
    import yaml

    recipes = sorted(chargen_root.rglob("*.chargen.yaml"))
    if not recipes:
        raise ValueError(f"No chargen recipes in {chargen_root}. Initialize the sprite renderer submodule.")
    targets = {path.name.removesuffix(".chargen.yaml") for path in recipes}
    chargen = set()
    for path in recipes:
        cid = ((yaml.load(path.read_text(), Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader)) or {}).get("game") or {}).get("character_id")
        if cid:
            chargen.add(cid)
    bosses = {cid for _kind, cid in _walk(Document(boss_profiles.read_text()).document_value(), {"character": "boss"})}
    bosses |= {cid for _kind, cid in _walk(Document(boss_sheets.read_text()).document_value(), {"parts": "boss"})}
    parents = {}
    for c in cast.characters.values():
        manifest = c.get("manifest")
        if manifest and Path(manifest).stem.removesuffix("_spritesheet") in targets:
            chargen.add(c.id)
        roles = ((c.get("cast") or {}).get("roles") or {}) if isinstance(c.get("cast"), dict) else {}
        if "boss" in (c.get("tags") or []) or {"boss", "boss-mount"}.intersection(roles.get("encounter", [])):
            bosses.add(c.id)
        if c.parent:
            parents[c.id] = c.parent[1]
    for cid in tuple(bosses):
        while cid in parents and parents[cid] not in bosses:
            cid = parents[cid]
            bosses.add(cid)
    return chargen, bosses


def hall_category(character: Character, chargen: set[str], bosses: set[str]) -> str | None:
    """Select the exhibit room from the catalog and art sources."""
    if asset_kind(character) == "interactables":
        return None
    tags = set(character.get("tags") or [])
    cast_info = character.get("cast") or {}
    ecology = set(cast_info.get("roles", {}).get("ecology", []))
    if character.id in bosses:
        return "bosses"
    if "developed" in tags or cast_info.get("importance") == "Primary" or "player" in tags:
        return "main"
    if tags.intersection({"ghost", "spirit", "cloud_sheep", "spectral", "undead", "fantasy", "goblin", "fey", "draconic", "elemental", "yokai", "cryptid", "power_creep"}):
        return "fantasy"
    species = tags.intersection({"bird", "dinosaur", "fish", "insect", "lizard"})
    animal = "animal" in tags or ecology.intersection({"wildlife", "prehistoric"}) or (
        species and not tags.intersection({"npc", "humanoid", "story"})
    )
    if animal and (tags.intersection({"prehistoric", "dinosaur", "ice_age"}) or "prehistoric" in ecology):
        return "prehistoric"
    if animal:
        return "animals"
    if tags.intersection({"machine", "robot", "automaton", "mechanical", "civilian_robot"}):
        return "machines"
    if "enemy" in tags and "peaceful" not in tags:
        return "adversaries"
    return "chargen"



def hall_seats(path: Path) -> dict[str, list[str]]:
    """Character id -> the Hall rooms that actually seat it, from the generated world."""
    seats: dict[str, list[str]] = defaultdict(list)
    for use in _world_uses(path):
        if use["kind"] == "hall-exhibit":
            seats[use["id"]].append(use["room"])
    return dict(seats)


def fingerprint(paths: Iterable[Path]) -> str:
    """A cheap stamp of source files: sizes and modification times, not contents."""
    return hashlib.sha256(json.dumps([_stamp(p) for p in sorted(set(paths))]).encode()).hexdigest()[:16]
