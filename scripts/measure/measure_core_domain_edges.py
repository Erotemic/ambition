#!/usr/bin/env python3
"""Which domains do the engine's core crates name, and how much?

The core is the chain a composition cannot leave out: construction, the actor
kernel, session, publication, the runtime, the read models, the host and the
provider. An optional domain should be a customer of that chain (it names the
core's public operations and phases, and the facade's preset selects it), not
something the chain names. This prints, for every other workspace crate a
core crate depends on, where the core names it: `files/uses` of non-test
source per core crate, and `C` where only the manifest names it.

A row with few cells and small numbers is a domain close to leaving the core.
The numbers say where the knowledge is, not whether a cell is wrong. Read the
sites before ruling on a row.

Three classes are separated. `FOUNDATION` crates are what the chain is built
on; each carries its reason in this file. A crate that is an optional
dependency of every core crate naming it is already selected by a feature,
and is listed apart: a featureless build omits it. What remains is the work
list, plus any crate nobody has ruled on yet.

    python3 scripts/measure/measure_core_domain_edges.py
    python3 scripts/measure/measure_core_domain_edges.py --domain ambition_mount --sites
"""
from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess

REPO = pathlib.Path(__file__).resolve().parent.parent.parent

# The composition chain, lowest first.
CORE = [
    "ambition_platformer2d_actor_spawn",
    "ambition_platformer2d_construction",
    "ambition_platformer2d_actor",
    "ambition_platformer2d_session",
    "ambition_platformer2d_publication",
    "ambition_sim_view",
    "ambition_platformer2d_runtime",
    "ambition_platformer2d_host",
    "ambition_platformer2d_provider",
]

# What the chain is built on, and why each is not a domain the chain should
# stop naming. A crate belongs here only with a reason that holds for a game
# that runs, jumps and is hit; "the core uses it a lot" is not one.
FOUNDATION = {
    "ambition_platformer2d_core": "the floor: kinematics, geometry, snapshots",
    "ambition_platformer2d_shared_tangle": "schedules, lifecycle and capability vocabulary",
    "ambition_platformer2d_world": "rooms and their placed facts",
    "ambition_characters": "the prepared character and its control vocabulary",
    "ambition_entity_catalog": "authored entity vocabulary",
    "ambition_geometry": "geometry",
    "ambition_geometry_observation": "the geometry observation service",
    "ambition_time": "the simulation clock",
    "ambition_input": "device and control input",
    "ambition_snapshot": "snapshot codecs",
    "ambition_replay_messages": "replay-safe message readers",
    "ambition_registry_core": "the registration protocol",
    "ambition_binding": "bindings",
    "ambition_sim_schedule": "the simulation schedule label and phases",
    "ambition_asset_manager": "asset loading",
    "ambition_load": "load plans",
    "ambition_extension_sdk": "the procedural extension contract",
    "ambition_extension_host": "the procedural extension host",
    "ambition_resource_spec": "authored resource identity",
    "ambition_hit_spec": "hit and guard values",
    "ambition_causal": "causal frames",
    "ambition_combat": "hits, guards, factions and effects: the body kernel's own vocabulary",
    "ambition_damage": "victim-side damage resolution, the other half of a hit",
    "ambition_body_seed": "the seed every construction road spawns a body from",
    "ambition_sprite_sheet": "sheet rows and frame geometry: a body's boxes derive from its sheet",
    "ambition_persistence": "the save and the settings",
    "ambition_interaction": "interactables and what activating one means",
    "ambition_platformer2d_interaction": "the interaction schedule over those interactables",
    "ambition_projectiles": "shots: their model, spawn requests and collision world",
    "ambition_projectile_combat": "shot travel and victim routing, stepped inside the combat chain",
    "ambition_items": "the item catalog; the bag is core state",
    "ambition_vfx": "effect requests",
    "ambition_sfx": "sound requests",
    "ambition_audio": "the audio catalog and playback requests",
    "ambition_gameplay_trace": "the flight-recorder format gameplay systems record into",
}


def workspace() -> dict[str, dict]:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=REPO, capture_output=True, text=True, check=True,
    )
    return {package["name"]: package for package in json.loads(out.stdout)["packages"]}


def is_test_path(path: pathlib.Path) -> bool:
    text = str(path)
    return "test" in text or "fixtures" in text


def sites(crate_dir: pathlib.Path, domain: str) -> list[tuple[pathlib.Path, int, str]]:
    pattern = re.compile(r"\b" + re.escape(domain) + r"\b")
    found = []
    for path in sorted((crate_dir / "src").rglob("*.rs")):
        if is_test_path(path):
            continue
        for number, line in enumerate(path.read_text(errors="ignore").splitlines(), 1):
            stripped = line.lstrip()
            if stripped.startswith("//"):
                continue
            if pattern.search(line):
                found.append((path.relative_to(REPO), number, stripped))
    return found


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--domain", help="print only this crate's row")
    parser.add_argument("--sites", action="store_true", help="list each source line")
    args = parser.parse_args()

    packages = workspace()
    core_dirs = {name: pathlib.Path(packages[name]["manifest_path"]).parent for name in CORE}
    declared: dict[str, set[str]] = {}
    for name in CORE:
        declared[name] = {
            dep["name"] for dep in packages[name]["dependencies"]
            if dep["name"] in packages and dep.get("kind") is None
        }
    domains = sorted(set().union(*declared.values()) - set(CORE) - set(FOUNDATION))
    # Optional in every core manifest that names it: a feature selects it.
    optional: dict[str, list[bool]] = {}
    for name in CORE:
        for dep in packages[name]["dependencies"]:
            if dep["name"] in packages and dep.get("kind") is None:
                optional.setdefault(dep["name"], []).append(bool(dep["optional"]))
    selected = {domain for domain in domains if all(optional[domain])}
    if args.domain:
        domains = [args.domain]
        selected = set()

    short = [name.replace("ambition_platformer2d_", "").replace("ambition_", "")[:11] for name in CORE]
    print(f"{'domain':34}" + "".join(f"{column:>12}" for column in short) + "   cells")
    rows = []
    for domain in domains:
        cells, named = [], 0
        for name in CORE:
            found = sites(core_dirs[name], domain)
            if found:
                files = len({path for path, _, _ in found})
                cells.append(f"{files}/{len(found)}")
                named += 1
            elif domain in declared[name]:
                cells.append("C")
                named += 1
            else:
                cells.append(".")
        rows.append((named, domain, cells))
    always = [row for row in sorted(rows) if row[1] not in selected]
    for named, domain, cells in always:
        print(f"{domain:34}" + "".join(f"{cell:>12}" for cell in cells) + f"   {named}")
    print(f"\n{len(always)} domain(s) the core names in every build; `files/uses`, `C` = manifest only.")
    behind_a_feature = [row for row in sorted(rows) if row[1] in selected]
    if behind_a_feature:
        print("\nSelected by a feature in every core crate that names them:")
        for named, domain, cells in behind_a_feature:
            print(f"{domain:34}" + "".join(f"{cell:>12}" for cell in cells) + f"   {named}")

    if args.sites:
        for domain in domains:
            for name in CORE:
                for path, number, line in sites(core_dirs[name], domain):
                    print(f"{path}:{number}: {line[:150]}")


if __name__ == "__main__":
    main()
