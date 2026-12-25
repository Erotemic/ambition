#!/usr/bin/env python3
"""Download the selected library fonts. Generated files stay ignored by Git."""

from __future__ import annotations

import sys as _sys
from pathlib import Path as _Path
_sys.path.insert(0, str(_Path(__file__).resolve().parents[2]))
_sys.path.insert(0, str(_Path(__file__).resolve().parents[2] / "scripts"))

import argparse
import hashlib
import http.client
import json
import re
import sys
import tempfile
import time
import urllib.error
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable

try:
    from rich import print as rich_print
except Exception:  # pragma: no cover - convenience fallback for fresh systems
    rich_print = None


REPO_ROOT = Path(__file__).resolve().parents[2]
from lib.content_libraries import generated_root
DEFAULT_OUT_DIR = generated_root(REPO_ROOT) / "fonts/bundled"
DEFAULT_CACHE_DIR = REPO_ROOT / "target" / "font_download_cache"


@dataclass(frozen=True)
class FontSource:
    name: str
    url: str
    license_name: str
    homepage: str
    extracts: tuple[tuple[str, str], ...]
    license_candidates: tuple[str, ...]
    archive_sha256: str
    # A source whose `url` is one font file, not a zip, names its license
    # file the same way: `archive_sha256` is then the font's own hash.
    license_url: str | None = None
    license_sha256: str | None = None


def font_sources() -> tuple[FontSource, ...]:
    from lib.content_libraries import producer, selected_manifest, relative
    policy = selected_manifest(REPO_ROOT).parent / relative(producer(REPO_ROOT, "fonts")["policy"])
    return tuple(FontSource(**{**row, "extracts": tuple((name, relative(destination)) for name, destination in row["extracts"]),
                              "license_candidates": tuple(row["license_candidates"])})
                 for row in json.loads(policy.read_text()))


def console(message: str) -> None:
    if rich_print is not None:
        rich_print(message)
    else:
        print(strip_rich_markup(message))


def strip_rich_markup(message: str) -> str:
    return re.sub(r"\[/?[A-Za-z0-9_#=:/.,~+ -]+\]", "", message)


def path_link(path: Path) -> str:
    resolved = path.resolve()
    return f"[link=file://{resolved}]{resolved}[/link]"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


#: A connection that sends nothing for this long has stalled: try it again.
#: Without a timeout a stalled read waits forever and prints nothing.
READ_TIMEOUT_SECONDS = 30
ATTEMPTS = 4


def download(url: str, destination: Path, *, force: bool) -> None:
    if destination.exists() and not force:
        console(f"[dim]using cached archive[/dim] {path_link(destination)}")
        return
    destination.parent.mkdir(parents=True, exist_ok=True)
    tmp = destination.with_suffix(destination.suffix + ".tmp")
    for attempt in range(1, ATTEMPTS + 1):
        console(f"[bold]downloading[/bold] {url}" + (f" (attempt {attempt} of {ATTEMPTS})" if attempt > 1 else ""))
        try:
            with urllib.request.urlopen(url, timeout=READ_TIMEOUT_SECONDS) as response, tmp.open("wb") as file:
                copy_with_progress(response, file)
            break
        except urllib.error.HTTPError as error:
            tmp.unlink(missing_ok=True)
            # A 4xx answer will not change on a retry.
            if error.code < 500 or attempt == ATTEMPTS:
                raise SystemExit(f"could not download {url}: HTTP {error.code} {error.reason}")
            console(f"[yellow]retrying[/yellow] {url}: HTTP {error.code}")
        except (urllib.error.URLError, TimeoutError, ConnectionError, http.client.HTTPException) as error:
            tmp.unlink(missing_ok=True)
            if attempt == ATTEMPTS:
                raise SystemExit(f"could not download {url} after {ATTEMPTS} attempts: {error}")
            console(f"[yellow]retrying[/yellow] {url}: {error}")
        time.sleep(2**attempt)
    tmp.replace(destination)
    console(f"[green]wrote[/green] {path_link(destination)}")


