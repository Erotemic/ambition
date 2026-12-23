#!/usr/bin/env python3
"""Synchronize selected immutable content bundles, using rsync over SSH or one file."""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
import errno
import fcntl
from fnmatch import fnmatchcase
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
import zlib

ROOT = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "scripts"))
from lib.content_libraries import read_libraries
from lib.art_publication import Store, write_json
from content_status import publishes
from ambition_sprite2d_renderer.publication_store import BUNDLE_SCHEMA, changed_members, digest, identity, relative

LIBRARY = "game/ambition_content_library/library.json"
PROTOCOL = 4
FAMILIES = ("sprites", "backgrounds", "variants", "fonts", "music", "sfx")
SHA256 = re.compile("[0-9a-f]{64}")
# Use a fixed limit because the store can be on a shared file system.
BUNDLE_READERS = 8


def amount(value, unit):
    if unit != "bytes":
        return f"{value:,} {unit}"
    for scale, suffix in ((1e9, "GB"), (1e6, "MB"), (1e3, "kB")):
        if value >= scale:
            return f"{value / scale:.1f} {suffix}"
    return f"{value} B"


class Progress:
    """One phase's progress on stderr; an endpoint's stdout carries its protocol.

    On a terminal the line is redrawn in place; otherwise a line is written at
    the start, every `QUIET_INTERVAL` seconds, and at the end."""
    label = ""
    tty = sys.stderr.isatty()
    QUIET_INTERVAL = 15

    def __init__(self, phase, total=None, unit="bundles"):
        self.phase, self.total, self.unit = phase, total, unit
        self.count = 0
        self.start = self.shown = time.monotonic()
        self.show()

    def step(self, value=1):
        self.count += value
        now = time.monotonic()
        if now - self.shown >= (0.2 if Progress.tty else Progress.QUIET_INTERVAL):
            self.shown = now
            self.show()

    def done(self, note=""):
        self.show(final=True, note=note)

    def show(self, final=False, note=""):
        elapsed = time.monotonic() - self.start
        if self.total is None:
            state = amount(self.count, self.unit) if self.count else ("done" if final else "working")
        else:
            percent = 100 * self.count / self.total if self.total else 100
            count = amount(self.count, self.unit) if self.unit == "bytes" else f"{self.count:,}"
            state = f"{count} of {amount(self.total, self.unit)} ({percent:.0f}%)"
        if self.count and not final and elapsed > 1:
            state += f", {amount(int(self.count / elapsed), self.unit)}/s"
        text = f"{Progress.label}{self.phase}: {state}{note}, {elapsed:.0f}s"
        if Progress.tty:
            sys.stderr.write("\r" + text + "\x1b[K" + ("\n" if final else ""))
        else:
            sys.stderr.write(text + "\n")
        sys.stderr.flush()


def family(unit):
    if unit.startswith(("theme:", "skin:", "sky:")):
        return "backgrounds"
    return next((name for name in FAMILIES if publishes(name, unit)), None)


def families_for(names):
    names = set(names or ())
    if "audio" in names:
        names.remove("audio")
        names.update(("music", "sfx"))
    if names & {"backgrounds", "variants"}:
        names.update(("backgrounds", "variants"))
    return names


def sha(value):
    if not isinstance(value, str) or not SHA256.fullmatch(value):
        raise ValueError(f"Invalid content identity: {value!r}")
    return value


def path_name(value):
    value = relative(value)
    if value == "." or ".rsync-partial" in value.split("/") or any(c in value for c in "\n\r\0"):
        raise ValueError(f"Invalid sync member path: {value!r}")
    return value


def regular_file(path):
    """The lstat of a regular file that is not a link, else None."""
    try:
        status = os.lstat(path)
    except (FileNotFoundError, NotADirectoryError):
        return None
    return status if stat.S_ISREG(status.st_mode) else None


def regular_size(path, size):
    status = regular_file(path)
    return status is not None and status.st_size == size


def safe_directory(path, root, checked=None):
    """Do not publish into an asset-mirrored directory or through a symlink.

    `checked` holds directories this session already verified, so a deep tree
    costs one lstat per new directory rather than one per ancestor per file."""
    chain = []
    directory = path
    while checked is None or directory not in checked:
        chain.append(directory)
        if directory == root:
            break
        if directory.parent == directory:
            raise ValueError(f"{path} is outside {root}")
        directory = directory.parent
    for directory in reversed(chain):
        try:
            mode = os.lstat(directory).st_mode
        except FileNotFoundError:
            continue
        if not stat.S_ISDIR(mode):
            raise ValueError(f"Sync needs a real destination directory: {directory}")
        if checked is not None:
            checked.add(directory)


def manifest_members(key, manifest):
    """Safe transfer paths for a manifest whose identity was already verified."""
    paths = set()
    for logical, row in manifest["files"].items():
        path_name(logical)
        member = path_name(row["path"])
        if member in paths or member == "manifest.json" or not member.startswith(row["role"] + "/" + row["tier"] + "/"):
            raise ValueError(f"Invalid bundle member: {key}/{member}")
        if row["role"] not in ("runtime", "review", "state", "member") or row["tier"] not in ("full", "half", "quarter", "potato"):
            raise ValueError(f"Unsupported member role/tier: {key}/{member}")
        sha(row["sha256"])
        if not isinstance(row["bytes"], int) or row["bytes"] < 0:
            raise ValueError(f"Invalid member size: {key}/{member}")
        paths.add(member)
        yield logical, row


