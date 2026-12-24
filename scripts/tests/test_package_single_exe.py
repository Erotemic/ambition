"""The packager writes the bundle the game reads.

`scripts/package/package_single_exe.py` writes the asset tree after the program, and
`crates/ambition_asset_manager/src/exe_bundle.rs` reads it. Two programs in two
languages hold the one layout, so one small file holds it for both:
`crates/ambition_asset_manager/tests/data/exe_bundle_golden.hex` (the bytes as hex
text). The arm here
proves the writer makes those bytes, and the Rust arm
`the_packager_s_bundle_reads_back` proves the reader reads them. A change to
the layout on one side fails one of the two.
"""

import importlib.util
import json
import pathlib
import sys

import pytest

REPO = pathlib.Path(__file__).resolve().parents[2]
GOLDEN = REPO / "crates" / "ambition_asset_manager" / "tests" / "data" / "exe_bundle_golden.hex"

sys.path.insert(0, str(REPO / "scripts"))
_spec = importlib.util.spec_from_file_location(
    "package_single_exe_under_test", REPO / "scripts" / "package/package_single_exe.py"
)
packager = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = packager
_spec.loader.exec_module(packager)

# The same tree as the Rust arm reads. `PROGRAM\n` is the program.
GOLDEN_PROGRAM = b"PROGRAM\n"
GOLDEN_FILES = {
    "audio/music/a.txt": b"first file\n",
    "sprites/b.bin": bytes(range(7)),
    "worlds/empty.ldtk": b"",
}


def write_tree(tmp_path, program=GOLDEN_PROGRAM, files=GOLDEN_FILES):
    program_path = tmp_path / "program"
    program_path.write_bytes(program)
    sources = {}
    for index, (rel, data) in enumerate(files.items()):
        source = tmp_path / f"source_{index}"
        source.write_bytes(data)
        sources[rel] = source
    return program_path, sources


def test_the_writer_makes_the_bytes_the_game_reads(tmp_path):
    program, sources = write_tree(tmp_path)
    out = tmp_path / "out" / "game"
    packager.write_single_exe(program, sources, out)
    assert out.read_bytes() == bytes.fromhex(GOLDEN.read_text())


def test_the_bundle_reads_back_as_the_tree_that_went_in(tmp_path):
    program, sources = write_tree(tmp_path)
    out = tmp_path / "game"
    entries = packager.write_single_exe(program, sources, out)
    payload_start, index = packager.read_index(out)
    assert payload_start == len(GOLDEN_PROGRAM)
    assert index == entries
    data = out.read_bytes()
    assert data[:payload_start] == GOLDEN_PROGRAM
    for rel, (offset, length) in index.items():
        assert data[payload_start + offset : payload_start + offset + length] == GOLDEN_FILES[rel]
    packager.verify_bundle(out, program, sources)


def test_the_file_keeps_the_mode_of_the_program(tmp_path):
    program, sources = write_tree(tmp_path)
    program.chmod(0o755)
    out = tmp_path / "game"
    packager.write_single_exe(program, sources, out)
    assert out.stat().st_mode & 0o777 == 0o755


def test_a_changed_asset_fails_the_read_back(tmp_path):
    program, sources = write_tree(tmp_path)
    out = tmp_path / "game"
    packager.write_single_exe(program, sources, out)
    # The same length, so only the bytes can tell.
    sources["sprites/b.bin"].write_bytes(bytes(range(1, 8)))
    with pytest.raises(SystemExit) as refused:
        packager.verify_bundle(out, program, sources)
    assert refused.value.code == 1


def test_a_program_that_carries_a_bundle_is_not_packaged_again(tmp_path):
    program, sources = write_tree(tmp_path)
    once = tmp_path / "once"
    packager.write_single_exe(program, sources, once)
    with pytest.raises(SystemExit) as refused:
        packager.write_single_exe(once, sources, tmp_path / "twice")
    assert refused.value.code == 1
    assert not (tmp_path / "twice").exists()


def test_a_plain_program_has_no_footer(tmp_path):
    program, _ = write_tree(tmp_path)
    assert packager.read_footer(program) is None


def a_target_a_prop_row_asks_the_pack_for():
    rows = packager.measure_pack_reachability.read_prop_rows()
    targets = packager.measure_pack_reachability.opted_in_targets(rows)
    assert targets, "no prop row asks for the pack, so the reach rule has nothing to keep"
    return sorted(targets)[0]


