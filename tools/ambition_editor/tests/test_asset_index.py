"""The art index on a small synthetic repository: each file gets one
generator link with the right confidence, sheets group as one asset with
their tiers, and uses resolve through content data and LDtk placements."""

from __future__ import annotations

import gzip
import hashlib
import json
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from http.server import ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
from urllib.parse import unquote
from urllib.request import Request, urlopen

import pytest
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from asset_index import build, catalog_page, server, sheets  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))  # lib.art_publication

ASSETS = "game/ambition_content_library/generated/runtime"
PROV = "game/ambition_content_library/generated/asset_provenance"


def test_part_summary_reads_compact_clip_tables(tmp_path):
    table = tmp_path / "train_parts.ron"
    table.write_text('(tracks: ["cab"], parts: [(name: "cab")], clips: {"idle": (frame_duration_s: 0.1), '
                     '"transform": (frame_duration_s: 0.2)})')

    assert sheets.read_part_summary(table) == {"parts": 1, "tracks": ["cab"], "clips": 2}


def test_missing_content_tool_still_builds_and_opens_the_page_naming_the_fix(tmp_path, monkeypatch, capsys):
    """A missing or failing content catalog must not hide the art: the page is
    built and opened, and it carries the problem and its fix."""
    out = tmp_path / "inspector"
    warning = "Content inspection binary not found. Build ambition_content_check."
    monkeypatch.setattr(build, "repo_root", lambda: tmp_path)
    monkeypatch.setattr(build.inventory, "collect", lambda *_args, **_kwargs: {
        "profile": {"state": "unavailable", "warnings": [warning]}, "units": {}, "identities": {}, "warnings": [warning]})
    opened = []
    monkeypatch.setattr(build.webbrowser, "open", opened.append)
    assert build.main(["build", "--out", str(out), "--open", "--no-previews"]) == 0
    assert (out / "index.html").is_file()
    assert warning in (out / "catalog.js").read_text()
    assert opened
    assert warning in capsys.readouterr().out


def test_no_command_serves_and_opens(monkeypatch, tmp_path):
    served = {}
    monkeypatch.setattr(build, "repo_root", lambda: tmp_path)
    import asset_index.server as server
    monkeypatch.setattr(server, "serve", lambda repo, out, **kw: served.update(kw) or 0)
    assert build.main([]) == 0
    assert served["open_browser"] and callable(served["build"])


def test_no_refresh_serves_without_a_refresh_command(monkeypatch, tmp_path):
    served = {}
    monkeypatch.setattr(build, "repo_root", lambda: tmp_path)
    monkeypatch.setattr(server, "serve", lambda repo, out, **kw: served.update(kw) or 0)
    assert build.main(["serve", "--no-refresh"]) == 0
    assert served["refresh_command"] is None
    assert callable(served["build"])  # still build once if there is no index


def test_a_failed_export_still_watches_a_new_missing_source(tmp_path):
    from asset_index.sources import content_cache, content_watch

    (tmp_path / "pack.ron").write_text('''(
        id: "fixture", sources: [(path: "data/missing.ron", schema: "moveset", version: 1)],
    )''')
    out = tmp_path / "inspector"
    out.mkdir()
    content_cache(out, tmp_path).write_text(json.dumps({
        "report": {"sources": [{"path": "data/old.ron"}], "fingerprint": "last-success"}}))
    inputs, fingerprint = content_watch(tmp_path, out, str(tmp_path))
    assert tmp_path / "data/missing.ron" in inputs
    assert fingerprint == "last-success"


def test_parallel_inspections_can_refresh_the_same_content_cache(tmp_path, monkeypatch):
    from asset_index import sources

    pack = tmp_path / "pack"
    pack.mkdir()
    (pack / "pack.ron").write_text('(id: "fixture", sources: [])')
    binary = tmp_path / "content-check"
    binary.touch()
    out = tmp_path / "inspector"
    cache = sources.content_cache(out, pack)
    report = {"schema": "ambition.art_content.v3", "fingerprint": "fixture"}
    monkeypatch.setattr(sources, "roots", lambda repo: [])
    monkeypatch.setattr(sources, "publication_file", lambda repo: None)

    def export(command, **kwargs):
        return subprocess.CompletedProcess(command, 0, stdout=json.dumps(report))

    monkeypatch.setattr(sources.subprocess, "run", export)

    ready = threading.Barrier(2)
    replace = Path.replace

    def replace_when_both_writers_are_ready(staged, path):
        if path == cache:
            ready.wait(timeout=5)
        return replace(staged, path)

    monkeypatch.setattr(Path, "replace", replace_when_both_writers_are_ready)
    with ThreadPoolExecutor(max_workers=2) as pool:
        builds = [pool.submit(sources.content, tmp_path, str(pack), out, binary) for _ in range(2)]
        assert [build.result()["cache"] for build in builds] == ["refreshed", "refreshed"]

    cached = sources.content(tmp_path, str(pack), out, binary)
    assert cached["cache"] == "matching-inputs"
    assert cached["fingerprint"] == "fixture"
    assert list(out.iterdir()) == [cache]


