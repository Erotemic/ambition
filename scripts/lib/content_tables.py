"""Read a content table that a pack states in several files.

A pack's cast is `data/character_catalog.ron` (the shared presets, and in a
small pack also the rows) with a file for each character in `data/characters/`.
Its prop sheets are `data/prop_sheets.ron`, or a file for each family in
`data/prop_sheets/`. These readers give the text of ONE table with the rows of
all the files, so a tool can parse or scan it as one RON value.
"""
from __future__ import annotations

import re
from pathlib import Path

CATALOG = "character_catalog.ron"
PROP_SHEETS = "prop_sheets.ron"


def files(table: Path) -> list[Path]:
    """The files of the table whose single-file path is `table`, base first."""
    table = Path(table)
    folder = table.parent / ("characters" if table.name == CATALOG else table.stem)
    base = [table] if table.is_file() else []
    return base + (sorted(folder.glob("*.ron")) if folder.is_dir() else [])


def _rows(path: Path, opening: str) -> str:
    """The rows between the map's braces. `opening` ends with its `{`."""
    text = path.read_text(encoding="utf-8")
    start = re.search(opening, text, re.M)
    if start is None:
        raise ValueError(f"{path}: no line matches {opening!r}")
    end = text.rindex("}")
    return text[start.end():end].strip("\n").rstrip() + "\n"


def _joined(paths: list[Path], opening: str) -> str:
    rows = (_rows(path, opening) for path in paths)
    return "".join(text if text.rstrip().endswith(",") else text.rstrip() + ",\n" for text in rows if text.strip())


def catalog_text(table: Path) -> str:
    """The whole cast as one catalog: the text of `table` with every row."""
    found = files(table)
    if not found:
        raise FileNotFoundError(table)
    base = Path(table).read_text(encoding="utf-8") if Path(table).is_file() else "(\n)\n"
    parts = [path for path in found if path != Path(table)]
    if not parts:
        return base
    rows = _joined(parts, r"^    characters: \{")
    own = re.search(r"^    characters: \{\n", base, re.M)
    if own:
        return base[:own.end()] + rows + base[own.end():]
    end = base.rindex(")")
    return base[:end] + "    characters: {\n" + rows + "    },\n" + base[end:]


HEIGHT = re.compile(r"^\s*(standing_height|height_cm): Some\(([\d.]+)\)", re.M)
SCALE = re.compile(r"^\s*world_units_per_metre: Some\(([\d.]+)\)", re.M)


def units_per_metre(table: Path) -> float | None:
    """The scale that the cast of `table` states, or None."""
    found = [float(m[1]) for path in files(table) for m in SCALE.finditer(path.read_text(encoding="utf-8"))]
    return found[0] if found else None


def height_in_units(row: str, scale: float | None) -> float | None:
    """The height that the text of a catalog row states, in world units: from
    its `height_cm` and the scale, or its `standing_height`. None if it states
    none. As `CharacterCatalogData::resolve_heights` in the engine."""
    stated = HEIGHT.search(row)
    if stated is None:
        return None
    value = float(stated[2])
    if stated[1] == "standing_height":
        return value
    if scale is None:
        raise ValueError("a row states `height_cm`, and the catalog states no `world_units_per_metre`")
    return value * scale / 100


def prop_sheets_text(table: Path) -> str:
    """Every prop sheet as one map."""
    found = files(table)
    if not found:
        raise FileNotFoundError(table)
    return "{\n" + _joined(found, r"^\{") + "}\n"


def tables(repo: Path, name: str) -> list[Path]:
    """The single-file path of table `name` in each game that has the table."""
    data = sorted(Path(repo).glob("game/*/assets/data"))
    return [folder / name for folder in data if files(folder / name)]
