"""The task packet (`scripts/lib/task_packet.py`) matches words, not substrings,
and finds a task's owner, content, docs and tests in the tracked tree."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO = Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip())
sys.path.insert(0, str(REPO / "scripts" / "lib"))

import task_packet as tp  # noqa: E402


def concept(word: str) -> list[tuple[str, set[str]]]:
    return tp.concepts(word)


def test_a_source_matches_a_word_by_its_inflections_and_not_a_longer_word_that_contains_it(tmp_path):
    """Through the source search itself, not only the word rule it applies."""
    texts = {"blocked.rs": "let blocked = 1;", "unlocked.rs": "fn unlocked() {}", "keyboard.rs": "struct Keyboard;",
             "door.rs": "struct DoorLocked;", "locks.ron": "(locks: [])", "key.md": "the key turns"}
    sources = tmp_path / "crates" / "c" / "src"
    sources.mkdir(parents=True)
    for name, text in texts.items():
        (sources / name).write_text(text)
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "add", "crates/c/src/door.rs", "crates/c/src/blocked.rs"], check=True)
    hits = tp.grep_hits(tmp_path, tp.concepts("locked key"))
    found = {Path(path).name: sorted(words) for path, words in hits.items()}
    assert found == {"door.rs": ["locked"], "locks.ron": ["locked"], "key.md": ["key"]}, found


def test_identifier_and_path_parts_split_on_case_and_separators():
    assert tp.parts("DoorLockVisuals") == ["door", "lock", "visuals"]
    assert tp.parts("assets/data/door_locks.ron") == ["assets", "data", "door", "locks", "ron"]


def test_common_words_are_not_searched():
    assert [name for name, _ in tp.concepts("make the door locked until a key")] == ["door", "locked", "key"]


def test_a_door_lock_task_finds_its_owner_content_docs_and_tests():
    packet = tp.build(REPO, "door locked until a key")
    owner_files = [path for owner in packet["owners"] for path, _ in owner["files"]]
    assert any("door_lock" in path for path in owner_files), owner_files
    assert "game/ambition_content/assets/data/door_locks.ron" in [p for p, _ in packet["content"]]
    assert "docs/planning/engine/door-locks.md" in [p for p, _ in packet["docs"]]
    assert any("lock" in name for name, _ in packet["tests"])
    assert len(tp.render(packet, None)) < 8000
    assert "game/ambition_map_assets" in packet["searched"]["submodules"]
    assert "submodule(s) " in tp.render(packet, None)


def test_a_walk_task_names_the_published_command_and_what_it_answers():
    """From the reference the published catalogs generate, not from the
    handler's text."""
    packet = tp.build(REPO, "walk a character to a place")
    walk = next(op for op in packet["operations"]["rows"] if op["id"] == "actor.walk_to")
    assert walk["kind"] == "command" and walk["params"] == ["character", "place", "brain"]
    assert walk["answers"] == "later" and "arrived" in [outcome["code"] for outcome in walk["outcomes"]]
    assert walk["at"] and walk["at"].startswith("crates/ambition_platformer2d_actor/")
    text = tp.render(packet, None)
    assert "command actor.walk_to <character> <place> <brain>" in text and "answers later: arrived" in text
    assert packet["operations"]["missing"] == [], "the generated reference is stale"


def _repo_with_a_published_walk(root: Path) -> None:
    source = root / "crates" / "c" / "src" / "lib.rs"
    source.parent.mkdir(parents=True)
    source.write_text('fn publish() { app.publish_command(CommandDescriptor {\n'
                      '    id: CommandId::new("actor", "walk_to"),\n    summary: "walk a body to a place",\n'
                      '    params: &[CHARACTER, PLACE],\n}, walk_to); }\n')
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    subprocess.run(["git", "-C", str(root), "add", "."], check=True)


def test_a_missing_reference_is_said_and_not_shown_as_no_operations(tmp_path):
    _repo_with_a_published_walk(tmp_path)
    ops = tp.operations(tmp_path, tp.concepts("walk"), 5)
    assert ops == {"rows": [], "missing": ["actor.walk_to"], "reference": None}


def test_an_id_published_in_source_and_absent_from_the_reference_is_reported(tmp_path):
    _repo_with_a_published_walk(tmp_path)
    (tmp_path / "docs" / "sdk").mkdir(parents=True)
    (tmp_path / tp.REFERENCE).write_text('{"operations": []}')
    assert tp.operations(tmp_path, tp.concepts("walk"), 5)["missing"] == ["actor.walk_to"]


def test_a_failed_search_is_recorded_not_read_as_no_match(tmp_path):
    tp.FAILED.clear()
    assert tp.git_lines(tmp_path, "ls-files") == []
    assert tp.FAILED and "exited" in tp.FAILED[0]


def test_a_query_of_only_common_words_says_so_instead_of_listing_everything():
    packet = tp.build(REPO, "how to do it")
    assert packet["owners"] == [] and "No content words" in tp.render(packet, None)


def test_a_publishing_file_changed_since_generation_is_reported_as_possibly_stale(tmp_path):
    _repo_with_a_published_walk(tmp_path)
    (tmp_path / "docs" / "sdk").mkdir(parents=True)
    source = "crates/c/src/lib.rs"
    digest = tp.source_digest((tmp_path / source).read_bytes())
    reference = ('{"sources": {"%s": "%s"}, "operations": [{"kind": "command", "id": "actor.walk_to", '
                 '"summary": "walk a body to a place", "params": [], "published_at": "%s"}]}') % (source, digest, source)
    (tmp_path / tp.REFERENCE).write_text(reference)
    assert tp.operations(tmp_path, tp.concepts("walk"), 5)["changed"] == []
    with open(tmp_path / source, "a") as edit:
        edit.write("// an edit\n")
    ops = tp.operations(tmp_path, tp.concepts("walk"), 5)
    assert ops["changed"] == [source]
    (tmp_path / "Cargo.toml").write_text("[workspace]\nmembers = []\n")
    assert "may be stale" in tp.render(tp.build(tmp_path, "walk"), None)
