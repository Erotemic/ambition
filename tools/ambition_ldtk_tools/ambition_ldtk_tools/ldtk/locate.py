"""Find the world file that holds a level, so a command needs only `--level`.

Every world an Ambition game loads lives in `game/<game>/assets/worlds/` or
`game/<game>/authoring/worlds/` (the content worlds there are symlinks into the
map submodule). A level identifier names one level in one of them.
"""

from __future__ import annotations

import json
import os
from collections.abc import Iterable
from pathlib import Path

from ambition_ldtk_tools.ldtk.paths import _repo_root


def world_files(anchor: Path | None = None) -> list[Path]:
    """Every world file, one path per real file, content worlds first."""
    game = _repo_root(anchor) / "game"
    seen: set[Path] = set()
    out: list[Path] = []
    for pattern in ("ambition_content/assets/worlds/*.ldtk", "*/assets/worlds/*.ldtk", "*/authoring/worlds/*.ldtk"):
        for path in sorted(game.glob(pattern)):
            real = path.resolve()
            if real not in seen:
                seen.add(real)
                out.append(path)
    return out


def worlds_for_levels(names: Iterable[str], worlds: Iterable[Path]) -> dict[str, Path]:
    """Find existing rooms in one pass. A generator selects a destination for each new room."""
    wanted = set(names)
    found = {}
    for path in worlds:
        text = path.read_text()
        if not any(f'"{name}"' in text for name in wanted):
            continue
        for level in json.loads(text).get("levels", []):
            name = level.get("identifier")
            if name in wanted:
                if name in found:
                    raise SystemExit(f"level {name!r} is in several worlds: {display(found[name])}, {display(path)}")
                found[name] = path
    return found


def find_world(level_id: str, anchor: Path | None = None, *, directory: Path | None = None) -> Path:
    """Find the room in a generator's working directory or in the game packs."""
    worlds = sorted(directory.glob("*.ldtk")) if directory else world_files(anchor)
    hits = worlds_for_levels([level_id], worlds)
    if level_id not in hits:
        raise SystemExit(f"no world under {directory or 'game/*/(assets|authoring)/worlds'} holds a level {level_id!r}; check the name, or pass --ldtk WORLD")
    return hits[level_id]


def resolve_ldtk(ldtk: Path | None, level_id: str | None) -> Path:
    """`ldtk` when given, else the world that holds `level_id`."""
    if ldtk is not None:
        return Path(ldtk)
    if not level_id:
        raise SystemExit("name the room with --level LEVEL (or the world with --ldtk WORLD)")
    return find_world(level_id)


def display(path: Path) -> str:
    """`path` relative to the working directory when that is shorter."""
    rel = os.path.relpath(path)
    return rel if len(rel) < len(str(path)) else str(path)