def test_served_index_refreshes_after_art_or_catalog_changes(tmp_path, monkeypatch):
    from asset_index.sources import content_cache

    monkeypatch.delenv("AMBITION_ART_STORE", raising=False)
    library = tmp_path / "library.json"
    library.write_text('{"publication":"art"}')
    monkeypatch.setenv("AMBITION_CONTENT_LIBRARY", str(library))
    publication = tmp_path / "art/published.json"
    publication.parent.mkdir()
    publication.write_text('{"generation":"first"}')
    out = tmp_path / "inspector"
    out.mkdir()
    catalog = out / "catalog.js"
    pack = tmp_path / "pack"
    pack.mkdir()
    character_catalog = pack / "cast.ron"
    character_catalog.write_text("first character")
    concept_art = tmp_path / "assets" / "concept_art" / "paint.png"
    concept_art.parent.mkdir(parents=True)
    cache = content_cache(out, pack)
    refresh = tmp_path / "refresh.py"
    refresh.write_text(f"""import json
from pathlib import Path
catalog = Path({str(catalog)!r})
character = Path({str(character_catalog)!r}).read_text()
Path({str(cache)!r}).write_text(json.dumps({{'report': {{'sources': [{{'path': 'cast.ron'}}], 'fingerprint': character}}}}))
index = json.loads(Path({str(publication)!r}).read_text())
index['character'] = character
image = Path({str(concept_art)!r})
index['concept'] = image.read_text() if image.is_file() else None
partial = catalog.with_suffix('.partial')
partial.write_text('window.ART_CATALOG = ' + json.dumps(index, separators=(',', ':')) + ';')
partial.replace(catalog)
""")
    refresh_command = [sys.executable, str(refresh)]
    editor = Path(__file__).resolve().parents[1]
    runner = (f"import sys; sys.path.insert(0, {str(editor)!r}); "
              "from pathlib import Path; from asset_index.server import serve; "
              f"serve(Path.cwd(), Path.cwd() / 'inspector', host='localhost', port=0, "
              f"profile={str(pack)!r}, refresh_command={refresh_command!r})")
    with subprocess.Popen([sys.executable, "-c", runner], cwd=tmp_path, stdout=subprocess.PIPE, text=True) as server:
        try:
            line = server.stdout.readline().strip()
            assert line.startswith("Ambition Editor: http://"), line
            base = line.split()[2].rstrip("/")

            def wait_for_index(generation, character, concept=None):
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    with urlopen(base + "/api/build-status", timeout=2) as response:
                        status = json.load(response)
                    assert status["state"] != "failed", status
                    if (status["state"] == "done" and status.get("generation") == generation
                            and status.get("content_fingerprint") == character):
                        record = catalog_page.read_index(catalog)
                        if (record["generation"], record["character"], record["concept"]) == (generation, character, concept):
                            return
                    time.sleep(0.05)
                pytest.fail(f"The server did not finish indexing {generation} and {character}: {status}")

            wait_for_index("first", "first character")
            staged = publication.with_suffix(".partial")
            staged.write_text('{"generation":"second"}')
            staged.replace(publication)
            wait_for_index("second", "first character")
            character_catalog.write_text("new character")
            wait_for_index("second", "new character")
            with urlopen(base + "/inspector/catalog.js", timeout=2) as response:
                assert response.headers["Cache-Control"] == "no-store"
                assert b'"generation":"second","character":"new character"' in response.read()
            concept_art.write_text("added")
            wait_for_index("second", "new character", "added")
            concept_art.write_text("updated")
            wait_for_index("second", "new character", "updated")
            concept_art.unlink()
            wait_for_index("second", "new character")
        finally:
            server.terminate()
            server.wait(timeout=5)


LAYOUT = """target: foo
image: foo_spritesheet.png
frame_width: 32
frame_height: 32
rows:
- animation: idle
  row_index: 0
  frame_count: 2
  duration_ms: 100
  page: 0
  rects:
  - {x: 0, y: 0, w: 16, h: 16, fpage: 0, 'off': [8, 8]}
  - {x: 16, y: 0, w: 16, h: 16, fpage: 0, 'off': [8, 8]}
- animation: idle~mirrored
  row_index: 1
  frame_count: 2
  duration_ms: 100
  page: 0
  mirror_of: idle
  rects:
  - {x: 0, y: 0, w: 16, h: 16, fpage: 0, 'off': [8, 8]}
  - {x: 16, y: 0, w: 16, h: 16, fpage: 0, 'off': [8, 8]}
"""


def _png(path: Path, size=(32, 16), color=(200, 40, 40, 255)) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.new("RGBA", size, color).save(path)


