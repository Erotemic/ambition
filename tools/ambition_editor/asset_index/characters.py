"""Character discovery: who is declared where, what art each selects, which
designs the renderer can make that no character selects, where characters
are used, and the Hall's decision for each one.

    python3 scripts/asset_inspector.py characters summary
    python3 scripts/asset_inspector.py characters inspect solid_snake
    python3 scripts/asset_inspector.py characters list --where unconnected

Each answer names its evidence and the sources it read. Nothing here
validates, registers, publishes, regenerates or builds; an unused design
is an ordinary state (`docs/recipes/character-discovery.md`).

Cost: the roster, uses and Hall read authored sources (a second or two cold,
cached by file stamps). Design questions also need the renderer's source
product plan (`products --catalog`, several seconds), cached by the stamps
of the renderer's sources and the selected publication.
"""

from __future__ import annotations

import json
import re
from collections import Counter, defaultdict
from pathlib import Path

from . import cast
from .ron_spans import Document

PRODUCTS_SCHEMA = "ambition.character_products.v1"
#: Design intents, strongest evidence first.
INTENTS = ("character", "form", "part", "outside-scope", "support", "excluded", "alternate-design", "alternative-art",
           "study", "named-design", "unclassified", "unknown")
BUCKETS = {
    "unconnected": "named designs selected in the publication that no character in this scope selects",
    "unpublished": "named designs the publication has not selected",
    "alternatives": "replacement or earlier art for a character that selects other art",
    "support": "review studies, art the runtime collection excludes (with its reason), and art other sources name",
    "unclassified": "character art with no declared intent (no actor hint)",
    "unknown": "designs whose source, plan, publication or registration evidence is unavailable",
}
LISTS = {
    "unplaced": "characters with no known non-Hall use in the sources read",
    "missing-hall": "characters with no seat in the generated Hall, with the Hall's decision",
    "unpublished-art": "characters whose selected art the selected publication lacks (unknown when its index is absent)",
    "drafts": "unmerged character drafts (not admitted by any pack)",
}
#: What `list --where` accepts: every design bucket and every character list.
WHERE = (*BUCKETS, *LISTS)
#: One vocabulary for a sheet in the selected publication (`paths.publication_file`):
#: its selection, and whether the selected payload is present.
SELECTED, NOT_SELECTED, PAYLOAD_ABSENT, UNKNOWN = "selected", "not selected", "selected, payload absent", "unknown"
HALL_COMMAND = "(cd tools/ambition_ldtk_tools && python3 -m ambition_ldtk_tools.generate_hall_of_characters)"


def _rel(repo: Path, path: Path | str) -> str:
    return cast._rel(repo, Path(path))


