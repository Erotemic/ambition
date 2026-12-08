"""Character discovery reads each fact from its owner, in an explicit scope.

One synthetic repository: two hosted packs, a standalone pack, a hosted pack
that does not read, a form, a stand-in that shares art, a character whose id
differs from the product that draws it, and a draft outside every manifest.
No renderer, game build or generated art is involved."""
import json
import sys
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import cast, characters  # noqa: E402


def _pack(repo, root, namespace, catalog, extra_sources=()):
    root = repo / root
    (root / "data").mkdir(parents=True)
    sources = [("data/character_catalog.ron", "character_catalog"), *extra_sources]
    listed = ", ".join(f'(path: "{p}", schema: "{s}", version: 1)' for p, s in sources)
    (root / "pack.ron").write_text(f'(id: "{namespace}_pack", namespace: "{namespace}", sources: [{listed}])')
    rows = "".join(f'        "{cid}": ({body}),\n' for cid, body in catalog.items())
    (root / "data/character_catalog.ron").write_text(
        "(\n    action_set_presets: {\n        \"hero_pulse\": (move_style: Walk),\n    },\n"
        "    characters: {\n" + rows + "    },\n)\n")
    return root


def _entity(kind, cid):
    return {"__identifier": kind, "iid": cid + "-iid",
            "fieldInstances": [{"__identifier": "character_id", "__value": cid}]}


def _repo(tmp_path):
    ambition = _pack(tmp_path, "game/ambition_content/assets", "ambition", {
        "hero": 'display_name: "Hero", manifest: "sprites/full/hero_spritesheet.ron", tier: MainHall, locomotion_preset: Some("walk")',
        "hero_buff": 'manifest: "sprites/full/hero_buff_spritesheet.ron", form_of: Some("hero")',
        "knight": 'manifest: "sprites/full/knight_spritesheet.ron", tier: Basement',
    }, [("data/worlds.ron", "world_manifest"), ("data/encounters.ron", "encounter_waves")])
    (ambition / "data/worlds.ron").write_text('(worlds: [(id: "w", file: "main.ldtk")])')
    (ambition / "data/encounters.ron").write_text('{"arena": [(mobs: [(character: "knight")])]}')
    (ambition / "worlds").mkdir()
    level = lambda name, gallery, cid: {"identifier": name, "fieldInstances": [{"__identifier": "gallery", "__value": gallery}],
                                        "layerInstances": [{"entityInstances": [_entity("NpcSpawn", cid)]}]}
    (ambition / "worlds/main.ldtk").write_text(json.dumps({"levels": [level("town", False, "hero"), level("hall_of_characters", True, "hero")]}))
    (ambition / "data/character_drafts").mkdir()
    (ambition / "data/character_drafts/npc_ghost.ron").write_text('(id: "npc_ghost", manifest: "sprites/full/ghost_spritesheet.ron")')
    _pack(tmp_path, "game/ambition_demo_sanic/assets", "sanic_demo", {
        "rival": 'manifest: "sprites/full/knight_spritesheet.ron"',
        "snake": 'manifest: "sprites/full/snake_spritesheet.ron"',
    })
    _pack(tmp_path, "game/ambition_demo_pocket/assets", "pocket_demo", {
        "pocket_hero": 'manifest: "sprites/full/pocket_spritesheet.ron"',
    })
    publication = tmp_path / "game/ambition_content_library/generated/art_publication"
    publication.mkdir(parents=True, exist_ok=True)
    files = {}
    for name in ("hero", "knight", "snake", "pocket"):
        path = f"bundles/b/{name}_spritesheet.ron"
        (publication / path).parent.mkdir(parents=True, exist_ok=True)
        (publication / path).write_text("()")
        files[f"sprites/full/{name}_spritesheet.ron"] = {"path": path, "unit": f"target:{name}"}
    (publication / "published.json").write_text(json.dumps({"files": files}))
    return tmp_path


def _products(*units):
    return {"available": True, "complete": True, "warnings": [], "cache": "fixture",
            "units": {f"target:{t}": {"target": t, "sheets": [f"sprites/full/{s}_spritesheet.ron"], "hint": hint,
                                      "source": f"targets/{t}.py", "command": f"regen {t}", "source_state": "available",
                                      "selected": published} for t, s, hint, published in units}}