def _sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def test_a_new_publication_and_its_replacement_reach_the_served_gallery(tmp_path, monkeypatch):
    from lib.art_publication import Store

    monkeypatch.delenv("AMBITION_ART_STORE", raising=False)
    (tmp_path / "tools" / "ambition_sprite2d_renderer").mkdir(parents=True)
    store = Store((tmp_path / ASSETS).parent / "art_publication")
    source = tmp_path / "sprocket.png"
    continue_build = tmp_path / "continue-build"
    logical = "sprites/full/props/sprocket.png"
    asset_id = f"image:{logical}"

    def publish(color, base):
        _png(source, color=color)
        key = store.accept("target:sprocket", {logical: (source, "runtime", "full")}, None)
        return store.publish({"target:sprocket": key}, base)

    editor = Path(__file__).resolve().parents[1]
    setup = (f"import sys; sys.path.insert(0, {str(editor)!r}); "
             "from pathlib import Path; from asset_index.build import build, sources; "
             "from lib.art_publication import Store; "
             "repo = Path.cwd(); out = repo / 'inspector'; "
             f"store = Store(Path({str(store.root)!r})); "
             "sources.products = lambda *args, **kw: dict(publication=store.selected(), store=str(store.root), complete=True); "
             "build_index = lambda log=print: build(repo, out, jobs=1, log=log); ")
    refresh = [sys.executable, "-c", setup + "import time\n"
               f"while not Path({str(continue_build)!r}).exists(): time.sleep(0.02)\n"
               "build_index()"]
    command = setup + ("from asset_index.server import serve; "
                       f"serve(repo, out, host='localhost', port=0, build=build_index, refresh_command={refresh!r})")
    log_path = tmp_path / "inspector.log"
    with log_path.open("w") as log, subprocess.Popen([sys.executable, "-u", "-c", command], cwd=tmp_path,
                                                       stdout=subprocess.PIPE, stderr=log, text=True) as process:
        try:
            for line in process.stdout:
                if line.startswith("Ambition Editor: http://"):
                    base = line.split()[2].rstrip("/")
                    break
            else:
                pytest.fail(log_path.read_text())

            def read(route):
                with urlopen(base + route, timeout=2) as response:
                    return response.read()

            def gallery():
                index = json.loads(read("/inspector/catalog-index.js").decode().removeprefix(catalog_page.PREFIX).strip().removesuffix(";"))
                return json.loads(read(f"/inspector/catalog-data/{index['chunks']['images']}.js").decode().split(",", 1)[1].removesuffix(");\n"))

            def live_cover():
                status = json.loads(read("/api/build-status"))
                assert status["state"] == "building"
                href = status["published_sprites"][0]["href"]
                with Image.open(BytesIO(read("/inspector/" + href))) as cover:
                    return href, cover.getpixel((0, 0))

            def get_cover(selection):
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    status = json.loads(read("/api/build-status"))
                    assert status["state"] != "failed", status
                    if status["state"] == "done" and status.get("generation") == selection["generation"]:
                        assert status["published_sprites"] == []
                        path = gallery()[asset_id]["cover"]
                        with Image.open(BytesIO(read("/inspector/" + path))) as cover:
                            return path, cover.getpixel((0, 0))
                    time.sleep(0.05)
                pytest.fail(f"The gallery did not load {selection['generation']}: {status}")

            assert asset_id not in gallery()
            first = publish((240, 0, 0, 255), None)
            first_live, red = live_cover()
            assert red[0] > red[2]
            assert asset_id not in gallery()
            second = publish((0, 0, 240, 255), first)
            second_live, blue = live_cover()
            assert second_live != first_live and blue[2] > blue[0]
            continue_build.touch()
            _, blue = get_cover(second)
            assert blue[2] > blue[0]
        finally:
            process.terminate()
            process.wait(timeout=5)


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    repo = tmp_path_factory.mktemp("repo")
    library = repo / "game/ambition_content_library"
    library.mkdir(parents=True)
    (library / "library.json").write_text(json.dumps({
        "schema":"ambition.content_library.v1", "id":"fixture", "version":"1",
        "asset_roots":{"generated":"generated/runtime"}, "publication":"generated/art_publication",
        "provenance":"generated/asset_provenance"
    }))
    sprites = repo / ASSETS / "sprites/full"
    _png(sprites / "foo_spritesheet.png")
    (sprites / "foo_spritesheet.yaml").write_text(LAYOUT)
    (sprites / "foo_spritesheet.ron").write_text('(target: "foo")\n')
    (sprites / "foo_actor.ron").write_text('(character_id: "npc_foo", display_name: Some("Foo"), provenance: Some((renderer_target: "foo")), tags: ["enemy"])\n')
    _png(sprites / "bar.png", color=(0, 0, 255, 255))  # an orphan: no generator
    _png(repo / ASSETS / "sprites/half" / "foo_spritesheet.png", (16, 8))
    _png(repo / ASSETS / "room_dressing" / "hub_fill.png", (8, 8), (90, 90, 90, 255))
    _png(repo / "assets" / "concept_art" / "x" / "a.png", (8, 8))
    _png(repo / "assets" / "concept_art" / "x" / "nested" / "a.png", (8, 8))
    (repo / "assets" / "concept_art" / "x" / "Study #2.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>')
    (repo / "assets" / "concept_art" / "x" / "Study.xcf").write_bytes(b"gimp xcf")
    record = {
        "schema": "ambition.art_provenance.v1", "unit": "foo", "basis": "rendered", "root": "sprites/full",
        "generator": {"family": "sprite_target", "id": "foo", "source": "tools/foo.py", "command": "regen foo"},
        "outputs": [{"path": n, "sha256": _sha(sprites / n), "bytes": 1} for n in ("foo_spritesheet.png", "foo_spritesheet.yaml", "foo_spritesheet.ron", "foo_actor.ron")],
        "inputs": [{"path": "tools/foo.py", "sha256": "0" * 64}],
    }
    (repo / PROV / "sprites/full").mkdir(parents=True)
    (repo / PROV / "sprites/full" / "foo.json").write_text(json.dumps(record))
    hub = repo / ASSETS / "room_dressing" / "hub_fill.png"
    (repo / PROV / "room_dressing").mkdir(parents=True)
    (repo / PROV / "room_dressing" / "hub.json").write_text(json.dumps({
        "schema": "ambition.art_provenance.v1", "unit": "hub", "basis": "plan", "root": "room_dressing",
        "generator": {"family": "terrain_skin", "id": "hub"},
        "outputs": [{"path": "hub_fill.png", "sha256": _sha(hub), "bytes": 1, "made_by": {"callable": "terrain.skins:fill", "source": "skins.py", "line": 3}}],
        "inputs": [],
    }))
    (repo / "tools").mkdir()
    (repo / "tools" / "ambition_editor").mkdir()
    (repo / "tools" / "ambition_editor" / "reference_art.json").write_text(
        json.dumps({"x/Study #2.svg": {"tags": ["pose study"], "notes": "Compare the silhouettes."}}))
    (repo / "tools" / "foo.py").write_text("# changed since the render\n")
    data = repo / "game" / "demo" / "assets" / "data"
    data.mkdir(parents=True)
    (data / "character_catalog.ron").write_text('{\n    "npc_foo": (\n        manifest: "sprites/full/foo_spritesheet.ron",\n    ),\n}\n')
    world = {"levels": [{"identifier": "room_a", "fieldInstances": [{"__identifier": "parallax_theme", "__value": "hub"}], "layerInstances": [{"entityInstances": [
        {"__identifier": "EnemySpawn", "fieldInstances": [{"__identifier": "character_id", "__value": "npc_foo"}]},
        {"__identifier": "EnemySpawn", "fieldInstances": [{"__identifier": "character_id", "__value": "npc_missing"}]},
    ]}]}]}
    (repo / "game" / "ambition_map_assets").mkdir(parents=True)
    (repo / "game" / "ambition_map_assets" / "w.ldtk").write_text(json.dumps(world))
    from lib.art_publication import Store
    store = Store((repo / ASSETS).parent / "art_publication")
    full = {f"sprites/full/{name}": (sprites / name, "runtime", "full") for name in (
        "foo_spritesheet.png", "foo_spritesheet.yaml", "foo_spritesheet.ron", "foo_actor.ron")}
    half = repo / ASSETS / "sprites/half/foo_spritesheet.png"
    full["sprites/half/foo_spritesheet.png"] = (half, "runtime", "half")
    key = store.accept("target:foo", full, {"inputs":{"tools/foo.py":"0"*64}})
    store.publish({"target:foo":key}, None)
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "add", "-A"], cwd=repo, check=True)
    out = repo / ".agent" / "asset_inspector"
    catalog = build.build(repo, out, jobs=1, targets={"foo": {"family": "sprite_target", "id": "foo", "category": "characters", "source": "tools/foo.py", "outputs": []}}, log=lambda *_: None)
    return repo, out, catalog