class Discovery:
    """The facts for one scope, each read once and only when asked for."""

    def __init__(self, repo: Path, out: Path, *, scope="hosted", games=None, pack=None, python=None,
                 refresh=False, product_report=None):
        """`product_report`: a renderer product report the caller already has
        (a full build's inventory), used instead of a second discovery."""
        self.repo, self.out, self.python, self.refresh = repo, out, python, refresh
        self.cache = cast.SourceCache(None if refresh else out / "character-sources.json")
        if refresh:
            self.cache.path = out / "character-sources.json"
        self.roster = cast.roster(repo, scope, games, pack, self.cache)
        self.hosted = self.roster if scope == "hosted" and games is None else cast.roster(repo, "hosted", cache=self.cache)
        self._repository = None
        self._uses = None
        self._plan = None
        self._products = dict(compact_products(product_report), cache="from the build's product report") if product_report else None
        self._publication = None
        self._designs = None
        self._sheet_refs = None

    # --- owner facts, lazily ---

    @property
    def repository(self) -> cast.Roster:
        if self._repository is None:
            self._repository = self.roster if self.roster.scope == "repository" else cast.roster(self.repo, "repository", cache=self.cache)
        return self._repository

    def uses(self) -> tuple[dict, list]:
        if self._uses is None:
            packs = {p.root: p for p in [*self.roster.packs, *self.hosted.packs]}
            self._uses = cast.known_uses(self.repo, list(packs.values()), self.cache)
        return self._uses

    def hall(self) -> cast.HallPlan | None:
        if self._plan is None:
            order_file = self.repo / "tools/ambition_ldtk_tools/specs/hall_of_characters_order.txt"
            try:
                # The order file orders the seats; it never decides one.
                order = order_file.read_text() if order_file.is_file() else ""
                self._plan = cast.hall_plan(self.hosted, order)
            except (OSError, ValueError) as error:
                self._plan = error
        return None if isinstance(self._plan, Exception) else self._plan

    def publication(self) -> dict | None:
        """The selected publication's logical files, or None when its index is absent."""
        if self._publication is None:
            from .paths import publication_file
            try:
                path = publication_file(self.repo)
                self._publication = {"files": json.loads(path.read_text())["files"], "root": path.parent} if path else {}
            except (OSError, ValueError, KeyError, TypeError):
                self._publication = {}
        return self._publication or None

    def products(self) -> dict:
        if self._products is None:
            self._products = product_catalog(self.repo, self.out, self.python, refresh=self.refresh)
        return self._products

    def sheet_references(self) -> dict[str, list[str]]:
        """Logical sheet path -> declared non-catalog sources that name it exactly."""
        if self._sheet_refs is None:
            refs: dict[str, list[str]] = defaultdict(list)
            for item in self.roster.packs:
                for schema, path, library in item.sources:
                    if library is not None or schema in ("character_catalog", "yarn_dialogue"):
                        continue
                    try:
                        text = (item.root / path).read_text()
                    except OSError:
                        continue
                    for logical in set(re.findall(r'"((?:game://)?sprites/[^"]+_spritesheet\.ron)"', text)):
                        refs[logical.removeprefix("game://")].append(_rel(self.repo, item.root / path))
            self._sheet_refs = dict(refs)
        return self._sheet_refs

    # --- facts about one character ---

    def published(self, sheets: list[str]) -> bool | None:
        """Whether the selected publication holds any of `sheets`; None when its index is absent."""
        publication = self.publication()
        if publication is None:
            return None
        return any(sheet in publication["files"] for sheet in sheets)

    def art(self, manifest: str | None) -> dict:
        if not manifest:
            return {"manifest": None, "state": "none declared"}
        publication = self.publication()
        if publication is None:
            return {"manifest": manifest, "state": UNKNOWN, "note": "the selected publication index is absent"}
        entry = publication["files"].get(manifest.removeprefix("game://"))
        if entry is None:
            return {"manifest": manifest, "state": NOT_SELECTED}
        present = (publication["root"] / entry["path"]).is_file()
        return {"manifest": manifest, "state": SELECTED if present else PAYLOAD_ABSENT,
                "producer": entry.get("unit")}

    def example(self, c: cast.Character, wanted) -> str | None:
        """A row of the same pack that already has `wanted`, as `id (source:line)`."""
        for other in self.roster.characters.values():
            if other.pack is c.pack and other is not c and not other.parent and wanted(other):
                return f"{other.id} ({_rel(self.repo, other.source)}:{other.line})"
        return None

    def construction(self, c: cast.Character, uses: list[dict]) -> dict:
        """What the owners say about building this character in each context,
        with a same-pack example for a route it does not take. Facts, not a
        check: a prepared body and a successful spawn are never claimed."""
        facts, routes = [], {}
        moves = c.get("locomotion") is not None or c.get("locomotion_preset") is not None
        placed = sorted({u["entity"] for u in uses if u.get("entity") and u["kind"] == "placement"})
        if c.parent:
            routes["form/part"] = f"a {c.parent[0].replace('_of', '')} of {c.parent[1]}: it is built through its parent's route"
        if c.pack.provider == "ambition":
            if moves and c.get("manifest"):
                routes["room"] = ("Ambition registers a definition from this row: it states "
                                  + ("locomotion" if c.get("locomotion") is not None else f"locomotion_preset {c.get('locomotion_preset')!r}")
                                  + " and a manifest")
            elif moves:
                routes["room"] = "the row states locomotion but no manifest, so Ambition registers no definition (nothing to wear)"
            else:
                example = self.example(c, lambda o: o.get("locomotion_preset") is not None and o.get("manifest"))
                routes["room"] = ("no registered definition (the row states no locomotion): a room placement builds the body "
                                  "from its own archetype" + (f"; to register one, state locomotion_preset as {example} does" if example else ""))
        elif c.pack.provider:
            routes["room"] = f"the {c.pack.provider} provider builds a definition from every row of its catalog"
        else:
            routes["room"] = f"{c.pack.id} is not installed by the hub; its own app builds it"
        if placed:
            routes["room"] += f"; placed as {', '.join(placed)}"
        hall = self.hall()
        decision = (hall.decisions.get(c.key) or {}).get("decision") if hall else None
        routes["hall"] = {"exhibit": "the Hall policy exhibits it", None: "unknown (not in the hub composition or the policy did not read)"}.get(
            decision, f"the Hall shows it another way ({decision})")
        fighters = sorted({u["source"] for u in uses if u["kind"] == "smash-fighter"})
        roster = any(u["kind"] in ("smash-roster", "versus-fighter") for u in uses)
        if fighters:
            routes["fighter"] = f"a fighter source names it ({', '.join(fighters)})" + ("; on a roster" if roster else "")
        elif roster:
            routes["fighter"] = "on a roster, with no fighter source of its own (composition supplies the rest)"
        else:
            example = next((f"{u['id']} ({u['source']})" for cid, rows in self.uses()[0].items() for u in rows if u["kind"] == "smash-fighter"), None)
            routes["fighter"] = "no fighter source or roster entry names it" + (f"; an example fighter source: {example}" if example else "")
        facts = [f"{context}: {text}." for context, text in routes.items()]
        return {"facts": facts, "routes": routes, "unknown": "a prepared body and a successful spawn were not checked",
                "check": "python3 scripts/asset_inspector.py preflight --character " + c.id}

    def hall_status(self, c: cast.Character, seats: list[dict]) -> dict:
        plan = self.hall()
        rooms = sorted({u["room"] for u in seats})
        if plan is None:
            return {"state": "unknown", "reason": f"the Hall policy did not read: {self._plan}", "seats": rooms}
        decision = plan.decisions.get(c.key)
        if decision is None:
            state = "not in the hub composition" if not c.pack.hosted else "unknown"
            return {"state": state, "seats": rooms}
        if decision["decision"] == "exhibit":
            if rooms:
                return {"state": "seated", "tier": decision["tier"], "seats": rooms}
            return {"state": "selected, not seated", "tier": decision["tier"], "seats": [], "next": HALL_COMMAND}
        status = {"state": decision["decision"], "reason": decision["reason"], "seats": rooms}
        if rooms:
            status["note"] = "seated anyway: the generated Hall predates this decision"
        return status

    def character(self, c: cast.Character) -> dict:
        uses, _ = self.uses()
        mine = uses.get(c.id, [])
        seats = [u for u in mine if u["kind"] == "hall-exhibit"]
        gameplay = [u for u in mine if u["kind"] != "hall-exhibit"]
        art = self.art(c.get("manifest"))
        return {
            "key": c.key, "id": c.id, "display": c.display, "pack": c.pack.id, "namespace": c.pack.namespace,
            "provider": c.pack.provider, "hosted": c.pack.hosted,
            "source": f"{_rel(self.repo, c.source)}:{c.line}",
            "relations": {name: c.get(name) for name in ("form_of", "part_of", "derived_from") if c.get(name)},
            "art": art,
            "uses": gameplay,
            "hall": self.hall_status(c, seats),
            "construction": self.construction(c, mine),
        }

    # --- designs the renderer can make ---

    def designs(self) -> dict[str, dict]:
        if self._designs is None:
            self._designs = relate_designs(self)
        return self._designs

    def drafts(self) -> list[dict]:
        found = []
        for item in self.roster.packs:
            for path in sorted((item.root / "data" / "character_drafts").glob("*.ron")):
                try:
                    row = Document(path.read_text()).document_value()
                except (OSError, ValueError) as error:
                    found.append({"source": _rel(self.repo, path), "pack": item.id, "state": "unreadable", "error": str(error)})
                    continue
                cid = row.get("id") if isinstance(row, dict) else None
                manifest = row.get("manifest") if isinstance(row, dict) else None
                owners = self.repository.by_id.get(cid, []) if cid else []
                wearers = [c.key for c in self.repository.characters.values() if manifest and c.get("manifest") == manifest]
                found.append({"source": _rel(self.repo, path), "pack": item.id, "id": cid, "manifest": manifest,
                              "admitted": False, "declared_elsewhere": owners, "manifest_selected_by": wearers})
        return found


