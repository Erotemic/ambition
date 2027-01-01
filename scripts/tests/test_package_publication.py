"""Packages use the accepted publication."""
import json
from pathlib import Path
import sys
import zipfile

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scripts.package import package_asset_guard as guard
from lib.art_publication import Store


def test_android_checks_one_asset_tree_across_apks(tmp_path):
    root = tmp_path / guard.CONTENT_ASSET_ROOT
    root.mkdir(parents=True)
    (root / "sky.png").write_bytes(b"sky")
    contract, _ = guard.build_contract(tmp_path, "android")
    base, split = tmp_path / "base.apk", tmp_path / "assets.apk"
    with zipfile.ZipFile(base, "w") as apk:
        apk.writestr("classes.dex", b"code")
    with zipfile.ZipFile(split, "w") as apk:
        apk.writestr("assets/sky.png", b"sky")
    guard.audit_zip(contract, base, "assets/", splits=[split])
    with pytest.raises(guard.AssetContractError, match="missing"):
        guard.audit_zip(contract, base, "assets/")
    with zipfile.ZipFile(base, "a") as apk:
        apk.writestr("assets/sky.png", b"sky")
    with pytest.raises(guard.AssetContractError, match="duplicate"):
        guard.audit_zip(contract, base, "assets/", splits=[split])


def test_ldtk_requires_runtime_images_but_skips_editor_pictures(tmp_path):
    root = tmp_path / guard.CONTENT_ASSET_ROOT
    worlds = root / "worlds"
    worlds.mkdir(parents=True)
    (worlds / "room.ldtk").write_text(json.dumps({
        "defs": {"tilesets": [
            {"relPath": "../editor_art/entity_pictures.png"},
            {"relPath": "../tiles.png"},
            {"relPath": "cave/tiles.png"},
        ]},
        "levels": [
            {"bgRelPath": "../editor_art/rooms/room.png"},
            {"bgRelPath": "../sky.png"},
        ],
    }))
    with pytest.raises(guard.AssetContractError) as failure:
        guard.build_contract(tmp_path, "android")
    assert "tiles.png" in str(failure.value)
    assert "sky.png" in str(failure.value)
    assert "worlds/cave/tiles.png" in str(failure.value)
    (worlds / "cave").mkdir()
    for name in ("tiles.png", "sky.png", "worlds/cave/tiles.png"):
        (root / name).write_bytes(b"image")
    contract, _ = guard.build_contract(tmp_path, "android")
    assert set(contract.entries) == {"worlds/room.ldtk", "tiles.png", "sky.png", "worlds/cave/tiles.png"}


def test_a_pack_source_keeps_its_scope_when_a_library_has_the_same_name(tmp_path, monkeypatch):
    pack = tmp_path / "game" / "demo" / "assets"
    (pack / "audio").mkdir(parents=True)
    (pack / "pack.ron").write_text("()")
    (pack / "audio/sfx_registry.ron").write_text("game cues")
    library = tmp_path / "library"
    (library / "runtime/audio").mkdir(parents=True)
    (library / "runtime/audio/sfx_registry.ron").write_text("library cues")
    manifest = library / "library.json"
    manifest.write_text('{"schema":"ambition.content_library.v1","id":"shared","version":"1","asset_roots":{"authored":"runtime"}}')
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: guard.PackInputs(
        {"audio/sfx_registry.ron"}, {}, [manifest], [guard.LibraryPackageFile(
            "shared", "audio/sfx_registry.ron", "content://shared/audio/sfx_registry.ron",
            library / "runtime/audio/sfx_registry.ron",
        )]))
    contract, _ = guard.build_contract(tmp_path, "web", pack_root=pack)
    assert guard.PACK_SOURCE_ORIGIN in contract.entries["audio/sfx_registry.ron"].origins
    assert guard.PACK_SOURCE_ORIGIN not in contract.entries["__libraries/shared/audio/sfx_registry.ron"].origins


