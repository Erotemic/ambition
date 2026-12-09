#!/usr/bin/env python3
"""Synchronize selected immutable content bundles, using rsync over SSH."""
from __future__ import annotations

import argparse
from contextlib import ExitStack, contextmanager
import errno
import fcntl
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "scripts"))
from lib.content_libraries import read_libraries
from lib.art_publication import Store, write_json
from content_status import publishes
from ambition_sprite2d_renderer.publication_store import BUNDLE_SCHEMA, digest, identity, relative

LIBRARY = "game/ambition_content_library/library.json"
PROTOCOL = 1
FAMILIES = ("sprites", "backgrounds", "variants", "fonts", "music", "sfx")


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
    if not isinstance(value, str) or len(value) != 64 or any(c not in "0123456789abcdef" for c in value):
        raise ValueError(f"Invalid content identity: {value!r}")
    return value


def path_name(value):
    value = relative(value)
    if value == "." or ".rsync-partial" in value.split("/") or any(c in value for c in "\n\r\0"):
        raise ValueError(f"Invalid sync member path: {value!r}")
    return value


def regular_size(path, size):
    return not path.is_symlink() and path.is_file() and path.stat().st_size == size


def safe_directory(path, root):
    """Do not publish into an asset-mirrored directory or through a symlink."""
    for directory in (root, *(root / p for p in reversed(path.relative_to(root).parents) if p != Path('.')), path):
        if directory.is_symlink() or (directory.exists() and not directory.is_dir()):
            raise ValueError(f"Sync needs a real destination directory: {directory}")


def manifest_members(key, manifest):
    """Safe transfer paths for a manifest whose identity was already verified."""
    paths = set()
    for logical, row in manifest["files"].items():
        path_name(logical)
        member = path_name(row["path"])
        if member in paths or member == "manifest.json" or not member.startswith(row["role"] + "/" + row["tier"] + "/"):
            raise ValueError(f"Invalid bundle member: {key}/{member}")
        if row["role"] not in ("runtime", "review", "state") or row["tier"] not in ("full", "half", "quarter", "potato"):
            raise ValueError(f"Unsupported member role/tier: {key}/{member}")
        sha(row["sha256"])
        if not isinstance(row["bytes"], int) or row["bytes"] < 0:
            raise ValueError(f"Invalid member size: {key}/{member}")
        paths.add(member)
        yield logical, row


def object_name(row):
    return f"objects/{sha(row['sha256'])}.png"


def snapshot(store, requested, *, include_manifests=True):
    """Capture the selected closure, not the historical store or producer caches."""
    selected = store.selected()
    units = selected["bundles"]
    chosen = {unit for unit in units if not requested or family(unit) in requested}
    if not chosen:
        raise ValueError("Source has no selected bundles for the requested content; destination unchanged")
    manifests = {}
    pending = list(chosen)
    inline_pngs = set()
    while pending:
        unit = pending.pop()
        key = units[unit]
        if not (store.root / "bundles" / key / "manifest.json").is_file():
            raise ValueError(f"Source store selects {unit} but bundles/{key} has no manifest; "
                             "repair the source store before syncing from it")
        manifest = store.bundle(key)
        if manifest["unit"] != unit:
            raise ValueError(f"Bundle owner mismatch: {unit}")
        if include_manifests:
            manifests[key] = manifest
        # Follow the *selected* parents. A recorded older parent is a stale
        # recipe, not a reason to pull the historical store.
        parents = set(manifest["parents"])
        parents.update(selected["files"][logical]["unit"] for logical in manifest.get("member_parents", {})
                       if logical in selected["files"])
        for parent in parents & units.keys() - chosen:
            chosen.add(parent)
            pending.append(parent)
        for logical, row in manifest_members(key, manifest):
            member = store.root / "bundles" / key / row["path"]
            if not member.is_file() or member.stat().st_size != row["bytes"]:
                raise ValueError(f"Source bundle member missing or damaged: {member}")
            if row["role"] == "runtime" and logical.endswith(".png"):
                obj = store.root / object_name(row)
                if not obj.is_file() or member.resolve() != obj.resolve():
                    inline_pngs.add(f"bundles/{key}/{row['path']}")
    return {"generation": selected["generation"], "units": {u: units[u] for u in sorted(chosen)},
            "manifests": manifests, "inline_pngs": sorted(inline_pngs), "families": sorted(requested)}


