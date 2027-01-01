"""The world flags that the content names, for the condition rows of the room editor."""

from __future__ import annotations

import re
from pathlib import Path

#: `<<command "world.set_flag" "x" true>>`, `world.set_flag x`, `set_flag("x")`,
#: `flag.set x`, and the question `world.flag_set x` in each of its spellings.
NAMED = re.compile(r"(?:\bset_flag|\bflag_set|\bflag\.set|\bflag)\b[\"'`]?[\s,(:]+(?:Some\()?[\"'`]?([a-z][a-z0-9_.]*[a-z0-9])")
#: Flags that Rust sets by a constant or a literal.
IN_CODE = re.compile(r'set_flag\(\s*"([a-z][a-z0-9_.]*)"|_FLAG: &str = "([a-z][a-z0-9_.]*)"')
_READ: dict[Path, tuple[int, frozenset]] = {}


def _names(path: Path, pattern) -> frozenset:
    stamp = path.stat().st_mtime_ns
    kept = _READ.get(path)
    if kept is None or kept[0] != stamp:
        found = (name for groups in pattern.finditer(path.read_text(errors="replace")) for name in groups.groups() if name)
        kept = _READ[path] = (stamp, frozenset(name for name in found if "_" in name or "." in name))
    return kept[1]


def flag_names(repo: Path) -> list[str]:
    out: set[str] = set()
    content = repo / "game/ambition_content"
    for root, kinds in ((content / "assets/data", (".ron", ".yarn", ".rhai")), (content / "assets/dialogue", (".yarn",)),
                        (content / "rhai", (".rhai",)), (repo / "game/ambition_map_assets/ambition_content/worlds", (".ldtk",))):
        for path in root.rglob("*") if root.exists() else ():
            if path.suffix in kinds:
                out |= _names(path, NAMED)
    for path in (content / "src").rglob("*.rs"):
        out |= _names(path, IN_CODE)
    return sorted(out)