def object_name(row):
    return f"objects/{sha(row['sha256'])}.png"


def file_status(path):
    try:
        status = os.stat(path)
    except (FileNotFoundError, NotADirectoryError):
        return None
    return status if stat.S_ISREG(status.st_mode) else None


def snapshot(store, requested):
    """Capture the selected closure, not the historical store or producer caches."""
    selected = store.selected()
    units = selected["bundles"]
    chosen = {unit for unit in units if not requested or family(unit) in requested}
    if not chosen:
        raise ValueError("Source has no selected bundles for the requested content; destination unchanged")
    inline_pngs = set()
    progress = Progress("reading selected bundles", len(chosen))
    root = os.fspath(store.root)

    def inspect(unit):
        key = units[unit]
        try:
            manifest = store.bundle(key, cache=False)
        except (FileNotFoundError, NotADirectoryError, IsADirectoryError) as error:
            raise ValueError(f"Source store selects {unit} but bundles/{key} has no manifest; "
                             "repair the source store before syncing from it") from error
        if manifest["unit"] != unit:
            raise ValueError(f"Bundle owner mismatch: {unit}")
        # Use the selected parents. An older parent in the manifest can be stale.
        parents = set(manifest["parents"])
        parents.update(selected["files"][logical]["unit"] for logical in manifest.get("member_parents", {})
                       if logical in selected["files"])
        inline = []
        directory = f"{root}/bundles/{key}"
        for logical, row in manifest_members(key, manifest):
            member = f"{directory}/{row['path']}"
            status = file_status(member)
            if status is None or status.st_size != row["bytes"]:
                raise ValueError(f"Source bundle member missing or damaged: {member}")
            if row["role"] == "runtime" and logical.endswith(".png"):
                # Content-addressed when the member resolves to its object.
                obj = file_status(f"{root}/{object_name(row)}")
                if obj is None or (obj.st_dev, obj.st_ino) != (status.st_dev, status.st_ino):
                    inline.append(f"bundles/{key}/{row['path']}")
        return parents, inline

    pending = chosen.copy()
    with ThreadPoolExecutor(max_workers=BUNDLE_READERS) as readers:
        while pending:
            dependencies = set()
            for parents, inline in readers.map(inspect, sorted(pending)):
                dependencies.update(parents)
                inline_pngs.update(inline)
                progress.step()
            pending = dependencies.intersection(units).difference(chosen)
            chosen.update(pending)
            progress.total = len(chosen)
    progress.done()
    shared = shared_keys(store)
    return {"generation": selected["generation"], "units": {u: units[u] for u in sorted(chosen)},
            "shared": {u: shared[u] for u in sorted(chosen) if u in shared},
            "inline_pngs": sorted(inline_pngs), "families": sorted(requested)}


def shared_keys(store):
    """The bundles of each unit that this store has had: each one is the
    unit's selected bundle or an older one that it replaced."""
    path = store.root / ".sync-shared.json"
    return json.loads(path.read_text()) if path.is_file() else {}


def record_shared(store, units):
    """Add bundles, given as `{unit: key}` or `{unit: [key, ...]}`."""
    shared = shared_keys(store)
    for unit, added in units.items():
        keys = shared.setdefault(unit, [])
        for key in [added] if isinstance(added, str) else added:
            if key not in keys:
                keys.append(key)
    write_json(store.root / ".sync-shared.json", shared)


class Merge:
    """Update a selection from the source and keep the destination's own work.

    A unit that only the destination has stays. For a unit whose two bundles
    differ, the histories of the two stores decide:

    - the destination has had the source's bundle: its own is newer, and stays
      (`kept`);
    - the source has had the destination's bundle: the source's is newer, and
      is taken;
    - neither: a conflict. The destination's stays until `take` or `keep`
      names the unit (`conflicts`).

    `held` are the incoming units that need files of a unit that was not taken.
    """

    def __init__(self, base, plan, manifests, shared, take=(), keep=()):
        old, incoming = base["bundles"], plan["units"]
        theirs = plan.get("shared", {})
        differ = {unit for unit, key in incoming.items() if unit in old and old[unit] != key}
        self.kept = {unit for unit in differ if incoming[unit] in shared.get(unit, ())}
        undecided = {unit for unit in differ - self.kept if old[unit] not in theirs.get(unit, ())}
        named = lambda patterns: {unit for unit in undecided if any(fnmatchcase(unit, p) for p in patterns)}
        taken, self.declined = named(take), named(keep)
        if both := sorted(taken & self.declined):
            raise ValueError(f"--take and --keep both name {', '.join(both)}")
        self.conflicts = undecided - taken - self.declined
        self.held = set()
        owners = {logical: row["unit"] for logical, row in base["files"].items()}
        while True:
            stays = self.kept | self.declined | self.conflicts | self.held
            blocked, displaced = set(), set()
            for unit in incoming.keys() - stays:
                for logical in manifests[unit]["runtime"]:
                    owner = owners.get(logical)
                    if owner is None or owner == unit:
                        continue
                    # One path has one producer. The source's producer wins a
                    # path that moved, but not from a unit that stays.
                    if owner in stays:
                        blocked.add(unit)
                    elif owner not in incoming:
                        displaced.add(owner)
            self.target = {unit: key for unit, key in old.items() if unit not in displaced}
            self.target |= {unit: key for unit, key in incoming.items() if unit not in stays}
            files = {logical: row for logical, row in base["files"].items()
                     if self.target.get(row["unit"]) == old[row["unit"]]}
            for unit, key in incoming.items():
                if self.target.get(unit) == key:
                    files |= {logical: {"unit": unit, "sha256": sha256}
                              for logical, sha256 in manifests[unit]["runtime"].items()}
            for unit, key in incoming.items():
                if self.target.get(unit) != key or old.get(unit) == key:
                    continue
                for logical in changed_members(manifests[unit]["parents"], files):
                    parent = files.get(logical, {}).get("unit")
                    if parent in incoming and self.target.get(parent) != incoming[parent]:
                        blocked.add(unit)
            if not blocked:
                break
            self.held |= blocked
        # What the destination has had, once this selection is in place.
        self.learned = {}
        for unit, key in incoming.items():
            if unit in self.conflicts or unit in self.held:
                continue
            self.learned[unit] = [key]
            if unit not in self.kept and unit not in self.declined:
                self.learned[unit] = [*theirs.get(unit, ()), *([old[unit]] if unit in old else []), key]