def compact_products(report: dict) -> dict:
    """The character products of a renderer product report: `products
    --catalog` (`actor_hint`) or the full inventory a build already has (the
    target's actor metadata). Both name the same targets and sheets."""
    units = {}
    for uid, unit in report.get("units", {}).items():
        if not uid.startswith("target:") or unit.get("kind") not in ("characters", "actor"):
            continue
        sheets = [unit["root"] + "/" + rel for rel in unit.get("required", []) if rel.endswith("_spritesheet.ron")]
        if not sheets:
            continue
        generator = unit.get("generator") or {}
        hint = unit.get("actor_hint")
        if hint is None and "metadata" in unit:
            actor = (unit.get("metadata") or {}).get("actor") or {}
            hint = {key: actor[key] for key in ("character_id", "display_name") if actor.get(key)}
            # The renderer's own rule for a review sheet: a config under `configs/review/`.
            parts = Path(generator.get("source") or "").parts
            if "configs" in parts and "review" in parts:
                hint["review"] = True
            hint = hint or None
        units[uid] = {"target": unit.get("target") or uid.removeprefix("target:"), "sheets": sheets, "hint": hint,
                      "source": generator.get("source"), "command": unit.get("repair"),
                      "source_state": unit.get("source_state")}
    return {"schema": PRODUCTS_SCHEMA, "complete": bool(report.get("complete")), "units": units,
            "warnings": list(report.get("warnings", [])), "failures": list(report.get("failures", [])),
            "available": bool(report.get("units"))}


def _environment_stamp(repo: Path, python: str | None) -> str:
    """The renderer interpreter and its installed packages, by stamp: a repaired
    environment changes it, so an incomplete discovery is not reused after."""
    from . import sources
    import shutil
    exe = Path(shutil.which(sources.renderer_python(repo, python)) or sources.renderer_python(repo, python))
    roots = [exe, *exe.parent.parent.glob("lib/python*/site-packages"), *Path.home().glob(".local/lib/python*/site-packages")]
    return cast.fingerprint(roots)