def test_a_selected_game_packages_its_own_source_declarations(tmp_path, monkeypatch):
    pack = tmp_path / "game" / "demo" / "assets"
    pack.mkdir(parents=True)
    (pack / "own.png").write_bytes(b"image")
    source = pack.parent / "src"
    source.mkdir()
    (source / "lib.rs").write_text('const OWN_ASSET: &str = "own.png";')
    other = tmp_path / "game" / "other" / "src"
    other.mkdir(parents=True)
    (other / "lib.rs").write_text('const OTHER_ASSET: &str = "unrelated.png";')
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: None)
    contract, _ = guard.build_contract(tmp_path, "web", pack_root=pack)
    assert set(contract.entries) == {"own.png"}


@pytest.mark.parametrize("profile", ["android", "steamdeck", "web"])
def test_a_package_uses_the_selected_bundle_and_excludes_old_loose_pages(tmp_path, monkeypatch, profile):
    monkeypatch.delenv("AMBITION_ART_STORE", raising=False)
    (tmp_path / guard.CONTENT_ASSET_ROOT).mkdir(parents=True)
    library = tmp_path / "library"
    library.mkdir()
    manifest = library / "library.json"
    manifest.write_text('{"schema":"ambition.content_library.v1","id":"shared","version":"1","asset_roots":{"generated":"generated/runtime"},"publication":"generated/art_publication"}')
    assets = library / "generated/runtime"
    (assets / "sprites/full").mkdir(parents=True)
    (assets / "sprites/full/body.png").write_bytes(b"old pixels")
    (assets / "sprites/full/body.9.png").write_bytes(b"retired page")
    source = tmp_path / "new.png"
    source.write_bytes(b"accepted pixels")
    sheet = tmp_path / "body_spritesheet.ron"
    sheet.write_text('(image: "body.png")')
    store = Store(assets.parent / "art_publication")
    key = store.accept("target:body", {"sprites/full/body.png": (source, "runtime", "full")}, None)
    second = store.accept("target:alternate", {"sprites/full/alternate.png": (source, "runtime", "full")}, None)
    sheet_key = store.accept("target:sheet", {"sprites/full/body_spritesheet.ron": (sheet, "runtime", "full")}, None)
    store.publish({"target:body": key, "target:alternate": second, "target:sheet": sheet_key}, None)
    selected = store.selected()["files"]
    png = selected["sprites/full/body.png"]
    packaged = f'__libraries/shared/__art/objects/{png["sha256"]}.png'
    inputs = guard.PackInputs(set(), {}, [manifest], [
        guard.LibraryPackageFile("shared", logical, f'content://shared/__art/{row["path"]}', store.root / row["path"],
                                 packaged if logical.endswith(".png") else None)
        for logical, row in selected.items()
    ])
    inputs.assets["__libraries/shared/__art/" + png["path"]] = {"probe:publication_address"}
    inputs.assets["__libraries/shared/sprites/full/alternate.png"] = {"probe:logical_name"}
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: inputs)
    contract, files = guard.build_contract(tmp_path, profile, strict_pack_assets=True)
    # The Android app holds the sprite tables in its binary.
    table = "__libraries/shared/__art/" + selected["sprites/full/body_spritesheet.ron"]["path"]
    assert set(files) == {packaged} | (set() if profile == "android" else {table})
    assert {guard.PACK_ASSET_ORIGIN + name for name in ("probe:publication_address", "probe:logical_name")} <= contract.entries[packaged].origins
    assert sum(origin.startswith("source:") for origin in contract.entries[packaged].origins) == 2
    assert files[packaged].source.read_bytes() == b"accepted pixels"
    with monkeypatch.context() as preview:
        preview.setattr(guard, "sha256_path", lambda path: pytest.fail(f"preview hashed {path}"))
        local_contract, local_files = guard.build_contract(
            tmp_path, profile, strict_pack_assets=True, policy="local",
        )
    assert set(local_files) == set(files)
    assert local_contract.entries[packaged].sha256 is None
    out = tmp_path / "package"
    guard.materialize_composed_tree(files, out, mode="copy")
    guard.audit_tree(contract, out, reject_extras=True)
    assert (out / packaged).read_bytes() == b"accepted pixels"
    assert not (out / "__libraries/shared/sprites/full/body.png").exists()
    assert not (out / "__libraries/shared/sprites/full/body.9.png").exists()
    assert not (out / "__libraries/shared/__art" / png["path"]).exists()

    damaged = store.paths()["sprites/full/alternate.png"]
    damaged.unlink()
    damaged.write_bytes(b"different bytes")
    with pytest.raises(guard.AssetContractError, match="differs from its published digest"):
        guard.build_contract(tmp_path, profile, strict_pack_assets=True)