def test_the_full_bundle_uses_published_tiers_and_scoped_pack_pages(tmp_path, monkeypatch):
    from lib.art_publication import Store

    guard = packager.package_asset_guard
    pack = tmp_path / guard.CONTENT_ASSET_ROOT
    (pack / "sprites_0_5x").mkdir(parents=True)
    authored = pack / "sprites_0_5x/a_named_prop.png"
    authored.write_bytes(b"authored prop")

    library = tmp_path / "library"
    library.mkdir()
    manifest = library / "library.json"
    manifest.write_text(json.dumps({
        "schema": "ambition.content_library.v1",
        "id": "shared",
        "version": "1",
        "asset_roots": {"generated": "runtime", "half": "runtime-half"},
        "publication": "publication",
    }))
    loose_half = library / "runtime-half/small.png"
    loose_half.parent.mkdir()
    loose_half.write_bytes(b"loose half")
    store = Store(library / "publication")
    target = a_target_a_prop_row_asks_the_pack_for()
    catalog = tmp_path / "ultrapack.json"
    catalog.write_text(json.dumps({
        "pages": ["ultrapack_0.png", "ultrapack_1.png", "ultrapack_2.png"],
        "targets": {target: {"idle": [{"page": 2}]}},
    }))
    products = {
        "sprites/full/hero.png": (authored, "runtime", "full"),
        "sprites/half/hero.png": (authored, "runtime", "half"),
        "sprite_packs/full/ultrapack.json": (catalog, "runtime", "full"),
        "sprite_packs/full/ultrapack_0.png": (authored, "runtime", "full"),
        "sprite_packs/full/ultrapack_1.png": (authored, "runtime", "full"),
        "sprite_packs/full/ultrapack_2.png": (authored, "runtime", "full"),
    }
    bundle = store.accept("fixture", products, None)
    store.publish({"fixture": bundle}, None)
    selected = store.selected()["files"]
    files = [guard.LibraryPackageFile(
        "shared", name, f'content://shared/__art/{row["path"]}', store.root / row["path"],
    ) for name, row in selected.items()]
    files.append(guard.LibraryPackageFile("shared", "small.png", "content://shared/small.png", loose_half))
    monkeypatch.setattr(guard, "read_pack_inputs", lambda *_, **_options: guard.PackInputs(set(), {}, [manifest], files))
    monkeypatch.setattr(packager, "REPO", tmp_path)

    expected = {
        authored.relative_to(pack).as_posix(),
        *(f'__libraries/shared/__art/{selected[name]["path"]}' for name in (
            "sprites/full/hero.png", "sprite_packs/full/ultrapack.json",
            "sprite_packs/full/ultrapack_0.png", "sprite_packs/full/ultrapack_2.png",
        )),
    }
    hashed = []
    sha256_path = guard.sha256_path
    monkeypatch.setattr(guard, "sha256_path", lambda path: hashed.append(path) or sha256_path(path))
    assert set(packager.collect_assets("full")) == expected
    assert loose_half not in hashed
    assert store.root / selected["sprites/half/hero.png"]["path"] not in hashed
    assert len(packager.collect_assets("all")) == len(files) + 1


TRACE = """\
7 openat(AT_FDCWD, "/out/game", O_RDONLY|O_CLOEXEC) = 3
7 openat(AT_FDCWD, "/out/game", O_RDONLY|O_CLOEXEC) = 4
8 openat(AT_FDCWD, "/repo/engine/assets/sprites/robot.png", O_RDONLY|O_CLOEXEC) = 5
8 openat(AT_FDCWD, "/repo/content/assets/worlds/sandbox.ldtk", O_RDONLY) = 6
8 openat(AT_FDCWD, "/repo/engine/assets/sprites/absent.png", O_RDONLY) = -1 ENOENT (No such file or directory)
9 openat(AT_FDCWD, "/somewhere/else/assets/fonts/a.ttf", O_RDONLY) = 7
9 openat(AT_FDCWD, "/usr/lib/x86_64-linux-gnu/libasound.so.2", O_RDONLY|O_CLOEXEC) = 8
9 openat(AT_FDCWD, "/home/player/data/ambition/save.ron", O_WRONLY|O_CREAT, 0666) = 9
"""


def test_the_trace_names_each_asset_the_program_opened_outside_itself():
    own_reads, outside = packager.opens_in_trace(TRACE, "/out/game", ("/repo/engine/assets", "/repo/content/assets"))
    assert own_reads == 2
    # The file that was absent opened nothing. A system library and a save
    # are not assets.
    assert outside == [
        "/repo/content/assets/worlds/sandbox.ldtk",
        "/repo/engine/assets/sprites/robot.png",
        "/somewhere/else/assets/fonts/a.ttf",
    ]


def test_a_program_that_reads_only_itself_has_a_clean_trace():
    clean = "\n".join(line for line in TRACE.splitlines() if "/assets/" not in line)
    assert packager.opens_in_trace(clean, "/out/game", ("/repo/engine/assets",)) == (2, [])