def candidate(base, plan):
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
        self.base = None

    @contextmanager
    def session(self, dry_run):
        # Serialize rsync sessions sharing a resumable staging area, not art
        # generation. Store.publish uses the existing .publish.lock at the cut.
        safe_directory(self.root, self.root)
        for name in ("published.json", ".publish.lock"):
            if (self.root / name).is_symlink():
                raise ValueError(f"Sync needs an independent destination store, not a mirrored {name}")
        if dry_run:
            yield
            return
        self.root.mkdir(parents=True, exist_ok=True)
        lock_path = self.root / ".sync.lock"
        fd = os.open(lock_path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
        with os.fdopen(fd, "a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            yield

    def prepare(self, plan, dry_run=False, objects_only=False):
        self.base = self.store.selected()
        self.plan = plan
        self.objects_only = objects_only
        self.target = self.base["bundles"] if objects_only else candidate(self.base, plan)
        inline_pngs = set(plan["inline_pngs"])
        self.manifests = {}
        self.transfers = {}
        self.work = {}
        self.total = set()
        if not set(plan["manifests"]) <= set(plan["units"].values()):
            raise ValueError("Sync plan does not match its selected bundles")
        for unit, key in plan["units"].items():
            directory = self.root / "bundles" / sha(key)
            safe_directory(directory, self.root)
            # The manifest is written last, so a directory without one holds no
            # trustworthy members and is rebuilt in full.
            accepted = (directory / "manifest.json").is_file()
            if accepted:
                if (directory / "manifest.json").is_symlink():
                    raise ValueError(f"Sync needs an independent destination bundle, not a mirrored manifest: {directory}")
                # A final bundle directory is accepted, not rsync scratch.
                manifest = self.store.bundle(key, cache=False)
            else:
                manifest = plan["manifests"].get(key)
                if manifest is None:
                    raise ValueError(f"Previously available bundle disappeared: {key}; retry")
                if manifest.get("schema") != BUNDLE_SCHEMA or identity(manifest) != key:
                    raise ValueError(f"Invalid or unsupported bundle manifest: {key}")
            if manifest["unit"] != unit:
                raise ValueError(f"Bundle owner mismatch: {unit}")
            members = []
            for logical, row in manifest_members(key, manifest):
                if not objects_only and self.authored and row["role"] == "runtime" and (self.authored / logical).is_file():
                    raise ValueError(f"Incoming published asset collides with local authored content: {logical}")
                name = f"bundles/{key}/{row['path']}"
                target = self.root / name
                safe_directory(target.parent, self.root)
                linked = row["role"] == "runtime" and logical.endswith(".png") and name not in inline_pngs
                source = object_name(row) if linked else name
                self.total.add(source)
                if linked:
                    obj = self.root / source
                    safe_directory(obj.parent, self.root)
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
                        safe_directory(obj.parent, self.root)
                        available = str(target.readlink()) == os.path.relpath(obj, target.parent) and regular_size(obj, row["bytes"])
                    if not available:
                        self.add_transfer(source, row)
                if not available:
                    members.append((name, source, row, linked))
            if members or not accepted:
                self.work[key] = members
                self.manifests[key] = manifest
        if not dry_run and self.transfers:
            safe_directory(self.stage, self.root)
            for name in self.transfers:
                safe_directory((self.stage / name).parent, self.root)
                if (self.stage / name).is_symlink():
                    raise ValueError(f"Unexpected staging symlink: {self.stage / name}")
            self.stage.mkdir(parents=True, exist_ok=True)
        old = self.base["bundles"]
        return {"paths": sorted(self.transfers), "stage": str(self.stage),
                "bytes": sum(row["bytes"] for row in self.transfers.values()),
                "reused": len(self.total - self.transfers.keys()),
                "bundles": len(plan["units"]), "added": len(self.target.keys() - old.keys()),
                "removed": len(old.keys() - self.target.keys()),
                "replaced": sum(old[u] != self.target[u] for u in old.keys() & self.target.keys()),
                "removed_examples": sorted(old.keys() - self.target.keys())[:10],
                "base_generation": self.base["generation"]}

    def add_transfer(self, name, row):
        if name in self.transfers and any(self.transfers[name][k] != row[k] for k in ("sha256", "bytes")):
            raise ValueError(f"Conflicting immutable payload: {name}")
        self.transfers[name] = row

    def install(self):
        """Check new bytes once, install objects, then complete bundle directories."""
        for name, row in self.transfers.items():
            path = self.stage / name
            if not regular_size(path, row["bytes"]) or digest(path) != row["sha256"]:
                if path.is_file() or path.is_symlink():
                    path.unlink()
                raise ValueError(f"Transfer failed integrity check: {name}; retry synchronization")
        for name in self.transfers:
            if name.startswith("objects/"):
                target = self.root / name
                target.parent.mkdir(parents=True, exist_ok=True)
                os.replace(self.stage / name, target)
        for key, members in self.work.items():
            directory = self.root / "bundles" / key
            directory.parent.mkdir(parents=True, exist_ok=True)
            # A complete new bundle becomes visible in one directory rename.
            # For a previously accepted but damaged bundle repair only missing
            # members, each with a same-filesystem atomic replacement.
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
                write_json(staged / "manifest.json", self.manifests[key])
                try:
                    staged.rename(directory)
                except OSError as error:
                    if error.errno not in (errno.EEXIST, errno.ENOTEMPTY):
                        raise
                    safe_directory(directory, self.root)
                    accepted = (directory / "manifest.json").is_file()
                    if accepted:
                        self.store.bundle(key, cache=False)
                    for name, _, _, _ in members:
                        target = self.root / name
                        safe_directory(target.parent, self.root)
                        target.parent.mkdir(parents=True, exist_ok=True)
                        os.replace(staged / target.relative_to(directory), target)
                    if not accepted:
                        os.replace(staged / "manifest.json", directory / "manifest.json")
                for _, source, _, linked in members:
                    if not linked:
                        (self.stage / source).unlink(missing_ok=True)
        # Even unchanged selections must not be reported successful if their
        # selected closure is missing. No rehash of accepted immutable bytes.
        for unit, key in self.plan["units"].items():
            if self.store.integrity(key, deep=False):
                raise ValueError(f"Incomplete incoming bundle: {unit}")
        if self.objects_only:
            return {"generation": self.store.selected()["generation"], "backup": None}
        return self.select(self.target, self.base)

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
        captured = None
        for line in sys.stdin:
            try:
                request = json.loads(line)
                action = request["action"]
                if action == "hello":
                    library, store = open_store(ROOT, request["destination"])
                    result = {"protocol": PROTOCOL, "library": library.id, "root": str(store.root),
                              "rsync": shutil.which("rsync") is not None}
                elif action == "snapshot":
                    captured = snapshot(store, set(request["families"]), include_manifests=False)
                    result = {name: value for name, value in captured.items() if name != "manifests"}
                elif action == "known":
                    # Only probe the incoming identities, never enumerate history.
                    result = [key for key in request["keys"]
                              if (store.root / "bundles" / sha(key) / "manifest.json").is_file()]
                elif action == "manifests":
                    keys = set(request["keys"])
                    if not keys <= set(captured["units"].values()):
                        raise ValueError("Requested manifest outside the captured selection")
                    result = {key: store.bundle(key) for key in sorted(keys)}
                elif action == "prepare":
                    destination = Destination(store, library)
                    stack.enter_context(destination.session(request["dry_run"]))
                    result = destination.prepare(request["plan"], request["dry_run"], request["objects_only"])
                elif action == "install":
                    result = destination.install()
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
    def __init__(self, name, command, stack):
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
    if paths:
        subprocess.run(["rsync", "-rt", "--copy-links", "--secluded-args", "--from0", "--files-from=-",
                        "--partial-dir=.rsync-partial", "--info=progress2", "--stats", "--", source + "/", destination + "/"],
                       input=b"".join(os.fsencode(p) + b"\0" for p in paths), check=True)


def synchronize(source, destination, source_prefix, destination_prefix, args):
    src = source.call("hello", destination=False)
    dst = destination.call("hello", destination=True)
    if src["protocol"] != PROTOCOL or dst["protocol"] != PROTOCOL or src["library"] != dst["library"]:
        raise ValueError("Incompatible asset synchronization endpoint or library")
    for peer, hello in ((source, src), (destination, dst)):
        if not hello.get("rsync"):
            raise ValueError(f"rsync is not installed on the {peer.name} side (scripts/setup/system_packages.sh installs it)")
    plan = source.call("snapshot", families=sorted(families_for(args.only)))
    keys = set(plan["units"].values())
    known = set(destination.call("known", keys=sorted(keys)))
    missing = keys - known
    plan["manifests"] = source.call("manifests", keys=sorted(missing)) if missing else {}
    prepared = destination.call("prepare", plan=plan, dry_run=args.dry_run, objects_only=args.objects_only)
    print(f"{len(prepared['paths'])} payloads to transfer ({prepared['bytes']:,} bytes); "
          f"{prepared['reused']} already available; {prepared['bundles']} incoming bundles "
          f"({len(missing)} new manifests).", flush=True)
    print(f"Selection: {prepared['added']} added, {prepared['replaced']} replaced, {prepared['removed']} removed. "
          "Stored bundles are never deleted.", flush=True)
    print(f"Source generation: {plan['generation']}; destination before sync: {prepared['base_generation']}", flush=True)
    if prepared["removed_examples"]:
        print("Deselected units (up to 10): " + ", ".join(prepared["removed_examples"]), flush=True)
    if args.dry_run:
        print("Dry run: no destination writes; sizes are before resumable rsync reuse.", flush=True)
        print("Current destination readiness (before transfer):", flush=True)
        if destination.call("status")["status"]:
            print("Content status failed; the transfer plan is unaffected.", file=sys.stderr)
        return
    rsync_paths(source_prefix + src["root"], destination_prefix + prepared["stage"], prepared["paths"])
    result = destination.call("install")
    print(f"Installed assets; active generation: {result['generation']}", flush=True)
    if result["backup"]:
        print(f"Previous selection: {result['backup']} (restore with --restore on destination)", flush=True)
    print("Destination readiness (quick status, not an exact producer check):", flush=True)
    try:
        if destination.call("status")["status"]:
            raise ValueError("content_status.py returned nonzero")
    except (OSError, ValueError) as error:
        print(f"Content status failed ({error}); transfer/installation completed. Run content_status.py on destination.", file=sys.stderr)
    print("For exact regeneration planning on destination: ./scripts/regen/assets.sh --plan")


def main():
    if sys.argv[1:] == ["--endpoint"]:
        return endpoint()
    parser = argparse.ArgumentParser(description=__doc__)
    direction = parser.add_mutually_exclusive_group(required=True)
    direction.add_argument("--from", dest="pull", metavar="HOST", help="pull from SSH host")
    direction.add_argument("--to", dest="push", metavar="HOST", help="push to SSH host")
    direction.add_argument("--restore", metavar="GENERATION", help="restore a retained local selection")
    parser.add_argument("--remote-root", help="absolute remote checkout path (default ~/code/ambition)")
    parser.add_argument("--only", action="append", choices=(*FAMILIES, "audio"), help="select a family (repeatable); backgrounds and variants travel together")
    parser.add_argument("--dry-run", action="store_true", help="plan without destination writes")
    parser.add_argument("--objects-only", action="store_true", help="import immutable bundles without selecting them")
    args = parser.parse_args()
    try:
        if args.restore:
            if args.only or args.remote_root or args.dry_run or args.objects_only:
                parser.error("--restore takes only a generation")
            library, store = open_store(ROOT, True)
            destination = Destination(store, library)
            with destination.session(False):
                result = destination.restore(args.restore)
            print(f"Restored generation: {result['generation']}")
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
            local_peer, remote_peer = Peer("local", local, stack), Peer(f"remote ({host})", remote, stack)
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
