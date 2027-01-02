#!/usr/bin/env python3
"""Print the canonical published sprite paths for one character.

Usage: find_canonical_sprite.py <character id, display name, or search>
"""
import json
import re
import subprocess
import sys
from pathlib import Path

root = Path(
    subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
)
sys.path.insert(0, str(root / "scripts/lib"))
from content_tables import catalog_text  # noqa: E402

if len(sys.argv) < 2:
    sys.exit("usage: find_canonical_sprite.py <character id, display name, or search>")
name = sys.argv[1]

def inspect(query):
    return subprocess.run(
        [sys.executable, "scripts/asset_inspector.py", "characters", "inspect", query],
        cwd=root, capture_output=True, text=True, timeout=600,
    ).stdout


def catalog_candidates(query):
    """Story names often differ from catalog ids; grep the catalog for them."""
    tokens = [t for t in re.split(r"\W+", query.lower()) if t]
    if not tokens:
        return []
    catalog = catalog_text(root / "game/ambition_content/assets/data/character_catalog.ron")
    blocks = re.split(r"^\s*(?=\"?[a-z0-9_]+\"?\s*:\s*\()", catalog, flags=re.M)
    found = []
    for block in blocks:
        cid = re.match(r"\"?([a-z0-9_]+)\"?\s*:\s*\(", block)
        if not cid:
            continue
        hay = (cid.group(1) + " " + block[:400]).lower()
        if all(t in hay for t in tokens):
            found.append(cid.group(1))
    return found


out = inspect(name)
char = re.search(r"^(\S+) \(character;", out, re.M)
art = re.search(
    r"Selected art: sprites/(\w+)/(\w+)_spritesheet\.ron \[selected; made by target:(\S+?)\]",
    out,
)
if not (char and art):
    for cand in catalog_candidates(name):
        out = inspect(cand)
        char = re.search(r"^(\S+) \(character;", out, re.M)
        art = re.search(
            r"Selected art: sprites/(\w+)/(\w+)_spritesheet\.ron \[selected; made by target:(\S+?)\]",
            out,
        )
        if char and art:
            print(f"(matched catalog id {char.group(1)} for '{name}')\n")
            break
if not (char and art):
    print(out.strip()[:2500])
    sys.exit("\nNo selected character art found for this search.")
print(out.strip()[:2500])

char_id, catalog_tier, target = char.group(1), art.group(1), art.group(2)
pub_root = root / "game/ambition_content_library/generated/art_publication"
pub = json.loads((pub_root / "published.json").read_text())
bundle = pub["bundles"].get(f"target:{target}")

print(f"\ncharacter: {char_id}")
print(f"renderer target: {target}")
print(f"catalog tier: {catalog_tier} (canonical tier is full)")

if not bundle:
    print("No selected publication bundle for this target yet.")
    sys.exit(0)

b = pub_root / "bundles" / bundle
print(f"selected bundle: {bundle}")

canon = b / "review" / "full" / f"{target}_canonical.webp"
print(f"canonical review image: {canon}" + ("" if canon.exists() else "  (MISSING)"))

rt = b / "runtime" / "full" / "sprites" / "full"
print("runtime full-tier files:")
for f in sorted(rt.glob(f"{target}_*")):
    print(f"  {f.relative_to(root)}")

print("other selected tiers:")
for t in ("half", "quarter", "potato"):
    key = f"sprites/{t}/{target}_spritesheet.ron"
    if key in pub["files"]:
        print(f"  {t}: {pub['files'][key]['bundle']}")

targets_dir = root / "tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters"
for cand in (targets_dir / f"{target}.py", targets_dir / "rigged" / target):
    if cand.exists():
        print(f"authoring source: {cand.relative_to(root)}")