def copy_with_progress(response, file) -> None:
    """Copy the body, and say how far it has come at most once a second."""
    total = int(response.headers.get("Content-Length") or 0)
    done, said = 0, time.monotonic()
    while chunk := response.read(1 << 16):
        file.write(chunk)
        done += len(chunk)
        if time.monotonic() - said >= 1.0:
            console(f"  {done / 1e6:.1f} MB" + (f" of {total / 1e6:.1f} MB" if total else ""))
            said = time.monotonic()


def iter_zip_names(zip_file: zipfile.ZipFile) -> Iterable[str]:
    for info in zip_file.infolist():
        if not info.is_dir():
            yield info.filename


def find_zip_member(zip_file: zipfile.ZipFile, basename: str) -> str:
    matches = [name for name in iter_zip_names(zip_file) if Path(name).name == basename]
    if not matches:
        raise FileNotFoundError(f"archive does not contain a file named {basename}")
    matches.sort(key=lambda name: (len(Path(name).parts), name))
    return matches[0]


def write_bytes(destination: Path, data: bytes) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as file:
        temporary = Path(file.name)
        file.write(data)
    temporary.replace(destination)


def extract_member(
    zip_file: zipfile.ZipFile, basename: str, destination: Path, *, force: bool
) -> dict:
    member = find_zip_member(zip_file, basename)
    data = zip_file.read(member)
    if not force and destination.is_file() and destination.read_bytes() == data:
        return {"path": str(destination), "sha256": sha256_file(destination), "status": "kept", "archive_member": member}
    write_bytes(destination, data)
    console(f"[green]font[/green] {member} -> {path_link(destination)}")
    return {
        "path": str(destination),
        "sha256": sha256_file(destination),
        "status": "wrote",
        "archive_member": member,
    }


def copy_license(
    zip_file: zipfile.ZipFile, candidates: Iterable[str], destination: Path
) -> dict | None:
    names = list(iter_zip_names(zip_file))
    for candidate in candidates:
        matches = [name for name in names if Path(name).name == candidate]
        if matches:
            matches.sort(key=lambda name: (len(Path(name).parts), name))
            member = matches[0]
            write_bytes(destination, zip_file.read(member))
            console(f"[green]license[/green] {member} -> {path_link(destination)}")
            return {
                "path": str(destination),
                "sha256": sha256_file(destination),
                "archive_member": member,
            }
    return None