def test_each_file_links_to_its_generator_with_its_confidence(built):
    _repo, _out, c = built
    prov = {p: r["provenance"] for p, r in c["products"].items()}
    assert prov["sprites/full/foo_spritesheet.png"]["confidence"] == "verified"
    assert prov["sprites/full/foo_spritesheet.png"]["generator"] == "target:foo"
    assert prov["sprites/half/foo_spritesheet.png"]["confidence"] == "verified"
    assert prov["sprites/half/foo_spritesheet.png"]["generator"] == "target:foo"
    assert prov["sprites/full/bar.png"]["confidence"] == "unknown"
    assert prov["room_dressing/hub_fill.png"]["confidence"] == "declared"
    assert prov["room_dressing/hub_fill.png"]["made_by"]["callable"] == "terrain.skins:fill"
    assert prov["assets/concept_art/x/a.png"]["confidence"] == "reference"


def test_concept_art_lists_each_image_and_links_to_the_source(built):
    repo, out, catalog = built
    expected = {"concept_art/x/" + path for path in ("a.png", "nested/a.png", "Study #2.svg", "Study.xcf")}
    cards = {key.removeprefix("ref:"): row for key, row in catalog["assets"].items() if row["category"] == "reference"}
    assert cards.keys() == expected
    for path, card in cards.items():
        product_path = "assets/" + path
        assert card["products"] == [product_path]
        href = catalog["products"][product_path]["href"]
        assert (out / unquote(href)).resolve() == repo / product_path
        if path.endswith(".svg"):
            assert card["cover"] == href and "%23" in href
        elif path.endswith(".png"):
            assert (out / card["cover"]).is_file()
    study = cards["concept_art/x/Study #2.svg"]
    assert study["reference"]["folder"] == "x"
    assert study["reference"]["notes"] == "Compare the silhouettes."
    assert study["tags"] == ["pose study"]