def input_digests(manifest):
    """The recorded input files of a bundle: `{path: digest}`."""
    inputs = manifest.get("recipe", {}).get("inputs") or {}
    if isinstance(inputs, dict):
        return inputs
    return {row["path"]: row["sha256"] for row in inputs}


def different_inputs(unit, here, there):
    """The inputs in which two bundles of a unit differ, its own files first."""
    here, there = input_digests(here), input_digests(there)
    name = unit.rsplit(":", 1)[-1]
    paths = [path for path in here.keys() | there.keys() if here.get(path) != there.get(path)]
    return sorted(paths, key=lambda path: (name not in path, path))


def mirrored(base, plan):
    """Replace whole requested families; the full command replaces selection."""
    requested = set(plan["families"])
    kept = {unit: key for unit, key in base["bundles"].items() if requested and family(unit) not in requested}
    return kept | plan["units"]


class Destination:
    def __init__(self, store, library=None):
        self.store = store
        self.authored = None
        if library and (declared := library.manifest["asset_roots"].get("authored")):
            self.authored = library.path.parent / relative(declared)
        self.root = store.root
        self.stage = self.root / ".sync-incoming"
        self.incoming = None
        self.dry_run = False
        self.checked = set()
        self.base = None

    def safe(self, path):
        safe_directory(path, self.root, self.checked)

    @contextmanager
    def session(self, dry_run):
        # Serialize rsync sessions sharing a resumable staging area, not art
        # generation. Store.publish uses the existing .publish.lock at the cut.
        safe_directory(self.root, self.root)
        for name in ("published.json", ".publish.lock"):
            if (self.root / name).is_symlink():
                raise ValueError(f"Sync needs an independent destination store, not a mirrored {name}")
        self.dry_run = dry_run
        if dry_run:
            # Planning reads incoming manifests, which land outside the store.
            with tempfile.TemporaryDirectory(prefix="ambition-sync-plan-") as scratch:
                self.incoming = Path(scratch)
                yield
            return
        self.root.mkdir(parents=True, exist_ok=True)
        lock_path = self.root / ".sync.lock"
        fd = os.open(lock_path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.safe(self.stage)
            self.stage.mkdir(exist_ok=True)
            self.incoming = self.stage
            yield

    def incoming_manifests(self, keys):
        """Where the caller rsyncs the manifests of bundles this store lacks."""
        paths = [f"bundles/{sha(key)}/manifest.json" for key in sorted(keys)]
        if not self.dry_run:
            for name in paths:
                self.safe((self.stage / name).parent)
                if (self.stage / name).is_symlink():
                    raise ValueError(f"Unexpected staging symlink: {self.stage / name}")
        return {"stage": str(self.incoming), "paths": paths}

    def prepare(self, plan, objects_only=False, mirror=False, take=(), keep=()):
        self.base = self.store.selected()
        self.plan = plan
        self.objects_only = objects_only
        manifests, received = {}, {}
        inline_pngs = set(plan["inline_pngs"])
        self.fresh = set()
        self.transfers = {}
        self.work = {}
        self.total = set()
        progress = Progress("checking local bundles", len(plan["units"]))
        for unit, key in plan["units"].items():
            progress.step()
            directory = self.root / "bundles" / sha(key)
            self.safe(directory)
            # The manifest is written last, so a directory without one holds no
            # trustworthy members and is rebuilt in full.
            accepted = (directory / "manifest.json").is_file()
            if accepted:
                if (directory / "manifest.json").is_symlink():
                    raise ValueError(f"Sync needs an independent destination bundle, not a mirrored manifest: {directory}")
                # A final bundle directory is accepted, not rsync scratch.
                manifest = self.store.bundle(key, cache=False)
            else:
                staged = self.incoming / "bundles" / key / "manifest.json"
                if regular_file(staged) is None:
                    raise ValueError(f"Bundle manifest was not received: {key}; retry")
                manifest = json.loads(staged.read_text())
                if manifest.get("schema") != BUNDLE_SCHEMA or identity(manifest) != key:
                    raise ValueError(f"Invalid or unsupported bundle manifest: {key}")
                self.fresh.add(key)
            if manifest["unit"] != unit:
                raise ValueError(f"Bundle owner mismatch: {unit}")
            manifests[unit] = {"runtime": {logical: row["sha256"] for logical, row in manifest["files"].items()
                                           if row["role"] == "runtime"},
                               "parents": manifest.get("member_parents", {})}
            if self.base["bundles"].get(unit, key) != key:
                received[unit] = manifest
            members = []
            for logical, row in manifest_members(key, manifest):
                if not objects_only and self.authored and row["role"] == "runtime" and (self.authored / logical).is_file():
                    raise ValueError(f"Incoming published asset collides with local authored content: {logical}")
                name = f"bundles/{key}/{row['path']}"
                target = self.root / name
                self.safe(target.parent)
                linked = row["role"] == "runtime" and logical.endswith(".png") and name not in inline_pngs
                source = object_name(row) if linked else name
                self.total.add(source)
                if linked:
                    obj = self.root / source
                    self.safe(obj.parent)
                    if not regular_size(obj, row["bytes"]):
                        self.add_transfer(source, row)
                    expected = os.path.relpath(obj, target.parent)
                    available = accepted and ((target.is_symlink() and str(target.readlink()) == expected)
                                              or regular_size(target, row["bytes"]))
                else:
                    available = accepted and regular_size(target, row["bytes"])
                    # A destination PNG may already be content-addressed even
                    # when the source's older bundle stores it as a regular file.
                    if accepted and row["role"] == "runtime" and logical.endswith(".png") and target.is_symlink():
                        obj = self.root / object_name(row)
                        self.safe(obj.parent)
                        available = str(target.readlink()) == os.path.relpath(obj, target.parent) and regular_size(obj, row["bytes"])
                    if not available:
                        self.add_transfer(source, row)
                if not available:
                    members.append((name, source, row, linked))
            if members or not accepted:
                self.work[key] = members
        progress.done(f"; {len(self.work):,} to complete")
        merge = None
        self.learned = plan["units"]
        if objects_only:
            self.target = self.base["bundles"]
        elif mirror:
            self.target = mirrored(self.base, plan)
        else:
            merge = Merge(self.base, plan, manifests, shared_keys(self.store), take, keep)
            self.target, self.learned = merge.target, merge.learned
        if not self.dry_run:
            for name in self.transfers:
                self.safe((self.stage / name).parent)
                if (self.stage / name).is_symlink():
                    raise ValueError(f"Unexpected staging symlink: {self.stage / name}")
        self.units = {key: unit for unit, key in plan["units"].items()}
        old = self.base["bundles"]
        conflicts = [{"unit": unit, "here": old[unit], "there": plan["units"][unit],
                      "inputs": different_inputs(unit, self.store.bundle(old[unit]), received[unit])}
                     for unit in sorted(merge.conflicts if merge else ())]
        return {"paths": sorted(self.transfers), "stage": str(self.stage),
                "bytes": sum(row["bytes"] for row in self.transfers.values()),
                "reused": len(self.total - self.transfers.keys()),
                "bundles": len(plan["units"]), "added": len(self.target.keys() - old.keys()),
                "removed": len(old.keys() - self.target.keys()),
                "replaced": sum(old[u] != self.target[u] for u in old.keys() & self.target.keys()),
                "removed_examples": sorted(old.keys() - self.target.keys())[:10],
                "local_only": 0 if objects_only else len(self.target.keys() - plan["units"].keys()),
                "kept": sorted(merge.kept | merge.declined) if merge else [],
                "held": sorted(merge.held) if merge else [], "conflicts": conflicts,
                "base_generation": self.base["generation"]}

    def add_transfer(self, name, row):
        if name in self.transfers and any(self.transfers[name][k] != row[k] for k in ("sha256", "bytes")):
            raise ValueError(f"Conflicting immutable payload: {name}")
        self.transfers[name] = row

    def install(self):
        """Check new bytes once, install objects, then complete bundle directories."""
        verify = Progress("verifying received payloads", sum(row["bytes"] for row in self.transfers.values()), "bytes")
        for name, row in self.transfers.items():
            path = self.stage / name
            if not regular_size(path, row["bytes"]) or digest(path) != row["sha256"]:
                if path.is_file() or path.is_symlink():
                    path.unlink()
                raise ValueError(f"Transfer failed integrity check: {name}; retry synchronization")
            verify.step(row["bytes"])
        verify.done()
        for name in self.transfers:
            if name.startswith("objects/"):
                target = self.root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                os.replace(self.stage / name, target)
        progress = Progress("installing bundles", len(self.work))
        for key, members in self.work.items():
            self.install_bundle(key, members)
            progress.step()
        progress.done()
        # Bundles this sync did not write were complete when prepared, and
        # publishing re-checks every bundle it newly selects.
        for key in self.work:
            if self.store.integrity(key, deep=False):
                raise ValueError(f"Incomplete incoming bundle: {self.units[key]}")
        self.clear_stage()
        if self.objects_only:
            return {"generation": self.store.selected()["generation"], "backup": None}
        publishing = Progress("publishing the selection", None)
        result = self.select(self.target, self.base)
        record_shared(self.store, self.learned)
        publishing.done()
        return result

    def install_bundle(self, key, members):
        directory = self.root / "bundles" / key
        directory.parent.mkdir(parents=True, exist_ok=True)
        fresh = key in self.fresh
        # A complete new bundle becomes visible in one directory rename. A bundle
        # directory that already exists gets members by same-filesystem atomic
        # replacement, and a received manifest last.
        with tempfile.TemporaryDirectory(dir=directory.parent, prefix=".sync-bundle-") as temporary:
            staged = Path(temporary)
            for name, source, row, linked in members:
                target = self.root / name
                member = staged / target.relative_to(directory)
                member.parent.mkdir(parents=True, exist_ok=True)
                if linked:
                    member.symlink_to(os.path.relpath(self.root / source, target.parent))
                else:
                    os.link(self.stage / source, member)
            if fresh:
                os.replace(self.stage / "bundles" / key / "manifest.json", staged / "manifest.json")
            renamed = False
            if fresh:
                try:
                    staged.rename(directory)
                    renamed = True
                except OSError as error:
                    if error.errno not in (errno.EEXIST, errno.ENOTEMPTY):
                        raise
            if not renamed:
                self.safe(directory)
                if (directory / "manifest.json").is_file():
                    self.store.bundle(key, cache=False)
                for name, _, _, _ in members:
                    target = self.root / name
                    self.safe(target.parent)
                    target.parent.mkdir(parents=True, exist_ok=True)
                    os.replace(staged / target.relative_to(directory), target)
                if fresh:
                    os.replace(staged / "manifest.json", directory / "manifest.json")
            for _, source, _, linked in members:
                if not linked:
                    (self.stage / source).unlink(missing_ok=True)

    def clear_stage(self):
        """Drop the empty directories installation left; keep partial transfers."""
        for directory, _, files in os.walk(self.stage, topdown=False):
            if directory != str(self.stage) and not files:
                try:
                    os.rmdir(directory)
                except OSError:
                    pass

    def select(self, target, base):
        backup = None
        if base["generation"] and target != base["bundles"]:
            backup = sha(base["generation"])
            directory = self.root / ".sync-selections"
            safe_directory(directory, self.root)
            write_json(directory / (backup + ".json"), base)
        selection = self.store.publish(target, base, replace=True, require_base=True)
        return {"generation": selection["generation"], "backup": backup}

    def restore(self, generation):
        path = self.root / ".sync-selections" / (sha(generation) + ".json")
        selection = json.loads(path.read_text())
        if selection.get("generation") != generation or identity({k: v for k, v in selection.items() if k != "generation"}) != generation:
            raise ValueError(f"Invalid saved selection: {path}")
        for unit, key in selection["bundles"].items():
            if self.authored:
                for logical, row in self.store.bundle(key)["files"].items():
                    if row["role"] == "runtime" and (self.authored / logical).is_file():
                        raise ValueError(f"Restored publication collides with local authored content: {logical}")
            if self.store.integrity(key, deep=False):
                raise ValueError(f"Cannot restore missing bundle: {unit}")
        return self.select(selection["bundles"], self.store.selected())


def open_store(repo, destination=False):
    library = next(iter(read_libraries([repo / LIBRARY]).values()))
    root = library.publication_root()
    if root is None or not root.is_relative_to((repo / LIBRARY).parent / "generated"):
        raise ValueError("Sync supports the shared library's generated publication store only")
    # Do not let a symlinked generated/ redirect destination writes into main.
    if destination:
        safe_directory(root, (repo / LIBRARY).parent)
    return library, Store(root)


def endpoint():
    """A small stdio protocol: both hosts use their own installed Store reader."""
    with ExitStack() as stack:
        destination = None
        for line in sys.stdin:
            try:
                request = json.loads(line)
                action = request["action"]
                if action == "hello":
                    Progress.label = f"[{request['label']}] "
                    Progress.tty = request["tty"]
                    library, store = open_store(ROOT, request["destination"])
                    result = {"protocol": PROTOCOL, "library": library.id, "root": str(store.root),
                              "rsync": shutil.which("rsync") is not None}
                elif action == "snapshot":
                    result = snapshot(store, set(request["families"]))
                elif action == "known":
                    # Only probe the incoming identities, never enumerate history.
                    result = [key for key in request["keys"]
                              if (store.root / "bundles" / sha(key) / "manifest.json").is_file()]
                elif action == "begin":
                    destination = Destination(store, library)
                    stack.enter_context(destination.session(request["dry_run"]))
                    result = destination.incoming_manifests(request["keys"])
                elif action == "prepare":
                    result = destination.prepare(request["plan"], request["objects_only"], request["mirror"],
                                                 request["take"], request["keep"])
                elif action == "install":
                    result = destination.install()
                elif action == "shared":
                    result = record_shared(store, request["units"])
                elif action == "status":
                    proc = subprocess.run([sys.executable, "-B", str(ROOT / "scripts/content_status.py"), "--library", LIBRARY], stdout=sys.stderr)
                    result = {"status": proc.returncode}
                else:
                    raise ValueError(f"Unknown sync endpoint operation: {action}")
                print(json.dumps({"result": result}), flush=True)
            except (OSError, ValueError, KeyError, TypeError) as error:
                print(json.dumps({"error": str(error)}), flush=True)
                return 1
    return 0


class Peer:
    def __init__(self, label, name, command, stack):
        self.label = label
        self.name = name
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        stack.callback(self.close)

    def close(self):
        try:
            self.process.stdin.close()
        except BrokenPipeError:
            pass
        self.process.wait()
        self.process.stdout.close()

    def call(self, action, **kwargs):
        self.process.stdin.write(json.dumps(dict(action=action, **kwargs)) + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise ValueError(f"{self.name} sync endpoint exited (see its message above); that checkout needs "
                             "this command and its renderer submodule, so pull and run scripts/setup/submodules.sh there, "
                             "or pass --remote-root if it is not at ~/code/ambition")
        try:
            reply = json.loads(line)
        except ValueError as error:
            raise ValueError(f"Unexpected endpoint output (check remote shell startup): {line[:200]!r}") from error
        if "error" in reply:
            raise ValueError(reply["error"])
        return reply["result"]


def rsync_paths(source, destination, paths):
    # Manifests are JSON that compresses many times over; rsync's default
    # skip list leaves already-compressed payloads such as PNG and OGG alone.
    if paths:
        subprocess.run(["rsync", "-rtz", "--copy-links", "--secluded-args", "--from0", "--files-from=-",
                        "--partial-dir=.rsync-partial", "--info=progress2", "--", source + "/", destination + "/"],
                       input=b"".join(os.fsencode(p) + b"\0" for p in paths), check=True)


def report_conflicts(conflicts):
    """Name every conflict: each one waits for a person's choice."""
    if not conflicts:
        return
    print(f"CONFLICTS: {len(conflicts)} units were built differently on each side. The destination's stay for now:", flush=True)
    for row in conflicts:
        inputs = row["inputs"]
        why = f"{len(inputs)} inputs differ: {', '.join(inputs[:2])}{', ...' if len(inputs) > 2 else ''}" if inputs else "same inputs"
        print(f"  {row['unit']}  here {row['here'][:10]}, source {row['there'][:10]}  ({why})", flush=True)
    print("Choose with --take UNIT (the source's) or --keep UNIT (the destination's). Both repeat and accept "
          "patterns such as 'target:museum_*'. When both sides added something to one unit, merge its sources "
          "in Git and regenerate it.", flush=True)


def synchronize(source, destination, source_prefix, destination_prefix, args):
    print(f"Connecting: {source.label} -> {destination.label}", flush=True)
    src = source.call("hello", destination=False, label=source.label, tty=Progress.tty)
    dst = destination.call("hello", destination=True, label=destination.label, tty=Progress.tty)
    if src["protocol"] != PROTOCOL or dst["protocol"] != PROTOCOL or src["library"] != dst["library"]:
        raise ValueError("Incompatible asset synchronization endpoint or library; pull both checkouts")
    for peer, hello in ((source, src), (destination, dst)):
        if not hello.get("rsync"):
            raise ValueError(f"rsync is not installed on the {peer.name} side (scripts/setup/system_packages.sh installs it)")
    plan = source.call("snapshot", families=sorted(families_for(args.only)))
    keys = set(plan["units"].values())
    known = set(destination.call("known", keys=sorted(keys)))
    missing = keys - known
    incoming = destination.call("begin", dry_run=args.dry_run, keys=sorted(missing))
    if missing:
        print(f"Receiving {len(missing):,} bundle manifests", flush=True)
        rsync_paths(source_prefix + src["root"], destination_prefix + incoming["stage"], incoming["paths"])
    prepared = destination.call("prepare", plan=plan, objects_only=args.objects_only, mirror=args.mirror,
                                take=args.take, keep=args.keep)
    report_plan(plan, prepared, len(missing))
    if args.dry_run:
        print("Dry run: no destination store writes (manifests went to a temporary directory); "
              "sizes are before resumable rsync reuse.", flush=True)
        print("Current destination readiness (before transfer):", flush=True)
        if destination.call("status")["status"]:
            print("Content status failed; the transfer plan is unaffected.", file=sys.stderr)
        return
    if prepared["paths"]:
        print(f"Receiving {len(prepared['paths']):,} payloads", flush=True)
    rsync_paths(source_prefix + src["root"], destination_prefix + prepared["stage"], prepared["paths"])
    result = destination.call("install")
    if not args.objects_only:
        source.call("shared", units=plan["units"])
    report_installed(result)
    print("Destination readiness (quick status, not an exact producer check):", flush=True)
    try:
        if destination.call("status")["status"]:
            raise ValueError("content_status.py returned nonzero")
    except (OSError, ValueError) as error:
        print(f"Content status failed ({error}); transfer/installation completed. Run content_status.py on destination.", file=sys.stderr)
    print("For exact regeneration planning on destination: ./scripts/regen/assets.sh --plan")


def report_plan(plan, prepared, missing):
    print(f"{len(prepared['paths'])} payloads to transfer ({prepared['bytes']:,} bytes); "
          f"{prepared['reused']} already available; {prepared['bundles']} incoming bundles "
          f"({missing} new manifests).", flush=True)
    print(f"Selection: {prepared['added']} added, {prepared['replaced']} replaced, {prepared['removed']} removed. "
          "Stored bundles are never deleted.", flush=True)
    print(f"Source generation: {plan['generation']}; destination before sync: {prepared['base_generation']}", flush=True)
    if prepared["local_only"]:
        print(f"Units that only the destination has, kept: {prepared['local_only']}", flush=True)
    for name, note in (("kept", "Newer on the destination, kept"),
                       ("held", "Held back, because they need files of units that were not taken; "
                                "sync again after the conflicts, or regenerate them on the destination")):
        if units := prepared[name]:
            print(f"{note}: {', '.join(units[:20])}{f' and {len(units) - 20} more' if len(units) > 20 else ''}", flush=True)
    report_conflicts(prepared["conflicts"])
    if prepared["removed_examples"]:
        print("Deselected units (up to 10): " + ", ".join(prepared["removed_examples"]), flush=True)


def report_installed(result):
    print(f"Installed assets; active generation: {result['generation']}", flush=True)
    if result["backup"]:
        print(f"Previous selection: {result['backup']} (restore with --restore on destination)", flush=True)


#: The first member of an export: the source's plan.
PLAN_MEMBER = "ambition-sync.json"


def held_bundles(store):
    """The bundles that this store holds, one key a line."""
    return sorted(path.parent.name for path in (store.root / "bundles").glob("*/manifest.json"))


def export_file(store, path, families=(), have=()):
    """Write the selected bundles to one file that ``import_file`` reads.

    The file holds the plan, each manifest, then each payload once. The
    payloads of the bundles in ``have`` are left out."""
    plan = snapshot(store, families)
    keys = sorted(set(plan["units"].values()))
    inline, have = set(plan["inline_pngs"]), set(have)
    payloads = {}
    for key in set(keys) - have:
        for logical, row in manifest_members(key, store.bundle(key, cache=False)):
            name = f"bundles/{key}/{row['path']}"
            linked = row["role"] == "runtime" and logical.endswith(".png") and name not in inline
            payloads[object_name(row) if linked else name] = row["bytes"]
    progress = Progress("writing the export", sum(payloads.values()), "bytes")
    partial = path.with_name(path.name + ".partial")
    # The lowest level: tables shrink many times over, and pictures do not.
    with tarfile.open(os.fspath(partial), "w|gz", compresslevel=1, dereference=True) as archive:
        header = json.dumps(dict(plan, protocol=PROTOCOL)).encode()
        info = tarfile.TarInfo(PLAN_MEMBER)
        info.size = len(header)
        archive.addfile(info, io.BytesIO(header))
        for name in [f"bundles/{key}/manifest.json" for key in keys] + sorted(payloads):
            archive.add(store.root / name, name, recursive=False)
            progress.step(payloads.get(name, 0))
    os.replace(partial, path)
    progress.done()
    record_shared(store, plan["units"])
    return plan, len(payloads)


def import_file(destination, path, *, dry_run=False, objects_only=False, mirror=False, take=(), keep=()):
    """Install an export. It reads the file once, from the start to the end,
    and takes only the members that the plan names. ``None`` for a dry run."""
    def receive(archive, member, name):
        if not member.isreg():
            raise ValueError(f"Unexpected export member: {member.name!r}")
        target = destination.incoming / name
        target.parent.mkdir(parents=True, exist_ok=True)
        with archive.extractfile(member) as source, open(target, "wb") as out:
            shutil.copyfileobj(source, out, 1 << 20)

    try:
        with tarfile.open(os.fspath(path), "r|gz") as archive, destination.session(dry_run):
            first = archive.next()
            if first is None or first.name != PLAN_MEMBER or not first.isreg():
                raise ValueError(f"{path} is not an asset export")
            plan = json.load(archive.extractfile(first))
            if plan.pop("protocol") != PROTOCOL:
                raise ValueError("The export is from another version of the sync tool; pull both checkouts")
            keys = set(plan["units"].values())
            missing = {f"bundles/{key}/manifest.json" for key in keys
                       if not (destination.root / "bundles" / sha(key) / "manifest.json").is_file()}
            destination.incoming_manifests(sorted(name.split("/")[1] for name in missing))
            member = archive.next()
            for _ in keys:
                if member is None:
                    raise ValueError(f"{path} ends early; export it again")
                if member.name in missing:
                    receive(archive, member, member.name)
                member = archive.next()
            prepared = destination.prepare(plan, objects_only, mirror, take, keep)
            report_plan(plan, prepared, len(missing))
            if dry_run:
                return None
            wanted = set(prepared["paths"])
            progress = Progress("reading the export", prepared["bytes"], "bytes")
            while member is not None:
                if member.name in wanted:
                    receive(archive, member, member.name)
                    wanted.discard(member.name)
                    progress.step(member.size)
                member = archive.next()
            progress.done()
            if wanted:
                raise ValueError(f"{path} lacks {len(wanted)} payloads that this store needs, such as {min(wanted)}; "
                                 "export it again with the inventory of this store, or without one")
            return destination.install()
    except (tarfile.TarError, EOFError, zlib.error) as error:
        raise ValueError(f"Cannot read {path}: {error}") from error


def main():
    if sys.argv[1:] == ["--endpoint"]:
        return endpoint()
    parser = argparse.ArgumentParser(description=__doc__)
    direction = parser.add_mutually_exclusive_group(required=True)
    direction.add_argument("--from", dest="pull", metavar="HOST", help="pull from SSH host")
    direction.add_argument("--to", dest="push", metavar="HOST", help="push to SSH host")
    direction.add_argument("--export", type=Path, metavar="FILE", help="write the selected bundles to one file, for a host that SSH cannot reach")
    direction.add_argument("--import", dest="unpack", type=Path, metavar="FILE", help="install an export")
    direction.add_argument("--inventory", type=Path, metavar="FILE", help="write the list of the bundles here, for --have")
    direction.add_argument("--restore", metavar="GENERATION", help="restore a retained local selection")
    parser.add_argument("--remote-root", help="absolute remote checkout path (default ~/code/ambition)")
    parser.add_argument("--only", action="append", choices=(*FAMILIES, "audio"), help="select a family (repeatable); backgrounds and variants travel together")
    parser.add_argument("--dry-run", action="store_true", help="plan without destination writes")
    parser.add_argument("--mirror", action="store_true",
                        help="make the selection equal the source's: deselect destination-only units and local rebuilds")
    parser.add_argument("--take", action="append", default=[], metavar="UNIT",
                        help="settle a conflict with the source's bundle (repeatable; accepts patterns)")
    parser.add_argument("--keep", action="append", default=[], metavar="UNIT",
                        help="settle a conflict with the destination's bundle (repeatable; accepts patterns)")
    parser.add_argument("--objects-only", action="store_true", help="import immutable bundles without selecting them")
    parser.add_argument("--have", type=Path, metavar="FILE",
                        help="with --export: leave out what the inventory of the other host names")
    args = parser.parse_args()
    try:
        if args.restore:
            if args.only or args.remote_root or args.dry_run or args.objects_only or args.mirror or args.take or args.keep:
                parser.error("--restore takes only a generation")
            library, store = open_store(ROOT, True)
            destination = Destination(store, library)
            with destination.session(False):
                result = destination.restore(args.restore)
            print(f"Restored generation: {result['generation']}")
            return 0
        if (args.take or args.keep) and (args.mirror or args.objects_only):
            parser.error("--take and --keep settle conflicts of a merge, not of --mirror or --objects-only")
        if args.have and not args.export:
            parser.error("--have is for --export")
        if args.export or args.inventory:
            if args.remote_root or args.dry_run or args.objects_only or args.mirror or args.take or args.keep:
                parser.error("--export and --inventory take only --only and --have")
            _library, store = open_store(ROOT)
            if args.inventory:
                args.inventory.write_text("".join(key + "\n" for key in held_bundles(store)))
                print(f"Wrote {args.inventory}")
                return 0
            have = map(sha, args.have.read_text().split()) if args.have else ()
            plan, payloads = export_file(store, args.export, families_for(args.only), have)
            print(f"Wrote {args.export}: {len(plan['units']):,} bundles, {payloads:,} payloads, "
                  f"{amount(args.export.stat().st_size, 'bytes')}")
            return 0
        if args.unpack:
            if args.only or args.remote_root:
                parser.error("--import does not take --only or --remote-root")
            library, store = open_store(ROOT, True)
            result = import_file(Destination(store, library), args.unpack, dry_run=args.dry_run,
                                 objects_only=args.objects_only, mirror=args.mirror, take=args.take, keep=args.keep)
            if result:
                report_installed(result)
            return 0
        host = args.pull or args.push
        if not host or host.startswith("-") or any(c.isspace() or c in ":/" for c in host):
            parser.error("use an SSH host alias or user@host (configure ports and IPv6 aliases in SSH config)")
        if args.remote_root and not args.remote_root.startswith("/"):
            parser.error("--remote-root must be absolute")
        remote_root = shlex.quote(args.remote_root) if args.remote_root else '"$HOME/code/ambition"'
        script = "scripts/regen/sync_assets.py"
        remote = ["ssh", "-T", "--", host,
                  f"cd {remote_root} || exit 1; "
                  f"[ -f {script} ] || {{ echo \"$PWD has no {script}; pull origin/main there\" >&2; exit 1; }}; "
                  f"exec python3 -B {script} --endpoint"]
        local = [sys.executable, "-B", str(Path(__file__).resolve()), "--endpoint"]
        with ExitStack() as stack:
            if shutil.which("rsync") is None:
                raise ValueError("rsync is not installed locally (scripts/setup/system_packages.sh installs it)")
            local_peer = Peer("local", "local", local, stack)
            remote_peer = Peer(host, f"remote ({host})", remote, stack)
            prefix = host + ":"
            if args.pull:
                synchronize(remote_peer, local_peer, prefix, "", args)
            else:
                synchronize(local_peer, remote_peer, "", prefix, args)
        return 0
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Asset sync failed: {error}. Rerun to reuse received payloads; no automatic cleanup.", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
