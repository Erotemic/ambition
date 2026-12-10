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


def test_a_word_matches_its_inflections_and_not_a_longer_word_that_contains_it():
    locked = concept("locked")
    assert tp.matched(locked, ["lock"]) == {"locked"}
    assert tp.matched(locked, ["locks"]) == {"locked"}
    assert tp.matched(locked, ["blocked"]) == set()
    assert tp.matched(concept("key"), ["keyboard"]) == set()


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


def test_a_query_of_only_common_words_says_so_instead_of_listing_everything():
    packet = tp.build(REPO, "how to do it")
    assert packet["owners"] == [] and "No content words" in tp.render(packet, None)