def product_catalog(repo: Path, out: Path, python: str | None = None, *, refresh: bool = False) -> dict:
    """The renderer's character product plans, cached by the stamps of the
    renderer's sources. An incomplete discovery is reused only while the
    interpreter's environment is unchanged; `refresh` discards the cache."""
    from . import sources

    renderer = repo / "tools/ambition_sprite2d_renderer"
    inputs = [path for top in ("ambition_sprite2d_renderer", "assets", "scripts")
              for path in (renderer / top).rglob("*")
              if path.is_file() and path.suffix != ".pyc" and not any(part in ("__pycache__", ".cache", ".venv", "build", ".profiles") for part in path.parts)]
    library = repo / "game/ambition_content_library"
    inputs += [library / "library.json", library / "authored/sprites.yaml"]
    stamp = cast.fingerprint(inputs)
    cache = out / "character-products.json"
    try:
        saved = {} if refresh else json.loads(cache.read_text())
        if saved.get("schema") == PRODUCTS_SCHEMA and saved.get("stamp") == stamp and (
                saved.get("complete") or saved.get("environment") == _environment_stamp(repo, python)):
            return dict(saved, cache="matching-inputs")
    except (OSError, ValueError):
        pass
    result = dict(compact_products(sources.products(repo, python, catalog=True)), stamp=stamp, cache="refreshed")
    if not result["complete"]:
        result["environment"] = _environment_stamp(repo, python)
    if result["available"]:
        out.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps(result))
    return result


def _lineages(repo: Path) -> dict[str, dict]:
    """Renderer target -> the design lineage that lists it, with its character."""
    import yaml
    try:
        data = yaml.load((repo / "tools/ambition_sprite2d_renderer/design_history/lineages.yaml").read_text(),
                         Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader))["lineages"]
    except (OSError, ValueError, KeyError, TypeError):
        return {}
    found = {}
    for name, row in data.items():
        ids = [*row.get("ids", []), *[era["id"] for era in row.get("eras", []) if era.get("id")],
               *[t for group in (row.get("forms") or {}).values() for t in group]]
        for target in ids:
            found.setdefault(target, {"lineage": name, "character_id": row.get("character_id")})
    return found


def _exclusions(repo: Path) -> dict[str, str]:
    """Targets the runtime sprite collection leaves out, with the policy's reason."""
    import yaml
    try:
        policy = yaml.load((repo / "game/ambition_content_library/authored/sprites.yaml").read_text(),
                           Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader))
        return dict(policy["collections"]["runtime"].get("except") or {})
    except (OSError, ValueError, KeyError, TypeError):
        return {}


def relate_designs(d: Discovery) -> dict[str, dict]:
    """Each character product, with the declared evidence that relates it to a character."""
    products = d.products()
    rows: dict[str, list[cast.Character]] = defaultdict(list)
    for c in d.roster.characters.values():
        if c.get("manifest"):
            rows[c.get("manifest").removeprefix("game://")].append(c)
    elsewhere: dict[str, list[str]] = defaultdict(list)
    for c in d.repository.characters.values():
        if c.get("manifest") and c.key not in d.roster.characters:
            elsewhere[c.get("manifest").removeprefix("game://")].append(c.key)
    refs = d.sheet_references()
    lineages = _lineages(d.repo)
    excluded = _exclusions(d.repo)
    drafts = {(row.get("manifest") or ""): row for row in d.drafts()}
    unread = sorted({p.id for p in [*d.roster.packs, *d.repository.packs] if p.state != "available"})
    designs = {}
    for uid, unit in products.get("units", {}).items():
        declared = {sheet: [c.key for c in rows.get(sheet, [])] for sheet in unit["sheets"]}
        referenced = {sheet: refs.get(sheet, []) for sheet in unit["sheets"]}
        evidence = []
        intent = None
        hint = unit.get("hint") or {}
        lineage = lineages.get(unit["target"])
        selectors = [d.roster.characters[key] for keys in declared.values() for key in keys]
        if selectors:
            parents = [c for c in selectors if c.parent]
            intent = "character" if len(parents) < len(selectors) else parents[0].parent[0].replace("_of", "")
            evidence.append({"kind": "selected manifest", "by": [c.key for c in selectors]})
        elif any(referenced.values()):
            intent = "support"
            evidence.append({"kind": "named by a source", "sources": sorted({s for v in referenced.values() for s in v})})
        outside = sorted({key for sheet in unit["sheets"] for key in elsewhere.get(sheet, [])})
        if intent is None and outside:
            intent = "outside-scope"
        # A lineage's or hint's character may live in a pack outside a narrowed
        # scope: it is still that character's art, never a new design.
        if intent is None and lineage and lineage.get("character_id"):
            owners = d.roster.resolve(lineage["character_id"]) or d.repository.resolve(lineage["character_id"])
            if owners:
                intent = "alternate-design"
                evidence.append({"kind": "design lineage", "lineage": lineage["lineage"], "character": owners[0].key,
                                 "selected": owners[0].get("manifest")})
        if intent is None and hint.get("character_id"):
            owners = d.roster.resolve(hint["character_id"]) or d.repository.resolve(hint["character_id"])
            if owners:
                intent = "alternative-art"
                evidence.append({"kind": "actor hint", "character": owners[0].key, "selected": owners[0].get("manifest")})
        if intent is None and hint.get("review"):
            intent = "study"
            evidence.append({"kind": "review config"})
        if unit["target"] in excluded:
            evidence.append({"kind": "collection exclusion", "reason": excluded[unit["target"]]})
            intent = intent or "excluded"
        if intent is None and hint.get("character_id"):
            intent = "named-design"
            evidence.append({"kind": "actor hint", "character_id": hint["character_id"], "display": hint.get("display_name")})
        if intent is None:
            intent = "unclassified"
        if unit.get("source_state") != "available" and intent in ("named-design", "unclassified"):
            intent = "unknown"
            evidence.append({"kind": "source", "state": unit.get("source_state")})
        if unread and intent in ("named-design", "unclassified"):
            # No row selects it in the packs that read; an unread pack might.
            intent = "unknown"
            evidence.append({"kind": "registration", "state": "unknown: " + ", ".join(unread) + " did not read"})
        if outside:
            evidence.append({"kind": "selected outside this scope", "by": outside})
        draft = next((drafts[s] for s in unit["sheets"] if s in drafts), None)
        designs[uid] = {"id": uid, "target": unit["target"], "intent": intent, "evidence": evidence,
                        "sheets": unit["sheets"], "published": d.published(unit["sheets"]), "hint": hint or None,
                        "source": unit.get("source"), "generate": unit.get("command"), "draft": draft}
    return designs