def _discovery(repo, **scope):
    d = characters.Discovery(repo, repo / ".agent", **scope)
    d._products = _products(
        ("hero", "hero", None, True),
        ("solid_serpent", "snake", {"character_id": "npc_solid_serpent"}, True),
        ("ghost", "ghost", {"character_id": "npc_ghost", "display_name": "Ghost"}, False),
        ("hero_redesign", "hero_redesign", {"character_id": "hero"}, True),
        ("pocket", "pocket", {"character_id": "pocket_hero"}, True),
    )
    return d


def test_the_hosted_scope_keeps_available_packs_and_names_the_unread_ones(tmp_path):
    repo = _repo(tmp_path)
    roster = cast.roster(repo)
    assert {"ambition:hero", "sanic_demo:snake"} <= set(roster.characters)
    assert "pocket_demo:pocket_hero" not in roster.characters
    states = {p.provider: p.state for p in roster.packs}
    assert states["mary_o"] == "unavailable" and states["ambition"] == "available"
    assert not roster.complete
    # Only the `characters` map: a preset is not a character.
    assert not roster.resolve("hero_pulse")
    # The host's rule: versus needs Mary-O and Sanic.
    installed, excluded = cast.hub_selection(["ambition", "sanic", "versus"])
    assert installed == ["ambition", "sanic"] and "needs mary_o" in excluded[-1]["reason"]


def test_a_character_is_found_by_its_owner_and_its_art_by_the_manifest(tmp_path):
    d = _discovery(_repo(tmp_path))
    snake = characters.inspect(d, "snake")["matches"]
    assert [m["key"] for m in snake if m["type"] == "character"] == ["sanic_demo:snake"]
    assert snake[0]["source"].endswith("ambition_demo_sanic/assets/data/character_catalog.ron:7")
    serpent = characters.inspect(d, "solid_serpent")["matches"][0]
    assert serpent["intent"] == "character"
    assert serpent["evidence"][0]["by"] == ["sanic_demo:snake"]
    hero = characters.inspect(d, "hero")["matches"][0]
    assert hero["art"]["state"] == "selected" and hero["art"]["producer"] == "target:hero"
    assert [u["room"] for u in hero["uses"]] == ["town"]
    assert hero["hall"] == {"state": "seated", "tier": "MainHall", "seats": ["hall_of_characters"]}
    assert "states locomotion" in hero["construction"]["facts"][0]


def test_the_hall_reports_forms_stand_ins_and_missing_seats_separately(tmp_path):
    d = _discovery(_repo(tmp_path))
    by_key = {c.key: d.character(c) for c in d.roster.characters.values()}
    assert by_key["ambition:hero_buff"]["hall"]["state"] == "represented-by-parent"
    assert by_key["sanic_demo:rival"]["hall"]["state"] == "stand-in"
    assert "ambition:knight" in by_key["sanic_demo:rival"]["hall"]["reason"]
    assert by_key["ambition:knight"]["hall"]["state"] == "selected, not seated"
    assert by_key["ambition:knight"]["uses"][0]["kind"] == "encounter-wave"


def _complete(repo, **scope):
    """Discovery over packs that all read (the fixture has no Mary-O or versus pack)."""
    d = _discovery(repo, games=["ambition", "sanic"], **scope)
    d._repository = cast.roster(repo, "repository")
    return d


def test_designs_are_bucketed_by_declared_evidence_only(tmp_path):
    d = _complete(_repo(tmp_path))
    designs = d.designs()
    assert designs["target:ghost"]["intent"] == "named-design"
    assert characters.bucket_of(designs["target:ghost"]) == "unpublished"
    assert designs["target:ghost"]["draft"]["id"] == "npc_ghost"
    assert designs["target:hero_redesign"]["intent"] == "alternative-art"
    # Selected only by a standalone pack: not "unconnected" from the hosted view.
    assert designs["target:pocket"]["intent"] == "outside-scope"
    assert characters.bucket_of(designs["target:pocket"]) is None
    repository = _discovery(d.repo, scope="repository")
    assert repository.designs()["target:pocket"]["intent"] == "character"
    assert repository.character(repository.roster.characters["pocket_demo:pocket_hero"])["hall"]["state"] == "not in the hub composition"


def test_a_draft_is_shown_as_a_draft_beside_the_owner_of_its_art(tmp_path):
    d = _discovery(_repo(tmp_path))
    draft = next(m for m in characters.inspect(d, "npc_ghost")["matches"] if m["type"] == "draft")
    assert draft["admitted"] is False and draft["manifest_selected_by"] == []


