#!/usr/bin/env python3
"""Keep the newest build of selected Ambition artifacts in one Cargo profile."""

from __future__ import annotations

import argparse
import contextlib
import re
import shutil
import stat
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

from sweep_target_lru import bind_refusal, build_lock, target_dir


# These first-party libraries account for most of the duplicate archive bytes.
LIBRARIES = frozenset("""
    ambition_app ambition_abilities ambition_boss_encounter ambition_characters
    ambition_combat ambition_content ambition_demo_mary_o ambition_demo_sanic
    ambition_demo_smash ambition_platformer2d ambition_platformer2d_actor
    ambition_platformer2d_core ambition_platformer2d_rollback_ggrs
    ambition_platformer2d_runtime ambition_platformer2d_session
    ambition_platformer2d_shared_tangle ambition_platformer2d_world
    ambition_render ambition_sim_view
""".split())

EXECUTABLES = frozenset("""
    ambition_game_bin capture_scene mary_o_demo sanic_demo smash_demo
    app_it sanic_it smash_it
""".split())

ARTIFACT = re.compile(r"(?P<stem>\w+)-(?P<unit>[0-9a-f]{16})(?P<archive>\.rlib)?")


@dataclass(frozen=True)
class Artifact:
    path: Path
    name: str
    unit: str
    archive: bool
    modified: int
    hard_linked: bool

    def outputs(self) -> tuple[Path, ...]:
        deps = self.path.parent
        dep_info = deps / f"{self.name}-{self.unit}.d"
        if self.archive:
            return self.path, dep_info, self.path.with_suffix(".rmeta")
        return self.path, dep_info


def artifact_groups(profile: Path) -> dict[tuple[str, bool], list[Artifact]]:
    groups: dict[tuple[str, bool], list[Artifact]] = defaultdict(list)
    for path in (profile / "deps").iterdir():
        match = ARTIFACT.fullmatch(path.name)
        if not match:
            continue
        stem, unit, extension = match.groups()
        archive = extension is not None
        name = stem.removeprefix("lib") if archive else stem
        if name not in (LIBRARIES if archive else EXECUTABLES):
            continue
        try:
            info = path.lstat()
        except FileNotFoundError:
            continue
        if stat.S_ISREG(info.st_mode):
            groups[name, archive].append(
                Artifact(path, name, unit, archive, info.st_mtime_ns, info.st_nlink > 1)
            )
    return groups


def prune(profile: Path, apply: bool) -> None:
    count = size = 0
    for (name, archive), group in sorted(artifact_groups(profile).items()):
        newest = max(group, key=lambda artifact: (artifact.modified, artifact.unit))
        older = [
            artifact for artifact in group if artifact != newest and not artifact.hard_linked
        ]
        if not older:
            continue
        reclaimed = 0
        for artifact in older:
            for path in artifact.outputs():
                try:
                    info = path.lstat()
                except FileNotFoundError:
                    continue
                if stat.S_ISREG(info.st_mode):
                    if info.st_nlink == 1:
                        reclaimed += info.st_blocks * 512
                    if apply:
                        path.unlink()
            if apply:
                fingerprint = profile / ".fingerprint" / f"{artifact.name}-{artifact.unit}"
                if fingerprint.is_dir() and not fingerprint.is_symlink():
                    shutil.rmtree(fingerprint)
        count += len(older)
        size += reclaimed
        kind = "rlib" if archive else "executable"
        print(f"  {name} ({kind}): {len(older)} older build(s), {reclaimed / 2**30:.2f} GiB")
    verb = "Removed" if apply else "Would remove"
    print(f"{verb} {count} artifact build(s), about {size / 2**30:.2f} GiB.")


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog=(
            "Cargo can rebuild pruned feature variants on the next build. "
            "Top-level binaries and hard-linked artifacts stay available. "
            "This command does not run Cargo."
        ),
    )
    parser.add_argument("--profile", default="debug", help="directory under target (default: debug)")
    parser.add_argument("--apply", action="store_true", help="delete the reported artifacts")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9_-]+", args.profile):
        parser.error("--profile must be a directory name")

    target = target_dir()
    profile = target / args.profile
    if profile.is_symlink() or not (profile / "deps").is_dir() or (profile / "deps").is_symlink():
        parser.error(f"no Cargo profile at {profile}")
    if (profile / ".fingerprint").is_symlink():
        parser.error(f"Cargo fingerprints must be inside {profile}")
    if args.apply and (refusal := bind_refusal(target)):
        print(refusal, file=sys.stderr)
        return 2

    lock = build_lock(profile) if args.apply else contextlib.nullcontext(True)
    with lock as held:
        if not held:
            print(f"A Cargo build holds the lock for {profile}.", file=sys.stderr)
            return 1
        print(profile)
        prune(profile, args.apply)
    if not args.apply:
        print("Dry run. Pass --apply to delete.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