def bucket_of(design: dict) -> str | None:
    intent = design["intent"]
    if intent in ("character", "form", "part", "outside-scope"):
        return None
    if intent == "named-design":
        if design["published"] is None:
            return "unknown"
        return "unconnected" if design["published"] else "unpublished"
    if intent in ("alternate-design", "alternative-art"):
        return "alternatives"
    if intent in ("support", "study", "excluded"):
        return "support"
    return intent


# --- reports ---


def evidence_note(d: Discovery, designs: bool = False) -> dict:
    uses, read = d.uses()
    note = {"roster": d.roster.coverage(d.repo),
            "uses_read": [r for r in read if r["state"] != "read"] + [{"read": sum(r["state"] == "read" for r in read)}]}
    note["publication"] = "selected index read" if d.publication() else "absent: publication facts are unknown, not negative"
    if designs:
        products = d.products()
        failures = products.get("failures", [])
        note["products"] = {"available": products.get("available"), "complete": products.get("complete"),
                            "cache": products.get("cache"), "failures": failures,
                            "warnings": [w for w in products.get("warnings", []) if w not in failures]}
    return note


def page_facts(d: Discovery) -> dict:
    """What the inspector page shows beside the roster: the scope, and the
    designs no character in it selects (never as editable characters)."""
    designs = d.designs()
    return {"scope": d.roster.coverage(d.repo), "evidence": evidence_note(d, designs=True), "buckets": BUCKETS,
            "designs": [dict(x, bucket=bucket_of(x), next=next_steps(d, x)) for x in designs.values() if bucket_of(x)],
            "drafts": d.drafts()}


def summary(d: Discovery) -> dict:
    roster = d.roster
    uses, _ = d.uses()
    chars = [d.character(c) for c in roster.characters.values() if cast.asset_kind(c) != "interactables"]
    designs = d.designs()
    buckets = Counter(bucket_of(x) for x in designs.values() if bucket_of(x))
    return {
        "scope": roster.coverage(d.repo),
        "characters": {"declared": len(chars), "by_pack": dict(Counter(c["pack"] for c in chars)),
                       "with_non_hall_use": sum(bool(c["uses"]) for c in chars),
                       "hall": dict(Counter(c["hall"]["state"] for c in chars)),
                       "art": dict(Counter(c["art"]["state"] for c in chars))},
        "designs": {"character_products": len(designs),
                    "connected": sum(x["intent"] in ("character", "form", "part") for x in designs.values()),
                    "outside_scope": sum(x["intent"] == "outside-scope" for x in designs.values()),
                    "discovery_complete": bool(d.products().get("complete")),
                    "discovery_failures": len(d.products().get("failures", [])),
                    "buckets": {name: buckets.get(name, 0) for name in BUCKETS}},
        "drafts": d.drafts(),
        "evidence": evidence_note(d, designs=True),
    }


def inspect(d: Discovery, name: str) -> dict:
    """Every match for `name`: a character key or id, a renderer target, or a search."""
    wanted = name.strip().lower().removeprefix("target:")
    found = d.roster.resolve(name) or [c for c in d.roster.characters.values() if c.display.lower() == wanted]
    matches = [dict(d.character(c), type="character") for c in found]
    designs = d.designs()
    for design in designs.values():
        if design["target"].lower() == wanted:
            matches.append(dict(design, type="design", bucket=bucket_of(design), next=next_steps(d, design)))
    for draft in d.drafts():
        if (draft.get("id") or "").lower() == wanted:
            matches.append(dict(draft, type="draft"))
    if not matches:
        for c in d.roster.characters.values():
            if wanted in c.id.lower() or wanted in c.display.lower():
                matches.append({"type": "character", "key": c.key, "display": c.display, "pack": c.pack.id})
        for design in designs.values():
            hint = design.get("hint") or {}
            if wanted in design["target"].lower() or wanted in (hint.get("character_id") or "").lower() \
                    or wanted in (hint.get("display_name") or "").lower():
                matches.append({"type": "design", "target": design["target"], "intent": design["intent"]})
        for draft in d.drafts():
            if wanted in (draft.get("id") or "").lower():
                matches.append({"type": "draft", "key": draft["id"], "pack": draft["pack"]})
        for c in d.repository.characters.values():
            if c.key not in d.roster.characters and (wanted in c.id.lower() or wanted in c.display.lower()):
                matches.append({"type": "character outside this scope (--scope repository)", "key": c.key, "pack": c.pack.id})
    exact = [m for m in matches if "source" in m or "evidence" in m]
    if len(matches) == 1 and not exact and matches[0]["type"] in ("character", "design", "draft"):
        # One search hit: answer it in full rather than ask again.
        return inspect(d, matches[0].get("key") or matches[0].get("target"))
    return {"query": name, "matches": matches, "evidence": evidence_note(d, designs=bool(designs))}