def test_reference_art_browses_one_folder_at_a_time(built):
    playwright = pytest.importorskip("playwright.sync_api")
    _repo, out, _catalog = built
    with playwright.sync_playwright() as driver:
        executable = shutil.which("chromium") or driver.chromium.executable_path
        if not Path(executable).is_file():
            pytest.skip("Playwright Chromium is unavailable")
        browser = driver.chromium.launch(executable_path=executable)
        try:
            page = browser.new_page()
            page.goto((out / "index.html").as_uri() + "#cat/reference")
            cards = page.locator("#app .card")
            playwright.expect(cards).to_have_count(4)
            page.get_by_role("link", name="Folders", exact=True).click()
            playwright.expect(cards).to_have_count(0)
            page.get_by_role("link", name="x 4", exact=True).click()
            playwright.expect(cards).to_have_count(3)
            page.get_by_role("link", name="nested 1", exact=True).click()
            playwright.expect(cards).to_have_count(1)
            cards.first.click()
            page.get_by_role("link", name="‹ Reference art", exact=True).click()
            playwright.expect(cards).to_have_count(1)
            page.get_by_role("link", name="x", exact=True).click()
            playwright.expect(cards).to_have_count(3)
            page.get_by_role("link", name="Everything", exact=True).click()
            playwright.expect(cards).to_have_count(4)
        finally:
            browser.close()


def test_a_sheet_is_one_asset_with_its_animations_tiers_and_previews(built):
    _repo, out, c = built
    foo = c["assets"]["sheet:foo"]
    assert foo["display"] == "Foo" and foo["character_id"] == "npc_foo" and foo["confidence"] == "verified"
    assert "sprites/half/foo_spritesheet.png" in foo["products"]
    assert [r["name"] for r in foo["layout"]["rows"]] == ["idle", "idle~mirrored"]
    assert foo["layout"]["rows"][1]["mirror_of"] == "idle"
    assert foo["frames"] == 4
    assert all((out / r["strip"]).is_file() for r in foo["layout"]["rows"])
    assert (out / foo["cover"]).is_file()
    assert c["assets"]["skin:hub"]["family"] == "terrain skin"


def test_uses_resolve_through_content_rows_and_ldtk_placements(built):
    _repo, _out, c = built
    foo = c["assets"]["sheet:foo"]
    (use,) = foo["uses"]
    assert use["path"] == "game/demo/assets/data/character_catalog.ron" and use["line"] == 3 and use["row"] == "npc_foo"
    (place,) = foo["placements"]
    assert place == {"world": "game/ambition_map_assets/w.ldtk", "level": "room_a", "field": "EnemySpawn.character_id", "count": 1}
    assert any(p["field"] == "parallax_theme" for p in c["assets"]["skin:hub"]["placements"])


def test_findings_name_unknown_files_and_unresolved_placements(built):
    _repo, _out, c = built
    codes = {(f["code"], f["subject"]) for f in c["findings"]}
    assert ("unknown-generator", "sprites/full/bar.png") in codes
    assert ("inputs-changed", "target:foo") not in codes
    assert ("ldtk-unresolved", "EnemySpawn.character_id=npc_missing") in codes


def test_the_page_and_its_catalog_are_written_beside_each_other(built):
    _repo, out, _c = built
    for name in ("index.html", "app.js", "app.css", "catalog.js"):
        assert (out / name).is_file()
    text = (out / "catalog.js").read_text()
    assert text.startswith("window.ART_CATALOG = ") and "<" not in text
    c = json.loads(text[len("window.ART_CATALOG = "):].rstrip().rstrip(";"))
    # Every link is relative, so the page opens in place from file://.
    href = c["products"]["sprites/full/foo_spritesheet.png"]["href"]
    if href.startswith("~"):  # a folder stored once, as the page restores it (app.js)
        index, _, name = href[1:].partition("/")
        href = c["href_folders"][int(index)] + "/" + name
    from lib.art_publication import Store
    accepted = Store((Path(_repo) / ASSETS).parent / "art_publication").paths()["sprites/full/foo_spritesheet.png"]
    assert not href.startswith("/") and (out / href).resolve() == accepted.resolve()