def grab_fonts(out_dir: Path, cache_dir: Path, *, force: bool, dry_run: bool) -> int:
    manifest: dict[str, object] = {
        "version": 1,
        "generated_by": "scripts/regen/grab_font_assets.py",
        "output_dir": str(out_dir),
        "sources": [],
    }
    if dry_run:
        console(
            f"[yellow]dry-run[/yellow] would write fonts under {path_link(out_dir)}"
        )
        for source in font_sources():
            console(f"  - {source.name}: {source.url}")
        return 0

    out_dir.mkdir(parents=True, exist_ok=True)
    cache_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="ambition-fonts-") as _tmp:
        for source in font_sources():
            archive_path = cache_dir / Path(source.url).name
            download(source.url, archive_path, force=force)
            if sha256_file(archive_path) != source.archive_sha256:
                raise ValueError(f"Font archive hash differs from the authored policy: {archive_path}")
            if not source.url.endswith(".zip"):
                manifest["sources"].append(grab_single_file(source, archive_path, out_dir, cache_dir, force=force))
                continue
            source_entry: dict[str, object] = {
                "name": source.name,
                "url": source.url,
                "homepage": source.homepage,
                "license": source.license_name,
                "archive_sha256": sha256_file(archive_path),
                "files": [],
            }
            with zipfile.ZipFile(archive_path) as zip_file:
                for basename, relative_output in source.extracts:
                    font_entry = extract_member(
                        zip_file,
                        basename,
                        out_dir / relative_output,
                        force=force,
                    )
                    source_entry["files"].append(font_entry)
                license_entry = copy_license(
                    zip_file,
                    source.license_candidates,
                    out_dir / "licenses" / f"{safe_name(source.name)}-OFL.txt",
                )
                if license_entry is not None:
                    source_entry["license_file"] = license_entry
                else:
                    console(
                        f"[yellow]warning[/yellow] no license file found in {source.name} archive"
                    )
            manifest["sources"].append(source_entry)

    manifest_path = out_dir / "FONT_ASSET_MANIFEST.json"
    write_bytes(manifest_path, (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode())
    console(f"[green]manifest[/green] {path_link(manifest_path)}")
    return 0


def grab_single_file(source: FontSource, font_path: Path, out_dir: Path, cache_dir: Path, *, force: bool) -> dict:
    """A source that is one font file and its license file, not an archive."""
    if [basename for basename, _ in source.extracts] != [font_path.name] or not source.license_url:
        raise ValueError(f"{source.name}: a single-file source extracts its own file and names a license_url")
    destination = out_dir / source.extracts[0][1]
    data = font_path.read_bytes()
    if force or not destination.is_file() or destination.read_bytes() != data:
        write_bytes(destination, data)
        console(f"[green]font[/green] {font_path.name} -> {path_link(destination)}")
    license_cache = cache_dir / f"{safe_name(source.name)}-{Path(source.license_url).name}"
    download(source.license_url, license_cache, force=force)
    if sha256_file(license_cache) != source.license_sha256:
        raise ValueError(f"Font license hash differs from the authored policy: {license_cache}")
    license_destination = out_dir / "licenses" / f"{safe_name(source.name)}-OFL.txt"
    write_bytes(license_destination, license_cache.read_bytes())
    return {
        "name": source.name,
        "url": source.url,
        "homepage": source.homepage,
        "license": source.license_name,
        "archive_sha256": source.archive_sha256,
        "files": [{"path": str(destination), "sha256": sha256_file(destination), "status": "wrote"}],
        "license_file": {"path": str(license_destination), "sha256": sha256_file(license_destination), "license_url": source.license_url},
    }


def safe_name(name: str) -> str:
    return re.sub(r"[^A-Za-z0-9]+", "-", name).strip("-")


def main(argv: list[str] | None = None) -> int:
    import os
    import subprocess
    arguments = list(sys.argv[1:] if argv is None else argv)
    if not os.environ.get("AMBITION_PRODUCER_WORKER") and not any(arg in {"--help", "-h", "--dry-run"} or arg.startswith("--out-dir") for arg in arguments):
        return subprocess.call([sys.executable, str(REPO_ROOT / "scripts/regen/generate_library_content.py"), "fonts", *arguments])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    parser.add_argument("--cache-dir", type=Path, default=DEFAULT_CACHE_DIR)
    parser.add_argument(
        "--force", action="store_true", help="redownload archives and overwrite fonts"
    )
    parser.add_argument(
        "--dry-run", action="store_true", help="print planned downloads without writing"
    )
    parser.add_argument("--only-missing", "--missing-only", action="store_true", help="keep existing fonts")
    parser.add_argument("--loose", action="store_true", help="keep a possibly stale published font bundle")
    parser.add_argument("--only-possibly-stale", action="store_true", help="rebuild the published bundle on shared-only changes")
    parser.add_argument("--plan", action="store_true", help="show the publication selection")
    parser.add_argument("--check", action="store_true", help="check the freshness of published fonts")
    parser.add_argument("--json", action="store_true", help="print a plan or check as JSON")
    args = parser.parse_args(argv)
    if any((args.loose, args.only_possibly_stale, args.plan, args.check, args.json)):
        parser.error("publication options require the selected library; omit --out-dir and --dry-run")
    if args.only_missing and args.force:
        parser.error("--only-missing cannot be combined with --force")
    return grab_fonts(
        args.out_dir.resolve(),
        args.cache_dir.resolve(),
        force=args.force,
        dry_run=args.dry_run,
    )


if __name__ == "__main__":
    raise SystemExit(main())
