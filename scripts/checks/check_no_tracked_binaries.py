#!/usr/bin/env python3
"""Refuse a binary file tracked by Git, in this repository or a submodule.

Binary content is generated and synced, never committed (AGENTS.md,
"Generated assets"; docs/recipes/adding-an-asset.md): producers publish it
into the content library and the game loads it through the asset system.

The check reads each repository at the commit this checkout records: the
superproject at HEAD, each submodule at its pin (not at whatever its working
tree has checked out). "Binary" is Git's own test (`git grep -I`), not a list
of file extensions; symlinks, submodule links and empty files are not
content. A submodule whose pinned commit is not present locally is NOT RUN,
which is not a pass: `--require-all` makes it a failure.

    python3 scripts/checks/check_no_tracked_binaries.py [--require-all]
"""

from __future__ import annotations

import argparse
import pathlib
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parents[2]

#: Git's hash of the empty blob: an empty file has no content to be binary.
EMPTY_BLOB = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"

#: Binary files a repository may track, by path inside that repository, and
#: why. Keep this short: a new row needs a reason that is not "it is an asset".
ALLOWED = {
    ".llm_resource_tally/tool": "the LLM resource tally (a Python zipapp) that AGENTS.md has every clone run",
}


def git(repo: pathlib.Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)


def binaries(repo: pathlib.Path, commit: str) -> list[str] | None:
    """The binary files `repo` tracks at `commit`, or None when the commit is absent."""
    listing = git(repo, "ls-tree", "-r", "--full-tree", commit)
    if listing.returncode != 0:
        return None
    content = set()
    for line in listing.stdout.splitlines():
        meta, path = line.split("\t", 1)
        mode, kind, sha = meta.split()
        if kind == "blob" and mode in ("100644", "100755") and sha != EMPTY_BLOB:
            content.add(path)
    found = git(repo, "grep", "-I", "-l", "-e", "", commit)
    if found.returncode not in (0, 1):
        return None
    text = {line.split(":", 1)[1] for line in found.stdout.splitlines()}
    return sorted(content - text)


def pins() -> dict[str, str]:
    """Each submodule path and the commit the superproject records for it."""
    out = {}
    for line in git(REPO, "ls-tree", "-r", "HEAD").stdout.splitlines():
        meta, path = line.split("\t", 1)
        if meta.startswith("160000 "):
            out[path] = meta.split()[2]
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--require-all", action="store_true", help="a submodule whose pin is not present fails")
    args = parser.parse_args(argv)

    repositories = [(".", REPO, "HEAD")] + [(path, REPO / path, pin) for path, pin in sorted(pins().items())]
    bad, not_run = [], []
    for name, repo, commit in repositories:
        found = binaries(repo, commit) if repo.is_dir() else None
        if found is None:
            not_run.append(f"{name} (commit {commit[:9]} is not present: git -C {name} fetch origin)")
            continue
        bad += [f"{name}: {path}" if name != "." else path for path in found if path not in ALLOWED]

    for line in not_run:
        print(f"NOT RUN: {line}")
    if bad:
        print("Binary files are tracked by Git. Generate and publish them instead "
              "(docs/recipes/adding-an-asset.md), then `git rm --cached` them:")
        for line in bad:
            print(f"  {line}")
        return 1
    if not_run and args.require_all:
        return 1
    print(f"no tracked binaries in {len(repositories) - len(not_run)} of {len(repositories)} repositories")
    return 0


if __name__ == "__main__":
    sys.exit(main())
