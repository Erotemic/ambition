"""Read and stage renderer publications for a library."""
from pathlib import Path
import json
import os
import sys

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/ambition_sprite2d_renderer"))
from ambition_sprite2d_renderer.publication_store import Store, MANAGED_ROOTS, relative, write_json


def store(manifest: Path) -> Store | None:
    data = json.loads(manifest.read_text())
    declared = data.get("publication")
    return Store(Path(os.environ.get("AMBITION_ART_STORE", manifest.parent / relative(declared)))) if declared else None


def files(manifest: Path) -> dict[str, Path]:
    publication = store(manifest)
    return publication.paths() if publication else {}


def fork_selection(manifest: Path, destination: Path) -> tuple[Store, Store, dict]:
    """Give a trial library its own selection and reuse the selected bundles."""
    manifest = manifest.resolve()
    data = json.loads(manifest.read_text())
    publication = relative(data["publication"])
    original = Store(manifest.parent / publication)
    selection = original.selected()

    destination.mkdir(parents=True)
    write_json(destination / "library.json", data)
    for directory in ("authored", "generated/runtime", "generated/asset_provenance"):
        source = manifest.parent / directory
        if source.is_dir():
            link = destination / directory
            link.parent.mkdir(parents=True, exist_ok=True)
            link.symlink_to(source, target_is_directory=True)
    trial = Store(destination / publication)
    bundles = trial.root / "bundles"
    bundles.mkdir(parents=True)
    for key in set(selection["bundles"].values()):
        (bundles / key).symlink_to(original.root / "bundles" / key, target_is_directory=True)
    write_json(trial.root / "published.json", selection)
    return original, trial, selection


def resolve(manifest: Path, logical: str) -> Path | None:
    data = json.loads(manifest.read_text())
    publication = store(manifest)
    candidates = []
    managed = False
    if publication:
        # Resolving a file is not a freshness check: a stale recorded identity
        # still selects its members, as in the runtime.
        selected = publication.selected(verify_identity=False)
        managed = logical in selected["files"] or any(logical == prefix or logical.startswith(prefix + "/")
                      for prefix in set(MANAGED_ROOTS) | set(selected.get("roots", [])))
        if item := selected["files"].get(logical):
            candidates.append(publication.root / item["path"])
    for role, root in data["asset_roots"].items():
        if role != "authored" and managed:
            continue
        path = manifest.parent / relative(root) / relative(logical)
        if path.is_file():
            candidates.append(path)
    if len(candidates) > 1:
        raise ValueError(f"The library declares {logical!r} twice: {candidates}")
    return candidates[0] if candidates else None
