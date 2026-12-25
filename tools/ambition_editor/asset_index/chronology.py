"""Read asset dates from history, receipts, and files."""
from __future__ import annotations

from dataclasses import dataclass
import datetime as dt
import json
import math
from pathlib import Path
import re
import subprocess

from . import sources


_TOKEN = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|[A-Za-z_][A-Za-z_0-9]*|[^\s]', re.S)
_RECORD = '%x1e%H%x00%aI%x00%(trailers:key=Git-Epoch-Predecessor,valueonly,separator=%x2c)'


@dataclass(frozen=True)
class CatalogEntry:
    date: str
    commit: str
    evidence: str


def catalog_ids(text: str, field: str | None = "characters") -> set[str]:
    """Read keys in the selected map. Ignore comments and nested maps."""
    tokens = [m.group() for m in _TOKEN.finditer(text) if not m.group().startswith(('//', '/*'))]
    found = set()
    for at in range(len(tokens) - 2):
        if field is None:
            if at != 0 or tokens[at] != '{':
                continue
            start = at + 1
        else:
            if tokens[at:at + 3] != [field, ':', '{']:
                continue
            start = at + 3
        depth = 1
        for index in range(start, len(tokens)):
            token = tokens[index]
            if depth == 1 and token.startswith('"') and tokens[index + 1:index + 2] == [':']:
                found.add(json.loads(token))
            if token in ('{', '(', '['):
                depth += 1
            elif token in ('}', ')', ']'):
                depth -= 1
            if not depth:
                break
    return found


def _read_epoch(repo: Path, ref: str, path: str, field: str | None) -> tuple[
    dict[str, CatalogEntry], tuple[str, str] | None,
]:
    try:
        log = subprocess.run(
            ['git', '-C', str(repo), 'log', '--follow', f'--format={_RECORD}',
             '--name-only', '--no-ext-diff', '--no-textconv', ref, '--', path],
            capture_output=True, text=True, timeout=30, check=True)
        revisions = []
        for record in log.stdout.split('\x1e')[1:]:
            header, *names = record.strip().splitlines()
            commit, date, predecessor = header.split('\0')
            names = [name for name in names if name]
            if names:
                revisions.append((commit, date, names[0], predecessor))
        if not revisions:
            return {}, None
        blobs = subprocess.run(
            ['git', '-C', str(repo), 'cat-file', '--batch'],
            input=''.join(f'{commit}:{name}\n' for commit, _, name, _ in revisions).encode(),
            capture_output=True, timeout=30, check=True).stdout
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}, None
    entries = {}
    offset = 0
    for commit, date, _, predecessor in revisions:
        end = blobs.index(b'\n', offset)
        header = blobs[offset:end].split()
        offset = end + 1
        if len(header) != 3 or header[1] != b'blob':
            continue
        size = int(header[2])
        text = blobs[offset:offset + size].decode('utf-8', errors='replace')
        offset += size + 1
        evidence = 'epoch-snapshot' if predecessor else 'catalog-entry'
        entry = CatalogEntry(date, commit, evidence)
        for key in catalog_ids(text, field):
            entries[key] = entry
    _, _, name, predecessor = revisions[-1]
    boundary = (predecessor, name) if re.fullmatch(r'[0-9a-f]{40}(?:[0-9a-f]{24})?', predecessor) else None
    return entries, boundary


def first_added(
    path: Path, field: str | None = "characters", *, archive: Path | None = None,
) -> dict[str, CatalogEntry]:
    """Find the first catalog entry. Follow the Git predecessor when available."""
    entries, boundary = _read_epoch(path.parent, 'HEAD', path.name, field)
    visited = set()
    while archive is not None and boundary is not None and boundary not in visited:
        visited.add(boundary)
        commit, name = boundary
        older, boundary = _read_epoch(archive, commit, name, field)
        entries.update(older)
    return entries


def first_files(folder: Path) -> dict[str, CatalogEntry]:
    """The commit that added each `<id>.ron` of a folder with a file per row."""
    try:
        log = subprocess.run(
            ['git', '-C', str(folder), 'log', '--diff-filter=A', '--no-renames', '--relative', f'--format={_RECORD}',
             '--name-only', '--no-ext-diff', '--no-textconv', 'HEAD', '--', '.'],
            capture_output=True, text=True, timeout=30, check=True)
    except (OSError, subprocess.SubprocessError):
        return {}
    entries = {}
    # Newest first, so the oldest addition of a name stays.
    for record in log.stdout.split('\x1e')[1:]:
        header, *names = record.strip().splitlines()
        commit, date, _ = header.split('\0')
        entries.update({Path(name).stem: CatalogEntry(date, commit, 'catalog-entry') for name in names if name})
    return entries


