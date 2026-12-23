"""Exercise synchronization with real accepted bundles and local rsync."""
from pathlib import Path
import shutil
import sys

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/regen"))
from sync_assets import Destination, Store, export_file, families_for, held_bundles, import_file, record_shared, rsync_paths, snapshot

pytestmark = pytest.mark.skipif(not shutil.which("rsync"), reason="rsync required")


@pytest.fixture
def stores(tmp_path):
    return Store(tmp_path / "source"), Store(tmp_path / "destination")


def accept(store, unit, tmp_path, logical, content, **kwargs):
    file = tmp_path / "input"
    file.write_bytes(content)
    return store.accept(unit, {logical: (file, "runtime", "full")}, {"inputs": []}, **kwargs)


def publish(store, units):
    return store.publish(units, store.selected())


def receive(source, target, plan):
    """Fetch the manifests the destination lacks, as the CLI does over rsync."""
    keys = [key for key in plan["units"].values() if not (target.root / "bundles" / key / "manifest.json").is_file()]
    incoming = target.incoming_manifests(keys)
    rsync_paths(str(source.root), incoming["stage"], incoming["paths"])


def sync(source, dest, names=(), objects_only=False, mirror=False, **choices):
    plan = snapshot(source, families_for(names))
    target = Destination(dest)
    with target.session(False):
        receive(source, target, plan)
        prepared = target.prepare(plan, objects_only=objects_only, mirror=mirror, **choices)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"])
        result = target.install()
    if not objects_only:
        record_shared(source, plan["units"])
    return prepared, result


def test_initial_repeat_and_shared_objects(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"same pixels")
    b = accept(source, "target:b", tmp_path, "sprites/full/b.png", b"same pixels")
    publish(source, {"target:a": a, "target:b": b})
    first, _ = sync(source, dest)
    assert len(first["paths"]) == 1
    assert first["paths"][0].startswith("objects/")
    assert dest.selected() == source.selected()
    assert not dest.audit()
    assert dest.paths()["sprites/full/a.png"].is_symlink()
    assert dest.paths()["sprites/full/a.png"].resolve() == dest.paths()["sprites/full/b.png"].resolve()
    assert not [path for path in (dest.root / ".sync-incoming").rglob("*")]
    repeat, _ = sync(source, dest)
    assert repeat["paths"] == []
    assert repeat["replaced"] == 0
    c = accept(source, "target:c", tmp_path, "sprites/full/c.png", b"same pixels")
    publish(source, {"target:c": c})
    newer, _ = sync(source, dest)
    assert newer["paths"] == []
    assert dest.selected() == source.selected()
    assert not dest.audit()