def test_catalog_retains_old_pages_then_collects_both_encodings(tmp_path, monkeypatch):
    now = time.time()
    monkeypatch.setattr(catalog_page.time, "time", lambda: now)
    urls = []
    for revision in range(3):
        catalog_page.write(tmp_path, {"lineages": {"look": revision}})
        digest = catalog_page.read_index(tmp_path / catalog_page.INDEX)["chunks"]["lineages"]
        urls.append(tmp_path / catalog_page.CHUNKS / (digest + ".js"))
    assert all(path.is_file() for path in urls)
    assert catalog_page.storage(tmp_path)["obsolete_files"] == 2
    assert urls[0].is_file()
    now += 3601
    catalog_page.write(tmp_path, {"lineages": {"look": 2}})
    assert not urls[0].exists() and not urls[0].with_suffix(".js.gz").exists()
    assert all(path.is_file() for path in urls[1:])


def test_browser_catalog_defers_asset_files_and_serves_cacheable_gzip(built):
    repo, out, _ = built
    index = (out / catalog_page.INDEX).read_text()
    core = json.loads(index.removeprefix(catalog_page.PREFIX).rstrip().removesuffix(";"))
    html = (out / "index.html").read_text()
    assert 'src="catalog-index.js"' in html and 'src="catalog.js"' not in html
    assert core["counts"]["assets"] > 0
    assert "sprites/full/foo_spritesheet.png" not in index

    asset_id = "sheet:foo"
    name = "asset-" + str(catalog_page._bucket(asset_id))
    path = out / catalog_page.CHUNKS / (core["chunks"][name] + ".js")
    with ThreadingHTTPServer(("127.0.0.1", 0), server.make_handler(repo, {}, out=out)) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        try:
            base = f"http://127.0.0.1:{http.server_port}/"
            url = base + path.relative_to(repo).as_posix()
            with urlopen(Request(url, headers={"Accept-Encoding": "br, gzip"}), timeout=2) as response:
                assert response.headers["Content-Encoding"] == "gzip"
                assert response.headers["Vary"] == "Accept-Encoding"
                assert "immutable" in response.headers["Cache-Control"]
                decoded = gzip.decompress(response.read())
            with urlopen(Request(url, headers={"Accept-Encoding": "gzip;q=0, *;q=1"}), timeout=2) as response:
                assert response.headers.get("Content-Encoding") is None
                assert response.read() == decoded
            with urlopen(Request(base + (out / catalog_page.INDEX).relative_to(repo).as_posix(), method="HEAD"), timeout=2) as response:
                assert response.headers["Cache-Control"] == "no-store"
            payload = json.loads(decoded.decode().split(",", 1)[1].removesuffix(");\n"))
            product = payload["products"]["sprites/full/foo_spritesheet.png"]
            assert asset_id in payload["assets"]
            assert (out / product["href"]).is_file()
        finally:
            http.shutdown()
            thread.join()


def test_the_character_roster_keeps_cast_metadata_from_the_prepared_catalog(tmp_path):
    key = "game:guide"
    cast = {"importance": "Secondary", "roles": {"story": ["ally", "mentor"], "settlement": ["keeper"]}}
    actor = {"key": key, "catalog": {"display_name": "Guide", "cast": cast}, "units": [], "coverage": []}
    catalog_page.write(tmp_path, {"inventory": {"identities": {key: actor}}})
    index = (tmp_path / catalog_page.INDEX).read_text()
    core = json.loads(index.removeprefix(catalog_page.PREFIX).rstrip().removesuffix(";"))
    digest = core["chunks"]["characters"]
    script = (tmp_path / catalog_page.CHUNKS / f"{digest}.js").read_text()
    roster = json.loads(script.removeprefix('window.ArtCatalog.receive("characters",').removesuffix(");\n"))
    assert roster["identities"][key]["catalog"]["cast"] == cast


@pytest.mark.parametrize("shape", ["image", "images", "pages"])
def test_each_shape_of_the_sheet_layout_names_its_pages(tmp_path, shape):
    head = {"image": "image: foo_spritesheet.png\n", "images": "images: [foo_spritesheet.png, foo_spritesheet.1.png]\n", "pages": "pages: 2\n"}[shape]
    path = tmp_path / "foo_spritesheet.yaml"
    path.write_text(head + "frame_width: 32\nframe_height: 32\nrows: []\n")
    layout = sheets.read_layout(path)
    assert layout["schema"] == shape
    assert layout["pages"][0] == "foo_spritesheet.png"
    if shape != "image":
        assert layout["pages"] == ["foo_spritesheet.png", "foo_spritesheet.1.png"]


