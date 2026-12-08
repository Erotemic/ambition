"""Find the world file that holds a level, so a command needs only `--level`.

Every world an Ambition game loads lives in `game/<game>/assets/worlds/` or
`game/<game>/authoring/worlds/` (the content worlds there are symlinks into the
map submodule). A level identifier names one level in one of them.
"""

from __future__ import annotations

import os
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


def worlds_with_level(level_id: str, anchor: Path | None = None) -> list[Path]:
    needle = f'"identifier": "{level_id}"'
    return [path for path in world_files(anchor) if needle in path.read_text()]


def find_world(level_id: str, anchor: Path | None = None) -> Path:
    """The one world file that holds `level_id`; a clear error otherwise."""
    import json

    hits = []
    for path in worlds_with_level(level_id, anchor):
        # The text test also matches an entity or layer of that name; the
        # parse confirms it is a level.
        levels = json.loads(path.read_text()).get("levels", [])
        if any(level.get("identifier") == level_id for level in levels):
            hits.append(path)
    if len(hits) == 1:
        return hits[0]
    if not hits:
        raise SystemExit(f"no world under game/*/(assets|authoring)/worlds holds a level {level_id!r}; check the name, or pass --ldtk WORLD")
    raise SystemExit(f"level {level_id!r} is in several worlds; pass --ldtk: " + ", ".join(map(display, hits)))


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
