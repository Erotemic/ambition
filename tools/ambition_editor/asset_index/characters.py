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
WHERE = ("unconnected", "unpublished", "alternatives", "support", "unclassified",
         "unplaced", "missing-hall", "unpublished-art", "drafts")
#: Design intents, strongest evidence first.
INTENTS = ("character", "form", "part", "outside-scope", "support", "excluded", "alternate-design", "alternative-art",
           "study", "named-design", "unclassified", "unknown")
BUCKETS = {
    "unconnected": "published named designs with no character in this scope",
    "unpublished": "named designs whose art is not in the selected publication",
    "alternatives": "replacement or earlier art for a character that selects other art",
    "support": "review studies, art the runtime collection excludes (with its reason), and art other sources name",
    "unclassified": "character art with no declared intent (no actor hint)",
    "unknown": "designs whose source or plan is unavailable",
}
LISTS = {
    "unplaced": "characters with no known non-Hall use in the sources read",
    "missing-hall": "characters with no seat in the generated Hall, with the Hall's decision",
    "unpublished-art": "characters whose selected art is not (fully) in the selected publication",
    "drafts": "unmerged character drafts (not admitted by any pack)",
}
HALL_COMMAND = "(cd tools/ambition_ldtk_tools && python3 -m ambition_ldtk_tools.generate_hall_of_characters)"


def _rel(repo: Path, path: Path | str) -> str:
    return cast._rel(repo, Path(path))


class Discovery:
    """The facts for one scope, each read once and only when asked for."""

    def __init__(self, repo: Path, out: Path, *, scope="hosted", games=None, pack=None, python=None):
        self.repo, self.out, self.python = repo, out, python
        self.cache = cast.SourceCache(out / "character-sources.json")
        self.roster = cast.roster(repo, scope, games, pack, self.cache)
        self.hosted = self.roster if scope == "hosted" and games is None else cast.roster(repo, "hosted", cache=self.cache)
        self._repository = None
        self._uses = None
        self._plan = None
        self._products = None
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
            path = self.repo / "game/ambition_content_library/generated/art_publication/published.json"
            try:
                self._publication = {"files": json.loads(path.read_text())["files"], "root": path.parent}
            except (OSError, ValueError, KeyError):
                self._publication = {}
        return self._publication or None

    def products(self) -> dict:
        if self._products is None:
            self._products = product_catalog(self.repo, self.out, self.python)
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

    def art(self, manifest: str | None) -> dict:
        if not manifest:
            return {"manifest": None, "state": "none declared"}
        publication = self.publication()
        if publication is None:
            return {"manifest": manifest, "state": "unknown", "note": "the selected publication index is absent"}
        entry = publication["files"].get(manifest.removeprefix("game://"))
        if entry is None:
            return {"manifest": manifest, "state": "not in the selected publication"}
        present = (publication["root"] / entry["path"]).is_file()
        return {"manifest": manifest, "state": "selected" if present else "selected, file absent",
                "producer": entry.get("unit")}

    def construction(self, c: cast.Character, uses: list[dict]) -> dict:
        """What the owners say about building this character, and what is unknown."""
        facts = []
        if c.pack.provider == "ambition":
            if c.get("locomotion") is not None or c.get("locomotion_preset") is not None:
                facts.append("Ambition registers a character definition from this row (it states locomotion).")
            else:
                facts.append("No registered definition: the row states no locomotion, so a room placement "
                             "builds its body through the placement's archetype path.")
        elif c.pack.provider:
            facts.append(f"The {c.pack.provider} provider builds its cast from every row of its catalog.")
        else:
            facts.append(f"{c.pack.id} is not installed by the hub; its own app builds it.")
        if c.parent:
            facts.append(f"It is a {c.parent[0].replace('_of', '')} of {c.parent[1]}: that is its route.")
        fighter = sorted({u["kind"] for u in uses if u["kind"] in ("smash-fighter", "smash-roster", "versus-fighter")})
        if fighter:
            facts.append("Fighter evidence: " + ", ".join(fighter) + ".")
        preflight = "python3 scripts/asset_inspector.py preflight --character " + c.id
        if c.pack.provider != "ambition":
            preflight += " --profile " + _rel(self.repo, c.pack.root)
        return {"facts": facts, "unknown": "a prepared body and a successful spawn were not checked", "check": preflight}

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


