#!/usr/bin/env python3
"""Move accepted art products to named tier directories."""

from argparse import ArgumentParser
from graphlib import TopologicalSorter
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))

from lib.art_publication import fork_selection, store
from lib.content_libraries import selected_manifest


FAMILY_ROOTS = {
    "parallax": "backgrounds/parallax_layers",
    "sprites": "sprites",
}
TIERS_BY_SUFFIX = {"0_5x": "half", "0_25x": "quarter", "potato": "potato"}
TIER_NAMES = {"full", *TIERS_BY_SUFFIX.values()}


def named_path(logical: str, root: str) -> str:
    for prefix in ("review/provenance/", "review/backgrounds/"):
        if logical.startswith(prefix):
            return prefix + named_path(logical.removeprefix(prefix), root)
    for suffix, tier in TIERS_BY_SUFFIX.items():
        old = f"{root}_{suffix}"
        if logical == old or logical.startswith(old + "/"):
            return f"{root}/{tier}" + logical[len(old):]
    if logical.startswith(root + "/") and logical[len(root) + 1:].split("/", 1)[0] not in TIER_NAMES:
        return f"{root}/full" + logical[len(root):]
    return logical


def named_unit(unit: str, root: str) -> str:
    prefix, _, logical = unit.rpartition(":")
    return prefix + ":" + named_path(logical, root) if unit.startswith("producer:variants:") else unit


def remap(entries, name):
    result = {}
    for before, value in entries.items():
        after = name(before)
        if after in result:
            raise ValueError(f"Two entries map to {after}")
        result[after] = value
    return result


def named_recipe(recipe, path):
    """Move the recipe's bundle member references. Keep its build evidence."""
    if recipe is None:
        return None
    updated = dict(recipe)
    if sheet := recipe.get("sheet"):
        updated["sheet"] = {**sheet, "members": {source: path(logical) for source, logical in sheet["members"].items()}}
    if forms := recipe.get("forms"):
        updated["forms"] = {form: list(map(path, members)) for form, members in forms.items()}
    return updated


def migrate(publication, *, family: str, apply: bool):
    root = FAMILY_ROOTS[family]

    def path(logical):
        return named_path(logical, root)

    def unit_name(unit):
        return named_unit(unit, root)

    before = publication.selected()
    remap(before["files"], path)
    units = remap(before["bundles"], unit_name)
    manifests = {unit: publication.bundle(key) for unit, key in before["bundles"].items()}
    dependencies = {unit: {parent for parent, key in manifest["parents"].items()
                           if before["bundles"].get(parent) == key}
                    for unit, manifest in manifests.items()}

    changed = set()
    for unit in TopologicalSorter(dependencies).static_order():
        manifest = manifests[unit]
        members = remap(manifest["files"], path)
        member_parents = remap(manifest.get("member_parents", {}), path)
        roots = list(map(path, manifest["roots"])) if "roots" in manifest else None
        recipe = named_recipe(manifest["recipe"], path)
        updated = unit_name(unit)
        if (updated == unit and members == manifest["files"] and roots == manifest.get("roots")
                and member_parents == manifest.get("member_parents", {}) and recipe == manifest["recipe"]
                and not changed.intersection(dependencies[unit])
                and all(unit_name(parent) == parent for parent in manifest["parents"])):
            continue
        changed.add(unit)
        if not apply:
            continue
        # Keep older pins stale. Only a pin to the previously selected parent
        # describes the same products at their new paths.
        parents = remap({parent: units[unit_name(parent)] if parent in dependencies[unit] else expected
                         for parent, expected in manifest["parents"].items()}, unit_name)
        directory = publication.root / "bundles" / before["bundles"][unit]
        files = {logical: (directory / row["path"], row["role"], row["tier"])
                 for logical, row in members.items()}
        key = publication.accept(updated, files, recipe, parents=parents, member_parents=member_parents, roots=roots)
        accepted = publication.bundle(key)["files"]
        for logical, row in members.items():
            if accepted[logical]["sha256"] != row["sha256"]:
                raise ValueError(f"Accepted bytes changed for {logical}")
        units[updated] = key
    if apply and changed:
        publication.publish(units, before, replace=True, require_base=True)
    return sum(path(logical) != logical for logical in before["files"]), len(changed)


def main() -> int:
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("family", choices=FAMILY_ROOTS)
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
    moved, bundles = migrate(publication, family=args.family, apply=args.apply or args.trial is not None)
    verb = "Moved" if args.apply or args.trial else "Would move"
    print(f"{verb} {moved} runtime members in {bundles} bundles")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
