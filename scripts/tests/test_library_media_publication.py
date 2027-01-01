"""Media replacement uses accepted files and keeps the last valid selection."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from lib.content_libraries import read_libraries
from lib.art_publication import Store


def test_parallax_rebuilds_only_the_variants_of_a_changed_image(tmp_path, monkeypatch):
    from PIL import Image
    from ambition_sprite2d_renderer import products

    manifest = tmp_path / "library.json"
    source_root = "backgrounds/parallax_layers/full"
    half_root = "backgrounds/parallax_layers/half"
    manifest.write_text(json.dumps({
        "schema": "ambition.content_library.v1", "id": "variant_fixture", "version": "1",
        "asset_roots": {"generated": "generated/runtime/full", "half": "generated/runtime/half"},
        "publication": "generated/publication", "provenance": "generated/provenance",
        "producers": {"backgrounds": {"roots": ["backgrounds"]}, "variants": {"roots": [half_root]}},
    }))
    monkeypatch.setenv("AMBITION_CONTENT_LIBRARY", str(manifest))
    monkeypatch.setenv("AMBITION_SPRITE_PYTHON", sys.executable)
    store = Store(tmp_path / "generated/publication")
    first = tmp_path / "first.png"
    second = tmp_path / "second.png"
    Image.new("RGBA", (32, 24), "red").save(first)
    Image.new("RGBA", (32, 24), "blue").save(second)
    first_source = f"{source_root}/first.png"
    second_source = f"{source_root}/second.png"
    first_half = f"{half_root}/first.png"
    second_half = f"{half_root}/second.png"
    first_unit = "producer:variants:half:" + first_half
    second_unit = "producer:variants:half:" + second_half
    members = {first_source: (first, "runtime", "full"), second_source: (second, "runtime", "full")}
    owner = "producer:backgrounds"
    old_parent = store.accept(owner, members, {})
    store.publish({owner: old_parent}, None)
    command = [str(ROOT / "scripts/regen/quality_variants.sh"), "--backgrounds-only", "--tier", "0_5x", "--jobs", "1"]

    def run(*arguments, expected=0):
        result = subprocess.run([*command, *arguments], cwd=ROOT, text=True, capture_output=True)
        assert result.returncode == expected, result.stdout + result.stderr
        return result

    run()
    original = store.selected()
    with Image.open(store.paths()[first_half]) as image:
        assert image.size == (16, 12)
    first_key = original["bundles"][first_unit]
    second_key = original["bundles"][second_unit]
    first_bundle = store.bundle(first_key)
    claim = {first_source: original["files"][first_source]["sha256"]}
    assert first_bundle["member_parents"] == claim
    record = first_bundle["files"][f"review/provenance/{half_root}/first.quality.json"]
    sidecar = json.loads((store.root / "bundles" / first_key / record["path"]).read_text())
    assert sidecar["generation"]["parameters"]["member_parents"] == claim
    assert all("ambition-variants-" not in row["path"] for row in sidecar["generation"]["inputs"])

    Image.new("RGBA", (32, 24), "green").save(second)
    new_parent = store.accept(owner, {second_source: members[second_source]}, {})
    new_owner = "theme:first"
    moved = store.accept(new_owner, {first_source: members[first_source]}, {})
    assert new_parent != old_parent
    changed = store.publish({owner: new_parent, new_owner: moved}, original)
    assert changed["files"][first_source]["unit"] == new_owner
    assert changed["files"][first_source]["sha256"] == claim[first_source]
    assert set(changed["stale"]) == {second_unit}
    with_receipt = products.evaluate(sidecar["plan"], sidecar, store.paths()[first_half].parent,
                                     ROOT, products.Digests(), tiers=False, publication=changed)
    assert with_receipt["state"] == "current"

    plan = json.loads(run("--plan", "--json").stdout)
    assert plan["states"][first_unit] == {"state": "current", "scope": None}
    assert plan["states"][second_unit] == {"state": "stale", "scope": "direct"}
    assert plan["would_build"] == [second_unit]
    run()
    repaired = store.selected()
    assert repaired["bundles"][first_unit] == first_key
    assert repaired["bundles"][second_unit] != second_key
    assert "stale" not in repaired
    run("--check")

    # A selected source can have damaged bytes while its manifest still calls it current.
    store.paths()[first_source].write_bytes(b"damaged")
    failed = run("--force", "--target", "first", expected=1)
    assert "Published source bytes changed" in failed.stderr
    assert store.selected() == repaired


def test_legacy_parallax_receipt_checks_the_saved_source_after_its_bundle_moves(tmp_path):
    from scripts.regen import generate_library_content as owner

    manifest = tmp_path / "library.json"
    config = {"schema": "ambition.content_library.v1", "id": "legacy_variant", "producers": {"variants": {}}}
    manifest.write_text(json.dumps(config))
    selected = owner.read_libraries([manifest])["legacy_variant"]
    store = Store(tmp_path / "publication")
    pixels = tmp_path / "pixels.png"
    pixels.write_bytes(b"source")
    source = "backgrounds/parallax_layers/full/sky.png"
    logical = "backgrounds/parallax_layers/half/sky.png"
    unit = "producer:variants:half:" + logical
    old = store.accept("old_scene", {source: (pixels, "runtime", "full")}, {})
    base = store.publish({"old_scene": old}, None)
    previous_input = "/removed/staging/sources/" + source
    sidecar = tmp_path / "receipt.json"
    sidecar.write_text(json.dumps({"generation": {
        "complete": True, "parameters": {"kind": "parallax", "source_members": [previous_input]},
        "inputs": [{"path": previous_input, "sha256": base["files"][source]["sha256"]}],
    }}))
    recorded = owner.evidence("variants", selected, owner.Digests(), {"old_scene": old},
                             {"role": "half", "logical": logical})
    legacy = store.accept(unit, {logical: (pixels, "runtime", "half"),
                                 "review/provenance/" + owner.variant_receipt_path(logical): (sidecar, "review", "half")},
                          {"owner": owner.OWNER, "producer": "variants", "generation": recorded})
    moved = store.accept("new_scene", {source: (pixels, "runtime", "full")}, {})
    current = store.publish({"new_scene": moved, unit: legacy}, base, replace=True)
    assert owner.published_status(legacy, "variants", selected, store, owner.Digests(), current,
                                  source_member=source) == ("current", None)

    pixels.write_bytes(b"changed source")
    replaced = store.accept("new_scene", {source: (pixels, "runtime", "full")}, {})
    changed = store.publish({"new_scene": replaced}, current)
    assert owner.published_status(legacy, "variants", selected, store, owner.Digests(), changed,
                                  source_member=source) == ("stale", "direct")


def test_font_replacement_retires_old_paths_and_a_failure_keeps_accepted_bytes(tmp_path):
    library = tmp_path / "library"
    (library / "authored/runtime/fonts").mkdir(parents=True)
    (library / "authored/runtime/fonts/own.ttf").write_bytes(b"authored")
    archive = tmp_path / "fixture-font.zip"
    with zipfile.ZipFile(archive, "w") as output:
        output.writestr("face.ttf", b"accepted face")
        output.writestr("OFL.txt", "fixture license")
    source = {"name": "Fixture", "url": archive.as_uri(), "homepage": "https://example.invalid",
              "license_name": "Fixture", "extracts": [["face.ttf", "first.ttf"]],
              "license_candidates": ["OFL.txt"], "archive_sha256": hashlib.sha256(archive.read_bytes()).hexdigest()}
    policy = library / "authored/fonts.json"
    policy.write_text(json.dumps([source]))
    manifest = library / "library.json"
    manifest.write_text(json.dumps({"schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
        "asset_roots": {"authored": "authored/runtime", "generated": "generated/runtime/full"},
        "publication": "generated/publication", "provenance": "generated/provenance",
        "producers": {"fonts": {"policy": "authored/fonts.json", "roots": ["fonts"]}}}))
    env = dict(os.environ, AMBITION_CONTENT_LIBRARY=str(manifest))
    command = [sys.executable, str(ROOT / "scripts/regen/grab_font_assets.py"), "--cache-dir", str(tmp_path / "cache")]
    def run():
        return subprocess.run(command, env=env, cwd=ROOT, text=True, capture_output=True)
    first = run()
    assert first.returncode == 0, first.stdout + first.stderr
    selected = lambda: next(iter(read_libraries([manifest]).values())).files()
    store = Store(library / "generated/publication")
    unit = "producer:fonts"
    accepted = store.selected()
    key = accepted["bundles"][unit]
    bundle = store.bundle(key)
    recipe = bundle["recipe"]
    # A shared input changed. (The key covers the inputs.)
    recipe["generation"]["key"] = "previous"
    recipe["generation"]["inputs"] = [dict(row, sha256="0" * 64) if row["path"].endswith("content_libraries.py") else row
                                      for row in recipe["generation"]["inputs"]]
    files = {logical: (store.root / "bundles" / key / item["path"], item["role"], item["tier"])
             for logical, item in bundle["files"].items()}
    store.publish({unit: store.accept(unit, files, recipe, roots=bundle["roots"])}, accepted)
    shared = store.selected()
    umbrella = str(ROOT / "scripts/regen/assets.sh")
    preview = subprocess.run([umbrella, "--plan", "--only-possibly-stale", "fonts"],
                             env=env, cwd=ROOT, text=True, capture_output=True)
    assert preview.returncode == 0, preview.stdout + preview.stderr
    assert "* producer:fonts: possibly stale" in preview.stdout
    assert store.selected() == shared
    loose = subprocess.run([*command, "--loose"], env=env, cwd=ROOT, text=True, capture_output=True)
    assert loose.returncode == 0, loose.stdout + loose.stderr
    assert store.selected() == shared
    exact = subprocess.run([*command, "--only-possibly-stale"], env=env, cwd=ROOT, text=True, capture_output=True)
    assert exact.returncode == 0, exact.stdout + exact.stderr
    refreshed = store.selected()
    assert refreshed != shared
    original_receipt = store.bundle(key)["recipe"]["generation"]
    assert store.bundle(refreshed["bundles"][unit])["recipe"]["generation"] == original_receipt
    assert refreshed["files"]["fonts/bundled/first.ttf"]["sha256"] == accepted["files"]["fonts/bundled/first.ttf"]["sha256"]

    held = selected()["fonts/bundled/first.ttf"]
    source["extracts"] = [["face.ttf", "second.ttf"]]
    policy.write_text(json.dumps([source]))
    second = run()
    assert second.returncode == 0, second.stdout + second.stderr
    files = selected()
    assert "fonts/bundled/first.ttf" not in files
    assert files["fonts/bundled/second.ttf"].read_bytes() == held.read_bytes() == b"accepted face"
    assert files["fonts/own.ttf"].read_bytes() == b"authored"
    assert not any("FONT_ASSET_MANIFEST" in name for name in files)
    store = Store(library / "generated/publication")
    accepted = store.selected()["generation"]
    source["archive_sha256"] = "0" * 64
    policy.write_text(json.dumps([source]))
    assert run().returncode != 0
    assert store.selected()["generation"] == accepted
    assert selected()["fonts/bundled/second.ttf"].read_bytes() == b"accepted face"


def test_bank_scope_keeps_authored_audio_and_other_media(tmp_path):
    (tmp_path / "authored/audio").mkdir(parents=True)
    (tmp_path / "generated/audio/music").mkdir(parents=True)
    (tmp_path / "authored/audio/sfx_registry.ron").write_text("authored registry")
    (tmp_path / "generated/audio/music/track.ogg").write_bytes(b"music")
    (tmp_path / "generated/audio/sfx.bank").write_bytes(b"old bank")
    bank = tmp_path / "new.bank"
    bank.write_bytes(b"accepted bank")
    manifest = tmp_path / "library.json"
    manifest.write_text(json.dumps({"schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
        "asset_roots": {"authored": "authored", "generated": "generated"}, "publication": "publication"}))
    store = Store(tmp_path / "publication")
    key = store.accept("producer:sfx", {"audio/sfx.bank": (bank, "runtime", "full")}, None, roots=["audio/sfx.bank"])
    store.publish({"producer:sfx": key}, None)
    files = next(iter(read_libraries([manifest]).values())).files()
    assert files["audio/sfx.bank"].read_bytes() == b"accepted bank"
    assert files["audio/music/track.ogg"].read_bytes() == b"music"
    assert files["audio/sfx_registry.ron"].read_text() == "authored registry"


def test_producer_uses_sfx_sources_before_an_old_editable_install(tmp_path):
    tool = tmp_path / "tools/ambition_sfx_renderer/ambition_sfx_renderer"
    editable = tmp_path / "build/ambition_sfx_renderer"
    for package in (tool, editable):
        package.mkdir(parents=True)
        (package / "__init__.py").touch()
    (tool / "prepared.py").write_text("from_checkout = True\n")
    launcher = tmp_path / "probe.py"
    launcher.write_text(f"""from pathlib import Path