def product_catalog(repo: Path, out: Path, python: str | None = None) -> dict:
    """The renderer's character product plans, compacted and cached by source stamps."""
    from . import sources

    renderer = repo / "tools/ambition_sprite2d_renderer"
    inputs = [path for top in ("ambition_sprite2d_renderer", "assets", "scripts")
              for path in (renderer / top).rglob("*")
              if path.is_file() and path.suffix != ".pyc" and not any(part in ("__pycache__", ".cache", ".venv", "build", ".profiles") for part in path.parts)]
    library = repo / "game/ambition_content_library"
    inputs += [library / "library.json", library / "authored/sprites.yaml",
               library / "generated/art_publication/published.json"]
    stamp = cast.fingerprint(inputs)
    cache = out / "character-products.json"
    try:
        saved = json.loads(cache.read_text())
        if saved.get("schema") == PRODUCTS_SCHEMA and saved.get("stamp") == stamp:
            return dict(saved, cache="matching-inputs")
    except (OSError, ValueError):
        pass
    report = sources.products(repo, python, catalog=True)
    units = {}
    for uid, unit in report.get("units", {}).items():
        sheets = [unit["root"] + "/" + rel for rel in unit.get("required", []) if rel.endswith("_spritesheet.ron")]
        if unit.get("kind") != "characters" or not sheets:
            continue
        generator = unit.get("generator") or {}
        units[uid] = {"target": unit.get("target"), "sheets": sheets, "hint": unit.get("actor_hint"),
                      "source": generator.get("source"), "command": unit.get("repair"),
                      "source_state": unit.get("source_state"),
                      "selected": (unit.get("status") or {}).get("state") == "not-checked"}
    result = {"schema": PRODUCTS_SCHEMA, "stamp": stamp, "complete": bool(report.get("complete")),
              "warnings": report.get("warnings", []), "units": units,
              "available": bool(report.get("units")), "cache": "refreshed"}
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
        if intent is None and lineage and lineage.get("character_id"):
            owners = d.roster.resolve(lineage["character_id"])
            if owners:
                intent = "alternate-design"
                evidence.append({"kind": "design lineage", "lineage": lineage["lineage"], "character": owners[0].key,
                                 "selected": owners[0].get("manifest")})
        if intent is None and hint.get("character_id"):
            owners = d.roster.resolve(hint["character_id"])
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
        if outside:
            evidence.append({"kind": "selected outside this scope", "by": outside})
        draft = next((drafts[s] for s in unit["sheets"] if s in drafts), None)
        designs[uid] = {"id": uid, "target": unit["target"], "intent": intent, "evidence": evidence,
                        "sheets": unit["sheets"], "published": unit["selected"], "hint": hint or None,
                        "source": unit.get("source"), "generate": unit.get("command"), "draft": draft}
    return designs


def bucket_of(design: dict) -> str | None:
    intent = design["intent"]
    if intent in ("character", "form", "part", "outside-scope"):
        return None
    if intent == "named-design":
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
    if designs:
        products = d.products()
        note["products"] = {"available": products.get("available"), "complete": products.get("complete"),
                            "cache": products.get("cache"), "warnings": products.get("warnings", [])}
        note["publication"] = "selected index read" if d.publication() else "absent: publication facts are unknown"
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
    chars = [d.character(c) for c in roster.characters.values()]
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
            if c.key not in d.roster.characters and (c.id.lower() == wanted):
                matches.append({"type": "character outside this scope", "key": c.key, "pack": c.pack.id})
    exact = [m for m in matches if "source" in m or "evidence" in m]
    if len(matches) == 1 and not exact:
        # One search hit: answer it in full rather than ask again.
        return inspect(d, matches[0].get("key") or matches[0].get("target"))
    return {"query": name, "matches": matches, "evidence": evidence_note(d, designs=bool(designs))}


def next_steps(d: Discovery, design: dict) -> list[str]:
    steps = [f"characters inspect {key}" for item in design["evidence"] if item["kind"] == "selected manifest" for key in item["by"]]
    if design["intent"] in ("named-design", "unclassified", "unknown"):
        if design["source"]:
            steps.append(f"source: {design['source']}")
        if not design["published"] and design["generate"]:
            steps.append(f"generate: {design['generate']}")
        steps.append(f"no catalog row selects it, so the Hall has nothing to seat; a row would select manifest {design['sheets'][0]}")
        if design.get("draft"):
            steps.append(f"an unmerged draft exists: {design['draft']['source']}")
        elif design["intent"] == "named-design":
            steps.append("draft a row (prints, writes nothing): PYTHONPATH=tools/ambition_ldtk_tools:tools/ambition_sprite2d_renderer "
                         f"python3 -m ambition_ldtk_tools.character_notes --target {design['target']} --display-name \"...\"")
        steps.append(f"after adding the row to the owning pack's catalog, seat it: {HALL_COMMAND}")
    for item in design["evidence"]:
        if item["kind"] in ("actor hint", "design lineage") and item.get("character"):
            steps.append(f"{item['character']} currently selects {item.get('selected')}; switching art is a design decision")
    return steps