def test_selective_and_restore(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.json", b"new")
    publish(source, {"target:a": a})
    b = accept(dest, "target:b", tmp_path, "sprites/full/b.png", b"local")
    music = accept(dest, "producer:music:cue", tmp_path, "audio/music/track.ogg", b"local audio")
    old = publish(dest, {"target:b": b, "producer:music:cue": music})
    _, result = sync(source, dest, ("sprites",), mirror=True)
    assert dest.selected()["bundles"] == {"target:a": a, "producer:music:cue": music}
    assert dest.bundle(b)["unit"] == "target:b"
    assert not dest.integrity(b)
    assert result["backup"] == old["generation"]
    target = Destination(dest)
    with target.session(False):
        target.restore(result["backup"])
    assert dest.selected() == old
    assert not dest.integrity(a)
    _, _ = sync(source, dest, objects_only=True)
    assert dest.selected() == old


def test_a_sync_keeps_what_only_the_destination_has(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.json", b"theirs")
    publish(source, {"target:a": a})
    b = accept(dest, "target:b", tmp_path, "sprites/full/b.json", b"local")
    publish(dest, {"target:b": b})
    prepared, _ = sync(source, dest)
    assert dest.selected()["bundles"] == {"target:a": a, "target:b": b}
    assert (prepared["added"], prepared["removed"], prepared["local_only"]) == (1, 0, 1)


def test_a_sync_updates_from_the_source_but_not_over_a_newer_local_build(stores, tmp_path):
    source, dest = stores
    build = lambda store, name, content: accept(store, f"target:{name}", tmp_path, f"sprites/full/{name}.json", content)
    first = {f"target:{name}": build(source, name, b"1") for name in "ab"}
    publish(source, first)
    sync(source, dest)
    local, theirs = build(dest, "a", b"local 2"), build(source, "b", b"their 2")
    publish(dest, {"target:a": local})
    publish(source, {"target:b": theirs})
    prepared, _ = sync(source, dest)
    assert dest.selected()["bundles"] == {"target:a": local, "target:b": theirs}
    assert prepared["kept"] == ["target:a"]
    # The other direction delivers the local build, and then changes nothing.
    sync(dest, source)
    assert source.selected() == dest.selected()
    # A build that was sent is known too: a rebuild of it survives a pull.
    again = build(dest, "a", b"local 3")
    publish(dest, {"target:a": again})
    sync(source, dest)
    assert dest.selected()["bundles"]["target:a"] == again
    # Changed on both sides: a conflict, on each sync until one is chosen.
    both = build(source, "a", b"their 3")
    publish(source, {"target:a": both})
    for _ in range(2):
        prepared, _ = sync(source, dest)
        assert dest.selected()["bundles"]["target:a"] == again
        assert [row["unit"] for row in prepared["conflicts"]] == ["target:a"]
    prepared, _ = sync(source, dest, take=["target:a"])
    assert dest.selected()["bundles"]["target:a"] == both
    assert prepared["conflicts"] == []


def versions(store, tmp_path, *contents):
    """Bundles of one unit, in the store but not selected."""
    return [accept(store, "target:a", tmp_path, "sprites/full/a.json", content) for content in contents]


def test_a_third_store_does_not_put_back_an_old_bundle(stores, tmp_path):
    """A store that this one never met can still select an older bundle."""
    source, dest = stores
    third = Store(tmp_path / "third")
    publish(third, {"target:a": versions(third, tmp_path, b"1")[0]})
    first, second = versions(source, tmp_path, b"1", b"2")
    publish(source, {"target:a": second})
    sync(source, dest)
    prepared, _ = sync(third, dest)
    assert dest.selected()["bundles"] == {"target:a": second}
    assert [(row["here"], row["there"]) for row in prepared["conflicts"]] == [(second, first)]
    # The answer is remembered here, and it reaches the third store.
    prepared, _ = sync(third, dest, keep=["target:*"])
    assert (prepared["conflicts"], prepared["kept"]) == ([], ["target:a"])
    prepared, _ = sync(third, dest)
    assert (prepared["conflicts"], prepared["kept"]) == ([], ["target:a"])
    prepared, _ = sync(dest, third)
    assert prepared["conflicts"] == []
    assert third.selected()["bundles"] == {"target:a": second}


def test_the_history_of_a_bundle_travels_with_it(stores, tmp_path):
    """The destination learns the older bundles, so they are not conflicts."""
    source, dest = stores
    third = Store(tmp_path / "third")
    first, second = versions(source, tmp_path, b"1", b"2")
    publish(source, {"target:a": first})
    sync(source, third)
    publish(source, {"target:a": second})
    sync(source, dest)
    prepared, _ = sync(third, dest)
    assert (prepared["conflicts"], prepared["kept"]) == ([], ["target:a"])
    assert dest.selected()["bundles"] == {"target:a": second}


def test_a_unit_cannot_be_taken_and_kept(stores, tmp_path):
    source, dest = stores
    publish(source, {"target:a": versions(source, tmp_path, b"1")[0]})
    publish(dest, {"target:a": versions(dest, tmp_path, b"2")[0]})
    with pytest.raises(ValueError, match="both name target:a"):
        sync(source, dest, take=["target:a"], keep=["target:*"])


def test_a_path_does_not_move_from_a_unit_in_conflict(stores, tmp_path):
    source, dest = stores
    mine = versions(dest, tmp_path, b"mine")[0]
    publish(dest, {"target:a": mine})
    theirs = accept(source, "target:a", tmp_path, "sprites/full/other.json", b"theirs")
    moved = accept(source, "target:b", tmp_path, "sprites/full/a.json", b"moved")
    publish(source, {"target:a": theirs, "target:b": moved})
    prepared, _ = sync(source, dest)
    assert dest.selected()["bundles"] == {"target:a": mine}
    assert prepared["held"] == ["target:b"]
    sync(source, dest, take=["target:a"])
    assert dest.selected()["bundles"] == {"target:a": theirs, "target:b": moved}


def test_a_path_that_moved_to_another_unit_leaves_its_old_one(stores, tmp_path):
    source, dest = stores
    old = accept(dest, "target:old", tmp_path, "sprites/full/a.json", b"old")
    publish(dest, {"target:old": old})
    new = accept(source, "target:new", tmp_path, "sprites/full/a.json", b"new")
    publish(source, {"target:new": new})
    prepared, _ = sync(source, dest)
    assert dest.selected()["bundles"] == {"target:new": new}
    assert prepared["removed_examples"] == ["target:old"]


def test_a_product_of_a_kept_unit_is_held_back(stores, tmp_path):
    source, dest = stores
    logical = "sprites/full/a.json"
    publish(source, {"target:a": accept(source, "target:a", tmp_path, logical, b"1")})
    sync(source, dest)
    local = accept(dest, "target:a", tmp_path, logical, b"local 2")
    publish(dest, {"target:a": local})
    derived = accept(source, "target:derived", tmp_path, "sprites/full/derived.json", b"from 1",
                     member_parents={logical: source.selected()["files"][logical]["sha256"]})
    publish(source, {"target:derived": derived})
    prepared, _ = sync(source, dest)
    assert dest.selected()["bundles"] == {"target:a": local}
    assert prepared["held"] == ["target:derived"]


def test_dry_run_and_interrupted_retry(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"pixels")
    b = accept(source, "target:b", tmp_path, "sprites/full/b.json", b"metadata")
    publish(source, {"target:a": a, "target:b": b})
    plan = snapshot(source, set())
    target = Destination(dest)
    with target.session(True):
        receive(source, target, plan)
        prepared = target.prepare(plan)
    assert not dest.root.exists()
    old = accept(dest, "target:old", tmp_path, "sprites/full/old.png", b"old")
    selected = publish(dest, {"target:old": old})
    with target.session(False):
        receive(source, target, plan)
        prepared = target.prepare(plan)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"][:1])
        # Incomplete transfer: do not try to publish, leave staging intact.
    assert dest.selected() == selected
    assert (Path(prepared["stage"]) / prepared["paths"][0]).is_file()
    sync(source, dest)
    assert dest.selected()["bundles"] == {"target:a": a, "target:b": b, "target:old": old}
    assert not dest.audit()


def test_bad_transfer_and_concurrent_publish_keep_selection(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.json", b"new")
    publish(source, {"target:a": a})
    target = Destination(dest)
    with target.session(False):
        plan = snapshot(source, set())
        receive(source, target, plan)
        prepared = target.prepare(plan)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"])
        (Path(prepared["stage"]) / prepared["paths"][0]).write_bytes(b"bad")
        with pytest.raises(ValueError, match="integrity"):
            target.install()
    assert dest.selected()["generation"] is None
    with target.session(False):
        plan = snapshot(source, set())
        receive(source, target, plan)
        prepared = target.prepare(plan)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"])
        b = accept(dest, "target:b", tmp_path, "sprites/full/b.png", b"local")
        latest = publish(dest, {"target:b": b})
        with pytest.raises(ValueError, match="Publication changed"):
            target.install()
    assert dest.selected() == latest
    assert not dest.integrity(a)
    retry, _ = sync(source, dest)
    assert retry["paths"] == []
    assert dest.selected()["bundles"] == {"target:a": a, "target:b": b}


def test_selected_parent_closure_and_legacy_regular_png(stores, tmp_path):
    source, dest = stores
    a = accept(source, "theme:art", tmp_path, "backgrounds/art.png", b"pixels")
    b = accept(source, "target:a", tmp_path, "sprites/full/a.json", b"metadata", parents={"theme:art": a})
    publish(source, {"theme:art": a, "target:a": b})
    # Historical bundles may contain regular PNGs instead of object links.
    path = source.paths()["backgrounds/art.png"]
    bytes_ = path.read_bytes()
    path.unlink()
    path.write_bytes(bytes_)
    prepared, _ = sync(source, dest, ("sprites",))
    assert len(prepared["paths"]) == 2
    assert dest.selected() == source.selected()
    assert not dest.audit()


def test_repair_missing_member_and_object(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"pixels")
    b = accept(source, "target:b", tmp_path, "sprites/full/b.json", b"metadata")
    publish(source, {"target:a": a, "target:b": b})
    sync(source, dest)
    dest.paths()["sprites/full/a.png"].resolve().unlink()
    dest.paths()["sprites/full/b.json"].unlink()
    sync(source, dest)
    assert not dest.audit()


def test_rebuild_bundle_directories_that_lost_their_manifest(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"pixels")
    b = accept(source, "target:b", tmp_path, "sprites/full/b.json", b"metadata")
    publish(source, {"target:a": a, "target:b": b})
    sync(source, dest)
    # One directory emptied outright, one left with a stale member but no manifest.
    shutil.rmtree(dest.root / "bundles" / a)
    (dest.root / "bundles" / a).mkdir()
    (dest.root / "bundles" / b / "manifest.json").unlink()
    dest.paths()["sprites/full/b.json"].write_bytes(b"stale!!!")
    sync(source, dest)
    assert dest.selected() == source.selected()
    assert not dest.audit()
    assert dest.paths()["sprites/full/b.json"].read_bytes() == b"metadata"


def test_source_without_manifest_is_named(stores, tmp_path):
    source, _ = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.json", b"metadata")
    publish(source, {"target:a": a})
    (source.root / "bundles" / a / "manifest.json").unlink()
    with pytest.raises(ValueError, match="target:a.*no manifest"):
        snapshot(source, set())


def test_mirrored_destination_is_not_overwritten(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"pixels")
    publish(source, {"target:a": a})
    dest.root.symlink_to(source.root, target_is_directory=True)
    with pytest.raises(ValueError, match="real destination directory"):
        sync(source, dest)
    assert not (source.root / ".sync.lock").exists()


def test_real_bundle_roles_tiers_and_background_variants(stores, tmp_path):
    source, dest = stores
    file = tmp_path / "payload"
    file.write_bytes(b"payload")
    scenery = source.accept("theme:art", {
        "backgrounds/art/full/sky.png": (file, "runtime", "full"),
        "backgrounds/art/half/sky.png": (file, "runtime", "half"),
        "review/provenance/sky.json": (file, "review", "full"),
    }, {})
    publish(source, {"theme:art": scenery})
    variant = source.accept("producer:variants:quarter:sky", {
        "backgrounds/art/quarter/sky.png": (file, "runtime", "quarter"),
    }, {}, member_parents={"backgrounds/art/full/sky.png": source.selected()["files"]["backgrounds/art/full/sky.png"]["sha256"]})
    atlas = source.accept("atlas:full", {
        "sprite_packs/full/ultrapack.json": (file, "runtime", "full"),
        "state/atlas_full.json": (file, "state", "full"),
    }, {})
    publish(source, {"producer:variants:quarter:sky": variant, "atlas:full": atlas})
    prepared, _ = sync(source, dest, ("backgrounds",))
    assert prepared["bundles"] == 2
    assert set(dest.selected()["bundles"]) == {"theme:art", "producer:variants:quarter:sky"}
    assert not dest.audit()
    sync(source, dest)
    assert dest.selected() == source.selected()
    state = dest.bundle(atlas)["files"]["state/atlas_full.json"]
    assert (dest.root / "bundles" / atlas / state["path"]).read_bytes() == b"payload"
    assert not dest.audit()


def test_source_selection_can_advance_after_snapshot(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"first")
    captured = publish(source, {"target:a": a})
    plan = snapshot(source, set())
    new = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"new")
    publish(source, {"target:a": new})
    target = Destination(dest)
    with target.session(False):
        receive(source, target, plan)
        prepared = target.prepare(plan)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"])
        target.install()
    assert dest.selected() == captured
    assert not dest.audit()


def test_stale_member_dependency_refuses_cut(stores, tmp_path):
    source, dest = stores
    logical = "backgrounds/parallax_layers/full/sky.png"
    a = accept(source, "theme:sky", tmp_path, logical, b"first")
    publish(source, {"theme:sky": a})
    b = accept(source, "producer:variants:half:sky", tmp_path, "backgrounds/parallax_layers/half/sky.png", b"half",
               member_parents={logical: source.selected()["files"][logical]["sha256"]})
    publish(source, {"producer:variants:half:sky": b})
    # An existing stale variant can remain selected by the publisher. A new
    # destination must not bypass Store.publish's member dependency check.
    a2 = accept(source, "theme:sky", tmp_path, logical, b"new")
    publish(source, {"theme:sky": a2})
    assert source.selected()["stale"]
    old = accept(dest, "target:old", tmp_path, "sprites/full/old.png", b"old")
    selected = publish(dest, {"target:old": old})
    with pytest.raises(ValueError, match="Cannot select"):
        sync(source, dest)
    assert dest.selected() == selected
    assert not dest.integrity(a2)
    assert not dest.integrity(b)


def test_cli_both_directions_over_rsync_remote_shell(tmp_path, monkeypatch):
    """Real rsync server protocol with a local ssh stand-in, no live host."""
    import hashlib
    import json
    import os
    import subprocess

    def checkout(name):
        repo = tmp_path / name
        for relative in ("scripts/sync_assets.sh", "scripts/regen/sync_assets.py", "scripts/content_status.py",
                         "scripts/lib/art_publication.py", "scripts/lib/content_libraries.py",
                         "tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/__init__.py",
                         "tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/publication_store.py"):
            path = repo / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / relative, path)
        library = repo / "game/ambition_content_library"
        library.mkdir(parents=True)
        (library / "library.json").write_text(json.dumps({
            "schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
            "publication": "generated/art_publication", "asset_roots": {"generated": "generated/runtime/full"},
            "producers": {"sprites": {"roots": ["sprites"]}},
        }))
        return repo, Store(library / "generated/art_publication")

    local, dest = checkout("local checkout")
    remote, source = checkout("remote checkout")
    (local / "recipe.txt").write_text("edited locally")
    original = tmp_path / "original"
    original.write_bytes(b"image")
    a = source.accept("target:a", {"sprites/full/a.png": (original, "runtime", "full")},
                      {"inputs": [{"path": "recipe.txt", "sha256": hashlib.sha256(b"remote input").hexdigest()}]})
    publish(source, {"target:a": a})
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    ssh = bin_dir / "ssh"
    ssh.write_text("#!/usr/bin/env python3\n"
                   "import os, sys\n"
                   "args = sys.argv[1:]\n"
                   "while args and args[0] in ('-T', '--'): args.pop(0)\n"
                   "assert args.pop(0) == 'peer', args\n"
                   "os.execv('/bin/sh', ['sh', '-c', ' '.join(args)])\n")
    ssh.chmod(0o755)
    monkeypatch.setenv("PATH", str(bin_dir) + os.pathsep + os.environ["PATH"])
    monkeypatch.setenv("RSYNC_RSH", str(ssh))

    def run(*args):
        proc = subprocess.run([str(local / "scripts/sync_assets.sh"), *args, "--remote-root", str(remote)],
                              cwd=tmp_path, capture_output=True, text=True)
        assert proc.returncode == 0, proc.stdout + proc.stderr
        return proc.stdout + proc.stderr

    assert "Dry run" in run("--from", "peer", "--dry-run")
    assert not dest.root.exists()
    assert "stale" in run("--from", "peer")
    assert dest.selected() == source.selected()
    repeated = run("--from", "peer")
    assert "0 payloads to transfer" in repeated and "(0 new manifests)" in repeated
    b = accept(dest, "target:b", tmp_path, "sprites/full/b.json", b"metadata")
    publish(dest, {"target:b": b})
    run("--to", "peer")
    assert source.selected() == dest.selected()
    publish(source, {"target:b": accept(source, "target:b", tmp_path, "sprites/full/b.json", b"remote edit")})
    publish(dest, {"target:b": accept(dest, "target:b", tmp_path, "sprites/full/b.json", b"local edit")})
    planned = run("--from", "peer", "--dry-run")
    assert "CONFLICTS: 1 units" in planned and "  target:b  here " in planned
    run("--from", "peer", "--take", "target:b")
    assert source.selected() == dest.selected()
    assert not source.audit()
    assert (local / "recipe.txt").read_text() == "edited locally"
    assert not (remote / "recipe.txt").exists()


def test_authored_collision_rejected_without_overwriting(stores, tmp_path):
    from lib.content_libraries import Library
    source, dest = stores
    logical = "sprites/full/a.json"
    a = accept(source, "target:a", tmp_path, logical, b"incoming")
    publish(source, {"target:a": a})
    library = Library(tmp_path / "library.json", {"asset_roots": {"authored": "authored/runtime"}})
    authored = tmp_path / "authored/runtime" / logical
    authored.parent.mkdir(parents=True)
    authored.write_bytes(b"local authored file")
    target = Destination(dest, library)
    plan = snapshot(source, set())
    with target.session(True), pytest.raises(ValueError, match="collides with local authored"):
        receive(source, target, plan)
        target.prepare(plan)
    assert not dest.root.exists()
    with target.session(False):
        receive(source, target, plan)
        prepared = target.prepare(plan, objects_only=True)
        rsync_paths(str(source.root), prepared["stage"], prepared["paths"])
        target.install()
    assert not dest.integrity(a)
    assert dest.selected()["generation"] is None
    assert authored.read_bytes() == b"local authored file"


def test_an_export_carries_the_selection_in_one_file(stores, tmp_path):
    source, dest = stores
    a = accept(source, "target:a", tmp_path, "sprites/full/a.png", b"same pixels")
    b = accept(source, "target:b", tmp_path, "sprites/full/b.png", b"same pixels")
    file = tmp_path / "input"
    member = source.accept("target:c", {"sprites/full/c_parts.ron": (file, "member", "full")}, {"inputs": []})
    publish(source, {"target:a": a, "target:b": b, "target:c": member})
    path = tmp_path / "art.tar.gz"
    assert export_file(source, path)[1] == 2, "the shared picture once, and the member table"
    assert import_file(Destination(dest), path, dry_run=True) is None
    assert not dest.root.exists()
    import_file(Destination(dest), path)
    assert dest.selected() == source.selected()
    assert not dest.audit()
    # A second file holds only what the inventory lacks.
    d = accept(source, "target:d", tmp_path, "sprites/full/d.json", b"new")
    publish(source, {"target:d": d})
    assert export_file(source, path, have=held_bundles(dest))[1] == 1
    with pytest.raises(ValueError, match="lacks 2 payloads"):
        import_file(Destination(Store(tmp_path / "third")), path)
    import_file(Destination(dest), path)
    assert dest.selected() == source.selected()
    path.write_bytes(path.read_bytes()[:-200])
    with pytest.raises(ValueError):
        import_file(Destination(Store(tmp_path / "fourth")), path)