def next_steps(d: Discovery, design: dict) -> list[str]:
    """What an author can do next, by declared intent. Only a named design is
    offered a catalog row and a Hall seat; nothing is applied."""
    intent, published = design["intent"], design["published"]
    steps = [f"characters inspect {key}" for item in design["evidence"] if item["kind"] == "selected manifest" for key in item["by"]]
    if intent == "named-design":
        if design["source"]:
            steps.append(f"source: {design['source']}")
        if published is False and design["generate"]:
            steps.append(f"generate: {design['generate']}")
        elif published is None:
            steps.append("publication unknown (the selected publication index is absent); check before relying on its art")
        steps.append(f"no catalog row selects it, so the Hall has nothing to seat; a row would select manifest {design['sheets'][0]}")
        if design.get("draft"):
            steps.append(f"an unmerged draft exists: {design['draft']['source']}")
        else:
            steps.append("draft a row (prints, writes nothing): PYTHONPATH=tools/ambition_ldtk_tools:tools/ambition_sprite2d_renderer "
                         f"python3 -m ambition_ldtk_tools.character_notes --target {design['target']} --display-name \"...\"")
        steps.append(f"after adding the row to the owning pack's catalog, seat it: {HALL_COMMAND}")
    elif intent == "unclassified":
        if design["source"]:
            steps.append(f"source: {design['source']}")
        steps.append("no declared intent (no actor hint, lineage, review config or exclusion): read the source to decide "
                     "whether it is a character, a part or a study before connecting it")
    elif intent == "unknown":
        reasons = [f"{item['kind']} {item.get('state')}" for item in design["evidence"] if item["kind"] in ("source", "registration")]
        steps.append("evidence unavailable (" + (", ".join(reasons) or "publication index absent")
                     + "); repair it and ask again before deciding anything")
    for item in design["evidence"]:
        if item["kind"] in ("actor hint", "design lineage") and item.get("character"):
            steps.append(f"{item['character']} currently selects {item.get('selected')}; switching art is a design decision")
        if item["kind"] == "collection exclusion":
            steps.append(f"the runtime collection leaves it out: {item['reason']}")
    return steps


def select(d: Discovery, where: str, published: bool | None = None) -> list[dict]:
    if where in BUCKETS:
        rows = [x for x in d.designs().values() if bucket_of(x) == where]
        if published is not None:
            rows = [x for x in rows if x["published"] == published]
        return [{"type": "design", "target": x["target"], "intent": x["intent"], "published": x["published"],
                 "hint": (x["hint"] or {}).get("character_id"), "evidence": x["evidence"]} for x in rows]
    if where == "drafts":
        return [dict(row, type="draft") for row in d.drafts()]
    chars = [d.character(c) for c in d.roster.characters.values() if cast.asset_kind(c) != "interactables"]
    if where == "unplaced":
        return [_brief(c) for c in chars if not c["uses"]]
    if where == "missing-hall":
        return [_brief(c) | {"hall": c["hall"]} for c in chars if not c["hall"]["seats"]]
    if where == "unpublished-art":
        # Unknown is not unpublished: with no publication index nothing is listed.
        return [_brief(c) | {"art": c["art"]} for c in chars
                if c["art"]["state"] in (NOT_SELECTED, PAYLOAD_ABSENT)]
    raise ValueError(f"unknown --where {where!r}; choose {WHERE}")


def _brief(c: dict) -> dict:
    return {"type": "character", "key": c["key"], "display": c["display"], "source": c["source"],
            "hall": c["hall"]["state"]}


# --- text ---


def _print_character(c: dict) -> None:
    print(f"{c['id']} (character; {c['provider'] or 'standalone'} provider; pack {c['pack']}; namespace {c['namespace']})")
    print(f"  Catalog: {c['source']}" + (f"  {c['relations']}" if c["relations"] else ""))
    art = c["art"]
    producer = f"; made by {art['producer']}" if art.get("producer") else ""
    print(f"  Selected art: {art.get('manifest')} [{art['state']}{producer}]")
    if c["uses"]:
        grouped = Counter(f"{u['room']} ({u['entity']}, {u['source']})" if u.get("room") else f"{u['source']} ({u['kind']})"
                          for u in c["uses"])
        shown = ", ".join(f"{name}{f' x{count}' if count > 1 else ''}" for name, count in list(grouped.items())[:6])
        more = f" and {len(grouped) - 6} more" if len(grouped) > 6 else ""
        print(f"  Known uses: {shown}{more}")
    else:
        print("  Known uses: none outside the Hall in the sources read")
    hall = c["hall"]
    where = f", {', '.join(hall['seats'])}" if hall.get("seats") else ""
    reason = f" ({hall['reason']})" if hall.get("reason") else ""
    print(f"  Hall: {hall['state']}{reason}{where}" + (f"; next: {hall['next']}" if hall.get("next") else ""))
    print("  Construction:")
    for context, text in c["construction"]["routes"].items():
        print(f"    {context}: {text}")
    print(f"    unknown: {c['construction']['unknown']}")
    print(f"  Check its art: {c['construction']['check']} (runs in the pack that declares it)")


