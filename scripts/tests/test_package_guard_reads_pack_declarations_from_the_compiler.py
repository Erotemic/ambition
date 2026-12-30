"""The package guard asks the content compiler what the content pack needs.

`package_asset_guard.py` finds the declarations of most manifests with a
pattern match over runtime field names. For a file the content pack lists, that
is a second reader of a typed file, and it read `music_cues.ron` wrongly: a
section's `path:` is relative to its cue's `asset_root`, the pattern took it as
a package path, and every package build refused six files that were present. It
also could not see a music track whose file path comes from its id.

So a pack file is not pattern-matched. Its declarations are the lines of
`ambition_content --package-inputs`. These tests stand a script in for that
binary (`AMBITION_CONTENT_BIN`) and check what the guard does with its answer;
`package_inputs_are_the_paths_the_schemas_resolved` in
`crates/ambition_content_cli/tests/` holds the binary to the same lines.
"""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts"))

from scripts.package import package_asset_guard as guard  # noqa: E402

PRESENT = "audio/music/generated/siege/adaptive/loop/loop.full.ogg"
ABSENT = "audio/music/generated/unrendered/full.ogg"


@pytest.fixture
def repo(tmp_path, monkeypatch):
    """A two-root tree whose pack lists one cue file, and a compiler that
    answers for it."""
    actors = tmp_path / guard.CONTENT_ASSET_ROOT
    content = tmp_path / guard.CONTENT_ASSET_ROOT
    (actors / PRESENT).parent.mkdir(parents=True)
    (actors / PRESENT).write_bytes(b"ogg")
    (content / "audio").mkdir(parents=True, exist_ok=True)
    (content / "pack.ron").write_text('(sources: [(path: "audio/cues.ron", schema: "music_cue_catalog")])\n')
    # The field the pattern match misread: relative to `asset_root`.
    (content / "audio" / "cues.ron").write_text(
        '(asset_root: "audio/music/generated/siege", path: "adaptive/loop/loop.full.ogg")\n'
    )
    answer = tmp_path / "answer.txt"
    compiler = tmp_path / "compiler.py"
    compiler.write_text(f"import sys\nsys.stdout.write(open({str(answer)!r}).read())\n")
    monkeypatch.setenv(guard.CONTENT_COMPILER_ENV, f"{sys.executable} {compiler}")

    def answer_with(*assets: str) -> Path:
        lines = ["source\taudio/cues.ron"] + [f"asset\t{path}\tsiege:music_cue/x" for path in assets]
        answer.write_text("\n".join(lines) + "\n")
        return tmp_path

    return answer_with


def test_a_pack_file_is_read_by_the_compiler_and_not_by_the_pattern(repo):
    contract, _ = guard.build_contract(repo(PRESENT), "android")
    assert "adaptive/loop/loop.full.ogg" not in contract.entries
    assert "pack-asset:siege:music_cue/x" in contract.entries[PRESENT].origins
    assert guard.PACK_SOURCE_ORIGIN in contract.entries["audio/cues.ron"].origins


def test_an_absent_pack_asset_is_reported_and_refused_only_when_strict(repo, capsys):
    tree = repo(PRESENT, ABSENT)
    contract, _ = guard.build_contract(tree, "android")
    assert ABSENT not in contract.entries
    assert ABSENT in capsys.readouterr().err
    with pytest.raises(guard.AssetContractError, match="unrendered"):
        guard.build_contract(tree, "android", strict_pack_assets=True)


def test_a_pack_the_compiler_refuses_stops_the_package(repo, monkeypatch):
    tree = repo(PRESENT)
    monkeypatch.setenv(guard.CONTENT_COMPILER_ENV, f"{sys.executable} -c 'raise SystemExit(1)'")
    with pytest.raises(guard.AssetContractError, match="refused"):
        guard.build_contract(tree, "android")


def test_schema_owned_metadata_uses_the_compilers_resolved_dependencies(repo):
    tree = repo(PRESENT)
    root = tree / guard.CONTENT_ASSET_ROOT
    description = "audio/music/generated/siege/description.json"
    (root / description).write_text('{"path": "adaptive/loop/loop.full.ogg"}')
    answer = tree / "answer.txt"
    with answer.open("a") as stream:
        stream.write(f"metadata\t{description}\nasset\t{description}\tsiege:music_cue/x\n")
    contract, _ = guard.build_contract(tree, "android", strict_pack_assets=True)
    assert description in contract.entries
    assert PRESENT in contract.entries
    assert "adaptive/loop/loop.full.ogg" not in contract.entries


def test_a_missing_metadata_dependency_refuses_a_package_without_strict_mode(repo):
    tree = repo(PRESENT)
    with (tree / "answer.txt").open("a") as stream:
        stream.write("dependency\tsprites/full/page1.png\tcontent://shared/sprites/full/body_spritesheet.ron\n")
    with pytest.raises(guard.AssetContractError, match="sprites/full/page1.png"):
        guard.build_contract(tree, "android")


def test_a_sheet_that_the_parts_replace_is_left_out(tmp_path):
    def source(logical: str, text: str = ""):
        path = tmp_path / logical.replace("/", "_")
        path.write_text(text)
        return guard.SourceFile(path=logical, source=path, root_name="r", sha256=None, size=1, logical_path=logical)

    root = "__libraries/shared/sprites"
    tables = {
        "drawn": "( baked_clips: [], )",
        "mixed": '( baked_clips: ["death"], )',
        "costly": "( realize: Baked, )",
        "a_prop": "( )",
        "prize_car": "( baked_clips: [], )",
    }
    files = {}
    for tier in ("full", "half"):
        for target, table in tables.items():
            files[f"{root}/{tier}/{target}_parts.ron"] = table
            files[f"{root}/{tier}/{target}_spritesheet.png"] = ""
            files[f"{root}/{tier}/{target}_spritesheet.1.png"] = ""
    # This tier publishes no parts, so the sheet draws it.
    files[f"{root}/quarter/drawn_spritesheet.png"] = ""
    files = {path: source(path, text) for path, text in files.items()}

    asked = {f"{root}/half/drawn_spritesheet.png": {"metadata:content://its_own_table"},
             f"{root}/full/drawn_spritesheet.png": {"metadata:content://its_own_table", "game:item/icon"}}
    kept = {f"{root}/full/drawn_spritesheet.png"}
    # The boss loader asks for the sheet of its character even at half size.
    data = tmp_path / "game/example/assets/data"
    data.mkdir(parents=True)
    (data / "boss_sheets.ron").write_text('{"winner": (parts: Some("car")), "a_prop": ()}')
    pack = guard.PackInputs(sources=set(), assets={
        "sprites/full/prize_car_spritesheet.ron": {"game:character/car"},
    })
    whole = guard.sheets_loaded_by_target(tmp_path, pack)
    assert guard.sheets_drawn_from_parts(files, asked, whole) == {
        f"{root}/{tier}/drawn_spritesheet{page}.png" for tier in ("full", "half") for page in ("", ".1")
    } - kept
