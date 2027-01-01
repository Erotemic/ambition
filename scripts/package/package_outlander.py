#!/usr/bin/env python3
"""Build and verify Outlander's standalone desktop artifact.

Outlander selects no shared content library. Its artifact carries its own
assets, and the program has the standard pictures of a new game in it. A smoke run must read those assets from inside the artifact.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
GAME = REPO / "fixtures" / "external_consumer"
BINARY = "outlander_visible"
FEATURES = "standard_pictures"
SMOKE_FRAMES = "300"


def fail(code: int, message: str) -> None:
    print(f"package_outlander: {message}", file=sys.stderr)
    raise SystemExit(code)


def build(target_dir: Path) -> Path:
    if shutil.which("cargo") is None:
        fail(2, "cargo is not on PATH")
    command = ["cargo", "build", "--release", "--no-default-features", "--features", FEATURES, "--bin", BINARY]
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir))
    print(f"package_outlander: {' '.join(command)}  (target {target_dir})")
    if subprocess.run(command, cwd=GAME, env=env).returncode != 0:
        fail(3, "the release build failed")
    binary = target_dir / "release" / BINARY
    if not binary.is_file():
        fail(3, f"the build reported success and {binary} does not exist")
    return binary


def opened_assets(command: list[str], cwd: Path, env: dict[str, str], *,
                  input_roots: tuple[Path, ...] = ()) -> tuple[int, list[str], str]:
    """Run `command` under strace: (exit code, every file opened under an
    `assets/` directory or selected input root, the program's output)."""
    tracer = shutil.which("strace")
    if tracer is None:
        fail(2, "strace is not on PATH; it is how the artifact proves it stands alone")
    with tempfile.TemporaryDirectory() as scratch:
        log = Path(scratch) / "strace.log"
        result = subprocess.run(
            [tracer, "-f", "-e", "trace=openat,open", "-o", str(log), *command],
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
        )
        opened = set()
        for line in log.read_text(errors="replace").splitlines():
            if "= -1" in line:
                continue
            match = re.search(r'"([^\"]+)"', line)
            if match:
                path = Path(match[1])
                path = path if path.is_absolute() else cwd / path
                path = path.resolve()
                if path.is_file() and ("assets" in path.parts or path.is_relative_to(REPO)
                                       or any(path.is_relative_to(root) for root in input_roots)):
                    opened.add(str(path))
    return result.returncode, sorted(opened), result.stdout + result.stderr


def engine_revision() -> str:
    result = subprocess.run(["git", "rev-parse", "HEAD"], cwd=REPO, capture_output=True, text=True)
    return result.stdout.strip() or "unknown"


def assemble(binary: Path, out: Path) -> Path:
    root = out / "outlander"
    if root.exists():
        shutil.rmtree(root)
    (root / "assets").mkdir(parents=True)
    shutil.copy2(binary, root / BINARY)
    shutil.copytree(GAME / "assets", root / "assets", dirs_exist_ok=True)
    launcher = root / "run.sh"
    launcher.write_text(
        '#!/bin/sh\n'
        '# The asset root is this directory, wherever it was unpacked.\n'
        'here="$(cd "$(dirname "$0")" && pwd)"\n'
        f'BEVY_ASSET_ROOT="$here" exec "$here/{BINARY}" "$@"\n'
    )
    launcher.chmod(0o755)
    files = sorted(p for p in root.rglob("*") if p.is_file())
    manifest = {
        "game": "outlander",
        "engine_revision": engine_revision(),
        "features": FEATURES,
        "profile": "release",
        "files": {
            str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files
        },
    }
    (root / "MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return root


def verify(root: Path) -> None:
    # From `/`, so a relative path cannot resolve against the checkout.
    env = dict(os.environ)
    env.pop("BEVY_ASSET_ROOT", None)
    env.pop("CARGO_MANIFEST_DIR", None)
    code, opened, output = opened_assets([str(root / "run.sh"), "--smoke", SMOKE_FRAMES], Path("/"), env)
    for line in output.splitlines():
        if line.startswith("outlander smoke") or line.startswith("  FAILED"):
            print(line)
    inside = os.path.abspath(root) + "/"
    outside = [path for path in opened if not os.path.abspath(path).startswith(inside)]
    if outside:
        fail(1, "the artifact read assets outside itself:\n  " + "\n  ".join(outside))
    if code != 0:
        fail(1, f"the artifact's smoke run failed (exit {code}):\n{output}")
    if not opened:
        fail(1, "the artifact's smoke run opened no asset file, so it proved nothing")
    print(f"package_outlander: verified, {len(opened)} asset files read, all from the artifact")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=GAME / "dist")
    parser.add_argument("--target-dir", type=Path, default=Path(os.environ.get("CARGO_TARGET_DIR", REPO / "target/outlander")))
    args = parser.parse_args()
    binary = build(args.target_dir.resolve())
    root = assemble(binary, args.out.resolve())
    verify(root)
    tarball = args.out.resolve() / "outlander.tar.gz"
    with tarfile.open(tarball, "w:gz") as tar:
        tar.add(root, arcname="outlander")
    print(f"package_outlander: {tarball} ({tarball.stat().st_size / 1048576:.1f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
