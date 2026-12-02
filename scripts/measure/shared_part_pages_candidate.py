#!/usr/bin/env python3
"""Build a local library with shared part pages for two selected forms."""

from __future__ import annotations

import argparse
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from lib.art_publication import fork_selection
from ambition_sprite2d_renderer.publication_worker import share_part_products


def build(library: Path, out: Path, forms: tuple[str, str]) -> dict:
    original, trial, selection = fork_selection(library, out)
    bundles = selection["bundles"].copy()
    source_keys = {f"target:{name}": bundles.pop(f"target:{name}") for name in forms}
    members = {}
    for key in source_keys.values():
        bundle = original.bundle(key)
        for name, row in bundle["files"].items():
            if name in members:
                raise ValueError(f"Both form bundles own {name}")
            members[name] = (original.root / "bundles" / key / row["path"], row["role"], row["tier"])

    with TemporaryDirectory(prefix="ambition-shared-parts-") as temp:
        share_part_products(members, forms, Path(temp))
        unit = f"trial:shared_parts:{'+'.join(forms)}"
        bundles[unit] = trial.accept(unit, {name: (Path(path), role, tier) for name, (path, role, tier) in members.items()},
                                     {"source_bundles": source_keys})
        return trial.publish(bundles, selection, replace=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("library", type=Path, help="Source library.json")
    parser.add_argument("out", type=Path, help="New local comparison library directory")
    parser.add_argument("first", help="First form's sprite target")
    parser.add_argument("second", help="Second form's sprite target")
    args = parser.parse_args()
    selection = build(args.library, args.out, (args.first, args.second))
    print(f"{args.out / 'library.json'} ({selection['generation']})")


if __name__ == "__main__":
    main()
