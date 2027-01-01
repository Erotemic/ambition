#!/usr/bin/env python3
"""Compose and verify Ambition's distributable asset tree.

The package contains the game's own files and its selected libraries.
Library files use `__libraries/<id>/...`. Native readers and platform readers
resolve the same declared identities. Contracts verify the packaged bytes.

Declared paths
--------------

A file the content pack lists (``pack.ron``) is read by a typed schema, and
only that schema knows how its asset paths resolve: a music cue joins each
section path to the cue's ``asset_root``, and a music track derives its path
from its id. So the pack's declarations come from the content compiler
(``ambition_content --package-inputs``), never from a pattern match over its
files. The pattern match stays for the manifests no schema owns yet: sheet and
parallax manifests, LDtk worlds, and asset constants in Rust.
For other published music descriptions, the guard reads the playback products
from the report. Their paths start at the description's directory.

A pack asset that is in neither root is reported and the package ships without
it, as the desktop game runs without it. ``--strict-pack-assets`` refuses.

Materialization
---------------

``compose --materialize copy`` (the default) writes real bytes: what a shipped
package must contain, and what the APK/rsync audits then verify.

``compose --materialize link`` writes the identical tree as symlinks into the
source roots. It exists for the served-web development loop, where the composed
tree is 1.1 GB and is re-published on every build of a wasm artifact that took
minutes to compile. A shipped package must never use it: an APK or a Steam Deck
rsync cannot carry a working link out of this checkout, which is why the
no-symlinks rule stays ON for every other consumer.

Policy
------

Materialization does not choose the audit. ``--policy release`` (the default,
and every package's) hashes each selected input and audits the composed tree's
bytes against those digests. ``--policy local`` composes the same selected
file set from metadata: no input is hashed, the tree is checked by membership,
a missing declared input is reported and left out, and the contract it writes
records no digests, so ``audit-tree`` and ``audit-zip`` refuse it.
"""

from __future__ import annotations

import sys as _sys
from pathlib import Path as _Path
_sys.path.insert(0, str(_Path(__file__).resolve().parents[2]))
_sys.path.insert(0, str(_Path(__file__).resolve().parents[1]))

import argparse
import dataclasses
import fnmatch
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile
from collections import defaultdict
from typing import Iterable, Iterator, Sequence


CONTENT_ASSET_ROOT = Path("game/ambition_content/assets")
CONTRACT_VERSION = 1

TEXT_MANIFEST_SUFFIXES = {".ron", ".ldtk", ".json", ".toml", ".yaml", ".yml"}
RUNTIME_ASSET_SUFFIXES = {
    ".bank",
    ".flac",
    ".jpeg",
    ".jpg",
    ".json",
    ".ldtk",
    ".mp3",
    ".ogg",
    ".otf",
    ".png",
    ".ron",
    ".ttf",
    ".wav",
    ".webp",
    ".yaml",
    ".yml",
}

# Runtime-facing field names used in authored RON / Rust catalog fragments.
# Do not scan every string literal: generated audit sidecars legitimately name
# authoring inputs that are not runtime package assets.
DECLARATION_FIELD_RE = re.compile(
    r"(?P<key_quote>[\"']?)(?P<field>spritesheet|manifest|image|asset_path|path|relPath|bgRelPath)"
    r"(?P=key_quote)\s*:\s*(?:Some\s*\(\s*)?\"(?P<value>[^\"\n]+)\""
)
RUST_ASSET_CONST_RE = re.compile(
    r"(?:pub\s+)?(?:const|static)\s+"
    r"(?P<name>[A-Z0-9_]*(?:ASSET|SPRITE|MUSIC|SFX|FONT|WORLD)[A-Z0-9_]*)"
    r"\s*:\s*(?:&'static\s+)?&str\s*=\s*\"(?P<value>[^\"\n]+)\""
)
QUOTED_RUNTIME_PATH_RE = re.compile(
    r"\"(?P<value>[^\"\n]+\.(?:png|jpe?g|webp|ogg|wav|flac|mp3|ttf|otf|bank|ron|ldtk|json|ya?ml))\"",
    re.IGNORECASE,
)

PROVENANCE_SIDECAR_NAMES = {"FONT_ASSET_MANIFEST.json"}

# The content pack's manifest, at the root of the composed view.
PACK_MANIFEST = "pack.ron"
# The content compiler: the content CLI with Ambition's own schemas beside the
# engine's (the generic binary would refuse `ambition_rules` as an unknown
# schema). `AMBITION_CONTENT_BIN` names a built one; the default builds it on
# first use and costs milliseconds after.
CONTENT_COMPILER = (
    "cargo", "run", "--quiet", "-p", "ambition_content_check", "--bin", "ambition_content_check", "--",
)
CONTENT_COMPILER_ENV = "AMBITION_CONTENT_BIN"
PACK_SOURCE_ORIGIN = f"pack-source:{PACK_MANIFEST}"
PACK_ASSET_ORIGIN = "pack-asset:"

COMMON_EXCLUDES = (
    ".git/**",
    ".*",
    "**/.*",
    "*.ipfs",
    "**/*.ipfs",
)
PROFILE_EXCLUDES = {
    # Records of a sheet's build. The runtime reads the sheet and its parts.
    "android": ("**/*_spritesheet.yaml", "**/*_actor.ron"),
    "steamdeck": ("fonts/local/**",),
    # The served-web persona (`build_for_web.sh --served`). Bevy's wasm asset
    # reader fetches `/assets/<path>` over HTTP from the page origin, so the
    # browser wants the SAME composed tree the other packages get — no
    # exclusions, because the page has no local font directory to prefer and
    # nothing here is platform-specific.
    "web": (),
}


class AssetContractError(RuntimeError):
    """A package cannot reproduce the desktop asset view."""


@dataclasses.dataclass
class ContractEntry:
    path: str
    sha256: str | None = None
    size: int | None = None
    origins: set[str] = dataclasses.field(default_factory=set)

    def as_json(self) -> dict[str, object]:
        return {
            "path": self.path,
            "sha256": self.sha256,
            "size": self.size,
            "origins": sorted(self.origins),
        }


@dataclasses.dataclass
class SourceFile:
    path: str
    source: Path
    root_name: str
    # None under the local policy, which does not hash its inputs.
    sha256: str | None
    size: int
    logical_path: str | None = None
    installed_path: str | None = None


@dataclasses.dataclass(frozen=True)
class LibraryPackageFile:
    library: str
    logical: str
    address: str
    source: Path
    package_path: str | None = None


@dataclasses.dataclass
class PackInputs:
    """What the content compiler says the pack needs, as package paths."""

    sources: set[str]
    # Asset path to the content identities that require it.
    assets: dict[str, set[str]]
    libraries: list[Path] = dataclasses.field(default_factory=list)
    library_files: list[LibraryPackageFile] = dataclasses.field(default_factory=list)
    resolved_metadata: set[str] = dataclasses.field(default_factory=set)
    dependencies: dict[str, set[str]] = dataclasses.field(default_factory=dict)


#: `release` hashes every selected input and audits the composed tree's bytes:
#: what a package that leaves this checkout must prove. `local` composes the
#: same selected file set from metadata, checks the tree by membership, and
#: reports missing inputs instead of refusing: a development preview.
POLICIES = ("release", "local")


