"""Read owner reports. Inspection never builds a binary or publishes art."""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from .paths import asset_root, publication_file, replace_generated_file, roots


def renderer_python(repo: Path, python: str | None) -> str:
    if python:
        return python
    result = subprocess.run(["bash", "-c", 'source "$1/scripts/lib/tool_python.sh"; ambition_select_tool_python "$2" AMBITION_SPRITE_PYTHON',
                             "_", str(repo), str(repo / "tools/ambition_sprite2d_renderer")], capture_output=True, text=True)
    return result.stdout.strip() or "python3"


def design_history_dir(repo: Path) -> Path:
    """Add the history tools to the import path and return their directory."""
    renderer = repo / "tools/ambition_sprite2d_renderer"
    history = renderer / "design_history"
    if history.is_dir() and str(renderer) not in sys.path:
        sys.path.insert(0, str(renderer))
    return history


def products(repo: Path, python: str | None = None, *, deep=False, requested=None, catalog=False, env=None) -> dict:
    command = [renderer_python(repo, python), "-m", "ambition_sprite2d_renderer.products"]
    renderer = repo / "tools/ambition_sprite2d_renderer"
    if deep:
        command.append("--deep")
    if catalog:
        command.append("--catalog")
    for uid in requested or ():
        command += ["--unit", uid]
    try:
        result = subprocess.run(command, cwd=renderer, capture_output=True, text=True, env=env)
        if result.returncode:
            details = result.stderr[-1500:]
            if "unrecognized arguments:" in details:
                details += "\nThe renderer does not support this request. After pulling engine changes, update authoring submodules from the repository root: scripts/setup/submodules.sh"
            raise ValueError(details)
        return json.loads(result.stdout)
    except (ValueError, OSError) as error:
        return {"units": {}, "complete": False,
                "warnings": [f"Product owner unavailable in {renderer} (Python: {command[0]}): {error}"]}


def _stamp(path: Path):
    try:
        stat = path.stat()
        return [str(path), stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns]
    except OSError:
        return [str(path), None]


def pack_dir(repo: Path, profile: str) -> Path:
    """The game pack a profile selects: `ambition`, or a pack directory."""
    return (repo / "game/ambition_content/assets") if profile == "ambition" else Path(profile).resolve()


def content_cache(out: Path, pack: Path) -> Path:
    return out / ("content-" + hashlib.sha256(str(pack).encode()).hexdigest()[:16] + ".json")


def _read_cache(cache: Path) -> dict:
    try:
        return json.loads(cache.read_text())
    except (OSError, ValueError):
        return {}


def _pack_inputs(pack: Path, report: dict) -> set[Path]:
    return {pack / "pack.ron", *(pack / row["path"] for row in report.get("sources", []))}


def content_watch(repo: Path, out: Path, profile: str) -> tuple[set[Path], int | str | None]:
    from .edit_content import pack_sources
    from .kinds import world_files

    pack = pack_dir(repo, profile)
    report = _read_cache(content_cache(out, pack)).get("report", {})
    inputs = _pack_inputs(pack, report)
    # A failed export can leave the cached source list out of date.
    try:
        _, _, declared = pack_sources(pack)
        inputs.update(pack / name for _, name, library in declared if library is None)
    except (OSError, KeyError, ValueError):
        pass
    if profile == "ambition":
        # The Characters tab browses every hub pack: a catalog, world or typed
        # source edit in any of them refreshes it.
        from .cast import TYPED_REFERENCES, select_packs, world_files as declared_worlds
        for hosted in select_packs(repo, "hosted")[0]:
            inputs.add(hosted.root / "pack.ron")
            for schema in ("character_catalog", "world_manifest", *TYPED_REFERENCES):
                inputs.update(hosted.sources_of(schema))
            inputs.update(declared_worlds(hosted))
    return inputs | set(world_files(pack)), report.get("fingerprint")


def default_binary(repo: Path) -> Path:
    """`AMBITION_ART_CONTENT_BIN`, else the newer of the release and debug builds
    (release when neither exists: that is what the inspector builds)."""
    if os.environ.get("AMBITION_ART_CONTENT_BIN"):
        return Path(os.environ["AMBITION_ART_CONTENT_BIN"])
    builds = [repo / "target" / profile / "ambition_content_check" for profile in ("release", "debug")]
    present = [path for path in builds if path.is_file()]
    return max(present, key=lambda path: path.stat().st_mtime) if present else builds[0]


