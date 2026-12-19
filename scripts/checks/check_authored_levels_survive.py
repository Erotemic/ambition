#!/usr/bin/env python3
"""Guard against accidental deletion of authored LDtk levels.

The baseline records each world file's set of level identifiers. Adding levels is
allowed; removing a recorded level is an error unless the baseline is explicitly
updated with `--bless`. The check is intentionally limited to roster survival;
other validators own level contents and entity correctness."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "scripts" / "baselines" / "authored_levels_baseline.json"
sys.path.insert(0, str(REPO / "tools" / "ambition_ldtk_tools"))
from ambition_ldtk_tools.ldtk.locate import world_files  # noqa: E402


def worlds() -> dict[str, set[str]]:
    """Use the game packs and example projects. Scratch copies can contain deleted rooms."""
    found: dict[str, set[str]] = {}
    examples = sorted((REPO / "examples/projects").glob("*/worlds/*.ldtk"))
    for path in [*world_files(REPO), *examples]:
        try:
            data = json.loads(path.read_text())
        except (OSError, json.JSONDecodeError) as exc:
            raise SystemExit(f"{path.relative_to(REPO)}: unreadable ({exc})") from exc
        levels = {
            level["identifier"] for level in data.get("levels", []) if "identifier" in level
        }
        if path.name in found and found[path.name] != levels:
            raise SystemExit(f"World files named {path.name} have different rosters.")
        found[path.name] = levels
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bless",
        action="store_true",
        help="record the current rosters as the new floor (use after ADDING a level)",
    )
    args = parser.parse_args()

    current = worlds()
    if not current:
        print("⛔ found no .ldtk worlds at all — this guard just checked nothing.")
        return 1

    if args.bless or not BASELINE.exists():
        BASELINE.write_text(
            json.dumps({name: sorted(ids) for name, ids in sorted(current.items())}, indent=2)
            + "\n"
        )
        print(f"recorded {sum(len(v) for v in current.values())} levels across "
              f"{len(current)} worlds into {BASELINE.relative_to(REPO)}")
        return 0

    baseline = {name: set(ids) for name, ids in json.loads(BASELINE.read_text()).items()}

    lost: list[str] = []
    gained: list[str] = []
    for name, ids in sorted(baseline.items()):
        missing = ids - current.get(name, set())
        if missing:
            lost.append(f"  ⛔ {name}: lost {sorted(missing)}")
    for name, ids in sorted(current.items()):
        extra = ids - baseline.get(name, set())
        if extra:
            gained.append(f"  ＋ {name}: new {sorted(extra)}")

    for line in gained:
        print(line)
    if lost:
        print("\n".join(lost))
        print()
        print("An authored level disappeared. The most likely cause is a REGENERATE:")
        print("  an author_*.py rebuilds a world from the specs it knows, and a level")
        print("  authored by a different road is not among them. The file it wrote is")
        print("  valid, and every other check will pass on it.")
        print()
        print("If the level was deleted DELIBERATELY, re-run with --bless.")
        return 1

    total = sum(len(v) for v in current.values())
    print(f"{total} authored levels across {len(current)} worlds; none lost.")
    if gained:
        print("(new levels above are not an error; --bless to record them)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
