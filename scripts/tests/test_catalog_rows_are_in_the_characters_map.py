"""Character-shaped catalog rows must live in the `characters` map exactly once.

The test recognizes character rows by structure (`display_name`, `manifest`,
etc.) rather than by a hand-maintained id list, so newly added characters are
covered automatically and cannot be misplaced into another keyed map."""

from __future__ import annotations

import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from content_tables import catalog_text, files  # noqa: E402
CATALOG = REPO / "game/ambition_content/assets/data/character_catalog.ron"

#: Maps at the top level of the catalog, in the order they appear.
_MAP_HEADER = re.compile(r"^    ([a-z_]+):\s*\{", re.M)

#: `        "some_id": (` — a row at character-row indentation.
_ROW = re.compile(r'^        "([a-z_0-9]+)":\s*\(', re.M)


def _map_spans(text: str) -> list[tuple[str, int, int]]:
    """`(map name, start offset, end offset)` for each top-level map."""
    headers = [(m.group(1), m.start()) for m in _MAP_HEADER.finditer(text)]
    spans = []
    for index, (name, start) in enumerate(headers):
        end = headers[index + 1][1] if index + 1 < len(headers) else len(text)
        spans.append((name, start, end))
    return spans


def _row_body(text: str, start: int) -> str:
    """The text of one row, from its `(` to the matching `)`."""
    depth = 0
    inside_string = False
    escaped = False
    for offset in range(start, len(text)):
        char = text[offset]
        if escaped:
            escaped = False
            continue
        if char == "\\":
            escaped = True
            continue
        if char == '"':
            inside_string = not inside_string
            continue
        if inside_string:
            continue
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return text[start : offset + 1]
    return text[start:]


def _misplaced_rows(text: str) -> tuple[list[str], int]:
    """`(descriptions of misplaced rows, count of well-placed ones)`.

    ⚠ **takes the TEXT**, so the poison below can feed it a planted row without
    writing to a tracked source file. A test that edits the repo to prove itself
    leaves residue the first time it fails partway.
    """
    spans = _map_spans(text)
    misplaced: list[str] = []
    characters_seen = 0
    for match in _ROW.finditer(text):
        body = _row_body(text, match.end() - 1)
        # The two fields that make a row a CHARACTER rather than a preset.
        if "display_name:" not in body or "manifest:" not in body:
            continue
        home = next(
            (name for name, start, end in spans if start <= match.start() < end),
            "<outside every map>",
        )
        if home == "characters":
            characters_seen += 1
        else:
            misplaced.append(f"{match.group(1)} is inside `{home}`")

    return misplaced, characters_seen


def test_every_character_shaped_row_lives_in_the_characters_map():
    text = catalog_text(CATALOG)
    assert any(name == "characters" for name, _, _ in _map_spans(text)), (
        "the catalog has no `characters:` map — this scan is reading the wrong "
        "file and is about to pass over nothing"
    )
    misplaced, characters_seen = _misplaced_rows(text)
    assert characters_seen > 80, (
        f"only {characters_seen} character rows found inside `characters:` — the "
        "scan is broken, and a broken scan reports no misplaced rows either"
    )
    assert not misplaced, (
        "character-shaped row(s) outside the `characters:` map, so the game does "
        "not have them even though their art resolves:\n  "
        + "\n  ".join(misplaced)
    )


def test_every_split_file_is_in_the_pack_and_holds_its_own_character():
    """A file that `pack.ron` does not name is content the game never reads."""
    declared = set(re.findall(r'\(path: "([^"]+)"', (CATALOG.parents[1] / "pack.ron").read_text(encoding="utf8")))
    split = files(CATALOG)[1:] + files(CATALOG.with_name("prop_sheets.ron"))
    unread = [path.name for path in split if path.relative_to(CATALOG.parents[1]).as_posix() not in declared]
    assert not unread, f"`pack.ron` does not name: {unread}"
    strays = [path.name for path in files(CATALOG)[1:] if _ROW.findall(path.read_text(encoding="utf8")) != [path.stem]]
    assert not strays, f"a file in `characters/` states one row, with the id of its name: {strays}"


def test_the_scan_would_notice_a_row_in_the_wrong_map():
    """The poison: the same row, planted in a preset map, has to be reported."""
    text = catalog_text(CATALOG)
    spans = _map_spans(text)
    presets = next((name for name, _, _ in spans if name != "characters"), None)
    assert presets, "the catalog has only one map, so misplacement is unsayable"

    opening = next(start for name, start, _ in spans if name == presets)
    cursor = opening + text[opening:].index("{") + 2
    planted = (
        '        "npc_probe": (\n'
        '            display_name: "Probe",\n'
        '            manifest: "sprites/full/probe_spritesheet.ron",\n'
        "        ),\n"
    )
    misplaced, _ = _misplaced_rows(text[:cursor] + planted + text[cursor:])
    assert any("npc_probe" in row for row in misplaced), (
        "a character row planted in a preset map was not reported — the check "
        f"cannot see the mistake it exists for; it found {misplaced}"
    )