def _publication_label(published: bool | None) -> str:
    return {True: SELECTED, False: NOT_SELECTED, None: UNKNOWN + " publication"}[published]


def _print_design(x: dict) -> None:
    print(f"{x['target']} (renderer design; intent {x['intent']}; {_publication_label(x['published'])})")
    if x.get("source"):
        print(f"  Source: {x['source']}")
    print(f"  Sheets: {', '.join(x['sheets'][:3])}" + (" ..." if len(x["sheets"]) > 3 else ""))
    for item in x["evidence"]:
        print("  Evidence: " + ", ".join(f"{k} {v}" for k, v in item.items() if k != "kind") + f" [{item['kind']}]")
    if x.get("hint"):
        selectors = [key.split(":", 1)[1] for item in x["evidence"] if item["kind"] == "selected manifest" for key in item["by"]]
        differs = x["hint"].get("character_id") and selectors and x["hint"]["character_id"] not in selectors
        print(f"  Actor hint: {x['hint']} (a hint, not a game identity"
              + (f"; the game's id is {', '.join(selectors)}, one character, not two" if differs else "") + ")")
    if x.get("draft"):
        print(f"  Unmerged draft: {x['draft']['source']} (id {x['draft']['id']}; not admitted)")
    for step in x.get("next") or []:
        print(f"  Next: {step}")


def _print_evidence(note: dict) -> None:
    roster = note["roster"]
    packs = ", ".join(f"{p['pack']}{'' if p['state'] == 'available' else ' [' + p['state'] + ']'}" for p in roster["packs"])
    print(f"Scope: {roster['scope']} ({packs})" + ("" if roster["complete"] else " — PARTIAL"))
    for item in roster.get("excluded", []):
        print(f"  left out: {item['game']} ({item['reason']})")
    for item in note.get("uses_read", []):
        if "read" in item:
            print(f"  usage sources read: {item['read']}")
        else:
            print(f"  usage source {item['state']}: {item['source']}" + (f" ({item.get('note') or item.get('error')})"))
    print(f"  publication: {note['publication']}")
    if "products" in note:
        p = note["products"]
        print(f"  designs: renderer plan {'available' if p['available'] else 'UNAVAILABLE'}"
              f"{'' if p['complete'] else ' but INCOMPLETE: designs it did not discover are missing, not absent'} ({p['cache']})")
        for failure in p["failures"][:3]:
            print(f"  renderer discovery failure: {failure[:200]}")
        if len(p["failures"]) > 3:
            print(f"  ... {len(p['failures']) - 3} more failures (--json lists them; repair, then --refresh)")
        if p["warnings"]:
            print(f"  renderer discovery warnings: {len(p['warnings'])} (--json lists them), e.g. {p['warnings'][0][:120]}")