def newer_source(repo: Path, binary: Path) -> Path | None:
    """A Rust source or lockfile newer than `binary`, or the binary's own path when
    it is absent. The check binary links the content schemas of many engine crates,
    so any of them can change what it accepts."""
    try:
        built = binary.stat().st_mtime
    except OSError:
        return binary
    lock = repo / "Cargo.lock"
    if lock.is_file() and lock.stat().st_mtime > built:
        return lock
    for top in sorted([*repo.glob("crates/*/src"), *repo.glob("game/*/src")]):
        for folder, _dirs, names in os.walk(top):
            for name in names:
                if name.endswith(".rs") and os.stat(os.path.join(folder, name)).st_mtime > built:
                    return Path(folder, name)
    return None


def build_binary(repo: Path, log=print) -> str | None:
    """Rebuild the content check binary (release). None on success, else why it was not built."""
    # Half the cores: the page and the game stay responsive while it builds.
    jobs = str(max(1, (os.cpu_count() or 2) // 2))
    log(f"rebuilding the content check binary: {BUILD_BINARY} --jobs {jobs}")
    done = subprocess.run([*BUILD_BINARY.split(), "--jobs", jobs], cwd=repo, capture_output=True, text=True)
    return None if done.returncode == 0 else f"{BUILD_BINARY} failed:\n{done.stderr[-1500:]}"


def content(repo: Path, profile: str, out: Path, binary: Path | None = None, *, cargo: bool = False, log=print) -> dict:
    """The game catalog from the content check binary. With `cargo`, a binary
    older than the engine's Rust sources is rebuilt once, then asked again."""
    report = _content(repo, profile, out, binary)
    if not cargo or binary is not None or report.get("state") == "available" or os.environ.get("AMBITION_ART_CONTENT_BIN"):
        return report
    # The release build is the one rebuilt: a debug build newer than it is still compared.
    newer = newer_source(repo, default_binary(repo))
    if newer is None or not (repo / "Cargo.toml").is_file():
        return report
    log(f"the content check binary is older than {newer.relative_to(repo) if newer.is_relative_to(repo) else newer}")
    problem = build_binary(repo, log)
    if problem:
        report["warnings"] = [*report.get("warnings", []), problem]
        return report
    return _content(repo, profile, out, binary)


def _content(repo: Path, profile: str, out: Path, binary: Path | None = None) -> dict:
    pack = pack_dir(repo, profile)
    binary = pack_binary(repo, pack, binary)
    cache = content_cache(out, pack)
    old = _read_cache(cache)
    sheet_roots = [r.path for r in roots(repo) if r.name.startswith("sprites") and r.origin == "generated"]
    files = _pack_inputs(pack, old.get("report", {})) | {binary}
    if publication := publication_file(repo):
        files.add(publication)
    # Page membership and metadata changes invalidate the Rust owner's loose-sheet view.
    files.update(p for root in sheet_roots for p in root.rglob("*") if p.suffix in (".ron", ".png"))
    before = {path: _stamp(path) for path in sorted(files)}
    signature = list(before.values())
    if old.get("signature") == signature and binary.is_file() and old.get("report", {}).get("schema") == "ambition.art_content.v3":
        return old["report"] | {"cache": "matching-inputs"}
    if not binary.is_file():
        return {"state": "unavailable", "characters": [], "sheets": {}, "assets": [],
                "warnings": [f"Content inspection binary not found: {binary}. Build it: {BUILD_BINARY} (the served inspector does this itself)."]}
    # One root per published bundle: thousands, more than argv can carry.
    with tempfile.NamedTemporaryFile("w", suffix=".sheet-roots", delete=False) as listed:
        listed.write("".join(f"{root}\n" for root in sheet_roots))
    command = [str(binary), str(pack), "--inspect-art", "--no-asset-check", "--sheet-roots-file", listed.name]
    try:
        result = subprocess.run(command, capture_output=True, text=True, cwd=repo)
    finally:
        os.unlink(listed.name)
    try:
        if result.returncode:
            raise ValueError(result.stderr[-1800:])
        report = json.loads(result.stdout)
        if report.get("schema") != "ambition.art_content.v3":
            raise ValueError("The content inspection protocol changed. Rebuild the selected content check binary.")
    except ValueError as error:
        return {"state": "unavailable", "characters": [], "sheets": {}, "assets": [],
                "warnings": [f"Content export failed: {error}", *_stale_binary(repo, binary)]}
    report.update(state="available", profile=profile, pack_root=str(pack), cache="refreshed")
    after = {path: _stamp(path) for path in sorted(files | _pack_inputs(pack, report))}
    if all(after[path] == stamp for path, stamp in before.items()):
        out.mkdir(parents=True, exist_ok=True)
        data = json.dumps({"signature": list(after.values()), "report": report}).encode()
        replace_generated_file(cache, data)
    return report


BUILD_BINARY = "cargo build --release -p ambition_content_check --bin ambition_content_check"


def pack_binary(repo: Path, pack: Path, binary: Path | None = None) -> Path:
    """The content check binary for `pack`: an explicit one, then
    `AMBITION_ART_CONTENT_BIN`, then the pack's own (`check_binary`), then
    Ambition's (a pack outside this tree)."""
    if binary is not None:
        return binary
    if os.environ.get("AMBITION_ART_CONTENT_BIN"):
        return Path(os.environ["AMBITION_ART_CONTENT_BIN"])
    located = check_binary(repo, pack)
    return located[0] if located else default_binary(repo)


def check_binary(repo: Path, pack: Path) -> tuple[Path, str] | None:
    """A pack's own content check binary and its build command, found in the
    source tree: a `src/bin/*content_check.rs` of the pack's crate, or a
    `<crate>_check` crate beside it. None when the pack has neither."""
    import re
    crate = pack.resolve().parent
    package = lambda root: (re.search(r'^name\s*=\s*"([^"]+)"', (root / "Cargo.toml").read_text(), re.M) or [None, None])[1]
    found = None
    bins = sorted(crate.glob("src/bin/*content_check.rs"))
    if bins and (crate / "Cargo.toml").is_file():
        found = (bins[0].stem, package(crate))
    elif (crate.with_name(crate.name + "_check") / "src/main.rs").is_file():
        sibling = crate.with_name(crate.name + "_check")
        found = (package(sibling), package(sibling))
    if not found or not all(found):
        return None
    name, owner = found
    builds = [repo / "target" / profile / name for profile in ("release", "debug")]
    present = [path for path in builds if path.is_file()]
    binary = max(present, key=lambda path: path.stat().st_mtime) if present else builds[0]
    return binary, f"cargo build --release -p {owner} --bin {name}"


def _stale_binary(repo: Path, binary: Path) -> list[str]:
    """Name a content check binary older than an engine Rust source, and the rebuild."""
    newer = newer_source(repo, binary)
    if newer is not None and newer != binary:
        shown = newer.relative_to(repo) if newer.is_relative_to(repo) else newer
        return [f"The content check binary {binary} is older than {shown}. Rebuild it: {BUILD_BINARY} (the served inspector does this itself)."]
    return [f"If the files it names exist, the content itself has this problem; fix the file it names. Rebuild the binary after Rust edits: {BUILD_BINARY}"]


def previews(prepared: dict, out: Path) -> dict:
    """Read YAML row metadata without decoding pages. Cache unchanged projections."""
    import yaml
    cache = out / "preview_metadata.json"
    try:
        saved = json.loads(cache.read_text())
    except (OSError, ValueError):
        saved = {}
    report = {}
    for ron, records in prepared.get("sheets", {}).items():
        if not any(parent.name == "sprites" for parent in Path(ron).parents):
            continue
        path = Path(ron).with_suffix(".yaml")
        stamp = _stamp(path)
        if saved.get(str(path), {}).get("stamp") != stamp:
            try:
                data = yaml.load(path.read_text(), Loader=getattr(yaml, "CSafeLoader", yaml.SafeLoader))
                rows = {row["animation"]: row["frame_count"] for row in data["rows"]}
                saved[str(path)] = {"stamp": stamp, "state": "available", "rows": rows}
            except (OSError, ValueError, KeyError, TypeError, yaml.YAMLError) as error:
                saved[str(path)] = {"stamp": stamp, "state": "unavailable", "error": str(error)}
        for record in records:
            report[record["key"]] = dict(saved[str(path)], path=str(path))
    out.mkdir(parents=True, exist_ok=True)
    replace_generated_file(cache, json.dumps(saved).encode())
    return report
