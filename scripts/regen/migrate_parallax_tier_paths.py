#!/usr/bin/env python3
"""Move accepted parallax products to named tier directories."""

from argparse import ArgumentParser
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

from lib.art_publication import fork_selection, store
from lib.content_libraries import selected_manifest
from ambition_sprite2d_renderer.content_library import parallax_dir


REDUCED = {
    "backgrounds/parallax_layers_0_5x": "half",
    "backgrounds/parallax_layers_0_25x": "quarter",
    "backgrounds/parallax_layers_potato": "potato",
}
LEGACY_FULL = "backgrounds/parallax_layers"
TIER_NAMES = {"full", *REDUCED.values()}


def named_path(logical: str) -> str:
    for prefix in ("review/provenance/", "review/backgrounds/"):
        if logical.startswith(prefix):
            return prefix + named_path(logical.removeprefix(prefix))
    for root, tier in REDUCED.items():
        if logical == root or logical.startswith(root + "/"):
            return parallax_dir(tier) + logical[len(root):]
    root = LEGACY_FULL + "/"
    if logical.startswith(root) and logical.removeprefix(root).split("/", 1)[0] not in TIER_NAMES:
        return parallax_dir() + logical[len(LEGACY_FULL):]
    return logical


def named_unit(unit: str) -> str:
    prefix, _, logical = unit.rpartition(":")
    return prefix + ":" + named_path(logical) if unit.startswith("producer:variants:") else unit


def remap(entries, name):
    result = {}
    for before, value in entries.items():
        after = name(before)
        if after in result:
            raise ValueError(f"Two entries map to {after}")
        result[after] = value
    return result


def migrate(publication, *, apply: bool):
    before = publication.selected()
    remap(before["files"], named_path)
    units = remap(before["bundles"], named_unit)
    manifests = {unit: publication.bundle(key) for unit, key in before["bundles"].items()}
    changes = {}
    for unit, manifest in manifests.items():
        members = remap(manifest["files"], named_path)
        parents = remap(manifest.get("member_parents", {}), named_path)
        roots = [named_path(root) for root in manifest["roots"]] if "roots" in manifest else None
        if (named_unit(unit) != unit or members != manifest["files"]
                or parents != manifest.get("member_parents", {}) or roots != manifest.get("roots")):
            changes[unit] = (members, parents, roots)

    for unit, manifest in manifests.items():
        if changes.keys() & manifest["parents"].keys():
            raise ValueError(f"{unit} pins a bundle that moves. Rebuild that product with its producer.")

    moved = sum(named_path(logical) != logical for logical in before["files"])
    if apply and changes:
        for unit, (members, parents, roots) in changes.items():
            directory = publication.root / "bundles" / before["bundles"][unit]
            files = {logical: (directory / row["path"], row["role"], row["tier"])
                     for logical, row in members.items()}
            manifest = manifests[unit]
            # Keep the original recipe as evidence of how the pixels were made.
            updated = named_unit(unit)
            key = publication.accept(updated, files, manifest["recipe"], parents=manifest["parents"],
                                     member_parents=parents, roots=roots)
            accepted = publication.bundle(key)["files"]
            for logical, row in members.items():
                if accepted[logical]["sha256"] != row["sha256"]:
                    raise ValueError(f"Accepted bytes changed for {logical}")
            units[updated] = key
        publication.publish(units, before, replace=True, require_base=True)
    return moved, len(changes)


def main() -> int:
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--library", type=Path, default=selected_manifest(ROOT))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--apply", action="store_true", help="Select the moved bundles in the library")
    mode.add_argument("--trial", type=Path, help="Select the moved bundles in a separate library")
    args = parser.parse_args()
    publication = store(args.library)
    if publication is None:
        parser.error("the library has no publication")
    if args.trial:
        _, publication, _ = fork_selection(args.library, args.trial)
    moved, bundles = migrate(publication, apply=args.apply or args.trial is not None)
    verb = "Moved" if args.apply or args.trial else "Would move"
    print(f"{verb} {moved} runtime members in {bundles} bundles")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