import subprocess, sys
from scripts.regen import generate_library_content as producer
producer.ROOT = Path({str(tmp_path)!r})
producer.__file__ = __file__
producer.interpreter = lambda family: sys.executable
producer.in_owner('sfx', [])
from ambition_sfx_renderer.prepared import from_checkout
assert from_checkout
subprocess.run([sys.executable, '-c', 'from ambition_sfx_renderer.prepared import from_checkout; assert from_checkout'], check=True)
""")
    env = dict(os.environ, PYTHONPATH=os.pathsep.join((str(editable.parent), str(ROOT))))
    env.pop("AMBITION_PRODUCER_OWNER", None)
    result = subprocess.run([sys.executable, str(launcher)], cwd=tmp_path, env=env, capture_output=True, text=True)
    assert result.returncode == 0, result.stdout + result.stderr


def test_all_media_check_refuses_a_source_only_sprite_library():
    (ROOT / ".cache").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sprite-check-", dir=ROOT / ".cache") as name:
        library = Path(name)
        (library / "authored").mkdir()
        (library / "authored/sprites.yaml").write_text(json.dumps({
            "collections": {"runtime": ["goblin"]}, "static_props": {}}))
        manifest = library / "library.json"
        manifest.write_text(json.dumps({"schema": "ambition.content_library.v1", "id": "probe", "version": "1",
            "asset_roots": {"generated": "generated/runtime/full"}, "publication": "generated/art_publication",
            "producers": {"sprites": {"collection": "runtime", "policy": "authored/sprites.yaml", "sources": ["authored/sprites.yaml"]}}}))
        result = subprocess.run([sys.executable, str(ROOT / "scripts/regen/generate_library_content.py"), "--check"],
            cwd=ROOT, env=dict(os.environ, AMBITION_CONTENT_LIBRARY=str(manifest)), capture_output=True, text=True)
        assert result.returncode == 1, result.stdout + result.stderr
        assert "target:goblin: missing" in result.stdout, result.stdout + result.stderr
        assert not (library / "generated").exists()


def test_music_plan_and_registry_write_work_outside_the_checkout(tmp_path):
    (tmp_path / "authored").mkdir()
    (tmp_path / "authored/music.json").write_bytes(
        (ROOT / "game/ambition_content_library/authored/music.json").read_bytes())
    manifest = tmp_path / "library.json"
    manifest.write_text(json.dumps({
        "schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
        "asset_roots": {"generated": "generated/runtime/full"},
        "publication": "generated/art_publication",
        "producers": {"music": {"policy": "authored/music.json",
            "registry": "audio/music_registry.ron", "collection": "radio"}},
    }))
    result = subprocess.run(
        [sys.executable, str(ROOT / "scripts/checks/check_regeneration_coverage.py"),
            "--family", "music", "--plans-only"],
        cwd=ROOT, env=dict(os.environ, AMBITION_CONTENT_LIBRARY=str(manifest)),
        capture_output=True, text=True,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert not (tmp_path / "generated").exists()
    written = subprocess.run(
        [sys.executable, str(ROOT / "scripts/regen/regen_music_registry.py")],
        cwd=ROOT, env=dict(os.environ, AMBITION_CONTENT_LIBRARY=str(manifest)),
        capture_output=True, text=True,
    )
    assert written.returncode == 0, written.stdout + written.stderr
    assert (tmp_path / "generated/runtime/full/audio/music_registry.ron").is_file()


def test_parallax_path_migration_keeps_pixels_and_source_members(tmp_path):
    from regen.migrate_art_tier_paths import migrate

    store = Store(tmp_path / "publication")
    pixels = tmp_path / "pixels.png"
    pixels.write_bytes(b"full")
    full = "backgrounds/parallax_layers/sky.png"
    half = "backgrounds/parallax_layers_0_5x/sky.png"
    producer = f"producer:variants:half:{half}"
    base = store.accept("theme:fixture", {full: (pixels, "runtime", "full")}, {})
    selected = store.publish({"theme:fixture": base}, None)
    pixels.write_bytes(b"half")
    variant = store.accept(producer, {half: (pixels, "runtime", "half")}, {},
                           member_parents={full: selected["files"][full]["sha256"]})
    before = store.publish({producer: variant}, selected)

    assert migrate(store, family="parallax", apply=False) == (2, 2)
    assert store.selected() == before
    assert migrate(store, family="parallax", apply=True) == (2, 2)
    after = store.selected()
    new_full = "backgrounds/parallax_layers/full/sky.png"
    new_half = "backgrounds/parallax_layers/half/sky.png"
    assert set(after["files"]) == {new_full, new_half}
    assert store.paths()[new_full].read_bytes() == b"full"
    assert store.paths()[new_half].read_bytes() == b"half"
    assert store.bundle(after["bundles"][f"producer:variants:half:{new_half}"])["member_parents"] == {
        new_full: after["files"][new_full]["sha256"],
    }
    assert migrate(store, family="parallax", apply=True) == (0, 0)


def test_sprite_path_migration_rebinds_selected_atlas_parents(tmp_path):
    from regen.migrate_art_tier_paths import migrate

    store = Store(tmp_path / "publication")
    pixels = tmp_path / "pixels.png"
    pixels.write_bytes(b"sprite")
    base_path = "sprites/hero.png"
    half_path = "sprites_0_5x/hero.png"
    products = {base_path: (pixels, "runtime", "full"), half_path: (pixels, "runtime", "half")}
    recipe = {"sheet": {"members": {"hero.png": base_path}, "evidence": {"source": "first"}},
              "forms": {"hero": [base_path, half_path]}}
    parent = "target:hero"
    old_key = store.accept(parent, products, recipe)
    before = store.publish({parent: old_key}, None)
    atlas_path = "sprite_packs/full/ultrapack_0.png"
    packed = {atlas_path: (pixels, "runtime", "full")}
    old_atlas = store.accept("atlas:full", packed, {}, parents={parent: old_key})
    stale = store.accept("retained:atlas", {"review/stale.png": (pixels, "review", "full")}, {},
                         parents={parent: "0" * 64})
    before = store.publish({"atlas:full": old_atlas, "retained:atlas": stale}, before)

    assert migrate(store, family="sprites", apply=False) == (2, 2)
    assert store.selected() == before
    assert migrate(store, family="sprites", apply=True) == (2, 2)
    after = store.selected()
    assert after["stale"] == before["stale"]
    assert after["bundles"]["retained:atlas"] == stale
    assert after["files"][atlas_path]["sha256"] == before["files"][atlas_path]["sha256"]
    atlas = store.bundle(after["bundles"]["atlas:full"])
    assert atlas["parents"] == {parent: after["bundles"][parent]}
    migrated = store.bundle(after["bundles"][parent])["recipe"]
    assert migrated["forms"] == {"hero": ["sprites/full/hero.png", "sprites/half/hero.png"]}
    assert migrated["sheet"]["members"] == {"hero.png": "sprites/full/hero.png"}
    assert migrated["sheet"]["evidence"] == recipe["sheet"]["evidence"]
    assert migrate(store, family="sprites", apply=True) == (0, 0)


def test_missing_background_tiers_use_the_selected_source_bundle(tmp_path):
    from PIL import Image

    library = tmp_path / "library"
    library.mkdir()
    manifest = library / "library.json"
    manifest.write_text(json.dumps({
        "schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
        "asset_roots": {"generated": "generated/runtime/full", "half": "generated/runtime/half",
                        "quarter": "generated/runtime/quarter", "potato": "generated/runtime/potato"},
        "publication": "generated/publication", "provenance": "generated/provenance",
        "producers": {"backgrounds": {"roots": ["backgrounds"]},
                      "variants": {"roots": ["backgrounds/parallax_layers/half",
                                            "backgrounds/parallax_layers/quarter", "backgrounds/parallax_layers/potato"]}},
    }))
    full = tmp_path / "sky.png"
    half = tmp_path / "native-half.png"
    Image.new("RGBA", (32, 32), "red").save(full)
    Image.new("RGBA", (2, 2), "blue").save(half)
    store = Store(library / "generated/publication")
    key = store.accept("theme:fixture", {
        "backgrounds/parallax_layers/full/sky.png": (full, "runtime", "full"),
        "backgrounds/parallax_layers/half/sky.png": (half, "runtime", "half"),
    }, {})
    store.publish({"theme:fixture": key}, None)
    held = store.paths()["backgrounds/parallax_layers/half/sky.png"]
    env = dict(os.environ, AMBITION_CONTENT_LIBRARY=str(manifest), AMBITION_SPRITE_PYTHON=sys.executable,
               PYTHONPATH=str(ROOT / "tools/ambition_sprite2d_renderer"))
    command = [sys.executable, str(ROOT / "scripts/regen/generate_library_content.py"), "variants", "--backgrounds-only"]
    exact = subprocess.run([*command, "--only-possibly-stale"], env=env, cwd=ROOT, text=True, capture_output=True)
    assert exact.returncode == 0, exact.stdout + exact.stderr
    assert store.selected()["bundles"] == {"theme:fixture": key}
    for options in (["--only-missing"], ["--only-missing"], []):
        before = store.selected()
        result = subprocess.run([*command, *options], env=env, cwd=ROOT, text=True, capture_output=True)
        assert result.returncode == 0, result.stdout + result.stderr
        assert store.selected()["bundles"]["theme:fixture"] == key
        assert "producer:backgrounds" not in store.selected()["bundles"]
        assert store.paths()["backgrounds/parallax_layers/half/sky.png"] == held
        assert held.read_bytes() == half.read_bytes()
        with Image.open(store.paths()["backgrounds/parallax_layers/quarter/sky.png"]) as image:
            assert image.size == (8, 8)
        if options and len(before["bundles"]) > 1:
            assert store.selected() == before

    preview = subprocess.run([*command, "--plan", "--json", "--target", "sky", "--tier", "0_25x"],
                             env=env, cwd=ROOT, text=True, capture_output=True)
    assert preview.returncode == 0, preview.stdout + preview.stderr
    planned = json.loads(preview.stdout)
    assert list(planned["states"]) == ["producer:variants:quarter:backgrounds/parallax_layers/quarter/sky.png"]
    assert planned["would_build"] == []