def select(d: Discovery, where: str, published: bool | None = None) -> list[dict]:
    if where in BUCKETS:
        rows = [x for x in d.designs().values() if bucket_of(x) == where]
        if published is not None:
            rows = [x for x in rows if x["published"] == published]
        return [{"type": "design", "target": x["target"], "intent": x["intent"], "published": x["published"],
                 "hint": (x["hint"] or {}).get("character_id"), "evidence": x["evidence"]} for x in rows]
    if where == "drafts":
        return d.drafts()
    chars = [d.character(c) for c in d.roster.characters.values()]
    if where == "unplaced":
        return [_brief(c) for c in chars if not c["uses"]]
    if where == "missing-hall":
        return [_brief(c) | {"hall": c["hall"]} for c in chars if not c["hall"]["seats"]]
    if where == "unpublished-art":
        return [_brief(c) | {"art": c["art"]} for c in chars if c["art"]["state"] not in ("selected",)]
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
    print("  Construction: " + " ".join(c["construction"]["facts"]) + f" Unknown: {c['construction']['unknown']}.")


def _print_design(x: dict) -> None:
    print(f"{x['target']} (renderer design; intent {x['intent']}; {'published' if x['published'] else 'not in the selected publication'})")
    if x.get("source"):
        print(f"  Source: {x['source']}")
    print(f"  Sheets: {', '.join(x['sheets'][:3])}" + (" ..." if len(x["sheets"]) > 3 else ""))
    for item in x["evidence"]:
        print("  Evidence: " + ", ".join(f"{k} {v}" for k, v in item.items() if k != "kind") + f" [{item['kind']}]")
    if x.get("hint"):
        print(f"  Actor hint: {x['hint']} (a hint, not a game identity)")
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
    if "products" in note:
        p = note["products"]
        print(f"  designs: renderer plan {'available' if p['available'] else 'UNAVAILABLE'}"
              f"{'' if p['complete'] else ', incomplete discovery'} ({p['cache']}); publication: {note['publication']}")
        if p["warnings"]:
            print(f"  renderer discovery notes: {len(p['warnings'])} (helper modules it does not register as targets; --json lists them)")


def cli(repo: Path, out: Path, args) -> int:
    try:
        d = Discovery(repo, out, scope=args.scope, games=args.game or None, pack=args.pack, python=args.renderer_python)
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
    for row in shown:
        if row["type"] == "design":
            print(f"  {row['target']}: {row['intent']}{'' if row['published'] else ', unpublished'}"
                  + (f", hint {row['hint']}" if row.get("hint") else ""))
        elif "key" in row:
            extra = row.get("hall", {}).get("reason") if isinstance(row.get("hall"), dict) else None
            print(f"  {row['key']} ({row['display']}) {row['source']}"
                  + (f" — {row['hall']['state'] if isinstance(row.get('hall'), dict) else row['hall']}" if row.get("hall") else "")
                  + (f": {extra}" if extra else "")
                  + (f" — art {row['art']['state']}" if row.get("art") else ""))
        else:
            print(f"  {row.get('source')}: id {row.get('id')}, declared by {row.get('declared_elsewhere') or 'nobody'}")
    _print_evidence(evidence_note(d, designs=args.where in BUCKETS))
    return 0


def add_parser(sub) -> None:
    parser = sub.add_parser("characters", help="discover characters, their art, uses and Hall seats (read-only)")
    parser.add_argument("action", choices=("summary", "inspect", "list"))
    parser.add_argument("name", nargs="?", help="inspect: a character id or key, a renderer target, or a search")
    parser.add_argument("--where", default="unconnected", choices=WHERE, help="list: which rows")
    parser.add_argument("--published", dest="published", action="store_true", default=None, help="list designs: only published")
    parser.add_argument("--unpublished", dest="published", action="store_false", help="list designs: only unpublished")
    parser.add_argument("--scope", default="hosted", choices=cast.SCOPES)
    parser.add_argument("--game", action="append", help="hosted scope: install only these hub games (repeatable)")
    parser.add_argument("--pack", help="pack scope: a pack directory, hub game, pack id or namespace")
    parser.add_argument("--limit", type=int, default=40)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--all", action="store_true", help="list every row")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--renderer-python")
    parser.add_argument("--out", type=Path, default=None, help="cache directory (default: <repo>/.agent/asset_inspector)")