def test_a_character_page_names_its_lineage_from_the_design_history(built, tmp_path, monkeypatch):
    """The lineage comes from the renderer's design history: found through
    the sheet's target and through its catalog id. With no history store and
    no renderer checkout the eras keep their commit and label only."""
    repo, _out, _c = built
    real = Path(__file__).resolve().parents[2] / "ambition_sprite2d_renderer" / "design_history"
    pkg = repo / "tools" / "ambition_sprite2d_renderer" / "design_history"
    pkg.mkdir(parents=True, exist_ok=True)
    for source in real.glob("*.py"):
        (pkg / source.name).write_text(source.read_text())
    (pkg / "lineages.yaml").write_text(
        'lineages:\n  foo:\n    name: Foo\n    ids: [foo]\n    paths: [foo]\n    summary: "two looks"\n'
        '    eras:\n      - commit: "abcdef1"\n        label: "First"\n      - commit: "abcdef2"\n        label: "Second"\n'
    )
    monkeypatch.setenv("AMBITION_HISTORY_STORE", str(tmp_path / "no-store"))
    monkeypatch.setenv("AMBITION_DESIGN_HISTORY_CACHE", str(tmp_path / "cache"))
    for name in [m for m in sys.modules if m == "design_history" or m.startswith("design_history.")]:
        monkeypatch.delitem(sys.modules, name)
    monkeypatch.syspath_prepend(str(pkg.parent))
    targets = {"foo": {"family": "sprite_target", "id": "foo", "category": "characters", "source": "tools/foo.py", "outputs": []}}
    c = build.build(repo, tmp_path / "out", jobs=1, previews=False, targets=targets, lineages=True, log=lambda *_: None)
    (lineage,) = c["assets"]["sheet:foo"]["lineages"]
    assert lineage["lineage"] == "foo" and lineage["found_via"] == "target foo"
    assert [e["label"] for e in lineage["eras"]] == ["First", "Second"]
    assert not any(e["in_store"] for e in lineage["eras"])
    assert any(f["code"] == "lineage-warning" for f in c["findings"])


def test_normal_build_shows_cached_variations_when_curated_eras_are_empty(built, tmp_path, monkeypatch):
    repo, _out, _c = built
    real = Path(__file__).resolve().parents[2] / "ambition_sprite2d_renderer" / "design_history"
    package = repo / "tools/ambition_sprite2d_renderer/design_history"
    package.mkdir(parents=True, exist_ok=True)
    for source in real.glob("*.py"):
        (package / source.name).write_text(source.read_text())
    (package / "lineages.yaml").write_text("lineages:\n  foo:\n    name: Foo\n    ids: [foo]\n    eras: []\n")
    (package / "variations.yaml").write_text("""lineages:
  foo:
    tracks:
      foo:
        ids: [foo]
        variations:
          - {commit: abc123456789, date: '2026-05-01', holistic: true, target: foo, by: recorded}
          - {commit: def123456789, date: '2026-06-01', holistic: true, target: foo, by: recorded}
""")
    cache = tmp_path / "history-cache"
    for sha, color in [("abc123456789", (20, 210, 20, 255)), ("def123456789", (20, 20, 210, 255))]:
        _png(cache / "stills" / f"{sha}-foo.png", (24, 40), color)
    monkeypatch.setenv("AMBITION_HISTORY_STORE", str(tmp_path / "no-store"))
    monkeypatch.setenv("AMBITION_DESIGN_HISTORY_CACHE", str(cache))
    for name in [name for name in sys.modules if name == "design_history" or name.startswith("design_history.")]:
        monkeypatch.delitem(sys.modules, name)
    monkeypatch.syspath_prepend(str(package.parent))
    targets = {"foo": {"family": "sprite_target", "id": "foo", "category": "characters", "source": "tools/foo.py", "outputs": []}}
    out = tmp_path / "visual-inspector"
    catalog = build.build(repo, out, jobs=1, targets=targets, log=lambda *_: None)
    history = catalog["lineages"]["foo"]
    assert history["eras"] == []
    looks = history["tracks"][0]["variations"]
    for look, color in zip(looks, [(20, 210, 20), (20, 20, 210)]):
        with Image.open(out / look["still"]) as original:
            assert original.convert("RGB").getpixel((0, 0)) == color
        assert (out / look["preview"]).is_file()
    assert catalog["assets"]["sheet:foo"]["lineages"][0]["tracks"] == history["tracks"]
    (cache / "stills/def123456789-foo.png").unlink()
    missing = build.build(repo, out, jobs=1, previews=False, targets=targets, log=lambda *_: None)
    absent = missing["lineages"]["foo"]["tracks"][0]["variations"][1]
    assert absent["still"] is None and absent["preview"] is None