def test_the_command_reports_partial_coverage_without_failing(tmp_path, capsys):
    repo = _repo(tmp_path)
    args = SimpleNamespace(action="list", name=None, where="unknown", published=None, scope="hosted", game=None,
                           pack=None, limit=40, offset=0, all=False, json=True, renderer_python=None, refresh=False)
    d = _discovery(repo)
    original = characters.Discovery
    characters.Discovery = lambda *a, **k: d
    try:
        assert characters.cli(repo, repo / ".agent", args) == 0
    finally:
        characters.Discovery = original
    result = json.loads(capsys.readouterr().out)
    assert [row["target"] for row in result["rows"]] == ["ghost"]
    assert result["evidence"]["roster"]["complete"] is False


def test_a_source_edit_is_seen_on_the_next_query(tmp_path):
    repo = _repo(tmp_path)
    assert not cast.roster(repo, cache=cast.SourceCache(repo / ".agent/c.json")).resolve("newcomer")
    catalog = repo / "game/ambition_demo_sanic/assets/data/character_catalog.ron"
    catalog.write_text(catalog.read_text().replace('        "snake"', '        "newcomer": (manifest: "sprites/full/new_spritesheet.ron"),\n        "snake"'))
    assert cast.roster(repo, cache=cast.SourceCache(repo / ".agent/c.json")).resolve("newcomer")[0].key == "sanic_demo:newcomer"


def test_a_cast_edit_is_routed_to_the_pack_that_declares_the_character(tmp_path):
    from asset_index import edit_content

    repo = _repo(tmp_path)
    ambition = repo / "game/ambition_content/assets"
    sanic_catalog = repo / "game/ambition_demo_sanic/assets/data/character_catalog.ron"
    before = (ambition / "data/character_catalog.ron").read_text()
    current = edit_content.character_cast(repo, ambition, {"id": "sanic_demo:snake"})
    saved = edit_content.character_cast(repo, ambition, {"id": "sanic_demo:snake", "revision": current["revision"],
                                                        "cast": {"importance": "Secondary", "roles": {}}}, save=True)
    assert saved["cast"]["importance"] == "Secondary"
    assert "importance: Secondary" in sanic_catalog.read_text()
    assert (ambition / "data/character_catalog.ron").read_text() == before
    assert cast.roster(repo).resolve("sanic_demo:snake")[0].get("cast")["importance"] == "Secondary"


def test_an_absent_publication_index_is_unknown_never_unpublished(tmp_path):
    repo = _repo(tmp_path)
    (repo / "game/ambition_content_library/generated/art_publication/published.json").unlink()
    d = _discovery(repo)
    assert characters.select(d, "unpublished-art") == []
    ghost = d.designs()["target:ghost"]
    assert ghost["published"] is None and characters.bucket_of(ghost) == "unknown"
    assert not any(step.startswith("generate:") for step in characters.next_steps(d, ghost))
    assert characters.inspect(d, "hero")["matches"][0]["art"]["state"] == "unknown"


def test_only_a_named_design_is_offered_a_row_and_a_seat(tmp_path):
    d = _complete(_repo(tmp_path))
    d._products["units"]["target:mystery"] = {"target": "mystery", "sheets": ["sprites/full/mystery_spritesheet.ron"],
                                              "hint": None, "source": "targets/mystery.py", "command": "regen mystery",
                                              "source_state": "available"}
    d._designs = None
    mystery = characters.next_steps(d, d.designs()["target:mystery"])
    assert not any("catalog row" in step or "seat it" in step for step in mystery)
    assert any("no declared intent" in step for step in mystery)
    assert any("seat it" in step for step in characters.next_steps(d, d.designs()["target:ghost"]))


def test_list_drafts_and_conflicting_flags(tmp_path, capsys):
    repo = _repo(tmp_path)
    d = _discovery(repo)
    original = characters.Discovery
    characters.Discovery = lambda *a, **k: d
    base = dict(action="list", name=None, published=None, scope="hosted", game=None, pack=None, limit=40, offset=0,
                all=False, json=False, renderer_python=None, refresh=False)
    try:
        assert characters.cli(repo, repo / ".agent", SimpleNamespace(**base, where="drafts")) == 0
        assert "npc_ghost" in capsys.readouterr().out
        assert characters.cli(repo, repo / ".agent", SimpleNamespace(**dict(base, published=True), where="unplaced")) == 2
        assert characters.cli(repo, repo / ".agent", SimpleNamespace(**dict(base, pack="sanic"), where="unplaced")) == 2
    finally:
        characters.Discovery = original