def timestamp(value) -> float | None:
    try:
        date = dt.datetime.fromisoformat(value)
        return date.timestamp() if date.tzinfo else None
    except (ValueError, TypeError):
        return None


def modification(value, source: str) -> dict | None:
    at = value if isinstance(value, (int, float)) else timestamp(value)
    return {"at": at, "source": source} if at is not None and math.isfinite(at) else None


def file_modification(path: Path, source: str) -> dict | None:
    try:
        return modification(path.stat().st_mtime, source)
    except OSError:
        return None


def latest_modification(dates) -> dict | None:
    return max((date for date in dates if date is not None), key=lambda date: date["at"], default=None)


def attach_asset_dates(catalog: dict) -> None:
    products = catalog["products"]
    inventory = catalog.get("inventory") or {}
    units = inventory.get("units", {})
    actor_art = {}
    for asset in catalog["assets"].values():
        files = [products[path] for path in asset["products"]]
        full = [product for product in files if product["tier"] == "full"]
        if not full:
            full = [products[source] for product in files
                    if (source := product["provenance"].get("derived_from")) in products]
        files = full or files
        generator = catalog["generators"].get(asset.get("generator"), {})
        receipt = units.get(asset.get("inspection_unit"), {}).get("receipt") or generator
        rendered = (modification(receipt.get("written_at"), "Render receipt")
                    if receipt.get("basis") == "rendered"
                    and any(p["provenance"].get("confidence") == "verified" for p in files)
                    and not any(p["provenance"].get("stale_record") for p in files)
                    else None)
        asset["modified"] = rendered or latest_modification(
            modification(product.get("mtime"), "Image file date") for product in files)
        if not asset.get("tier_copy"):
            for key in asset.get("identities", ()):
                actor_art[key] = latest_modification((actor_art.get(key), asset["modified"]))
    for key, actor in inventory.get("identities", {}).items():
        source = "Render receipt" if actor.get("generated_at_evidence") == "render-receipt" else "Image file date"
        actor["modified"] = modification(actor.get("generated_at"), source) or actor_art.get(key)


def attach(report: dict, prepared: dict, repo: Path) -> None:
    """Attach dates for the browser. Status queries do not read Git history."""
    added = {}
    pack = Path(prepared['pack_root'])
    archive = None
    if (sources.design_history_dir(repo) / 'store.py').is_file():
        from design_history.store import default_store

        archive = default_store()
    catalogs = [pack / source['path'] for source in prepared.get('sources', []) if source.get('schema') == 'character_catalog']
    # Every browsed pack's catalog: ids are one namespace across the hub's packs.
    catalogs += [Path(path) for path in prepared.get('authored_catalogs', [])]
    catalogs = list(dict.fromkeys(path.resolve() for path in catalogs))
    folders = dict.fromkeys(path.parent for path in catalogs if path.parent.name == 'characters')
    dated = [first_added(path, archive=archive) for path in catalogs if path.parent not in folders]
    dated += [first_files(folder) for folder in folders]
    for entries in dated:
        for key, entry in entries.items():
            if key not in added or timestamp(entry.date) < timestamp(added[key].date):
                added[key] = entry
    for actor in report['identities'].values():
        receipts = [(report['units'][uid].get('receipt') or {}) for uid in actor['units']]
        dates = [r['written_at'] for r in receipts if r.get('basis') == 'rendered' and timestamp(r.get('written_at')) is not None]
        entry = added.get(actor['id'])
        actor['added_at'] = entry.date if entry else None
        actor['added_at_commit'] = entry.commit if entry else None
        actor['added_at_evidence'] = entry.evidence if entry else 'unknown'
        actor['generated_at'] = max(dates, key=timestamp) if dates else None
        actor['generated_at_evidence'] = 'render-receipt' if dates else 'unknown'
        if not dates:
            modified = []
            for uid in actor['units']:
                for relative in report['units'][uid].get('required_paths', {}).values():
                    path = Path(relative)
                    if path.suffix.lower() not in ('.png', '.webp', '.svg', '.jpg', '.jpeg'):
                        continue
                    try:
                        modified.append((repo / path).stat().st_mtime)
                    except OSError:
                        continue
            if modified:
                actor['generated_at'] = dt.datetime.fromtimestamp(max(modified), dt.timezone.utc).isoformat()
                actor['generated_at_evidence'] = 'file-mtime'