def test_related_assets_join_forms_lineages_generators_and_specs(tmp_path):
    """Each relation comes from evidence the index holds: a lineage's
    targets, a shared catalog id, a name with a form suffix, one generator
    module, a character-generator spec. Two relations with the same members
    are one row; a person's species is a type, not a relation."""
    from asset_index import related

    data = tmp_path / "tools" / "ambition_sprite2d_renderer" / "ambition_sprite2d_renderer" / "data"
    for name, family in [("ann_v2", "cast"), ("bea", "crew"), ("cid", "crew")]:
        (data / name).mkdir(parents=True)
        (data / name / f"{name}.chargen.yaml").write_text(f"schema: ambition-chargen-v1\nfamily: {family}\nbase: slim_female\n")

    def row(name, **kw):
        return {"name": name, "display": name.title(), "generator": f"target:{name}", "tags": [], **kw}

    rows = {
        "sheet:ann": row("ann", character_id="npc_ann", lineages=[{"lineage": "ann", "name": "Ann", "targets": ["ann", "ann_v2"]}]),
        "sheet:ann_v2": row("ann_v2", character_id="npc_ann", lineages=[{"lineage": "ann", "name": "Ann", "targets": ["ann", "ann_v2"]}]),
        "sheet:ann_strike_fx": row("ann_strike_fx"),
        "sheet:bea": row("bea", display="Crew"),
        "sheet:cid": row("cid", display="Crew"),
        "sheet:dot": row("dot"),
    }
    gens = {r["generator"]: {"family": "sprite_target", "id": r["name"]} for r in rows.values()}
    for name in ("bea", "cid"):
        gens[f"target:{name}"]["module"] = "pkg.townsfolk"
    related.relate(rows, gens, tmp_path)

    by_title = {g["title"]: g["assets"] for g in rows["sheet:ann_v2"]["related"]}
    assert by_title["Lineage: Ann · Game character npc_ann"] == ["sheet:ann"]
    assert by_title["Named alike"] == ["sheet:ann", "sheet:ann_strike_fx"]
    assert next(v for k, v in by_title.items() if "Chargen base body slim_female" in k) == ["sheet:bea", "sheet:cid"]
    assert rows["sheet:ann_v2"]["chargen"] == {"family": "cast", "species": "human", "base": "slim_female"}
    bea = {g["title"]: g["assets"] for g in rows["sheet:bea"]["related"]}
    assert bea["Made by townsfolk · Chargen family crew"] == ["sheet:cid"]
    assert any("species human" in g["title"] for g in rows["sheet:bea"]["related"])
    assert rows["sheet:dot"]["related"] == []


def test_prepared_names_follow_exact_sheets_without_a_generator():
    manifest = "sprites/full/shared_spritesheet.ron"
    asset = {"id": "sheet:shared", "display": "Old art label", "tags": [], "products": [manifest]}
    other = {"id": "sheet:other", "display": "Other look", "tags": [], "products": ["sprites/full/other_spritesheet.ron"]}
    identities = {name: {"id": name.lower(), "key": name, "display": name, "catalog": {"manifest": manifest}} for name in ("First", "Second")}
    build._apply_prepared_identities({"shared": asset, "other": other}, {"identities": identities, "units": {}})
    assert asset["display"] == "First / Second"
    assert asset["art_label"] == "Old art label"
    assert asset["identities"] == ["First", "Second"]
    assert asset["character_ids"] == ["first", "second"]
    assert identities["First"]["preview"]["asset"] == asset["id"]
    assert other["display"] == "Other look"
    assert other["identities"] == []


def test_a_pogo_orb_can_also_be_scenery(tmp_path):
    chair = tmp_path / "chair_actor.ron"
    chair.write_text('("contact:seat": (x: 0.5, y: 0.4))')
    from asset_index import categories

    assets = {
        "chair": {"family": "prop", "actor": sheets.read_actor(chair)},
        "crystal": {"family": "prop", "placements": [
            {"field": "SceneryCard.kind", "level": "ridge"},
            {"field": "Prop.kind", "level": "cave"},
            {"field": "BreakablePogoOrb.look", "level": "mine"}]},
        "tree": {"family": "prop", "placements": [{"field": "SceneryCard.kind", "level": "ridge"}]},
        "taxi": {"family": "character", "identities": ["car"]},
        "leek": {"family": "character", "identities": ["vegetable"]},
    }
    identities = {"car": {"asset_kind": "vehicles"}, "vegetable": {"asset_kind": "interactables"}}
    categories.categorize({"assets": assets, "inventory": {"identities": identities}})
    assert assets["chair"]["category"] == "interactables"
    assert assets["crystal"]["category"] == "interactables"
    assert assets["crystal"]["also_scenery"] == ["cave", "ridge"]
    assert assets["tree"]["category"] == "scenery"
    assert assets["taxi"]["category"] == "vehicles"
    assert assets["leek"]["category"] == "interactables"
