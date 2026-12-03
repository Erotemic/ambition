"""Walk a source tree without entering the directories that hold build output.

`game/ambition_content_library/generated/` alone has about 100,000 directories,
and a `rglob` under `game/` read every one of them (31.8 s, measured 2026-12-03),
once per guard. A walk here does not enter [`PRUNED_DIRECTORIES`].

Pruning is only correct for a file kind those directories never hold, so a
caller names its suffix and the suffix must be in [`PRUNABLE_SUFFIXES`]. The
generated tree holds `.ron`, `.json`, `.png`, `.yaml`, `.svg`, `.ogg` and `.md`
files; a census of one of those must walk it, or prune by its own reasoning.
"""

from __future__ import annotations

import os
from pathlib import Path

PRUNED_DIRECTORIES = frozenset({".git", ".venv", "__pycache__", "generated", "node_modules", "target"})

#: File kinds with no file under any pruned directory (measured 2026-12-03 over
#: `crates/` and `game/`). Add one only after the same measurement.
PRUNABLE_SUFFIXES = frozenset({".rs", ".yarn", ".ldtk", ".rhai", "Cargo.toml"})


def files_under(root: Path, suffix: str) -> list[Path]:
    """Each file under `root` whose name ends with `suffix`, sorted. Empty when
    `root` does not exist, as `rglob` is."""
    if suffix not in PRUNABLE_SUFFIXES:
        raise ValueError(f"{suffix!r} is not in PRUNABLE_SUFFIXES; a pruned walk could miss its files")
    found: list[Path] = []
    for directory, subdirectories, files in os.walk(root):
        subdirectories[:] = [name for name in subdirectories if name not in PRUNED_DIRECTORIES]
        found.extend(Path(directory, name) for name in files if name.endswith(suffix))
    return sorted(found)