@dataclasses.dataclass
class AssetContract:
    profile: str
    entries: dict[str, ContractEntry]
    source_roots: tuple[str, ...]
    policy: str = "release"

    def as_json(self) -> dict[str, object]:
        return {
            "version": CONTRACT_VERSION,
            "policy": self.policy,
            "profile": self.profile,
            "source_roots": list(self.source_roots),
            "entries": [self.entries[path].as_json() for path in sorted(self.entries)],
        }

    @classmethod
    def from_json(cls, data: dict[str, object]) -> "AssetContract":
        if data.get("version") != CONTRACT_VERSION:
            raise AssetContractError(
                f"unsupported asset contract version {data.get('version')!r}; "
                f"expected {CONTRACT_VERSION}"
            )
        raw_entries = data.get("entries")
        if not isinstance(raw_entries, list):
            raise AssetContractError("asset contract has no entries list")
        entries: dict[str, ContractEntry] = {}
        for raw in raw_entries:
            if not isinstance(raw, dict) or not isinstance(raw.get("path"), str):
                raise AssetContractError("asset contract contains a malformed entry")
            entry = ContractEntry(
                path=raw["path"],
                sha256=raw.get("sha256") if isinstance(raw.get("sha256"), str) else None,
                size=raw.get("size") if isinstance(raw.get("size"), int) else None,
                origins=set(raw.get("origins", [])) if isinstance(raw.get("origins"), list) else set(),
            )
            entries[entry.path] = entry
        roots = data.get("source_roots", [str(CONTENT_ASSET_ROOT)])
        if not isinstance(roots, list):
            raise AssetContractError("asset contract source_roots is malformed")
        return cls(
            profile=str(data.get("profile", "unknown")),
            entries=entries,
            source_roots=tuple(map(str, roots)),
            policy=str(data.get("policy", "release")),
        )