def cli(repo: Path, out: Path, args) -> int:
    problem = (args.game and args.scope != "hosted" and "--game selects hub games: it needs --scope hosted") or (
        args.pack and args.scope != "pack" and "--pack needs --scope pack") or (
        args.action == "list" and args.published is not None and args.where not in BUCKETS
        and f"--published/--unpublished filter designs; --where {args.where} lists characters (use --where unpublished-art)")
    if problem:
        print(f"characters: {problem}")
        return 2
    try:
        d = Discovery(repo, out, scope=args.scope, games=args.game or None, pack=args.pack, python=args.renderer_python,
                      refresh=args.refresh)
    except ValueError as error:
        print(f"characters: {error}")
        return 2
    if args.action == "summary":
        result = summary(d)
        if args.json:
            print(json.dumps(result, indent=2, sort_keys=True))
            return 0
        c = result["characters"]
        print(f"{c['declared']} declared characters: " + ", ".join(f"{k} {v}" for k, v in c["by_pack"].items()))
        print(f"  with a known non-Hall use: {c['with_non_hall_use']}")
        print("  Hall: " + ", ".join(f"{k} {v}" for k, v in sorted(c["hall"].items())))
        print("  selected art: " + ", ".join(f"{k} {v}" for k, v in sorted(c["art"].items())))
        x = result["designs"]
        print(f"{x['character_products']} character products in the renderer; {x['connected']} selected by a character row in this scope"
              + (f", {x['outside_scope']} only by a pack outside it" if x["outside_scope"] else ""))
        for name, count in x["buckets"].items():
            print(f"  {name}: {count} — {BUCKETS[name]}")
        if not x["discovery_complete"]:
            print(f"  undiscovered: the renderer plan is INCOMPLETE ({x['discovery_failures']} failure(s)); designs of the failed "
                  "modules are in no bucket, so these counts are a floor, not a census")
        print(f"{len(result['drafts'])} unmerged draft(s)" + "".join(f"\n  {row['source']} (id {row.get('id')})" for row in result["drafts"][:5]))
        _print_evidence(result["evidence"])
        print("Next: characters list --where <bucket>; characters inspect <name>")
        return 0
    if args.action == "inspect":
        if not args.name:
            print("characters inspect needs a name")
            return 2
        result = inspect(d, args.name)
        if args.json:
            print(json.dumps(result, indent=2, sort_keys=True, default=str))
            return 0
        full = [m for m in result["matches"] if "source" in m or "evidence" in m]
        if not result["matches"]:
            print(f"No character or renderer design matches {args.name!r} in this scope.")
        elif len(full) == len(result["matches"]):
            for m in full:
                if m["type"] == "draft":
                    print(f"{m['id']} (unmerged draft in {m['pack']}; not admitted)\n  Source: {m['source']}\n  Manifest: {m['manifest']}"
                          + (f"\n  Declared as a character by: {m['declared_elsewhere']}" if m["declared_elsewhere"] else "")
                          + (f"\n  Its manifest is selected by: {', '.join(m['manifest_selected_by'])}" if m["manifest_selected_by"] else ""))
                else:
                    (_print_character if m["type"] == "character" else _print_design)(m)
        else:
            print(f"{len(result['matches'])} matches for {args.name!r}; inspect one exactly:")
            for m in result["matches"]:
                print(f"  {m.get('key') or m.get('target')} ({m['type']}{'; ' + m['pack'] if m.get('pack') else ''}"
                      f"{'; ' + m['intent'] if m.get('intent') else ''})")
        _print_evidence(result["evidence"])
        return 0
    rows = select(d, args.where, published=args.published)
    total = len(rows)
    shown = rows if args.all else rows[args.offset:args.offset + args.limit]
    if args.json:
        print(json.dumps({"where": args.where, "total": total, "offset": 0 if args.all else args.offset,
                          "rows": shown, "evidence": evidence_note(d, designs=args.where in BUCKETS)},
                         indent=2, sort_keys=True, default=str))
        return 0
    label = BUCKETS.get(args.where) or LISTS.get(args.where, args.where)
    print(f"{total} {label}" + ("" if args.all or total <= len(shown) else f"; showing {args.offset + 1}-{args.offset + len(shown)} (--offset, --all)"))
    if args.where == "unpublished-art" and d.publication() is None:
        print("  (the selected publication index is absent: every character's publication is unknown, none is reported as unpublished)")
    for row in shown:
        if row["type"] == "design":
            print(f"  {row['target']}: {row['intent']}{'' if row['published'] else ', ' + _publication_label(row['published'])}"
                  + (f", hint {row['hint']}" if row.get("hint") else ""))
        elif "key" in row:
            extra = row.get("hall", {}).get("reason") if isinstance(row.get("hall"), dict) else None
            print(f"  {row['key']} ({row['display']}) {row['source']}"
                  + (f" — {row['hall']['state'] if isinstance(row.get('hall'), dict) else row['hall']}" if row.get("hall") else "")
                  + (f": {extra}" if extra else "")
                  + (f" — art {row['art']['state']}" if row.get("art") else ""))
        elif row["type"] == "draft":
            print(f"  {row.get('source')}: id {row.get('id')}, not admitted"
                  + (f"; its art is selected by {', '.join(row['manifest_selected_by'])}" if row.get("manifest_selected_by") else "")
                  + (f"; id declared by {', '.join(row['declared_elsewhere'])}" if row.get("declared_elsewhere") else ""))
    _print_evidence(evidence_note(d, designs=args.where in BUCKETS))
    return 0


def add_parser(sub) -> None:
    parser = sub.add_parser("characters", help="discover characters, their art, uses and Hall seats (read-only)")
    parser.add_argument("action", choices=("summary", "inspect", "list"))
    parser.add_argument("name", nargs="?", help="inspect: a character id or key, a renderer target, or a search")
    parser.add_argument("--where", default="unconnected", choices=WHERE, help="list: which rows")
    parser.add_argument("--published", dest="published", action="store_true", default=None, help="list designs: only those the publication selects")
    parser.add_argument("--unpublished", dest="published", action="store_false", help="list designs: only those it does not select")
    parser.add_argument("--scope", default="hosted", choices=cast.SCOPES)
    parser.add_argument("--game", action="append", help="hosted scope: install only these hub games (repeatable)")
    parser.add_argument("--pack", help="pack scope: a pack directory, hub game, pack id or namespace")
    parser.add_argument("--limit", type=int, default=40)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--all", action="store_true", help="list every row")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--renderer-python")
    parser.add_argument("--out", type=Path, default=None, help="cache directory (default: <repo>/.agent/asset_inspector)")
    parser.add_argument("--refresh", action="store_true", help="discard the cached sources and renderer plan, then read them again")