def test_published_music_products_resolve_from_the_manifest_directory(tmp_path, monkeypatch):
    (tmp_path / guard.CONTENT_ASSET_ROOT).mkdir(parents=True)
    library = tmp_path / "library"
    library.mkdir()
    manifest = library / "library.json"
    manifest.write_text('{"schema":"ambition.content_library.v1","id":"shared","version":"1",'
                        '"asset_roots":{"generated":"generated"},"publication":"publication"}')
    cue = "audio/music/generated/example"
    product_path = "playback/intro/intro.band.ogg"
    description = tmp_path / "description.json"
    description.write_text(json.dumps({
        "music_playback": {"sections": [{"products": [{"path": product_path}]}]},
        "diagnostics": {"path": "preview/review.ogg"},
    }))
    stem = tmp_path / "stem.ogg"
    stem.write_bytes(b"accepted stem")
    store = Store(library / "publication")
    key = store.accept("producer:music:cue:example", {
        f"{cue}/example.adaptive_manifest.json": (description, "runtime", "full"),
        f"{cue}/{product_path}": (stem, "runtime", "full"),
    }, None)
    store.publish({"producer:music:cue:example": key}, None)
    inputs = guard.PackInputs(set(), {}, [manifest], [
        guard.LibraryPackageFile("shared", logical, f'content://shared/__art/{row["path"]}', store.root / row["path"])
        for logical, row in store.selected()["files"].items()
    ])
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: inputs)
    contract, _ = guard.build_contract(tmp_path, "steamdeck")
    product = next(file for file in inputs.library_files if file.logical.endswith(product_path))
    packaged = guard.normalize_package_path(product.address)
    assert any(origin.startswith("manifest:") for origin in contract.entries[packaged].origins)

    # A phone gets the parts of a song only when something plays them: a cue of
    # the pack, or a game that names the song.
    assert packaged not in guard.build_contract(tmp_path, "android")[0].entries
    inputs.assets[f"{cue}/{product_path}"] = {"game:music_cue/example"}
    assert packaged in guard.build_contract(tmp_path, "android")[0].entries
    inputs.assets.clear()
    songs = tmp_path / "game/band/assets/data/songs.ron"
    songs.parent.mkdir(parents=True)
    songs.write_text('[(cue: "example")]')
    assert packaged in guard.build_contract(tmp_path, "android")[0].entries

    inputs.library_files.remove(product)
    with pytest.raises(guard.AssetContractError, match=f"{cue}/{product_path}"):
        guard.build_contract(tmp_path, "android")


