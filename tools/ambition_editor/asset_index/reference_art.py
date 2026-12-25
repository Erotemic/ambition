"""Store tags and notes for individual concept art files."""

from __future__ import annotations

import json
from pathlib import Path

from .edit_content import _check_revision, _replace, _revision
from .paths import IMAGES

DIRECTORY = Path("assets/concept_art")
METADATA = Path("tools/ambition_editor/reference_art.json")
PREFIX = "ref:concept_art/"
EXTENSIONS = IMAGES | {".xcf"}


def _record(value: dict) -> dict:
    if not isinstance(value, dict):
        raise ValueError("Give each image a record with tags and notes.")
    tags, notes = value.get("tags", []), value.get("notes", "")
    if not isinstance(tags, list) or any(not isinstance(tag, str) or not tag.strip().isprintable() or "," in tag for tag in tags):
        raise ValueError("Enter tags separated by commas.")
    if not isinstance(notes, str):
        raise ValueError("Enter the notes as text.")
    return {"tags": sorted({tag.strip().casefold() for tag in tags}), "notes": notes.strip()}


def read(repo: Path) -> tuple[bytes | None, dict]:
    try:
        raw = (repo / METADATA).read_bytes()
    except FileNotFoundError:
        return None, {}
    record = json.loads(raw)
    if not isinstance(record, dict):
        raise ValueError("Reference art metadata must be a map of file paths.")
    return raw, {path: _record(value) for path, value in record.items()}


def annotate(repo: Path, assets: dict, products: dict, log) -> None:
    """Add folder names and metadata to cards for individual concept art files."""
    try:
        _, metadata = read(repo)
    except (OSError, ValueError) as error:
        log(f"Could not read reference art metadata: {error}")
        metadata = {}
    for asset_id, row in assets.items():
        if not asset_id.startswith(PREFIX) or len(row["products"]) != 1:
            continue
        product = products[row["products"][0]]
        if asset_id != f"ref:{product.rel}":
            continue
        path = Path(asset_id.removeprefix(PREFIX))
        record = metadata.get(path.as_posix(), {})
        row["reference"] = {"folder": "" if path.parent == Path(".") else path.parent.as_posix(),
                            "modified": int(product.mtime), "notes": record.get("notes", "")}
        row["tags"] = record.get("tags", [])


def edit(repo: Path, _pack: Path, data: dict, *, save: bool = False) -> dict:
    asset_id = data.get("id")
    if not isinstance(asset_id, str) or not asset_id.startswith(PREFIX):
        raise ValueError("Select a concept art file.")
    relative = asset_id.removeprefix(PREFIX)
    path = Path(relative)
    if (path.is_absolute() or path.as_posix() != relative or any(part.startswith(".") for part in path.parts)
            or path.suffix.lower() not in EXTENSIONS or not (repo / DIRECTORY / path).is_file()):
        raise ValueError("The selected concept art file is unavailable.")

    raw, entries = read(repo)
    current = entries.get(relative, {"tags": [], "notes": ""})
    revision = _revision([relative, current])
    if save:
        _check_revision(data.get("revision"), revision)
        desired = _record(data)
        if desired != current:
            if any(desired.values()):
                entries[relative] = desired
            else:
                entries.pop(relative, None)
            destination = repo / METADATA
            contents = json.dumps(entries, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
            _replace(destination, raw, lambda staged: staged.write_text(contents, encoding="utf-8"))
            current = desired
            revision = _revision([relative, current])
    return {"id": asset_id, **current, "revision": revision}
