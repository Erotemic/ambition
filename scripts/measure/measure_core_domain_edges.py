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
The numbers say where the knowledge is, not whether a cell is wrong: the body
kernel legitimately names combat. Read the sites before ruling on a row.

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

# What the chain is built on. A core crate naming one of these is not a
# domain edge.
FOUNDATION = {
    "ambition_platformer2d_core",
    "ambition_platformer2d_shared_tangle",
    "ambition_platformer2d_world",
    "ambition_characters",
    "ambition_entity_catalog",
    "ambition_geometry",
    "ambition_geometry_observation",
    "ambition_time",
    "ambition_input",
    "ambition_snapshot",
    "ambition_replay_messages",
    "ambition_registry_core",
    "ambition_binding",
    "ambition_sim_schedule",
    "ambition_asset_manager",
    "ambition_load",
    "ambition_extension_sdk",
    "ambition_extension_host",
    "ambition_resource_spec",
    "ambition_hit_spec",
    "ambition_causal",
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
    domains = sorted(set().union(*declared.values()) - set(CORE) - FOUNDATION)
    if args.domain:
        domains = [args.domain]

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
    for named, domain, cells in sorted(rows):
        print(f"{domain:34}" + "".join(f"{cell:>12}" for cell in cells) + f"   {named}")
    print(f"\n{len(rows)} domain(s) named by the core; `files/uses`, `C` = manifest only.")

    if args.sites:
        for domain in domains:
            for name in CORE:
                for path, number, line in sites(core_dirs[name], domain):
                    print(f"{path}:{number}: {line[:150]}")


if __name__ == "__main__":
    main()