def test_android_omits_embedded_tables_and_only_replaces_complete_visual_sets(tmp_path, monkeypatch):
    (tmp_path / guard.CONTENT_ASSET_ROOT).mkdir(parents=True)
    manifest = tmp_path / "library.json"
    manifest.write_text(json.dumps({
        "schema": "ambition.content_library.v1", "id": "shared", "version": "1",
        "asset_roots": {"authored": "art"},
    }))
    base = "sprites/full/hero_spritesheet.ron"
    pack = guard.PackInputs(set(), {base: {"game:character/hero"}}, [manifest])
    root = "__libraries/shared/"
    def publish(logical):
        path = tmp_path / "art" / logical
        path.parent.mkdir(parents=True, exist_ok=True)
        # One row of the hero is drawn from the sheet, so the sheet is loaded.
        path.write_text('( baked_clips: ["death"], )' if logical.endswith("_parts.ron") else "art")
        key = "content://shared/" + logical
        pack.library_files.append(guard.LibraryPackageFile("shared", logical, key, path))
        return key

    for tier in ("full", "half", "quarter", "potato"):
        publish(f"backgrounds/parallax_layers/{tier}/sky.png")
        for table in ("spritesheet", "parts"):
            name = f"sprites/{tier}/hero_{table}"
            source = publish(name + ".ron")
            pack.resolved_metadata.add(root + name + ".ron")
            for suffix in (".png", ".1.png") if tier == "full" else (".png",):
                publish(name + suffix)
                pack.dependencies[root + name + suffix] = {source}
    pack.assets["sprites/full/hero_spritesheet.png"] = {"game:item/icon"}
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: pack)
    # The app holds these in its binary.
    tables = {root + f"sprites/{tier}/hero_{table}.ron"
              for tier in ("full", "half", "quarter", "potato") for table in ("spritesheet", "parts")}
    _, desktop = guard.build_contract(tmp_path, "steamdeck")
    _, mobile = guard.build_contract(tmp_path, "android")
    assert desktop.keys() - mobile.keys() == tables | {
        root + "sprites/full/hero_parts.png",
        root + "sprites/full/hero_parts.1.png",
        root + "sprites/full/hero_spritesheet.1.png",
        root + "backgrounds/parallax_layers/full/sky.png",
    }

    # A prop has no owner in the pack. Its loader takes the texture scale too.
    pack.assets.clear()
    publish("sprites/full/hero_actor.ron")
    publish("sprites/full/hero_spritesheet.yaml")
    _, desktop = guard.build_contract(tmp_path, "steamdeck")
    _, prop = guard.build_contract(tmp_path, "android")
    assert desktop.keys() - prop.keys() == tables | {
        root + "sprites/full/hero_parts.png",
        root + "sprites/full/hero_parts.1.png",
        root + "sprites/full/hero_spritesheet.png",
        root + "sprites/full/hero_spritesheet.1.png",
        root + "sprites/full/hero_actor.ron",
        root + "sprites/full/hero_spritesheet.yaml",
        root + "backgrounds/parallax_layers/full/sky.png",
    }
    pack.resolved_metadata.remove(root + "sprites/half/hero_parts.ron")
    _, fallback = guard.build_contract(tmp_path, "android")
    assert desktop.keys() - fallback.keys() == tables | {
        root + "sprites/full/hero_actor.ron",
        root + "sprites/full/hero_spritesheet.yaml",
        root + "backgrounds/parallax_layers/full/sky.png",
    }


def test_demo_reports_required_media_even_when_the_finder_never_saw_it(tmp_path, monkeypatch, capsys):
    (tmp_path / guard.CONTENT_ASSET_ROOT).mkdir(parents=True)
    inputs = guard.PackInputs(set(), {}, dependencies={"absent.png": {"content://other/unrelated.ron"}})
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, profile: inputs)
    selection = tmp_path / "slice.json"
    selection.write_text(json.dumps({
        "schema": "ambition.slice.inputs.v1", "files": [], "assets": {},
        "sounds": {}, "required_sounds": {"lift.chime": "cabin"},
        "backdrops": {"backgrounds/parallax_layers/full/sky.png": "square"}, "registered_backdrops": [],
        "required_music": {"intro.adaptive_manifest.json": "entrance"},
    }))
    with pytest.raises(guard.AssetContractError) as error:
        guard.build_contract(tmp_path, "web", slice_inputs=selection)
    guard.build_contract(tmp_path, "web", policy="local", slice_inputs=selection)
    warning = capsys.readouterr().err
    for message in (str(error.value), warning):
        assert "cabin needs lift.chime" in message
        assert "square needs backgrounds/parallax_layers/half/sky.png" in message
        assert "entrance needs intro.adaptive_manifest.json" in message
        assert "absent.png" not in message


def test_slice_rejects_an_unregistered_sky_even_if_the_files_exist():
    sky = "backgrounds/parallax_layers/full/sky.png"
    tiers = [sky.replace("/full/", f"/{tier}/") for tier in ("full", "half", "quarter", "potato")]
    plan = {
        "files": tiers, "backdrops": {sky: "ship"}, "registered_backdrops": tiers[1:],
        "required_sounds": {}, "required_music": {},
    }
    with pytest.raises(guard.AssetContractError, match="ship needs a background.parallax catalog entry"):
        guard.check_slice_media(plan, "release")
    guard.check_slice_media(dict(plan, registered_backdrops=tiers), "release")