def test_the_builds_inventory_report_supplies_the_design_facts(tmp_path):
    report = {"complete": False, "failures": ["characters/broken: ImportError: no module resvg_py"],
              "warnings": ["characters/broken: ImportError: no module resvg_py", "characters/helper: no render()"],
              "units": {"target:medic": {"kind": "actor", "root": "sprites/full", "required": ["medic_spritesheet.ron"],
                                         "generator": {"source": "renderer/configs/review/medic.yaml"},
                                         "metadata": {"actor": {"character_id": "npc_medic"}}, "source_state": "available"}}}
    compact = characters.compact_products(report)
    assert compact["units"]["target:medic"]["hint"] == {"character_id": "npc_medic", "review": True}
    assert compact["failures"] == report["failures"] and not compact["complete"]


def test_an_incomplete_plan_is_rediscovered_once_the_environment_changes(tmp_path, monkeypatch):
    from asset_index import sources
    repo = tmp_path
    calls, environment = [], ["broken"]
    complete = {"units": {"target:a": {"kind": "characters", "root": "sprites/full", "required": ["a_spritesheet.ron"]}},
                "complete": True, "warnings": [], "failures": []}
    monkeypatch.setattr(sources, "products", lambda *a, **k: calls.append(1) or dict(complete, complete=environment[0] == "fixed"))
    monkeypatch.setattr(characters, "_environment_stamp", lambda *a: environment[0])
    out = tmp_path / ".agent"
    assert not characters.product_catalog(repo, out)["complete"]
    assert not characters.product_catalog(repo, out)["complete"] and len(calls) == 1
    environment[0] = "fixed"
    assert characters.product_catalog(repo, out)["complete"] and len(calls) == 2
    assert characters.product_catalog(repo, out)["cache"] == "matching-inputs" and len(calls) == 2


def test_preflight_runs_in_the_pack_that_declares_the_character(tmp_path):
    import pytest
    from asset_index import preflight
    repo = _repo(tmp_path)
    context = preflight.Context(repo, repo / "game/ambition_content/assets", repo / "lib.json", repo / "bin", "python3")
    assert preflight.owner_context(context, ["hero"])[0] is context
    with pytest.raises(ValueError, match="ambition_demo_sanic/assets declares snake but has no content check binary"):
        preflight.owner_context(context, ["snake"])
    crate = repo / "game/ambition_demo_sanic"
    (crate / "src/bin").mkdir(parents=True)
    (crate / "src/bin/sanic_content_check.rs").write_text("fn main() {}")
    (crate / "Cargo.toml").write_text('[package]\nname = "ambition_demo_sanic"\n')
    routed, ids = preflight.owner_context(context, ["sanic_demo:snake"])
    assert routed.pack == (crate / "assets").resolve() and routed.binary.name == "sanic_content_check" and ids == ["snake"]
    with pytest.raises(ValueError, match="different packs"):
        preflight.owner_context(context, ["hero", "snake"])


def test_an_unread_pack_makes_registration_unknown_not_absent(tmp_path):
    repo = _repo(tmp_path)
    d = _discovery(repo)  # Mary-O and versus have no pack in this repository: they do not read.
    ghost = d.designs()["target:ghost"]
    assert ghost["intent"] == "unknown" and characters.bucket_of(ghost) == "unknown"
    assert any(item["kind"] == "registration" for item in ghost["evidence"])
    assert d.designs()["target:solid_serpent"]["intent"] == "character"  # a positive discovery stands
    complete = _discovery(repo, games=["ambition", "sanic"])
    complete._repository = complete.roster  # every pack that could select it read
    assert complete.designs()["target:ghost"]["intent"] == "named-design"


def test_a_context_selects_its_packs_own_checker_unless_told_otherwise(tmp_path, monkeypatch):
    from asset_index import preflight
    repo = _repo(tmp_path)
    crate = repo / "game/ambition_demo_sanic"
    (crate / "src/bin").mkdir(parents=True)
    (crate / "src/bin/sanic_content_check.rs").write_text("fn main() {}")
    (crate / "Cargo.toml").write_text('[package]\nname = "ambition_demo_sanic"\n')
    monkeypatch.delenv("AMBITION_ART_CONTENT_BIN", raising=False)
    assert preflight.Context.resolve(repo, profile=str(crate / "assets"), python="python3").binary.name == "sanic_content_check"
    explicit = tmp_path / "mine"
    assert preflight.Context.resolve(repo, profile=str(crate / "assets"), binary=explicit, python="python3").binary == explicit.absolute()
    assert "unknown" in characters.WHERE