def sha256_path(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def matches_any(path: str, patterns: Sequence[str]) -> bool:
    return any(fnmatch.fnmatchcase(path, pattern) for pattern in patterns)


def profile_excludes(profile: str) -> tuple[str, ...]:
    try:
        return tuple(COMMON_EXCLUDES) + tuple(PROFILE_EXCLUDES[profile])
    except KeyError as error:
        raise AssetContractError(f"unknown package profile: {profile}") from error


def normalize_package_path(raw: str, *, relative_to: str | None = None) -> str | None:
    value = raw.strip().replace("\\", "/")
    if not value or value.startswith(("http://", "https://", "ipfs://", "embedded://")):
        return None
    if value.startswith("content://"):
        value = "__libraries/" + value[len("content://"):]
    if value.startswith("game://"):
        value = value[len("game://") :]
    if value.startswith("assets/"):
        value = value[len("assets/") :]
    # Some generated manifests record a source root prefix because they were
    # written from a repo-relative path. Those are the very roots being
    # composed, so strip them rather than hunting for the prefix in the package.
    for root in (CONTENT_ASSET_ROOT,):
        prefix = root.as_posix() + "/"
        if value.startswith(prefix):
            value = value[len(prefix) :]
            break
    if re.match(r"^[A-Za-z][A-Za-z0-9+.-]*://", value):
        return None
    if value.startswith("/") or re.match(r"^[A-Za-z]:/", value):
        raise AssetContractError(f"absolute asset path is not package-safe: {raw!r}")

    base = PurePosixPath(relative_to).parent if relative_to else PurePosixPath()
    if value.startswith(("./", "../")):
        parts = list(base.parts)
        for part in PurePosixPath(value).parts:
            if part in ("", "."):
                continue
            if part == "..":
                if not parts:
                    raise AssetContractError(
                        f"asset path escapes the package root: {raw!r} from {relative_to!r}"
                    )
                parts.pop()
            else:
                parts.append(part)
        normalized = PurePosixPath(*parts)
    else:
        normalized = PurePosixPath(value)

    if any(part in ("", ".", "..") for part in normalized.parts):
        raise AssetContractError(f"non-normalized package asset path: {raw!r}")
    result = normalized.as_posix()
    if not result or result == ".":
        raise AssetContractError(f"empty package asset path after normalization: {raw!r}")
    return result


def is_runtime_asset_path(value: str) -> bool:
    clean = value.split("?", 1)[0].split("#", 1)[0]
    return PurePosixPath(clean).suffix.lower() in RUNTIME_ASSET_SUFFIXES


def iter_regular_files(root: Path, *, excludes: Sequence[str]) -> Iterator[tuple[str, Path]]:
    if not root.is_dir():
        raise AssetContractError(f"asset source root does not exist: {root}")
    for current, dirnames, filenames in os.walk(root, topdown=True, followlinks=False):
        current_path = Path(current)
        kept_dirs: list[str] = []
        for dirname in sorted(dirnames):
            path = current_path / dirname
            rel = path.relative_to(root).as_posix()
            if path.is_symlink() or matches_any(rel + "/", excludes) or matches_any(rel, excludes):
                continue
            kept_dirs.append(dirname)
        dirnames[:] = kept_dirs
        for filename in sorted(filenames):
            path = current_path / filename
            rel = path.relative_to(root).as_posix()
            if matches_any(rel, excludes):
                continue
            # A SYMLINKED FILE IS PACKAGED BY ITS CONTENT, NOT SKIPPED.
            #
            # Two views derived from one broken enumeration cannot disagree.
            #
            # Following the link is correct and keeps the output invariant: the
            # PACKAGE must contain no symlinks (enforced separately, on the
            # destination), and copying through a link satisfies that by writing
            # real bytes. `is_file()` already follows links, so a dangling one —
            # the deliberate signal that the map submodule is not checked out —
            # still raises below instead of vanishing.
            if path.is_symlink() and path.is_dir():
                continue
            if not path.is_file():
                raise AssetContractError(
                    f"unsupported non-regular asset entry: {path}"
                    + (
                        "\n  this is a DANGLING SYMLINK. Its target is missing —"
                        " run `git submodule update --init --recursive`."
                        if path.is_symlink()
                        else ""
                    )
                )
            yield rel, path


def assert_no_case_collisions(paths: Iterable[str], *, label: str) -> None:
    by_folded: dict[str, list[str]] = defaultdict(list)
    for path in paths:
        by_folded[path.casefold()].append(path)
    collisions = [values for values in by_folded.values() if len(set(values)) > 1]
    if collisions:
        lines = [f"case-colliding paths in {label}:"]
        for values in collisions:
            lines.append("  - " + " <> ".join(sorted(set(values))))
        raise AssetContractError("\n".join(lines))


def collect_source_files(
    repo: Path, profile: str, *, full_quality_only: bool = False
) -> dict[str, SourceFile]:
    return collect_sources_and_inputs(repo, profile, full_quality_only=full_quality_only)[0]


def collect_sources_and_inputs(
    repo: Path, profile: str, *, pack_root: Path | None = None, policy: str = "release",
    full_quality_only: bool = False, selected_files: set[str] | None = None,
) -> tuple[dict[str, SourceFile], PackInputs | None]:
    excludes = profile_excludes(profile)
    root = pack_root or repo / CONTENT_ASSET_ROOT
    by_path: dict[str, SourceFile] = {}

    def add(logical: str, path: Path, owner: str, alias: str | None = None,
            installed: str | None = None) -> None:
        if matches_any(alias or logical, excludes):
            return
        if logical in by_path:
            raise AssetContractError(f"Two owners of {logical!r}: {by_path[logical].source} and {path}")
        if not path.is_file():
            raise AssetContractError(f"Selected asset is not a regular file: {path}")
        digest = sha256_path(path) if policy == "release" and selected_files is None else None
        if installed is not None and digest is not None and PurePosixPath(installed).stem != digest:
            raise AssetContractError(f"Selected PNG differs from its published digest: {path}")
        by_path[logical] = SourceFile(logical, path, owner, digest, path.stat().st_size, alias, installed)

    for logical, path in iter_regular_files(root, excludes=excludes):
        add(logical, path, source_relative_path(repo, root))
    inputs = read_pack_inputs(repo, by_path, profile=profile)
    from lib.content_libraries import read_libraries
    try:
        libraries = read_libraries(inputs.libraries if inputs else [])
        publications = {}
        for name, library in libraries.items():
            selected = library.selection()
            publications[name] = selected["files"] if selected is not None else {}
            # Stricter than the runtime, which runs without a store's products:
            # a package of a library whose store published nothing has none to ship.
            if problem := library.publication_problem(selected):
                if policy == "release":
                    raise AssetContractError(problem)
                print(f"asset contract WARNING (local): {problem}; composing its other files", file=sys.stderr)
        for file in inputs.library_files if inputs else []:
            if selected_files is not None and file.logical not in selected_files:
                continue
            if matches_any(file.logical, excludes):
                continue
            library = libraries[file.library]
            if full_quality_only:
                member = publications[file.library].get(file.logical)
                tier = member["tier"] if member is not None else library.loose_quality_tier(file.logical, file.source)
                if tier != "full":
                    continue
            address = normalize_package_path(file.address)
            logical = normalize_package_path(f"content://{file.library}/{file.logical}")
            if address is None or logical is None:
                raise AssetContractError(f"Invalid selected library member: {file}")
            installed = file.package_path if file.package_path != address else None
            if installed is not None and not (
                file.logical.endswith(".png")
                and re.fullmatch(rf"__libraries/{re.escape(file.library)}/__art/objects/[0-9a-f]{{64}}\.png", installed)
            ):
                raise AssetContractError(f"Invalid installed path for selected library member: {file}")
            add(address, file.source, source_relative_path(repo, library.path.parent), logical, installed)
    except (ValueError, OSError) as error:
        raise AssetContractError(str(error)) from error
    assert_no_case_collisions(by_path, label="selected content")
    return by_path, inputs


def package_sources(sources: dict[str, SourceFile], *, policy: str = "release") -> dict[str, SourceFile]:
    """Store each published PNG payload once, after logical selection."""
    packaged: dict[str, SourceFile] = {}
    for path, item in sources.items():
        installed = item.installed_path or path
        previous = packaged.get(installed)
        if previous is None:
            packaged[installed] = item
        elif (
            item.installed_path is None or previous.installed_path is None
            or item.size != previous.size
            or (policy == "release"
                and (item.sha256 or sha256_path(item.source)) != (previous.sha256 or sha256_path(previous.source)))
        ):
            raise AssetContractError(f"Different sources for {installed}: {previous.source} and {item.source}")
    assert_no_case_collisions(packaged, label="installed asset tree")
    return packaged


def resolve_declarations(declarations: dict[str, set[str]], files: dict[str, SourceFile]) -> dict[str, set[str]]:
    resolved: dict[str, set[str]] = defaultdict(set)
    # Each library file under the name a declaration uses, indexed once: a
    # scan of every file per declaration was most of a compose's time.
    library_aliases: dict[str, list[str]] = defaultdict(list)
    scoped_aliases: dict[str, str] = {}
    for packaged, source in files.items():
        logical = source.logical_path or packaged
        parts = logical.split("/", 2)
        if len(parts) == 3 and parts[0] == "__libraries":
            library_aliases[parts[2]].append(packaged)
            scoped_aliases[logical] = packaged
    for path, origins in declarations.items():
        # The compiler names pack sources relative to their own pack.
        if PACK_SOURCE_ORIGIN in origins:
            resolved[scoped_aliases.get(path, path)].add(PACK_SOURCE_ORIGIN)
            origins = origins - {PACK_SOURCE_ORIGIN}
            if not origins:
                continue
        aliases = library_aliases.get(path, [])
        owners = sorted(set(([path] if path in files else []) + aliases
                            + ([scoped_aliases[path]] if path in scoped_aliases else [])))
        if not path.startswith("__libraries/") and len(owners) > 1:
            raise AssetContractError(f"Ambiguous asset {path!r}; use a content:// reference: {owners}")
        resolved[owners[0] if len(owners) == 1 else path].update(origins)
    return resolved


def source_relative_path(repo: Path, source: Path) -> str:
    try:
        return source.relative_to(repo).as_posix()
    except ValueError:
        return source.as_posix()


def add_declaration(
    declarations: dict[str, set[str]],
    raw: str,
    origin: str,
    *,
    relative_to: str | None = None,
    resolve_plain_relative_to: str | None = None,
) -> None:
    if not is_runtime_asset_path(raw):
        return
    value = raw
    # A declaration with no directory component names a file beside its own
    # manifest. Reading it as package-root-relative would look for the sibling
    # at the top of the tree, where emitted sheets and layers never live.
    if resolve_plain_relative_to is not None and not re.search(r"[\\/]", value):
        value = f"./{value}"
        relative_to = resolve_plain_relative_to
    library_scope = None
    if relative_to and relative_to.startswith("__libraries/") and not re.match(r"^[A-Za-z][A-Za-z0-9+.-]*://", raw):
        library_scope = "/".join(PurePosixPath(relative_to).parts[:2])
        if "/" in value and not value.startswith(("./", "../")):
            value = f"{library_scope}/{value}"
    normalized = normalize_package_path(value, relative_to=relative_to)
    if normalized is not None and library_scope and not normalized.startswith(library_scope + "/"):
        raise AssetContractError(f"asset reference leaves its library: {raw!r} from {relative_to!r}")
    if normalized is None:
        return
    declarations[normalized].add(origin)


def read_pack_inputs(repo: Path, source_files: dict[str, SourceFile], *, profile: str) -> PackInputs | None:
    """Ask the content compiler which files the content pack needs.

    `None` when the composed view holds no pack. The compiler does not check
    that the assets exist (`--no-asset-check`): this guard checks that itself,
    against the view its profile ships.
    """
    manifest = source_files.get(PACK_MANIFEST)
    if manifest is None:
        return None
    command = shlex.split(os.environ.get(CONTENT_COMPILER_ENV, "")) or list(CONTENT_COMPILER)
    command += [str(manifest.source.parent), "--no-asset-check", "--package-inputs"]
    print(
        f"asset contract: asking the content compiler what {PACK_MANIFEST} needs "
        "(the first run builds it)",
        file=sys.stderr,
    )
    try:
        env = dict(os.environ)
        env.pop("AMBITION_PACKAGE_ASSET_PROFILE", None)
        if profile == "android":
            env["AMBITION_PACKAGE_ASSET_PROFILE"] = profile
        result = subprocess.run(command, cwd=repo, stdout=subprocess.PIPE, text=True, env=env)
    except OSError as error:
        raise AssetContractError(
            f"cannot run the content compiler ({command[0]}): {error}\n"
            f"It says which assets {PACK_MANIFEST} needs. Set {CONTENT_COMPILER_ENV} to a built "
            "`ambition_content` to use one without cargo."
        ) from error
    if result.returncode != 0:
        raise AssetContractError(
            f"the content compiler refused {manifest.source} (exit {result.returncode}); "
            "its report is above. The game compiles the same pack when it starts.\n"
            f"  ran: {shlex.join(command)}"
        )
    inputs = PackInputs(sources=set(), assets={})
    for line in result.stdout.splitlines():
        kind, _, rest = line.partition("\t")
        if kind == "file":
            row = json.loads(rest)
            inputs.library_files.append(LibraryPackageFile(
                row["library"], row["logical"], row["address"], Path(row["source"]), row["package_path"],
            ))
            continue
        raw, *required_by = rest.split("\t")
        if kind == "library":
            inputs.libraries.append(manifest.source.parent / raw)
            continue
        path = normalize_package_path(raw) if raw else None
        if kind == "source" and path:
            inputs.sources.add(path)
        elif kind == "metadata" and path:
            inputs.resolved_metadata.add(path)
        elif kind == "dependency" and path:
            inputs.dependencies.setdefault(path, set()).update(required_by)
        elif kind == "asset" and path:
            inputs.assets.setdefault(path, set()).update(required_by)
        else:
            raise AssetContractError(f"unreadable line from the content compiler: {line!r}")
    return inputs


def music_product_paths(report: str, manifest: str) -> list[str] | None:
    """Read the product paths in a published music playback description."""
    try:
        playback = json.loads(report).get("music_playback")
        if playback is None:
            return None
        directory = PurePosixPath(manifest).parent
        return [
            (directory / product["path"]).as_posix()
            for section in playback["sections"]
            for product in section["products"]
        ]
    except (AttributeError, KeyError, TypeError, ValueError) as error:
        raise AssetContractError(f"cannot read music product paths from {manifest}: {error}") from error


def scan_manifest_declarations(
    repo: Path, source_files: dict[str, SourceFile], pack: PackInputs | None = None,
    *, source_root: Path | None = None,
) -> dict[str, set[str]]:
    declarations: dict[str, set[str]] = defaultdict(set)
    # A pack file is its schema's to read; see "Declared paths" above.
    pack_owned = set() if pack is None else pack.sources | pack.resolved_metadata | {PACK_MANIFEST}

    # Authored package manifests. Scan only runtime-facing fields rather than
    # arbitrary string literals, so generator/audit sidecars may name source
    # inputs without turning those inputs into shipped runtime dependencies.
    for rel, source_file in source_files.items():
        logical = source_file.logical_path or rel
        suffix = PurePosixPath(logical).suffix.lower()
        if suffix not in TEXT_MANIFEST_SUFFIXES or logical in pack_owned or rel in pack_owned:
            continue
        # Actor sidecars describe authoring intent. The runtime reads the sheet
        # and part metadata; a sidecar can name a nominal image with no pixels.
        if logical.endswith("_actor.ron") or PurePosixPath(rel).name in PROVENANCE_SIDECAR_NAMES:
            continue
        try:
            text = source_file.source.read_text(encoding="utf8")
        except UnicodeDecodeError:
            continue
        if logical.endswith(".adaptive_manifest.json"):
            products = music_product_paths(text, logical)
            if products is not None:
                # Products use the logical directory of the playback description.
                # The outer report can name files for review.
                for path in products:
                    add_declaration(declarations, path, f"manifest:{rel}:{MUSIC_PLAYBACK_FIELD}")
                continue
        sheet_manifest = logical.endswith("_spritesheet.ron") or logical.endswith("_portraits.ron")
        for match in DECLARATION_FIELD_RE.finditer(text):
            raw = match.group("value")
            # Pictures for the LDtk editor: the game does not read these fields.
            if suffix == ".ldtk" and match.group("field") in ("relPath", "bgRelPath") and "editor_art/" in raw:
                continue
            # A map writes `tiles/cave.png` for a picture in a folder beside it.
            if suffix == ".ldtk" and match.group("field") in ("relPath", "bgRelPath") and not re.match(r"[/\\.]|[A-Za-z][\w+.-]*:", raw):
                raw = f"./{raw}"
            line = text.count("\n", 0, match.start()) + 1
            add_declaration(
                declarations,
                raw,
                f"manifest:{rel}:{line}:{match.group('field')}",
                relative_to=logical,
                resolve_plain_relative_to=logical,
            )
        if sheet_manifest:
            # Multi-page sheet manifests place secondary images in a list, not
            # under a named field captured by DECLARATION_FIELD_RE.
            for match in QUOTED_RUNTIME_PATH_RE.finditer(text):
                raw = match.group("value")
                if PurePosixPath(raw).suffix.lower() != ".png":
                    continue
                line = text.count("\n", 0, match.start()) + 1
                add_declaration(
                    declarations,
                    raw,
                    f"sheet:{rel}:{line}",
                    relative_to=logical,
                    resolve_plain_relative_to=logical,
                )

    # Provider catalogs can be compile-time raw RON strings in Rust rather than
    # loose files. Scan production source only, and only explicit asset fields
    # and asset-named constants.
    game_root = source_root or repo / "game"
    if game_root.is_dir():
        sources = game_root.rglob("*.rs") if source_root else game_root.glob("*/src/**/*.rs")
        for source in sorted(sources):
            rel_source = source_relative_path(repo, source)
            parts = source.relative_to(game_root).parts
            # A `*_tests.rs` file is a `#[cfg(test)]` module in a file of its own
            # (`#[path = "..._tests.rs"]` or `mod ..._tests;`): its own text
            # carries no `#[cfg(test)]` for the cut below to find.
            if "tests" in parts or source.name == "tests.rs" or source.name.endswith("_tests.rs"):
                continue
            text = source.read_text(encoding="utf8")
            # Inline unit-test fixtures often use realistic field names with
            # intentionally fake paths. Production modules place their cfg(test)
            # module at the end, so exclude that suffix from package declarations.
            cfg_test = re.search(r"(?m)^\s*#\[cfg\(test\)\]", text)
            if cfg_test is not None:
                text = text[: cfg_test.start()]
            for regex in (DECLARATION_FIELD_RE, RUST_ASSET_CONST_RE):
                for match in regex.finditer(text):
                    raw = match.group("value")
                    line = text.count("\n", 0, match.start()) + 1
                    label = match.groupdict().get("field") or match.groupdict().get("name") or "asset"
                    add_declaration(
                        declarations,
                        raw,
                        f"rust:{rel_source}:{line}:{label}",
                    )

    if pack is not None:
        for path in pack.sources:
            declarations[path].add(PACK_SOURCE_ORIGIN)
        for path, metadata in pack.dependencies.items():
            declarations[path].update(f"metadata:{source}" for source in metadata)
        for path, required_by in pack.assets.items():
            declarations[path].update(PACK_ASSET_ORIGIN + content_id for content_id in sorted(required_by))

    return declarations


def report_absent_pack_assets(absent: Sequence[ContractEntry]) -> None:
    lines = [
        f"asset contract WARNING: the content pack names {len(absent)} asset(s) that are in "
        "neither asset root. This package ships without them, as the desktop game runs "
        "without them:",
    ]
    for entry in sorted(absent, key=lambda item: item.path):
        lines.append(f"  - {entry.path}")
        for origin in sorted(entry.origins):
            lines.append(f"      required by {origin[len(PACK_ASSET_ORIGIN):]}")
    lines.append(
        "Generated assets are rendered by ./scripts/regen/assets.sh. "
        "`compose --strict-pack-assets` refuses instead of reporting."
    )
    print("\n".join(lines), file=sys.stderr)


def android_replaced_images(
    files: dict[str, SourceFile], declarations: dict[str, set[str]], pack: PackInputs,
) -> set[str]:
    """Find full-size pages that Android can replace at every supported scale."""
    tiers = ("half", "quarter", "potato")
    selected = {item.logical_path: path for path, item in files.items() if item.logical_path}
    page_tables = {owner for owners in pack.dependencies.values() for owner in owners}

    def variants(logical: str):
        root, tail = logical.split("/full/", 1)
        return (f"{root}/{tier}/{tail}" for tier in tiers)

    def address(logical: str) -> str:
        return "content://" + logical.removeprefix("__libraries/")

    def complete(table: str) -> bool:
        # A smaller atlas can have a different page count. A parts-only sheet
        # can have no sheet pages at all. The compiler reads each page list.
        return all(
            selected.get(variant) in pack.resolved_metadata
            and (address(table) not in page_tables or address(variant) in page_tables)
            for variant in variants(table)
        )

    scaled_tables = set()
    for logical, path in selected.items():
        if not logical.endswith("_spritesheet.ron") or path not in pack.resolved_metadata:
            continue
        relative = logical.split("/", 2)[2]
        if not relative.startswith("sprites/full/"):
            continue
        owners = pack.assets.get(relative, set()) | pack.assets.get(logical, set())
        # The pack names character sheets. A prop or an effect names its sheet by
        # target, so it has no owner here. Each of these loaders takes the texture
        # scale of the device. Another owner can ask for the page itself.
        if not all(":character/" in owner for owner in owners):
            continue
        parts = logical.removesuffix("_spritesheet.ron") + "_parts.ron"
        tables = [logical, parts] if parts in selected else [logical]
        if all(map(complete, tables)):
            scaled_tables.update("metadata:" + address(table) for table in tables)

    replaced = set()
    for logical, path in selected.items():
        if not logical.endswith(".png"):
            continue
        origins = declarations.get(path, set())
        relative = logical.split("/", 2)[2]
        if relative.startswith("sprites/full/"):
            # A direct image reference or a second unscaled table needs the original.
            if origins and origins <= scaled_tables:
                replaced.add(path)
        elif relative.startswith("backgrounds/parallax_layers/full/") and not origins:
            if all(variant in selected for variant in variants(logical)):
                replaced.add(path)
    return replaced


# A game that reads the parts of a song by name says so in its data: a song of
# the rhythm game, a piece that a band plays in a tavern.
SONG_BY_NAME_RE = re.compile(r"\b(?:cue|song)\s*:\s*\"(?P<song>[a-z0-9_]+)\"")
MUSIC_PART_RE = re.compile(r"audio/music/generated/(?P<song>[^/]+)/playback/[^/]+/[^/]+\.ogg$")
MUSIC_PLAYBACK_FIELD = "music_playback.sections.products.path"


def songs_played_in_parts(repo: Path) -> set[str]:
    """The songs whose parts a game's own data asks for by name."""
    return {
        match.group("song")
        for data in sorted(repo.glob("game/*/assets/**/*.ron"))
        for match in SONG_BY_NAME_RE.finditer(data.read_text(encoding="utf8", errors="replace"))
    }


def unplayed_music_parts(
    files: dict[str, SourceFile], declarations: dict[str, set[str]], played: set[str],
) -> set[str]:
    """The separate parts of the songs that play only as a whole.

    Each song is published as its whole mix and as the parts of each section. A
    part is played by a music cue, which the pack asks for, or by a game that names
    its song (`songs_played_in_parts`). The song's own description names every
    part, so it alone is no reason to ship one. A song with one played part
    keeps them all.
    """
    parts: dict[str, set[str]] = defaultdict(set)
    kept = set(played)
    for path, item in files.items():
        match = MUSIC_PART_RE.search(item.logical_path or "")
        if match is None:
            continue
        parts[match["song"]].add(path)
        if any(not origin.endswith(MUSIC_PLAYBACK_FIELD) for origin in declarations.get(path, ())):
            kept.add(match["song"])
    return {path for song, paths in parts.items() if song not in kept for path in paths}


# Whole-figure sheets of a boss that the game draws from separate bodies: GNU-ton,
# his giant and its fist each have a sheet of their own. The art tools read these.
ART_TOOL_SHEET_RE = re.compile(r"/gnu_ton_boss/(?:gnu_ton_boss|giant_gnu_hands)_spritesheet(?:[._]\d+)?\.png$")


def art_tool_sheets(files: dict[str, SourceFile]) -> set[str]:
    """The pages that no game loads. Their tables stay in the binary."""
    return {path for path, item in files.items() if ART_TOOL_SHEET_RE.search(item.logical_path or "")}


SHEET_PAGE_RE = re.compile(r"(?P<base>.*/sprites/)(?P<tier>full|half|quarter|potato)/(?P<target>[^/]+)_spritesheet(?:[._]\d+)?\.png$")


def sheets_loaded_by_target(repo: Path, pack: PackInputs) -> set[str]:
    """These loaders can request a whole figure even when it has parts."""
    names = {
        name
        for data in sorted(repo.glob("game/*/assets/data/**/*.ron"))
        if "sheets" in data.name or data.parent.name.endswith("sheets")
        for name in re.findall(r'"([a-z0-9_]+)"', data.read_text(encoding="utf8", errors="replace"))
    }

    # A boss can name the character that supplies its sheet. The three names
    # can differ, as they do for the prize car in the hotel.
    targets = names.copy()
    for path, owners in pack.assets.items():
        if path.endswith("_spritesheet.ron") and any(
            owner.partition(":character/")[2] in names for owner in owners
        ):
            targets.add(PurePosixPath(path).name.removesuffix("_spritesheet.ron"))
    return targets


def sheets_drawn_from_parts(
    files: dict[str, SourceFile], declarations: dict[str, set[str]], by_target: set[str],
) -> set[str]:
    """The whole-figure pages of the characters that the game draws from parts.

    A character whose flipbook leaves no row to the sheet is realized from its
    part pages alone (`parts_only_realization`), and its sheet is not loaded. A
    tier with no part table is drawn from the sheet, so it keeps its pages, and
    so does a page that something asks for itself (an icon).
    """
    logical = {item.logical_path: item for item in files.values() if item.logical_path}
    whole: dict[str, bool] = {}

    def from_parts(table: str) -> bool:
        if table not in whole:
            item = logical.get(table)
            text = item.source.read_text(encoding="utf8") if item else ""
            whole[table] = bool(text) and "realize: Baked" not in text and not re.search(r"baked_clips: \[\s*\"", text)
        return whole[table]

    unused = set()
    for path, item in files.items():
        page = SHEET_PAGE_RE.match(item.logical_path or "")
        if page is None or page["target"] in by_target:
            continue
        if any(not origin.startswith("metadata:") for origin in declarations.get(path, ())):
            continue
        tables = {f"{page['base']}{tier}/{page['target']}_parts.ron" for tier in ("full", page["tier"])}
        if all(map(from_parts, tables)):
            unused.add(path)
    return unused


def embedded_sprite_tables(files: dict[str, SourceFile]) -> set[str]:
    """The sprite tables of a library. The app holds each one in its binary
    (`ambition_content_pack::embed`), and `SheetTexts` reads only those: a
    library with no embedded table is an error there, not a read of the package.
    """
    suffixes = ("_spritesheet.ron", "_parts.ron", "_body_rig.ron", "_portraits.ron")
    return {
        path for path, item in files.items()
        if item.logical_path and item.logical_path.split("/", 2)[2].startswith("sprites/")
        and item.logical_path.endswith(suffixes)
    }


def check_slice_media(plan: dict, policy: str) -> None:
    """Compare the authored requests with the files and bank entries that the finder found."""
    files = set(plan["files"])
    missing = []

    def require(product: str, owner: str, command: str, available) -> None:
        if product not in available:
            missing.append(f"{owner} needs {product} (run ./scripts/regen/{command})")

    registered = set(plan["registered_backdrops"])
    for source, room in plan["backdrops"].items():
        for tier in ("full", "half", "quarter", "potato"):
            path = source.replace("/full/", f"/{tier}/", 1)
            command = "backgrounds.sh --only-missing" if tier == "full" else "quality_variants.sh"
            require(path, room, command, files)
            if path in files and path not in registered:
                missing.append(f"{room} needs a background.parallax catalog entry for {path}")
    for cue, room in plan["required_sounds"].items():
        require(cue, room, "sfx.sh", plan["sounds"])
    for product, owner in plan["required_music"].items():
        require(product, owner, "music.sh", files)
    if missing:
        message = "Missing demo media:\n" + "\n".join(missing)
        if policy == "release":
            raise AssetContractError(message)
        print("asset contract WARNING (local): " + message, file=sys.stderr)


def build_contract(
    repo: Path,
    profile: str,
    *,
    strict_pack_assets: bool = False,
    pack_root: Path | None = None,
    policy: str = "release",
    slice_inputs: Path | None = None,
) -> tuple[AssetContract, dict[str, SourceFile]]:
    if policy not in POLICIES:
        raise AssetContractError(f"unknown composition policy: {policy}")
    repo = repo.resolve()
    keep = None
    if slice_inputs is not None:
        plan = json.loads(slice_inputs.read_text(encoding="utf8"))
        if profile != "web" or plan.get("schema") != "ambition.slice.inputs.v1":
            raise AssetContractError("a slice needs a web pack and ambition.slice.inputs.v1")
        keep = set(plan["files"])
        check_slice_media(plan, policy)
    source_files, pack = collect_sources_and_inputs(
        repo, profile, pack_root=pack_root, policy=policy, selected_files=keep,
    )
    if keep is not None:
        if pack is None:
            raise AssetContractError("a slice needs a content pack")
        # A manifest outside the demo cannot request products for the demo.
        source_files = {
            path: item for path, item in source_files.items()
            if item.logical_path or path.startswith("worlds/") or path in pack.sources or path == PACK_MANIFEST
        }
        # The compiler also reports sheets and assets from other rooms.
        selected = keep | set(source_files) | {item.logical_path for item in source_files.values()}
        pack = dataclasses.replace(
            pack,
            assets={path: owners for path, owners in pack.assets.items() if path in selected},
            dependencies={
                path: owners for path, owners in pack.dependencies.items()
                if any(normalize_package_path(owner) in selected for owner in owners)
            },
        )
    source_root = pack_root.parent / "src" if pack_root is not None else None
    declarations = resolve_declarations(
        scan_manifest_declarations(repo, source_files, pack, source_root=source_root), source_files
    )
    entries: dict[str, ContractEntry] = {}

    for rel, item in source_files.items():
        entries[rel] = ContractEntry(
            path=rel,
            sha256=item.sha256,
            size=item.size,
            origins={f"source:{item.root_name}:{source_relative_path(repo, item.source)}"},
        )
    for rel, origins in declarations.items():
        entry = entries.setdefault(rel, ContractEntry(path=rel))
        entry.origins.update(origins)

    missing_source = [entry for entry in entries.values() if entry.path not in source_files]
    if not strict_pack_assets:
        # An asset only the pack asks for is the pack's to miss: the compiler
        # warns about it on a development checkout and so does this.
        absent = [
            entry
            for entry in missing_source
            if all(origin.startswith(PACK_ASSET_ORIGIN) for origin in entry.origins)
        ]
        if absent:
            report_absent_pack_assets(absent)
            for entry in absent:
                del entries[entry.path]
            missing_source = [entry for entry in missing_source if entry.path in entries]
    if missing_source:
        lines = [
            "runtime-declared assets are absent from the composed desktop source roots:",
        ]
        for entry in sorted(missing_source, key=lambda item: item.path):
            lines.append(f"  - {entry.path}")
            for origin in sorted(entry.origins):
                lines.append(f"      declared by {origin}")
        if policy == "release":
            raise AssetContractError("\n".join(lines))
        # A preview runs as the desktop game does: without what is not made.
        print("asset contract WARNING (local): " + "\n".join(lines)
              + "\nThe preview is composed without them; a release package refuses.", file=sys.stderr)
        for entry in missing_source:
            del entries[entry.path]

    # Select before deduplication. A retained image can share an omitted image's bytes.
    if slice_inputs is not None:
        found = set()
        for path, item in source_files.items():
            if item.logical_path:
                logical = item.logical_path.split("/", 2)[2]
                found.add(logical)
                if logical in plan["assets"] and logical.endswith(".png"):
                    # The held item loader requests the image at its exact path.
                    origin = f"slice:{plan['assets'][logical]}"
                    declarations.setdefault(path, set()).add(origin)
                    entries[path].origins.add(origin)
                if logical in plan["required_music"]:
                    origin = f"slice:{plan['required_music'][logical]}"
                    declarations.setdefault(path, set()).add(origin)
                    entries[path].origins.add(origin)
                if logical == "audio/sfx.bank":
                    from tools.ambition_sfx_pack.pack import select_bank
                    bank = repo / "target/web-demos/banks" / (sha256_path(slice_inputs) + ".bank")
                    bank.parent.mkdir(parents=True, exist_ok=True)
                    select_bank(item.source, bank, set(plan["sounds"]))
                    item.source = bank
                    item.size = entries[path].size = bank.stat().st_size
                    entries[path].origins.add("slice:sound cues")
        if missing := keep - found:
            raise AssetContractError(f"missing slice inputs: {sorted(missing)[:10]}")
    if (profile == "android" or slice_inputs is not None) and pack is not None:
        unused = unplayed_music_parts(source_files, declarations, songs_played_in_parts(repo))
        for path in (android_replaced_images(source_files, declarations, pack) | embedded_sprite_tables(source_files)
                     | art_tool_sheets(source_files) | unused
                     | sheets_drawn_from_parts(source_files, declarations, sheets_loaded_by_target(repo, pack))):
            del source_files[path]
            del entries[path]
    if slice_inputs is not None and policy == "release":
        # Hash only the selected bytes. The bank now contains the selected cues.
        for path, item in source_files.items():
            item.sha256 = entries[path].sha256 = sha256_path(item.source)
            if item.installed_path and PurePosixPath(item.installed_path).stem != item.sha256:
                raise AssetContractError(f"Selected PNG differs from its published digest: {item.source}")
    packaged_files = package_sources(source_files, policy=policy)
    installed_entries: dict[str, ContractEntry] = {}
    for rel, entry in entries.items():
        item = source_files[rel]
        installed = item.installed_path or rel
        if installed in installed_entries:
            installed_entries[installed].origins.update(entry.origins)
        else:
            entry.path = installed
            installed_entries[installed] = entry
    contract = AssetContract(
        profile=profile,
        entries=installed_entries,
        source_roots=tuple(sorted({item.root_name for item in source_files.values()})),
        policy=policy,
    )
    return contract, packaged_files


def write_json_atomic(path: Path, data: dict[str, object]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", encoding="utf8", dir=path.parent, delete=False) as file:
        json.dump(data, file, indent=2, sort_keys=True)
        file.write("\n")
        temporary = Path(file.name)
    temporary.replace(path)


def write_hash_manifest(path: Path, contract: AssetContract) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = []
    for rel in sorted(contract.entries):
        entry = contract.entries[rel]
        if entry.sha256 is None:
            raise AssetContractError(f"cannot emit a hash for unresolved asset {rel}")
        if "\n" in rel or "\r" in rel:
            raise AssetContractError(f"newline in asset path is not supported: {rel!r}")
        lines.append(f"{entry.sha256}  {rel}\n")
    path.write_text("".join(lines), encoding="utf8")


def materialize_composed_tree(
    source_files: dict[str, SourceFile], output: Path, *, mode: str = "copy"
) -> None:
    if mode not in {"copy", "link"}:
        raise AssetContractError(f"unknown materialization mode: {mode}")
    # resolve() BEFORE the existence check: `output` may itself be a symlink
    # (the served-web tree was one for two months), and rmtree through a link
    # would delete the TARGET's contents — a source asset root — rather than the
    # link. Removing the link itself is the only correct move.
    if output.is_symlink():
        output.unlink()
    output = output.resolve()
    if output == Path("/"):
        raise AssetContractError("refusing to use filesystem root as asset output")
    if output.exists():
        shutil.rmtree(output)
    output.mkdir(parents=True)
    for rel in sorted(source_files):
        item = source_files[rel]
        destination = output / PurePosixPath(rel)
        destination.parent.mkdir(parents=True, exist_ok=True)
        if mode == "link":
            # An ABSOLUTE, fully resolved target: the composed tree may sit at
            # any depth relative to the roots, and a source entry may itself be
            # a tracked link into the map-assets submodule. Resolving once here
            # means the served tree never depends on a second hop staying valid.
            destination.symlink_to(item.source.resolve())
            continue
        # DEREFERENCE. This was `follow_symlinks=False`, which recreates a
        # symlink at the destination — and a packaged tree may not contain one
        # (`walk_package_tree` rejects it, and so does the archive check, because
        # an APK/zip cannot carry a working link into an Android install).
        #
        # That pairing was coherent while `iter_regular_files` skipped symlinks
        # outright: none could ever reach here. Now that the six LDtk worlds are
        # reached through tracked symlinks into `game/ambition_map_assets`, the
        # source may legitimately BE a link and the package must hold its BYTES.
        # Copying through the link is what makes the destination a regular file
        # and keeps the no-symlinks-in-the-package invariant true by construction
        # rather than by exclusion.
        shutil.copy2(item.source, destination, follow_symlinks=True)


def walk_package_tree(root: Path, *, allow_symlinks: bool = False) -> dict[str, Path]:
    if not root.is_dir():
        raise AssetContractError(f"packaged asset tree does not exist: {root}")
    files: dict[str, Path] = {}
    for current, dirnames, filenames in os.walk(root, topdown=True, followlinks=False):
        current_path = Path(current)
        for dirname in list(dirnames):
            path = current_path / dirname
            # a linked DIRECTORY is forbidden even in link mode. A directory
            # link takes the whole subtree out of the contract's control: files
            # appear there that this walk never enumerated, and the override rule
            # `collect_source_files` enforces stops applying inside it. That is
            # the shape the served-web tree had — one link to one crate's assets
            # — and it is what let the composed view go unpublished for months.
            if path.is_symlink():
                raise AssetContractError(f"symlink is forbidden in packaged assets: {path}")
        for filename in filenames:
            path = current_path / filename
            rel = path.relative_to(root).as_posix()
            if path.is_symlink() and not allow_symlinks:
                raise AssetContractError(f"symlink is forbidden in packaged assets: {path}")
            if not path.is_file():
                raise AssetContractError(f"non-regular packaged asset: {path}")
            files[rel] = path
    assert_no_case_collisions(files, label=str(root))
    return files


def audit_tree(
    contract: AssetContract,
    root: Path,
    *,
    reject_extras: bool = False,
    allow_symlinks: bool = False,
) -> None:
    actual = walk_package_tree(root, allow_symlinks=allow_symlinks)
    expected = contract.entries
    missing = sorted(set(expected) - set(actual))
    extras = sorted(set(actual) - set(expected))
    mismatched: list[str] = []
    for rel in sorted(set(expected) & set(actual)):
        entry = expected[rel]
        if entry.sha256 is None:
            continue
        digest = sha256_path(actual[rel])
        if digest != entry.sha256:
            mismatched.append(
                f"{rel}: expected {entry.sha256}, found {digest} ({actual[rel]})"
            )
    problems: list[str] = []
    if missing:
        problems.append("missing packaged assets:\n" + "\n".join(f"  - {path}" for path in missing))
    if mismatched:
        problems.append("packaged assets differ from the desktop source bytes:\n" + "\n".join(f"  - {item}" for item in mismatched))
    if reject_extras and extras:
        problems.append("unexpected packaged assets:\n" + "\n".join(f"  - {path}" for path in extras))
    if problems:
        raise AssetContractError("\n\n".join(problems))


def load_contract(path: Path) -> AssetContract:
    with path.open("r", encoding="utf8") as file:
        data = json.load(file)
    if not isinstance(data, dict):
        raise AssetContractError(f"asset contract root must be an object: {path}")
    return AssetContract.from_json(data)


def normalize_zip_prefix(prefix: str) -> str:
    value = prefix.replace("\\", "/").strip("/")
    return value + "/" if value else ""


def audit_zip(contract: AssetContract, archive: Path, prefix: str, *, splits: Sequence[Path] = ()) -> None:
    """Check the installed asset namespace across the base and all splits."""
    prefix = normalize_zip_prefix(prefix)
    members: set[str] = set()
    mismatched: list[str] = []
    for path in (archive, *splits):
        if not path.is_file():
            raise AssetContractError(f"package archive does not exist: {path}")
        with zipfile.ZipFile(path) as zfile:
            for info in zfile.infolist():
                name = info.filename.replace("\\", "/")
                if not name.startswith(prefix) or name.endswith("/"):
                    continue
                rel = name[len(prefix) :]
                if normalize_package_path(rel) != rel:
                    raise AssetContractError(f"non-canonical asset entry in {path}: {name}")
                if stat.S_ISLNK(info.external_attr >> 16):
                    raise AssetContractError(f"symlink asset entry in {path}: {name}")
                if rel in members:
                    raise AssetContractError(f"duplicate asset entry in {path}: {name}")
                members.add(rel)
                expected = contract.entries.get(rel)
                if expected is None or expected.sha256 is None:
                    continue
                with zfile.open(info) as file:
                    digest = hashlib.sha256()
                    for chunk in iter(lambda: file.read(1024 * 1024), b""):
                        digest.update(chunk)
                actual_hash = digest.hexdigest()
                if actual_hash != expected.sha256:
                    mismatched.append(f"{rel}: expected {expected.sha256}, found {actual_hash}")
    assert_no_case_collisions(members, label=f"{archive}!/{prefix}")
    missing = sorted(contract.entries.keys() - members)
    problems: list[str] = []
    if missing:
        problems.append("assets missing from final package:\n" + "\n".join(f"  - {path}" for path in missing))
    if mismatched:
        problems.append("final package contains wrong asset bytes:\n" + "\n".join(f"  - {item}" for item in mismatched))
    if problems:
        raise AssetContractError("\n\n".join(problems))


def artifact_links(paths: Sequence[Path]) -> None:
    resolved = [path.resolve() for path in paths]
    try:
        from rich import print as rich_print
    except ImportError:
        for path in resolved:
            print(path)
        for parent in sorted({path.parent for path in resolved}):
            print(parent)
        return
    for path in resolved:
        rich_print(f"[link=file://{path}]{path}[/link]")
    for parent in sorted({path.parent for path in resolved}):
        rich_print(f"[link=file://{parent}]{parent}[/link]")


def command_compose(args: argparse.Namespace) -> None:
    repo = args.repo.resolve()
    if args.policy == "release" and args.hash_manifest is None:
        raise AssetContractError("a release composition writes a hash manifest: pass --hash-manifest")
    contract, source_files = build_contract(
        repo, args.profile, strict_pack_assets=args.strict_pack_assets, pack_root=args.pack_root, policy=args.policy,
        slice_inputs=args.slice
    )
    materialize_composed_tree(source_files, args.output, mode=args.materialize)
    # Under the local policy the entries carry no digests, so this checks the
    # tree by membership: every selected file there, nothing else.
    audit_tree(
        contract,
        args.output,
        reject_extras=True,
        allow_symlinks=args.materialize == "link",
    )
    write_json_atomic(args.contract, contract.as_json())
    written = [args.output, args.contract]
    if args.policy == "release":
        write_hash_manifest(args.hash_manifest, contract)
        written.append(args.hash_manifest)
    elif args.hash_manifest is not None and args.hash_manifest.exists():
        # A manifest from an earlier release composition no longer describes this tree.
        args.hash_manifest.unlink()
    print(
        f"asset contract OK: {len(contract.entries)} files, profile={args.profile}, policy={args.policy}, "
        f"materialize={args.materialize}, tree={args.output}"
    )
    artifact_links(written)


def release_contract(path: Path) -> AssetContract:
    """A contract a package can be held to: one with digests."""
    contract = load_contract(path)
    if contract.policy != "release":
        raise AssetContractError(
            f"{path} is a {contract.policy} composition's contract: it records no digests, "
            "so it cannot verify a package. Compose with --policy release."
        )
    return contract


def command_audit_tree(args: argparse.Namespace) -> None:
    contract = release_contract(args.contract)
    audit_tree(contract, args.asset_root, reject_extras=args.reject_extras)
    print(f"asset tree matches contract: {args.asset_root} ({len(contract.entries)} files)")


def command_audit_zip(args: argparse.Namespace) -> None:
    contract = release_contract(args.contract)
    audit_zip(contract, args.archive, args.prefix)
    print(
        f"final package matches asset contract: {args.archive} "
        f"({len(contract.entries)} files under {normalize_zip_prefix(args.prefix)})"
    )


def make_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)

    compose = subparsers.add_parser("compose", help="compose the two roots and emit a byte contract")
    compose.add_argument("--slice", type=Path, help="The content compiler output from --slice-inputs")
    compose.add_argument("--repo", type=Path, required=True)
    compose.add_argument("--pack-root", type=Path, help="The game pack that selects the libraries")
    compose.add_argument("--profile", choices=sorted(PROFILE_EXCLUDES), required=True)
    compose.add_argument("--output", type=Path, required=True)
    compose.add_argument("--contract", type=Path, required=True)
    compose.add_argument("--hash-manifest", type=Path, help="where a release composition writes its digests")
    compose.add_argument(
        "--policy",
        choices=POLICIES,
        default="release",
        help=(
            "release: hash every selected input and audit the tree's bytes (default; every package). "
            "local: compose the same selected files from metadata, check the tree by membership, and "
            "report missing inputs instead of refusing (a development preview)."
        ),
    )
    compose.add_argument(
        "--materialize",
        choices=("copy", "link"),
        default="copy",
        help=(
            "copy: real bytes, what a shipped package must contain (default). "
            "link: symlinks into the source roots, for the served-web dev loop. "
            "Materialization does not choose the audit: --policy does."
        ),
    )
    compose.add_argument(
        "--strict-pack-assets",
        action="store_true",
        help=(
            "refuse when the content pack names an asset that is in neither root. "
            "The default reports it and ships without it; a release wants this."
        ),
    )
    compose.set_defaults(func=command_compose)

    tree = subparsers.add_parser("audit-tree", help="verify a composed asset directory")
    tree.add_argument("--contract", type=Path, required=True)
    tree.add_argument("--asset-root", type=Path, required=True)
    tree.add_argument("--reject-extras", action="store_true")
    tree.set_defaults(func=command_audit_tree)

    archive = subparsers.add_parser("audit-zip", help="verify assets inside an APK or ZIP")
    archive.add_argument("--contract", type=Path, required=True)
    archive.add_argument("--archive", type=Path, required=True)
    archive.add_argument("--prefix", default="assets/")
    archive.set_defaults(func=command_audit_zip)
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = make_parser()
    args = parser.parse_args(argv)
    try:
        args.func(args)
    except AssetContractError as error:
        print(f"asset contract failed:\n{error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
